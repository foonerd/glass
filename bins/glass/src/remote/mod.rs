//! A remote display's own affairs: its configuration, its state for its
//! page, and the page itself, served from a thread of its own on a port
//! of its own. The frame loop never waits on any of this: the page reads a
//! snapshot and a change lands as a new generation number the loop looks
//! at once a frame.

#[cfg(target_os = "linux")]
pub mod alsa;
pub mod bars;
pub mod config;
pub mod exit;
pub mod gallery;
pub mod own_forecast;
pub mod playhere;
pub mod run;
pub mod signing;
pub mod upgrade;

use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use serde_json::{json, Value};
use tiny_http::{Header, Method, Request, Response, Server};

use config::{Player, RemoteConfig, ThemeChoice};
use intake::remote::{Beacon, DEFAULT_BEACON_PORT};

const PAGE: &str = include_str!("page.html");
/// The report's forms, one script with the Manager's page: compose, the
/// forum cut, the issue body, the file name.
const REPORT_JS: &str = include_str!("../../../../plugin/manager/report.js");

/// What the page shows about the display right now.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Status {
    /// `no player`, `syncing`, `showing`, `waiting`, or a problem in words.
    pub phase: String,
    pub player: String,
    pub host: String,
    pub connected: bool,
    pub frames_per_s: f32,
    pub received: u64,
    pub refused: u64,
    pub theme: String,
    pub meter: String,
    /// The bars of the spectrum design on show: how many it draws of how
    /// many the player's theme is measured in; empty where the meter has
    /// no such design.
    #[serde(default)]
    pub bars: String,
    pub screen: [u32; 2],
    pub synced: String,
    pub player_release: String,
    pub since: String,
    /// The frame rate in force, which the governor may have lowered.
    pub rate: u32,
    /// This page's address on the network, once known.
    pub page: String,
    /// The screens this machine has, once the window opened.
    pub monitors: Vec<MonitorInfo>,
    /// Whether the face this display carries is drawn in this session.
    pub face_shown: bool,
    /// The bar of controls as this session composed it: shown or hidden,
    /// by the look or by this remote's own word; empty before the face drew.
    pub controls: String,
    /// What fills the screen where the theme leaves it bare, as this session
    /// resolved it: "the album art blurred" or "a dark colour"; empty before
    /// the first frame.
    pub backdrop: String,
    /// The movie's picture on this remote, in words: off on the player, no
    /// box in the meter, the decoder this machine lacks, or the file
    /// showing through the decoder that serves and the delay applied.
    pub movie: String,
    /// What draws the frames, once the window opened: the video driver, the
    /// renderer, whether it draws in software, and on Windows the adapter
    /// that draws the desktop (Microsoft's own stand-in where there is no
    /// graphics driver, which is where SDL's own renderer is chosen).
    pub driver: String,
    pub renderer: String,
    pub software: bool,
    pub adapter: String,
    /// Where the window on an X server is not the size the display draws
    /// for (a full screen that did not take, as with no window manager):
    /// what is so and what to do, in words; empty where all is as asked.
    pub window: String,
    /// Whose the player's screen is, as the last sync heard it.
    pub face_owner: String,
    /// Play here on this remote: the switch, the volume, what the sound is
    /// doing in words, and the stream's shape while one is on.
    pub play_here: playhere::PlayHereStatus,
    /// The language of the face's dates in force: this remote's own where
    /// set, else the player's; empty before the session began.
    pub language: String,
    /// The player's own page from the face's sheet, where this remote
    /// offers it: where the tile leads, and how its last press went, or
    /// why a remote with the extra on does not offer it; empty where the
    /// extra is off.
    pub player_page: String,
    /// The themes folder of this machine as it was last read, in words:
    /// where its themes were looked for and how many were found, or why
    /// it could not be read, with what stands between this program and
    /// the device's files where that is the matter; empty where none was
    /// read since the start.
    pub folder: String,
    /// When that was, in seconds since 1970.
    pub folder_at: u64,
    /// Since when the player has not answered this session, in seconds
    /// since 1970, once its face is told that the player is away: the
    /// moment its channel was first found down, or the session's start
    /// where it began from what was kept. 0 while the player is reached,
    /// and before a session began.
    pub away_since: u64,
    /// In a session begun from what was kept of a player that did not
    /// answer: when the sync that left it here ended, in seconds since
    /// 1970. 0 in every other session.
    pub kept_at: u64,
    /// The forecast this display holds, by its own clock, said once a
    /// second by a session: `none` where no reading is held, `held` while
    /// the reading holds, `over` once its end has passed. Empty before a
    /// session said it. The reading is the player's last, heard in this
    /// session or kept from an earlier one, or one this remote read
    /// itself while the player could not be reached.
    pub forecast: String,
    /// The second that reading ends or ended, in seconds since 1970; 0
    /// where none is held and where the reading names no end.
    pub forecast_until: i64,
    /// Where the reading held is from: `player` (the player's word in
    /// this session), `kept` (kept from an earlier session), or the name
    /// of the forecast source this remote read it from itself. Empty
    /// where none is held.
    pub forecast_from: String,
    /// When this remote next asks a forecast source itself, in seconds
    /// since 1970: set while the player cannot be reached and has named
    /// the forecast's place; 0 while the player is there, and where it
    /// named no place (the forecast is off there, or the player is one
    /// before Glass 0.12.1).
    pub forecast_next: i64,
    /// Why this remote's last ask of its own brought no reading, or what
    /// the first source said when the second served; empty otherwise.
    pub forecast_problem: String,
}

/// Who reads the themes folder of this machine, which says whether the
/// system is asked for access to the device's files where the read fails
/// for want of it: for a user's own act (the page's button, a way or a
/// folder chosen there, the face's gallery opened, turned or stepped)
/// every time; for the display's own start once per start of the program,
/// since a session starts again with every setting applied; for the page
/// looking at its lists as it loads, never.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reader {
    Act,
    Start,
    Look,
}

/// What stands between this program and the device's files, where a read
/// of the themes folder failed for it: the fact in words, and whether the
/// system was asked for the access with this read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FilesAccess {
    pub words: String,
    pub asked: bool,
}

/// A read of the themes folder: its themes or why there are none, and the
/// device's files where the access to them is the matter.
pub struct FolderRead {
    pub list: Result<Vec<config::LocalTheme>, config::Unread>,
    pub access: Option<FilesAccess>,
}

/// The device's files and this program, where a read under the themes
/// folder failed (`denied`: the system kept the file from it). On Android
/// an app reads what other apps put under Download only with access to
/// the device's files, which the app's activity knows exactly and tells:
/// without it no failure under the folder says anything else, and Android
/// is asked for it as the reader says. Elsewhere, and where the app has
/// the access, the system's own words for the failure are all there is.
#[cfg(target_os = "android")]
fn files_access(denied: bool, reader: Reader) -> Option<FilesAccess> {
    let lacking = match crate::android::storage_access() {
        Some(given) => !given,
        None => denied,
    };
    if !lacking {
        return None;
    }
    let asked = match reader {
        Reader::Act => crate::android::ask_storage_access(true),
        Reader::Start => crate::android::ask_storage_access(false),
        Reader::Look => false,
    };
    Some(FilesAccess {
        words: "Android has not given this app access to the device's files".to_string(),
        asked,
    })
}

#[cfg(not(target_os = "android"))]
fn files_access(_denied: bool, _reader: Reader) -> Option<FilesAccess> {
    None
}

/// What this machine has for the display to run, for the page's
/// Prerequisites panel and the support bundle.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Prerequisites {
    pub version: String,
    pub arch: String,
    pub os: String,
    pub exe: String,
    pub under_service: bool,
    pub previous_kept: bool,
    pub on_trial: bool,
    pub face: String,
    /// Files in the home's font folders: the plugin's, the player's web
    /// fonts, the uploaded ones.
    pub fonts: [usize; 3],
    pub config_path: String,
    pub cache_path: String,
    pub home_path: String,
    pub cache_writable: bool,
    /// Free bytes where the cache is; 0 where the system does not say.
    pub cache_free: u64,
    /// The system's version where the program knows it: Android's API
    /// level, which says what access to the device's files is there.
    pub system: String,
    /// Whether the system has given this program access to the device's
    /// files, where it is one that gives it, Android: "given", "not
    /// given"; empty elsewhere.
    pub files_access: String,
}

/// The system's version and the access to the device's files, where the
/// system is Android and the app's activity has told them.
#[cfg(target_os = "android")]
fn system_and_files_access() -> (String, String) {
    let api = crate::android::api_level();
    (
        if api > 0 {
            format!("API {api}")
        } else {
            String::new()
        },
        match crate::android::storage_access() {
            Some(true) => "given".to_string(),
            Some(false) => "not given".to_string(),
            None => String::new(),
        },
    )
}

#[cfg(not(target_os = "android"))]
fn system_and_files_access() -> (String, String) {
    (String::new(), String::new())
}

/// Whether a folder takes a file now, by writing and removing one.
fn writable(dir: &std::path::Path) -> bool {
    let probe = dir.join(".glass-writable");
    match std::fs::write(&probe, b"x") {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// Free bytes on the file system under `dir`; 0 where it cannot be asked.
#[cfg(unix)]
fn free_bytes(dir: &std::path::Path) -> u64 {
    use std::os::unix::ffi::OsStrExt;
    let Ok(path) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else {
        return 0;
    };
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: a C string that lives through the call and a struct the call fills.
    if unsafe { libc::statvfs(path.as_ptr(), &mut stat) } != 0 {
        return 0;
    }
    (stat.f_bavail as u64).saturating_mul(stat.f_frsize as u64)
}

#[cfg(not(unix))]
fn free_bytes(_dir: &std::path::Path) -> u64 {
    0
}

fn files_in(dir: &std::path::Path) -> usize {
    std::fs::read_dir(dir)
        .map(|entries| entries.flatten().filter(|e| e.path().is_file()).count())
        .unwrap_or(0)
}

/// What the page's Connection panel shows: the paths to the player, each
/// tried from this side, and the probe of the frames path judged from
/// both ends. The words are the page's; this carries states and numbers.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Connection {
    /// Seconds since 1970 of the last Check now; 0 before one.
    pub checked_at: u64,
    /// The TCP paths: the Manager, the channel, the player's own web.
    pub tcp: Vec<TcpPath>,
    /// The frames path over UDP, judged by a probe.
    pub probe: Probe,
    /// The port this remote hears frames on, 0 before a session binds one.
    pub frames_port: u16,
    /// The player's ports as its beacon says them, for the rule table.
    pub player: PlayerPorts,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct PlayerPorts {
    pub host: String,
    pub frames: u16,
    pub channel: u16,
    pub manager: u16,
    pub web: u16,
    pub beacon: u16,
}

/// One TCP path tried with a connect: `open`, `refused` (nothing listens
/// there), `timeout` (dropped on the way), `unreachable` (no route, or a
/// name that does not resolve), or `error` with the words.
#[derive(Clone, Debug, Default, Serialize)]
pub struct TcpPath {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub state: String,
    pub detail: String,
    pub ms: u64,
}

/// The frames path's probe: `idle` (none asked), `running`, `arrived`
/// (UDP in is open), `blocked` (the player sent and nothing came),
/// `not-sent` (the player could not send: no port known, an older
/// player), `no-answer` (the channel took the request and said nothing),
/// `no-channel` (the request could not be sent).
#[derive(Clone, Debug, Default, Serialize)]
pub struct Probe {
    pub state: String,
    pub sent: u32,
    pub arrived: u64,
    pub to: String,
    pub at: u64,
}

/// The probe's verdict from what arrived, what the player said it sent,
/// and whether the wait is over; none while there is still something to
/// wait for.
pub fn probe_verdict(arrived: u64, sent: Option<u32>, waited: bool) -> Option<&'static str> {
    if arrived > 0 {
        return Some("arrived");
    }
    if !waited {
        return None;
    }
    Some(match sent {
        None => "no-answer",
        Some(0) => "not-sent",
        Some(_) => "blocked",
    })
}

/// A TCP connect's outcome as a state word, from the error's kind.
pub fn tcp_state(err: &std::io::Error) -> &'static str {
    use std::io::ErrorKind;
    match err.kind() {
        ErrorKind::ConnectionRefused => "refused",
        ErrorKind::TimedOut | ErrorKind::WouldBlock => "timeout",
        ErrorKind::HostUnreachable
        | ErrorKind::NetworkUnreachable
        | ErrorKind::AddrNotAvailable => "unreachable",
        _ => "error",
    }
}

/// Seconds since 1970, for the page's "when".
pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// One TCP path tried: a connect with a short timeout, the outcome and how
/// long it took.
pub fn try_tcp(name: &str, host: &str, port: u16, timeout: Duration) -> TcpPath {
    use std::net::ToSocketAddrs;
    let started = std::time::Instant::now();
    let addrs = match (host, port).to_socket_addrs() {
        Ok(addrs) => addrs.collect::<Vec<_>>(),
        Err(err) => {
            return TcpPath {
                name: name.to_string(),
                host: host.to_string(),
                port,
                state: "unreachable".to_string(),
                detail: format!("the name does not resolve: {err}"),
                ms: started.elapsed().as_millis() as u64,
            }
        }
    };
    let mut last: Option<std::io::Error> = None;
    for addr in addrs {
        match std::net::TcpStream::connect_timeout(&addr, timeout) {
            Ok(_) => {
                return TcpPath {
                    name: name.to_string(),
                    host: host.to_string(),
                    port,
                    state: "open".to_string(),
                    detail: String::new(),
                    ms: started.elapsed().as_millis() as u64,
                }
            }
            Err(err) => last = Some(err),
        }
    }
    let (state, detail) = match last {
        Some(err) => (tcp_state(&err), err.to_string()),
        None => ("unreachable", "the name resolves to no address".to_string()),
    };
    TcpPath {
        name: name.to_string(),
        host: host.to_string(),
        port,
        state: state.to_string(),
        detail,
        ms: started.elapsed().as_millis() as u64,
    }
}

/// One screen of this machine.
#[derive(Clone, Debug, Default, Serialize)]
pub struct MonitorInfo {
    pub index: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
}

/// The remote's state shared between the frame loop and the page.
pub struct RemoteApp {
    pub path: PathBuf,
    pub cache: PathBuf,
    config: Mutex<RemoteConfig>,
    generation: AtomicU64,
    status: Mutex<Status>,
    /// A window mode the page asked for, until the display takes it.
    window_request: Mutex<Option<pane::WindowMode>>,
    /// The face the display was built with, by its name; none on the
    /// standalone remote.
    face: Mutex<Option<String>>,
    /// What this display is a release of, where it can bring itself up to
    /// date, and where an upgrade stands.
    product: Mutex<Option<upgrade::Product>>,
    upgrade: Mutex<upgrade::State>,
    /// An upgrade is in place, or the page asked: the display is to start
    /// again as the binary in its place.
    restart: AtomicBool,
    /// The page asked the display to quit: the window goes and the process
    /// leaves, the user service stopped where it runs under one.
    quit: AtomicBool,
    /// The browser this remote opened its settings page in, by its process,
    /// so the page's Close window can close it: a Chromium in its app mode
    /// with a profile of the remote's own. None where the system's own way
    /// opened the page, which leaves no process to close.
    settings_browser: Mutex<Option<i32>>,
    /// The paths to the player as last tried, for the page's Connection panel.
    connection: Mutex<Connection>,
    /// The page asked for a probe of the frames path; the session takes it.
    probe_request: AtomicBool,
    /// The player's beacon of the session on, for the connection checks.
    beacon: Mutex<Option<Beacon>>,
    /// The theme's assets as the last sync left them, for the page.
    assets: Mutex<Option<intake::support::AssetsReport>>,
    /// The home of the session on: where the player's files are kept here.
    home: Mutex<Option<PathBuf>>,
    /// Play here's switch and volume: live state, set from the page and
    /// from the face's tile, read by the session each frame; kept in the
    /// configuration quietly, with no new generation, since the sound
    /// going on or off is no reason to start the session again.
    play_here: Mutex<(bool, u8)>,
}

impl RemoteApp {
    pub fn new(path: PathBuf, cache: PathBuf, config: RemoteConfig) -> Arc<Self> {
        let play_here = (config.play_here, config.play_here_gain.min(100));
        Arc::new(Self {
            path,
            cache,
            config: Mutex::new(config),
            play_here: Mutex::new(play_here),
            generation: AtomicU64::new(1),
            status: Mutex::new(Status::default()),
            window_request: Mutex::new(None),
            face: Mutex::new(None),
            product: Mutex::new(None),
            upgrade: Mutex::new(upgrade::State {
                phase: "idle".to_string(),
                ..Default::default()
            }),
            restart: AtomicBool::new(false),
            quit: AtomicBool::new(false),
            settings_browser: Mutex::new(None),
            connection: Mutex::new(Connection {
                probe: Probe {
                    state: "idle".to_string(),
                    ..Default::default()
                },
                ..Default::default()
            }),
            probe_request: AtomicBool::new(false),
            beacon: Mutex::new(None),
            assets: Mutex::new(None),
            home: Mutex::new(None),
        })
    }

    /// The theme's assets as the sync left them, and the home they are in.
    pub fn set_assets(&self, home: Option<PathBuf>, report: Option<intake::support::AssetsReport>) {
        *self.home.lock().unwrap_or_else(|e| e.into_inner()) = home;
        *self.assets.lock().unwrap_or_else(|e| e.into_inner()) = report;
    }

    pub fn assets(&self) -> Option<intake::support::AssetsReport> {
        self.assets
            .lock()
            .map(|a| a.clone())
            .unwrap_or_else(|e| e.into_inner().clone())
    }

    /// What this machine has for the display to run, read now.
    pub fn prerequisites(&self) -> Prerequisites {
        let home = self.home.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let fonts = match &home {
            Some(home) => [
                files_in(&home.join("fonts")),
                files_in(&home.join("webfonts")),
                files_in(&home.join("customfonts")),
            ],
            None => [0, 0, 0],
        };
        let exe = std::env::current_exe().unwrap_or_default();
        let previous = exe.with_file_name(match exe.file_name().and_then(|n| n.to_str()) {
            Some(name) if name.ends_with(".exe") => {
                format!("{}.prev.exe", name.trim_end_matches(".exe"))
            }
            Some(name) => format!("{name}.prev"),
            None => "glass.prev".to_string(),
        });
        let (system, files_access) = system_and_files_access();
        Prerequisites {
            version: env!("CARGO_PKG_VERSION").to_string(),
            arch: std::env::consts::ARCH.to_string(),
            os: std::env::consts::OS.to_string(),
            exe: exe.to_string_lossy().into_owned(),
            under_service: upgrade::under_service(),
            previous_kept: previous.is_file(),
            on_trial: upgrade::on_trial(&self.cache),
            face: self.face().unwrap_or_default(),
            fonts,
            config_path: self.path.to_string_lossy().into_owned(),
            cache_path: self.cache.to_string_lossy().into_owned(),
            home_path: home
                .map(|h| h.to_string_lossy().into_owned())
                .unwrap_or_default(),
            cache_writable: self.cache.is_dir() && writable(&self.cache),
            cache_free: free_bytes(&self.cache),
            system,
            files_access,
        }
    }

    /// The themes of a folder on this machine: the one way the page, the
    /// face's gallery and the display read it. What came of the read is
    /// kept for the page's Status; where it failed for want of access to
    /// the device's files, the system is asked for it as the reader says.
    pub fn folder_themes(&self, dir: &str, reader: Reader) -> FolderRead {
        let (templates, _) = config::local_roots(dir);
        let list = config::local_themes(dir);
        let (words, denied) = match &list {
            Ok(themes) => {
                let unread: Vec<_> = themes.iter().filter(|t| t.problem.is_some()).collect();
                let count = format!(
                    "{}: {} {}",
                    templates.display(),
                    themes.len(),
                    if themes.len() == 1 { "theme" } else { "themes" }
                );
                match unread.first() {
                    None => (count, None),
                    Some(first) => (
                        format!(
                            "{count}, {} of them cannot be read: {}",
                            unread.len(),
                            first.problem.as_deref().unwrap_or_default()
                        ),
                        Some(unread.iter().any(|t| t.denied)),
                    ),
                }
            }
            Err(e) => (format!("not read: {e}"), Some(e.denied)),
        };
        let access = denied.and_then(|denied| files_access(denied, reader));
        self.note_folder(words, access.as_ref());
        FolderRead { list, access }
    }

    /// A file under the themes folder that could not be read outside a
    /// read of the whole folder, as the chosen theme's text at the
    /// display's start: kept for the page's Status, and the system asked
    /// as the reader says where access to the device's files is the matter.
    pub fn folder_file_unread(
        &self,
        file: &std::path::Path,
        e: &std::io::Error,
        reader: Reader,
    ) -> Option<FilesAccess> {
        let unread = config::Unread::of(file, e);
        let access = files_access(unread.denied, reader);
        self.note_folder(format!("not read: {unread}"), access.as_ref());
        access
    }

    fn note_folder(&self, mut words: String, access: Option<&FilesAccess>) {
        if let Some(access) = access {
            words.push_str(". ");
            words.push_str(&access.words);
            if access.asked {
                words.push_str(", and it was asked for it");
            }
        }
        self.set_status(|s| {
            s.folder = words;
            s.folder_at = now_secs();
        });
    }

    /// The player's beacon for the session on, said when a session starts.
    pub fn set_beacon(&self, beacon: Option<Beacon>) {
        let ports = beacon.as_ref().map(|b| PlayerPorts {
            host: b.address(),
            frames: b.frames_port,
            channel: b.channel_port,
            manager: b.manager_port,
            web: b.player_port,
            beacon: DEFAULT_BEACON_PORT,
        });
        *self.beacon.lock().unwrap_or_else(|e| e.into_inner()) = beacon;
        if let Some(ports) = ports {
            self.set_connection(|c| c.player = ports);
        }
    }

    pub fn beacon(&self) -> Option<Beacon> {
        self.beacon
            .lock()
            .map(|b| b.clone())
            .unwrap_or_else(|e| e.into_inner().clone())
    }

    /// The support bundle: everything this remote knows of itself and of
    /// its player, for the page's report. The player's own sheet is asked
    /// of its Manager now, with a short limit; null where it does not
    /// answer, with the reason.
    pub fn support(&self) -> Value {
        let beacon = self.beacon();
        let (player_status, player_error) = match &beacon {
            Some(b) => {
                let url = format!("{}/api/status", b.manager_url());
                let agent = ureq::Agent::config_builder()
                    .timeout_global(Some(Duration::from_secs(5)))
                    .build()
                    .new_agent();
                match agent.get(&url).call() {
                    Ok(mut r) => match r.body_mut().read_to_string() {
                        Ok(text) => match serde_json::from_str::<Value>(&text) {
                            Ok(v) => (v, String::new()),
                            Err(e) => (Value::Null, format!("{url}: not JSON: {e}")),
                        },
                        Err(e) => (Value::Null, format!("{url}: {e}")),
                    },
                    Err(e) => (Value::Null, format!("{url}: {e}")),
                }
            }
            None => (Value::Null, "no player".to_string()),
        };
        json!({
            "at": now_secs(),
            "remote": {
                "name": self.config().name,
                "release": env!("CARGO_PKG_VERSION"),
                "protocol": tap::wire::PROTOCOL,
                "face": self.face(),
                "product": self.product(),
                "page": self.status().page,
            },
            "player": {
                "name": beacon.as_ref().map(|b| b.name.clone()),
                "host": beacon.as_ref().map(|b| b.host.clone()),
                "address": beacon.as_ref().map(|b| b.address()),
                "release": beacon.as_ref().map(|b| b.release.clone()),
                "status": player_status,
                "error": player_error,
            },
            "config": self.config(),
            "status": self.status(),
            "connection": self.connection(),
            "assets": self.assets(),
            "prerequisites": self.prerequisites(),
            "upgrade": self.upgrade(),
            "log": logline::recent(),
        })
    }

    pub fn connection(&self) -> Connection {
        self.connection
            .lock()
            .map(|c| c.clone())
            .unwrap_or_else(|e| e.into_inner().clone())
    }

    pub fn set_connection(&self, change: impl FnOnce(&mut Connection)) {
        let mut guard = self.connection.lock().unwrap_or_else(|e| e.into_inner());
        change(&mut guard);
    }

    /// The page asks for a probe of the frames path; the session takes it
    /// on its next step.
    pub fn request_probe(&self) {
        self.probe_request.store(true, Ordering::Release);
    }

    pub fn take_probe_request(&self) -> bool {
        self.probe_request.swap(false, Ordering::AcqRel)
    }

    /// Check now: the TCP paths tried from here with a three second limit
    /// each, kept for the page. Blocks for as long as the connects take;
    /// the route runs it on a thread of its own.
    pub fn check_connection(&self) {
        let Some(beacon) = self
            .beacon
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
        else {
            return;
        };
        let host = beacon.address();
        let limit = Duration::from_secs(3);
        let tcp = vec![
            try_tcp("manager", &host, beacon.manager_port, limit),
            try_tcp("channel", &host, beacon.channel_port, limit),
            try_tcp("web", &host, beacon.player_port, limit),
        ];
        let at = now_secs();
        self.set_connection(|c| {
            c.tcp = tcp;
            c.checked_at = at;
        });
    }

    /// What this display is a release of, said once at the start.
    pub fn set_product(&self, product: Option<upgrade::Product>) {
        *self.product.lock().unwrap_or_else(|e| e.into_inner()) = product;
    }

    pub fn product(&self) -> Option<upgrade::Product> {
        self.product
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Where an upgrade stands.
    pub fn upgrade(&self) -> upgrade::State {
        self.upgrade
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn set_upgrade(&self, change: impl FnOnce(&mut upgrade::State)) {
        change(&mut self.upgrade.lock().unwrap_or_else(|e| e.into_inner()));
    }

    /// Take the upgrade's one turn: true where nothing else is at it, and
    /// the phase is then `phase`.
    fn begin_upgrade(&self, phase: &str) -> bool {
        let mut state = self.upgrade.lock().unwrap_or_else(|e| e.into_inner());
        if state.phase != "idle" {
            return false;
        }
        state.phase = phase.to_string();
        state.error.clear();
        state.done = 0;
        true
    }

    /// Ask GitHub for the release this display is offered, the latest or
    /// with the test releases switch the newest of the last ten, and keep
    /// the answer for the page. Nothing where another look or an upgrade is
    /// under way, or the display is offered none.
    pub fn check_upgrade(&self) {
        let Some(product) = self.product() else {
            return;
        };
        if !self.begin_upgrade("checking") {
            return;
        }
        // The player's shelf first: a player with install from a file on
        // keeps archives for its remotes' machines and offers them here on
        // the network, so a remote that cannot reach GitHub still upgrades.
        let player = self
            .config()
            .player()
            .map(|(_, p)| (p.host.clone(), p.manager_port));
        let shelf = player.and_then(|(host, port)| {
            match upgrade::offered_by_player(&product, &host, port) {
                Ok(release) => {
                    logline::say!(
                        Info,
                        "remotes",
                        "upgrade: the player at {host} offers {} {} from its shelf",
                        product.name,
                        release.version
                    );
                    Some(release)
                }
                Err(why) => {
                    logline::say!(
                        Verbose,
                        "remotes",
                        "upgrade: nothing from the player at {host}: {why}"
                    );
                    None
                }
            }
        });
        let found = upgrade::prefer(
            shelf,
            upgrade::offered(&product, self.config().test_releases),
        );
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.set_upgrade(|state| {
            state.phase = "idle".to_string();
            state.checked_at = now;
            match found {
                Ok(release) => {
                    state.available = upgrade::newer(&release.version, &product.version);
                    state.latest = Some(release);
                }
                Err(why) => state.error = why,
            }
        });
    }

    /// An archive brought by hand, examined already, in place of what runs:
    /// tried and put in place as an upgrade from GitHub is; the frame loop
    /// is then asked to become it. The upgrade's turn is taken by the caller.
    pub fn install_from_file(&self, examined: upgrade::Examined, running: upgrade::Product) {
        let done = (|| {
            let exe =
                std::env::current_exe().map_err(|e| format!("this binary's own path: {e}"))?;
            upgrade::install_examined(&examined, &exe, &self.cache, &running)
        })();
        match done {
            Ok(()) => {
                logline::say!(
                    Info,
                    "remotes",
                    "upgrade: {} {} from a file is in place of {} {}, verified by the signature it carries ({} files); starting again as it",
                    examined.product,
                    examined.version,
                    running.name,
                    running.version,
                    examined.files
                );
                self.set_upgrade(|state| state.phase = "restarting".to_string());
                self.restart.store(true, Ordering::Release);
                self.generation.fetch_add(1, Ordering::AcqRel);
            }
            Err(why) => {
                logline::say!(Info, "remotes", "upgrade from a file: not done: {why}");
                self.set_upgrade(|state| {
                    state.phase = "idle".to_string();
                    state.error = why;
                });
            }
        }
    }

    /// Bring the display up to the latest release known: fetched, checked,
    /// tried and put in place; the frame loop is then asked to become it.
    /// What fails is said in the state, and the display runs on as it is.
    pub fn run_upgrade(&self) {
        let (Some(product), Some(release)) = (self.product(), self.upgrade().latest) else {
            return;
        };
        if !upgrade::newer(&release.version, &product.version) || !self.begin_upgrade("downloading")
        {
            return;
        }
        let done = (|| {
            let archive = upgrade::download(&release, |bytes| {
                self.set_upgrade(|state| state.done = bytes);
            })?;
            self.set_upgrade(|state| state.phase = "installing".to_string());
            let paths = upgrade::binary_paths(&product.binary, upgrade::arch_folders());
            let binary = upgrade::binary_from(&archive, &paths)?;
            let exe =
                std::env::current_exe().map_err(|e| format!("this binary's own path: {e}"))?;
            upgrade::install(&binary, &exe, &self.cache, &product, &release)?;
            // The movie's decoder the archive carries, beside the new binary;
            // said either way, so a remote left without one says why.
            let extras = upgrade::extras_from(&archive, upgrade::arch_folders());
            if extras.is_empty() {
                logline::say!(
                    Info,
                    "remotes",
                    "upgrade: the archive carries no decoder beside the display for this machine"
                );
            }
            for word in upgrade::install_extras(&exe, &extras) {
                logline::say!(Info, "remotes", "upgrade: {word}");
            }
            Ok(())
        })();
        match done {
            Ok(()) => {
                logline::say!(
                    Info,
                    "remotes",
                    "upgrade: {} {} is in place of {}; starting again as it",
                    product.name,
                    release.version,
                    product.version
                );
                self.set_upgrade(|state| state.phase = "restarting".to_string());
                self.restart.store(true, Ordering::Release);
                self.generation.fetch_add(1, Ordering::AcqRel);
            }
            Err(why) => {
                logline::say!(Info, "remotes", "upgrade: not done: {why}");
                self.set_upgrade(|state| {
                    state.phase = "idle".to_string();
                    state.error = why;
                });
            }
        }
    }

    /// Whether an upgrade is in place and the display is to become it, or
    /// the page asked for a start again.
    pub fn restart_asked(&self) -> bool {
        self.restart.load(Ordering::Acquire)
    }

    /// The page's Restart: the display starts again as the binary in its
    /// place, in its own process; the session on leaves for it.
    pub fn ask_restart(&self) {
        self.restart.store(true, Ordering::Release);
        self.generation.fetch_add(1, Ordering::AcqRel);
    }

    /// The page's Quit: the window goes and the process leaves; the
    /// session on leaves for it.
    pub fn ask_quit(&self) {
        self.quit.store(true, Ordering::Release);
        self.generation.fetch_add(1, Ordering::AcqRel);
    }

    pub fn quit_asked(&self) -> bool {
        self.quit.load(Ordering::Acquire)
    }

    /// The browser this remote opened its page in, by its process id.
    pub fn note_browser(&self, pid: i32) {
        *self
            .settings_browser
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(pid);
    }

    /// The page's Close window: the browser this remote opened is told to
    /// end, and its window goes with it. False where no browser of ours is
    /// open, which leaves the page to close itself where its browser lets it.
    pub fn close_browser(&self) -> bool {
        let pid = self
            .settings_browser
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        match pid {
            Some(pid) if pid > 0 => end_process(pid),
            _ => false,
        }
    }

    /// The face the display was built with, said once at the start.
    pub fn set_face(&self, name: Option<String>) {
        *self.face.lock().unwrap_or_else(|e| e.into_inner()) = name;
    }

    /// The face this display carries, by its name.
    pub fn face(&self) -> Option<String> {
        self.face.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn config(&self) -> RemoteConfig {
        self.config
            .lock()
            .map(|c| c.clone())
            .unwrap_or_else(|e| e.into_inner().clone())
    }

    /// This remote's word on the face's bar of controls, read each frame.
    pub fn buttons(&self) -> config::ButtonsShown {
        self.config
            .lock()
            .map(|c| c.buttons)
            .unwrap_or_else(|e| e.into_inner().buttons)
    }

    /// The number that grows with every change; the frame loop compares.
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    /// Ask the frame loop for another start with the configuration as it
    /// is, as a change to it would: for what changed outside it, such as a
    /// theme's folder that can be read now.
    pub fn nudge(&self) {
        self.generation.fetch_add(1, Ordering::AcqRel);
    }

    /// Change the configuration, check it, keep it, and say so.
    pub fn update(&self, change: impl FnOnce(&mut RemoteConfig)) -> Result<RemoteConfig, String> {
        let mut guard = self.config.lock().unwrap_or_else(|e| e.into_inner());
        let mut next = guard.clone();
        change(&mut next);
        next.keep_themes_of(&guard);
        // Play here's switch and volume are live state with a route of
        // their own: a configuration applied whole does not move them.
        let (on, gain) = self.play_here();
        next.play_here = on;
        next.play_here_gain = gain;
        next.tidy();
        next.check()?;
        next.save(&self.path)?;
        *guard = next.clone();
        self.generation.fetch_add(1, Ordering::AcqRel);
        apply_log_level(&next);
        Ok(next)
    }

    /// Ask the display to change how its window sits, live.
    /// Play here's switch and volume as wanted now.
    pub fn play_here(&self) -> (bool, u8) {
        *self.play_here.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The switch or the volume moved, from the page or the face: applied
    /// at once and kept in the configuration file without a new
    /// generation, so the session runs on. What stands after.
    pub fn set_play_here(&self, on: Option<bool>, gain: Option<u8>) -> (bool, u8) {
        let now = {
            let mut live = self.play_here.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(on) = on {
                live.0 = on;
            }
            if let Some(gain) = gain {
                live.1 = gain.min(100);
            }
            *live
        };
        let mut guard = self.config.lock().unwrap_or_else(|e| e.into_inner());
        if (guard.play_here, guard.play_here_gain) != now {
            guard.play_here = now.0;
            guard.play_here_gain = now.1;
            if let Err(e) = guard.save(&self.path) {
                logline::say!(Warn, "remotes", "play here: the setting was not kept: {e}");
            }
        }
        now
    }

    pub fn request_window(&self, mode: pane::WindowMode) {
        *self
            .window_request
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(mode);
    }

    /// The mode the page asked for, once.
    pub fn take_window_request(&self) -> Option<pane::WindowMode> {
        self.window_request
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
    }

    pub fn status(&self) -> Status {
        self.status
            .lock()
            .map(|s| s.clone())
            .unwrap_or_else(|e| e.into_inner().clone())
    }

    pub fn set_status(&self, change: impl FnOnce(&mut Status)) {
        let mut guard = self.status.lock().unwrap_or_else(|e| e.into_inner());
        change(&mut guard);
    }

    pub fn set_phase(&self, phase: &str) {
        self.set_status(|s| s.phase = phase.to_string());
    }

    /// A session begins, with the Glass interface or without it. The word
    /// on the bar of controls is a session's own, said where it draws the
    /// interface: the one of the session before is let go, or a session
    /// without the interface would stand in the Status with a bar it does
    /// not have.
    pub fn begin_face(&self, shown: bool) {
        self.set_status(|s| {
            s.face_shown = shown;
            s.controls.clear();
        });
    }
}

/// Serve the page on the configured port from a thread of its own.
/// Returns the port it listens on, or why it could not.
pub fn serve(app: Arc<RemoteApp>) -> Result<u16, String> {
    let port = app.config().page_port;
    let server = Server::http(("0.0.0.0", port)).map_err(|e| format!("page port {port}: {e}"))?;
    std::thread::Builder::new()
        .name("glass-page".into())
        .spawn(move || {
            for request in server.incoming_requests() {
                let app = app.clone();
                // Each request on its own thread: discovery takes seconds.
                std::thread::spawn(move || handle(&app, request));
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(port)
}

/// The configuration's log level in force, or the environment's without one.
pub fn apply_log_level(config: &RemoteConfig) {
    match config.log_level.as_deref().and_then(logline::Level::parse) {
        Some(level) => logline::set_level(level),
        None => logline::clear_level(),
    }
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("a plain header")
}

fn respond_json(request: Request, status: u16, value: Value) {
    let body = value.to_string();
    let response = Response::from_string(body)
        .with_status_code(status)
        .with_header(header("Content-Type", "application/json; charset=utf-8"))
        .with_header(header("Cache-Control", "no-cache"));
    let _ = request.respond(response);
}

fn respond_error(request: Request, status: u16, code: &str, message: impl Into<String>) {
    respond_json(
        request,
        status,
        json!({ "error": code, "message": message.into() }),
    );
}

fn read_body(request: &mut Request) -> Result<Value, String> {
    let mut text = String::new();
    // At most a megabyte: a configuration is a few kilobytes.
    let reader: &mut dyn Read = request.as_reader();
    Read::take(reader, 1 << 20)
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    if text.trim().is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

fn query(url: &str, key: &str) -> Option<String> {
    let (_, q) = url.split_once('?')?;
    q.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        (k == key).then(|| percent_decode(v))
    })
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = &text[i + 1..i + 3];
                match u8::from_str_radix(hex, 16) {
                    Ok(b) => {
                        out.push(b);
                        i += 3;
                    }
                    Err(_) => {
                        out.push(b'%');
                        i += 1;
                    }
                }
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn handle(app: &Arc<RemoteApp>, mut request: Request) {
    let method = request.method().clone();
    let url = request.url().to_string();
    let path = url.split('?').next().unwrap_or("").to_string();
    if path != "/" && path != "/index.html" {
        logline::say!(
            Verbose,
            "remotes",
            "page: {method} {url} from {}",
            request
                .remote_addr()
                .map(|a| a.to_string())
                .unwrap_or_default()
        );
    }
    match (method, path.as_str()) {
        (Method::Get, "/") | (Method::Get, "/index.html") => {
            let response = Response::from_string(PAGE)
                .with_header(header("Content-Type", "text/html; charset=utf-8"))
                .with_header(header("Cache-Control", "no-cache"));
            let _ = request.respond(response);
        }
        (Method::Get, "/api/state") => {
            let config = app.config();
            respond_json(
                request,
                200,
                json!({
                    "config": config,
                    "status": app.status(),
                    "release": env!("CARGO_PKG_VERSION"),
                    "protocol": tap::wire::PROTOCOL,
                    "face": app.face(),
                    "product": app.product(),
                    "upgrade": app.upgrade(),
                    "upgradeInPlace": upgrade::in_place(),
                    "configPath": app.path.to_string_lossy(),
                    "cache": app.cache.to_string_lossy(),
                    "connection": app.connection(),
                    "exe": std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
                    "assets": app.assets(),
                    "prerequisites": app.prerequisites(),
                }),
            );
        }
        // The support bundle for the page's report, and the report's forms.
        (Method::Get, "/api/support") => {
            respond_json(request, 200, app.support());
        }
        (Method::Get, "/report.js") => {
            let response = Response::from_string(REPORT_JS)
                .with_header(header(
                    "Content-Type",
                    "application/javascript; charset=utf-8",
                ))
                .with_header(header("Cache-Control", "no-cache"));
            let _ = request.respond(response);
        }
        // Check now on the Connection panel: the TCP paths tried on a thread
        // of their own, and the frames path probed by the session through
        // the channel. Answers at once; the state says how it went.
        (Method::Post, "/api/connection/check") => {
            app.request_probe();
            let app = app.clone();
            std::thread::spawn(move || app.check_connection());
            respond_json(request, 200, json!({ "ok": true }));
        }
        // The display's own upgrade: a look at the releases, and the
        // upgrade to the latest one known. Neither takes anything from the
        // request: what is fetched is fixed by what the display is. Both
        // answer at once; the state says how it goes.
        (Method::Post, "/api/upgrade/check") | (Method::Post, "/api/upgrade/install") => {
            if app.product().is_none() {
                return respond_error(
                    request,
                    400,
                    "no-upgrade",
                    "this display is offered no upgrade",
                );
            }
            let state = app.upgrade();
            if state.phase != "idle" {
                return respond_error(request, 409, "busy", "an upgrade is under way");
            }
            let install = path == "/api/upgrade/install";
            if install && !upgrade::in_place() {
                return respond_error(
                    request,
                    400,
                    "by-hand",
                    "on this system the release is installed by the system's installer: open the release's package",
                );
            }
            if install && !state.available {
                return respond_error(
                    request,
                    400,
                    "up-to-date",
                    "no later release is known; check first",
                );
            }
            let worker = app.clone();
            std::thread::spawn(move || {
                if install {
                    worker.run_upgrade();
                } else {
                    worker.check_upgrade();
                }
            });
            respond_json(request, 202, json!({ "ok": true }));
        }
        // A release archive brought by hand, for a remote that cannot reach
        // GitHub: held to the signature it carries inside, with no network;
        // of this remote's kind, or of the other kind when `switch=1` says
        // so, which replaces this remote with that kind. Refused while the
        // switch "Install from a file" is off.
        (Method::Post, "/api/upgrade/upload") => {
            if !app.config().upload_install {
                return respond_error(
                    request,
                    403,
                    "switch-off",
                    "install from a file is off on this remote",
                );
            }
            let Some(running) = app.product() else {
                return respond_error(
                    request,
                    400,
                    "no-upgrade",
                    "this display is offered no upgrade",
                );
            };
            if !upgrade::in_place() {
                return respond_error(
                    request,
                    400,
                    "by-hand",
                    "on this system the release is installed by the system's installer: open the release's package",
                );
            }
            if app.upgrade().phase != "idle" {
                return respond_error(request, 409, "busy", "an upgrade is under way");
            }
            let switch = query(&url, "switch").as_deref() == Some("1");
            let mut archive = Vec::new();
            let reader: &mut dyn Read = request.as_reader();
            if let Err(e) = Read::take(reader, upgrade::MAX_ARCHIVE + 1).read_to_end(&mut archive) {
                return respond_error(request, 400, "upload", format!("the upload broke: {e}"));
            }
            if archive.len() as u64 > upgrade::MAX_ARCHIVE {
                return respond_error(
                    request,
                    413,
                    "too-large",
                    "the file is larger than a release archive",
                );
            }
            if archive.is_empty() {
                return respond_error(request, 400, "empty", "the upload is empty");
            }
            let key = match signing::public_key() {
                Ok(key) => key,
                Err(why) => return respond_error(request, 500, "key", &why),
            };
            let examined = match upgrade::examine_archive(&archive, &key, upgrade::arch_folders()) {
                Ok(examined) => examined,
                Err(why) => return respond_error(request, 400, "signature", &why),
            };
            if examined.product != running.name && !switch {
                return respond_error(
                    request,
                    409,
                    "other-product",
                    format!(
                        "the archive is {} {}; this remote is {} {}. Say so to replace it",
                        examined.product, examined.version, running.name, running.version
                    ),
                );
            }
            if examined.version == running.version && examined.product == running.name {
                return respond_error(
                    request,
                    400,
                    "same-version",
                    format!(
                        "{} {} is what runs; nothing to install",
                        running.name, running.version
                    ),
                );
            }
            if !app.begin_upgrade("installing") {
                return respond_error(request, 409, "busy", "an upgrade is under way");
            }
            let answer = json!({ "ok": true, "product": examined.product, "version": examined.version, "files": examined.files });
            let worker = app.clone();
            std::thread::spawn(move || worker.install_from_file(examined, running));
            respond_json(request, 202, answer);
        }
        // The window, live: full screen, or a window so the desktop behind
        // it can be used (Escape and F on the keyboard do the same).
        // The page's two buttons beside Apply: the display starts again as
        // the binary in its place, or leaves. For a panel with no keyboard,
        // where Escape and Q cannot be pressed.
        (Method::Post, "/api/restart") => {
            logline::say!(Info, "remotes", "the page asked for a start again");
            app.ask_restart();
            respond_json(request, 200, json!({ "ok": true, "restarting": true }));
        }
        (Method::Post, "/api/quit") => {
            logline::say!(Info, "remotes", "the page asked the display to quit");
            app.ask_quit();
            respond_json(
                request,
                200,
                json!({ "ok": true, "quitting": true, "service": upgrade::under_service() }),
            );
        }
        // The page's Close window: the browser this remote opened the page
        // in is ended, window and all; where the page came up another way
        // the page closes itself, if its browser lets a page do that.
        (Method::Post, "/api/settings/close") => {
            let closed = app.close_browser();
            logline::say!(
                Info,
                "remotes",
                "the page asked to close its window: {}",
                if closed {
                    "the browser of ours ended"
                } else {
                    "no browser of ours; the page closes itself"
                }
            );
            respond_json(request, 200, json!({ "ok": true, "closed": closed }));
        }
        // A second `glass --remote --settings` on this machine asks the
        // remote already running to open the page in a browser of its own,
        // so that Close window can close it.
        (Method::Post, "/api/settings/open") => {
            let url = format!("http://127.0.0.1:{}/", app.config().page_port);
            run::open_browser(app, &app.cache, &url);
            respond_json(request, 200, json!({ "ok": true, "url": url }));
        }
        (Method::Post, "/api/window") => {
            let body = match read_body(&mut request) {
                Ok(v) => v,
                Err(e) => return respond_error(request, 400, "bad-json", e),
            };
            let mode = match body.get("mode").and_then(Value::as_str) {
                Some("fullscreen") => pane::WindowMode::Fullscreen,
                Some("windowed") => pane::WindowMode::Windowed,
                Some("frameless") => pane::WindowMode::Frameless,
                _ => {
                    return respond_error(
                        request,
                        400,
                        "bad-mode",
                        "mode: fullscreen, windowed or frameless",
                    )
                }
            };
            app.request_window(mode);
            respond_json(request, 200, json!({ "ok": true }));
        }
        (Method::Get, "/api/config/export") => {
            let config = app.config();
            let name: String = config
                .name
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            let file = format!(
                "glass-remote-{}.json",
                if name.is_empty() { "config" } else { &name }
            );
            let body = serde_json::to_string_pretty(&config).unwrap_or_default();
            let response = Response::from_string(body)
                .with_header(header("Content-Type", "application/json; charset=utf-8"))
                .with_header(header(
                    "Content-Disposition",
                    &format!("attachment; filename=\"{file}\""),
                ))
                .with_header(header("Cache-Control", "no-cache"));
            let _ = request.respond(response);
        }
        // A configuration file from this or another remote: checked and
        // kept whole, its folder paths as they are.
        (Method::Post, "/api/config/import") => {
            let body = match read_body(&mut request) {
                Ok(v) => v,
                Err(e) => return respond_error(request, 400, "bad-json", e),
            };
            let incoming: RemoteConfig = match serde_json::from_value(body) {
                Ok(c) => c,
                Err(e) => return respond_error(request, 400, "bad-config", e.to_string()),
            };
            match app.update(|c| *c = incoming) {
                Ok(config) => respond_json(request, 200, json!({ "ok": true, "config": config })),
                Err(e) => respond_error(request, 400, "refused", e),
            }
        }
        (Method::Post, "/api/config") => {
            let body = match read_body(&mut request) {
                Ok(v) => v,
                Err(e) => return respond_error(request, 400, "bad-json", e),
            };
            let incoming: RemoteConfig = match serde_json::from_value(body) {
                Ok(c) => c,
                Err(e) => return respond_error(request, 400, "bad-config", e.to_string()),
            };
            match app.update(|c| *c = incoming) {
                Ok(config) => respond_json(request, 200, json!({ "ok": true, "config": config })),
                Err(e) => respond_error(request, 400, "refused", e),
            }
        }
        // Play here: the player's sound on this remote, its switch and its
        // volume, applied at once and never through Apply.
        (Method::Get, "/api/play-here") => {
            respond_json(request, 200, json!({ "play_here": app.status().play_here }));
        }
        (Method::Post, "/api/play-here") => {
            let body = match read_body(&mut request) {
                Ok(v) => v,
                Err(e) => return respond_error(request, 400, "bad-json", e),
            };
            let on = body.get("on").and_then(Value::as_bool);
            let gain = body
                .get("gain")
                .and_then(Value::as_u64)
                .map(|g| g.min(100) as u8);
            if on.is_none() && gain.is_none() {
                return respond_error(
                    request,
                    400,
                    "bad-play-here",
                    "on (true or false) or gain (0 to 100)",
                );
            }
            let (on, gain) = app.set_play_here(on, gain);
            let status = app.status().play_here;
            respond_json(
                request,
                200,
                json!({ "ok": true, "play_here": playhere::PlayHereStatus { on, gain, ..status } }),
            );
        }
        (Method::Post, "/api/player") => {
            let body = match read_body(&mut request) {
                Ok(v) => v,
                Err(e) => return respond_error(request, 400, "bad-json", e),
            };
            let host = body
                .get("host")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            if host.is_empty() {
                return respond_error(request, 400, "no-host", "a host name or address is needed");
            }
            let manager_port = body
                .get("manager_port")
                .and_then(Value::as_u64)
                .filter(|p| (1..=65535).contains(p))
                .map(|p| p as u16)
                .unwrap_or(intake::remote::DEFAULT_MANAGER_PORT);
            // The player's manager names it and says its ports; without an
            // answer the player is kept as typed and said to be unreached.
            let (beacon, note) = Beacon::ask_manager(&host, manager_port);
            let name = body
                .get("name")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .map(String::from)
                .unwrap_or_else(|| beacon.name.clone());
            let result = app.update(|c| {
                c.put_player(Player {
                    host: host.clone(),
                    manager_port,
                    name: name.clone(),
                    theme: ThemeChoice::Follow { same_meter: true },
                    theme_kept: Default::default(),
                });
            });
            match result {
                Ok(config) => respond_json(
                    request,
                    200,
                    json!({ "ok": true, "config": config, "reached": note.is_none(), "note": note, "release": beacon.release }),
                ),
                Err(e) => respond_error(request, 400, "refused", e),
            }
        }
        (Method::Post, "/api/active") => {
            let body = match read_body(&mut request) {
                Ok(v) => v,
                Err(e) => return respond_error(request, 400, "bad-json", e),
            };
            let id = body
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let result = app.update(|c| {
                if c.players.contains_key(&id) {
                    c.active = Some(id.clone());
                }
            });
            match result {
                Ok(config) if config.active.as_deref() == Some(id.as_str()) => {
                    respond_json(request, 200, json!({ "ok": true, "config": config }))
                }
                Ok(_) => respond_error(request, 404, "not-found", "no such player"),
                Err(e) => respond_error(request, 400, "refused", e),
            }
        }
        (Method::Delete, p) if p.starts_with("/api/player/") => {
            let id = percent_decode(&p["/api/player/".len()..]);
            let result = app.update(|c| {
                c.players.remove(&id);
            });
            match result {
                Ok(config) => respond_json(request, 200, json!({ "ok": true, "config": config })),
                Err(e) => respond_error(request, 400, "refused", e),
            }
        }
        (Method::Get, "/api/discover") => {
            let seconds = query(&url, "seconds")
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(6)
                .clamp(2, 30);
            match intake::remote::discover(DEFAULT_BEACON_PORT, Duration::from_secs(seconds)) {
                Ok(list) => {
                    let players: Vec<Value> = list
                        .iter()
                        .map(|b| {
                            json!({
                                "name": b.name, "host": b.address(), "hostname": b.host, "release": b.release,
                                "theme": b.theme, "manager_port": b.manager_port,
                            })
                        })
                        .collect();
                    respond_json(
                        request,
                        200,
                        json!({ "players": players, "seconds": seconds }),
                    )
                }
                Err(e) => respond_error(
                    request,
                    502,
                    "discovery",
                    format!("port {DEFAULT_BEACON_PORT}: {e}"),
                ),
            }
        }
        // The themes of a folder on this machine. `act=1` says a user
        // asked for the read (the button, a way or a folder chosen), which
        // is when the system is asked for access to the device's files
        // where the read fails for want of it; the page's own look at its
        // lists as it loads asks nothing. `access` is in the answer, read
        // or not, where that access is the matter.
        (Method::Get, "/api/local/themes") => {
            let dir = query(&url, "dir")
                .filter(|d| !d.trim().is_empty())
                .or_else(|| app.config().themes_dir)
                .unwrap_or_default();
            if dir.trim().is_empty() {
                return respond_error(request, 400, "no-folder", "no themes folder named");
            }
            let reader = if query(&url, "act").as_deref() == Some("1") {
                Reader::Act
            } else {
                Reader::Look
            };
            let read = app.folder_themes(&dir, reader);
            match read.list {
                Ok(themes) => {
                    let (templates, spectrum) = config::local_roots(&dir);
                    let mut answer = json!({
                        "dir": dir,
                        "templates": templates.to_string_lossy(),
                        "spectrum": spectrum.to_string_lossy(),
                        "themes": themes,
                    });
                    if let Some(access) = read.access {
                        answer["access"] = json!(access);
                    }
                    respond_json(request, 200, answer);
                }
                Err(e) => {
                    let mut answer = json!({
                        "error": if read.access.is_some() { "no-access" } else { "not-a-folder" },
                        "message": e.text,
                    });
                    if let Some(access) = read.access {
                        answer["access"] = json!(access);
                    }
                    respond_json(request, 400, answer);
                }
            }
        }
        (Method::Get, "/api/player/themes") => {
            let config = app.config();
            let wanted = query(&url, "id");
            let player = match wanted {
                Some(id) => config.players.get(&id).cloned(),
                None => config.player().map(|(_, p)| p.clone()),
            };
            let Some(player) = player else {
                return respond_error(request, 404, "not-found", "no such player");
            };
            let target = format!("http://{}:{}/api/themes", player.host, player.manager_port);
            let agent = ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(8)))
                .build()
                .new_agent();
            let answer = agent
                .get(&target)
                .call()
                .map_err(|e| e.to_string())
                .and_then(|mut r| r.body_mut().read_to_string().map_err(|e| e.to_string()))
                .and_then(|t| serde_json::from_str::<Value>(&t).map_err(|e| e.to_string()));
            match answer {
                Ok(value) => {
                    let themes: Vec<Value> = value
                        .get("themes")
                        .and_then(Value::as_array)
                        .map(|list| {
                            list.iter()
                                .filter(|t| t.get("empty").and_then(Value::as_bool) != Some(true))
                                .map(|t| {
                                    json!({
                                        "folder": t.get("folder"), "meters": t.get("meters"), "spectrum": t.get("spectrum"),
                                        "width": t.get("width"), "height": t.get("height"), "active": t.get("active"),
                                    })
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    respond_json(
                        request,
                        200,
                        json!({ "themes": themes, "active": value.get("active") }),
                    )
                }
                Err(e) => respond_error(request, 502, "player", format!("{target}: {e}")),
            }
        }
        (Method::Options, _) => {
            let _ = request.respond(Response::empty(204));
        }
        _ => respond_error(request, 404, "not-found", "no such route"),
    }
}

/// A process of ours told to end, by its id: true when the word reached it.
#[cfg(unix)]
fn end_process(pid: i32) -> bool {
    // SAFETY: a signal to a process id this process started and noted.
    unsafe { libc::kill(pid, libc::SIGTERM) == 0 }
}

#[cfg(not(unix))]
fn end_process(_pid: i32) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queries_and_percent_escapes_are_read() {
        assert_eq!(
            query("/api/discover?seconds=9&x=1", "seconds").as_deref(),
            Some("9")
        );
        assert_eq!(query("/api/discover", "seconds"), None);
        assert_eq!(percent_decode("a%20b+c%2Fd"), "a b c/d");
        assert_eq!(percent_decode("bad%zz"), "bad%zz");
        assert_eq!(percent_decode("tail%2"), "tail%2");
    }

    #[test]
    fn a_session_that_begins_lets_the_bar_s_word_of_the_one_before_go() {
        let dir = std::env::temp_dir().join(format!("glass-remote-bf-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let app = RemoteApp::new(
            dir.join("config.json"),
            dir.join("cache"),
            RemoteConfig::default(),
        );
        app.begin_face(true);
        app.set_status(|s| s.controls = "shown, the look's word".to_string());
        assert!(app.status().face_shown);
        // The player's screen goes back to the kiosk: the next session has
        // no interface, and no bar to speak of.
        app.begin_face(false);
        assert!(!app.status().face_shown);
        assert_eq!(app.status().controls, "");
        // And one with the interface says its own word anew.
        app.set_status(|s| s.controls = "hidden, this remote's word".to_string());
        app.begin_face(true);
        assert_eq!(app.status().controls, "");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn play_here_is_kept_quietly_and_a_configuration_applied_whole_leaves_it() {
        let dir = std::env::temp_dir().join(format!("glass-remote-ph-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("config.json");
        let app = RemoteApp::new(path.clone(), dir.join("cache"), RemoteConfig::default());
        assert_eq!(app.play_here(), (false, config::DEFAULT_PLAY_HERE_GAIN));
        let before = app.generation();
        assert_eq!(app.set_play_here(Some(true), None), (true, 80));
        assert_eq!(
            app.set_play_here(None, Some(130)),
            (true, 100),
            "the volume is held to 100"
        );
        assert_eq!(
            app.generation(),
            before,
            "the sound going on is no new session"
        );
        let (kept, _) = RemoteConfig::load(&path);
        assert!(kept.play_here);
        assert_eq!(kept.play_here_gain, 100);
        // The page's Apply sends the whole configuration as it loaded it,
        // with the switch as it was then: the live word stands.
        let stale = RemoteConfig {
            gain_db: 3.0,
            ..Default::default()
        };
        let after = app.update(|c| *c = stale).unwrap();
        assert_eq!(after.gain_db, 3.0);
        assert!(after.play_here, "Apply did not turn the sound off");
        assert_eq!(after.play_here_gain, 100);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_change_grows_the_generation_and_a_bad_one_is_refused() {
        let dir = std::env::temp_dir().join(format!("glass-remote-app-{}", std::process::id()));
        let app = RemoteApp::new(
            dir.join("config.json"),
            dir.join("cache"),
            RemoteConfig::default(),
        );
        let before = app.generation();
        app.update(|c| c.gain_db = 2.0).unwrap();
        assert_eq!(app.generation(), before + 1);
        assert_eq!(app.config().gain_db, 2.0);
        let refused = app.update(|c| {
            c.players.insert(
                "bad id!".into(),
                Player {
                    host: "x".into(),
                    manager_port: 5582,
                    name: String::new(),
                    theme: ThemeChoice::Follow { same_meter: true },
                    theme_kept: Default::default(),
                },
            );
        });
        assert!(refused.is_err());
        assert_eq!(
            app.generation(),
            before + 1,
            "a refused change is no change"
        );
        assert!(app.config().players.is_empty());
        app.set_phase("showing");
        assert_eq!(app.status().phase, "showing");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The probe's verdict rests on both ends: anything arrived is open at
    /// once; nothing arrived is judged only when the wait is over, by what
    /// the player said it sent.
    #[test]
    fn the_probe_is_judged_from_both_ends() {
        assert_eq!(probe_verdict(1, None, false), Some("arrived"));
        assert_eq!(probe_verdict(2, Some(3), true), Some("arrived"));
        assert_eq!(
            probe_verdict(0, Some(3), false),
            None,
            "still waiting for the datagrams"
        );
        assert_eq!(
            probe_verdict(0, None, false),
            None,
            "still waiting for the player"
        );
        assert_eq!(probe_verdict(0, Some(3), true), Some("blocked"));
        assert_eq!(probe_verdict(0, Some(0), true), Some("not-sent"));
        assert_eq!(probe_verdict(0, None, true), Some("no-answer"));
    }

    /// The page's Restart and Quit each raise the generation, so the
    /// session on leaves for them, and stand until the loop reads them.
    #[test]
    fn restart_and_quit_asked_on_the_page_leave_the_session() {
        let dir = std::env::temp_dir().join(format!("glass-remote-ask-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let app = RemoteApp::new(
            dir.join("config.json"),
            dir.clone(),
            RemoteConfig::default(),
        );
        let before = app.generation();
        assert!(!app.restart_asked() && !app.quit_asked());
        app.ask_restart();
        assert!(app.restart_asked());
        assert_eq!(app.generation(), before + 1);
        app.ask_quit();
        assert!(app.quit_asked());
        assert_eq!(app.generation(), before + 2);
        // Close window with no browser of ours: nothing to end, the page
        // is told so; a noted process that is gone is nothing to end either.
        assert!(!app.close_browser());
        app.note_browser(i32::MAX - 1);
        assert!(!app.close_browser(), "a process that is not there");
        assert!(!app.close_browser(), "noted once, taken once");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A connect's failure is one of four words, by its kind.
    #[test]
    fn a_tcp_failure_is_named_by_its_kind() {
        use std::io::{Error, ErrorKind};
        assert_eq!(
            tcp_state(&Error::from(ErrorKind::ConnectionRefused)),
            "refused"
        );
        assert_eq!(tcp_state(&Error::from(ErrorKind::TimedOut)), "timeout");
        assert_eq!(
            tcp_state(&Error::from(ErrorKind::HostUnreachable)),
            "unreachable"
        );
        assert_eq!(tcp_state(&Error::from(ErrorKind::Other)), "error");
        // A port nothing listens on, on this machine: refused, quickly. The
        // port is taken below the range the kernel picks source ports from
        // (32768 and up on Linux): a connect to a closed port of that range
        // on the loopback can land on itself when the kernel picks the same
        // port as the source, and then answers "open" to nothing. A port
        // found free may be taken by another process between the look and
        // the connect, which answers "open" and says nothing of this code:
        // such a port is passed over for the next free one, a few times.
        let mut free =
            (20000..21000).filter(|p| std::net::TcpListener::bind(("127.0.0.1", *p)).is_ok());
        let mut taken_meanwhile = Vec::new();
        let refused = loop {
            let port = free.next().expect("a free port below the ephemeral range");
            let path = try_tcp("channel", "127.0.0.1", port, Duration::from_secs(2));
            if path.state == "open" && taken_meanwhile.len() < 5 {
                taken_meanwhile.push(port);
                continue;
            }
            break (port, path);
        };
        let (port, path) = refused;
        assert_eq!(
            (path.name.as_str(), path.state.as_str(), path.port),
            ("channel", "refused", port),
            "ports taken meanwhile: {taken_meanwhile:?}"
        );
        // One that listens: open.
        let open = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = open.local_addr().unwrap().port();
        let path = try_tcp("manager", "127.0.0.1", port, Duration::from_secs(2));
        assert_eq!(path.state, "open");
        // A name that does not resolve: unreachable, with the words.
        let path = try_tcp("web", "no-such-host.invalid", 3000, Duration::from_secs(2));
        assert_eq!(path.state, "unreachable");
        assert!(path.detail.contains("resolve"));
    }
}
