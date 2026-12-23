//! The display: the player's own, a remote, or a review of a theme. The
//! `glass` binary and the Android shell both call [`run`].
//!
//! `--once` reads the pipes, plots, and rasters a single frame.
//! `--output frame.ppm` writes that frame. Without it, the process keeps the
//! latest scene in memory at about 30 steps a second.

use std::env;
use std::process::ExitCode;
use std::thread;
use std::time::Instant;

use controls::{controls_of, interactive_now, override_scene, Act, Pointer, Touch};
use expose::{
    fit_art, raster_over, write_png, Frame, Hole, MeterAssets, Motion, Pictures, Rect, Stack,
};
use intake::{Overrides, Selector, Source, TapSource};
use lead::{
    frame_period, should_mark_dismiss, Input, InteractiveMode, SkinDesc, DISMISS_FILE_VAR, RUN_FLAG,
};
use overlay::Laid;
use pane::{publish, write_ppm, PointerKind, Shown, Surface, WindowMode, WindowOptions};
use plot::{step, Scene};
use std::time::Duration;

#[cfg(target_os = "android")]
pub mod android;
mod governor;
#[cfg(not(target_os = "android"))]
mod movietap;
mod package;
pub mod probe;
mod remote;
mod screen;
mod tailor;
mod video;

use remote::run::RemoteSession;

/// What the command line asked of this run.
struct Run {
    once: bool,
    headless: bool,
    print_scene: bool,
    output: Option<String>,
    record: Option<String>,
    overrides: Overrides,
    snapshot: Option<String>,
    thumb: Option<u32>,
    settle_s: f32,
    threads: Option<usize>,
    /// Where a remote keeps what it brought from players.
    cache: Option<String>,
    manager_port: u16,
    /// A window at the theme's exact size, movable, for development.
    dev: bool,
}

/// The title of a development window: the theme, the meter and the size.
fn dev_title(theme: &str, meter: &str, width: u32, height: u32) -> String {
    format!("Glass dev: {theme} / {meter} {width}x{height}")
}

/// How a session ended: the program leaves, or a session starts again.
enum Outcome {
    Exit(ExitCode),
    Reload(&'static str),
}

/// The display's exit when the theme on show cannot be drawn: it opened
/// no window, and the plugin reads this as no fault of the display's.
const NO_THEME_EXIT: u8 = 3;

/// Whether a fade may start now: the engine's lock file is older than the
/// fade plus a second, or absent. Touching it claims the fade.
fn fade_lock_free(duration_s: f32) -> bool {
    let lock = env::temp_dir().join("glass_fade_lock");
    let cooldown = Duration::from_secs_f32(duration_s.max(0.0) + 1.0);
    let free = match std::fs::metadata(&lock).and_then(|m| m.modified()) {
        Ok(modified) => modified.elapsed().map_or(true, |age| age > cooldown),
        Err(_) => true,
    };
    if free {
        let _ = std::fs::write(&lock, b"");
    }
    free
}

/// One recorded step, the form `plot` replays from `testdata/frames/`.
#[derive(serde::Serialize)]
struct Recorded<'a> {
    skin: &'a SkinDesc,
    input: &'a Input,
    scene: &'a Scene,
}

/// Run the display with `args` as a command line would give them, the
/// program name first; the process's exit code comes back. The `glass`
/// binary calls this with its own arguments, the Android shell with the
/// activity's.
pub fn run(args: Vec<String>) -> ExitCode {
    run_with(args, None)
}

/// The rate the display draws at while the player stands still on a screen
/// of its own: nothing on it moves to the music then, and a clock, a
/// countdown, a title passing by or pictures fading into one another need
/// no more. At ten a slideshow's fades looked choppy; at fifteen they do
/// not.
const STANDING_RATE: u32 = 15;
/// How long after the player last played, or the screen was last touched,
/// the display keeps its full rate: the gap between two tracks, the bar
/// fading in, a finger at work.
const STANDING_AFTER: Duration = Duration::from_millis(3000);

/// How long a frame lasts: the theme's period, or the standing one where
/// the screen is the display's own and nothing has asked for more since
/// `STANDING_AFTER`.
fn paced(period: Duration, ours: bool, quiet_for: Duration) -> Duration {
    if ours && quiet_for >= STANDING_AFTER {
        period.max(frame_period(STANDING_RATE))
    } else {
        period
    }
}

/// What lies over the theme on a frame: a calibration's target, a face.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct Over {
    target: bool,
    face: bool,
}

impl Over {
    fn any(self) -> bool {
        self.target || self.face
    }
}

/// What the window is given of a frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Show {
    /// What the theme changed.
    Changed,
    /// The whole picture.
    Whole,
    /// Nothing: the window holds this picture already.
    Kept,
}

/// What to show of a frame, from what lies over the theme now and what lay
/// over it on the frame before. The theme alone is shown by what changed.
/// Anything over it is shown whole, and so is the frame after it has gone,
/// so nothing of it is left behind; but where the same things lie over the
/// same picture, drawn the same (`standing`), the window holds the frame
/// already and is given nothing. A player standing still with a clock on
/// its screen then costs a frame a minute, not sixty a second.
/// The name a snapshot's files carry for a meter, `<stem>.png` and
/// `<stem>.thumb.png`: the meter's name, a slash in it made an underscore.
pub(crate) fn snapshot_stem(meter: &str) -> String {
    meter.replace('/', "_")
}

/// Whether a snapshot's meter is ready to be saved: a frame of it was
/// drawn, and it has stood for the settle time since its first one. Never
/// before a frame, however long the start took: a run whose settle time ran
/// out before its first frame used to save nothing and call itself done.
fn snapshot_ready(drawn_for: Option<Duration>, settle: Duration) -> bool {
    drawn_for.is_some_and(|stood| stood >= settle)
}

/// How long a snapshot waits for the first frame of a meter before it gives
/// that meter up.
const SNAPSHOT_FRAME_WITHIN: Duration = Duration::from_secs(20);

/// Whether a run tells the player which meter it shows: the display on the
/// player's own screen alone. Not a remote, whose meter is its own, and not
/// a headless run, which draws previews, a package or a frame for a file
/// and holds no screen.
fn says_what_it_shows(remote: bool, headless: bool) -> bool {
    !remote && !headless
}

fn show_of(over: Over, was: Over, standing: bool) -> Show {
    if over.any() {
        if over == was && standing && !over.target {
            Show::Kept
        } else {
            Show::Whole
        }
    } else if was.any() {
        Show::Whole
    } else {
        Show::Changed
    }
}

/// A pointer event of the window's as the controls and a face name it.
fn kind_of(kind: PointerKind) -> controls::PointerKind {
    match kind {
        PointerKind::Down => controls::PointerKind::Down,
        PointerKind::Move => controls::PointerKind::Move,
        PointerKind::Up => controls::PointerKind::Up,
    }
}

// The contract a face is written against, the same on a screen and in a
// browser, lives in the `overlay` crate; it is offered from here as it
// always was, so a face written against `glass::` reads as before.
pub use overlay::{face, Cover, Origin, Overlay, View, Wall};

/// The display with a face over it: the same arguments and environment as
/// `run`, the face drawn and asked as the loop goes.
pub fn run_with(args: Vec<String>, mut face: Option<Box<dyn Overlay>>) -> ExitCode {
    logline::init("glass");
    let mut once = false;
    let mut headless = false;
    let mut print_scene = false;
    let mut output: Option<String> = None;
    let mut record: Option<String> = None;
    let mut overrides = Overrides::default();
    let mut list = false;
    let mut snapshot: Option<String> = None;
    let mut thumb: Option<u32> = None;
    let mut settle_s: f32 = 4.0;
    let mut threads: Option<usize> = None;
    let mut remote: Option<String> = None;
    let mut remote_name: Option<String> = None;
    let mut cache: Option<String> = None;
    let mut config_file: Option<String> = None;
    let mut open_settings = false;
    let mut dev = false;
    let mut manager_port: u16 = intake::remote::DEFAULT_MANAGER_PORT;
    let mut tailor_to: Option<(u32, u32)> = None;
    let mut tailor_from: Option<(u32, u32)> = None;
    let mut tailor_out: Option<String> = None;
    let mut tailor_spectrum: Option<String> = None;
    let mut tailor_stretch = false;
    let mut package = false;
    // How many meters the package's preview tiles: nine, or every one.
    let mut package_tiles = package::TILES_MAX;
    let mut args = args.into_iter().skip(1).peekable();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--once" => once = true,
            "--headless" => headless = true,
            "--print" => print_scene = true,
            "--output" => match args.next() {
                Some(path) => output = Some(path),
                None => {
                    eprintln!("glass: --output needs a path");
                    return ExitCode::from(2);
                }
            },
            "--record" => match args.next() {
                Some(path) => record = Some(path),
                None => {
                    eprintln!("glass: --record needs a path");
                    return ExitCode::from(2);
                }
            },
            "--theme" => match args.next() {
                Some(theme) => overrides.theme = Some(theme),
                None => {
                    eprintln!("glass: --theme needs a folder name");
                    return ExitCode::from(2);
                }
            },
            "--meter" => match args.next() {
                Some(meter) => overrides.meter = Some(meter),
                None => {
                    eprintln!("glass: --meter needs a name, random, or a comma list");
                    return ExitCode::from(2);
                }
            },
            "--interval" => match args.next().and_then(|s| s.parse::<u32>().ok()) {
                Some(seconds) => overrides.interval = Some(seconds.max(1)),
                None => {
                    eprintln!("glass: --interval needs whole seconds");
                    return ExitCode::from(2);
                }
            },
            "--fps" => match args.next().and_then(|s| s.parse::<u32>().ok()) {
                Some(fps) => overrides.fps = Some(fps.clamp(1, 120)),
                None => {
                    eprintln!("glass: --fps needs a whole number");
                    return ExitCode::from(2);
                }
            },
            "--threads" => match args.next().and_then(|s| s.parse::<usize>().ok()) {
                Some(n) => threads = Some(n.clamp(1, 64)),
                None => {
                    eprintln!("glass: --threads needs a whole number");
                    return ExitCode::from(2);
                }
            },
            "--settle" => match args.next().and_then(|s| s.parse::<f32>().ok()) {
                Some(seconds) => settle_s = seconds.max(0.5),
                None => {
                    eprintln!("glass: --settle needs seconds");
                    return ExitCode::from(2);
                }
            },
            "--snapshot" => match args.next() {
                Some(dir) => snapshot = Some(dir),
                None => {
                    eprintln!("glass: --snapshot needs a directory");
                    return ExitCode::from(2);
                }
            },
            "--thumb" => match args.next().and_then(|s| s.parse::<u32>().ok()) {
                Some(width) => thumb = Some(width.clamp(16, 4096)),
                None => {
                    eprintln!("glass: --thumb needs a width in pixels");
                    return ExitCode::from(2);
                }
            },
            // A remote: of a player named here, found by discovery, or as its
            // configuration says when nothing follows.
            "--remote" => match args.peek() {
                Some(next) if !next.starts_with("--") => remote = args.next(),
                _ => remote = Some("auto".to_string()),
            },
            "--config" => match args.next() {
                Some(path) => config_file = Some(path),
                None => {
                    eprintln!("glass: --config needs a file");
                    return ExitCode::from(2);
                }
            },
            "--settings" => open_settings = true,
            "--dev" => dev = true,
            "--name" => match args.next() {
                Some(name) => remote_name = Some(name),
                None => {
                    eprintln!("glass: --name needs the name this display shows as");
                    return ExitCode::from(2);
                }
            },
            "--cache" => match args.next() {
                Some(dir) => cache = Some(dir),
                None => {
                    eprintln!("glass: --cache needs a directory");
                    return ExitCode::from(2);
                }
            },
            "--manager-port" => match args.next().and_then(|s| s.parse::<u16>().ok()) {
                Some(port) if port > 0 => manager_port = port,
                _ => {
                    eprintln!("glass: --manager-port needs a port number");
                    return ExitCode::from(2);
                }
            },
            "--list" => list = true,
            "--probe-graphics" => return probe::main(),
            // What this binary is: a display built with a face says the
            // face's name before this is reached.
            "--version" | "-V" => {
                println!("glass {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "--tailor" => match args.next().and_then(|s| tailor::parse_size(&s)) {
                Some(size) => tailor_to = Some(size),
                None => {
                    eprintln!("glass: --tailor needs a size, WIDTHxHEIGHT");
                    return ExitCode::from(2);
                }
            },
            "--from" => match args.next().and_then(|s| tailor::parse_size(&s)) {
                Some(size) => tailor_from = Some(size),
                None => {
                    eprintln!("glass: --from needs a size, WIDTHxHEIGHT");
                    return ExitCode::from(2);
                }
            },
            "--out" => match args.next() {
                Some(dir) => tailor_out = Some(dir),
                None => {
                    eprintln!("glass: --out needs a folder");
                    return ExitCode::from(2);
                }
            },
            "--spectrum" => match args.next() {
                Some(dir) => tailor_spectrum = Some(dir),
                None => {
                    eprintln!("glass: --spectrum needs a folder");
                    return ExitCode::from(2);
                }
            },
            "--stretch" => tailor_stretch = true,
            "--package" => package = true,
            "--tiles" => match args.next() {
                Some(word) if word == "all" => package_tiles = usize::MAX,
                Some(word) => match word.parse::<usize>() {
                    Ok(n) if n > 0 => package_tiles = n,
                    _ => {
                        eprintln!("glass: --tiles takes a count or all");
                        return ExitCode::from(2);
                    }
                },
                None => {
                    eprintln!("glass: --tiles takes a count or all");
                    return ExitCode::from(2);
                }
            },
            "--help" => {
                let ring = if cfg!(unix) {
                    "Reads the tap's ring under /dev/shm and the player's state."
                } else {
                    "Shows a player's meters as a remote display: glass --remote."
                };
                println!(
                    "glass [--once] [--headless] [--print] [--output frame.png|frame.ppm] [--record step.json]\n      \
                     [--theme FOLDER] [--meter NAME|random|a,b,c] [--interval SECONDS] [--fps N] [--threads N]\n      \
                     [--list] [--probe-graphics] [--snapshot DIR [--settle SECONDS] [--thumb WIDTH]]\n      \
                     [--tailor WxH --theme FOLDER|NAME [--out DIR] [--spectrum FOLDER] [--from WxH] [--stretch]] [--package]\n      \
                     [--remote [HOST|discover] [--name NAME] [--cache DIR] [--config FILE] [--manager-port N] [--settings]] [--dev]\n\
                     {ring}\n\
                     A window opens when a screen is there (DISPLAY on Linux). --headless skips it.\n\
                     --output writes every frame as a PNG or PPM and still rasters.\n\
                     --record writes the skin, input and scene of each step as JSON.\n\
                     --theme, --meter, --interval and --fps stand in for the installed configuration's values.\n\
                     --threads N paints every frame on N threads; by default a frame takes from one thread up to one a core as it needs.\n\
                     --list prints the installed themes and their meters.\n\
                     --probe-graphics says, as one line of JSON, whether this system can draw on a screen without\n\
                       an X server: the screen's card, a GBM device, the EGL vendor's library, an EGL display and\n\
                       its initialising, step by step, with the loader's own words where one fails. Nothing is drawn.\n\
                     --tailor writes a copy of a theme and its spectrum twin at another size under --out (the working folder\n\
                       without it): one scale factor and the theme centred, or --stretch to the screen's shape.\n\
                     --package writes a theme (or the cut just made) as the catalogue takes it: the meters snapshotted\n\
                       for --settle seconds each into one preview (the first nine, or --tiles all for every one),\n\
                       and DIR/<name>.zip with the theme, its twin and the preview.\n\
                     --snapshot shows each meter of the theme (or of the --meter list) for --settle seconds\n\
                     and writes DIR/<theme>/<meter>.png, then leaves.\n\
                     --thumb writes DIR/<theme>/<meter>.thumb.png beside each snapshot, WIDTH pixels wide.\n\
                     --remote shows a player's meters from here: its configuration, theme, fonts and icons\n\
                     are brought into a home under --cache, the frames come over the network, and the\n\
                     display follows the player's theme or shows one of its own. HOST adds that player,\n\
                     discover listens for players, and nothing after --remote runs as the remote's\n\
                     configuration says. The remote's settings page is served on its own port; --config\n\
                     names the configuration file, and --settings opens the page in a browser (of a remote\n\
                     already running, or of the one this starts).\n\
                     --dev opens a window at the theme's exact size, with a title bar naming the theme and the\n\
                     meter on show, to move about a desktop while a theme is reviewed; nothing is saved."
                );
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("glass: unknown argument {other}");
                return ExitCode::from(2);
            }
        }
    }

    let run = Run {
        once,
        headless,
        print_scene,
        output,
        record,
        overrides,
        snapshot,
        thumb,
        settle_s,
        threads,
        cache,
        manager_port,
        dev,
    };
    if let Some(target) = remote {
        return remote::run::remote_main(
            run,
            &target,
            remote_name,
            config_file.as_deref(),
            open_settings,
            &mut face,
        );
    }
    intake::set_overrides(run.overrides.clone());
    // A package, of the theme as it is or of the cut made first: the
    // display snapshots the meters headless, then the preview and the zip.
    let mut package_of: Option<(std::path::PathBuf, Option<std::path::PathBuf>)> = None;
    if let Some(to) = tailor_to {
        let Some(theme) = run.overrides.theme.as_deref() else {
            eprintln!("glass: --tailor needs --theme, a theme folder or an installed theme's name");
            return ExitCode::from(2);
        };
        let theme_dir = if std::path::Path::new(theme).is_dir() {
            std::path::PathBuf::from(theme)
        } else {
            match intake::installed_theme_dir(theme) {
                Some(dir) => dir,
                None => {
                    eprintln!("glass: {theme}: not a folder, nor an installed theme");
                    return ExitCode::from(2);
                }
            }
        };
        let out = tailor_out.clone().unwrap_or_else(|| ".".to_string());
        let job = tailor::Job {
            theme: theme_dir,
            spectrum: tailor_spectrum.map(std::path::PathBuf::from),
            from: tailor_from,
            to,
            out: std::path::PathBuf::from(out),
            stretch: tailor_stretch,
        };
        match tailor::run(&job) {
            Ok(report) => {
                for folder in &report.folders {
                    println!("{}", folder.display());
                }
                println!(
                    "glass: {} cut to {}x{}: {} pictures resampled",
                    report.name, to.0, to.1, report.pictures
                );
                for warning in &report.warnings {
                    eprintln!("glass: {warning}");
                }
                if !package {
                    return ExitCode::SUCCESS;
                }
                package_of = Some((report.folders[0].clone(), report.folders.get(1).cloned()));
            }
            Err(why) => {
                eprintln!("glass: {why}");
                return ExitCode::from(1);
            }
        }
    } else if package {
        let Some(theme) = run.overrides.theme.as_deref() else {
            eprintln!(
                "glass: --package needs --theme, a theme folder or an installed theme's name"
            );
            return ExitCode::from(2);
        };
        let theme_dir = if std::path::Path::new(theme).is_dir() {
            std::path::PathBuf::from(theme)
        } else {
            match intake::installed_theme_dir(theme) {
                Some(dir) => dir,
                None => {
                    eprintln!("glass: {theme}: not a folder, nor an installed theme");
                    return ExitCode::from(2);
                }
            }
        };
        package_of = Some((theme_dir, tailor_spectrum.map(std::path::PathBuf::from)));
    }
    if let Some((theme_dir, twin)) = package_of {
        let out = std::path::PathBuf::from(tailor_out.unwrap_or_else(|| ".".to_string()));
        let theme_dir = std::fs::canonicalize(&theme_dir).unwrap_or(theme_dir);
        let name = theme_dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "theme".into());
        let work = out.join(format!(".package-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&work);
        // The snapshots: the session on this theme, headless, every meter.
        let mut shooting = Run {
            headless: true,
            snapshot: Some(work.to_string_lossy().into_owned()),
            thumb: None,
            overrides: Overrides {
                theme: Some(theme_dir.to_string_lossy().into_owned()),
                meter: None,
                ..run.overrides.clone()
            },
            ..run
        };
        shooting.once = false;
        let code = match session(&shooting, None, &mut None, &mut None) {
            Outcome::Exit(code) => code,
            Outcome::Reload(_) => ExitCode::SUCCESS,
        };
        if code != ExitCode::SUCCESS {
            let _ = std::fs::remove_dir_all(&work);
            return code;
        }
        let result = package::build(
            &name,
            &theme_dir,
            twin.as_deref(),
            &work.join(&name),
            &out,
            package_tiles,
        );
        let _ = std::fs::remove_dir_all(&work);
        return match result {
            Ok(zip) => {
                println!("{}", zip.display());
                println!("glass: {name} packaged for the catalogue");
                ExitCode::SUCCESS
            }
            Err(why) => {
                eprintln!("glass: {why}");
                ExitCode::from(1)
            }
        };
    }
    if list {
        // Written through a lock so a closed pipe (`| head`) ends the listing quietly.
        use std::io::Write;
        let out = std::io::stdout();
        let mut out = out.lock();
        for (theme, meters) in intake::installed_themes() {
            if writeln!(out, "{theme}").is_err() {
                return ExitCode::SUCCESS;
            }
            for meter in meters {
                if writeln!(out, "  {meter}").is_err() {
                    return ExitCode::SUCCESS;
                }
            }
        }
        return ExitCode::SUCCESS;
    }
    // A snapshot is a picture of the theme: a face is not laid over it.
    if run.snapshot.is_some() {
        face = None;
    }
    match session(&run, None, &mut None, &mut face) {
        Outcome::Exit(code) => code,
        Outcome::Reload(_) => ExitCode::SUCCESS,
    }
}

/// One session of the display: a theme's meters shown from a source until
/// the window closes, the player says stop, or (on a remote) the theme or
/// the settings change and a session starts again. A remote's window is
/// handed in and kept between sessions.
/// The face's settings as the player hands them, with a remote's own word
/// on the bar of controls laid over where it has one: the look's
/// `buttons.show` stands unless this remote says shown or hidden.
fn face_keys_with_remote<'a>(
    face: &'a std::collections::BTreeMap<String, String>,
    remote: Option<&RemoteSession>,
) -> std::borrow::Cow<'a, std::collections::BTreeMap<String, String>> {
    match remote.and_then(|r| r.app.buttons().over_look()) {
        Some(word) => {
            let mut keys = face.clone();
            keys.insert("buttons.show".to_string(), word.to_string());
            std::borrow::Cow::Owned(keys)
        }
        None => std::borrow::Cow::Borrowed(face),
    }
}

/// The bar of controls as composed for a remote, in words for its Status
/// panel and the journal: shown or hidden, and whose word that was.
fn controls_word(
    keys: &std::collections::BTreeMap<String, String>,
    remote: Option<&RemoteSession>,
) -> String {
    let own = remote.and_then(|r| r.app.buttons().over_look()).is_some();
    let shown = match keys
        .get("buttons.show")
        .map(|v| v.trim().to_ascii_lowercase())
    {
        Some(v) if matches!(v.as_str(), "off" | "false" | "0" | "no" | "hidden") => "hidden",
        _ => "shown",
    };
    format!(
        "{shown}, {}",
        if own {
            "this remote's word"
        } else {
            "the look's word"
        }
    )
}

/// The clock a face is handed, in milliseconds: one for as long as the
/// display runs, and never a session's own. A remote display shows session
/// after session with the one face, which reads what it kept (when its bar
/// came, when it is to leave) against the clock: begun again at nothing,
/// a bar that was there would be drawn with nothing of it showing until
/// the new clock had come as far as the old.
fn face_clock_ms() -> u64 {
    static BEGAN: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    BEGAN.get_or_init(Instant::now).elapsed().as_millis() as u64
}

fn session(
    run: &Run,
    mut remote: Option<&mut RemoteSession>,
    window: &mut Option<(WindowOptions, Surface)>,
    face: &mut Option<Box<dyn Overlay>>,
) -> Outcome {
    let Run {
        once,
        headless,
        print_scene,
        output,
        record,
        overrides,
        snapshot,
        thumb,
        settle_s,
        threads,
        ..
    } = run;
    let (once, headless, print_scene, thumb, settle_s, threads) =
        (*once, *headless, *print_scene, *thumb, *settle_s, *threads);
    // A snapshot walks the meters in turn; the first stands in for the
    // configuration's meter so the rotation below stays still.
    let snapshot_names: Vec<String> = match (snapshot, &overrides.meter) {
        (Some(_), Some(meter)) if meter != "random" => meter
            .split(',')
            .map(|m| m.trim().to_string())
            .filter(|m| !m.is_empty())
            .collect(),
        (Some(_), _) => intake::installed_meter_names(),
        (None, _) => Vec::new(),
    };
    if snapshot.is_some() {
        match snapshot_names.first() {
            Some(first) => intake::set_overrides(Overrides {
                meter: Some(first.clone()),
                ..overrides.clone()
            }),
            None => {
                eprintln!("glass: --snapshot found no meters in the theme");
                return Outcome::Exit(ExitCode::from(2));
            }
        }
    }
    let mut snapshot_index = 0usize;
    let mut snapshot_last: Option<Frame> = None;
    // When the meter on show was first drawn, and how many pictures the
    // run has written: one that wrote none ends in failure, said.
    let mut snapshot_drawn: Option<Instant> = None;
    let mut snapshot_written = 0usize;
    let settle = Duration::from_secs_f32(settle_s);
    // A theme in random or list mode moves to its next meter on the timer,
    // or with the next title when the player says so.
    let mut selector = Selector::new(intake::installed_rotation());
    let mut skin = match selector.next() {
        Some(name) => intake::installed_skin_named(Some(&name)),
        None => intake::installed_skin(),
    };
    // The player's own display opens no window on a theme that cannot be
    // drawn: the screen stays whoever's it was, the kiosk's, and the
    // plugin says why. A remote shows its status screen without a theme,
    // and the face has pages of its own.
    if remote.is_none() && face.is_none() {
        if let Some(why) = intake::theme_missing(&skin) {
            eprintln!("glass: no theme to show: {why}");
            return Outcome::Exit(ExitCode::from(NO_THEME_EXIT));
        }
    }
    let mut source = match remote.as_deref_mut() {
        None => TapSource::installed().with_skin(&skin),
        Some(remote) => match remote.source(&skin) {
            Ok(source) => source,
            Err(err) => {
                eprintln!("glass: {err}");
                return Outcome::Exit(ExitCode::from(1));
            }
        },
    };
    // The display on the player's own screen says which meter it shows, so
    // the remotes and the browser views that follow the player show the
    // same one. A remote says nothing, and neither does a run that draws
    // for no screen: the Manager's previews and the packager walk a theme's
    // meters headless, and the player took each for the meter on show.
    let reports = says_what_it_shows(remote.is_some(), headless);
    let theme_folder = std::path::Path::new(&skin.theme_dir)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    // A remote showing the player's meter does not rotate on its own.
    let mirroring = remote.as_deref().is_some_and(|r| r.follow && r.same_meter);
    // A meter stepped to by hand is told to the player: by its own display
    // always, by a remote that shows the player's meter where the player
    // is one that takes the word.
    let steps_told = remote
        .as_deref()
        .is_none_or(|r| mirroring && r.player_takes_steps());
    // Why a session starts again, when it does.
    let mut reload: Option<&'static str> = None;
    let frame_rate = intake::installed_frame_rate();
    let started = Instant::now();
    // GLASS_PROFILE prints where each frame's time goes, averaged over 60 frames, and what is kept in memory.
    let profiling = env::var_os("GLASS_PROFILE").is_some();
    // A frame is painted in row bands across the cores when it needs them:
    // from one thread up to one per core, at most eight. --threads fixes the count.
    let (threads, adaptive) = match threads {
        Some(fixed) => (fixed, None),
        None => (
            thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1)
                .min(8),
            Some(frame_rate),
        ),
    };
    // Painting time added for a bench, to see the painters and the governor
    // work on any machine.
    let bench_delay = env::var("GLASS_BENCH_DELAY_MS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .map(Duration::from_millis);
    let mut motion = Motion::new(threads, adaptive);
    motion.bench_delay = bench_delay;
    let mut period = frame_period(frame_rate);
    // The governor lowers the rate when frames keep overrunning with the
    // painters at their most; not for a snapshot, a single frame, or a
    // rate asked for on the command line.
    let governing =
        !once && snapshot.is_none() && overrides.fps.is_none() && intake::installed_governor();
    let mut governor = governor::Governor::new(frame_rate, governing, started.elapsed());
    if reports {
        source.report_showing(&theme_folder, &skin.name, governor.target());
    }
    logline::say!(
        Info,
        "display",
        "frame.rate={frame_rate} size={}x{} theme={} meter={} threads={threads}{} governor={}",
        skin.width,
        skin.height,
        if skin.theme_dir.is_empty() {
            "none"
        } else {
            &skin.theme_dir
        },
        skin.name,
        if adaptive.is_some() { " as needed" } else { "" },
        if governing { "on" } else { "off" }
    );
    let mut assets = MeterAssets::load(&skin);
    logline::say!(
        Info,
        "display",
        "interactive controls {}",
        match (skin.run.interactive, interactive_now(&skin)) {
            (InteractiveMode::On, _) => "on for every theme",
            (InteractiveMode::Off, _) => "off for every theme",
            (InteractiveMode::Theme, true) => "on, as the theme says",
            (InteractiveMode::Theme, false) => "off, as the theme says",
        }
    );
    logline::say!(
        Verbose,
        "display",
        "fonts loaded {} of 5",
        assets.fonts.loaded()
    );
    if profiling {
        println!(
            "glass: memory kept for the meter: {}",
            memory_line(&assets.memory())
        );
    }
    // The engine fades the first frame in when the player asks for a start
    // animation, and every later meter in; a lock file shared with the
    // player's own engine keeps two starts within the fade's time from fading twice.
    let mut did_fade_in = false;
    let loaded_ms = started.elapsed().as_millis() as u64;
    if skin.transition.at_start
        && skin.transition.fade
        && fade_lock_free(skin.transition.duration_s)
    {
        motion.fade.begin_in(
            loaded_ms,
            skin.transition.duration_s,
            skin.transition.white,
            skin.transition.opacity,
        );
        did_fade_in = true;
    }
    motion.ramp.begin(loaded_ms);
    let mut switched_at = Instant::now();
    let mut last_title: Option<String> = None;
    let mut profile_sum: Vec<(&'static str, u64)> = Vec::new();
    let mut profile_loop = [0u64; 4];
    let mut profile_painted = 0u64;
    let mut profile_boxes = 0u64;
    let mut profile_frames = 0u32;
    // The longest of the sixty frames, from its start to its showing: an
    // average hides a loop that stood still for a moment.
    let mut profile_longest = 0u64;
    let mut profile_window = Instant::now();
    // Every picture the scene names, decoded once per file and box.
    let mut pictures = Pictures::default();
    // A screen is there when the machine has one, when a display is set,
    // or when the settings name a driver that needs no display server.
    let show_window = (screen_available()
        || screen_given().is_some()
        || skin.run.driver == lead::ScreenDriver::KmsDrm)
        && !headless;
    let write_file = output.is_some() || snapshot.is_some();
    let serving_remote = false;
    // The window: the player's is full screen at the theme's size; a
    // remote's is as its settings say, and stays up between sessions when
    // those settings hold, following the theme's size.
    if show_window {
        let mut options = match remote.as_deref() {
            Some(remote) => remote.window_options(),
            None => WindowOptions {
                // `position.type = fit`: the theme scaled to the screen, its
                // shape kept; a share of its size below 100 shows it smaller
                // instead, never fitted.
                fit: skin.run.fit && skin.run.scale >= 100,
                // `position.scale`, `position.place`, `position.margin.*`:
                // the share, where it sits, how far off the edges.
                scale: skin.run.scale,
                anchor: pane::Anchor::parse(skin.run.place.name()).unwrap_or_default(),
                margins: pane::Margins {
                    top: skin.run.margins[0],
                    right: skin.run.margins[1],
                    bottom: skin.run.margins[2],
                    left: skin.run.margins[3],
                },
                // `screen.driver` and `screen.rotation`: what draws, and the
                // picture turned on a screen no X server turns.
                driver: skin.run.driver.sdl_name().map(str::to_string),
                // The turn is the display's own only on a screen that is its
                // own; under a kiosk's X the server turns the screen, and
                // this stays 0.
                rotation: if screen_is_ours(&skin.run.driver) {
                    skin.run.rotation.degrees()
                } else {
                    0
                },
                // `screen.pointer.shown`: the pointer, as the plugin resolved it.
                pointer: skin.run.pointer,
                ..WindowOptions::default()
            },
        };
        if run.dev {
            options.mode = WindowMode::Windowed;
            options.fit = false;
            options.pointer = true;
            options.keys = true;
            options.title = dev_title(&theme_folder, &skin.name, skin.width, skin.height);
        }
        // The same window serves when only its title differs.
        let kept = matches!(
            window.as_ref(),
            Some((known, _)) if WindowOptions { title: options.title.clone(), ..known.clone() } == options
        );
        if kept {
            if let Some((known, surface)) = window.as_mut() {
                if known.title != options.title {
                    surface.set_title(&options.title);
                    known.title = options.title.clone();
                }
                if let Err(err) = surface.fit_to(skin.width, skin.height) {
                    eprintln!("glass: {err}");
                    return Outcome::Exit(ExitCode::from(1));
                }
            }
        } else {
            *window = None;
            match Surface::open_with(skin.width, skin.height, &options) {
                Ok(mut surface) => {
                    if remote.is_none() && !skin.run.centered {
                        surface.place_at(skin.run.x, skin.run.y);
                    }
                    // `GLASS_GRAB=PATH`: the window's pixels written once,
                    // after the first frames have settled, so a screen with
                    // no X server can be looked at from a terminal;
                    // `GLASS_GRAB_AFTER=N` waits N frames rather than thirty,
                    // to look at the screen later in a run.
                    if let Some(path) = env::var_os("GLASS_GRAB").filter(|v| !v.is_empty()) {
                        let after = env::var("GLASS_GRAB_AFTER")
                            .ok()
                            .and_then(|v| v.trim().parse::<u32>().ok())
                            .unwrap_or(30);
                        surface.grab_after(after, std::path::PathBuf::from(path));
                    }
                    if let Some(remote) = remote.as_deref() {
                        remote::run::note_window(&remote.app, &surface);
                    }
                    *window = Some((options, surface));
                }
                Err(err) => {
                    eprintln!("glass: {err}");
                    return Outcome::Exit(ExitCode::from(1));
                }
            }
        }
    } else {
        *window = None;
    }
    let mut surface: Option<&mut Surface> = window.as_mut().map(|(_, surface)| surface);
    let mut window_fit_due = Duration::from_secs(2);
    // The run flag: the player stands it up while it runs, the plugin takes
    // it down to stop the player. A touch, when the theme wants one, leaves
    // the dismiss marker the launcher named so the plugin re-arms its timeout.
    let running_for_plugin = !once && show_window && remote.is_none();
    if running_for_plugin {
        let _ = std::fs::write(RUN_FLAG, b"");
        #[cfg(unix)]
        let _ = std::fs::set_permissions(
            RUN_FLAG,
            std::os::unix::fs::PermissionsExt::from_mode(0o777),
        );
    }
    let mut run_flag_checked = Instant::now();
    let mut leave: Option<&'static str> = None;
    // The theme went while the display ran: it leaves, and says so by its exit.
    let mut no_theme = false;
    // The controls' composition as last said to a remote's status.
    let mut controls_said: Option<String> = None;
    // A picture of the screen was asked: the next frame goes up whole, so
    // the grab comes at once on a screen that stands still.
    let mut grab_whole = false;
    // What lay over the theme on the frame before this one.
    let mut was_over = Over::default();
    // The album art blurred behind a theme that leaves part of the screen
    // bare, when the player asks for it, or a remote for itself: made once
    // per track and screen size. A remote's page says which it got.
    let mut backdrop = expose::Backdrop::default();
    let mut backdrop_said: Option<String> = None;
    // The picture of a video file the player plays, under the theme: the
    // harness flag for now; the plugin's switch when it ships.
    #[cfg(not(target_os = "android"))]
    let movie_forced = env::var_os("GLASS_VIDEO").is_some();
    #[cfg(not(target_os = "android"))]
    let mut movie: Option<video::Video> = None;
    #[cfg(not(target_os = "android"))]
    let mut movie_probed: Option<String> = None;
    #[cfg(not(target_os = "android"))]
    let mut movie_delay_ms: u32 = video::DEFAULT_DELAY_MS;
    // Whether the player was told of a movie, so it is told when none is.
    #[cfg(not(target_os = "android"))]
    let mut movie_told = false;
    #[cfg(not(target_os = "android"))]
    let mut movie_word: Option<String> = None;
    // The movie at the whole screen after a tap in its box, and the tap's
    // detector; the blurred copy behind the letterbox is made about once a
    // second while it is full. The Android app shows no movie: there the
    // picture is never at the whole screen, and what asks reads false.
    #[cfg(not(target_os = "android"))]
    let mut movie_full = false;
    #[cfg(target_os = "android")]
    let movie_full = false;
    #[cfg(not(target_os = "android"))]
    let mut movie_tap = movietap::MovieTap::default();
    #[cfg(not(target_os = "android"))]
    let mut movie_blurred_at: Option<Instant> = None;
    // On a remote: why the film the player plays cannot be shown here (the
    // decoder missing, the file not opening), drawn in the movie's box so
    // the screen says it rather than standing empty; none while it shows.
    // The Android app opens no film, so it has none to miss.
    #[cfg(not(target_os = "android"))]
    let mut movie_missing: Option<String> = None;
    #[cfg(target_os = "android")]
    let movie_missing: Option<String> = None;
    let mut missing_was = false;
    let mut missing_panel: Option<remote::exit::MissingPanel> = None;
    // The panel's power: the player's word, the face's idle black, a touch.
    let mut screen = screen::ScreenPower::default();
    let mut wake_screen = false;
    // A remote's way out by touch alone: a finger held still opens a page
    // of the display's own, drawn on a copy of the frame while it is open.
    let mut exit = remote::exit::ExitTouch::default();
    let mut exit_frame: Frame;
    let mut exit_was_drawing = false;
    // The hint of the way out for the first seconds after the remote
    // starts, across the sessions a sync or a change of theme starts anew,
    // and gone for good at the first touch.
    static HINT_UNTIL: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    static HINT_SEEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if remote.is_some() && !HINT_SEEN.load(std::sync::atomic::Ordering::Acquire) {
        exit.hint_until_at(*HINT_UNTIL.get_or_init(|| Instant::now() + remote::exit::HINT_FOR));
    }
    // When the player last played or the screen was last touched: past it
    // the display on a screen of its own slows to the standing rate.
    let mut active_at = Instant::now();
    // The face over the picture, on its copy kept from frame to frame: the
    // same laying as in a browser's page.
    let mut laid = Laid::default();
    // Switch the panel: off, one black frame goes up first, so a panel that
    // only goes dark is dark and one switched off comes back to black; on,
    // the next frame is drawn whole. The player hears the state either way.
    macro_rules! switch_screen {
        ($on:expr) => {{
            let on: bool = $on;
            if let Some(window) = surface.as_mut() {
                if !on {
                    let (w, h) = (skin.width.max(1), skin.height.max(1));
                    let black = Frame {
                        blend: expose::Blend::Normal,
                        width: w,
                        height: h,
                        rgba: [0u8, 0, 0, 255].repeat((w * h) as usize),
                    };
                    let whole = [Rect { x: 0, y: 0, w, h }];
                    let _ = window.show(&black, &whole);
                } else {
                    motion.repaint();
                }
                let power = window.set_power(on);
                logline::say!(
                    Info,
                    "display",
                    "screen {} by {}",
                    if power.on { "on" } else { "off" },
                    power.by_name()
                );
                source.report_screen(
                    power.on,
                    power.by_name(),
                    window.brightness(),
                    screen_is_ours(&skin.run.driver),
                );
            }
        }};
    }
    // Move to another meter of the theme: its skin and pictures start afresh,
    // the motion too but for the turn of the record and the reels, and the
    // changer's mechanism, which carries on where it stands.
    macro_rules! switch_meter {
        ($name:expr) => {{
            let name: String = $name;
            skin = intake::installed_skin_named(Some(&name));
            if remote.is_none() && face.is_none() {
                if let Some(why) = intake::theme_missing(&skin) {
                    eprintln!("glass: no theme to show: {why}");
                    no_theme = true;
                    leave = Some("no theme to show");
                }
            }
            source.set_skin(&skin);
            assets = MeterAssets::load(&skin);
            pictures.clear();
            motion = Motion::carrying_turn(threads, adaptive, std::mem::take(&mut motion));
            motion.bench_delay = bench_delay;
            let now = started.elapsed().as_millis() as u64;
            if skin.transition.fade && fade_lock_free(skin.transition.duration_s) {
                motion.fade.begin_in(
                    now,
                    skin.transition.duration_s,
                    skin.transition.white,
                    skin.transition.opacity,
                );
                did_fade_in = true;
            }
            motion.ramp.begin(now);
            switched_at = Instant::now();
            logline::say!(Info, "display", "meter={name}");
            governor.reset(started.elapsed());
            period = frame_period(frame_rate);
            if reports {
                source.report_showing(&theme_folder, &skin.name, governor.target());
            }
            if run.dev {
                if let Some(s) = surface.as_mut() {
                    s.set_title(&dev_title(
                        &theme_folder,
                        &skin.name,
                        skin.width,
                        skin.height,
                    ));
                }
            }
        }};
    }

    // A step to another meter asked for by a tap; taken at the top of a frame.
    let mut meter_step: Option<i8> = None;
    // A bar being dragged: its value follows the finger until it lifts.
    let mut touch = Touch::new();
    // A calibration of the touch panel, while the plugin asks for one.
    let mut calibration: Option<Calibration> = None;
    // The screen is ours when the display draws on it itself, by the driver
    // key or by the launcher's word when the key is Auto, or when the
    // launcher says the X server is there for the display alone.
    let screen_ours = screen_is_ours(&skin.run.driver);
    // A face on a remote has the window as it has a screen of the display's
    // own: it shows its clock while the player stands still over the theme,
    // as on the player, and a touch beside it does nothing.
    let remote_face = remote.is_some() && face.is_some();
    // A backlight on its way to a brightness the player asked with a fade,
    // stepped a level a frame; reported once it has arrived.
    let mut backlight_fade: Option<screen::BacklightFade> = None;
    loop {
        let frame_started = Instant::now();
        // A step by hand, from a theme's own button or the face's arrows:
        // the meter beside the one on show by the one rule, and the player
        // told, so that where one meter is set that one moves with it and
        // the player's own screen and every view that follows it show it.
        // A remote that keeps a meter of its own steps for itself alone.
        if let Some(step) = meter_step.take() {
            let theme = intake::installed_meter_names();
            if let Some(name) = selector.step(&skin.name, i32::from(step), &theme) {
                switch_meter!(name.clone());
                if steps_told {
                    source.command(&intake::Command::with("meter", serde_json::json!(name)));
                }
            }
        }
        // The plugin asks the player's own screen for a meter by name (a
        // button pressed in a browser view): shown when the theme has it.
        if remote.is_none() {
            if let Some(meter) = source.take_show() {
                if meter != skin.name && intake::installed_meter_names().contains(&meter) {
                    selector.shown(&meter);
                    switch_meter!(meter);
                }
            }
        }
        // A remote says whether it has a link to its player: without one
        // the source says that nothing plays, and a face says so with a
        // mark and offers nothing that commands the player.
        if let Some(remote) = remote.as_deref_mut() {
            remote.link_tick(&mut source);
        }
        let mut input = source.poll();
        // A remote that keeps a theme of its own answers the face's
        // gallery of themes for itself: the one on show is its own, and a
        // folder's themes are its own list.
        if let Some(remote) = remote.as_deref_mut() {
            remote.themes_tick(&mut source, &mut input, &skin.name);
            // And says whether its sheet offers the player's own page.
            input.player_page = remote.player_page_offered();
        }
        // The picture of a video file the player plays, where the switch is
        // on and the meter on show gives it a box.
        #[cfg(not(target_os = "android"))]
        let movie_wanted = (skin.run.movie || movie_forced) && skin.video.is_some();
        #[cfg(not(target_os = "android"))]
        if !movie_wanted {
            movie = None;
            movie_probed = None;
            movie_missing = None;
        }
        #[cfg(not(target_os = "android"))]
        if movie_wanted {
            // The file the player plays, where it is one on this machine; on
            // a remote display the player serves it, and its movie line
            // names the path under its manager.
            let uri = input.metadata.uri.as_str();
            let playing = input.metadata.status == "play" || input.metadata.status == "pause";
            let served = remote.is_some();
            let path = if served {
                match (intake::manager_base(), input.movie.as_ref()) {
                    (Some(base), Some(line)) if playing && line.on && !line.url.is_empty() => {
                        format!("{base}{}", line.url)
                    }
                    _ => String::new(),
                }
            } else if playing && uri.starts_with("mnt/") {
                format!("/{uri}")
            } else {
                String::new()
            };
            if path.is_empty() {
                // The player stopped: the picture goes, and so does the
                // memory of the file as probed, so the same file played
                // again is opened again (it stayed shut until another file
                // came, from the first release of the movie to 0.11.36).
                movie = None;
                movie_probed = None;
                movie_missing = None;
            } else if movie.as_ref().is_none_or(|m| m.file() != path)
                && movie_probed.as_deref() != Some(path.as_str())
            {
                movie = None;
                movie_probed = Some(path.clone());
                movie_missing = None;
                // The lead as the meters have it; the delay the last movie
                // measured on this player, else the measured default; the
                // harness may name either.
                let lead_ms = env::var("GLASS_VIDEO_LEAD_MS")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(skin.run.lead_ms);
                // The player's own delay setting fixes it; else the last
                // measured, the default until then. A remote takes the
                // player's word as it stands: the room's sound is the
                // player's, and the remote measures nothing of its own.
                let served_delay = input.movie.as_ref().map(|l| l.delay_ms).filter(|d| *d > 0);
                let fixed = skin.run.delay_ms > 0 || served;
                let delay_ms = env::var("GLASS_VIDEO_DELAY_MS")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(if served {
                        served_delay.unwrap_or(video::DEFAULT_DELAY_MS)
                    } else if fixed {
                        skin.run.delay_ms
                    } else {
                        movie_delay_ms
                    });
                match video::probe(&path) {
                    Ok(Some(probe)) => {
                        logline::say!(
                            Info,
                            "video",
                            "{path}: {}x{} at {:.3} fps",
                            probe.width,
                            probe.height,
                            probe.fps
                        );
                        // The box's size on the screen, for the decoder to
                        // give the picture no larger than it; none before
                        // the window is up, which is the file's own size.
                        let target = surface
                            .as_ref()
                            .and_then(|w| w.video_box_pixels())
                            .zip(skin.video.as_ref())
                            .map(|((w, h), v)| (w, h, v.scale == lead::Scale::Cover));
                        let clock = if served {
                            video::Clock::fed()
                        } else {
                            video::Clock::start()
                        };
                        movie = Some(video::Video::open_with(
                            &path, probe, lead_ms, delay_ms, fixed, target, clock,
                        ));
                    }
                    Ok(None) => logline::say!(Verbose, "video", "{path}: no video stream"),
                    Err(e) => {
                        logline::say!(Warn, "video", "{path}: {e}");
                        // A remote says so in the box: the words name what
                        // is missing where the probe never started.
                        if served {
                            // A prober that could not be run, by whichever words the
                            // start gave (not found on the path, no such file).
                            let no_decoder = e.contains("did not start")
                                || e.contains("not found")
                                || e.contains("No such file");
                            movie_missing = Some(if no_decoder {
                                "No decoder ran on this machine: install the remote again from the release archive, which carries the decoder beside the display, or install ffmpeg (with ffprobe) on the path, and start the remote again.".to_string()
                            } else {
                                format!("The film could not be opened here: {e}")
                            });
                        }
                    }
                }
            }
        }
        // A remote plays the player's sound here when asked: the listener
        // and the output follow the switch and the player's word.
        if let Some(remote) = remote.as_deref_mut() {
            remote.play_here_tick(&mut source, input.play_here.served);
        }
        // The face's commands go the way the theme's buttons go; Play
        // here's are a remote's own and stay here, and so are its words
        // about themes on a remote that keeps a theme of its own, and its
        // word for the player's page.
        if let Some(face) = face.as_deref_mut() {
            for command in face.commands() {
                if let Some(remote) = remote.as_deref_mut() {
                    if remote.play_here_command(&command)
                        || remote.theme_command(&command)
                        || remote.player_page_command(&command)
                    {
                        continue;
                    }
                }
                // The face's arrows on the meters are the display's to
                // carry out, as a theme's own buttons are: a step at the
                // top of the next frame.
                match command.name.as_str() {
                    "meter.next" => meter_step = Some(1),
                    "meter.previous" => meter_step = Some(-1),
                    _ => {
                        source.command(&command);
                    }
                }
            }
        }
        // A touch on a panel that is off woke it last frame.
        if std::mem::take(&mut wake_screen) {
            if let Some(on) = screen.touched() {
                switch_screen!(on);
            }
        }
        // The panel's power: the player's word first, the face's after. A
        // player's line is answered with the state whatever it changed, so
        // a bare ask tells, and a player that connects anew hears.
        // The player asks for a picture of the screen: the window's pixels
        // as shown, written at the next show.
        if let Some(path) = source.take_grab() {
            if let Some(window) = surface.as_mut() {
                window.grab_after(1, std::path::PathBuf::from(path));
                grab_whole = true;
            }
        }
        if let Some(request) = source.take_screen() {
            if let (Some(level), Some(window)) = (request.brightness, surface.as_mut()) {
                // With a fade, from where the backlight stands over the time
                // asked, a level a frame; without, at once. A new word ends
                // the fade before it.
                backlight_fade = None;
                match (request.fade_ms, window.brightness()) {
                    (ms, Some((from, max))) if ms > 0 && from != level.min(max) => {
                        let now_ms = started.elapsed().as_millis() as u64;
                        backlight_fade = Some(screen::BacklightFade::new(
                            from,
                            level.min(max),
                            now_ms,
                            ms as u64,
                        ));
                        logline::say!(
                            Info,
                            "display",
                            "screen: backlight from {from} to {} over {ms} ms",
                            level.min(max)
                        );
                    }
                    _ => {
                        if window.set_brightness(level).is_none() {
                            logline::say!(
                                Info,
                                "display",
                                "screen: no backlight to set at {level}"
                            );
                        }
                    }
                }
            }
            if request.power.is_some() || request.toggle {
                backlight_fade = None;
            }
            match screen.by_player(&request) {
                Some(on) => switch_screen!(on),
                None => {
                    if let Some(window) = surface.as_mut() {
                        let power = window.power();
                        source.report_screen(
                            power.on,
                            power.by_name(),
                            window.brightness(),
                            screen_ours,
                        );
                    }
                }
            }
        }
        // The backlight's fade, a level a frame; the state reported once it
        // has arrived, as a brightness set at once is reported.
        if let (Some(fade), Some(window)) = (backlight_fade.as_mut(), surface.as_mut()) {
            let now_ms = started.elapsed().as_millis() as u64;
            if let Some(level) = fade.step(now_ms) {
                if window.set_brightness(level).is_none() {
                    backlight_fade = None;
                }
            }
            if backlight_fade.as_ref().is_some_and(|f| f.done()) {
                backlight_fade = None;
                let power = window.power();
                source.report_screen(power.on, power.by_name(), window.brightness(), screen_ours);
            }
        }
        if let Some(face) = face.as_deref_mut() {
            if let Some(on) = face.screen() {
                if let Some(on) = screen.by_face(on) {
                    switch_screen!(on);
                }
            }
        }
        if let Some(points) = source.take_calibrate_request() {
            calibration = Some(Calibration::new(points, skin.width, skin.height));
            // Only lifts from now on count: a touch made before the targets
            // appeared would sit one target off and spoil the map.
            if let Some(s) = surface.as_mut() {
                s.record_lifts(true);
            }
            logline::say!(Info, "display", "touch: calibrating with {points} targets");
        }
        let polled_at = Instant::now();
        // On a remote: the player's theme changed and this one follows it,
        // or the settings changed on the page. The session starts again.
        if let Some(remote) = remote.as_deref_mut() {
            // The one meter set on the player was stepped by hand: the
            // meter to show for it, once the session's word is taken.
            let mut stepped_to: Option<String> = None;
            if let Some(seen) = source.take_config() {
                let (version, theme) = (seen.version, seen.theme);
                let other_theme = !theme.is_empty() && theme != remote.theme;
                let other_version = !version.is_empty()
                    && !remote.config_version.is_empty()
                    && version != remote.config_version;
                if seen.stepped && mirroring && !other_theme {
                    // Nothing changed but the one meter: a remote showing
                    // the player's meter takes the version and the meter
                    // and carries on, where any other change starts the
                    // session again.
                    if other_version {
                        logline::say!(
                            Info,
                            "remotes",
                            "the player's one meter is now {}, its configuration {version}",
                            seen.meter
                        );
                        remote.config_version = version;
                    }
                    stepped_to = Some(seen.meter);
                } else if remote.follow && (other_theme || other_version) {
                    if other_theme {
                        logline::say!(Info, "remotes", "the player's theme is now {theme}");
                    } else {
                        logline::say!(
                            Info,
                            "remotes",
                            "the player's configuration is now {version}"
                        );
                    }
                    reload = Some("the player's configuration changed");
                    leave = Some("the player's configuration changed");
                } else if !remote.follow && other_version {
                    // A theme of its own is kept; the player's other
                    // settings are asked for, and the session starts again
                    // where they changed.
                    remote.player_changed(version);
                }
            }
            if leave.is_none() && remote.settings_changed() {
                reload = Some("settings changed");
                leave = Some("settings changed");
            }
            // A session begun from what was kept, its player away: the
            // player answers again, and the start that follows brings what
            // it has now.
            if leave.is_none() && remote.player_answered() {
                reload = Some("the player answers again");
                leave = Some("the player answers again");
            }
            remote.note(&source, &skin, governor.target(), input.bins.bank[0].len());
            // Whether the window on the X server is the size the display
            // draws for: asked two seconds in, once a window manager has
            // had its say, and every ten seconds after, since one may start
            // later and a window may be moved to another screen.
            if started.elapsed() >= window_fit_due {
                window_fit_due = started.elapsed() + Duration::from_secs(10);
                if let Some(surface) = surface.as_deref() {
                    remote::run::note_window_fit(&remote.app, surface);
                }
            }
            remote.probe_step(&mut source);
            // The player moved to another meter of the theme: show it too.
            if mirroring {
                if let Some((theme, meter)) = source.take_showing() {
                    if theme == remote.theme
                        && meter != skin.name
                        && intake::installed_meter_names().contains(&meter)
                    {
                        switch_meter!(meter);
                    }
                }
            }
            // The player's one meter stepped by hand: shown here too, where
            // this remote did not step to it itself and no screen of the
            // player's own said so.
            if let Some(meter) = stepped_to {
                if meter != skin.name && intake::installed_meter_names().contains(&meter) {
                    switch_meter!(meter);
                }
            }
        }
        // A snapshot saves the settled frame of the meter on show and moves
        // on: once a frame of that meter was drawn and has stood its settle
        // time, never before one. A picture that cannot be written fails
        // the run, which says so and does not call itself done.
        if let Some(dir) = snapshot {
            let ready = snapshot_ready(snapshot_drawn.map(|at| at.elapsed()), settle);
            // A meter of which no frame comes at all is given up and said,
            // so the run goes on to the next and does not wait for ever.
            let given_up = !ready
                && snapshot_drawn.is_none()
                && switched_at.elapsed() >= SNAPSHOT_FRAME_WITHIN;
            if given_up {
                eprintln!(
                    "glass: snapshot {}: no frame of it was drawn in {} seconds",
                    skin.name,
                    SNAPSHOT_FRAME_WITHIN.as_secs()
                );
            }
            if ready || given_up {
                // The frame is this meter's alone: the next meter waits for
                // one of its own.
                snapshot_drawn = None;
                if let Some(frame) = snapshot_last.take() {
                    let theme = std::path::Path::new(&skin.theme_dir)
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "theme".into());
                    let folder = std::path::Path::new(dir).join(theme);
                    if let Err(err) = std::fs::create_dir_all(&folder) {
                        eprintln!("glass: snapshot folder {}: {err}", folder.display());
                    }
                    let stem = snapshot_stem(&skin.name);
                    let file = folder.join(format!("{stem}.png"));
                    // A snapshot is the screen without a backdrop: what the
                    // theme leaves clear shows the dark colour, not a hole.
                    let flat = expose::over_bg(&frame);
                    let frame = &flat;
                    match write_png(&file, frame) {
                        Ok(()) => {
                            snapshot_written += 1;
                            logline::say!(Info, "display", "snapshot {}", file.display());
                        }
                        Err(err) => eprintln!("glass: snapshot {}: {err}", file.display()),
                    }
                    // The thumbnail keeps the frame's shape at the asked width.
                    if let Some(width) = thumb {
                        let height = (u64::from(frame.height) * u64::from(width)
                            / u64::from(frame.width.max(1)))
                        .max(1) as u32;
                        let small = fit_art(frame, width, height);
                        let file = folder.join(format!("{stem}.thumb.png"));
                        if let Err(err) = write_png(&file, &small) {
                            eprintln!("glass: thumbnail {}: {err}", file.display());
                        }
                    }
                }
                snapshot_index += 1;
                match snapshot_names.get(snapshot_index) {
                    Some(name) => {
                        let name = name.clone();
                        switch_meter!(name);
                    }
                    None => leave = Some("snapshots done"),
                }
            }
        } else if selector.rotates() && !mirroring {
            let due = if selector.on_title() {
                let title = &input.metadata.title;
                let changed = last_title.as_ref().is_some_and(|known| known != title);
                if last_title.as_ref() != Some(title) {
                    last_title = Some(title.clone());
                }
                changed
            } else {
                switched_at.elapsed() >= selector.interval()
            };
            if due {
                // The next meter that is not the one on show: a rotation of
                // one meter is not loaded again every interval.
                match selector.next_other(&skin.name) {
                    Some(name) => switch_meter!(name),
                    None => switched_at = Instant::now(),
                }
            }
        }
        let mut scene = step(&skin, &input);
        override_scene(&touch, &mut scene);
        let stepped_at = Instant::now();
        let mut rastered_at = stepped_at;
        if let Some(path) = record {
            let recorded = Recorded {
                skin: &skin,
                input: &input,
                scene: &scene,
            };
            let written = serde_json::to_string_pretty(&recorded)
                .map_err(|err| err.to_string())
                .and_then(|text| std::fs::write(path, text).map_err(|err| err.to_string()));
            if let Err(err) = written {
                eprintln!("glass: --record {path}: {err}");
                return Outcome::Exit(ExitCode::from(1));
            }
        }
        if print_scene {
            println!(
                "left {:.2} right {:.2} bars {}",
                scene.left,
                scene.right,
                scene.bars.len()
            );
        }
        if surface.is_some() || write_file {
            pictures.follow(&scene, &assets, started.elapsed().as_millis() as u64);
            if profiling {
                motion.profile = Some(Vec::new());
            }
            // The movie's box left clear in the theme while a picture is on:
            // the picture is drawn under the frame and shows through, and
            // the face over the frame covers it where the face draws. With
            // `background` the hole is cut over the theme's background
            // artwork and under its meters, so what the theme draws over
            // its background (the meters, the texts, the foreground) stands
            // over the picture; with `overlay` it is cut last, the picture
            // over everything. At the whole screen after a tap the hole is
            // the whole frame, whatever the box's zorder: the theme is
            // hidden under the picture.
            #[cfg(not(target_os = "android"))]
            let movie_hole: Option<Hole> = movie
                .as_ref()
                .filter(|m| m.shown().is_some())
                .and(skin.video.as_ref())
                .map(|v| {
                    if movie_full {
                        Hole {
                            x: 0,
                            y: 0,
                            w: skin.width,
                            h: skin.height,
                            under: false,
                        }
                    } else {
                        Hole {
                            x: v.x,
                            y: v.y,
                            w: v.w,
                            h: v.h,
                            under: v.zorder == lead::ZOrder::Background,
                        }
                    }
                });
            #[cfg(target_os = "android")]
            let movie_hole: Option<Hole> = None;
            let (mut frame, mut damage): (&Frame, &[Rect]) = {
                let painted = raster_over(
                    &scene,
                    Stack {
                        screen: None,
                        face: None,
                        hole: movie_hole,
                        front: assets.front.as_ref(),
                        needle: assets.indicator.as_ref(),
                        needle_right: assets.indicator_right.as_ref(),
                        face_at: skin.face_at,
                        fonts: Some(&assets.fonts),
                        art: pictures.art(),
                        icon: pictures.icon(),
                        spectra: &assets.spectra,
                        folder_pictures: pictures.folder_pictures(),
                        fanart: pictures.fanart(),
                        video_idle: {
                            #[cfg(not(target_os = "android"))]
                            let film_up = movie.is_some();
                            #[cfg(target_os = "android")]
                            let film_up = false;
                            if film_up {
                                None
                            } else {
                                pictures.video_idle()
                            }
                        },
                        vinyl: pictures.vinyl(),
                        tonearm: assets.tonearm.as_ref(),
                        reels: pictures.reels(&scene, &assets),
                        lenses: assets.lenses.stack(),
                        indicators: assets.indicators.as_ref(),
                        base: Some(&assets.base),
                        changer: pictures.changer(),
                    },
                    &mut motion,
                    started.elapsed().as_millis() as u64,
                );
                (painted.frame, painted.damage)
            };
            // Whether the picture under whatever lies over the theme is the
            // one of the frame before: a theme that did not move.
            let base_same = damage.is_empty();
            let mut overlay: Option<Frame> = None;
            if let Some(cal) = calibration.as_ref() {
                if let Some(target) = cal.targets.get(cal.samples.len()) {
                    let mut own = frame.clone();
                    draw_target(&mut own, target.0, target.1);
                    overlay = Some(own);
                }
            }
            if let Some(own) = overlay.as_ref() {
                frame = own;
            }
            // The face draws over the picture as shown, on its own copy,
            // and only when it has something to draw that the copy does
            // not hold already.
            let mut face_drew = false;
            let mut face_same = false;
            // The time of day, read once a frame, and only for a face.
            let wall = if face.is_some() {
                Wall::now()
            } else {
                Wall::default()
            };
            // No face over the picture at the whole screen: the tap that
            // brings the theme back brings the face with it.
            if let Some(face) = face.as_deref_mut().filter(|_| !movie_full) {
                let face_keys = face_keys_with_remote(&skin.run.face, remote.as_deref());
                // A remote's Status panel says how the controls were
                // composed, and the journal once per change.
                if let Some(remote) = remote.as_deref() {
                    let word = controls_word(&face_keys, Some(remote));
                    if controls_said.as_deref() != Some(word.as_str()) {
                        logline::say!(Info, "remotes", "controls {word}");
                        remote.app.set_status(|s| s.controls = word.clone());
                        controls_said = Some(word);
                    }
                }
                let view = View {
                    input: &input,
                    fonts: &assets.fonts,
                    width: frame.width,
                    height: frame.height,
                    now_ms: face_clock_ms(),
                    wall: &wall,
                    ours: screen_ours || remote_face,
                    screen_off: screen.off(),
                    scale: skin.run.face_scale,
                    settings: face_keys.as_ref(),
                    theme_dir: &skin.theme_dir,
                };
                // A calibration's target over the picture is drawn afresh
                // every frame, and so is the face over it.
                let lay = laid.lay(face, frame, base_same && overlay.is_none(), &view);
                face_drew = lay.drew;
                face_same = lay.same;
            }
            if face_drew {
                if let Some(own) = laid.frame() {
                    frame = own;
                }
            }
            // The remote's own page over everything, or its hint along the
            // bottom, on a copy of the frame.
            let exit_now = Instant::now();
            // A remote that cannot show the film says so in the movie's box,
            // on a copy of the frame, under the remote's own page where that
            // is open too.
            let say_missing = remote.is_some() && movie_missing.is_some() && skin.video.is_some();
            if say_missing || exit.drawing(exit_now) {
                exit_frame = frame.clone();
                if let (true, Some(word), Some(v)) =
                    (say_missing, movie_missing.as_deref(), skin.video.as_ref())
                {
                    remote::exit::draw_missing(
                        &mut exit_frame,
                        &assets.fonts,
                        (v.x, v.y, v.w, v.h),
                        &["No picture on this remote", word],
                        &mut missing_panel,
                    );
                }
                if exit.drawing(exit_now) {
                    exit.draw(&mut exit_frame, &assets.fonts, exit_now);
                }
                frame = &exit_frame;
            }
            let whole = [Rect {
                x: 0,
                y: 0,
                w: frame.width,
                h: frame.height,
            }];
            let over = Over {
                target: overlay.is_some(),
                face: face_drew,
            };
            match show_of(over, was_over, base_same && (!face_drew || face_same)) {
                Show::Changed => {}
                Show::Whole => damage = &whole,
                Show::Kept => damage = &[],
            }
            // The page or the hint on, and the frame after they go, go up whole.
            if exit.drawing(exit_now) || exit_was_drawing || say_missing || missing_was {
                missing_was = say_missing;
                damage = &whole;
            }
            exit_was_drawing = exit.drawing(exit_now);
            if grab_whole {
                damage = &whole;
                grab_whole = false;
            }
            was_over = over;
            rastered_at = Instant::now();
            // The movie's frame due now, window or none: the harness reads
            // the sync headless, the window shows the picture.
            #[cfg(not(target_os = "android"))]
            if let (Some(m), true) = (movie.as_ref(), remote.is_some()) {
                m.feed(&input.metadata.status, input.metadata.seek as f64);
            }
            #[cfg(not(target_os = "android"))]
            let movie_due = movie
                .as_mut()
                .is_some_and(|m| m.tick(Instant::now(), &input.heard, input.levels.left));
            #[cfg(not(target_os = "android"))]
            match movie.as_mut() {
                Some(m) => {
                    let (delay, measured) = m.delay();
                    if measured.is_some() {
                        movie_delay_ms = delay;
                    }
                    let state = if m.shown().is_some() {
                        "showing"
                    } else {
                        "waiting"
                    };
                    if let Some(line) = m.report(state, movie_full) {
                        source.report_movie(&line);
                        movie_told = true;
                    }
                }
                None => {
                    if movie_told {
                        source.report_movie(&serde_json::json!({ "state": "none" }));
                        movie_told = false;
                    }
                }
            }
            // A remote's Status panel says what the movie does here, once per change.
            #[cfg(not(target_os = "android"))]
            if let Some(remote) = remote.as_deref() {
                let word = match (input.movie.as_ref(), skin.video.as_ref(), movie.as_ref()) {
                    (Some(l), _, _) if !l.on => "off on the player".to_string(),
                    (Some(_), None, _) => "the meter shown gives the picture no box".to_string(),
                    (Some(l), Some(_), None) if !l.url.is_empty() && movie_probed.is_some() => {
                        "the file could not be opened here: no decoder ran (the release archive carries one beside the display; else ffmpeg and ffprobe on this machine's path)".to_string()
                    }
                    (Some(l), Some(_), Some(m)) => {
                        let (delay, _) = m.delay();
                        let own = env::var("GLASS_MOVIE_DECODER")
                            .map(|d| d.contains("evovpeg"))
                            .unwrap_or(false);
                        format!(
                            "{} showing, the player's sound {delay} ms behind its position, decoded by {}{}{}",
                            l.file,
                            if own { "Glass's own evovpeg" } else { "this machine's ffmpeg" },
                            m.report_hardware().map(|h| format!(" and the board's {h}")).unwrap_or_default(),
                            if movie_full { ", at the whole screen after a tap (a tap brings the theme back)" } else { "" }
                        )
                    }
                    _ => String::new(),
                };
                if movie_word.as_deref() != Some(word.as_str()) {
                    movie_word = Some(word.clone());
                    remote.app.set_status(|s| s.movie = word.clone());
                }
            }
            if let Some(window) = surface.as_mut() {
                if let Some(mode) = remote.as_deref().and_then(|r| r.app.take_window_request()) {
                    if let Err(err) = window.set_mode(mode) {
                        eprintln!("glass: window: {err}");
                    }
                }
                // The held finger's page and hint name the window's other state.
                exit.window_full(window.fullscreen());
                // The player's word for its screen; a remote may have its own.
                let blurred = match remote.as_deref() {
                    Some(remote) => remote.backdrop_wanted(skin.run.backdrop),
                    None => skin.run.backdrop,
                };
                let art = if blurred {
                    input.metadata.art_file.as_str()
                } else {
                    ""
                };
                if let Some(remote) = remote.as_deref() {
                    // Said as it stands: the art blurred, the colour by the
                    // setting, or the colour because the track has no cover
                    // (the player's stand-in picture counts as none).
                    let said = if !blurred {
                        "a dark colour"
                    } else if art.is_empty() {
                        "the dark colour: the track has no cover"
                    } else {
                        "the album art blurred"
                    };
                    if backdrop_said.as_deref() != Some(said) {
                        backdrop_said = Some(said.to_string());
                        remote.app.set_status(|s| s.backdrop = said.to_string());
                    }
                }
                // At the whole screen the backdrop is a blurred, dimmed copy
                // of the frame, made about once a second (a blur every frame
                // is too dear on a Pi), behind the letterbox; the art comes
                // back as the backdrop when the picture returns to its box.
                #[cfg(not(target_os = "android"))]
                let movie_behind =
                    movie_full && movie.as_ref().is_some_and(|m| m.shown().is_some());
                #[cfg(target_os = "android")]
                let movie_behind = false;
                if movie_behind {
                    #[cfg(not(target_os = "android"))]
                    if movie_blurred_at.is_none_or(|at| at.elapsed() >= Duration::from_secs(1)) {
                        if let Some(m) = movie.as_ref() {
                            if let Some(planes) = m.shown() {
                                let behind = movie_backdrop(planes, m.size(), window.screen_size());
                                if let Err(err) = window.set_backdrop(Some(&behind)) {
                                    eprintln!("glass: backdrop: {err}");
                                }
                                movie_blurred_at = Some(Instant::now());
                            }
                        }
                    }
                    // The art's backdrop let go, so it is made again after.
                    backdrop.follow("", window.screen_size());
                } else if backdrop.follow(art, window.screen_size()) {
                    if let Err(err) = window.set_backdrop(backdrop.frame()) {
                        eprintln!("glass: backdrop: {err}");
                    }
                }
                // A theme whose pictures leave the screen uncovered or clear
                // somewhere is blended over the backdrop, or the dark colour.
                window.set_translucent(assets.translucent || movie_hole.is_some());
                #[cfg(not(target_os = "android"))]
                {
                    // At the whole screen after a tap the box is the frame,
                    // the picture fitted in it (the bars show the blurred copy).
                    window.set_video_box(skin.video.as_ref().map(|v| {
                        if movie_full {
                            pane::VideoBox {
                                x: 0,
                                y: 0,
                                w: skin.width,
                                h: skin.height,
                                fit: pane::VideoFit::Fit,
                                over: false,
                            }
                        } else {
                            pane::VideoBox {
                                x: v.x,
                                y: v.y,
                                w: v.w,
                                h: v.h,
                                fit: match v.scale {
                                    lead::Scale::Stretch => pane::VideoFit::Stretch,
                                    lead::Scale::Cover => pane::VideoFit::Cover,
                                    lead::Scale::Fit => pane::VideoFit::Fit,
                                },
                                // Under the frame always: an overlay box is a hole
                                // in the theme, so the face stays over the picture.
                                over: false,
                            }
                        }
                    }));
                    match movie.as_ref() {
                        Some(m) => {
                            if movie_due {
                                let (w, h) = m.size();
                                if let Some(planes) = m.shown() {
                                    if let Err(err) = window.set_video_frame(w, h, planes) {
                                        eprintln!("glass: video: {err}");
                                    }
                                }
                            }
                        }
                        None => {
                            if window.has_video() {
                                window.clear_video();
                            }
                        }
                    }
                }
                // The panel off: no frame goes up, the window's events are
                // pumped alone, and a finger or a button on it wakes.
                let shown = match if screen.off() {
                    window.pump()
                } else {
                    window.show(frame, damage)
                } {
                    Ok(shown) => shown,
                    Err(err) => {
                        eprintln!("glass: {err}");
                        return Outcome::Exit(ExitCode::from(1));
                    }
                };
                // The pointer: a tap on one of the theme's controls acts, a
                // finger down on a bar drags its value until it lifts; any
                // other touch does what the touch rules say.
                let mut events = window.take_pointer();
                if !events.is_empty() {
                    active_at = Instant::now();
                }
                if screen.off() && !events.is_empty() {
                    // The touch that wakes the panel is the wake alone; the
                    // panel comes on at the top of the next frame.
                    events.clear();
                    wake_screen = true;
                }
                // A remote's way out by touch alone, before anything else
                // sees the touch: a finger held still for two seconds opens
                // the display's own page, and while it is open every touch
                // is the page's. Nothing of it on the player's own screen.
                // A lift the page took is the page's alone: not the touch
                // on a remote that plays or pauses the player.
                let mut page_lift = false;
                if let Some(remote) = remote.as_deref() {
                    let now = Instant::now();
                    if !events.is_empty() {
                        HINT_SEEN.store(true, std::sync::atomic::Ordering::Release);
                    }
                    events.retain(|event| {
                        let (taken, ask) = exit.pointer(
                            event.kind,
                            event.x,
                            event.y,
                            now,
                            skin.width,
                            skin.height,
                        );
                        match ask {
                            Some(remote::exit::Ask::LeaveFullscreen) => {
                                logline::say!(
                                    Info,
                                    "remotes",
                                    "the screen's page: leaving full screen"
                                );
                                remote.app.request_window(WindowMode::Windowed);
                            }
                            Some(remote::exit::Ask::EnterFullscreen) => {
                                logline::say!(
                                    Info,
                                    "remotes",
                                    "the screen's page: going full screen"
                                );
                                remote.app.request_window(WindowMode::Fullscreen);
                            }
                            Some(remote::exit::Ask::Quit) => {
                                logline::say!(Info, "remotes", "the screen's page: quit");
                                remote.app.ask_quit();
                            }
                            None => {}
                        }
                        if taken && event.kind == PointerKind::Up {
                            page_lift = true;
                        }
                        !taken
                    });
                    if exit.tick(now) {
                        logline::say!(
                            Info,
                            "remotes",
                            "a finger held: the way out is on the screen"
                        );
                    }
                }
                let mut acted = false;
                let mut dismiss = false;
                // The movie's box takes a tap before the face and the theme
                // see it, while the movie shows: a finger down in the box
                // and up within a moment brings the picture to the whole
                // screen, the next tap brings it back; in full screen the
                // whole frame is the box. The movie is dropped on a toggle
                // and opened again at the new size by the loop.
                #[cfg(not(target_os = "android"))]
                {
                    let shown = movie.as_ref().is_some_and(|m| m.shown().is_some());
                    let boxed = match (shown, skin.video.as_ref()) {
                        (true, Some(_)) if movie_full => Some((0, 0, skin.width, skin.height)),
                        (true, Some(v)) => Some((v.x, v.y, v.w, v.h)),
                        _ => None,
                    };
                    let now = Instant::now();
                    let mut toggled = false;
                    events.retain(|event| {
                        let (taken, tapped) =
                            movie_tap.pointer(event.kind, event.x, event.y, now, boxed);
                        if tapped {
                            toggled = true;
                        }
                        !taken
                    });
                    if toggled {
                        movie_full = !movie_full;
                        acted = true;
                        movie = None;
                        movie_probed = None;
                        movie_blurred_at = None;
                        logline::say!(
                            Info,
                            "video",
                            "{}",
                            if movie_full {
                                "a tap in the box: the picture to the whole screen"
                            } else {
                                "a tap: the picture back to its box"
                            }
                        );
                    }
                }
                // The face sees every touch first; what it takes, the
                // theme's controls and the touch rules do not.
                if let Some(face) = face.as_deref_mut() {
                    let face_keys = face_keys_with_remote(&skin.run.face, remote.as_deref());
                    // The remote draws the face here: its Status panel says how
                    // the controls were composed, and the journal once per change.
                    if let Some(remote) = remote.as_deref() {
                        let word = controls_word(&face_keys, Some(remote));
                        if controls_said.as_deref() != Some(word.as_str()) {
                            logline::say!(Info, "remotes", "controls {word}");
                            remote.app.set_status(|s| s.controls = word.clone());
                            controls_said = Some(word);
                        }
                    }
                    let view = View {
                        input: &input,
                        fonts: &assets.fonts,
                        width: skin.width,
                        height: skin.height,
                        now_ms: face_clock_ms(),
                        wall: &wall,
                        ours: screen_ours || remote_face,
                        screen_off: screen.off(),
                        scale: skin.run.face_scale,
                        settings: face_keys.as_ref(),
                        theme_dir: &skin.theme_dir,
                    };
                    events.retain(|event| {
                        let taken = face.pointer(kind_of(event.kind), event.x, event.y, &view);
                        if taken && event.kind == PointerKind::Up {
                            acted = true;
                        }
                        !taken
                    });
                }
                if let Some(cal) = calibration.as_mut() {
                    // Each finger lifted is a sample for the target on show.
                    for raw in window.take_raw_lifts() {
                        if let Some(target) = cal.targets.get(cal.samples.len()).copied() {
                            let expected = window.expected_share(target);
                            cal.samples.push((raw, expected));
                            logline::say!(
                                Verbose,
                                "display",
                                "touch: target {} of {} read at {:.3},{:.3}, expected {:.3},{:.3}",
                                cal.samples.len(),
                                cal.targets.len(),
                                raw.0,
                                raw.1,
                                expected.0,
                                expected.1
                            );
                        }
                    }
                    acted = true;
                    let done = cal.samples.len() >= cal.targets.len();
                    let timed_out = cal.started.elapsed() > Duration::from_secs(90);
                    if done || timed_out {
                        let answer = if timed_out {
                            serde_json::json!({ "error": "timeout" })
                        } else {
                            match lead::fit_affine(&cal.samples) {
                                Some((matrix, worst)) => {
                                    let (ww, wh) = window.window_size();
                                    let diagonal = ((ww * ww + wh * wh) as f32).sqrt();
                                    let error_px = worst * diagonal;
                                    let tolerance = lead::calibration_tolerance((ww, wh));
                                    // Each touch held against the map from the
                                    // others shows its own miss in full, where
                                    // the fit from all of them spreads it.
                                    let miss_px = lead::calibration_miss(&cal.samples)
                                        .unwrap_or(worst)
                                        .max(worst)
                                        * diagonal;
                                    if miss_px > tolerance {
                                        // A touch missed its target: the map
                                        // in force stays, the tab says why.
                                        logline::say!(
                                            Info,
                                            "display",
                                            "touch: calibration refused, a touch missed by {:.1} px, past {:.1}",
                                            miss_px,
                                            tolerance
                                        );
                                        serde_json::json!({ "error": "unfit", "error_px": miss_px })
                                    } else {
                                        window.set_touch_matrix(matrix);
                                        logline::say!(
                                            Info,
                                            "display",
                                            "touch: calibrated, matrix {:?}, worst {:.1} px",
                                            matrix,
                                            error_px
                                        );
                                        serde_json::json!({ "matrix": matrix, "error_px": error_px, "samples": cal.samples.len() })
                                    }
                                }
                                None => serde_json::json!({ "error": "unfit" }),
                            }
                        };
                        window.record_lifts(false);
                        source.command(&intake::Command::with("calibration", answer));
                        calibration = None;
                    }
                } else if !events.is_empty() && interactive_now(&skin) {
                    if let Some(indicators) = scene.indicators.as_ref() {
                        let controls = controls_of(indicators, assets.indicators.as_ref());
                        let margin = indicators.spec.touch_margin;
                        for event in events {
                            let pointer = Pointer {
                                kind: kind_of(event.kind),
                                x: event.x,
                                y: event.y,
                            };
                            let reaction =
                                touch.pointer(pointer, &controls, margin, &input.metadata);
                            if pointer.kind == controls::PointerKind::Up {
                                acted = reaction.taken;
                            }
                            for act in reaction.acts {
                                match act {
                                    Act::Command(command) => {
                                        logline::say!(
                                            Verbose,
                                            "display",
                                            "{} {},{}: {} {}",
                                            if reaction.dragged {
                                                "drag to"
                                            } else {
                                                "tap at"
                                            },
                                            event.x,
                                            event.y,
                                            command.name,
                                            command
                                                .value
                                                .as_ref()
                                                .map(|v| v.to_string())
                                                .unwrap_or_default()
                                        );
                                        source.command(&command);
                                    }
                                    Act::MeterStep(step) => {
                                        meter_step = Some(step.clamp(-1, 1) as i8)
                                    }
                                    Act::Dismiss => dismiss = true,
                                }
                            }
                        }
                    }
                }
                match shown {
                    Shown::Kept => {}
                    Shown::Closed => leave = Some("window closed"),
                    Shown::LeaveFullscreen => {
                        if let Err(err) = window.set_mode(WindowMode::Windowed) {
                            eprintln!("glass: window: {err}");
                        }
                    }
                    Shown::EnterFullscreen => {
                        if let Err(err) = window.set_mode(WindowMode::Fullscreen) {
                            eprintln!("glass: window: {err}");
                        }
                    }
                    Shown::Touched => {
                        if acted || page_lift {
                            // A control took the touch, or the remote's
                            // own page by a held finger did.
                        } else if remote.is_some() && !dismiss && !remote_face {
                            // A touch on a remote plays or pauses the player.
                            if let Some(remote) = remote.as_deref() {
                                remote.touched(&mut source);
                            }
                        } else if screen_ours || remote_face {
                            // The screen is ours: a touch outside a control does nothing.
                        } else if skin.run.exit_on_touch || dismiss {
                            let marker = env::var(DISMISS_FILE_VAR).ok();
                            if should_mark_dismiss(
                                marker.as_deref(),
                                false,
                                std::path::Path::new(RUN_FLAG).exists(),
                            ) {
                                let _ = std::fs::write(marker.as_deref().unwrap_or_default(), b"1");
                            }
                            leave = Some("touched");
                        }
                    }
                }
            }
            if let Some(path) = output {
                // The picture is the screen without a backdrop: what the
                // theme leaves clear shows the dark colour, not a hole.
                let flat = expose::over_bg(frame);
                let frame = &flat;
                let written = if path.to_ascii_lowercase().ends_with(".png") {
                    write_png(std::path::Path::new(path), frame)
                } else {
                    write_ppm(path, frame).map_err(|e| e.to_string())
                };
                if let Err(err) = written {
                    eprintln!("glass: {err}");
                    return Outcome::Exit(ExitCode::from(1));
                }
            }
            if snapshot.is_some() {
                snapshot_last = Some(frame.clone());
                snapshot_drawn.get_or_insert_with(Instant::now);
            }
        }
        if serving_remote {
            publish(&scene);
        }
        if running_for_plugin
            && leave.is_none()
            && run_flag_checked.elapsed() >= Duration::from_millis(500)
        {
            run_flag_checked = Instant::now();
            if !std::path::Path::new(RUN_FLAG).exists() {
                leave = Some("run flag removed");
            }
        }
        if let Some(why) = leave {
            logline::say!(Info, "display", "leaving ({why})");
            // A panel switched off is switched on for whoever has the
            // screen next.
            if screen.off() {
                screen.touched();
                switch_screen!(true);
            }
            // Leave the way the engine leaves: fade out when a fade in was shown.
            if let (Some(window), true) = (surface.as_mut(), did_fade_in && skin.transition.fade) {
                let now = started.elapsed().as_millis() as u64;
                motion.fade.begin_out(
                    now,
                    skin.transition.duration_s,
                    skin.transition.white,
                    skin.transition.opacity,
                );
                while motion.fade.running(started.elapsed().as_millis() as u64) {
                    let painted = raster_over(
                        &scene,
                        Stack {
                            screen: None,
                            face: None,
                            hole: None,
                            front: assets.front.as_ref(),
                            needle: assets.indicator.as_ref(),
                            needle_right: assets.indicator_right.as_ref(),
                            face_at: skin.face_at,
                            fonts: Some(&assets.fonts),
                            art: pictures.art(),
                            icon: pictures.icon(),
                            spectra: &assets.spectra,
                            folder_pictures: pictures.folder_pictures(),
                            fanart: pictures.fanart(),
                            video_idle: {
                                #[cfg(not(target_os = "android"))]
                                let film_up = movie.is_some();
                                #[cfg(target_os = "android")]
                                let film_up = false;
                                if film_up {
                                    None
                                } else {
                                    pictures.video_idle()
                                }
                            },
                            vinyl: pictures.vinyl(),
                            tonearm: assets.tonearm.as_ref(),
                            reels: pictures.reels(&scene, &assets),
                            lenses: assets.lenses.stack(),
                            indicators: assets.indicators.as_ref(),
                            base: Some(&assets.base),
                            changer: pictures.changer(),
                        },
                        &mut motion,
                        started.elapsed().as_millis() as u64,
                    );
                    if window.show(painted.frame, painted.damage).is_err() {
                        break;
                    }
                    thread::sleep(period);
                }
            }
            break;
        }
        if profiling {
            if let Some(stages) = motion.profile.take() {
                if profile_sum.is_empty() {
                    profile_sum = stages.iter().map(|(n, _)| (*n, 0)).collect();
                }
                for (sum, (_, micros)) in profile_sum.iter_mut().zip(stages.iter()) {
                    sum.1 += micros;
                }
            }
            let shown_at = Instant::now();
            profile_painted += motion
                .damage()
                .iter()
                .map(|r| u64::from(r.w) * u64::from(r.h))
                .sum::<u64>();
            profile_boxes += motion.damage().len() as u64;
            profile_loop[0] += polled_at.duration_since(frame_started).as_micros() as u64;
            profile_loop[1] += stepped_at.duration_since(polled_at).as_micros() as u64;
            profile_loop[2] += rastered_at.duration_since(stepped_at).as_micros() as u64;
            profile_loop[3] += shown_at.duration_since(rastered_at).as_micros() as u64;
            profile_longest =
                profile_longest.max(shown_at.duration_since(frame_started).as_micros() as u64);
            profile_frames += 1;
            if profile_frames == 60 {
                let n = u64::from(profile_frames);
                let stages: Vec<String> = profile_sum
                    .iter()
                    .map(|(name, sum)| format!("{name} {}us", sum / n))
                    .collect();
                let achieved = n as f64 / profile_window.elapsed().as_secs_f64();
                profile_window = Instant::now();
                println!(
                    "glass: profile per frame: {achieved:.1} fps, painters {}, painted {}% in {:.1} boxes, poll {}us, step {}us, raster {}us [{}], show {}us, longest frame {}us",
                    motion.painters(), profile_painted * 100 / (n * u64::from(skin.width.max(1)) * u64::from(skin.height.max(1))), profile_boxes as f64 / n as f64, profile_loop[0] / n, profile_loop[1] / n, profile_loop[2] / n, stages.join(", "), profile_loop[3] / n, profile_longest
                );
                profile_longest = 0;
                let moving: Vec<(&'static str, usize)> = motion
                    .memory()
                    .into_iter()
                    .chain(pictures.memory())
                    .collect();
                println!("glass: memory moving: {}", memory_line(&moving));
                profile_sum.clear();
                profile_loop = [0; 4];
                profile_painted = 0;
                profile_boxes = 0;
                profile_frames = 0;
            }
        }
        if once {
            break;
        }
        // The governor judges the frame against its period, a quarter past
        // it counting as overrun, so a window in step with the screen's
        // refresh is never taken for one; a change of rate is said, and
        // told to the plugin with the meter on show.
        let spent = frame_started.elapsed();
        match governor.frame(
            started.elapsed(),
            spent > period + period / 4,
            motion.painters() >= threads,
        ) {
            Some(governor::Change::Lowered(rate)) => {
                period = frame_period(rate);
                logline::say!(
                    Info,
                    "display",
                    "governor: {rate} fps, the theme is heavy for this player"
                );
                if reports {
                    source.report_showing(&theme_folder, &skin.name, rate);
                }
            }
            Some(governor::Change::Raised(rate)) => {
                period = frame_period(rate);
                logline::say!(Info, "display", "governor: back to {rate} fps");
                if reports {
                    source.report_showing(&theme_folder, &skin.name, rate);
                }
            }
            None => {}
        }
        // Pace to the frame rate: sleep what is left of the period, not a
        // whole one. A player standing still on the display's own screen is
        // drawn at the standing rate; playing, a touch and a calibration
        // keep the full one.
        if input.metadata.status == "play" || calibration.is_some() {
            active_at = Instant::now();
        }
        let pace = paced(period, screen_ours && remote.is_none(), active_at.elapsed());
        if spent < pace {
            thread::sleep(pace - spent);
        }
    }
    if running_for_plugin {
        let _ = std::fs::remove_file(RUN_FLAG);
    }
    match reload {
        Some(why) => Outcome::Reload(why),
        None if no_theme => Outcome::Exit(ExitCode::from(NO_THEME_EXIT)),
        // A snapshot run that wrote no picture did not do what it was
        // started for, whatever it was that stood in its way.
        None if snapshot.is_some() && snapshot_written == 0 => {
            eprintln!("glass: the snapshot run wrote no picture");
            Outcome::Exit(ExitCode::from(1))
        }
        None => Outcome::Exit(ExitCode::SUCCESS),
    }
}

/// Whether a window can open: on Windows and macOS always, on Linux when
/// an X11 or Wayland display is named in the environment.
pub(crate) fn screen_available() -> bool {
    cfg!(any(windows, target_os = "macos", target_os = "android"))
        || env::var_os("DISPLAY").is_some_and(|v| !v.is_empty())
        || env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
}

/// The backdrop behind the movie at the whole screen: a small copy of the
/// frame's planes (YUV 4:2:0, `size` wide and high) in colour at a quarter
/// of the screen, blurred as the art's backdrop is and dimmed to half; the
/// GPU scales it to the window. A few milliseconds once a second.
#[cfg(not(target_os = "android"))]
fn movie_backdrop(planes: &[u8], size: (u32, u32), screen: (u32, u32)) -> Frame {
    let (vw, vh) = (size.0.max(2) as usize, size.1.max(2) as usize);
    let (qw, qh) = (
        (screen.0 / 4).max(8) as usize,
        (screen.1 / 4).max(8) as usize,
    );
    let y_len = vw * vh;
    let c_len = (vw / 2) * (vh / 2);
    let mut small = Frame {
        blend: expose::Blend::Normal,
        width: qw as u32,
        height: qh as u32,
        rgba: vec![0; qw * qh * 4],
    };
    if planes.len() >= y_len + 2 * c_len {
        let (yp, rest) = planes.split_at(y_len);
        let (up, vp) = rest.split_at(c_len);
        for oy in 0..qh {
            let sy = oy * vh / qh;
            for ox in 0..qw {
                let sx = ox * vw / qw;
                let yv = yp[sy * vw + sx] as f32;
                let ci = (sy / 2) * (vw / 2) + sx / 2;
                let u = up[ci] as f32 - 128.0;
                let v = vp[ci.min(c_len - 1)] as f32 - 128.0;
                let r = (yv + 1.402 * v).clamp(0.0, 255.0) as u8;
                let g = (yv - 0.344 * u - 0.714 * v).clamp(0.0, 255.0) as u8;
                let b = (yv + 1.772 * u).clamp(0.0, 255.0) as u8;
                let i = (oy * qw + ox) * 4;
                small.rgba[i] = r;
                small.rgba[i + 1] = g;
                small.rgba[i + 2] = b;
                small.rgba[i + 3] = 255;
            }
        }
    }
    let mut blurred = expose::blur(&small, (qw.max(qh) as u32 / 40).max(2));
    for px in blurred.rgba.chunks_mut(4) {
        px[0] /= 2;
        px[1] /= 2;
        px[2] /= 2;
        px[3] = 255;
    }
    blurred
}

/// What the launcher named to draw on, `SDL_VIDEODRIVER`, from what the
/// player has now: X while a kiosk runs one, the screen itself while no
/// kiosk uses it. With the driver on Auto this stands.
pub(crate) fn screen_given() -> Option<String> {
    env::var("SDL_VIDEODRIVER")
        .ok()
        .map(|v| v.trim().to_ascii_lowercase())
        .filter(|v| !v.is_empty())
}

/// Whether the display draws on the screen itself, where the turn and the
/// screen are its own: the driver key says so, or the launcher named
/// kmsdrm, or the key is Auto with no X server to be had.
fn draws_on_kms(driver: &lead::ScreenDriver) -> bool {
    *driver == lead::ScreenDriver::KmsDrm
        || screen_given().as_deref() == Some("kmsdrm")
        || (*driver == lead::ScreenDriver::Auto && screen_given().is_none() && !screen_available())
}

/// Whether the launcher's word, `GLASS_SCREEN_OURS`, says the screen is the
/// display's own: an X server with nothing else on it, brought up for the
/// display where the kernel does not drive the screen.
fn ours_said(value: Option<&str>) -> bool {
    matches!(
        value.map(|v| v.trim().to_ascii_lowercase()).as_deref(),
        Some("1" | "true" | "yes" | "on")
    )
}

/// Whether the screen is the display's own: it draws on the screen itself,
/// or the launcher says the X server it draws on is there for it alone.
/// The display then never leaves the screen: the theme stands while the
/// player stands still. And it turns the picture itself.
fn screen_is_ours(driver: &lead::ScreenDriver) -> bool {
    draws_on_kms(driver) || ours_said(env::var("GLASS_SCREEN_OURS").ok().as_deref())
}

/// A calibration of the touch panel in progress: the targets, in picture
/// pixels, and the samples read so far, each a raw share of the panel
/// paired with the share that would have landed on the target.
struct Calibration {
    targets: Vec<(i32, i32)>,
    samples: Vec<((f32, f32), (f32, f32))>,
    started: Instant,
}

impl Calibration {
    /// The targets: the four corners a tenth in, then the centre, then the
    /// middles of the edges, as many as asked (three to nine).
    fn new(points: u32, width: u32, height: u32) -> Self {
        let shares: [(f32, f32); 9] = [
            (0.1, 0.1),
            (0.9, 0.1),
            (0.9, 0.9),
            (0.1, 0.9),
            (0.5, 0.5),
            (0.5, 0.1),
            (0.9, 0.5),
            (0.5, 0.9),
            (0.1, 0.5),
        ];
        let targets = shares
            .iter()
            .take(points.clamp(3, 9) as usize)
            .map(|(sx, sy)| {
                (
                    (sx * width.max(1) as f32).round() as i32,
                    (sy * height.max(1) as f32).round() as i32,
                )
            })
            .collect();
        Self {
            targets,
            samples: Vec::new(),
            started: Instant::now(),
        }
    }
}

/// A target for a finger: a cross with a ring, white on a black edge, at
/// a picture pixel, drawn straight onto the frame.
fn draw_target(frame: &mut Frame, cx: i32, cy: i32) {
    let (w, h) = (frame.width as i32, frame.height as i32);
    let mut put = |x: i32, y: i32, px: [u8; 4]| {
        if x >= 0 && y >= 0 && x < w && y < h {
            let at = ((y * w + x) * 4) as usize;
            frame.rgba[at..at + 4].copy_from_slice(&px);
        }
    };
    let black = [0, 0, 0, 255];
    let white = [255, 255, 255, 255];
    for (thick, colour) in [(3, black), (1, white)] {
        for d in -30..=30 {
            for t in -thick..=thick {
                put(cx + d, cy + t, colour);
                put(cx + t, cy + d, colour);
            }
        }
        for deg in 0..360 {
            let a = (deg as f32).to_radians();
            for r in [18.0 - thick as f32, 18.0, 18.0 + thick as f32] {
                put(
                    cx + (a.cos() * r).round() as i32,
                    cy + (a.sin() * r).round() as i32,
                    colour,
                );
            }
        }
    }
}

/// Where a remote display keeps what it brought from players: `--cache`,
/// else the user's cache directory.
fn cache_dir(given: Option<&str>) -> std::path::PathBuf {
    if let Some(dir) = given {
        return std::path::PathBuf::from(dir);
    }
    if let Some(xdg) = env::var_os("XDG_CACHE_HOME").filter(|v| !v.is_empty()) {
        return std::path::PathBuf::from(xdg).join("glass-remote");
    }
    if let Some(local) = env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
        return std::path::PathBuf::from(local).join("glass-remote");
    }
    if let Some(home) = env::var_os("HOME").filter(|v| !v.is_empty()) {
        return std::path::PathBuf::from(home)
            .join(".cache")
            .join("glass-remote");
    }
    env::temp_dir().join("glass-remote")
}

/// Stores and their sizes in kB, with the total first.
fn memory_line(stores: &[(&'static str, usize)]) -> String {
    let total: usize = stores.iter().map(|(_, b)| b).sum();
    let parts: Vec<String> = stores
        .iter()
        .filter(|(_, b)| *b > 0)
        .map(|(name, b)| format!("{name} {}", b / 1024))
        .collect();
    format!("{} kB ({})", total / 1024, parts.join(", "))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_snapshot_is_saved_only_once_a_frame_of_it_was_drawn_and_has_settled() {
        use super::snapshot_ready;
        use std::time::Duration;
        let settle = Duration::from_millis(500);
        // No frame yet: not ready, however long the start took. The settle
        // time used to run from the start, and a start slower than it left
        // the run with nothing saved and "done".
        assert!(!snapshot_ready(None, settle));
        assert!(!snapshot_ready(Some(Duration::from_millis(499)), settle));
        assert!(snapshot_ready(Some(Duration::from_millis(500)), settle));
        assert!(snapshot_ready(Some(Duration::from_secs(9)), settle));
        // A settle time of nothing still wants its frame.
        assert!(!snapshot_ready(None, Duration::ZERO));
        assert!(snapshot_ready(Some(Duration::ZERO), Duration::ZERO));
    }

    #[test]
    fn only_the_display_on_the_players_screen_says_what_it_shows() {
        use super::says_what_it_shows;
        assert!(says_what_it_shows(false, false), "the player's own screen");
        assert!(
            !says_what_it_shows(true, false),
            "a remote's meter is its own"
        );
        // The Manager's previews and the packager walk a theme's meters
        // headless: none of them is the meter on show.
        assert!(!says_what_it_shows(false, true), "a run for no screen");
        assert!(!says_what_it_shows(true, true));
    }

    #[test]
    fn the_launcher_says_when_an_x_server_is_the_displays_own() {
        for said in ["1", "true", " Yes ", "ON"] {
            assert!(super::ours_said(Some(said)), "{said:?} says ours");
        }
        for said in ["", "0", "false", "no", "x11"] {
            assert!(!super::ours_said(Some(said)), "{said:?} does not");
        }
        assert!(!super::ours_said(None), "said nothing: a kiosk's X server");
    }

    #[test]
    fn a_frame_is_shown_whole_while_the_theme_is_covered_and_once_after() {
        use super::{show_of, Over, Show};
        let none = Over::default();
        let face = Over { face: true, ..none };
        let target = Over {
            target: true,
            ..none
        };
        // The theme alone: by what changed.
        assert_eq!(show_of(none, none, false), Show::Changed);
        assert_eq!(show_of(none, none, true), Show::Changed);
        // A face over a moving theme: whole, every frame.
        assert_eq!(show_of(face, none, false), Show::Whole);
        assert_eq!(show_of(face, face, false), Show::Whole);
        // The face gone this frame: whole once more, so its last frame does not stay.
        assert_eq!(show_of(none, face, true), Show::Whole);
        assert_eq!(show_of(none, target, false), Show::Whole);
    }

    #[test]
    fn a_player_standing_still_on_its_own_screen_is_drawn_at_the_standing_rate() {
        use super::{frame_period, paced, STANDING_AFTER, STANDING_RATE};
        use std::time::Duration;
        let sixty = frame_period(60);
        let standing = frame_period(STANDING_RATE);
        // Playing or just touched: the theme's rate.
        assert_eq!(paced(sixty, true, Duration::ZERO), sixty);
        assert_eq!(
            paced(sixty, true, STANDING_AFTER - Duration::from_millis(1)),
            sixty
        );
        // Quiet long enough on a screen of its own: the standing rate.
        assert_eq!(paced(sixty, true, STANDING_AFTER), standing);
        // Under a kiosk the display leaves the screen by itself; its rate is not touched.
        assert_eq!(paced(sixty, false, Duration::from_secs(60)), sixty);
        // A theme already slower than the standing rate keeps its own.
        let five = frame_period(5);
        assert_eq!(paced(five, true, Duration::from_secs(60)), five);
    }

    #[test]
    fn a_frame_that_stands_is_not_shown_again() {
        use super::{show_of, Over, Show};
        let none = Over::default();
        let face = Over { face: true, ..none };
        let target = Over {
            target: true,
            ..none
        };
        // A face comes: whole. The clock or the bar over a theme that
        // stands still, drawn the same: nothing; the theme moves, or the
        // face draws another picture: whole.
        assert_eq!(show_of(face, none, true), Show::Whole);
        assert_eq!(show_of(face, face, true), Show::Kept);
        assert_eq!(show_of(face, face, false), Show::Whole);
        // A calibration's target is shown every frame.
        assert_eq!(show_of(target, target, true), Show::Whole);
    }
}
