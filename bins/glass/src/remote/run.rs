//! Running as a remote display: the player from the configuration, its
//! theme brought over, a session shown, and around again whenever the
//! settings, the player or the theme change.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use intake::remote::{frames_address, Beacon, Choice, NetHops, Sync, DEFAULT_BEACON_PORT};
use intake::{Overrides, RemoteHello, TapSource};
use lead::SkinDesc;
use pane::{Anchor, Shown, Surface, WindowMode, WindowOptions};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::ExitCode;

use super::config::{
    FaceShown, Place, Player, RemoteConfig, ThemeChoice, WindowMode as ConfiguredMode,
};
use super::exit;
use super::gallery;
use super::own_forecast::OwnForecast;
use super::playhere;
use super::RemoteApp;
use crate::{session, Outcome, Run};

/// How long a player that cannot be reached rests before the next try.
const RETRY: Duration = Duration::from_secs(5);
/// How often the status for the page is refreshed.
const STATUS_EVERY: Duration = Duration::from_secs(1);
/// How long a start waits for the player's manager where it has something
/// of its own to show meanwhile, what it kept of this player: the manager
/// is then asked on beside the picture, at its full wait.
const KEPT_START_WAIT: Duration = Duration::from_secs(2);
/// What the look-up of this remote's address towards its player is given
/// once the ask of the player has had its own time.
const TOWARDS_WAIT: Duration = Duration::from_millis(100);
/// How long a remote's link to its player is down before its face is told
/// that the player is away: longer than the player's plugin takes to start
/// again after an update, which is no absence.
const AWAY_AFTER: Duration = Duration::from_secs(10);

/// The file the player's last word is kept in, beside the sync's ledger.
const KEPT_WORD: &str = ".player.json";

/// The player's last word about itself, kept beside the files a sync
/// brought: what a start takes of the player before anything is shown (its
/// name, its release, its ports, its language), for a start while the
/// player cannot be reached.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Kept {
    #[serde(default)]
    name: String,
    #[serde(default)]
    release: String,
    #[serde(default)]
    frames_port: u16,
    #[serde(default)]
    channel_port: u16,
    #[serde(default)]
    manager_port: u16,
    #[serde(default)]
    player_port: u16,
    /// The player's language as its channel last said it; empty where none
    /// was said yet, and left as it was while this remote keeps a language
    /// of its own.
    #[serde(default)]
    language: String,
    /// When the sync that brought the files ended, in seconds since 1970.
    #[serde(default)]
    at: u64,
}

impl Kept {
    /// The word of a player that just answered and whose files were just
    /// brought, with the language heard of it before.
    fn of(beacon: &Beacon, language: &str, at: u64) -> Self {
        Self {
            name: beacon.name.clone(),
            release: beacon.release.clone(),
            frames_port: beacon.frames_port,
            channel_port: beacon.channel_port,
            manager_port: beacon.manager_port,
            player_port: beacon.player_port,
            language: language.to_string(),
            at,
        }
    }

    /// The word kept in `home`. None where there is none, where it cannot
    /// be read as one, and where it names no ports: a file cut short is no
    /// word to start from.
    fn load(home: &Path) -> Option<Self> {
        let bytes = std::fs::read(home.join(KEPT_WORD)).ok()?;
        let kept: Self = serde_json::from_slice(&bytes).ok()?;
        let ports = [
            kept.frames_port,
            kept.channel_port,
            kept.manager_port,
            kept.player_port,
        ];
        ports.iter().all(|port| *port != 0).then_some(kept)
    }

    /// Kept in `home`, whole or not at all: written beside and moved in.
    fn save(&self, home: &Path) -> Result<(), String> {
        let path = home.join(KEPT_WORD);
        let part = home.join(format!("{KEPT_WORD}.part"));
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&part, text).map_err(|e| format!("{}: {e}", part.display()))?;
        std::fs::rename(&part, &path).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The player as this word names it, at the address the settings give.
    fn beacon(&self, host: &str) -> Beacon {
        Beacon {
            name: if self.name.is_empty() {
                host.to_string()
            } else {
                self.name.clone()
            },
            host: host.to_string(),
            frames_port: self.frames_port,
            channel_port: self.channel_port,
            manager_port: self.manager_port,
            player_port: self.player_port,
            release: self.release.clone(),
            ..Default::default()
        }
    }
}

/// The file the player's last forecast is kept in, beside its last word.
const KEPT_FORECAST: &str = ".forecast.json";

/// The reading worth keeping of the player's word on the forecast: one
/// that says its end. A reading with no end (a player before Glass
/// 0.11.83) would be shown at a later start for as long as that session
/// runs, whatever its age, so it is not kept; nor is the word that there
/// is none.
fn forecast_to_keep(word: Option<&lead::Weather>) -> Option<&lead::Weather> {
    word.filter(|reading| reading.until != 0)
}

/// The player's last forecast kept in `home`, for a start while the player
/// cannot be reached. None where there is none, where it cannot be read as
/// one, and where it says no end.
fn load_forecast(home: &Path) -> Option<lead::Weather> {
    let bytes = std::fs::read(home.join(KEPT_FORECAST)).ok()?;
    let reading: lead::Weather = serde_json::from_slice(&bytes).ok()?;
    forecast_to_keep(Some(&reading)).cloned()
}

/// The player's word on the forecast kept in `home`: a reading whole or not
/// at all, written beside and moved in; no reading (the player said there
/// is none, or one that says no end) takes away the one kept before. A
/// reading this remote read itself while the player could not be reached
/// is kept in the same file, for a later start.
fn keep_forecast(home: &Path, reading: Option<&lead::Weather>) -> Result<(), String> {
    let text = reading
        .map(serde_json::to_string)
        .transpose()
        .map_err(|e| e.to_string())?;
    keep_whole(home, KEPT_FORECAST, text)
}

/// A file of `home` kept whole or not at all: written beside and moved in,
/// or with no text taken away.
fn keep_whole(home: &Path, name: &str, text: Option<String>) -> Result<(), String> {
    let path = home.join(name);
    let Some(text) = text else {
        return match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(format!("{}: {e}", path.display()))
            }
            _ => Ok(()),
        };
    };
    let part = home.join(format!("{name}.part"));
    std::fs::write(&part, text).map_err(|e| format!("{}: {e}", part.display()))?;
    std::fs::rename(&part, &path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The file the forecast's place is kept in, as the player last named it.
const KEPT_PLACE: &str = ".forecast-place.json";

/// The forecast's place as the player last named it, kept in `home`: what
/// this remote asks the forecast's sources for itself while the player
/// cannot be reached. None where the player named none, and where what is
/// kept cannot be read as a place.
fn load_place(home: &Path) -> Option<lead::ForecastPlace> {
    let bytes = std::fs::read(home.join(KEPT_PLACE)).ok()?;
    let kept: lead::ForecastPlace = serde_json::from_slice(&bytes).ok()?;
    lead::ForecastPlace::of(
        &kept.name,
        &kept.unit,
        Some(kept.latitude),
        Some(kept.longitude),
    )
}

/// The player's word on the forecast's place kept in `home`, whole or not
/// at all; a word that names none (the forecast is off at the player, or
/// the player is one before Glass 0.12.1) takes away the one kept before.
fn keep_place(home: &Path, place: Option<&lead::ForecastPlace>) -> Result<(), String> {
    let text = place
        .map(serde_json::to_string)
        .transpose()
        .map_err(|e| e.to_string())?;
    keep_whole(home, KEPT_PLACE, text)
}

/// Where the reading a display holds is from, for the remote's page: the
/// source this remote read it from itself (`own`, the last reading it
/// handed to its source, while that is the one held), `player` where the
/// player has said its word in this session, else `kept`. Empty where no
/// reading is held.
fn forecast_from(
    held: Option<&lead::Weather>,
    own: Option<&(lead::Weather, &'static str)>,
    heard: bool,
) -> &'static str {
    match (held, own) {
        (None, _) => "",
        (Some(held), Some((own, source))) if held == own => source,
        _ if heard => "player",
        _ => "kept",
    }
}

/// What the remote's page is told of the forecast this display holds, by
/// this display's clock at `now_s`: `none` where no reading is held,
/// `held` with the second it ends (0 where it names none) while it holds,
/// `over` with the second it ended.
fn forecast_said(held: Option<&lead::Weather>, now_s: i64) -> (&'static str, i64) {
    match held {
        None => ("none", 0),
        Some(reading) if reading.holds_at(now_s) => ("held", reading.until),
        Some(reading) => ("over", reading.until),
    }
}

/// Where what a sync brings from the player at `address` is kept, under the
/// remote's cache: a folder per player, named by its address as set.
fn home_of(cache: &Path, address: &str) -> std::path::PathBuf {
    cache.join(address.replace([':', '/'], "_"))
}

/// Whether a start whose player does not answer begins from what was kept
/// of it, and with which word. It does where this display carries the
/// Glass interface and shows it (the screen it then has of its own: the
/// clock, the date, the picture) and a sync of this player ended well
/// before: the player's word is here, the sync's ledger names the theme it
/// ended with (`theme`), and the text of the theme the kept configuration
/// names is here to be read (`theme_text`; a later sync that failed may
/// have written the configuration and not got the theme). Else the status
/// screen, as ever: a remote that shows meters alone has nothing of its
/// own to show, and a player never shown has left nothing.
fn kept_start(
    face_built: bool,
    face: FaceShown,
    owner: &str,
    kept: Option<Kept>,
    theme: &str,
    theme_text: bool,
) -> Option<Kept> {
    if !face_built || !face.shows(owner) || theme.is_empty() || !theme_text {
        return None;
    }
    kept
}

/// Beside a session begun from what was kept: the player asked until it
/// answers, the first ask at once (the start gave it less than its full
/// wait), the next ones `rest` apart. At its first answer `answered` runs
/// and the watch ends: the session then starts again, and the normal start
/// brings what the player has now. It ends without a word once `stop` is
/// set, the session having ended another way; an ask under way then is
/// let finish and its answer dropped.
fn watch_for_player(
    ask: impl Fn() -> bool + Send + 'static,
    rest: Duration,
    stop: Arc<AtomicBool>,
    answered: impl FnOnce() + Send + 'static,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || loop {
        let there = ask();
        if stop.load(Ordering::Acquire) {
            return;
        }
        if there {
            answered();
            return;
        }
        let rested = Instant::now();
        while rested.elapsed() < rest {
            if stop.load(Ordering::Acquire) {
                return;
            }
            std::thread::sleep(Duration::from_millis(50).min(rest));
        }
    })
}

/// A session begun from what was kept, its player not answering: the
/// session itself asks nothing of the player. Dropped with the session,
/// which ends the watch for the player beside it.
struct AwayRun {
    stop: Arc<AtomicBool>,
    /// Set by the watch at the player's first answer: the session's word
    /// to start again, and the next start's to give the player its full
    /// wait.
    answered: Arc<AtomicBool>,
    /// The player's language as kept, for the dates.
    language: String,
    /// The player's last forecast as kept, where one was: shown while it
    /// holds by this remote's clock.
    forecast: Option<lead::Weather>,
}

impl Drop for AwayRun {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

/// How long a session has been without its link to the player.
#[derive(Default)]
struct LinkWatch {
    down_since: Option<Instant>,
}

impl LinkWatch {
    /// Whether, as of `now`, the link has been down for `AWAY_AFTER`: the
    /// time is counted from the first look that found it down, and a link
    /// that is up ends the count.
    fn away(&mut self, connected: bool, now: Instant) -> bool {
        if connected {
            self.down_since = None;
            return false;
        }
        let since = *self.down_since.get_or_insert(now);
        now.duration_since(since) >= AWAY_AFTER
    }

    /// For how long, as of `now`, the link has been found down; nothing
    /// while it is up.
    fn down_for(&self, now: Instant) -> Duration {
        self.down_since
            .map(|since| now.duration_since(since))
            .unwrap_or_default()
    }
}

/// The first release of the player that takes a meter stepped to by hand.
const STEPS_FROM: &str = "0.11.48";

/// Whether a player of this release takes the word of a stepped meter: its
/// release is `STEPS_FROM` or later; one that names no release does not.
fn takes_steps(release: &str) -> bool {
    release == STEPS_FROM || super::upgrade::newer(release, STEPS_FROM)
}

/// The first release of the player whose themes' spectrum files say what
/// their designs show, so that a design's own number of bars can be
/// followed without a theme changing its look.
const BARS_FROM: &str = "0.11.55";

/// Whether, with a player of this release, a design draws the number of
/// bars its own `bins` names: its release is `BARS_FROM` or later. With an
/// older player, or one that names no release, a remote draws as that
/// player does.
fn follows_bars(release: &str) -> bool {
    release == BARS_FROM || super::upgrade::newer(release, BARS_FROM)
}

/// The words for a design's bars on the page: how many it draws of how
/// many the player's theme is measured in. Empty where the meter on show
/// has no design of the analyser's or nothing is measured yet.
fn bars_said(wanted: Option<Option<usize>>, measured: usize) -> String {
    let Some(wanted) = wanted else {
        return String::new();
    };
    if measured == 0 {
        return String::new();
    }
    match wanted {
        Some(n) if n < measured => format!("{n} of the {measured} measured"),
        Some(n) if n > measured => {
            format!("{measured}: the design names {n}, more than the player's theme is measured in")
        }
        _ => format!("{measured}, all that is measured"),
    }
}

/// What a session with a theme of its own took of the player's settings,
/// and how it asks whether they still stand.
struct PlayerSettings {
    /// The sync's mark of them (`intake::bring::settings_mark`).
    mark: String,
    home: std::path::PathBuf,
    player: String,
    choice: Choice,
    /// Changes of the player's configuration seen, and whether one is
    /// being asked about: one ask at a time, and none missed.
    changes: Arc<AtomicU64>,
    asking: Arc<AtomicBool>,
}

/// How often, and how far apart, the player is asked for its settings after
/// its configuration changed: its display may be starting again just then.
const SETTINGS_TRIES: u32 = 3;
const SETTINGS_PAUSE: Duration = Duration::from_secs(4);

/// What a session on a remote needs of its player.
pub struct RemoteSession {
    pub app: Arc<RemoteApp>,
    pub beacon: Beacon,
    /// The theme folder shown.
    pub theme: String,
    /// The player's configuration version the session was brought with.
    pub config_version: String,
    /// Whether the player's theme is followed.
    pub follow: bool,
    /// Whether, following, the meter the player shows is shown too.
    pub same_meter: bool,
    generation: u64,
    status_at: Instant,
    received_at_status: u64,
    name: String,
    page: String,
    /// A probe of the frames path under way: when it was asked, how many
    /// probes had arrived before, and what the player answered.
    probe: Option<ProbeRun>,
    /// The text of a theme from this machine that could not be read when
    /// the session began: looked at once a second, and the session begins
    /// again the moment it can be read, as when the app has been given
    /// access to the device's files.
    unread_text: Option<std::path::PathBuf>,
    /// Play here: the player's sound on this machine while it is wanted.
    play_here: playhere::Run,
    /// The face's gallery of themes where this remote keeps a theme of its
    /// own: what is under way for it beside the frame loop.
    gallery: gallery::Run,
    /// The ways this remote takes its theme, for the gallery's header;
    /// none where that extra is off.
    ways: Vec<lead::ThemeMode>,
    /// Whether the face's sheet offers the player's own page here: the
    /// extra is on in this remote's settings and the session draws the
    /// Glass interface.
    player_page: bool,
    /// A design that names more bars than are measured, as last said in
    /// the log: the meter, its number and what is measured.
    bars_said: Option<(String, usize, usize)>,
    /// On a remote with a theme of its own: what it took of the player's
    /// settings. None where the player's theme is followed, and where the
    /// player could not be asked as the session began.
    settings: Option<PlayerSettings>,
    /// A session begun from what was kept, its player not answering; none
    /// in a session whose player answered as it began.
    away_run: Option<AwayRun>,
    /// How long the link to the player has been down, and the word last
    /// given to the face of it: said to the log and the page at a change.
    link: LinkWatch,
    away_said: bool,
    /// The player's word as kept at this start and where it is kept: its
    /// language comes over the channel after the start, and is kept then.
    /// None in a session begun from what was kept.
    kept: Option<(std::path::PathBuf, Kept)>,
    /// The player's word on the forecast as this session last kept it
    /// beside that word: a reading, or none. Nothing until the player has
    /// said its word, so what an earlier session kept stands till then.
    forecast_kept: Option<Option<lead::Weather>>,
    /// Where the forecast's files of this player are kept.
    forecast_home: std::path::PathBuf,
    /// The forecast's place as the player last named it, in this session
    /// or as kept from an earlier one; none where it named none.
    forecast_place: Option<lead::ForecastPlace>,
    /// This remote's own asking of the forecast's sources, while the
    /// player cannot be reached and has named a place.
    own_forecast: OwnForecast,
    /// The last reading of this remote's own handed to the source, and
    /// the forecast source that served it.
    own_reading: Option<(lead::Weather, &'static str)>,
    /// When the forecast was last looked after.
    forecast_at: Instant,
}

struct ProbeRun {
    asked: Instant,
    probes_before: u64,
    answered: Option<(u32, String)>,
}

/// How long a probe waits for the player's datagrams after the player
/// said it sent them, or for the player to say anything at all.
const PROBE_WAIT: Duration = Duration::from_millis(2500);

/// The window as the remote's display settings say, under a title.
fn window_options_of(display: &super::config::Display, title: String) -> WindowOptions {
    let mode = match display.mode {
        ConfiguredMode::Fullscreen => WindowMode::Fullscreen,
        ConfiguredMode::Windowed => WindowMode::Windowed,
        ConfiguredMode::Frameless => WindowMode::Frameless,
    };
    WindowOptions {
        mode,
        position: display.position,
        // A share of the theme's size shows it smaller, never fitted.
        fit: display.fit && display.scale.is_none(),
        scale: display.scale.unwrap_or(100),
        anchor: anchor_of(display.place),
        margins: pane::Margins {
            top: display.margin.top,
            right: display.margin.right,
            bottom: display.margin.bottom,
            left: display.margin.left,
        },
        pointer: mode != WindowMode::Fullscreen,
        keys: true,
        title,
        display: display.monitor,
        // A remote draws where its window manager puts it; no driver or turn of its own.
        driver: None,
        rotation: 0,

        touch_matrix: pane::IDENTITY,
    }
}

/// Where the settings' place puts the theme in the window.
fn anchor_of(place: Place) -> Anchor {
    match place {
        Place::Center => Anchor::Center,
        Place::TopLeft => Anchor::TopLeft,
        Place::Top => Anchor::Top,
        Place::TopRight => Anchor::TopRight,
        Place::Left => Anchor::Left,
        Place::Right => Anchor::Right,
        Place::BottomLeft => Anchor::BottomLeft,
        Place::Bottom => Anchor::Bottom,
        Place::BottomRight => Anchor::BottomRight,
    }
}

impl RemoteSession {
    pub fn window_options(&self) -> WindowOptions {
        window_options_of(
            &self.app.config().display,
            format!("Glass Remote: {}", self.beacon.name),
        )
    }

    /// Whether the album art is blurred behind a theme that leaves the
    /// screen bare: this remote's own word, or the player's for its own
    /// screen when the remote has none.
    pub fn backdrop_wanted(&self, player_says: bool) -> bool {
        self.app.config().display.backdrop.wanted(player_says)
    }

    /// The source for a session: the frames over the wire, the channel over
    /// TCP. For a session begun from what was kept, a source with no player
    /// behind it: no socket is opened and no name resolved, and the dates
    /// are in this remote's own language or the player's as kept.
    pub fn source(&self, skin: &SkinDesc) -> Result<TapSource, String> {
        if let Some(away) = &self.away_run {
            let config = self.app.config();
            let language = if config.language.trim().is_empty() {
                away.language.as_str()
            } else {
                config.language.as_str()
            };
            logline::say!(
                Info,
                "remotes",
                "remote {} of {}: no player behind this session, nothing is asked of it by the display",
                self.name,
                self.beacon.name
            );
            let source = TapSource::away().with_language(language).with_skin(skin);
            // The player's last forecast, kept: a face has it while it
            // holds by this remote's clock. The source lets go of it at
            // its end and says so, at once where it is over already.
            let now = super::now_secs() as i64;
            // With the place the player named kept beside it, this remote
            // asks the forecast's sources itself from here on
            // (`forecast_tick`): at once where no reading holds.
            if self.forecast_place.is_some() {
                logline::say!(
                    Info,
                    "forecast",
                    "the place the player named for the forecast is kept: this remote asks the forecast's sources itself while the player cannot be reached"
                );
            }
            return Ok(match &away.forecast {
                Some(reading) => {
                    if reading.holds_at(now) {
                        logline::say!(
                            Info,
                            "forecast",
                            "the last reading was kept and holds for {} more minutes: it is shown until then",
                            (reading.until - now).max(0) / 60
                        );
                    }
                    source.with_weather(reading.clone())
                }
                None => {
                    if self.forecast_place.is_none() {
                        logline::say!(
                            Info,
                            "forecast",
                            "no reading is kept and the player named no place for the forecast: none is shown until the player answers"
                        );
                    }
                    source
                }
            });
        }
        let frames =
            frames_address(&self.beacon).map_err(|e| format!("{}: {e}", self.beacon.address()))?;
        let id = intake::remote::remote_id(&self.app.cache);
        let release = env!("CARGO_PKG_VERSION").to_string();
        let config = self.app.config();
        let hops = NetHops::on_port(frames, config.frames_port, &id, &self.name, &release)
            .map_err(|e| format!("frames socket: {e}"))?
            .with_gain_db(config.gain_db)
            .with_spectrum_decay(config.spectrum_decay);
        let frames_port = hops.local_port();
        self.app.set_connection(|c| c.frames_port = frames_port);
        let channel = intake::Channel::tcp(format!(
            "{}:{}",
            self.beacon.address(),
            self.beacon.channel_port
        ))
        .with_hello(RemoteHello {
            id,
            name: self.name.clone(),
            release,
            screen: [skin.width, skin.height],
            page: self.page.clone(),
            face: self.app.face().unwrap_or_default(),
            frames_port,
        });
        logline::say!(
            Info,
            "remotes",
            "remote {} of {}: frames from {frames} on port {frames_port}, channel {}:{}",
            self.name,
            self.beacon.name,
            self.beacon.address(),
            self.beacon.channel_port
        );
        // A remote plays the player's sound itself: the face offers Play
        // here when the player serves it.
        Ok(TapSource::installed()
            .with_sound_here(true)
            .with_language(&config.language)
            .with_hops(Box::new(hops))
            .with_channel(channel)
            .with_skin(skin))
    }

    /// The player's configuration changed under a remote with a theme of
    /// its own. It keeps that theme whatever the player shows; what else
    /// the player hands a display (who holds the player's screen, the look,
    /// the settings every display takes) it takes as a remote that follows
    /// does. The player is asked off the frame loop, and the session starts
    /// again only where what it would be handed now is not what it started
    /// with: a change of the player's theme or meter starts nothing.
    pub fn player_changed(&mut self, version: String) {
        self.config_version = version;
        let Some(settings) = &self.settings else {
            return;
        };
        settings.changes.fetch_add(1, Ordering::AcqRel);
        if settings.asking.swap(true, Ordering::AcqRel) {
            return;
        }
        let (changes, asking) = (settings.changes.clone(), settings.asking.clone());
        let (mark, home, player, choice) = (
            settings.mark.clone(),
            settings.home.clone(),
            settings.player.clone(),
            settings.choice.clone(),
        );
        let (app, manager) = (self.app.clone(), self.beacon.manager_url());
        std::thread::spawn(move || loop {
            let at = changes.load(Ordering::Acquire);
            let sync = Sync::new(&home, &manager, &player);
            let mut now = sync.mark_now(&choice);
            for _ in 1..SETTINGS_TRIES {
                if now.is_ok() {
                    break;
                }
                std::thread::sleep(SETTINGS_PAUSE);
                now = sync.mark_now(&choice);
            }
            match now {
                Ok(now) if now != mark => {
                    logline::say!(
                        Info,
                        "remotes",
                        "the player's settings changed in what this remote takes of them (who holds the player's screen, the look, a display's settings): starting again"
                    );
                    app.nudge();
                    return;
                }
                Ok(_) => {}
                Err(e) => logline::say!(
                    Warn,
                    "remotes",
                    "the player's configuration changed and its settings could not be asked for: {e}"
                ),
            }
            // A change seen while this one was asked about is asked about
            // in its turn.
            asking.store(false, Ordering::Release);
            if changes.load(Ordering::Acquire) == at || asking.swap(true, Ordering::AcqRel) {
                return;
            }
        });
    }

    /// Whether the settings changed since this session began.
    pub fn settings_changed(&self) -> bool {
        self.app.generation() != self.generation
    }

    /// Whether the player, away as this session began, has answered since:
    /// the session then ends, and the start that follows brings what the
    /// player has now. Never in a session whose player answered as it
    /// began.
    pub fn player_answered(&self) -> bool {
        self.away_run
            .as_ref()
            .is_some_and(|away| away.answered.load(Ordering::Acquire))
    }

    /// Whether the player is one that takes the word of a meter stepped to
    /// by hand (`meter`, from its 0.11.48): an older one would log the word
    /// as a command it does not know, so it is not sent one.
    pub fn player_takes_steps(&self) -> bool {
        takes_steps(&self.beacon.release)
    }

    /// A command of the face's that is this remote's own (Play here's
    /// switch and volume): taken here, never sent to the player.
    pub fn play_here_command(&mut self, command: &intake::Command) -> bool {
        self.play_here.command(&self.app, command)
    }

    /// Whether the face's sheet offers the player's own page on this
    /// remote: the host's word to the face, each frame.
    pub fn player_page_offered(&self) -> bool {
        self.player_page
    }

    /// A session's word on the player's page, said as it begins: offered
    /// where the extra is `on` in this remote's settings and the Glass
    /// interface is `shown`, and the Status row says which it is.
    fn offer_player_page(&mut self, on: bool, shown: bool) {
        self.player_page = on && shown;
        let words = match (on, shown) {
            (false, _) => String::new(),
            (true, false) => "not offered: the Glass interface is not shown".to_string(),
            (true, true) => player_page_words(&self.beacon.player_url(), None),
        };
        self.app.set_status(|s| s.player_page = words);
    }

    /// The face's word for the player's own page ([`lead::PLAYER_PAGE`]):
    /// this remote's own affair, never sent to the player. Where the extra
    /// is on, the player's address is handed to the system to open, in the
    /// browser the user has set as theirs; where it is off the word is
    /// refused, and said. `true` when the word was this one.
    pub fn player_page_command(&mut self, command: &intake::Command) -> bool {
        match page_word(self.player_page, command) {
            PageWord::Other => return false,
            PageWord::Refused => {
                logline::say!(
                    Info,
                    "remotes",
                    "the face's word for the player's page is not taken: this remote does not offer it"
                );
                return true;
            }
            PageWord::Open => {}
        }
        let url = self.beacon.player_url();
        let went = open_address(&url);
        match &went {
            Ok(()) => logline::say!(
                Info,
                "remotes",
                "the player's page handed to the system to open: {url}"
            ),
            Err(err) => logline::say!(
                Warn,
                "remotes",
                "the player's page could not be opened ({err}): {url}"
            ),
        }
        self.app
            .set_status(|s| s.player_page = player_page_words(&url, Some(&went)));
        true
    }

    /// The gallery's ask as this session leaves it, for the one that begins.
    pub fn gallery_standing(&self) -> Option<(String, u32)> {
        self.gallery.standing()
    }

    /// A command of the face's about themes that is this remote's own to
    /// act on, since it keeps a theme of its own: its setting changes, as
    /// from its page, and the player is never told. False on a remote that
    /// follows the player, whose themes are the player's.
    pub fn theme_command(&mut self, command: &intake::Command) -> bool {
        self.gallery
            .command(&self.app, &self.beacon.manager_url(), command)
    }

    /// Once a frame: the answer the face's gallery sees is this remote's
    /// where it keeps a theme of its own, with `meter` the one on show.
    pub fn themes_tick(&mut self, source: &mut TapSource, input: &mut lead::Input, meter: &str) {
        // The ask the session before left standing: taken here where the
        // themes are this remote's folder's, else sent to the player once
        // it can be reached.
        if let Some(command) = self.gallery.again() {
            if self.theme_command(&command) || source.command(&command) {
                self.gallery.asked_again();
            }
        }
        let own = (!self.follow).then_some(self.theme.as_str());
        self.gallery.tick(own, meter, &self.ways, source, input);
    }

    /// Once a frame: the player's sound here as wanted and served, the
    /// face told the host's word, the Status panel's row kept.
    pub fn play_here_tick(&mut self, source: &mut TapSource, served: bool) {
        let beacon = self.away_run.is_none().then_some(&self.beacon);
        self.play_here.tick(&self.app, beacon, source, served);
    }

    /// Once a frame, before the source is polled: the source is told
    /// whether this remote has no link to its player, and then says that
    /// nothing plays and carries the word to the face. A session begun
    /// from what was kept has none from its first frame; one whose player
    /// answered as it began has none once its channel has been down for
    /// `AWAY_AFTER`, and has one again the moment the channel is back.
    /// Each change is said to the log, and the page is told since when the
    /// player has not answered: since the channel was first found down, or
    /// since the session began where it began without one.
    pub fn link_tick(&mut self, source: &mut TapSource) {
        let now = Instant::now();
        let away = self.away_run.is_some() || self.link.away(source.channel_connected(), now);
        source.set_away(away);
        self.forecast_tick(source, away);
        if away != self.away_said {
            self.away_said = away;
            let since = if away {
                super::now_secs().saturating_sub(self.link.down_for(now).as_secs())
            } else {
                0
            };
            self.app.set_status(|s| s.away_since = since);
            if self.away_run.is_none() {
                if away {
                    logline::say!(
                        Info,
                        "remotes",
                        "the player has not been reached for {} seconds: it is taken to be away, nothing plays as far as this display knows",
                        AWAY_AFTER.as_secs()
                    );
                } else {
                    logline::say!(Info, "remotes", "the player is reached again");
                }
            }
        }
    }

    /// Once a second, the forecast looked after. The place the player
    /// names for it is kept at each change, and a word that names none
    /// takes the kept one away. While the player cannot be reached and has
    /// named a place, this remote asks the forecast's sources itself as
    /// often as the player would: what it reads is handed to the source,
    /// which shows it as one the player said, and kept for a later start.
    /// With the player there nothing is asked: its word is the forecast.
    fn forecast_tick(&mut self, source: &mut TapSource, away: bool) {
        if self.forecast_at.elapsed() < STATUS_EVERY {
            return;
        }
        self.forecast_at = Instant::now();
        if let Some(word) = source.weather_place() {
            if self.forecast_place.as_ref() != word {
                match keep_place(&self.forecast_home, word) {
                    Ok(()) => logline::say!(
                        Verbose,
                        "forecast",
                        "{}",
                        if word.is_some() {
                            "the player names the forecast's place: it is kept, for this remote to ask for itself while the player cannot be reached"
                        } else {
                            "the player names no place for the forecast: none is kept, and this remote asks for none itself"
                        }
                    ),
                    Err(why) => {
                        logline::say!(Warn, "forecast", "the forecast's place is not kept: {why}")
                    }
                }
                self.forecast_place = word.cloned();
            }
        }
        let held_at = source.weather_held().map_or(0, |reading| reading.at);
        let wanted = self.forecast_place.as_ref().filter(|_| away);
        self.own_forecast.want(wanted.map(|place| (place, held_at)));
        let Some((reading, from)) = self.own_forecast.take().filter(|_| away) else {
            return;
        };
        if let Err(why) = keep_forecast(&self.forecast_home, Some(&reading)) {
            logline::say!(
                Warn,
                "forecast",
                "this remote's own reading is not kept: {why}"
            );
        }
        // Kept here: the keeping of the player's word finds it done.
        self.forecast_kept = Some(Some(reading.clone()));
        source.own_weather(reading.clone());
        self.own_reading = Some((reading, from));
    }

    /// Once a second, what the page shows about the session.
    pub fn note(&mut self, source: &TapSource, skin: &SkinDesc, rate: u32, measured: usize) {
        if self.status_at.elapsed() < STATUS_EVERY {
            return;
        }
        // The design on show's own number of bars against what the
        // player's theme is measured in; a design that names more than is
        // measured is said once in the log, since it shows fewer than its
        // file says and only the player's theme can change that.
        let wanted = skin
            .spectra
            .iter()
            .find_map(|spec| spec.look.as_ref().map(|look| look.bands));
        let bars = bars_said(wanted, measured);
        if let Some(Some(n)) = wanted {
            let said = (skin.name.clone(), n, measured);
            if measured > 0 && n > measured && self.bars_said.as_ref() != Some(&said) {
                logline::say!(
                    Info,
                    "remotes",
                    "bars: {} names {n} and the player's theme is measured in {measured}: it shows {measured}",
                    skin.name
                );
                self.bars_said = Some(said);
            }
        }
        let elapsed = self.status_at.elapsed().as_secs_f32().max(0.001);
        self.status_at = Instant::now();
        let (received, refused) = source.hop_stats();
        let per_s = (received.saturating_sub(self.received_at_status)) as f32 / elapsed;
        self.received_at_status = received;
        let connected = source.channel_connected();
        logline::say!(
            Trace,
            "remotes",
            "frames {per_s:.0}/s, received {received}, refused {refused}, channel {}",
            if connected { "up" } else { "down" }
        );
        if let Some(text) = &self.unread_text {
            if std::fs::read_to_string(text).is_ok() {
                logline::say!(
                    Info,
                    "remotes",
                    "{} can be read now; starting the session again",
                    text.display()
                );
                self.unread_text = None;
                self.app.nudge();
            }
        }
        let theme = self.theme.clone();
        let meter = skin.name.clone();
        let screen = [skin.width, skin.height];
        let language = source.language().to_string();
        // The player's language, heard over the channel after the start, is
        // kept with its word for a start while it cannot be reached; a
        // language of this remote's own is not the player's and is not kept.
        if let Some((home, kept)) = self.kept.as_mut() {
            if !language.is_empty()
                && kept.language != language
                && self.app.config().language.trim().is_empty()
            {
                kept.language = language.clone();
                if let Err(why) = kept.save(home) {
                    logline::say!(Warn, "remotes", "the player's word is not kept: {why}");
                }
            }
        }
        // The player's word on the forecast is kept the same way, at each
        // change: its reading where it says its end, for a start while the
        // player cannot be reached; and where it says there is none, or a
        // reading that names no end, the one kept before is taken away.
        // Nothing is touched until the player has said its word, nor in a
        // session begun from what was kept.
        if let (Some((home, _)), Some(word)) = (self.kept.as_ref(), source.weather_word()) {
            let word = forecast_to_keep(word);
            if self.forecast_kept.as_ref().map(Option::as_ref) != Some(word) {
                match keep_forecast(home, word) {
                    Ok(()) => logline::say!(
                        Verbose,
                        "forecast",
                        "{}",
                        match word {
                            Some(reading) => format!(
                                "the player's reading is kept for a start while it cannot be reached (it holds until {}, in seconds since 1970)",
                                reading.until
                            ),
                            None => "the player says no reading with an end: none is kept".to_string(),
                        }
                    ),
                    Err(why) => {
                        logline::say!(Warn, "forecast", "the player's reading is not kept: {why}")
                    }
                }
                // Tried once for each word, kept or not: a folder that
                // cannot be written is said once, not every second.
                self.forecast_kept = Some(word.cloned());
            }
        }
        let (forecast, forecast_until) =
            forecast_said(source.weather_held(), super::now_secs() as i64);
        let from = forecast_from(
            source.weather_held(),
            self.own_reading.as_ref(),
            source.weather_word().is_some(),
        );
        let own_said = self.own_forecast.said();
        let from_kept = self.away_run.is_some();
        self.app.set_status(|s| {
            s.forecast = forecast.to_string();
            s.forecast_until = forecast_until;
            s.forecast_from = from.to_string();
            s.forecast_next = own_said.next_at;
            s.forecast_problem = own_said.problem;
            s.language = language;
            s.phase = if from_kept {
                "the player is away: showing what was kept".into()
            } else if per_s > 0.0 {
                "showing".into()
            } else if connected {
                "showing, no frames: is the player playing?".into()
            } else {
                "waiting for the player".into()
            };
            s.connected = connected;
            s.frames_per_s = per_s;
            s.received = received;
            s.refused = refused;
            s.theme = theme;
            s.meter = meter;
            s.bars = bars;
            s.screen = screen;
            s.rate = rate;
        });
    }

    /// The probe of the frames path, a step a frame: asked of the player
    /// when the page asked for one, then judged as soon as a probe datagram
    /// arrives, or when the wait is over. The verdict rests on both ends:
    /// what the player said it sent, and what arrived here.
    pub fn probe_step(&mut self, source: &mut TapSource) {
        if self.probe.is_none() && self.app.take_probe_request() {
            let probes_before = source.hop_probes();
            let now = super::now_secs();
            if source.ask_probe() {
                self.app.set_connection(|c| {
                    c.probe = super::Probe {
                        state: "running".to_string(),
                        at: now,
                        ..Default::default()
                    }
                });
                self.probe = Some(ProbeRun {
                    asked: Instant::now(),
                    probes_before,
                    answered: None,
                });
            } else {
                self.app.set_connection(|c| {
                    c.probe = super::Probe {
                        state: "no-channel".to_string(),
                        at: now,
                        ..Default::default()
                    }
                });
            }
            return;
        }
        let Some(run) = self.probe.as_mut() else {
            return;
        };
        if let Some(answer) = source.take_probed() {
            run.answered = Some(answer);
        }
        let arrived = source.hop_probes().saturating_sub(run.probes_before);
        let waited = run.asked.elapsed();
        let (sent, to) = run.answered.clone().unwrap_or((0, String::new()));
        let verdict = super::probe_verdict(
            arrived,
            run.answered.as_ref().map(|a| a.0),
            waited >= PROBE_WAIT,
        );
        let Some(state) = verdict else {
            return;
        };
        self.probe = None;
        let now = super::now_secs();
        self.app.set_connection(|c| {
            c.probe = super::Probe {
                state: state.to_string(),
                sent,
                arrived,
                to,
                at: now,
            }
        });
        logline::say!(
            Info,
            "remotes",
            "frames probe: {state} (the player sent {sent}, {arrived} arrived)"
        );
    }

    /// A touch on the window: play or pause the player.
    pub fn touched(&self, source: &mut TapSource) {
        source.command(&intake::Command::new("toggle"));
    }
}

/// A frame with a few lines of text: what the window shows when there is
/// nothing else to show.
/// A face of this machine's for the status screen: Roboto on Android,
/// DejaVu, Liberation or Noto on Linux, Segoe UI or Arial on Windows,
/// Arial on macOS; none when the machine has none of them.
fn host_font() -> Option<String> {
    let windows_fonts = std::env::var("WINDIR")
        .map(|w| format!("{w}\\Fonts"))
        .unwrap_or_else(|_| "C:\\Windows\\Fonts".to_string());
    let candidates: Vec<String> = if cfg!(target_os = "android") {
        vec![
            "/system/fonts/Roboto-Regular.ttf".to_string(),
            "/system/fonts/DroidSans.ttf".to_string(),
        ]
    } else if cfg!(windows) {
        vec![
            format!("{windows_fonts}\\segoeui.ttf"),
            format!("{windows_fonts}\\arial.ttf"),
        ]
    } else if cfg!(target_os = "macos") {
        vec![
            "/System/Library/Fonts/Supplemental/Arial.ttf".to_string(),
            "/Library/Fonts/Arial.ttf".to_string(),
        ]
    } else {
        vec![
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf".to_string(),
            "/usr/share/fonts/dejavu/DejaVuSans.ttf".to_string(),
            "/usr/share/fonts/TTF/DejaVuSans.ttf".to_string(),
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf".to_string(),
            "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf".to_string(),
            "/usr/share/fonts/noto/NotoSans-Regular.ttf".to_string(),
        ]
    };
    candidates.into_iter().find(|p| Path::new(p).is_file())
}

/// A face of this machine's for the status screen, every style the same.
fn status_fonts() -> Option<expose::Fonts> {
    host_font().map(|path| {
        expose::Fonts::load(&lead::FontFiles {
            light: path.clone(),
            regular: path.clone(),
            bold: path.clone(),
            digi: path.clone(),
            italic: path.clone(),
            fallback: path,
        })
    })
}

/// A status line as the lines it takes to stand whole within `max` pixels,
/// packed word by word; `width_of` measures a text as it will be set. A
/// line that fits is left as it is, an empty one stays an empty line, and a
/// single word wider than the screen keeps a line of its own.
fn wrapped(line: &str, max: u32, width_of: &dyn Fn(&str) -> u32) -> Vec<String> {
    if width_of(line) <= max {
        return vec![line.to_string()];
    }
    let mut out = Vec::new();
    let mut current = String::new();
    for word in line.split_whitespace() {
        let candidate = if current.is_empty() {
            word.to_string()
        } else {
            format!("{current} {word}")
        };
        if current.is_empty() || width_of(&candidate) <= max {
            current = candidate;
        } else {
            out.push(std::mem::replace(&mut current, word.to_string()));
        }
    }
    out.push(current);
    out
}

/// The status screen: `lines` set in a face of this machine's when it has
/// one, the first line larger as a title; in the built-in bitmap face
/// otherwise. A line wider than the screen goes on in the next, so none is
/// cut at the edge.
fn status_frame(lines: &[String], fonts: Option<&expose::Fonts>) -> expose::Frame {
    let (width, height) = (800u32, 480u32);
    let mut frame = expose::Frame {
        blend: expose::Blend::Normal,
        width,
        height,
        rgba: vec![0; (width * height * 4) as usize],
    };
    for px in frame.rgba.as_chunks_mut::<4>().0 {
        *px = [18, 18, 18, 255];
    }
    let max = width - 120;
    let mut y = 120u32;
    for (i, whole) in lines.iter().enumerate() {
        let size = if i == 0 { 34 } else { 22 };
        let width_of = |text: &str| -> u32 {
            match fonts {
                Some(fonts) => expose::render_text(
                    Some(fonts),
                    lead::TextStyle::Regular,
                    size,
                    [0, 0, 0],
                    text,
                    0,
                )
                .map_or(0, |set| set.width),
                None => expose::bitmap_line(text).width,
            }
        };
        for line in &wrapped(whole, max, &width_of) {
            match fonts {
                Some(fonts) => {
                    expose::draw_text_styled(
                        &mut frame,
                        &plot::Text {
                            x: 60,
                            y,
                            style: lead::TextStyle::Regular,
                            size,
                            color: if i == 0 {
                                [255, 255, 255]
                            } else {
                                [220, 220, 220]
                            },
                            max_width: max,
                            text: line.clone(),
                            align: Default::default(),
                            speed: 0.0,
                            direction: Default::default(),
                            loop_thirds: false,
                            font_file: String::new(),
                            box_as: String::new(),
                        },
                        Some(fonts),
                    );
                    y += if i == 0 { 52 } else { 34 };
                }
                None => {
                    expose::draw_text(&mut frame, 60, y, line);
                    y += 28;
                }
            }
        }
    }
    frame
}

/// The status screen in the remote's window, between the tries for the
/// player and during them: the status last shown, and the held finger's
/// page over it. One for the remote's whole run, so a finger that is down
/// or a page that is open when the remote asks again stays as it is.
struct StatusView {
    /// The status on show; none while a theme's picture stands in the window.
    frame: Option<expose::Frame>,
    /// Its lines as the remote said them, without the line on the held finger.
    lines: Vec<String>,
    /// The window's state the line on the held finger was set for, full
    /// screen or not; none where there is no window and no such line.
    hinted: Option<bool>,
    /// A face of this machine's, looked for when the first status is shown.
    fonts: std::cell::OnceCell<Option<expose::Fonts>>,
    /// The page's face where the machine has none of its own.
    plain: expose::Fonts,
    /// The held finger, as on a theme: the status screen says to hold one,
    /// and a panel with only its touch screen has no other way out of it.
    exit: exit::ExitTouch,
}

impl StatusView {
    fn new() -> Self {
        Self {
            frame: None,
            lines: Vec::new(),
            hinted: None,
            fonts: std::cell::OnceCell::new(),
            plain: expose::Fonts::default(),
            exit: exit::ExitTouch::default(),
        }
    }

    /// Show `lines` from here on, and under them how to leave by a held
    /// finger, for a window that is full screen or one that is not
    /// (`hinted`; none where there is no window); the frame's size.
    fn set(&mut self, lines: &[String], hinted: Option<bool>) -> (u32, u32) {
        self.lines = lines.to_vec();
        self.hinted = hinted;
        self.render()
    }

    /// The frame of the lines as they stand; its size.
    fn render(&mut self) -> (u32, u32) {
        let mut shown = self.lines.clone();
        if let Some(full) = self.hinted {
            shown.push(format!("{}.", exit::hint(full)));
        }
        let fonts = self.fonts.get_or_init(status_fonts);
        let frame = status_frame(&shown, fonts.as_ref());
        let size = (frame.width, frame.height);
        self.frame = Some(frame);
        size
    }

    /// A theme takes the window: nothing of the status stays.
    fn clear(&mut self) {
        self.frame = None;
        self.exit = exit::ExitTouch::default();
    }

    /// How long until the next look at the window: the page answers a
    /// touch at once; the still screen need not.
    fn pace(&self) -> Duration {
        Duration::from_millis(if self.exit.busy() { 30 } else { 100 })
    }

    /// One look at the window: the status shown, the page over it while it
    /// is open, the keys and the finger answered. The code to leave with
    /// when the window was closed or cannot be drawn.
    fn step(&mut self, app: &RemoteApp, surface: &mut Surface) -> Result<(), ExitCode> {
        if self.frame.is_none() {
            return Ok(());
        }
        if let Some(mode) = app.take_window_request() {
            let _ = surface.set_mode(mode);
        }
        // The page's first row and the line on the held finger name the
        // window's other state, as the window is at this look.
        let full = surface.fullscreen();
        self.exit.window_full(full);
        if self.hinted.is_some_and(|was| was != full) {
            self.hinted = Some(full);
            self.render();
        }
        let Some(frame) = self.frame.as_ref() else {
            return Ok(());
        };
        let _ = surface.fit_to(frame.width, frame.height);
        let now = Instant::now();
        let whole = expose::Rect {
            x: 0,
            y: 0,
            w: frame.width,
            h: frame.height,
        };
        // The page over the status, on a copy of it while it is open.
        let paged;
        let picture = if self.exit.open() {
            let mut over = frame.clone();
            let fonts = self.fonts.get().and_then(Option::as_ref);
            self.exit.draw(&mut over, fonts.unwrap_or(&self.plain), now);
            paged = over;
            &paged
        } else {
            frame
        };
        match surface.show(picture, &[whole]) {
            Ok(Shown::Closed) => return Err(ExitCode::SUCCESS),
            Ok(Shown::LeaveFullscreen) => {
                let _ = surface.set_mode(WindowMode::Windowed);
            }
            Ok(Shown::EnterFullscreen) => {
                let _ = surface.set_mode(WindowMode::Fullscreen);
            }
            Ok(_) => {}
            Err(err) => {
                eprintln!("glass: {err}");
                return Err(ExitCode::from(1));
            }
        }
        // Every touch is the page's or the hold's here: the status screen
        // has nothing else to touch, and none is left for the theme that
        // follows it.
        for event in surface.take_pointer() {
            let (_, ask) =
                self.exit
                    .pointer(event.kind, event.x, event.y, now, frame.width, frame.height);
            match ask {
                Some(exit::Ask::LeaveFullscreen) => {
                    logline::say!(Info, "remotes", "the screen's page: leaving full screen");
                    let _ = surface.set_mode(WindowMode::Windowed);
                }
                Some(exit::Ask::EnterFullscreen) => {
                    logline::say!(Info, "remotes", "the screen's page: going full screen");
                    let _ = surface.set_mode(WindowMode::Fullscreen);
                }
                Some(exit::Ask::Quit) => {
                    logline::say!(Info, "remotes", "the screen's page: quit");
                    app.ask_quit();
                }
                None => {}
            }
        }
        if self.exit.tick(now) {
            logline::say!(
                Info,
                "remotes",
                "a finger held: the way out is on the screen"
            );
        }
        Ok(())
    }
}

/// Do `work`, which waits on the network, while the status screen stays
/// served: its picture kept up, the keys and the held finger answered as
/// they come. A remote with no player to reach asks for it again every few
/// seconds, and until 0.11.78 its window answered nothing while it asked,
/// up to five seconds of every ten: a finger held then was counted late or
/// not at all, a key answered seconds later. With no status on show (no
/// window yet, or a theme's last picture in it) the work is done in place,
/// as before. `Err` when the window was closed or Quit was asked meanwhile,
/// at once, the work left to end with the process; and when the settings
/// changed, once the work is over: its answer was for settings that no
/// longer stand.
fn attended<T: Send + 'static>(
    view: &mut StatusView,
    app: &RemoteApp,
    window: &mut Option<(WindowOptions, Surface)>,
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, Outcome> {
    let Some((_, surface)) = window.as_mut().filter(|_| view.frame.is_some()) else {
        return Ok(work());
    };
    let generation = app.generation();
    let worker = std::thread::spawn(work);
    while !worker.is_finished() {
        if let Err(code) = view.step(app, surface) {
            return Err(Outcome::Exit(code));
        }
        if app.quit_asked() {
            return Err(Outcome::Reload("quit asked"));
        }
        std::thread::sleep(view.pace());
    }
    let answer = match worker.join() {
        Ok(answer) => answer,
        Err(panic) => std::panic::resume_unwind(panic),
    };
    if app.generation() != generation {
        return Err(Outcome::Reload("settings changed"));
    }
    Ok(answer)
}

/// Show `lines` until the window closes, the settings change, or `wait` passes.
fn status_screen(
    run: &Run,
    app: &Arc<RemoteApp>,
    window: &mut Option<(WindowOptions, Surface)>,
    view: &mut StatusView,
    lines: &[String],
    wait: Option<Duration>,
) -> Outcome {
    for line in lines {
        logline::say!(Info, "remotes", "{line}");
    }
    let generation = app.generation();
    let started = Instant::now();
    let show_window = crate::screen_available() && !run.headless;
    // The window as the settings say, so the session that follows keeps it;
    // a development window is a movable one at the frame's size.
    let mut options = window_options_of(&app.config().display, "Glass Remote".to_string());
    if run.dev {
        options.mode = WindowMode::Windowed;
        options.fit = false;
        options.pointer = true;
        options.title = "Glass dev".to_string();
    }
    let same = matches!(window.as_ref(), Some((known, _)) if *known == options);
    // On the screen the status says how to leave it, for a panel with only
    // its touch screen: by the window as it is, or as it is about to open.
    let hinted = show_window.then(|| match window.as_ref() {
        Some((_, surface)) if same => surface.fullscreen(),
        _ => options.mode == WindowMode::Fullscreen,
    });
    let (width, height) = view.set(lines, hinted);
    if show_window && !same {
        *window = None;
        match Surface::open_with(width, height, &options) {
            Ok(surface) => {
                note_window(app, &surface);
                *window = Some((options, surface));
            }
            Err(err) => {
                eprintln!("glass: {err}");
                return Outcome::Exit(ExitCode::from(1));
            }
        }
    }
    loop {
        if let Some((_, surface)) = window.as_mut() {
            if let Err(code) = view.step(app, surface) {
                return Outcome::Exit(code);
            }
        }
        if app.generation() != generation {
            return Outcome::Reload("settings changed");
        }
        // The next try: the window stays served through it (`attended`),
        // so a finger that is down and a page that is open do not wait.
        if wait.is_some_and(|w| started.elapsed() >= w) {
            return Outcome::Reload("trying again");
        }
        if run.once {
            return Outcome::Exit(ExitCode::SUCCESS);
        }
        std::thread::sleep(view.pace());
    }
}

/// What a remote's window draws with, and the screens its system reports,
/// said to the page: recorded wherever a window is opened, by a session or
/// by the status screen. A session keeps the window it finds, so a remote
/// whose first window was the status screen's (no player set yet, or the
/// player not reached as it started) would otherwise never say what it
/// draws with, nor that it draws in software.
pub fn note_window(app: &RemoteApp, surface: &Surface) {
    let monitors = monitors_of(surface);
    let (driver, renderer, software) = surface.renderer();
    let adapter = surface.adapter().map(str::to_string).unwrap_or_default();
    app.set_status(|s| {
        s.monitors = monitors;
        s.driver = driver;
        s.renderer = renderer;
        s.software = software;
        s.adapter = adapter;
    });
}

/// Whether the window on the X server is the size the display draws for,
/// said in the Status and, where it changes, in the log: a full screen
/// that did not take leaves a cut picture, and nothing on the screen says
/// why. Asked a moment into a session, once a window manager has had its
/// say, and again through it; said in the log only where it changes.
pub fn note_window_fit(app: &RemoteApp, surface: &Surface) {
    let word = match surface.unfitted() {
        Some(((real_w, real_h), (drawn_w, drawn_h))) => format!(
            "the X server has this window at {real_w}x{real_h} while the display draws for {drawn_w}x{drawn_h}: the full screen did not take, as where no window manager runs, and the picture is cut. Start a window manager with the X server, or set Window to Windowed in Display below"
        ),
        None => String::new(),
    };
    if app.status().window == word {
        return;
    }
    if word.is_empty() {
        logline::say!(
            Info,
            "display",
            "the window is the size the display draws for"
        );
    } else {
        logline::say!(Warn, "display", "{word}");
    }
    app.set_status(|s| s.window = word);
}

/// The screens the window's system reports, for the page's choice.
pub fn monitors_of(surface: &Surface) -> Vec<super::MonitorInfo> {
    surface
        .monitors()
        .into_iter()
        .map(|(index, name, width, height)| super::MonitorInfo {
            index,
            name,
            width,
            height,
        })
        .collect()
}

/// The address a browser on the network reaches this remote's page at:
/// this host as the player sees it (`towards`), or, with no player set yet
/// or none whose name gave an address, the likeliest of this host's own
/// addresses (a home network's 192.168 range first, then 10, then 172.16,
/// then whatever the default route has).
fn page_url(towards: Option<std::net::IpAddr>, page_port: u16) -> String {
    let ip = towards.or_else(|| {
        let own = intake::remote::own_addresses();
        let rank = |ip: &std::net::Ipv4Addr| match ip.octets() {
            [192, 168, ..] => 0,
            [10, ..] => 1,
            _ if ip.is_private() => 2,
            _ => 3,
        };
        own.iter()
            .min_by_key(|ip| rank(ip))
            .map(|ip| std::net::IpAddr::V4(*ip))
            .or_else(|| intake::remote::own_address_towards("192.0.2.1", 9))
    });
    let ip = ip
        .map(|ip| ip.to_string())
        .unwrap_or_else(|| "localhost".to_string());
    format!("http://{ip}:{page_port}/")
}

/// The other private addresses of this host, for the first-run screen,
/// when the one chosen might be on another network than the reader's.
fn other_addresses(chosen: &str) -> Vec<String> {
    intake::remote::own_addresses()
        .into_iter()
        .filter(|ip| ip.is_private() && !chosen.contains(&ip.to_string()))
        .map(|ip| ip.to_string())
        .take(3)
        .collect()
}

/// Whether a remote of this build already serves its page on `port` of
/// this host: its state answers with a release.
fn page_already_up(port: u16) -> Option<String> {
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(2)))
        .build()
        .new_agent();
    let mut answer = agent
        .get(&format!("http://127.0.0.1:{port}/api/state"))
        .call()
        .ok()?;
    let text = answer.body_mut().read_to_string().ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    value
        .get("release")
        .and_then(serde_json::Value::as_str)
        .map(String::from)
}

/// Start `program` with `args` and let it run on its own. On Unix this
/// goes through `posix_spawnp` directly: the standard library's spawn
/// refers to glibc 2.39's `pidfd_spawnp`, and a binary linked against a
/// 2.39 sysroot then refuses to load on Volumio's glibc 2.36.
#[cfg(all(unix, not(target_os = "android")))]
fn start_detached(program: &str, args: &[&str]) -> Result<i32, String> {
    use std::ffi::CString;
    let c = |text: &str| CString::new(text).map_err(|e| e.to_string());
    let program_c = c(program)?;
    let argv_c: Vec<CString> = std::iter::once(program)
        .chain(args.iter().copied())
        .map(c)
        .collect::<Result<_, _>>()?;
    let mut argv: Vec<*mut libc::c_char> = argv_c
        .iter()
        .map(|a| a.as_ptr() as *mut libc::c_char)
        .collect();
    argv.push(std::ptr::null_mut());
    let env_c: Vec<CString> = std::env::vars_os()
        .filter_map(|(k, v)| {
            let mut pair = k;
            pair.push("=");
            pair.push(v);
            CString::new(std::os::unix::ffi::OsStringExt::into_vec(pair)).ok()
        })
        .collect();
    let mut envp: Vec<*mut libc::c_char> = env_c
        .iter()
        .map(|e| e.as_ptr() as *mut libc::c_char)
        .collect();
    envp.push(std::ptr::null_mut());
    let mut pid: libc::pid_t = 0;
    // SAFETY: every pointer handed over lives until the call returns, each
    // array ends with a null, and posix_spawnp reads and does not keep them.
    let rc = unsafe {
        libc::posix_spawnp(
            &mut pid,
            program_c.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            argv.as_ptr(),
            envp.as_ptr(),
        )
    };
    if rc != 0 {
        return Err(std::io::Error::from_raw_os_error(rc).to_string());
    }
    // Reaped from a thread of its own, so it leaves no zombie behind.
    std::thread::spawn(move || {
        let mut status = 0;
        // SAFETY: waiting on a child this process started.
        unsafe { libc::waitpid(pid, &mut status, 0) };
    });
    Ok(pid)
}

#[cfg(any(not(unix), target_os = "android"))]
fn start_detached(program: &str, args: &[&str]) -> Result<i32, String> {
    let mut command = std::process::Command::new(program);
    command.args(args);
    // On Windows a console program started from this windowed one would
    // open a console window of its own for as long as it runs: `cmd`,
    // which hands an address to the system, for an instant over the
    // picture. None opens; a program with windows of its own is as it was.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
        .spawn()
        .map(|child| child.id() as i32)
        .map_err(|e| e.to_string())
}

/// What a remote makes of one of the face's words, read as the word for
/// the player's page.
#[derive(Debug, PartialEq, Eq)]
enum PageWord {
    /// Another word: not this one's affair.
    Other,
    /// The word, on a remote that does not offer the page: refused, and
    /// still the remote's own, so it never travels to the player.
    Refused,
    /// The word, on a remote that offers the page: the page is opened.
    Open,
}

fn page_word(offered: bool, command: &intake::Command) -> PageWord {
    if command.name != lead::PLAYER_PAGE {
        PageWord::Other
    } else if offered {
        PageWord::Open
    } else {
        PageWord::Refused
    }
}

/// Hand an address to the system to open its own way, in the browser the
/// user has set as theirs: Android's own ask, `start` on Windows, `open`
/// on macOS, `xdg-open` elsewhere. Started, not waited for: `Ok` says the
/// system took the ask, and what a browser then does with the address is
/// the browser's.
pub(super) fn open_address(url: &str) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        crate::android::open_address(url)
    }
    #[cfg(target_os = "windows")]
    {
        start_detached("cmd", &["/C", "start", "", url]).map(|_| ())
    }
    #[cfg(target_os = "macos")]
    {
        start_detached("open", &[url]).map(|_| ())
    }
    #[cfg(not(any(target_os = "android", target_os = "windows", target_os = "macos")))]
    {
        start_detached("xdg-open", &[url]).map(|_| ())
    }
}

/// The Status row of the player's page on a remote that offers it: where
/// the sheet's tile leads, and how its last press went once there was one.
pub(super) fn player_page_words(url: &str, went: Option<&Result<(), String>>) -> String {
    let leads = format!("on the sheet, opens {url} in this machine's browser");
    match went {
        None => leads,
        Some(Ok(())) => format!("{leads} · the last press was handed to the system"),
        Some(Err(err)) => format!("{leads} · the last press could not open it: {err}"),
    }
}

/// Open `url`, the settings page, in a browser: the program `GLASS_BROWSER`
/// names, given the address alone; else a Chromium or Chrome on the PATH in
/// its app mode, a window of the page alone with a profile of the remote's
/// own, so the browser is a process of ours; else the system's own way.
/// A browser of ours is noted, so the page's Close window can close it,
/// which a page cannot do for itself in every browser.
pub(super) fn open_browser(app: &RemoteApp, cache: &Path, url: &str) {
    let own = std::env::var("GLASS_BROWSER")
        .ok()
        .map(|b| b.trim().to_string())
        .filter(|b| !b.is_empty());
    let profile = cache.join("settings-browser");
    let data = format!("--user-data-dir={}", profile.display());
    let page = format!("--app={url}");
    let tries: Vec<(String, Vec<&str>)> = match own.as_deref() {
        Some(program) => vec![(program.to_string(), vec![url])],
        None => [
            "chromium",
            "chromium-browser",
            "google-chrome",
            "google-chrome-stable",
        ]
        .iter()
        .map(|b| {
            (
                b.to_string(),
                vec![
                    page.as_str(),
                    data.as_str(),
                    "--no-first-run",
                    "--no-default-browser-check",
                ],
            )
        })
        .collect(),
    };
    for (program, args) in &tries {
        if let Ok(pid) = start_detached(program, args) {
            app.note_browser(pid);
            logline::say!(
                Info,
                "remotes",
                "settings page opened with {program} (process {pid}): {url}"
            );
            return;
        }
    }
    // The Android app has never opened its settings page by itself (there
    // is no program to start for it there), and that stays so: on Android
    // only the sheet's tile opens an address.
    #[cfg(target_os = "android")]
    let result: Result<(), String> = Err("the app opens no page of its own".to_string());
    #[cfg(not(target_os = "android"))]
    let result = open_address(url);
    match result {
        Ok(()) => logline::say!(
            Info,
            "remotes",
            "settings page opened the system's way: {url}; its window is the browser's to close"
        ),
        Err(err) => {
            eprintln!("glass: could not open a browser ({err}); the settings page is {url}")
        }
    }
}

/// A remote already running here asked to open its page in a browser of
/// its own, so that the page's Close window can close it.
fn ask_running_remote_to_open(port: u16) -> bool {
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(5)))
        .build()
        .new_agent();
    agent
        .post(&format!("http://127.0.0.1:{port}/api/settings/open"))
        .send_empty()
        .is_ok()
}

/// Run as a remote. `target` is a player's host, `discover`, or `auto` for
/// the configuration as it is. With `open_settings` the settings page opens
/// in a browser: of a remote already running here, or of this one.
pub fn remote_main(
    run: Run,
    target: &str,
    name: Option<String>,
    config_file: Option<&str>,
    open_settings: bool,
    face: &mut Option<Box<dyn overlay::Overlay>>,
) -> ExitCode {
    // Started by the display before it, after an upgrade: that one leaves first.
    super::upgrade::after_handover();
    let config_path = super::config::config_path(config_file);
    let cache_dir = crate::cache_dir(run.cache.as_deref());
    // No settings file yet is an app just installed: its first settings,
    // which for the build with the Glass interface show it always.
    let first_start = matches!(
        std::fs::metadata(&config_path),
        Err(ref err) if err.kind() == std::io::ErrorKind::NotFound
    );
    let (mut config, note) = if first_start {
        (RemoteConfig::first(face.is_some()), None)
    } else {
        RemoteConfig::load(&config_path)
    };
    if let Some(note) = note {
        eprintln!("glass: {note}");
    }
    if first_start && face.is_some() {
        logline::say!(
            Info,
            "remotes",
            "a first start, no settings file yet: this remote shows the Glass interface always (\"This remote shows\", on its page, has the other choices)"
        );
    }
    if let Some(name) = name {
        config.name = name;
    }
    match target {
        "auto" | "page" => {}
        "discover" => {
            logline::say!(
                Info,
                "remotes",
                "listening for players on port {DEFAULT_BEACON_PORT} for 10 s"
            );
            match intake::remote::discover(DEFAULT_BEACON_PORT, Duration::from_secs(10)) {
                Ok(list) if !list.is_empty() => {
                    for b in &list {
                        logline::say!(
                            Info,
                            "remotes",
                            "player {} at {} ({})",
                            b.name,
                            b.address(),
                            b.release
                        );
                    }
                    let first = &list[0];
                    config.put_player(Player {
                        host: if first.host.is_empty() {
                            first.address()
                        } else {
                            first.host.clone()
                        },
                        manager_port: first.manager_port,
                        name: first.name.clone(),
                        theme: ThemeChoice::Follow { same_meter: true },
                        theme_kept: Default::default(),
                    });
                }
                Ok(_) => logline::say!(
                    Info,
                    "remotes",
                    "no player announced itself; the page can add one"
                ),
                Err(err) => eprintln!("glass: discovery on port {DEFAULT_BEACON_PORT}: {err}"),
            }
        }
        host => {
            let (beacon, note) = Beacon::ask_manager(host, run.manager_port);
            if let Some(note) = note {
                logline::say!(
                    Warn,
                    "remotes",
                    "the player's manager did not answer: {note}"
                );
            }
            config.put_player(Player {
                host: host.to_string(),
                manager_port: run.manager_port,
                name: beacon.name.clone(),
                theme: ThemeChoice::Follow { same_meter: true },
                theme_kept: Default::default(),
            });
        }
    }
    config.tidy();
    if let Err(err) = config.check() {
        eprintln!("glass: configuration: {err}");
        return ExitCode::from(2);
    }
    if let Err(err) = config.save(&config_path) {
        eprintln!("glass: {err}");
    }
    let wanted_port = config.page_port;
    let app = RemoteApp::new(config_path.clone(), cache_dir.clone(), config);
    // The flavour: a display built with a face says which, on its page and
    // to the player.
    app.set_face(
        face.as_ref()
            .map(|f| f.name().unwrap_or_else(|| "a face".to_string())),
    );
    // What this display is a release of, for its own upgrade.
    app.set_product(super::upgrade::product(
        face.is_some(),
        face.as_ref().and_then(|f| f.origin()),
    ));
    super::apply_log_level(&app.config());
    let page_port = match super::serve(app.clone()) {
        Ok(port) => {
            logline::say!(
                Info,
                "remotes",
                "settings page on port {port} ({})",
                config_path.display()
            );
            if open_settings {
                open_browser(&app, &cache_dir, &format!("http://127.0.0.1:{port}/"));
            }
            Some(port)
        }
        Err(err) => {
            // A remote already running here holds the port: this one is not
            // a second display, it is a way to that one's page.
            if let Some(release) = page_already_up(wanted_port) {
                let url = format!("http://127.0.0.1:{wanted_port}/");
                logline::say!(Info, "remotes", "a remote (Glass {release}) is already running here; its settings page is {url}");
                if open_settings && !ask_running_remote_to_open(wanted_port) {
                    open_browser(&app, &cache_dir, &url);
                }
                return ExitCode::SUCCESS;
            }
            eprintln!("glass: {err}; the settings page is not served");
            None
        }
    };

    // An upgrade on trial: a start is counted against it, and a binary
    // that never lived a minute is given up for the one before. Counted
    // here, past the point where a second start on this machine has left
    // for the first one's page: only a start that is the display counts.
    let exe = std::env::current_exe().ok();
    if let Some(exe) = exe.as_deref() {
        match super::upgrade::at_start(&cache_dir, exe) {
            super::upgrade::AtStart::Nothing => {}
            super::upgrade::AtStart::Trying(n) => {
                logline::say!(Info, "remotes", "upgrade: start {n} of the new version");
            }
            super::upgrade::AtStart::PutBack(new, old) => {
                logline::say!(
                    Info,
                    "remotes",
                    "upgrade: {new} did not hold on; {old} is back in place"
                );
                // The one put back starts here, in this process, whoever
                // started it: a service keeps its process, a desktop launch
                // has nothing that would start it again.
                return match super::upgrade::become_new(exe) {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(why) => {
                        eprintln!("glass: {why}");
                        ExitCode::from(1)
                    }
                };
            }
        }
    }
    // A start that lives its minute settles an upgrade; and the releases
    // are looked at soon after the start and once a day from then.
    {
        let app = app.clone();
        let cache = cache_dir.clone();
        std::thread::spawn(move || {
            std::thread::sleep(super::upgrade::SETTLED_AFTER);
            super::upgrade::settled(&cache);
            loop {
                app.check_upgrade();
                std::thread::sleep(Duration::from_secs(24 * 60 * 60));
            }
        });
    }
    let mut window: Option<(WindowOptions, Surface)> = None;
    // The status screen and its held finger, across the tries for the player.
    let mut view = StatusView::new();
    // The gallery's ask that stood open on the face as a session ended,
    // for the one that begins.
    let mut standing: Option<(String, u32)> = None;
    // The session before ended at the answer of a player that had been
    // away: this start gives it its full wait.
    let mut full_wait = false;
    loop {
        // An upgrade is in place: the window goes, and the display starts
        // again as the new binary by becoming it, in this process, whoever
        // started it. A service sees its process go on; a desktop launch,
        // which nothing would start again, goes on as well. Until 0.11.1
        // a remote that found a service's environment variable in its own
        // (gnome-shell hands its own to every app it launches) left here
        // expecting a restart that never came.
        // The page's Quit: the window goes and the process leaves. Under
        // the user service the unit is stopped as well, or systemd would
        // start the display again at once.
        if app.quit_asked() {
            drop(window.take());
            if let Some((unit, user)) = super::upgrade::service_unit() {
                logline::say!(Info, "remotes", "quit: stopping {unit}");
                let mut args = vec!["--no-block", "stop", unit.as_str()];
                if user {
                    args.insert(0, "--user");
                }
                if let Err(why) = super::upgrade::spawn_quiet("systemctl", &args) {
                    logline::say!(Warn, "remotes", "quit: {why}");
                }
            } else {
                logline::say!(Info, "remotes", "quit: the page asked; leaving");
            }
            return ExitCode::SUCCESS;
        }
        if app.restart_asked() {
            drop(window.take());
            let became = match exe.as_deref() {
                Some(exe) => super::upgrade::become_new(exe),
                None => Err("this binary's own path is not known".to_string()),
            };
            return match became {
                Ok(()) => ExitCode::SUCCESS,
                Err(why) => {
                    eprintln!("glass: upgrade: {why}");
                    ExitCode::from(1)
                }
            };
        }
        let config = app.config();
        let generation = app.generation();
        let Some((_, player)) = config.player().map(|(id, p)| (id.to_string(), p.clone())) else {
            let url = page_port
                .map(|port| page_url(None, port))
                .unwrap_or_else(|| "the settings page".to_string());
            // Nothing of an earlier player's session stays on the page.
            app.set_status(|s| {
                *s = super::Status {
                    phase: "no player".to_string(),
                    page: url.clone(),
                    ..Default::default()
                }
            });
            let others = other_addresses(&url);
            // Without an address yet (a network still coming up), the
            // screen looks again in a few seconds.
            let unknown = url.contains("localhost");
            if unknown {
                logline::say!(
                    Info,
                    "remotes",
                    "no address of this machine's yet: interfaces {:?}, route {:?}",
                    intake::remote::own_addresses(),
                    intake::remote::own_address_towards("192.0.2.1", 9)
                );
            }
            let outcome = status_screen(
                &run,
                &app,
                &mut window,
                &mut view,
                &[
                    "Glass Remote".to_string(),
                    String::new(),
                    "No player is set.".to_string(),
                    format!("Open {url} in a browser to add one."),
                    if others.is_empty() {
                        String::new()
                    } else {
                        format!("This machine is also {}.", others.join(", "))
                    },
                ],
                unknown.then_some(Duration::from_secs(5)),
            );
            match outcome {
                Outcome::Exit(code) => return code,
                Outcome::Reload(_) => continue,
            }
        };
        // The player: its manager says its ports and its name.
        app.set_phase("reaching the player");
        app.set_status(|s| {
            s.player = if player.name.is_empty() {
                player.host.clone()
            } else {
                player.name.clone()
            };
            s.host = player.host.clone();
            // An absence is a session's own word: none stands over a start.
            s.away_since = 0;
            s.kept_at = 0;
            s.forecast = String::new();
            s.forecast_until = 0;
            s.forecast_from = String::new();
            s.forecast_next = 0;
            s.forecast_problem = String::new();
        });
        // What was kept of this player, looked at before it is asked: a
        // start that can begin from it gives the player less time to
        // answer, and asks on beside the picture.
        let kept = {
            let home = home_of(&cache_dir, &player.host);
            let named = Beacon {
                manager_port: player.manager_port,
                ..Beacon::named(&player.host)
            };
            let ledger = Sync::new(&home, &named.manager_url(), &named.player_url());
            let (theme, version) = ledger.kept();
            kept_start(
                face.is_some(),
                config.face,
                ledger.face_owner(),
                Kept::load(&home),
                theme,
                intake::remote::kept_theme_text(&home).is_some(),
            )
            .map(|word| (word, theme.to_string(), version.to_string()))
        };
        // This remote's address towards the player, for its page's link:
        // looked up beside the ask, since the look-up of a name nothing
        // answers for takes as long as the system's resolver likes.
        let towards = {
            let (host, port) = (player.host.clone(), player.manager_port);
            intake::remote::Held::begin(move || intake::remote::own_address_towards(&host, port))
        };
        let asked = {
            let (host, port) = (player.host.clone(), player.manager_port);
            // The full wait is for the one start after the player answered.
            let full = std::mem::take(&mut full_wait);
            let wait = if kept.is_some() && !full {
                KEPT_START_WAIT
            } else {
                intake::remote::MANAGER_WAIT
            };
            attended(&mut view, &app, &mut window, move || {
                Beacon::ask_manager_within(&host, port, wait)
            })
        };
        let (mut beacon, unreached) = match asked {
            Ok(answer) => answer,
            Err(Outcome::Exit(code)) => return code,
            Err(Outcome::Reload(_)) => continue,
        };
        // The ask has had its time: the address is had by now, or the
        // likeliest of this machine's own stands in for it.
        let towards = towards.within(TOWARDS_WAIT).flatten();
        let page = page_port
            .map(|port| page_url(towards, port))
            .unwrap_or_default();
        // The player does not answer and this remote has shown it before
        // with the Glass interface: the session begins from what was kept,
        // the player as its last word named it.
        let from_kept = match (&unreached, kept) {
            (Some(note), Some((word, theme, version))) => {
                logline::say!(
                    Info,
                    "remotes",
                    "the player does not answer ({note}): showing what was kept of it, and asking it again every {} seconds",
                    RETRY.as_secs()
                );
                beacon = word.beacon(&player.host);
                Some((word, theme, version))
            }
            _ => None,
        };
        app.set_status(|s| {
            s.player_release = beacon.release.clone();
            s.page = page.clone();
        });
        app.set_beacon(Some(beacon.clone()));
        if let (Some(note), None) = (unreached, from_kept.as_ref()) {
            // Said before the screen that waits, so the page says it for as
            // long as the screen does.
            app.set_phase(&format!("player unreached: {note}"));
            let outcome = status_screen(
                &run,
                &app,
                &mut window,
                &mut view,
                &[
                    format!("Glass Remote: {}", player.host),
                    String::new(),
                    "The player cannot be reached.".to_string(),
                    note.clone(),
                    "Trying again in a moment.".to_string(),
                    if page.is_empty() {
                        String::new()
                    } else {
                        format!("Settings: {page}")
                    },
                ],
                Some(RETRY),
            );
            match outcome {
                Outcome::Exit(code) => return code,
                Outcome::Reload(_) => continue,
            }
        }
        // The theme: the player's, or one of its own. A theme from this
        // machine whose text cannot be read is said so, and on Android the
        // app is asked to get access to the device's files.
        let mut unread_text = None;
        let (choice, follow) = match &player.theme {
            ThemeChoice::Follow { .. } => (Choice::default(), true),
            ThemeChoice::Own { folder, meter } => (
                Choice {
                    theme: Some(folder.clone()),
                    meter: Some(meter.meter_value()),
                    interval_s: Some(meter.interval_s()),
                    on_title: Some(meter.on_title()),
                    local: None,
                },
                false,
            ),
            ThemeChoice::Local { folder, meter } => {
                let dir = app.config().themes_dir.unwrap_or_default();
                let (templates, spectrum) = super::config::local_roots(&dir);
                // The folder's themes, once: their numbers of bars made to
                // say what their designs showed, before any is drawn.
                let marker = cache_dir
                    .join("bar-numbers")
                    .join(format!("{}.json", gallery::key_of(&spectrum)));
                if let Some(record) =
                    super::bars::correct_once(&marker, &spectrum, super::now_secs())
                {
                    logline::say!(
                        Info,
                        "remotes",
                        "bars: the themes of {} looked through once: {} made to say what they showed{}",
                        spectrum.display(),
                        record.themes.len(),
                        if record.failed.is_empty() {
                            String::new()
                        } else {
                            format!(
                                "; {} could not be read or written ({})",
                                record.failed.len(),
                                record
                                    .failed
                                    .iter()
                                    .map(|(theme, why)| format!("{theme}: {why}"))
                                    .collect::<Vec<_>>()
                                    .join("; ")
                            )
                        }
                    );
                }
                let text = templates.join(folder).join("meters.txt");
                if let Err(e) = std::fs::read_to_string(&text) {
                    // The display's own read: where access to the device's
                    // files is the matter, the system is asked once per
                    // start of the program, and the text is looked at
                    // again with every status until it can be read.
                    let access = app.folder_file_unread(&text, &e, super::Reader::Start);
                    logline::say!(
                        Warn,
                        "remotes",
                        "the theme's text cannot be read: {}: {e}{}",
                        text.display(),
                        match &access {
                            Some(access) if access.asked =>
                                format!("; {}, asked for now", access.words),
                            Some(access) => format!("; {}", access.words),
                            None => String::new(),
                        }
                    );
                    unread_text = Some(text);
                }
                (
                    Choice {
                        theme: Some(folder.clone()),
                        meter: Some(meter.meter_value()),
                        interval_s: Some(meter.interval_s()),
                        on_title: Some(meter.on_title()),
                        local: Some(intake::remote::LocalThemes {
                            templates,
                            spectrum,
                        }),
                    },
                    false,
                )
            }
        };
        let home = home_of(&cache_dir, &beacon.address());
        let player_http = beacon.player_url();
        let sync = Sync::new(&home, &beacon.manager_url(), &player_http);
        let mut config_version = String::new();
        let mut settings_mark = None;
        // The player's word as kept at this start, for its language.
        let mut kept_word: Option<(std::path::PathBuf, Kept)> = None;
        let (sync, theme) = if let Some((word, theme, version)) = from_kept.as_ref() {
            // Nothing is brought and nothing asked: the theme, the look and
            // the configuration are the ones the last sync left here.
            app.set_phase("the player is away: showing what was kept");
            config_version = version.clone();
            let (owner, at) = (sync.face_owner().to_string(), word.at);
            app.set_status(|s| {
                s.synced = "kept from before: the player does not answer".to_string();
                s.face_owner = owner;
                s.kept_at = at;
            });
            app.set_assets(Some(home.clone()), None);
            (sync, theme.clone())
        } else {
            app.set_phase("syncing");
            let brought = {
                let choice = choice.clone();
                let mut sync = sync;
                attended(&mut view, &app, &mut window, move || {
                    let synced = sync.run_with(&choice);
                    (sync, synced)
                })
            };
            let (sync, synced) = match brought {
                Ok(answer) => answer,
                Err(Outcome::Exit(code)) => return code,
                Err(Outcome::Reload(_)) => continue,
            };
            let theme = match synced {
                Ok(synced) => {
                    config_version = synced.version.clone();
                    settings_mark = Some(synced.mark.clone());
                    logline::say!(
                        Info,
                        "remotes",
                        "synced from {}: theme {} ({} fetched, {} kept, {} failed, configuration {})",
                        beacon.address(),
                        synced.theme,
                        synced.fetched,
                        synced.kept,
                        synced.failed.len(),
                        synced.version
                    );
                    let failed = synced.failed.len();
                    let face_owner = synced.face_owner.clone();
                    app.set_status(|s| {
                        s.synced = if failed == 0 {
                            format!(
                                "{} fetched, {} kept, configuration {}",
                                synced.fetched, synced.kept, synced.version
                            )
                        } else {
                            format!(
                                "{} fetched, {} kept, {failed} FAILED, configuration {}",
                                synced.fetched, synced.kept, synced.version
                            )
                        };
                        s.face_owner = face_owner;
                    });
                    // The theme's assets as they stand here, for the page: what
                    // the theme names against what came.
                    let root = match &choice.local {
                        Some(local) => local
                            .templates
                            .parent()
                            .map(|p| p.to_path_buf())
                            .unwrap_or_else(|| home.clone()),
                        None => home.clone(),
                    };
                    let meters = std::fs::read_to_string(
                        root.join("templates")
                            .join(&synced.theme)
                            .join("meters.txt"),
                    )
                    .unwrap_or_default();
                    let report = intake::support::assets_report(
                        &synced.theme,
                        &meters,
                        &synced.offered,
                        &synced.failed,
                        |relative| root.join(relative).is_file(),
                    );
                    app.set_assets(Some(home.clone()), Some(report));
                    // The player's word, kept beside what was brought for a
                    // start while it cannot be reached. Its language as heard
                    // before stands until the channel says it anew.
                    let language = Kept::load(&home)
                        .map(|before| before.language)
                        .unwrap_or_default();
                    let word = Kept::of(&beacon, &language, super::now_secs());
                    if let Err(why) = word.save(&home) {
                        logline::say!(Warn, "remotes", "the player's word is not kept: {why}");
                    }
                    kept_word = Some((home.clone(), word));
                    synced.theme
                }
                Err(err) => {
                    logline::say!(Warn, "remotes", "sync from {}: {err}", beacon.address());
                    if !home.join("config/meter.txt").is_file() {
                        // Said before the screen that waits, as above.
                        app.set_phase(&format!("sync failed: {err}"));
                        let outcome = status_screen(
                            &run,
                            &app,
                            &mut window,
                            &mut view,
                            &[
                                format!("Glass Remote: {}", beacon.name),
                                String::new(),
                                "The player's theme could not be brought over.".to_string(),
                                err.chars().take(90).collect(),
                                "Trying again in a moment.".to_string(),
                            ],
                            Some(RETRY),
                        );
                        match outcome {
                            Outcome::Exit(code) => return code,
                            Outcome::Reload(_) => continue,
                        }
                    }
                    logline::say!(Warn, "remotes", "showing what was brought before");
                    app.set_status(|s| {
                        s.synced = format!("kept from before; the last sync failed: {err}")
                    });
                    app.set_assets(Some(home.clone()), None);
                    choice.theme.clone().unwrap_or_default()
                }
            };
            (sync, theme)
        };
        for line in sync.log() {
            logline::say!(Info, "remotes", "{line}");
        }
        std::env::set_var(lead::HOME_VAR, &home);
        // Designs follow their own number of bars where the player's files
        // say what they show; with an older player, as that player draws.
        intake::follow_own_bands(follows_bars(&beacon.release));
        std::env::remove_var("GLASS_CONFIG");
        // The movie's decoder: the evovpeg the archive carries beside this
        // binary, named to the display as the player's plugin names its own,
        // unless the config says the machine's own (`decoder: system`) or
        // the environment already names one. Not on Android, which shows no
        // movie and has no video module.
        #[cfg(not(target_os = "android"))]
        if config.decoder.trim() != "system" && std::env::var_os("GLASS_MOVIE_DECODER").is_none() {
            if let Some((decoder, prober)) = std::env::current_exe()
                .ok()
                .and_then(|exe| crate::video::beside(&exe))
            {
                logline::say!(
                    Info,
                    "remotes",
                    "the movie's decoder beside the display: {}",
                    decoder.display()
                );
                std::env::set_var("GLASS_MOVIE_DECODER", &decoder);
                std::env::set_var("GLASS_MOVIE_PROBER", &prober);
            }
        }
        // A face reads its themes where the launcher says: on a remote, the
        // look the sync brought from the player.
        std::env::set_var("GLASS_FACES", home.join("faces"));
        // And its picture when nothing plays, brought beside them.
        std::env::set_var("GLASS_BACKGROUNDS", home.join("backgrounds"));
        intake::set_player(&beacon.address(), beacon.player_port);
        intake::set_manager(&beacon.manager_url());
        intake::set_overrides(Overrides {
            fps: config.display.fps,
            ..run.overrides.clone()
        });
        let name = if config.name.trim().is_empty() {
            intake::remote::remote_id(&cache_dir)
        } else {
            config.name.clone()
        };
        let mut remote = RemoteSession {
            app: app.clone(),
            beacon: beacon.clone(),
            theme: theme.clone(),
            config_version,
            same_meter: matches!(player.theme, ThemeChoice::Follow { same_meter: true }),
            follow,
            generation,
            status_at: Instant::now(),
            received_at_status: 0,
            name,
            page,
            probe: None,
            unread_text,
            play_here: playhere::Run::new(app.config().play_here_device),
            gallery: gallery::Run::new(&app.cache, standing.take()),
            ways: gallery::ways(
                &player.theme,
                config.theme_labels && face.is_some(),
                config.themes_dir.is_some(),
            ),
            // Said below, once it is known whether the interface is drawn.
            player_page: false,
            bars_said: None,
            settings: settings_mark
                .filter(|_| !follow)
                .map(|mark| PlayerSettings {
                    mark,
                    home: home.clone(),
                    player: player_http.clone(),
                    choice: choice.clone(),
                    changes: Arc::new(AtomicU64::new(0)),
                    asking: Arc::new(AtomicBool::new(false)),
                }),
            // A session begun from what was kept: the player's manager is
            // asked beside it, and its first answer starts the session
            // again, when the normal start brings what the player has now.
            away_run: from_kept.as_ref().map(|(word, _, _)| {
                let stop = Arc::new(AtomicBool::new(false));
                let answered = Arc::new(AtomicBool::new(false));
                let (host, port) = (player.host.clone(), player.manager_port);
                let said = answered.clone();
                watch_for_player(
                    move || Beacon::ask_manager(&host, port).1.is_none(),
                    RETRY,
                    stop.clone(),
                    move || said.store(true, Ordering::Release),
                );
                AwayRun {
                    stop,
                    answered,
                    language: word.language.clone(),
                    forecast: load_forecast(&home),
                }
            }),
            link: LinkWatch::default(),
            away_said: false,
            kept: kept_word,
            forecast_kept: None,
            forecast_place: load_place(&home),
            forecast_home: home.clone(),
            own_forecast: OwnForecast::start(),
            own_reading: None,
            forecast_at: Instant::now(),
        };
        // The page's words on an absence are a session's own: the ones of
        // the session before are let go.
        let kept_at = from_kept.as_ref().map_or(0, |(word, _, _)| word.at);
        app.set_status(|s| {
            s.away_since = 0;
            s.kept_at = kept_at;
        });
        if let ThemeChoice::Own { meter, .. } | ThemeChoice::Local { meter, .. } = &player.theme {
            logline::say!(
                Info,
                "remotes",
                "own theme {theme}, meter {}{}",
                meter.meter_value(),
                if matches!(player.theme, ThemeChoice::Local { .. }) {
                    " (from this machine)"
                } else {
                    ""
                }
            );
        }
        // A display that carries a face draws it as this remote's setting
        // says: where the player's own screen shows it, always, or never.
        let shown = face.is_some() && config.face.shows(sync.face_owner());
        if face.is_some() {
            logline::say!(
                Info,
                "remotes",
                "face: {} (this remote: {:?}; the player's screen: {})",
                if shown { "shown" } else { "not shown" },
                config.face,
                if sync.face_owner().is_empty() {
                    "not said"
                } else {
                    sync.face_owner()
                }
            );
        }
        app.begin_face(shown);
        remote.offer_player_page(config.player_page, shown);
        let mut no_face = None;
        let face_here = if shown { &mut *face } else { &mut no_face };
        view.clear();
        match session(&run, Some(&mut remote), &mut window, face_here) {
            Outcome::Exit(code) => return code,
            Outcome::Reload(why) => {
                standing = remote.gallery_standing();
                // A player that answered the watch is given its full wait
                // at the start that follows, slow as it may be to answer.
                full_wait = remote.player_answered();
                logline::say!(Info, "remotes", "around again ({why})");
                app.set_phase(&format!("starting again: {why}"));
                continue;
            }
        }
    }
}

#[cfg(test)]
mod player_page_tests {
    use super::{page_word, player_page_words, PageWord};

    #[test]
    fn the_word_for_the_players_page_is_the_remotes_own_and_opens_only_where_offered() {
        let word = intake::Command::new(lead::PLAYER_PAGE);
        assert_eq!(page_word(true, &word), PageWord::Open);
        assert_eq!(
            page_word(false, &word),
            PageWord::Refused,
            "with the extra off the word opens nothing, and is not the player's either"
        );
        for other in ["play-here", "toggle", "player-page.more", ""] {
            let other = intake::Command::new(other);
            assert_eq!(page_word(true, &other), PageWord::Other);
            assert_eq!(page_word(false, &other), PageWord::Other);
        }
    }

    #[test]
    fn the_status_row_says_where_the_tile_leads_and_how_its_last_press_went() {
        let url = "http://192.168.1.5:3000";
        assert_eq!(
            player_page_words(url, None),
            "on the sheet, opens http://192.168.1.5:3000 in this machine's browser"
        );
        assert!(player_page_words(url, Some(&Ok(())))
            .ends_with(" · the last press was handed to the system"));
        assert!(
            player_page_words(url, Some(&Err("no xdg-open".to_string())))
                .ends_with(" · the last press could not open it: no xdg-open")
        );
    }
}

#[cfg(test)]
mod away_tests {
    use super::{
        forecast_from, forecast_said, forecast_to_keep, home_of, keep_forecast, keep_place,
        kept_start, load_forecast, load_place, watch_for_player, FaceShown, Kept, LinkWatch,
        AWAY_AFTER, KEPT_FORECAST, KEPT_PLACE, KEPT_WORD,
    };
    use intake::remote::Beacon;
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("glass-away-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The word of a player as its manager answers for it.
    fn word() -> Kept {
        let beacon = Beacon {
            name: "Living room".into(),
            host: "player.local".into(),
            frames_port: 5580,
            channel_port: 5581,
            manager_port: 5582,
            player_port: 3000,
            release: "0.11.90".into(),
            ..Default::default()
        };
        Kept::of(&beacon, "de", 1_797_000_000)
    }

    #[test]
    fn the_players_word_is_kept_whole_and_read_back_as_the_player_it_named() {
        let home = scratch("word");
        assert_eq!(Kept::load(&home), None, "a player never shown left none");
        let kept = word();
        kept.save(&home).unwrap();
        assert_eq!(Kept::load(&home), Some(kept.clone()));
        assert!(
            !home.join(format!("{KEPT_WORD}.part")).exists(),
            "written beside and moved in: nothing is left beside it"
        );
        // The player it names, at the address the settings give now.
        let beacon = kept.beacon("192.168.1.20");
        assert_eq!(beacon.name, "Living room");
        assert_eq!(beacon.address(), "192.168.1.20");
        assert_eq!(
            (
                beacon.frames_port,
                beacon.channel_port,
                beacon.manager_port,
                beacon.player_port
            ),
            (5580, 5581, 5582, 3000)
        );
        assert_eq!(beacon.release, "0.11.90");
        assert_eq!(beacon.manager_url(), "http://192.168.1.20:5582");
        // A player that gave no name is named by its address, as one that
        // answers is.
        let unnamed = Kept {
            name: String::new(),
            ..kept.clone()
        };
        assert_eq!(unnamed.beacon("player.local").name, "player.local");
        // A later word takes the earlier one's place whole.
        let later = Kept {
            language: "fr".into(),
            at: 1_797_000_600,
            ..kept
        };
        later.save(&home).unwrap();
        assert_eq!(Kept::load(&home), Some(later));
        let _ = std::fs::remove_dir_all(&home);
    }

    /// The forecast's place as the player named it is kept whole beside
    /// its word, read back as it was kept, and taken away at a word that
    /// names none; what cannot be read as a place is none.
    #[test]
    fn the_forecasts_place_is_kept_whole_read_back_and_taken_away_at_the_players_word() {
        let home = scratch("forecast-place");
        assert_eq!(load_place(&home), None, "a player never shown left none");
        keep_place(&home, None).expect("nothing to take away is no fault");
        let oslo = lead::ForecastPlace::of("Oslo, Norway", "F", Some(59.9139), Some(10.7522))
            .expect("a place");
        keep_place(&home, Some(&oslo)).unwrap();
        assert_eq!(load_place(&home), Some(oslo.clone()));
        assert!(
            !home.join(format!("{KEPT_PLACE}.part")).exists(),
            "moved in, nothing left beside it"
        );
        let whole = std::fs::read(home.join(KEPT_PLACE)).unwrap();
        for at in [0, 1, whole.len() / 2, whole.len() - 1] {
            std::fs::write(home.join(KEPT_PLACE), &whole[..at]).unwrap();
            assert_eq!(load_place(&home), None, "cut at {at}");
        }
        for text in [
            "",
            "null",
            "[]",
            r#"{"name":"","unit":"C","latitude":1,"longitude":2}"#,
            r#"{"name":"x","unit":"C","latitude":91,"longitude":2}"#,
        ] {
            std::fs::write(home.join(KEPT_PLACE), text).unwrap();
            assert_eq!(load_place(&home), None, "{text}");
        }
        keep_place(&home, Some(&oslo)).unwrap();
        // The reading kept beside it is its own file: neither touches the other.
        keep_forecast(&home, Some(&reading(1_797_010_800))).unwrap();
        keep_place(&home, None).unwrap();
        assert_eq!(load_place(&home), None, "the player named none");
        assert!(!home.join(KEPT_PLACE).exists());
        assert!(load_forecast(&home).is_some());
        keep_place(&home, Some(&oslo)).unwrap();
        keep_forecast(&home, None).unwrap();
        assert_eq!(load_place(&home), Some(oslo));
    }

    /// Where the reading held is from, for the page: this remote's own
    /// while the one it read is the one held, the player's once it has
    /// said its word, else kept; nothing where none is held.
    #[test]
    fn the_page_is_told_whose_reading_is_held() {
        let (kept, own) = (reading(1_797_010_800), reading(1_797_020_000));
        let read = (own.clone(), "MET Norway");
        assert_eq!(forecast_from(None, Some(&read), true), "");
        assert_eq!(forecast_from(Some(&kept), None, false), "kept");
        assert_eq!(forecast_from(Some(&kept), None, true), "player");
        assert_eq!(forecast_from(Some(&own), Some(&read), false), "MET Norway");
        assert_eq!(
            forecast_from(Some(&own), Some(&read), true),
            "MET Norway",
            "the player was heard earlier in this session, then went away"
        );
        assert_eq!(
            forecast_from(Some(&kept), Some(&read), true),
            "player",
            "the player is back and its word stands over this remote's own"
        );
    }

    /// A reading as the player says it, ending at `until`.
    fn reading(until: i64) -> lead::Weather {
        lead::Weather {
            place: "Krakow".into(),
            unit: "C".into(),
            now: Some(13.6),
            code: 3,
            day: true,
            today: 61,
            low: 8.9,
            high: 17.2,
            rain: Some(64),
            at: until - 3 * 3600,
            until,
            hours: vec![lead::Hour {
                hour: 14,
                ..Default::default()
            }],
            days: vec![lead::Day::default(); 7],
        }
    }

    /// The player's last forecast is kept whole beside its word and read
    /// back as it was said, the hours and the week with it; a later
    /// reading stands in its place; the player's word that there is none
    /// takes the kept one away, and taking away where none is kept is no
    /// fault.
    #[test]
    fn the_players_forecast_is_kept_whole_read_back_and_taken_away_at_its_word() {
        let home = scratch("forecast");
        assert_eq!(load_forecast(&home), None, "a player never shown left none");
        keep_forecast(&home, None).expect("nothing to take away is no fault");
        let first = reading(1_797_010_800);
        keep_forecast(&home, Some(&first)).unwrap();
        assert_eq!(load_forecast(&home), Some(first.clone()));
        assert!(
            !home.join(format!("{KEPT_FORECAST}.part")).exists(),
            "moved in whole, nothing left beside"
        );
        let later = lead::Weather {
            high: 21.0,
            ..reading(1_797_021_600)
        };
        keep_forecast(&home, Some(&later)).unwrap();
        assert_eq!(load_forecast(&home), Some(later));
        keep_forecast(&home, None).unwrap();
        assert_eq!(load_forecast(&home), None, "the player said there is none");
        assert!(!home.join(KEPT_FORECAST).exists());
        let _ = std::fs::remove_dir_all(&home);
    }

    /// Only a reading that says its end is kept or started from: one with
    /// no end (a player before 0.11.83) would be shown at a later start
    /// whatever its age. And a file cut short, or not a reading, is none.
    #[test]
    fn a_forecast_with_no_end_or_cut_short_is_none_to_start_from() {
        let endless = reading(0);
        assert_eq!(forecast_to_keep(Some(&endless)), None);
        assert_eq!(forecast_to_keep(None), None);
        let ending = reading(1_797_010_800);
        assert_eq!(forecast_to_keep(Some(&ending)), Some(&ending));
        let home = scratch("forecast-cut");
        // One with no end that reached the file all the same is not read.
        std::fs::write(
            home.join(KEPT_FORECAST),
            serde_json::to_string(&endless).unwrap(),
        )
        .unwrap();
        assert_eq!(load_forecast(&home), None, "no end said");
        let whole = serde_json::to_string(&ending).unwrap();
        for at in [0, 1, whole.len() / 3, whole.len() / 2, whole.len() - 1] {
            std::fs::write(home.join(KEPT_FORECAST), &whole[..at]).unwrap();
            assert_eq!(load_forecast(&home), None, "cut at {at}");
        }
        for text in ["[]", "{}", "not json", r#"{"until":1797010800}"#] {
            std::fs::write(home.join(KEPT_FORECAST), text).unwrap();
            assert_eq!(load_forecast(&home), None, "{text}");
        }
        std::fs::write(home.join(KEPT_FORECAST), &whole).unwrap();
        assert_eq!(load_forecast(&home), Some(ending));
        let _ = std::fs::remove_dir_all(&home);
    }

    /// What the page is told of the forecast a display holds, by the
    /// display's own clock: none, held with its end, or over with it.
    #[test]
    fn the_page_is_told_whether_the_reading_held_still_holds() {
        let held = reading(1_797_010_800);
        assert_eq!(forecast_said(None, 1_797_000_000), ("none", 0));
        assert_eq!(
            forecast_said(Some(&held), 1_797_000_000),
            ("held", 1_797_010_800)
        );
        assert_eq!(
            forecast_said(Some(&held), 1_797_010_800),
            ("held", 1_797_010_800),
            "its last second"
        );
        assert_eq!(
            forecast_said(Some(&held), 1_797_010_801),
            ("over", 1_797_010_800)
        );
        assert_eq!(
            forecast_said(Some(&reading(0)), i64::MAX),
            ("held", 0),
            "a reading in this session that names no end"
        );
    }

    #[test]
    fn a_word_cut_short_or_without_its_ports_is_no_word_to_start_from() {
        let home = scratch("cut");
        let whole = serde_json::to_string_pretty(&word()).unwrap();
        // Cut anywhere: never a word.
        for at in [0, 1, whole.len() / 3, whole.len() / 2, whole.len() - 1] {
            std::fs::write(home.join(KEPT_WORD), &whole[..at]).unwrap();
            assert_eq!(Kept::load(&home), None, "cut at {at}");
        }
        std::fs::write(home.join(KEPT_WORD), &whole).unwrap();
        assert_eq!(Kept::load(&home), Some(word()));
        // Not a word at all, and one whose ports are not all there.
        for text in [
            "[]",
            "{}",
            "not json",
            r#"{"name":"x","frames_port":5580,"channel_port":5581,"manager_port":5582}"#,
            r#"{"name":"x","frames_port":0,"channel_port":5581,"manager_port":5582,"player_port":3000}"#,
        ] {
            std::fs::write(home.join(KEPT_WORD), text).unwrap();
            assert_eq!(Kept::load(&home), None, "{text}");
        }
        // A word of an earlier release that kept less still reads: what it
        // did not say is empty.
        std::fs::write(
            home.join(KEPT_WORD),
            r#"{"frames_port":5580,"channel_port":5581,"manager_port":5582,"player_port":3000}"#,
        )
        .unwrap();
        let bare = Kept::load(&home).expect("its ports are a word");
        assert_eq!(
            (bare.name.as_str(), bare.language.as_str(), bare.at),
            ("", "", 0)
        );
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn each_player_has_a_folder_of_its_own_named_by_its_address_as_set() {
        let cache = Path::new("/cache");
        assert_eq!(
            home_of(cache, "player.local"),
            Path::new("/cache/player.local")
        );
        assert_eq!(
            home_of(cache, "192.168.1.20"),
            Path::new("/cache/192.168.1.20")
        );
        assert_eq!(home_of(cache, "fe80::1"), Path::new("/cache/fe80__1"));
        assert_eq!(home_of(cache, "a/b"), Path::new("/cache/a_b"));
        assert_ne!(
            home_of(cache, "player.local"),
            home_of(cache, "another.local"),
            "another player chosen starts from its own folder, or from none"
        );
    }

    #[test]
    fn a_start_begins_from_what_was_kept_only_where_all_of_it_is_here_and_the_face_is_shown() {
        let all = |built, face, owner, kept, theme, text| {
            kept_start(built, face, owner, kept, theme, text).is_some()
        };
        let theme = "1280x400_gold";
        // The player's own screen shows the Glass interface, and this
        // remote follows it; or this remote shows it always.
        assert!(all(
            true,
            FaceShown::Follow,
            "glass-evo",
            Some(word()),
            theme,
            true
        ));
        assert!(all(
            true,
            FaceShown::Always,
            "kiosk",
            Some(word()),
            theme,
            true
        ));
        assert!(all(true, FaceShown::Always, "", Some(word()), theme, true));
        assert_eq!(
            kept_start(
                true,
                FaceShown::Follow,
                "glass-evo",
                Some(word()),
                theme,
                true
            ),
            Some(word()),
            "with the word that was kept"
        );
        // A display that carries no Glass interface has no screen of its
        // own: the status screen, as ever.
        assert!(!all(
            false,
            FaceShown::Always,
            "glass-evo",
            Some(word()),
            theme,
            true
        ));
        // One that carries it and does not show it: the same.
        assert!(!all(
            true,
            FaceShown::Off,
            "glass-evo",
            Some(word()),
            theme,
            true
        ));
        assert!(!all(
            true,
            FaceShown::Follow,
            "kiosk",
            Some(word()),
            theme,
            true
        ));
        assert!(
            !all(true, FaceShown::Follow, "", Some(word()), theme, true),
            "a player that never said whose its screen is"
        );
        // A player never shown: no word, no theme in the ledger.
        assert!(!all(true, FaceShown::Always, "glass-evo", None, "", false));
        // Any one part missing: the word, the ledger's theme, the text of
        // the theme the kept configuration names.
        assert!(!all(
            true,
            FaceShown::Always,
            "glass-evo",
            None,
            theme,
            true
        ));
        assert!(!all(
            true,
            FaceShown::Always,
            "glass-evo",
            Some(word()),
            "",
            true
        ));
        assert!(!all(
            true,
            FaceShown::Always,
            "glass-evo",
            Some(word()),
            theme,
            false
        ));
    }

    #[test]
    fn the_watch_asks_at_once_then_at_its_rest_and_ends_at_the_first_answer() {
        let asks = Arc::new(AtomicUsize::new(0));
        let first_ask_after = Arc::new(std::sync::Mutex::new(None));
        let answered = Arc::new(AtomicUsize::new(0));
        let rest = Duration::from_millis(120);
        let began = Instant::now();
        let watch = {
            let (asks, first, answered) = (asks.clone(), first_ask_after.clone(), answered.clone());
            watch_for_player(
                move || {
                    first.lock().unwrap().get_or_insert(began.elapsed());
                    // The third ask is answered.
                    asks.fetch_add(1, Ordering::AcqRel) + 1 == 3
                },
                rest,
                Arc::new(AtomicBool::new(false)),
                move || {
                    answered.fetch_add(1, Ordering::AcqRel);
                },
            )
        };
        watch.join().unwrap();
        let took = began.elapsed();
        assert_eq!(asks.load(Ordering::Acquire), 3, "no ask after the answer");
        assert_eq!(answered.load(Ordering::Acquire), 1, "said once");
        assert!(
            first_ask_after.lock().unwrap().unwrap() < rest,
            "the first ask does not wait out a rest"
        );
        assert!(
            took >= rest * 2,
            "two rests lay between three asks: {took:?}"
        );
    }

    #[test]
    fn a_watch_that_is_stopped_ends_without_a_word() {
        // Stopped in its rest: it ends within the rest, not at its end.
        let stop = Arc::new(AtomicBool::new(false));
        let asks = Arc::new(AtomicUsize::new(0));
        let answered = Arc::new(AtomicBool::new(false));
        let began = Instant::now();
        let watch = {
            let (asks, answered) = (asks.clone(), answered.clone());
            watch_for_player(
                move || {
                    asks.fetch_add(1, Ordering::AcqRel);
                    false
                },
                Duration::from_secs(30),
                stop.clone(),
                move || answered.store(true, Ordering::Release),
            )
        };
        while asks.load(Ordering::Acquire) == 0 {
            std::thread::sleep(Duration::from_millis(5));
        }
        stop.store(true, Ordering::Release);
        watch.join().unwrap();
        assert!(began.elapsed() < Duration::from_secs(10));
        assert_eq!(asks.load(Ordering::Acquire), 1);
        assert!(!answered.load(Ordering::Acquire));

        // Stopped while an ask is under way that the player then answers:
        // the session ended another way, and the answer is dropped.
        let stop = Arc::new(AtomicBool::new(false));
        let answered = Arc::new(AtomicBool::new(false));
        let watch = {
            let (stop_in_ask, answered) = (stop.clone(), answered.clone());
            watch_for_player(
                move || {
                    stop_in_ask.store(true, Ordering::Release);
                    true
                },
                Duration::from_millis(10),
                stop,
                move || answered.store(true, Ordering::Release),
            )
        };
        watch.join().unwrap();
        assert!(!answered.load(Ordering::Acquire));
    }

    #[test]
    fn the_face_is_told_away_once_the_link_has_been_down_for_the_grace_and_no_sooner() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let grace = AWAY_AFTER.as_millis() as u64;
        // A link that is up from the first look is never away.
        let mut link = LinkWatch::default();
        assert!(!link.away(true, at(0)));
        assert!(!link.away(true, at(grace * 3)));
        assert_eq!(link.down_for(at(grace * 3)), Duration::ZERO);
        // A session whose channel is not up yet in its first frames, and a
        // player's plugin that starts again after an update (six seconds
        // at the takes): no absence.
        let mut link = LinkWatch::default();
        assert!(!link.away(false, at(0)));
        assert!(!link.away(false, at(6_000)));
        assert!(!link.away(true, at(6_100)));
        // Down for the grace: away, counted from the first look that found
        // it down.
        assert!(!link.away(false, at(10_000)));
        assert!(!link.away(false, at(10_000 + grace - 1)));
        assert!(link.away(false, at(10_000 + grace)));
        assert_eq!(link.down_for(at(10_000 + grace)), AWAY_AFTER);
        assert!(
            link.away(false, at(10_000 + grace * 20)),
            "for as long as it is"
        );
        // Back: at once no longer, and a new loss counts anew.
        assert!(!link.away(true, at(300_000)));
        assert_eq!(link.down_for(at(300_000)), Duration::ZERO);
        assert!(!link.away(false, at(300_100)));
        assert!(!link.away(false, at(300_100 + grace - 1)));
        assert!(link.away(false, at(300_100 + grace)));
    }
}

#[cfg(test)]
mod steps_tests {
    use super::takes_steps;

    #[test]
    fn a_design_follows_its_own_bars_from_the_first_release_whose_files_say_what_they_show() {
        use super::{bars_said, follows_bars};
        assert!(follows_bars("0.11.55"));
        assert!(follows_bars("0.11.56") && follows_bars("0.12.0") && follows_bars("1.0.0"));
        assert!(!follows_bars("0.11.54") && !follows_bars("0.11.5"));
        assert!(
            !follows_bars(""),
            "a player that names no release is an older one"
        );
        // The page's words: the design's own number, of what is measured.
        assert_eq!(bars_said(Some(Some(64)), 256), "64 of the 256 measured");
        assert_eq!(bars_said(Some(Some(256)), 256), "256, all that is measured");
        assert_eq!(bars_said(Some(None), 128), "128, all that is measured");
        assert_eq!(
            bars_said(Some(Some(256)), 64),
            "64: the design names 256, more than the player's theme is measured in"
        );
        assert_eq!(
            bars_said(None, 256),
            "",
            "no design of the analyser's on show"
        );
        assert_eq!(bars_said(Some(Some(64)), 0), "", "nothing measured yet");
    }

    #[test]
    fn a_player_takes_a_stepped_meter_from_the_first_release_that_knows_the_word() {
        assert!(takes_steps("0.11.48"));
        assert!(takes_steps("0.12.0") && takes_steps("1.0.0"));
        assert!(!takes_steps("0.11.47") && !takes_steps("0.9.99"));
        assert!(
            !takes_steps("") && !takes_steps("a release"),
            "a player that names no release is not sent the word"
        );
    }
}

#[cfg(test)]
mod status_lines {
    use super::wrapped;

    // A face of fixed pitch stands in: ten pixels a character.
    fn ten(text: &str) -> u32 {
        text.chars().count() as u32 * 10
    }

    #[test]
    fn a_line_wider_than_the_screen_goes_on_in_the_next_and_loses_no_word() {
        let hint = "Hold a finger on the screen for two seconds to leave full screen or quit.";
        let lines = wrapped(hint, 680, &ten);
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(
            lines.iter().all(|l| ten(l) <= 680),
            "none is wider: {lines:?}"
        );
        assert_eq!(lines.join(" "), hint, "every word, in its order");
    }

    #[test]
    fn a_line_that_fits_is_left_as_it_is() {
        assert_eq!(
            wrapped("  Settings: http://a.b:5583/", 680, &ten),
            vec!["  Settings: http://a.b:5583/"]
        );
        assert_eq!(
            wrapped("", 680, &ten),
            vec![""],
            "an empty line stays a line"
        );
    }

    #[test]
    fn a_word_wider_than_the_screen_keeps_a_line_of_its_own() {
        let long = "x".repeat(90);
        let lines = wrapped(&format!("see {long} there"), 680, &ten);
        assert_eq!(lines, vec!["see".to_string(), long, "there".to_string()]);
    }
}
