//! Poll the outside world and return the latest [`lead::Input`].
//! This station does not parse skin geometry or draw.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc;
#[cfg(not(target_arch = "wasm32"))]
use std::thread;
use std::time::Duration;

use lead::Moment;

use std::collections::{HashMap, VecDeque};

use serde_json::Value;

use lead::{
    current_value, data_source_from_config, decode_meter, decode_spectrum, folder_candidates,
    fonts_from_config, frame_rate_from_config, meter_art, meter_at, meter_background, meter_fanart,
    meter_folder_layers, meter_indicator, meter_indicators, meter_layers, meter_needle,
    meter_reels, meter_sections, meter_spec, meter_spectra, meter_text_at, meter_texts,
    meter_tonearm, meter_type, meter_video, meter_vinyl, random_change_title_from_config,
    random_interval_from_config, rotation_settings, run_settings, screen_from_config,
    scroll_speeds_from_config, selection_from_config, spectrum_from_theme, spectrum_settings,
    transition_settings, Bins, DataSourceSpec, Input, Levels, Selection, SkinDesc, TextSpec,
    DEFAULT_FRAME_RATE, DEFAULT_METER_MAX, DEFAULT_SPECTRUM_BINS, METER_CONFIG, SPECTRUM_CONFIG,
    STOCK_ICONS,
};

pub mod bring;
mod channel;
pub mod hops;
#[cfg(not(target_arch = "wasm32"))]
pub mod remote;
pub mod support;
pub mod wants;
pub use channel::{
    decode as decode_event, Channel, Command, Event, QueueItem, RemoteHello, ScreenRequest,
};

use std::net::ToSocketAddrs;
use std::sync::RwLock;

/// The player's HTTP address: the player itself on the player, the
/// player's host for a remote display.
static PLAYER: RwLock<Option<(String, u16)>> = RwLock::new(None);
/// The player's manager, for a remote display that brings pictures from
/// the playing track's folder through it. None on the player itself.
static MANAGER: RwLock<Option<String>> = RwLock::new(None);

/// A remote says where the player's manager is, `http://host:port`.
pub fn set_manager(url: &str) {
    if let Ok(mut manager) = MANAGER.write() {
        *manager = Some(url.trim_end_matches('/').to_string());
    }
}

fn manager_url() -> Option<String> {
    MANAGER.read().ok().and_then(|m| m.clone())
}

/// The player's manager a remote display talks to, `http://host:port`,
/// once said; none on the player itself.
pub fn manager_base() -> Option<String> {
    manager_url()
}

/// Seconds since 1970 on this display's wall clock: the system's on a
/// machine, the page's own in a browser, where the host sets it.
fn wall_s() -> i64 {
    (lead::epoch_nanos() / 1_000_000_000) as i64
}

/// Name the player a remote display talks to. Without this, the player is
/// this machine.
pub fn set_player(host: &str, port: u16) {
    if let Ok(mut player) = PLAYER.write() {
        *player = Some((host.to_string(), port));
    }
}

fn player() -> (String, u16) {
    PLAYER
        .read()
        .ok()
        .and_then(|p| p.clone())
        .unwrap_or_else(|| ("127.0.0.1".to_string(), 3000))
}

/// `http://host:port` of the player.
pub fn player_http() -> String {
    let (host, port) = player();
    format!("http://{host}:{port}")
}

/// A TCP connection to the player's web port, or none within `timeout`.
fn player_connect(timeout: Duration) -> Option<TcpStream> {
    let (host, port) = player();
    let addrs = (host.as_str(), port).to_socket_addrs().ok()?;
    addrs
        .into_iter()
        .find_map(|addr| TcpStream::connect_timeout(&addr, timeout).ok())
}

/// The theme's meter rotation as the player configures it: which names, in
/// what order, and what moves it on. No names means one fixed meter.
#[derive(Debug, Clone, PartialEq)]
pub struct Rotation {
    pub names: Vec<String>,
    pub random: bool,
    pub interval: Duration,
    pub on_title: bool,
}

/// Walk the rotation the way the meter engine does: random draws every name
/// once before starting over, a list cycles in order.
pub struct Selector {
    rotation: Rotation,
    remaining: Vec<String>,
    index: usize,
    seed: u64,
}

impl Selector {
    pub fn new(rotation: Rotation) -> Self {
        let seed = match lead::epoch_nanos() {
            0 => 0x9E37_79B9_7F4A_7C15,
            nanos => nanos,
        };
        Self::seeded(rotation, seed)
    }

    pub fn seeded(rotation: Rotation, seed: u64) -> Self {
        Self {
            rotation,
            remaining: Vec::new(),
            index: 0,
            seed: seed | 1,
        }
    }

    /// Whether there is anything to move on to.
    pub fn rotates(&self) -> bool {
        !self.rotation.names.is_empty()
    }

    pub fn interval(&self) -> Duration {
        self.rotation.interval
    }

    pub fn on_title(&self) -> bool {
        self.rotation.on_title
    }

    fn rand(&mut self) -> u64 {
        // xorshift64*: enough to pick a meter, no crate needed.
        let mut x = self.seed;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.seed = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// The next meter name, or `None` for a fixed meter.
    // The name is the player's word for it; the selector is no iterator.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Option<String> {
        if self.rotation.names.is_empty() {
            return None;
        }
        if self.rotation.random {
            if self.remaining.is_empty() {
                self.remaining = self.rotation.names.clone();
            }
            let i = (self.rand() % self.remaining.len() as u64) as usize;
            Some(self.remaining.remove(i))
        } else {
            if self.index >= self.rotation.names.len() {
                self.index = 0;
            }
            let name = self.rotation.names[self.index].clone();
            self.index += 1;
            Some(name)
        }
    }

    /// The next meter that is not `current`: none when the rotation holds
    /// no other, so a fixed meter or a rotation of one meter stays as it is
    /// instead of being loaded again on every interval or title.
    pub fn next_other(&mut self, current: &str) -> Option<String> {
        if self.rotation.names.iter().all(|n| n == current) {
            return None;
        }
        if !self.rotation.random {
            // A list holds another name within one turn of it.
            return (0..self.rotation.names.len())
                .filter_map(|_| self.next())
                .find(|n| n != current);
        }
        // Random: draw from the round's pool leaving the current one aside,
        // and start a new round when the pool holds nothing else; the pool
        // is never refilled behind a draw, so a round's end cannot hand the
        // current one back.
        if !self.remaining.iter().any(|n| n != current) {
            self.remaining = self.rotation.names.clone();
        }
        let others: Vec<usize> = (0..self.remaining.len())
            .filter(|&i| self.remaining[i] != current)
            .collect();
        let i = others[(self.rand() % others.len() as u64) as usize];
        Some(self.remaining.remove(i))
    }

    /// The meter on show was set by name, not by a step of this walk: the
    /// walk goes on from it, so the next step of a list is the meter after
    /// it, and a random round does not draw it again.
    pub fn shown(&mut self, name: &str) {
        if self.rotation.random {
            self.remaining.retain(|n| n != name);
        } else if let Some(at) = self.rotation.names.iter().position(|n| n == name) {
            self.index = at + 1;
        }
    }

    /// A step by hand from the meter on show (`stepped`): the meter it
    /// lands on, the walk going on from there; none where there is no
    /// other meter to step to. `theme` is the theme's meters in its order.
    pub fn step(&mut self, current: &str, step: i32, theme: &[String]) -> Option<String> {
        let name = stepped(&self.rotation.names, theme, current, step)?;
        self.shown(&name);
        Some(name)
    }
}

/// The meter a step by hand lands on from the one on show: a theme's own
/// `meter.next` and `meter.previous` buttons, and a face's arrows. The one
/// after it (`step` above zero) or before it in the rotation's order, which
/// is the list's own for a list of meters and the theme's for all meters at
/// random; where one meter is set the rotation is empty and the order is
/// the theme's. Round at either end. A meter on show that the order does
/// not hold steps in at the order's first, or back in at its last. None
/// where there is no other meter. One rule for every screen: the display
/// and the browser pages both step by it.
pub fn stepped(rotation: &[String], theme: &[String], current: &str, step: i32) -> Option<String> {
    let names = if rotation.is_empty() { theme } else { rotation };
    if names.is_empty() || step == 0 {
        return None;
    }
    let len = names.len() as i32;
    let to = match names.iter().position(|n| n == current) {
        Some(at) => (at as i32 + step.signum()).rem_euclid(len),
        None if step > 0 => 0,
        None => len - 1,
    };
    let name = &names[to as usize];
    (name != current).then(|| name.clone())
}

/// The theme folder the configuration names, or `None` without one.
fn theme_dir_from(text: &str, config_path: &str) -> Option<PathBuf> {
    let folder = current_value(text, "meter.folder").unwrap_or_default();
    if folder.is_empty() {
        return None;
    }
    let base = current_value(text, "base.folder").unwrap_or_default();
    let root = if base.is_empty() {
        Path::new(config_path)
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."))
    } else {
        PathBuf::from(base)
    };
    Some(root.join(folder))
}

/// The meter configuration file: `GLASS_CONFIG`, or the one under the
/// plugin's home. The spectrum configuration, the fonts and the icon set
/// are found from it: `spectrum.txt` beside it, `fonts` and `format-icons`
/// one level up.
fn config_path() -> String {
    std::env::var("GLASS_CONFIG").unwrap_or_else(|_| {
        lead::home()
            .join(METER_CONFIG)
            .to_string_lossy()
            .into_owned()
    })
}

/// The spectrum configuration beside the meter configuration.
/// The plugin's channel socket: `GLASS_CHANNEL`, or the default path.
fn channel_path() -> PathBuf {
    std::env::var_os(lead::CHANNEL_VAR)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(lead::CHANNEL_PATH))
}

fn spectrum_config_path() -> PathBuf {
    let config = PathBuf::from(config_path());
    match config.parent() {
        Some(dir) => dir.join(Path::new(SPECTRUM_CONFIG).file_name().unwrap_or_default()),
        None => lead::home().join(SPECTRUM_CONFIG),
    }
}

/// Values that stand in for the installed configuration's `[current]`
/// theme, meter and rotation interval, for reviewing themes without
/// touching the player's files.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Overrides {
    pub theme: Option<String>,
    pub meter: Option<String>,
    /// Seconds between meters; also turns title-driven rotation off.
    pub interval: Option<u32>,
    /// Frames a second in place of `frame.rate`.
    pub fps: Option<u32>,
}

static OVERRIDES: std::sync::Mutex<Option<Overrides>> = std::sync::Mutex::new(None);

/// Whether a design draws the number of bands its own `bins` names: so,
/// unless this display is told otherwise. A remote of a player older than
/// the first that makes its themes' files say what they show draws as that
/// player does, each design at what the theme is measured with.
static OWN_BANDS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Say whether designs follow their own number of bands from here on.
pub fn follow_own_bands(on: bool) {
    OWN_BANDS.store(on, std::sync::atomic::Ordering::Release);
}

/// Apply overrides to every later read of the installed configuration.
pub fn set_overrides(overrides: Overrides) {
    if let Ok(mut slot) = OVERRIDES.lock() {
        *slot = Some(overrides);
    }
}

/// The `[current]` section with one key set to a value, added when absent.
fn with_current(text: &str, key: &str, value: &str) -> String {
    let mut out = String::new();
    let mut in_current = false;
    let mut written = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            if in_current && !written {
                out.push_str(&format!("{key} = {value}\n"));
                written = true;
            }
            in_current = trimmed.eq_ignore_ascii_case("[current]");
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if in_current
            && trimmed
                .split_once('=')
                .is_some_and(|(k, _)| k.trim() == key)
        {
            if !written {
                out.push_str(&format!("{key} = {value}\n"));
                written = true;
            }
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    if !written {
        if in_current {
            out.push_str(&format!("{key} = {value}\n"));
        } else {
            out.push_str(&format!("[current]\n{key} = {value}\n"));
        }
    }
    out
}

/// The installed configuration's text with the overrides applied.
fn config_text() -> Option<String> {
    let mut text = lead::read_to_string(Path::new(&config_path()))?;
    let overrides = OVERRIDES.lock().ok().and_then(|slot| slot.clone());
    if let Some(overrides) = overrides {
        if let Some(theme) = &overrides.theme {
            text = with_current(&text, "meter.folder", theme);
        }
        if let Some(meter) = &overrides.meter {
            text = with_current(&text, "meter", meter);
        }
        if let Some(interval) = overrides.interval {
            text = with_current(&text, "random.meter.interval", &interval.to_string());
            text = with_current(&text, "random.change.title", "False");
        }
        if let Some(fps) = overrides.fps {
            text = with_current(&text, "frame.rate", &fps.to_string());
        }
    }
    Some(text)
}

/// The folder of an installed theme by its name, under the installed
/// `base.folder`; none without a configuration or the folder.
pub fn installed_theme_dir(name: &str) -> Option<PathBuf> {
    let text = config_text()?;
    let base = current_value(&text, "base.folder").filter(|b| !b.is_empty())?;
    let dir = PathBuf::from(base).join(name);
    dir.is_dir().then_some(dir)
}

/// Every theme folder under the installed `base.folder`, each with the
/// names of its meters, in folder order.
pub fn installed_themes() -> Vec<(String, Vec<String>)> {
    let Some(text) = config_text() else {
        return Vec::new();
    };
    let path = config_path();
    let base = current_value(&text, "base.folder")
        .filter(|b| !b.is_empty())
        .map(PathBuf::from)
        .or_else(|| Path::new(&path).parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));
    let mut themes: Vec<(String, Vec<String>)> = lead::dir_entries(&base)
        .into_iter()
        .filter(|dir| lead::is_file(&dir.join("meters.txt")))
        .map(|dir| {
            let sections = lead::read_to_string(&dir.join("meters.txt"))
                .map(|m| meter_sections(&m))
                .unwrap_or_default();
            let name = dir
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            (name, sections)
        })
        .collect();
    themes.sort();
    themes
}

/// Why the theme on show cannot be drawn, in a line, or none: no theme
/// named in the configuration, its folder not there, no `meters.txt` in
/// it, no meter in that, or the meter named not among them. The player's
/// display opens no window on such a theme, so the screen stays whoever's
/// it was, and the plugin says why.
pub fn theme_missing(skin: &SkinDesc) -> Option<String> {
    theme_missing_in(&config_text().unwrap_or_default(), &config_path(), skin)
}

fn theme_missing_in(text: &str, config_path: &str, skin: &SkinDesc) -> Option<String> {
    let Some(dir) = theme_dir_from(text, config_path) else {
        return Some("no theme is named in the configuration (meter.folder)".to_string());
    };
    let folder = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if !dir.is_dir() {
        return Some(format!(
            "the theme on show, {folder}, is not installed: no folder {}",
            dir.display()
        ));
    }
    let Some(meters) = lead::read_to_string(&dir.join("meters.txt")) else {
        return Some(format!("the theme on show, {folder}, has no meters.txt"));
    };
    let sections = meter_sections(&meters);
    if sections.is_empty() {
        return Some(format!(
            "the theme on show, {folder}, has no meter in its meters.txt"
        ));
    }
    let name = skin.name.trim();
    if !name.is_empty()
        && !name.eq_ignore_ascii_case("random")
        && !sections.iter().any(|s| s == name)
    {
        return Some(format!(
            "the meter {name} is not in the theme on show, {folder}"
        ));
    }
    None
}

/// The meters of the installed theme, after overrides.
pub fn installed_meter_names() -> Vec<String> {
    let Some(text) = config_text() else {
        return Vec::new();
    };
    theme_dir_from(&text, &config_path())
        .and_then(|dir| lead::read_to_string(&dir.join("meters.txt")))
        .map(|meters| meter_sections(&meters))
        .unwrap_or_default()
}

/// The meter rotation from the installed configuration. `random` walks every
/// section of the theme's meters file.
pub fn installed_rotation() -> Rotation {
    let path = config_path();
    let text = config_text().unwrap_or_default();
    let (names, random) = match selection_from_config(&text) {
        Selection::Named(_) => (Vec::new(), false),
        Selection::List(names) => (names, false),
        Selection::Random => {
            let sections = theme_dir_from(&text, &path)
                .and_then(|dir| lead::read_to_string(&dir.join("meters.txt")))
                .map(|meters| meter_sections(&meters))
                .unwrap_or_default();
            (sections, true)
        }
    };
    Rotation {
        names,
        random,
        interval: Duration::from_secs(u64::from(random_interval_from_config(&text))),
        on_title: random_change_title_from_config(&text),
    }
}

/// Where the player keeps the fanart it resolves; a reference the player
/// answers is a path under here.
pub const PLUGINS_DIR: &str = "/data/plugins";

/// What the player answers for an artist's fanart.
#[derive(Debug, Clone, Default, PartialEq, serde::Deserialize)]
pub struct FanartAnswer {
    #[serde(default)]
    pub success: bool,
    #[serde(default)]
    pub images: Vec<String>,
    #[serde(default)]
    pub interval_ms: u64,
    #[serde(default)]
    pub transition: String,
    #[serde(default)]
    pub transition_ms: u64,
    #[serde(default)]
    pub order: String,
}

/// Ask the player for an artist's fanart set and the slideshow settings.
/// In a browser the host is asked instead, through the wants.
#[cfg(not(target_arch = "wasm32"))]
fn fanart_list(artist: &str, uri: &str) -> FanartAnswer {
    #[derive(serde::Deserialize)]
    struct Outer {
        #[serde(default)]
        success: bool,
        #[serde(default)]
        data: Option<FanartAnswer>,
    }
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .new_agent();
    let body = serde_json::json!({
        "endpoint": "glass_artistfanart",
        "data": { "artist": artist, "uri": uri },
    });
    let Ok(mut response) = agent
        .post(format!("{}/api/v1/pluginEndpoint", player_http()))
        .header("Content-Type", "application/json")
        .send(body.to_string().as_bytes())
    else {
        return FanartAnswer::default();
    };
    let Ok(text) = response.body_mut().read_to_string() else {
        return FanartAnswer::default();
    };
    match serde_json::from_str::<Outer>(&text) {
        Ok(Outer {
            success: true,
            data: Some(answer),
        }) if answer.success => answer,
        Ok(Outer {
            data: Some(answer), ..
        }) => FanartAnswer {
            images: Vec::new(),
            ..answer
        },
        _ => FanartAnswer::default(),
    }
}

/// The file for a fanart reference: the player's own copy when it is there,
/// else fetched through the player and kept beside the album art; from the
/// host when the host brings the pictures, empty until it does.
fn fanart_file(reference: &str) -> String {
    if wants::host_pictures() {
        let (relative, url) = picture_in_table(&format!("/albumart?sectionimage={reference}"));
        return table_file(&relative, &url).unwrap_or_default();
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let local = Path::new(PLUGINS_DIR).join(reference);
        if local.is_file() {
            return local.to_string_lossy().into_owned();
        }
        fetch_art(&format!(
            "{}/albumart?sectionimage={reference}",
            player_http()
        ))
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default()
    }
    #[cfg(target_arch = "wasm32")]
    String::new()
}

/// How a fanart answer is on its way: from a thread asking the player, or
/// from the host, which reads the want and hands the answer in.
enum Asked {
    #[cfg(not(target_arch = "wasm32"))]
    Thread(mpsc::Receiver<FanartAnswer>),
    Host,
}

fn xorshift(seed: &mut u64) -> u64 {
    let mut x = *seed | 1;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *seed = x;
    x.wrapping_mul(0x2545_F491_4F6C_DD1D)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Why {
    Artist,
    Track,
    Interval,
}

/// The artist fanart slideshow as the player's own handler runs it: the set
/// is asked of the player when the artist changes, asked again on every track
/// and every timed interval, one picture forward per track and per interval,
/// in order or at random, with the position remembered per artist and set.
#[derive(Default)]
pub struct Slideshow {
    artist_key: String,
    track_key: String,
    refs: Vec<String>,
    index: usize,
    interval_ms: u64,
    transition: String,
    transition_ms: u64,
    order: String,
    last_advance: Option<Moment>,
    file: String,
    prev_file: String,
    transition_started: Option<Moment>,
    pending: Option<(Why, Asked)>,
    /// Position and last advance per artist and picture set.
    memory: HashMap<String, (usize, Option<Moment>)>,
    seed: u64,
}

impl Slideshow {
    fn ask(&mut self, why: Why, artist: &str, uri: &str) {
        if self.pending.is_some() {
            return;
        }
        if !wants::host_pictures() {
            #[cfg(not(target_arch = "wasm32"))]
            {
                let (tx, rx) = mpsc::channel();
                let (artist, uri) = (artist.to_string(), uri.to_string());
                thread::spawn(move || {
                    let _ = tx.send(fanart_list(&artist, &uri));
                });
                self.pending = Some((why, Asked::Thread(rx)));
            }
            return;
        }
        wants::fanart(artist, uri);
        self.pending = Some((why, Asked::Host));
    }

    fn memory_key(&self) -> String {
        format!("{}\0{}", self.artist_key, self.refs.join("\0"))
    }

    fn begin_transition(&mut self) {
        if matches!(self.transition.as_str(), "fade" | "merge") {
            self.prev_file = std::mem::take(&mut self.file);
            self.transition_started = Some(Moment::now());
        } else {
            self.prev_file.clear();
            self.transition_started = None;
        }
    }

    fn show(&mut self, index: usize) {
        if index >= self.refs.len() {
            self.file.clear();
            self.index = 0;
            return;
        }
        self.index = index;
        self.file = fanart_file(&self.refs[index]);
        let key = self.memory_key();
        self.memory.insert(key, (index, self.last_advance));
        while self.memory.len() > 20 {
            let first = self.memory.keys().next().cloned().unwrap();
            self.memory.remove(&first);
        }
    }

    fn start_index(&mut self) -> usize {
        let n = self.refs.len();
        if n == 0 {
            return 0;
        }
        if let Some((index, _)) = self.memory.get(&self.memory_key()) {
            return (*index).min(n - 1);
        }
        if self.order == "random" && n > 1 {
            (xorshift(&mut self.seed) % n as u64) as usize
        } else {
            0
        }
    }

    fn advance(&mut self) {
        let n = self.refs.len();
        if n <= 1 {
            return;
        }
        self.begin_transition();
        let next = if self.order == "random" {
            if n == 2 {
                1 - self.index
            } else {
                let mut pick = (xorshift(&mut self.seed) % (n as u64 - 1)) as usize;
                if pick >= self.index {
                    pick += 1;
                }
                pick
            }
        } else {
            (self.index + 1) % n
        };
        self.last_advance = Some(Moment::now());
        self.show(next);
    }

    fn interval_elapsed(&self) -> bool {
        self.interval_ms > 0
            && self
                .last_advance
                .is_none_or(|at| at.elapsed().as_millis() as u64 >= self.interval_ms)
    }

    fn take_answer(&mut self) {
        let Some((why, asked)) = &self.pending else {
            return;
        };
        let answer = match asked {
            #[cfg(not(target_arch = "wasm32"))]
            Asked::Thread(rx) => match rx.try_recv() {
                Ok(answer) => answer,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => FanartAnswer::default(),
            },
            Asked::Host => match wants::take_fanart_answer() {
                Some(text) => match serde_json::from_str::<FanartAnswer>(&text) {
                    Ok(answer) if answer.success => answer,
                    Ok(answer) => FanartAnswer {
                        images: Vec::new(),
                        ..answer
                    },
                    Err(_) => FanartAnswer::default(),
                },
                None => return,
            },
        };
        let why = *why;
        self.pending = None;
        self.interval_ms = answer.interval_ms;
        self.transition = if matches!(answer.transition.as_str(), "fade" | "merge") {
            answer.transition.clone()
        } else {
            "none".into()
        };
        self.transition_ms = answer.transition_ms.max(50);
        self.order = if answer.order == "random" {
            "random".into()
        } else {
            "sequential".into()
        };
        match why {
            Why::Artist => {
                self.refs = answer.images;
                if self.refs.is_empty() {
                    self.file.clear();
                    return;
                }
                let remembered = self.memory.get(&self.memory_key()).map(|(_, at)| *at);
                self.last_advance = remembered.unwrap_or(Some(Moment::now()));
                self.prev_file.clear();
                self.transition_started =
                    matches!(self.transition.as_str(), "fade" | "merge").then(Moment::now);
                let start = self.start_index();
                self.show(start);
                if self.refs.len() > 1 && self.interval_elapsed() {
                    self.advance();
                }
            }
            Why::Track | Why::Interval => {
                if answer.images != self.refs {
                    self.refs = answer.images;
                    self.transition_started = None;
                    self.prev_file.clear();
                    if self.refs.is_empty() {
                        self.file.clear();
                        self.index = 0;
                        return;
                    }
                    self.last_advance = Some(Moment::now());
                    if !self.file.is_empty() {
                        self.begin_transition();
                    }
                    let start = self.start_index();
                    self.show(start);
                } else if self.refs.len() > 1 {
                    self.advance();
                }
            }
        }
    }

    /// Once a second, with the player's artist and track location.
    pub fn update(&mut self, artist: &str, uri: &str) {
        self.take_answer();
        let key = artist.trim().to_ascii_lowercase();
        if key != self.artist_key {
            self.artist_key = key;
            self.track_key = uri.to_string();
            self.refs.clear();
            self.index = 0;
            self.file.clear();
            self.prev_file.clear();
            self.transition_started = None;
            self.pending = None;
            if !self.artist_key.is_empty() {
                self.ask(Why::Artist, artist, uri);
            }
            return;
        }
        if uri != self.track_key {
            self.track_key = uri.to_string();
            self.ask(Why::Track, artist, uri);
            return;
        }
        if self.refs.len() > 1 && self.interval_elapsed() {
            self.ask(Why::Interval, artist, uri);
        }
    }

    /// The picture on show, the one it replaces, and the transition's mode,
    /// length and progress in milliseconds. Every frame.
    pub fn snapshot(&mut self) -> (String, String, String, u32, u32) {
        self.take_answer();
        // A host brings the picture after it was chosen: look again until
        // it is there or the host said it is not.
        if wants::host_pictures() && self.file.is_empty() && self.index < self.refs.len() {
            self.file = fanart_file(&self.refs[self.index]);
        }
        let duration = self.transition_ms.max(50) as u32;
        let elapsed = match self.transition_started {
            Some(at) => at.elapsed().as_millis().min(u32::MAX as u128) as u32,
            None => duration,
        };
        if elapsed >= duration {
            self.transition_started = None;
            self.prev_file.clear();
        }
        (
            self.file.clone(),
            self.prev_file.clone(),
            self.transition.clone(),
            duration,
            elapsed.min(duration),
        )
    }
}

/// The fanart show across a change of meter, as what shows and what rests.
/// The show's place among an artist's pictures and the time of its last
/// advance are kept: a meter with a place for fanart takes the show up
/// where the meter before left it, and a meter without one rests it until
/// the next that has. A new show starts only where there was none.
fn fanart_carried(
    showing: Option<Slideshow>,
    rested: Option<Slideshow>,
    has_place: bool,
) -> (Option<Slideshow>, Option<Slideshow>) {
    let kept = showing.or(rested);
    if has_place {
        let show = kept.unwrap_or_else(|| Slideshow {
            seed: lead::epoch_nanos().max(1),
            ..Slideshow::default()
        });
        (Some(show), None)
    } else {
        (None, kept)
    }
}

/// The seconds left of a persist period of `seconds` that began at
/// `started_ms`, at `now_ms` on the same clock: whole seconds passed come
/// off, and the count never goes below zero or runs backwards from a
/// clock behind the start.
pub fn persist_left(seconds: u32, started_ms: u64, now_ms: u64) -> u32 {
    let passed = now_ms.saturating_sub(started_ms) / 1000;
    u64::from(seconds).saturating_sub(passed) as u32
}

/// The plugin's persist file: `duration:start_ms:mode`.
pub const PERSIST_FILE: &str = "/tmp/glass_persist";

/// Persist mode and seconds left, from the plugin's file and the wall clock.
/// Empty mode and zero when the file is absent or malformed.
pub fn persist_state(path: &str, now_epoch_ms: u64) -> (String, u32) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return (String::new(), 0);
    };
    let mut parts = text.trim().split(':');
    let (Some(duration), Some(start)) = (parts.next(), parts.next()) else {
        return (String::new(), 0);
    };
    let (Ok(duration), Ok(start)) = (duration.trim().parse::<u64>(), start.trim().parse::<u64>())
    else {
        return (String::new(), 0);
    };
    let mode = parts.next().unwrap_or("freeze").trim().to_ascii_lowercase();
    let elapsed = now_epoch_ms.saturating_sub(start) / 1000;
    (mode, duration.saturating_sub(elapsed) as u32)
}

/// Turn the pipe's raw levels into UI levels the way the meter engine does:
/// scale from the pipe's full scale to the UI's, apply the gain in dB and the
/// live gain file, run the stereo algorithm against the previous values,
/// average the last `smooth` snapshots, and derive mono.
pub struct Conditioner {
    spec: DataSourceSpec,
    gain_mult: f32,
    source_mult: f32,
    source_at: Option<Moment>,
    previous: Levels,
    window: VecDeque<Levels>,
}

impl Conditioner {
    pub fn new(spec: DataSourceSpec) -> Self {
        let gain_mult = 10f32.powf(spec.gain_db / 20.0);
        // The engine's buffer starts full of silence, so the first readings
        // rise over `smooth` snapshots.
        let window = std::iter::repeat_n(Levels::default(), spec.smooth).collect();
        Self {
            spec,
            gain_mult,
            source_mult: 1.0,
            source_at: None,
            previous: Levels::default(),
            window,
        }
    }

    fn refresh_source(&mut self) {
        if self.spec.gain_source.is_empty() {
            return;
        }
        if self
            .source_at
            .is_some_and(|at| at.elapsed() < Duration::from_secs(1))
        {
            return;
        }
        self.source_at = Some(Moment::now());
        self.source_mult = std::fs::read_to_string(&self.spec.gain_source)
            .ok()
            .and_then(|t| t.trim().parse::<f32>().ok())
            .map(|db| 10f32.powf(db / 20.0))
            .unwrap_or(1.0);
    }

    fn channel(&self, previous: f32, new: f32) -> f32 {
        match self.spec.stereo.as_str() {
            "average" => (previous + new) / 2.0,
            "logarithm" => {
                if previous == 0.0 {
                    0.0
                } else {
                    let db = (20.0 * (new / previous).log10()).clamp(-20.0, 3.0);
                    (db + 20.0) * (100.0 / 23.0)
                }
            }
            _ => new,
        }
    }

    /// One raw stereo record from the pipe becomes the levels to plot.
    pub fn condition(&mut self, raw_left: u16, raw_right: u16) -> Levels {
        self.refresh_source();
        let gain = self.gain_mult * self.source_mult;
        let scale =
            |raw: u16| (self.spec.max_ui * (f32::from(raw) / self.spec.max_pipe) * gain).floor();
        let new_left = scale(raw_left);
        let new_right = scale(raw_right);
        let new_mono = match self.spec.mono.as_str() {
            "maximum" => new_left.max(new_right),
            _ => (new_left + new_right) / 2.0,
        };
        let mut levels = Levels {
            left: self.channel(self.previous.left, new_left),
            right: self.channel(self.previous.right, new_right),
            mono: self.channel(self.previous.mono, new_mono),
        };
        if self.spec.smooth > 0 {
            self.window.push_back(levels);
            self.window.pop_front();
            let n = self.spec.smooth as f32;
            levels = Levels {
                left: self.window.iter().map(|l| l.left).sum::<f32>() / n,
                right: self.window.iter().map(|l| l.right).sum::<f32>() / n,
                mono: self.window.iter().map(|l| l.mono).sum::<f32>() / n,
            };
        }
        self.previous = levels;
        levels
    }
}

/// A text field's own font file as the player finds it: an absolute path
/// that exists, else the file inside the theme folder, else under
/// `font.path`. Not found means the font of the field's style (the clock
/// font for a time field), so the field is left empty.
pub fn resolve_own_font(spec: &mut TextSpec, theme_dir: &str, font_path: &str) {
    if spec.font_file.is_empty() {
        return;
    }
    let value = spec.font_file.clone();
    let mut candidates = Vec::new();
    if value.starts_with('/') {
        candidates.push(PathBuf::from(&value));
    }
    for base in [theme_dir, font_path] {
        if !base.is_empty() {
            candidates
                .push(Path::new(base.trim_end_matches('/')).join(value.trim_start_matches('/')));
        }
    }
    // Found where the display reads its files: on a player the file system,
    // in a browser the page's table, which `Path::is_file` never sees.
    spec.font_file = candidates
        .into_iter()
        .find(|p| lead::is_file(p))
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
}

/// One HTTP GET against the player. `None` when it does not answer.
fn player_get(path: &str) -> Option<String> {
    let (host, _) = player();
    let mut stream = player_connect(Duration::from_millis(500))?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(1500)));
    stream
        .write_all(
            format!("GET {path} HTTP/1.0\r\nHost: {host}\r\nConnection: close\r\n\r\n").as_bytes(),
        )
        .ok()?;
    let mut buf = String::new();
    stream.read_to_string(&mut buf).ok()?;
    Some(
        buf.split_once("\r\n\r\n")
            .map(|(_, body)| body.to_string())
            .unwrap_or(buf),
    )
}

/// A track of the player's queue as the player itself says it, for a
/// display the plugin has pushed no queue to: its title (or name), artist
/// and album, and its length in seconds, 0 where the player does not say.
#[derive(Debug, Clone, PartialEq, Default)]
struct AskedTrack {
    title: String,
    artist: String,
    album: String,
    duration: f32,
}

/// The player's queue, asked of the player: every track in its order.
/// Empty when there is none or the player does not answer. It waits on the
/// network, so it is asked beside the one who draws ([`Beside`]).
fn player_queue() -> Vec<AskedTrack> {
    player_get("/api/v1/getQueue")
        .map(|body| asked_tracks(&body))
        .unwrap_or_default()
}

/// The tracks of a `getQueue` answer, which is the list itself or an
/// object that holds it under `queue`.
fn asked_tracks(body: &str) -> Vec<AskedTrack> {
    let Ok(value) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let items = value
        .as_array()
        .or_else(|| value.get("queue").and_then(|q| q.as_array()));
    let Some(items) = items else {
        return Vec::new();
    };
    items
        .iter()
        .map(|item| {
            let text = |key: &str| {
                item.get(key)
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string()
            };
            let title = text("title");
            AskedTrack {
                title: if title.is_empty() {
                    text("name")
                } else {
                    title
                },
                artist: text("artist"),
                album: text("album"),
                duration: item
                    .get("duration")
                    .and_then(|d| d.as_f64())
                    .unwrap_or(0.0)
                    .max(0.0) as f32,
            }
        })
        .collect()
}

/// One question at a time that waits on the network, asked beside the one
/// who draws: begun on a thread of its own, its answer taken when it has
/// come. A player that is switched off answers nothing, and whoever asks
/// it waits the whole time allowed; until 0.11.84 the drawing loop asked
/// the player itself whenever the plugin's channel was gone, and a remote
/// whose player was off drew one or two frames a second.
#[cfg(not(target_arch = "wasm32"))]
struct Beside<T> {
    pending: Option<mpsc::Receiver<T>>,
}

/// In a browser nothing is asked of a player: the page hands the plugin's
/// words over itself, and there is no thread to ask on.
#[cfg(target_arch = "wasm32")]
struct Beside<T> {
    never: std::marker::PhantomData<T>,
}

#[cfg(target_arch = "wasm32")]
impl<T: Send + 'static> Beside<T> {
    fn new() -> Self {
        Self {
            never: std::marker::PhantomData,
        }
    }

    fn begin(&mut self, _ask: impl FnOnce() -> T + Send + 'static) -> bool {
        false
    }

    fn take(&mut self) -> Option<T> {
        None
    }

    fn take_within(&mut self, _limit: Duration) -> Option<T> {
        None
    }

    fn forget(&mut self) {}
}

#[cfg(not(target_arch = "wasm32"))]
impl<T: Send + 'static> Beside<T> {
    fn new() -> Self {
        Self { pending: None }
    }

    /// Ask, unless a question is under way. False where it was not begun:
    /// one is under way, or there is no thread to ask on.
    fn begin(&mut self, ask: impl FnOnce() -> T + Send + 'static) -> bool {
        if self.pending.is_some() {
            return false;
        }
        let (tx, rx) = mpsc::channel();
        let began = thread::Builder::new()
            .name("glass-ask".to_string())
            .spawn(move || {
                // Nobody waits any more when the answer was let go of.
                let _ = tx.send(ask());
            });
        if began.is_ok() {
            self.pending = Some(rx);
        }
        began.is_ok()
    }

    /// The answer, if it has come.
    fn take(&mut self) -> Option<T> {
        let answer = match self.pending.as_ref()?.try_recv() {
            Ok(answer) => Some(answer),
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => None,
        };
        self.pending = None;
        answer
    }

    /// The answer, waited for up to `limit`: for the first one of a run,
    /// so its first frame is not painted from nothing.
    fn take_within(&mut self, limit: Duration) -> Option<T> {
        let answer = match self.pending.as_ref()?.recv_timeout(limit) {
            Ok(answer) => Some(answer),
            Err(mpsc::RecvTimeoutError::Timeout) => return None,
            Err(mpsc::RecvTimeoutError::Disconnected) => None,
        };
        self.pending = None;
        answer
    }

    /// Let go of the question under way: its answer is wanted no more.
    fn forget(&mut self) {
        self.pending = None;
    }
}

/// How long the first answer of a run is waited for, the player's state
/// and then its queue: what the first state from the plugin's channel is
/// given ([`Channel::await_state`]).
const FIRST_ANSWER: Duration = Duration::from_millis(300);

/// A file named `basename` in `dir`, matched exactly first, then ignoring
/// case. Volumio ships `YouTube.svg`, which a case-sensitive open misses.
pub fn existing_icon_file(dir: &str, basename: &str) -> Option<PathBuf> {
    if dir.is_empty() || basename.is_empty() {
        return None;
    }
    let exact = Path::new(dir).join(basename);
    if lead::is_file(&exact) {
        return Some(exact);
    }
    let wanted = basename.to_ascii_lowercase();
    lead::dir_entries(Path::new(dir)).into_iter().find(|path| {
        path.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.to_ascii_lowercase() == wanted)
    })
}

/// The icon for a key: the skin's `format-icons` (`.png` then `.svg`), the
/// player's own set (`.svg`), then Volumio's stock set. Empty when none.
/// In the skin's folder the icon may also carry the type's own name where
/// that differs from its key (`webradio` for `radio`, `tidal_connect` for
/// `tidal`): the key's file first, then the name's.
pub fn resolve_icon(key: &str, name: &str, skin_icons: &str, plugin_icons: &str) -> String {
    if key.is_empty() {
        return String::new();
    }
    let named = (!name.is_empty() && name != key).then_some(name);
    for base in std::iter::once(key).chain(named) {
        for ext in [".png", ".svg"] {
            if let Some(found) = existing_icon_file(skin_icons, &format!("{base}{ext}")) {
                return found.to_string_lossy().into_owned();
            }
        }
    }
    if let Some(found) = existing_icon_file(plugin_icons, &format!("{key}.svg")) {
        return found.to_string_lossy().into_owned();
    }
    existing_icon_file(STOCK_ICONS, &format!("{key}.svg"))
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Album art location as the player reports it, made fetchable. A leading
/// slash is a path served by the player itself; anything else is used as is.
pub fn art_url(reported: &str) -> String {
    if reported.starts_with('/') {
        return format!("{}{reported}", player_http());
    }
    // A picture the player's own Manager serves, which the plugin names at
    // the player's own address: a remote reaches that Manager at the
    // address it knows the Manager by.
    if let (Some(manager), Some(path)) = (manager_url(), local_manager_path(reported)) {
        return format!("{manager}{path}");
    }
    reported.to_string()
}

/// The path of a picture named at the player's own address,
/// `http://127.0.0.1:<port>/…`; none for any other address.
pub fn local_manager_path(reported: &str) -> Option<&str> {
    let rest = reported.strip_prefix("http://127.0.0.1:")?;
    let slash = rest.find('/')?;
    rest[..slash].parse::<u16>().ok()?;
    Some(&rest[slash..])
}

fn fnv1a(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// How many pictures brought for the display are kept, on disk and in a
/// host's table alike: a whole fanart set (thirty at most) with the covers
/// beside it. A cover arrives with every track, and from a player that
/// stamps its cover's address with the time, with every state it pushes;
/// kept without end they filled the temp dir of a player up for weeks and
/// the memory of a page open for days.
const PICTURES_KEPT: usize = 48;
/// How many of the rows' covers are kept, the queue's and the browser's,
/// in a cache of their own: two lists of 48 and room beside them, so one
/// list's covers never push out the other's or the album art.
const ROWS_KEPT: usize = 128;

/// The folders of the host's table that hold what arrives track by track,
/// bounded once: the covers and fanart, and the track folders' pictures.
fn keep_brought_pictures_bounded() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        for folder in ["pictures", "track"] {
            let prefix = format!("{}/", lead::home().join(folder).to_string_lossy());
            lead::vfs::bound(&prefix, PICTURES_KEPT);
        }
        let rows = format!("{}/", lead::home().join("rows").to_string_lossy());
        lead::vfs::bound(&rows, ROWS_KEPT);
        // The picture when nothing plays: the one on show and the next chosen.
        let backgrounds = format!("{}/", lead::home().join("backgrounds").to_string_lossy());
        lead::vfs::bound(&backgrounds, 2);
    });
}

/// Keep the newest `keep` pictures of the art cache and drop the rest,
/// never `spare`, the one just fetched or taken up again. Newest is by the
/// file's time, which a picture taken up again is given afresh, so what is
/// on show is never among the oldest.
#[cfg(not(target_arch = "wasm32"))]
fn prune_art(dir: &Path, keep: usize, spare: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut pictures: Vec<(std::time::SystemTime, PathBuf)> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "img"))
        .filter_map(|path| Some((path.metadata().ok()?.modified().ok()?, path)))
        .collect();
    if pictures.len() <= keep {
        return;
    }
    pictures.sort();
    let over = pictures.len() - keep;
    for (_, path) in pictures.into_iter().filter(|(_, p)| p != spare).take(over) {
        let _ = std::fs::remove_file(path);
    }
}

/// Fetch one picture into the art cache under the temp dir. `None` when the
/// player does not answer, the answer is not an image, or the file cannot be
/// written. A picture fetched earlier for the same location is reused.
/// Where a picture the player reports lands when the host brings it: its
/// path under the home, by the location's hash, and the manager's route
/// the host fetches it from.
fn picture_in_table(reported: &str) -> (String, String) {
    keep_brought_pictures_bounded();
    (
        format!("pictures/{:016x}.img", fnv1a(reported)),
        format!("/api/face/picture?at={}", bring::encode(reported)),
    )
}

/// A row's cover in the host's table: under `rows/`, bounded on its own.
fn row_picture_in_table(reported: &str) -> (String, String) {
    keep_brought_pictures_bounded();
    (
        format!("rows/{:016x}.img", fnv1a(reported)),
        format!("/api/face/picture?at={}", bring::encode(reported)),
    )
}

/// The picture of the user's own for when nothing plays, brought by the
/// host as the album art is: its path in the table once it is in, `None`
/// with the file wanted from the manager while it is not, and `None` for
/// good once the manager said there is none. On a machine always `None`:
/// there a face reads the folder its launcher names.
pub fn host_picture(name: &str) -> Option<String> {
    host_picture_from(name, "")
}

/// The same picture asked for at `url` where the player's line gave one
/// (its address carries the file's stamp, so a picture uploaded again
/// under the same name is a fresh load in the browser); the plain address
/// where the line gave none.
pub fn host_picture_from(name: &str, url: &str) -> Option<String> {
    let name = name.trim();
    if !wants::host_pictures() || !bring::picture_name_ok(name) {
        return None;
    }
    keep_brought_pictures_bounded();
    let url = url.trim();
    let address = if url.starts_with("/api/backgrounds/") {
        url.to_string()
    } else {
        format!("/api/backgrounds/{}/file", bring::encode(name))
    };
    table_file(&format!("backgrounds/{name}"), &address)
}

/// A file the host brings: its path when it is in the table, `None` when
/// the host said it is missing, and `None` with the file wanted otherwise.
fn table_file(relative: &str, url: &str) -> Option<String> {
    let full = lead::home().join(relative).to_string_lossy().into_owned();
    if lead::vfs::has(&full) {
        return Some(full);
    }
    if !lead::vfs::is_missing(&full) {
        wants::file(relative, url);
    }
    None
}

/// What picture a file is, by how it begins: the media type of a format
/// the display draws (JPEG, PNG, GIF, WebP), or `None`. A server's word
/// for what it sends is not needed, and not every server gives one: a
/// proxy that passes a cover on unlabelled sends a picture all the same.
pub fn picture_kind(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) {
        Some("image/png")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// Whether the art cache's trouble has been said: a folder that cannot be
/// made or written is said once, not at every track.
#[cfg(not(target_arch = "wasm32"))]
static ART_CACHE_SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Why a picture was not fetched, said: the cache's trouble once, at Warn,
/// since nothing will show until it is mended; a fetch that fails at
/// Verbose, since a track without a cover is ordinary.
#[cfg(not(target_arch = "wasm32"))]
fn art_gave_up(cache: bool, why: &str) {
    if cache {
        if !ART_CACHE_SAID.swap(true, std::sync::atomic::Ordering::AcqRel) {
            logline::say!(Warn, "artwork", "album art: {why}; no picture will show");
        }
    } else {
        logline::say!(Verbose, "artwork", "album art: {why}");
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn fetch_art(reported: &str) -> Option<PathBuf> {
    fetch_art_into(reported, "glass-art", PICTURES_KEPT)
}

/// A row's cover, fetched into the rows' own cache.
#[cfg(not(target_arch = "wasm32"))]
fn fetch_row_art(reported: &str) -> Option<PathBuf> {
    fetch_art_into(reported, "glass-art-rows", ROWS_KEPT)
}

/// The player's stand-in covers: the pictures Volumio answers where it has
/// no cover for a track, its own artwork as a JPEG when nothing is named
/// and as a PNG when a path with an icon is named. Learned once from the
/// player itself, by their digests, for the player named now; a fetched
/// cover equal to one is no cover, so the blurred backdrop falls to the
/// colour and a row shows its own mark, instead of the stand-in blurred
/// to a dark box. Until learned, nothing is refused.
#[cfg(not(target_arch = "wasm32"))]
static STANDINS: std::sync::Mutex<Option<(String, Vec<[u8; 32]>)>> = std::sync::Mutex::new(None);

/// Where the player answers a stand-in: nothing named, a video file with
/// no cover, a music file with no cover.
#[cfg(not(target_arch = "wasm32"))]
const STANDIN_ASKS: [&str; 3] = [
    "/albumart",
    "/albumart?path=%2Fglass-no-such-file%2Fx.mp4&icon=fa-file-video-o",
    "/albumart?path=%2Fglass-no-such-file%2Fx.flac&icon=fa-music",
];

#[cfg(not(target_arch = "wasm32"))]
fn digest_of(bytes: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes).into()
}

/// Whether `bytes` are one of the stand-ins learned.
#[cfg(not(target_arch = "wasm32"))]
fn is_standin_of(bytes: &[u8], learned: &[[u8; 32]]) -> bool {
    !learned.is_empty() && learned.contains(&digest_of(bytes))
}

/// The stand-ins of the player named now: learned on the first ask, kept
/// while the player stays, learned again when it changes; none while the
/// player could not be asked, and asked again at the next fetch then.
#[cfg(not(target_arch = "wasm32"))]
fn standins() -> Vec<[u8; 32]> {
    let base = player_http();
    if let Ok(known) = STANDINS.lock() {
        if let Some((for_base, digests)) = known.as_ref() {
            if *for_base == base {
                return digests.clone();
            }
        }
    }
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(3)))
        .build()
        .new_agent();
    let mut digests: Vec<[u8; 32]> = Vec::new();
    for ask in STANDIN_ASKS {
        let Ok(mut response) = agent.get(format!("{base}{ask}")).call() else {
            continue;
        };
        let Ok(bytes) = response.body_mut().read_to_vec() else {
            continue;
        };
        if picture_kind(&bytes).is_none() {
            continue;
        }
        let digest = digest_of(&bytes);
        if !digests.contains(&digest) {
            digests.push(digest);
        }
    }
    if digests.is_empty() {
        return digests;
    }
    logline::say!(
        Verbose,
        "artwork",
        "album art: the player's stand-in pictures learned at {base}: {}",
        digests.len()
    );
    if let Ok(mut known) = STANDINS.lock() {
        *known = Some((base, digests.clone()));
    }
    digests
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod standin_tests {
    use super::{digest_of, is_standin_of};

    /// A picture equal to a learned stand-in is no cover; any other
    /// picture is one; with nothing learned nothing is refused.
    #[test]
    fn a_learned_stand_in_is_no_cover_and_nothing_else_is() {
        let standin = b"\x89PNG\r\n\x1a\nthe player's own artwork".to_vec();
        let cover = b"\xff\xd8\xff\xe0a real cover".to_vec();
        let learned = vec![digest_of(&standin)];
        assert!(is_standin_of(&standin, &learned));
        assert!(!is_standin_of(&cover, &learned));
        assert!(!is_standin_of(&standin, &[]));
        let mut altered = standin.clone();
        altered.push(0);
        assert!(
            !is_standin_of(&altered, &learned),
            "one byte more is another picture"
        );
    }
}

/// The picture at a reported location, fetched into the cache folder
/// `folder` under the system's temporary directory and kept there with
/// the newest `keep`; the file it landed in, or none: none too where the
/// picture is the player's stand-in for a track without a cover.
#[cfg(not(target_arch = "wasm32"))]
fn fetch_art_into(reported: &str, folder: &str, keep: usize) -> Option<PathBuf> {
    let dir = std::env::temp_dir().join(folder);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        art_gave_up(
            true,
            &format!("the cache folder {} cannot be made: {e}", dir.display()),
        );
        return None;
    }
    let path = dir.join(format!("{:016x}.img", fnv1a(reported)));
    if path.is_file() {
        // A stand-in kept from before it was known as one goes; no cover.
        if std::fs::read(&path)
            .map(|bytes| is_standin_of(&bytes, &standins()))
            .unwrap_or(false)
        {
            let _ = std::fs::remove_file(&path);
            art_gave_up(
                false,
                &format!("{reported} is the player's stand-in picture: no cover"),
            );
            return None;
        }
        // Taken up again: it counts as new, so it is not the next to go.
        if let Ok(file) = std::fs::OpenOptions::new().write(true).open(&path) {
            let _ = file.set_modified(std::time::SystemTime::now());
        }
        return Some(path);
    }
    let url = art_url(reported);
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(3)))
        .build()
        .new_agent();
    let mut response = match agent.get(&url).call() {
        Ok(response) => response,
        Err(e) => {
            art_gave_up(false, &format!("{url} could not be fetched: {e}"));
            return None;
        }
    };
    let labelled = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase()
        .contains("image");
    let bytes = match response.body_mut().read_to_vec() {
        Ok(bytes) => bytes,
        Err(e) => {
            art_gave_up(false, &format!("{url} could not be read: {e}"));
            return None;
        }
    };
    // A picture by the server's word, or by its own first bytes where the
    // server gives no word or another.
    if !labelled && picture_kind(&bytes).is_none() {
        art_gave_up(
            false,
            &format!("{url} answered no picture ({} bytes)", bytes.len()),
        );
        return None;
    }
    // The player's own stand-in, answered where a track has no cover, is
    // no cover: nothing is kept, the colour shows.
    if is_standin_of(&bytes, &standins()) {
        art_gave_up(
            false,
            &format!("{url} is the player's stand-in picture: no cover"),
        );
        return None;
    }
    if let Err(e) = std::fs::write(&path, bytes) {
        art_gave_up(
            true,
            &format!("the picture cannot be kept at {}: {e}", path.display()),
        );
        return None;
    }
    prune_art(&dir, keep, &path);
    Some(path)
}

/// On a remote, the pictures of the playing track's folder are brought
/// from the player's manager into the cache home, one look per track
/// folder, off the frame loop: for each group of candidate names the
/// first the player has, or empty. `None` while the look is under way.
#[derive(Default)]
struct RemoteFolder {
    key: String,
    files: Option<Vec<String>>,
    #[cfg(not(target_arch = "wasm32"))]
    pending: Option<mpsc::Receiver<Vec<String>>>,
}

impl RemoteFolder {
    /// The files for the track at `uri`, or `None` while they are fetched.
    fn want(&mut self, uri: &str, groups: &[Vec<String>], manager: &str) -> Option<Vec<String>> {
        let key = uri.rfind('/').map(|i| &uri[..i]).unwrap_or(uri).to_string();
        if wants::host_pictures() {
            if key != self.key {
                self.key = key;
                self.files = None;
            }
            if self.files.is_none() {
                self.files = folder_files_from_table(uri, groups);
            }
            return self.files.clone();
        }
        #[cfg(target_arch = "wasm32")]
        {
            // Without the host's pictures and without threads there is no
            // way to the manager: the groups stay empty.
            let _ = (key, manager);
            Some(vec![String::new(); groups.len()])
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.want_from_thread(key, uri, groups, manager)
    }

    /// The files fetched from the manager on a thread of their own.
    #[cfg(not(target_arch = "wasm32"))]
    fn want_from_thread(
        &mut self,
        key: String,
        uri: &str,
        groups: &[Vec<String>],
        manager: &str,
    ) -> Option<Vec<String>> {
        if key != self.key {
            self.key = key.clone();
            self.files = None;
            let (tx, rx) = mpsc::channel();
            let uri = uri.to_string();
            let groups = groups.to_vec();
            let manager = manager.to_string();
            let home = std::env::var(lead::HOME_VAR).unwrap_or_else(|_| ".".to_string());
            thread::spawn(move || {
                let _ = tx.send(fetch_folder_files(&manager, &home, &uri, &groups));
            });
            self.pending = Some(rx);
        }
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(files) => {
                    self.files = Some(files);
                    self.pending = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.files = Some(vec![String::new(); groups.len()]);
                    self.pending = None;
                }
            }
        }
        self.files.clone()
    }
}

/// Where the track's folder has none of a layer's pictures, one the theme
/// brings under one of the layer's names stands in: the names in the
/// layer's order, looked for in the theme's own folder, where the display
/// reads the theme's files.
fn theme_stand_ins(theme_dir: &str, layers: &[Vec<String>], mut files: Vec<String>) -> Vec<String> {
    if theme_dir.is_empty() {
        return files;
    }
    for (file, names) in files.iter_mut().zip(layers) {
        if !file.is_empty() {
            continue;
        }
        let found = names
            .iter()
            .filter_map(|name| plain_name(name))
            .map(|name| Path::new(theme_dir).join(name))
            .find(|candidate| lead::is_file(candidate));
        if let Some(found) = found {
            *file = found.to_string_lossy().into_owned();
        }
    }
    files
}

/// The track's folder under the home: `track/<folder hash>`.
fn track_folder_dir(uri: &str) -> String {
    use sha2::{Digest, Sha256};
    let folder = uri.rfind('/').map(|i| &uri[..i]).unwrap_or(uri);
    let hash = format!("{:x}", Sha256::digest(folder.as_bytes()));
    format!("track/{}", &hash[..16])
}

/// A candidate name a theme may ask for from the track's folder: a plain
/// file name, nothing that walks.
fn plain_name(name: &str) -> Option<&str> {
    let name = name.trim();
    (!name.is_empty() && !name.contains('/') && !name.contains("..")).then_some(name)
}

/// The track's folder pictures as the host brings them: for each group the
/// first candidate in the table, candidates the host said are missing
/// passed over, and `None` while one is wanted. The candidates are asked
/// for one at a time, in the theme's order, so the first the player has
/// is the one taken.
fn folder_files_from_table(uri: &str, groups: &[Vec<String>]) -> Option<Vec<String>> {
    keep_brought_pictures_bounded();
    let dir = track_folder_dir(uri);
    let mut files = Vec::with_capacity(groups.len());
    for names in groups {
        let mut found = String::new();
        for name in names.iter().filter_map(|n| plain_name(n)) {
            let relative = format!("{dir}/{name}");
            let url = format!(
                "/api/remote/track-file?uri={}&name={}",
                bring::encode(uri),
                bring::encode(name)
            );
            let full = lead::home().join(&relative).to_string_lossy().into_owned();
            if lead::vfs::has(&full) {
                found = full;
                break;
            }
            if lead::vfs::is_missing(&full) {
                continue;
            }
            wants::file(&relative, &url);
            return None;
        }
        files.push(found);
    }
    Some(files)
}

/// For each group, the first candidate the player serves from the track's
/// folder, landed under `<home>/track/<folder hash>/`, else empty.
#[cfg(not(target_arch = "wasm32"))]
fn fetch_folder_files(manager: &str, home: &str, uri: &str, groups: &[Vec<String>]) -> Vec<String> {
    let dir = Path::new(home).join(track_folder_dir(uri));
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(8)))
        .build()
        .new_agent();
    groups
        .iter()
        .map(|names| {
            names
                .iter()
                .map(|n| n.trim())
                .filter(|n| !n.is_empty() && !n.contains('/') && !n.contains(".."))
                .find_map(|name| {
                    let url = format!(
                        "{manager}/api/remote/track-file?uri={}&name={}",
                        remote::encode(uri),
                        remote::encode(name)
                    );
                    let mut response = agent.get(&url).call().ok()?;
                    if response.status() != 200 {
                        return None;
                    }
                    let bytes = response.body_mut().read_to_vec().ok()?;
                    if bytes.is_empty() {
                        return None;
                    }
                    std::fs::create_dir_all(&dir).ok()?;
                    let file = dir.join(name);
                    let part = dir.join(format!("{name}.part"));
                    std::fs::write(&part, bytes).ok()?;
                    std::fs::rename(&part, &file).ok()?;
                    Some(file.to_string_lossy().into_owned())
                })
                .unwrap_or_default()
        })
        .collect()
}

/// The cover to show: `found`, the file of the wanted location, when it is
/// there. While it is not, the cover on show stays where it is of the same
/// track: a player may give one track's cover a new address at every state
/// it pushes (the Squeezelite plugin stamps the address with the time), and
/// a cover that went dark for every fetch blinked at each pause and each
/// change of volume. A new track's cover is waited for with none on show,
/// and no location at all shows none.
fn cover_to_show<'a>(
    found: &'a str,
    wanted: &str,
    track: &str,
    shown: &'a (String, String),
) -> &'a str {
    if !found.is_empty() {
        found
    } else if !wanted.is_empty() && !shown.0.is_empty() && shown.1 == track {
        &shown.0
    } else {
        ""
    }
}

/// The queue's places a changer's slots show: a new play (position 0)
/// starts in the first slot with the next tracks after it; otherwise the
/// slot before holds the track before, as prev, play, next; the window
/// never runs past the queue's end while the queue can fill it.
pub fn disc_window(len: usize, slots: usize, position: usize) -> std::ops::Range<usize> {
    if len == 0 || slots == 0 {
        return 0..0;
    }
    let start = position.saturating_sub(1).min(len.saturating_sub(slots));
    start..(start + slots).min(len)
}

/// The covers of a changer's discs: each location the player reports is
/// fetched once, one at a time in the background, and the file it landed
/// in is kept; a location not fetched yet answers empty. On a browser the
/// host brings the pictures through its table, as the album art's.
#[derive(Default)]
struct DiscArt {
    have: HashMap<String, String>,
    /// Whether these are rows' covers, kept in the rows' own cache rather
    /// than with the album art.
    rows: bool,
    #[cfg(not(target_arch = "wasm32"))]
    pending: Option<(String, mpsc::Receiver<Option<PathBuf>>)>,
}

impl DiscArt {
    /// A fetcher for rows' covers: the queue's and the browser's.
    fn rows() -> Self {
        DiscArt {
            rows: true,
            ..Default::default()
        }
    }

    /// Whether a fetch under way has landed since the last look: its file
    /// goes into the table, and the caller derives the scene again so the
    /// disc wears its cover and the next fetch starts, without waiting for
    /// the player's next state.
    fn landed(&mut self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some((reported, rx)) = &self.pending {
                match rx.try_recv() {
                    Ok(result) => {
                        let file = result
                            .map(|p| p.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        self.have.insert(reported.clone(), file);
                        self.pending = None;
                        return true;
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                    Err(mpsc::TryRecvError::Disconnected) => {
                        self.pending = None;
                        return true;
                    }
                }
            }
        }
        false
    }

    /// The files for the wanted locations, in order, empty where not here yet.
    fn files_for(&mut self, wanted: &[String]) -> Vec<String> {
        if wants::host_pictures() {
            return wanted
                .iter()
                .map(|reported| {
                    if reported.is_empty() {
                        return String::new();
                    }
                    let (relative, url) = if self.rows {
                        row_picture_in_table(reported)
                    } else {
                        picture_in_table(reported)
                    };
                    table_file(&relative, &url).unwrap_or_default()
                })
                .collect();
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some((reported, rx)) = &self.pending {
                match rx.try_recv() {
                    Ok(result) => {
                        let file = result
                            .map(|p| p.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        self.have.insert(reported.clone(), file);
                        self.pending = None;
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                    Err(mpsc::TryRecvError::Disconnected) => self.pending = None,
                }
            }
            if self.pending.is_none() {
                if let Some(next) = wanted
                    .iter()
                    .find(|r| !r.is_empty() && !self.have.contains_key(*r))
                    .cloned()
                {
                    let (tx, rx) = mpsc::channel();
                    let reported = next.clone();
                    let rows = self.rows;
                    thread::spawn(move || {
                        let _ = tx.send(if rows {
                            fetch_row_art(&reported)
                        } else {
                            fetch_art(&reported)
                        });
                    });
                    self.pending = Some((next, rx));
                }
            }
            // What is no longer wanted is let go, the fetched files stay cached on disk.
            self.have.retain(|k, _| wanted.iter().any(|w| w == k));
        }
        wanted
            .iter()
            .map(|r| self.have.get(r).cloned().unwrap_or_default())
            .collect()
    }
}

/// Fetches the picture for the current album art location in the background
/// and remembers the file it landed in. One fetch runs at a time; a location
/// that changes meanwhile is fetched once the running one returns.
#[derive(Default)]
struct ArtFetcher {
    wanted: String,
    /// The track the wanted location is the cover of.
    track: String,
    /// The cover on show and the track it is of.
    shown: (String, String),
    #[cfg(not(target_arch = "wasm32"))]
    have_url: String,
    #[cfg(not(target_arch = "wasm32"))]
    have_file: String,
    #[cfg(not(target_arch = "wasm32"))]
    pending: Option<(String, mpsc::Receiver<Option<PathBuf>>)>,
}

impl ArtFetcher {
    /// The cover's location as the player reports it, and the track it is
    /// the cover of.
    fn want(&mut self, reported: &str, track: &str) {
        self.wanted = reported.to_string();
        self.track = track.to_string();
    }

    /// The file to show: the one for the wanted location, or, while that
    /// is not there, the cover on show where it is of the same track; else
    /// empty.
    fn file(&mut self) -> String {
        let found = self.found();
        let file = cover_to_show(&found, &self.wanted, &self.track, &self.shown).to_string();
        if !found.is_empty() {
            self.shown = (found, self.track.clone());
        }
        file
    }

    /// The file for the wanted location, or empty while it is not there yet.
    fn found(&mut self) -> String {
        if wants::host_pictures() {
            if self.wanted.is_empty() {
                return String::new();
            }
            let (relative, url) = picture_in_table(&self.wanted);
            return table_file(&relative, &url).unwrap_or_default();
        }
        #[cfg(target_arch = "wasm32")]
        {
            String::new()
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.file_from_thread()
    }

    /// The file for the wanted location, fetched on a thread of its own.
    #[cfg(not(target_arch = "wasm32"))]
    fn file_from_thread(&mut self) -> String {
        if let Some((url, rx)) = &self.pending {
            match rx.try_recv() {
                Ok(result) => {
                    self.have_url = url.clone();
                    self.have_file = result
                        .map(|p| p.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    self.pending = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => self.pending = None,
            }
        }
        if self.pending.is_none() && self.wanted != self.have_url {
            if self.wanted.is_empty() {
                self.have_url.clear();
                self.have_file.clear();
            } else {
                let (tx, rx) = mpsc::channel();
                let reported = self.wanted.clone();
                thread::spawn(move || {
                    let _ = tx.send(fetch_art(&reported));
                });
                self.pending = Some((self.wanted.clone(), rx));
            }
        }
        if self.wanted == self.have_url {
            self.have_file.clone()
        } else {
            String::new()
        }
    }
}

/// A source of snapshots. The player polls FIFOs. The remote will poll UDP.
pub trait Source {
    fn poll(&mut self) -> Input;
}

/// Placeholder source used when no pipe is open.
#[derive(Debug, Default)]
pub struct IdleSource;

impl Source for IdleSource {
    fn poll(&mut self) -> Input {
        Input::default()
    }
}

/// What a look at the hops gives: the hops since the last look merged as
/// one, with the stream's rate and the frames elapsed, and whether the
/// stream is quiet.
pub struct Taken {
    pub hop: Option<(tap::Frame, u32, u64)>,
    pub quiet: bool,
    /// Every hop since the last take as the tap timed it, its moment on
    /// the monotonic clock and its loudness (the channels' RMS as one),
    /// for the movie's calibration; empty off the player's own ring.
    pub heard: Vec<(u64, f32)>,
}

/// Where the hops come from: the tap's ring on the player, the wire on a
/// remote display.
pub trait Hops {
    fn take(&mut self) -> Taken;
    /// Datagrams received and refused, for a source that counts them.
    fn stats(&self) -> (u64, u64) {
        (0, 0)
    }
    /// Probe datagrams that arrived, for a source on a wire; none elsewhere.
    fn probes(&self) -> u64 {
        0
    }
}

/// The tap's ring under `/dev/shm`, looked for again when it goes.
#[cfg(unix)]
#[derive(Default)]
pub struct RingHops {
    ring: Option<tap::Reader>,
    ring_looked_at: Option<Moment>,
    last_seq: u64,
    last_frames: u64,
}

#[cfg(unix)]
impl RingHops {
    /// The live ring, looked for at most once a second while there is none.
    fn ring(&mut self) -> Option<&tap::Reader> {
        if self.ring.as_ref().is_some_and(|r| r.is_live()) {
            return self.ring.as_ref();
        }
        let due = self
            .ring_looked_at
            .is_none_or(|at| at.elapsed() >= Duration::from_secs(1));
        if due {
            self.ring_looked_at = Some(Moment::now());
            self.ring = tap::Reader::open_live(Path::new(tap::ring::DIR));
            self.last_seq = 0;
            self.last_frames = 0;
        }
        self.ring.as_ref().filter(|r| r.is_live())
    }
}

#[cfg(unix)]
impl Hops for RingHops {
    fn take(&mut self) -> Taken {
        let mut hop: Option<(tap::Frame, u32, u64)> = None;
        let mut quiet = true;
        let last_seq = self.last_seq;
        let last_frames = self.last_frames;
        let mut heard = Vec::new();
        if let Some(reader) = self.ring() {
            let info = reader.info();
            let stale = tap::ring::now_ns().saturating_sub(info.written_ns) > RING_QUIET_NS;
            if !stale {
                quiet = false;
                if info.seq != last_seq {
                    // Every hop since the last look, so no peak between two
                    // frames of the display is missed.
                    let first = if last_seq == 0
                        || info.seq.saturating_sub(last_seq) >= info.slots as u64
                    {
                        info.seq
                    } else {
                        last_seq + 1
                    };
                    let mut heard_now = Vec::new();
                    let merged = merge_hops(
                        (first..=info.seq)
                            .filter_map(|seq| reader.slot(seq))
                            .inspect(|f| {
                                let n = info.channels.clamp(1, tap::MAX_CHANNELS as u32) as usize;
                                let rms = (f.rms[..n].iter().map(|v| v * v).sum::<f32>()
                                    / n as f32)
                                    .sqrt();
                                heard_now.push((f.time_ns, rms));
                            }),
                    );
                    if let Some(frame) = merged {
                        let elapsed = frame.frames.saturating_sub(last_frames).max(1);
                        hop = Some((frame, info.rate.max(1), elapsed));
                        heard = heard_now;
                    }
                }
            }
        }
        if let Some((frame, _, _)) = hop.as_ref() {
            self.last_seq = frame.seq;
            self.last_frames = frame.frames;
        }
        Taken { hop, quiet, heard }
    }
}

/// The tap's hops and the player's state: what the display shows.
/// A configuration change as the player's channel announced it: the
/// configuration's version, the theme on show and the meter set, and
/// whether the version moved only because the one meter set was stepped by
/// hand to that meter (nothing else changed, and a display that shows the
/// player's meter need not start again for it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigSeen {
    pub version: String,
    pub theme: String,
    pub meter: String,
    pub stepped: bool,
}

pub struct TapSource {
    /// The hops: the ring on the player, the wire on a remote.
    hops: Box<dyn Hops>,
    /// The configuration change the channel last announced, until taken.
    config_seen: Option<ConfigSeen>,
    /// The language of the face's dates: the player's as its last config
    /// line said, unless this host set one of its own.
    language: String,
    /// A language this host chose for itself (a remote's setting), which
    /// the player's config line then does not move.
    language_set: Option<String>,
    /// Play here: served, as the config line says; on and at what gain,
    /// as the host's own line says.
    play_here: lead::PlayHere,
    /// The host's word that it has no link to its player: a remote says it
    /// with `set_away`, a page with a line of its own. While it stands
    /// nothing plays as far as this source says, whatever was last heard.
    away: bool,
    showing_seen: Option<(String, String)>,
    show_asked: Option<String>,
    /// The plugin's answer to a probe request, until taken.
    probed_seen: Option<(u32, String)>,
    /// The player's word on the panel since the last take.
    screen_asked: Option<ScreenRequest>,
    /// Where the player wants a picture of the screen written, until taken.
    grab_asked: Option<String>,
    weather_held: Option<lead::Weather>,
    /// Whether the player has said its word on the forecast in this
    /// session, a reading or that there is none: a reading a host began
    /// the session with ([`TapSource::with_weather`]) is not that word.
    weather_heard: bool,
    /// Whether the log has said that the reading held is over.
    weather_over_said: bool,
    /// Where the forecast's place is, as the player's last word on the
    /// forecast said; none where it named no place.
    weather_place: Option<lead::ForecastPlace>,
    /// The player's word on the movie, as its last line said.
    movie_held: Option<lead::MovieLine>,
    /// The player's word on the picture for when nothing plays, as its last
    /// line said; none once a line named no picture.
    picture_held: Option<lead::PictureLine>,
    /// The player's last word on a track among its favourites: the track's
    /// location and whether it is one. The snapshot says it of the playing
    /// track alone.
    favourite_held: Option<(String, bool)>,
    /// The player's word on power: whether the board can go to standby.
    standby_held: bool,
    /// The player's last answer to this display's `themes` ask, as the
    /// snapshot hands it on with the previews that have landed.
    themes_held: Option<std::sync::Arc<lead::Themes>>,
    /// The previews of the themes, in the rows' cache with the covers.
    themes_art: DiscArt,
    /// The player's last answer to this display's browse, as the snapshot
    /// hands it on, its covers filled in as they land.
    browse_held: Option<std::sync::Arc<lead::Browse>>,
    /// The covers of the browsed items: fetched one at a time in the
    /// background as a changer's discs are, kept by their location.
    browse_art: DiscArt,
    /// The covers of the queue's entries around the playing track, fetched
    /// the same way, and the files as last handed on.
    queue_art: DiscArt,
    queue_art_held: std::sync::Arc<Vec<String>>,
    /// The meter's fall, as the old scope shaped it, on the pipe scale.
    decay: tap::legacy::Meter,
    /// The theme's bars from the bank, on the old logarithmic mapping.
    bins_mapper: tap::legacy::Regroup,
    spectrum_max: u32,
    spectrum_bins: usize,
    spectrum_held: Vec<f32>,
    /// For a tap of the previous kind still running: its raw spectrum
    /// projected onto the default bank, one projector per rate and FFT.
    projector: Option<((u32, u32), bank::Projector)>,
    /// The bank and its hold as they last arrived, for the scene.
    bank_held: [Vec<f32>; 2],
    hold_held: [Vec<f32>; 2],
    scale_held: bank::Scale,
    onsets_held: u8,
    levels_held: Levels,
    metadata_held: lead::Metadata,
    metadata_at: Option<Moment>,
    /// How often the player is asked for now-playing text. `None` never asks.
    metadata_every: Option<Duration>,
    /// Position the player reported at `metadata_at`, in seconds.
    seek_polled: f32,
    art: ArtFetcher,
    /// Icon directories from the skin, for resolving the type icon.
    skin_icons: String,
    plugin_icons: String,
    /// Last resolved (key, icon path), so the directories are read once per key.
    icon_cache: (String, String),
    /// Whether the skin shows the next track, which costs a queue read per refresh.
    wants_next: bool,
    conditioner: Conditioner,
    /// The skin's folder layers' file lists, and the files found for the
    /// current track folder, resolved once per folder.
    folder_layers: Vec<Vec<String>>,
    /// The theme's own folder, where a layer's stand-in picture may lie.
    folder_theme_dir: String,
    folder_key: String,
    folder_files: Vec<String>,
    /// The fanart slideshow, run only when the skin has a slot.
    fanart: Option<Slideshow>,
    /// The show while the meter on show has no place for it, kept so the
    /// next meter that has one takes it up where it was.
    fanart_rested: Option<Slideshow>,
    /// When the slideshow was last given the player's artist and track
    /// between states, so its interval runs while nothing else changes.
    fanart_checked_at: Option<Moment>,
    /// The record's album file name to look for in the track folder, and the file found.
    vinyl_album_file: String,
    vinyl_key: String,
    vinyl_file: String,
    /// On a remote: the track folder's pictures, fetched from the manager.
    remote_layers: RemoteFolder,
    remote_reels: RemoteFolder,
    remote_vinyl: RemoteFolder,
    /// The reels' album file names and the files found.
    reel_album_files: (String, String),
    reel_key: String,
    reel_files: (String, String),
    /// Queue mode: the queue's track lengths, read every ten seconds.
    queue_mode: bool,
    /// When the player was last to be asked for its queue for the queue's
    /// progress: every ten seconds while the plugin has pushed none.
    queue_read_at: Option<Moment>,
    /// The queue as the plugin pushed it; none until it does, and then the
    /// player is not asked for it.
    queue_held: Option<Vec<QueueItem>>,
    /// The queue as the player itself last said it, where the skin shows
    /// of the queue and the plugin has pushed none.
    queue_asked: Option<Vec<AskedTrack>>,
    /// The player's queue is to be asked for: a state arrived, the skin
    /// changed, or the ten seconds are over.
    queue_due: bool,
    /// What the player is asked itself while the plugin's channel is gone,
    /// beside the drawing loop: what plays, and its queue.
    state_ask: Beside<NowPlaying>,
    queue_ask: Beside<Vec<AskedTrack>>,
    /// Whether the player was asked what plays before: the first answer
    /// of a run is waited for, briefly.
    asked_before: bool,
    /// How the player is asked: its own HTTP interface, or a test's
    /// stand-in for a player slow to answer.
    ask_state: fn() -> NowPlaying,
    ask_queue: fn() -> Vec<AskedTrack>,
    /// The queue as a face lists it, made again when a queue line comes,
    /// and the playing track's place in it as last derived.
    queue_entries: std::sync::Arc<Vec<lead::QueueEntry>>,
    queue_position_held: Option<u32>,
    /// How many discs the meter's changer shows; 0 without a changer.
    changer_slots: u32,
    /// The discs' covers, fetched one at a time as the slots want them.
    disc_art: DiscArt,
    /// The player's own disc, for a track not in the queue: the track's
    /// key and the index given to it, one more at every new track.
    own_disc: (String, i64),
    /// The plugin's channel, when the player runs under it: the state
    /// arrives as it changes and the player is not asked.
    channel: Option<Channel>,
    channel_was_live: bool,
    /// Events a host handed over itself, read at the next poll before the
    /// channel's: a browser page's, whose state comes through the manager.
    pushed: Vec<Event>,
    /// Infinity playback, which only the channel reports.
    infinity_held: bool,
    /// The persist period the plugin pushed as a line: mode, seconds and
    /// when it began (epoch ms), for a source that cannot read the file.
    persist_held: Option<(String, u32, u64)>,
    /// A calibration the plugin asked for, the number of targets, until
    /// the display takes it.
    calibrate_asked: Option<u32>,
    /// The last state, and whether the skin's needs are to be derived from
    /// it again.
    playing_held: NowPlaying,
    rederive: bool,
}

#[cfg(unix)]
use tap::ring::merge_hops;

/// The meter falls no faster than this from full scale, as the old scope had it.
const METER_DECAY_MS: u32 = 500;
/// The old scope's smoothing of the spectrum bins.
const SPECTRUM_SMOOTHING: u32 = 60;
/// A ring not written for this long is silence: the player has stopped.
#[cfg(unix)]
const RING_QUIET_NS: u64 = 500_000_000;

impl TapSource {
    /// Read the tap's ring. Without a live ring the levels sit at zero and
    /// the ring is looked for again once a second. Now-playing text is
    /// asked of the player once a second, not once a frame.
    pub fn installed() -> Self {
        let source = Self::new(DEFAULT_SPECTRUM_BINS, DEFAULT_METER_MAX);
        #[cfg(unix)]
        let source = source.with_hops(Box::new(RingHops::default()));
        source
    }

    /// Take the hops from elsewhere: a remote display's wire.
    /// Whether this host plays the player's sound itself, as a remote with
    /// an audio output does (Play here on the face then offers it when the
    /// player serves the sound); a page in a browser says so for itself.
    pub fn with_sound_here(mut self, here: bool) -> Self {
        self.play_here.here = here;
        self
    }

    /// A language of this host's own for the face's dates (a remote's
    /// setting, by its code); empty leaves the player's, as its config
    /// line says it.
    pub fn with_language(mut self, code: &str) -> Self {
        let code = code.trim();
        if code.is_empty() {
            self.language_set = None;
        } else {
            self.language = code.to_string();
            self.language_set = Some(code.to_string());
        }
        self
    }

    /// The language of the face's dates in force: this host's own where
    /// it set one, else the player's.
    pub fn language(&self) -> &str {
        &self.language
    }

    /// A reading the host kept of its player from an earlier session, for
    /// a session begun while the player cannot be reached: handed to a
    /// face while it holds by this display's clock, as one the player
    /// said, and let go of at its end the same way. It is not the
    /// player's word of this session ([`TapSource::weather_word`]), and
    /// the player's first word on the forecast stands in its place.
    pub fn with_weather(mut self, reading: lead::Weather) -> Self {
        self.weather_held = Some(reading);
        self.weather_over_said = false;
        self
    }

    /// The reading held, the player's of this session or one the host
    /// began the session with, whether or not it still holds; none where
    /// none is held.
    pub fn weather_held(&self) -> Option<&lead::Weather> {
        self.weather_held.as_ref()
    }

    /// The player's word on the forecast in this session, for a host that
    /// keeps it for a start while the player cannot be reached: nothing
    /// until the player has said one, then its last, a reading or that
    /// there is none.
    pub fn weather_word(&self) -> Option<Option<&lead::Weather>> {
        self.weather_heard.then_some(self.weather_held.as_ref())
    }

    /// The player's word in this session on where the forecast's place
    /// is, for a host that asks for itself while the player cannot be
    /// reached: nothing until the player has said its word on the
    /// forecast, then the place its last word named, or that it named
    /// none (the forecast is off there, or the player is one before Glass
    /// 0.12.1).
    pub fn weather_place(&self) -> Option<Option<&lead::ForecastPlace>> {
        self.weather_heard.then_some(self.weather_place.as_ref())
    }

    /// A reading the host read itself while its player cannot be reached:
    /// handed to a face while it holds by this display's clock and let go
    /// of at its end, as one the player said. It stands in the place of
    /// the reading held until the player's next word on the forecast,
    /// which stands over it.
    pub fn own_weather(&mut self, reading: lead::Weather) {
        self.weather_held = Some(reading);
        self.weather_over_said = false;
    }

    pub fn with_hops(mut self, hops: Box<dyn Hops>) -> Self {
        self.hops = hops;
        self
    }

    /// Hear the player through this channel instead: a remote display's TCP one.
    pub fn with_channel(mut self, mut channel: Channel) -> Self {
        // The try for the player's link is under way beside this: it and
        // the first state are given the one wait.
        channel.await_state(FIRST_ANSWER);
        self.channel = Some(channel);
        self.channel_was_live = false;
        self
    }

    /// Send the player a command through the channel. False without one.
    pub fn command(&mut self, command: &Command) -> bool {
        self.channel.as_mut().is_some_and(|c| c.send(command))
    }

    /// An answer to the face's `themes` ask that this display makes itself,
    /// held as the player's would be: a remote that keeps a theme of its
    /// own says which one it shows, or answers from a folder of its own.
    pub fn answer_themes(&mut self, themes: lead::Themes) {
        self.themes_held = Some(std::sync::Arc::new(themes));
    }

    /// The configuration change the channel announced since the last call.
    pub fn take_config(&mut self) -> Option<ConfigSeen> {
        self.config_seen.take()
    }

    /// The meter the player's display announced since the last call: its
    /// theme folder and its name.
    pub fn take_showing(&mut self) -> Option<(String, String)> {
        self.showing_seen.take()
    }

    /// The meter the plugin asked this display to show since the last call.
    pub fn take_show(&mut self) -> Option<String> {
        self.show_asked.take()
    }

    /// Say which meter this display shows, and at what rate. False without a channel.
    pub fn report_showing(&mut self, theme: &str, meter: &str, rate: u32) -> bool {
        self.channel
            .as_mut()
            .is_some_and(|c| c.report_showing(theme, meter, rate))
    }

    /// The player's own display says what it does with the picture of the
    /// video file the player plays.
    pub fn report_movie(&mut self, value: &Value) -> bool {
        self.channel.as_mut().is_some_and(|c| c.report_movie(value))
    }

    /// Whether the channel to the player is up.
    pub fn channel_connected(&self) -> bool {
        self.channel.as_ref().is_some_and(Channel::connected)
    }

    /// What the hops counted: datagrams received and refused, on a wire.
    pub fn hop_stats(&self) -> (u64, u64) {
        self.hops.stats()
    }

    /// Probe datagrams that reached the hops, on a wire.
    pub fn hop_probes(&self) -> u64 {
        self.hops.probes()
    }

    /// Ask the player to probe this remote's frames port. False without a channel.
    pub fn ask_probe(&mut self) -> bool {
        self.channel.as_mut().is_some_and(Channel::ask_probe)
    }

    /// The plugin's answer to the probe request since the last call: how
    /// many datagrams it sent, and where to.
    pub fn take_probed(&mut self) -> Option<(u32, String)> {
        self.probed_seen.take()
    }

    /// The player's word on the panel since the last take.
    pub fn take_screen(&mut self) -> Option<ScreenRequest> {
        self.screen_asked.take()
    }

    /// The path the player wants a picture of the screen at, once.
    pub fn take_grab(&mut self) -> Option<String> {
        self.grab_asked.take()
    }

    /// Tell the player the panel's state, as the display switches it.
    pub fn report_screen(
        &mut self,
        on: bool,
        by: &str,
        brightness: Option<(u32, u32)>,
        ours: bool,
    ) -> bool {
        self.channel
            .as_mut()
            .is_some_and(|c| c.report_screen(on, by, brightness, ours))
    }
    pub fn new(spectrum_bins: usize, meter_max: f32) -> Self {
        let bins = spectrum_bins.max(1);
        // The plugin's channel, when it serves one: the first state is
        // waited for briefly so the first frame is not painted from nothing.
        let mut channel = Channel::at(channel_path());
        if channel.connected() {
            channel.await_state(Duration::from_millis(300));
        }
        Self {
            hops: Box::new(IdleHops),
            config_seen: None,
            language: String::new(),
            language_set: None,
            // A page in a browser plays the sound itself; a remote says so
            // with `with_sound_here`; the player's own screen never does.
            play_here: lead::PlayHere {
                here: cfg!(target_arch = "wasm32"),
                ..Default::default()
            },
            away: false,
            showing_seen: None,
            show_asked: None,
            probed_seen: None,
            screen_asked: None,
            grab_asked: None,
            weather_held: None,
            weather_heard: false,
            weather_over_said: false,
            weather_place: None,
            movie_held: None,
            picture_held: None,
            favourite_held: None,
            standby_held: false,
            browse_held: None,
            browse_art: DiscArt::rows(),
            themes_held: None,
            themes_art: DiscArt::rows(),
            queue_art: DiscArt::rows(),
            queue_art_held: Default::default(),
            decay: tap::legacy::Meter::new(METER_DECAY_MS, meter_max.max(1.0) as u32),
            bins_mapper: tap::legacy::Regroup::new(
                bins,
                lead::DEFAULT_SPECTRUM_MAX as u32,
                true,
                true,
                SPECTRUM_SMOOTHING,
            ),
            spectrum_max: lead::DEFAULT_SPECTRUM_MAX as u32,
            spectrum_bins: bins,
            spectrum_held: Vec::new(),
            projector: None,
            bank_held: [Vec::new(), Vec::new()],
            hold_held: [Vec::new(), Vec::new()],
            scale_held: bank::Scale::default(),
            onsets_held: 0,
            levels_held: Levels::default(),
            metadata_held: lead::Metadata::default(),
            metadata_at: None,
            metadata_every: Some(Duration::from_secs(1)),
            seek_polled: 0.0,
            art: ArtFetcher::default(),
            skin_icons: String::new(),
            plugin_icons: String::new(),
            icon_cache: (String::new(), String::new()),
            wants_next: false,
            folder_layers: Vec::new(),
            folder_theme_dir: String::new(),
            folder_key: String::new(),
            folder_files: Vec::new(),
            fanart: None,
            fanart_rested: None,
            fanart_checked_at: None,
            vinyl_album_file: String::new(),
            vinyl_key: String::new(),
            vinyl_file: String::new(),
            remote_layers: RemoteFolder::default(),
            remote_reels: RemoteFolder::default(),
            remote_vinyl: RemoteFolder::default(),
            reel_album_files: (String::new(), String::new()),
            reel_key: String::new(),
            reel_files: (String::new(), String::new()),
            queue_mode: false,
            queue_read_at: None,
            queue_held: None,
            queue_asked: None,
            queue_due: false,
            state_ask: Beside::new(),
            queue_ask: Beside::new(),
            asked_before: false,
            ask_state: now_playing,
            ask_queue: player_queue,
            queue_entries: Default::default(),
            queue_position_held: None,
            changer_slots: 0,
            disc_art: DiscArt::default(),
            own_disc: (String::new(), -1),
            channel: Some(channel),
            channel_was_live: false,
            pushed: Vec::new(),
            infinity_held: false,
            persist_held: None,
            calibrate_asked: None,
            playing_held: NowPlaying::default(),
            rederive: false,
            conditioner: Conditioner::new(DataSourceSpec {
                max_ui: meter_max,
                max_pipe: meter_max,
                ..DataSourceSpec::default()
            }),
        }
    }

    /// A source with no player behind it: nothing measured, nothing heard
    /// and nothing asked, for a remote display that shows from what it
    /// kept while its player cannot be reached. Nothing plays as far as it
    /// knows, and it says that its player is away from its first poll.
    pub fn away() -> Self {
        let mut source = Self::new(DEFAULT_SPECTRUM_BINS, DEFAULT_METER_MAX).without_player();
        source.away = true;
        source
    }

    /// The host's word on its link to the player, said as often as it
    /// likes: without one (`away`) every poll says that nothing plays,
    /// whatever was last heard of the player, and carries the word to a
    /// face ([`lead::Input::away`]). What the player says once the link is
    /// back is taken as ever. A page in a browser says the same with a line
    /// of its own (`{"kind":"away","away":true}`).
    pub fn set_away(&mut self, away: bool) {
        self.away = away;
    }

    /// Never ask the player for now-playing text, nor listen for it. For
    /// tests and recordings on a host without Volumio, and for a host that
    /// hands the plugin's events over itself with `push_event`.
    pub fn without_player(mut self) -> Self {
        self.metadata_every = None;
        self.channel = None;
        self
    }

    /// An event of the plugin's, as the channel would have carried it,
    /// handed over by a host that reads the plugin itself; taken at the
    /// next poll.
    pub fn push_event(&mut self, event: Event) {
        self.pushed.push(event);
    }

    /// A calibration the plugin asked for since the last take: how many
    /// targets to show.
    pub fn take_calibrate_request(&mut self) -> Option<u32> {
        self.calibrate_asked.take()
    }

    /// Derive again from the state held at the next poll: for a host that
    /// has just put a wanted file, or said one is missing.
    pub fn refresh(&mut self) {
        self.rederive = true;
    }

    /// What the skin needs from the player beyond the state: icon
    /// directories, and the queue when a next line or the ticker shows it.
    pub fn with_skin(mut self, skin: &SkinDesc) -> Self {
        self.set_skin(skin);
        self
    }

    /// The folder layer files for a track: for each layer, the first of its
    /// candidates the track's folder has; where it has none, the first of
    /// them the theme brings in its own folder, which stands in (a back
    /// cover for the albums that have none); else empty. While a remote's
    /// look at the track's folder is under way, nothing stands in yet.
    fn folder_files_for(&mut self, uri: &str) -> Vec<String> {
        match self.track_folder_files(uri) {
            Some(files) => theme_stand_ins(&self.folder_theme_dir, &self.folder_layers, files),
            None => vec![String::new(); self.folder_layers.len()],
        }
    }

    /// The track's own folder's part of that, looked up once per track
    /// folder; `None` while a remote's look is under way.
    fn track_folder_files(&mut self, uri: &str) -> Option<Vec<String>> {
        if self.folder_layers.is_empty() {
            return Some(Vec::new());
        }
        if let Some(manager) = manager_url() {
            if folder_candidates(uri, &["x.png".to_string()]).is_empty() {
                return Some(vec![String::new(); self.folder_layers.len()]);
            }
            let groups: Vec<Vec<String>> = self.folder_layers.clone();
            return self.remote_layers.want(uri, &groups, &manager);
        }
        let key = uri.rfind('/').map(|i| &uri[..i]).unwrap_or(uri).to_string();
        if key != self.folder_key || self.folder_files.len() != self.folder_layers.len() {
            self.folder_key = key;
            self.folder_files = self
                .folder_layers
                .iter()
                .map(|files| {
                    folder_candidates(uri, files)
                        .into_iter()
                        .find(|candidate| Path::new(candidate).is_file())
                        .unwrap_or_default()
                })
                .collect();
        }
        Some(self.folder_files.clone())
    }

    /// The reel pictures for a track, as for the record.
    fn reel_files_for(&mut self, uri: &str) -> (String, String) {
        if self.reel_album_files.0.is_empty() && self.reel_album_files.1.is_empty() {
            return (String::new(), String::new());
        }
        if let Some(manager) = manager_url() {
            if folder_candidates(uri, &["x.png".to_string()]).is_empty() {
                return (String::new(), String::new());
            }
            let groups = vec![
                vec![self.reel_album_files.0.clone()],
                vec![self.reel_album_files.1.clone()],
            ];
            let files = self
                .remote_reels
                .want(uri, &groups, &manager)
                .unwrap_or_default();
            return (
                files.first().cloned().unwrap_or_default(),
                files.get(1).cloned().unwrap_or_default(),
            );
        }
        let key = uri.rfind('/').map(|i| &uri[..i]).unwrap_or(uri).to_string();
        if key != self.reel_key {
            self.reel_key = key;
            let find = |name: &String| -> String {
                if name.is_empty() {
                    return String::new();
                }
                folder_candidates(uri, std::slice::from_ref(name))
                    .into_iter()
                    .find(|candidate| Path::new(candidate).is_file())
                    .unwrap_or_default()
            };
            self.reel_files = (
                find(&self.reel_album_files.0),
                find(&self.reel_album_files.1),
            );
        }
        self.reel_files.clone()
    }

    /// The track after `position`: from the queue the plugin pushed, or
    /// asked of the player while none has been pushed.
    /// The discs a changer shows around the playing track: a new play
    /// (position 0) starts in the first slot with the next tracks after it;
    /// otherwise the slot before holds the track before, as prev, play,
    /// next; the window never runs past the queue's end while the queue
    /// fills it. Each disc's cover is fetched as the slots want it.
    /// The queue's window of discs about `position`; the disc there is the
    /// playing one only while the player is engaged with it (play or pause),
    /// so a stopped player's head parks.
    /// Where in the queue the track the player names stands: at the
    /// position the player gives when the item there is that track; else
    /// where its location is found; else where its title and artist are;
    /// else at the position given, if any. None when the track is not in
    /// the queue: a Connect or UPnP source playing a list of its own, a
    /// radio, a player with no queue.
    fn playing_index(playing: &NowPlaying, items: &[QueueItem]) -> Option<usize> {
        if items.is_empty() {
            return None;
        }
        let given = playing
            .has_position
            .then(|| playing.position.max(0) as usize)
            .filter(|p| *p < items.len());
        let same_track = |item: &QueueItem| {
            (!playing.uri.is_empty() && item.uri == playing.uri)
                || (!playing.title.is_empty()
                    && item.title == playing.title
                    && item.artist == playing.artist)
        };
        if let Some(p) = given {
            if same_track(&items[p]) {
                return Some(p);
            }
        }
        if !playing.uri.is_empty() {
            if let Some(i) = items.iter().position(|item| item.uri == playing.uri) {
                return Some(i);
            }
        }
        if !playing.title.is_empty() {
            if let Some(i) = items
                .iter()
                .position(|item| item.title == playing.title && item.artist == playing.artist)
            {
                return Some(i);
            }
        }
        given
    }

    /// The changer's discs: the queue's window about the track the player
    /// names, as the tonearm takes that track from the state and not from
    /// a position; or, when the track is not in the queue, the player's own
    /// disc alone, with an index of its own that moves on with every new
    /// track, so the row moves on as it does for a queue.
    /// The queue's covers as the snapshot hands them on: the file of each
    /// entry's cover by place, fetched around the playing track (a few
    /// before it, more after), empty elsewhere; the same list between
    /// frames until a cover lands.
    fn queue_art_dressed(&mut self) -> std::sync::Arc<Vec<String>> {
        let entries = &self.queue_entries;
        if entries.is_empty() {
            if !self.queue_art_held.is_empty() {
                self.queue_art_held = Default::default();
            }
            return self.queue_art_held.clone();
        }
        let at = self.queue_position_held.unwrap_or(0) as usize;
        let start = at.saturating_sub(QUEUE_ART_BEFORE).min(entries.len());
        let end = (start + QUEUE_ART_MOST).min(entries.len());
        let wanted: Vec<String> = entries[start..end]
            .iter()
            .map(|entry| entry.albumart.clone())
            .collect();
        let files = self.queue_art.files_for(&wanted);
        let mut dressed = vec![String::new(); entries.len()];
        for (slot, file) in dressed[start..end].iter_mut().zip(files) {
            *slot = file;
        }
        if *self.queue_art_held != dressed {
            self.queue_art_held = std::sync::Arc::new(dressed);
        }
        self.queue_art_held.clone()
    }

    /// The browse answer as the snapshot hands it on: the covers of its
    /// first items filled in as they land, fetched one at a time in the
    /// background as a changer's discs are (on a page, brought by the
    /// host), the answer made again only when a cover has landed since.
    fn browse_dressed(&mut self) -> Option<std::sync::Arc<lead::Browse>> {
        let held = self.browse_held.clone()?;
        let wanted: Vec<String> = held
            .items
            .iter()
            .take(BROWSE_ART_MOST)
            .map(|item| item.art.clone())
            .collect();
        let files = self.browse_art.files_for(&wanted);
        let same = held
            .items
            .iter()
            .zip(files.iter())
            .all(|(item, file)| &item.art_file == file);
        if same {
            return Some(held);
        }
        let mut dressed = (*held).clone();
        for (item, file) in dressed.items.iter_mut().zip(files) {
            item.art_file = file;
        }
        let dressed = std::sync::Arc::new(dressed);
        self.browse_held = Some(dressed.clone());
        Some(dressed)
    }

    /// The themes answered, their previews fetched into the rows' cache as
    /// a browsed list's covers are, the first of the page before the rest.
    fn themes_dressed(&mut self) -> Option<std::sync::Arc<lead::Themes>> {
        let held = self.themes_held.clone()?;
        let wanted: Vec<String> = held
            .items
            .iter()
            .take(THEMES_ART_MOST)
            .map(|item| item.art.clone())
            .collect();
        let files = self.themes_art.files_for(&wanted);
        // An item that names no address keeps the file it came with: a
        // preview this display made itself has nothing to be fetched.
        let files: Vec<String> = held
            .items
            .iter()
            .zip(files)
            .map(|(item, file)| {
                if item.art.is_empty() {
                    item.art_file.clone()
                } else {
                    file
                }
            })
            .collect();
        let same = held
            .items
            .iter()
            .zip(files.iter())
            .all(|(item, file)| &item.art_file == file);
        if same {
            return Some(held);
        }
        let mut dressed = (*held).clone();
        for (item, file) in dressed.items.iter_mut().zip(files) {
            item.art_file = file;
        }
        let dressed = std::sync::Arc::new(dressed);
        self.themes_held = Some(dressed.clone());
        Some(dressed)
    }

    fn discs_for(&mut self, playing: &NowPlaying, engaged: bool) -> Vec<lead::Disc> {
        let slots = self.changer_slots as usize;
        if slots == 0 {
            return Vec::new();
        }
        let items = self.queue_held.clone().unwrap_or_default();
        let Some(position) = Self::playing_index(playing, &items) else {
            if playing.title.is_empty() && playing.uri.is_empty() {
                return Vec::new();
            }
            let key = format!(
                "{}\0{}\0{}\0{}",
                playing.uri, playing.title, playing.artist, playing.album
            );
            if self.own_disc.0 != key {
                self.own_disc = (key, self.own_disc.1 + 1);
            }
            let files = self
                .disc_art
                .files_for(std::slice::from_ref(&playing.albumart));
            return vec![lead::Disc {
                index: self.own_disc.1,
                playing: engaged,
                title: playing.title.clone(),
                artist: playing.artist.clone(),
                album: playing.album.clone(),
                duration: playing.duration,
                uri: playing.uri.clone(),
                albumart: playing.albumart.clone(),
                art_file: files.into_iter().next().unwrap_or_default(),
            }];
        };
        let range = disc_window(items.len(), slots, position);
        let window: Vec<(usize, QueueItem)> = items
            .iter()
            .enumerate()
            .skip(range.start)
            .take(range.len())
            .map(|(i, item)| (i, item.clone()))
            .collect();
        let wanted: Vec<String> = window
            .iter()
            .map(|(_, item)| item.albumart.clone())
            .collect();
        let files = self.disc_art.files_for(&wanted);
        window
            .into_iter()
            .zip(files)
            .map(|((index, item), art_file)| lead::Disc {
                index: index as i64,
                playing: engaged && index == position,
                title: item.title,
                artist: item.artist,
                album: item.album,
                duration: item.duration,
                uri: item.uri,
                albumart: item.albumart,
                art_file,
            })
            .collect()
    }

    fn next_in_queue(&self, position: i64) -> (String, String, String) {
        let next = usize::try_from(position + 1).ok();
        match (self.queue_held.as_ref(), self.queue_asked.as_ref()) {
            (Some(items), _) => next
                .and_then(|i| items.get(i))
                .map(|item| (item.title.clone(), item.artist.clone(), item.album.clone()))
                .unwrap_or_default(),
            // What the player itself last said, asked beside this loop.
            (None, Some(tracks)) => next
                .and_then(|i| tracks.get(i))
                .map(|track| {
                    (
                        track.title.clone(),
                        track.artist.clone(),
                        track.album.clone(),
                    )
                })
                .unwrap_or_default(),
            (None, None) => Default::default(),
        }
    }

    /// In queue mode, the seconds of queue before `position` and the whole
    /// queue's length, from the queue the plugin pushed, or from the
    /// player's queue as it last said it while none has been pushed.
    fn queue_progress_for(&self, position: i64) -> (f32, f32) {
        if !self.queue_mode {
            return (0.0, 0.0);
        }
        let lengths: Vec<f32> = match (self.queue_held.as_ref(), self.queue_asked.as_ref()) {
            (Some(items), _) => items.iter().map(|item| item.duration).collect(),
            (None, Some(tracks)) => tracks.iter().map(|track| track.duration).collect(),
            (None, None) => Vec::new(),
        };
        let total: f32 = lengths.iter().sum();
        if lengths.is_empty() || total <= 0.0 {
            return (0.0, 0.0);
        }
        let before: f32 = lengths.iter().take(position.max(0) as usize).sum();
        (before, total)
    }

    /// The record picture for a track: the album file named by the skin when
    /// the track's folder has it, else empty for the theme's own.
    fn vinyl_file_for(&mut self, uri: &str) -> String {
        if self.vinyl_album_file.is_empty() {
            return String::new();
        }
        if let Some(manager) = manager_url() {
            if folder_candidates(uri, &["x.png".to_string()]).is_empty() {
                return String::new();
            }
            let groups = vec![vec![self.vinyl_album_file.clone()]];
            return self
                .remote_vinyl
                .want(uri, &groups, &manager)
                .and_then(|files| files.first().cloned())
                .unwrap_or_default();
        }
        let key = uri.rfind('/').map(|i| &uri[..i]).unwrap_or(uri).to_string();
        if key != self.vinyl_key {
            self.vinyl_key = key;
            self.vinyl_file = folder_candidates(uri, std::slice::from_ref(&self.vinyl_album_file))
                .into_iter()
                .find(|candidate| Path::new(candidate).is_file())
                .unwrap_or_default();
        }
        self.vinyl_file.clone()
    }

    /// Follow another skin: its icon folders, whether it wants the next
    /// track, and its level conditioning. The type icon is resolved afresh.
    pub fn set_skin(&mut self, skin: &SkinDesc) {
        self.skin_icons = skin.skin_icons.clone();
        self.plugin_icons = skin.plugin_icons.clone();
        self.wants_next = skin.next_title.is_some()
            || skin.next_artist.is_some()
            || skin.next_album.is_some()
            || skin.ticker.as_ref().is_some_and(|t| t.append_next);
        self.changer_slots = skin.changer.as_ref().map_or(0, |c| c.slots);
        self.conditioner = Conditioner::new(skin.data_source.clone());
        self.icon_cache = (String::new(), String::new());
        self.rederive = true;
        self.folder_layers = skin.folder_layers.iter().map(|l| l.files.clone()).collect();
        self.folder_theme_dir = skin.theme_dir.clone();
        self.folder_key = String::new();
        self.folder_files = Vec::new();
        self.vinyl_album_file = skin
            .vinyl
            .as_ref()
            .map(|v| v.album_file.clone())
            .unwrap_or_default();
        self.vinyl_key = String::new();
        self.vinyl_file = String::new();
        self.reel_album_files = (
            skin.reels
                .as_ref()
                .and_then(|r| r.left.as_ref())
                .map(|r| r.album_file.clone())
                .unwrap_or_default(),
            skin.reels
                .as_ref()
                .and_then(|r| r.right.as_ref())
                .map(|r| r.album_file.clone())
                .unwrap_or_default(),
        );
        self.reel_key = String::new();
        self.reel_files = (String::new(), String::new());
        self.queue_mode = skin.rotation.queue_mode;
        // What this skin shows of the queue is asked for anew; what the
        // player last said stands until its answer.
        self.queue_read_at = None;
        self.queue_due = true;
        // The slideshow asks the player on a thread of its own, or the
        // host where the host brings the pictures. It is the artist's, not
        // the meter's: a change of meter carries it on.
        let (fanart, rested) = fanart_carried(
            self.fanart.take(),
            self.fanart_rested.take(),
            skin.fanart.is_some(),
        );
        self.fanart = fanart;
        self.fanart_rested = rested;
        let spectrum_max = skin.spectrum_max.max(1.0) as u32;
        if let Some(bins) = skin
            .spectra
            .iter()
            .filter(|s| s.look.is_none())
            .map(|s| s.bins.max(1))
            .max()
        {
            if bins != self.spectrum_bins || spectrum_max != self.spectrum_max {
                self.spectrum_bins = bins;
                self.spectrum_max = spectrum_max;
                self.bins_mapper =
                    tap::legacy::Regroup::new(bins, spectrum_max, true, true, SPECTRUM_SMOOTHING);
                self.spectrum_held.clear();
            }
        }
    }
}

/// No hops at all: silence, for a source without a ring or a wire.
struct IdleHops;

impl Hops for IdleHops {
    fn take(&mut self) -> Taken {
        Taken {
            hop: None,
            quiet: true,
            heard: Vec::new(),
        }
    }
}

impl Source for TapSource {
    fn poll(&mut self) -> Input {
        // The latest hop, or silence when the stream is gone or has gone quiet.
        let Taken { hop, quiet, heard } = self.hops.take();
        if let Some((mut frame, rate, elapsed)) = hop {
            if frame.raw {
                let key = (rate, frame.window);
                if self.projector.as_ref().map(|(k, _)| *k) != Some(key) {
                    let fft = frame.window as usize;
                    self.projector = Some((
                        key,
                        bank::Projector::new(rate, fft, fft / 2, bank::Demand::default()),
                    ));
                }
                if let Some((_, projector)) = self.projector.as_mut() {
                    tap::legacy::project_raw(&mut frame, projector);
                }
            }
            let raw = [
                (frame.peak[0] * 32767.0) as i32,
                (frame.peak[1] * 32767.0) as i32,
            ];
            let (left, right) = self.decay.update(raw, elapsed, rate);
            self.levels_held = self.conditioner.condition(left, right);
            // The old scope measured the two channels' average; so do the bars.
            let mixed: Vec<f32> = frame.spectrum[0]
                .iter()
                .zip(frame.spectrum[1].iter())
                .map(|(l, r)| (l + r) / 2.0)
                .collect();
            self.spectrum_held = self
                .bins_mapper
                .update(&mixed, frame.scale, rate)
                .into_iter()
                .map(|v| v as f32)
                .collect();
            self.scale_held = frame.scale;
            self.onsets_held = frame.onsets;
            self.bank_held = frame.spectrum;
            self.hold_held = frame.hold;
        } else if quiet {
            let (left, right) = self.decay.update([0, 0], 1024, 48_000);
            self.levels_held = self.conditioner.condition(left, right);
            if self.spectrum_held.iter().any(|v| *v > 0.0) {
                let zeros = vec![0.0f32; self.bank_held[0].len().max(1)];
                self.spectrum_held = self
                    .bins_mapper
                    .update(&zeros, self.scale_held, 48_000)
                    .into_iter()
                    .map(|v| v as f32)
                    .collect();
            }
            for channel in self.bank_held.iter_mut() {
                channel.fill(0.0);
            }
            for channel in self.hold_held.iter_mut() {
                channel.fill(0.0);
            }
            self.onsets_held = 0;
        }

        // The player's state: pushed by the plugin's channel as it changes,
        // or asked of the player once a second while there is no channel.
        let mut arrived: Option<NowPlaying> = None;
        let mut events = std::mem::take(&mut self.pushed);
        if let Some(channel) = self.channel.as_mut() {
            events.extend(channel.pump());
        }
        for event in events {
            match event {
                Event::State(state) => arrived = Some(NowPlaying::from_value(&state)),
                Event::Infinity(on) => self.infinity_held = on,
                Event::Config {
                    version,
                    theme,
                    meter,
                    stepped,
                    language,
                    play_here,
                } => {
                    if !language.is_empty() && self.language_set.is_none() {
                        self.language = language;
                    }
                    self.play_here.served = play_here;
                    self.config_seen = Some(ConfigSeen {
                        version,
                        theme,
                        meter,
                        stepped,
                    });
                }
                Event::PlayHere { served, on, gain } => {
                    if let Some(served) = served {
                        self.play_here.served = served;
                    }
                    self.play_here.on = on;
                    self.play_here.gain = gain;
                }
                Event::Away { away } => self.away = away,
                Event::Showing { theme, meter } => self.showing_seen = Some((theme, meter)),
                Event::Show { meter } => self.show_asked = Some(meter),
                Event::Weather(weather, place) => {
                    self.weather_held = weather;
                    self.weather_place = place;
                    self.weather_heard = true;
                    self.weather_over_said = false;
                }
                Event::Movie(movie) => self.movie_held = Some(movie),
                Event::Picture(picture) => {
                    self.picture_held = (!picture.name.trim().is_empty()).then_some(picture)
                }
                Event::Queue(items) => {
                    self.queue_entries = std::sync::Arc::new(
                        items
                            .iter()
                            .map(|item| lead::QueueEntry {
                                title: item.title.clone(),
                                artist: item.artist.clone(),
                                album: item.album.clone(),
                                duration: item.duration,
                                uri: item.uri.clone(),
                                albumart: item.albumart.clone(),
                            })
                            .collect(),
                    );
                    self.queue_held = Some(items);
                    self.rederive = true;
                }
                Event::Persist {
                    mode,
                    seconds,
                    started_ms,
                } => {
                    self.persist_held = (!mode.is_empty()).then_some((mode, seconds, started_ms));
                }
                Event::Calibrate { points } => self.calibrate_asked = Some(points),
                Event::Probed { sent, to } => self.probed_seen = Some((sent, to)),
                Event::Screen(request) => self.screen_asked = Some(request),
                Event::Grab { path } => self.grab_asked = Some(path),
                Event::Favourite { uri, on } => {
                    self.favourite_held = Some((uri, on));
                    self.rederive = true;
                }
                Event::Browse(browse) => self.browse_held = Some(std::sync::Arc::new(*browse)),
                Event::Power { standby } => self.standby_held = standby,
                Event::Themes(themes) => self.themes_held = Some(std::sync::Arc::new(*themes)),
                Event::Hello { .. } => {}
            }
        }
        if let Some(channel) = self.channel.as_mut() {
            let live = channel.connected();
            if live != self.channel_was_live {
                self.channel_was_live = live;
                if live {
                    logline::say!(Verbose, "channel", "channel {}", channel.name());
                } else {
                    logline::say!(Verbose, "channel", "channel gone, asking the player");
                }
            }
        }
        // While the plugin's channel is gone the player is asked itself,
        // once a second, beside this loop: the answer is taken when it has
        // come, and the first of a run is waited for briefly so the first
        // frame is not painted from nothing. An answer still on its way
        // once the channel is back is of before it, and let go of.
        let mut first = false;
        match self.metadata_every {
            Some(every) if arrived.is_none() && !self.channel_was_live => {
                arrived = self.state_ask.take();
                let due = self.metadata_at.is_none_or(|at| at.elapsed() >= every);
                if arrived.is_none() && due && self.state_ask.begin(self.ask_state) {
                    // The brief wait is for a display with nothing to
                    // paint from yet. One that heard its player before,
                    // by the channel that has now gone, has: its first
                    // ask holds no frame.
                    first = !self.asked_before && self.metadata_at.is_none();
                    self.asked_before = true;
                    if first {
                        arrived = self.state_ask.take_within(FIRST_ANSWER);
                    }
                }
            }
            _ => self.state_ask.forget(),
        }
        if let Some(playing) = arrived {
            self.seek_polled = playing.seek;
            self.metadata_at = Some(Moment::now());
            self.playing_held = playing;
            self.rederive = true;
            // The line of the next track follows what plays.
            if self.wants_next {
                self.queue_due = true;
            }
        }
        // The player's queue, where the skin shows of it and the plugin has
        // pushed none: asked of the player beside this loop as well, with
        // every state for the next track's line and every ten seconds for
        // the queue's progress, and what it last said stands meanwhile.
        if self.metadata_every.is_some()
            && self.queue_held.is_none()
            && (self.wants_next || self.queue_mode)
        {
            if self.queue_mode
                && self
                    .queue_read_at
                    .is_none_or(|at| at.elapsed() >= Duration::from_secs(10))
            {
                self.queue_read_at = Some(Moment::now());
                self.queue_due = true;
            }
            let mut answer = self.queue_ask.take();
            if answer.is_none() && self.queue_due && self.queue_ask.begin(self.ask_queue) {
                self.queue_due = false;
                if first {
                    answer = self.queue_ask.take_within(FIRST_ANSWER);
                }
            }
            if let Some(tracks) = answer {
                self.queue_asked = Some(tracks);
                self.rederive = true;
            }
        } else {
            self.queue_ask.forget();
            self.queue_asked = None;
            self.queue_due = false;
        }
        // What the skin needs from the state is derived when a state arrives
        // and again when the skin changes.
        {
            // A disc's cover that landed meanwhile: derived again now, so the
            // slots fill at a start without waiting for the player's next state.
            if self.disc_art.landed() {
                self.rederive = true;
            }
            if self.rederive {
                self.rederive = false;
                let playing = self.playing_held.clone();
                // A cover is a track's: its place, its title, its artist and
                // its album say which, whatever address the cover comes by.
                self.art.want(
                    &playing.albumart,
                    &format!(
                        "{}\0{}\0{}\0{}",
                        playing.uri, playing.title, playing.artist, playing.album
                    ),
                );
                // The icon: the first found of the names the type is looked
                // for under, the signal level and mono among them.
                let names = lead::icon_candidates(&playing.track_type, playing.channels);
                let wanted = names.join(" ");
                if wanted != self.icon_cache.0 {
                    let icon = names
                        .iter()
                        .map(|name| resolve_icon(name, name, &self.skin_icons, &self.plugin_icons))
                        .find(|icon| !icon.is_empty())
                        .unwrap_or_default();
                    self.icon_cache = (wanted, icon);
                }
                if let Some(show) = self.fanart.as_mut() {
                    show.update(&playing.artist, &playing.uri);
                }
                let (next_title, next_artist, next_album) = if self.wants_next {
                    self.next_in_queue(playing.position)
                } else {
                    Default::default()
                };
                let engaged = matches!(playing.status.as_str(), "play" | "pause");
                self.queue_position_held = self
                    .queue_held
                    .as_ref()
                    .and_then(|items| Self::playing_index(&playing, items))
                    .map(|at| at as u32);
                let discs = self.discs_for(&playing, engaged);
                // The player's word on the favourites is the playing track's
                // when it names that track; another track's word is stale.
                let favourite = self
                    .favourite_held
                    .as_ref()
                    .is_some_and(|(uri, on)| *on && !uri.is_empty() && *uri == playing.uri);
                self.metadata_held = lead::Metadata {
                    title: playing.title,
                    artist: playing.artist,
                    album: playing.album,
                    samplerate: playing.samplerate,
                    bitdepth: playing.bitdepth,
                    status: playing.status,
                    duration: playing.duration,
                    seek: playing.seek,
                    albumart: playing.albumart,
                    art_file: String::new(),
                    track_type: playing.track_type,
                    bitrate: playing.bitrate,
                    type_icon: self.icon_cache.1.clone(),
                    next_title,
                    next_artist,
                    next_album,
                    persist_mode: String::new(),
                    persist_left: 0,
                    folder_files: self.folder_files_for(&playing.uri),
                    vinyl_file: self.vinyl_file_for(&playing.uri),
                    reel_files: self.reel_files_for(&playing.uri),
                    queue_before_s: self.queue_progress_for(playing.position).0,
                    queue_total_s: self.queue_progress_for(playing.position).1,
                    discs,
                    volatile: playing.volatile,
                    volume: playing.volume,
                    mute: playing.mute,
                    random: playing.random,
                    repeat: playing.repeat,
                    repeat_single: playing.repeat_single,
                    infinity: self.infinity_held,
                    favourite,
                    uri: playing.uri,
                    fanart_file: String::new(),
                    fanart_prev_file: String::new(),
                    fanart_transition: String::new(),
                    fanart_transition_ms: 0,
                    fanart_elapsed_ms: 0,
                };
            }
        }

        // The player reports its position with its state; while it plays,
        // the snapshot moves on from that report by the time since.
        let mut metadata = self.metadata_held.clone();
        metadata.infinity = self.infinity_held;
        if metadata.status == "play" {
            if let Some(at) = self.metadata_at {
                metadata.seek = self.seek_polled + at.elapsed().as_secs_f32();
            }
        }
        if self.metadata_every.is_some() || wants::host_pictures() {
            metadata.art_file = self.art.file();
        }
        if let Some((mode, seconds, started_ms)) = &self.persist_held {
            // The line the plugin pushed over the channel: the one truth a
            // remote has, which has no persist file of the player's; on the
            // player's own screen it says what the file says.
            metadata.persist_mode = mode.clone();
            metadata.persist_left =
                persist_left(*seconds, *started_ms, lead::epoch_nanos() / 1_000_000);
        } else if self.metadata_every.is_some() {
            let now_epoch_ms = lead::epoch_nanos() / 1_000_000;
            let (mode, left) = persist_state(PERSIST_FILE, now_epoch_ms);
            metadata.persist_mode = mode;
            metadata.persist_left = left;
        }
        if let Some(show) = self.fanart.as_mut() {
            if self
                .fanart_checked_at
                .is_none_or(|at| at.elapsed() >= Duration::from_secs(1))
            {
                self.fanart_checked_at = Some(Moment::now());
                show.update(&self.playing_held.artist, &self.playing_held.uri);
            }
            let (file, prev, mode, duration, elapsed) = show.snapshot();
            metadata.fanart_file = file;
            metadata.fanart_prev_file = prev;
            metadata.fanart_transition = mode;
            metadata.fanart_transition_ms = duration;
            metadata.fanart_elapsed_ms = elapsed;
        }

        // A reading that is over is not handed to a face: the plugin
        // clears one itself, and a display it can no longer tell (a
        // remote whose player went away, one that slept while the word
        // waited) lets go of it here, by its own clock. Said once in the
        // log, so a forecast that left a screen can be traced.
        let weather = self
            .weather_held
            .clone()
            .filter(|weather| weather.holds_at(wall_s()));
        if let (Some(held), None, false) = (&self.weather_held, &weather, self.weather_over_said) {
            self.weather_over_said = true;
            logline::say!(
                Info,
                "forecast",
                "the last reading is over (it held until {}, in seconds since 1970) and no newer one has come: no forecast is shown until one does",
                held.until
            );
        }

        // The host has no link to its player: nothing plays as far as this
        // display knows. What was last heard is a track of then, not of
        // now, and a face shows its own screen with a mark; what the
        // player says when the link is back is taken anew.
        if self.away {
            metadata = lead::Metadata::default();
        }

        Input {
            levels: self.levels_held,
            heard,
            language: self.language.clone(),
            play_here: self.play_here.clone(),
            // A remote's own word, said by the remote each frame.
            player_page: false,
            // The host's word, as it gave it to this source.
            away: self.away,
            bins: Bins {
                values: self.spectrum_held.clone(),
                bank: self.bank_held.clone(),
                hold: self.hold_held.clone(),
                scale: self.scale_held,
                onsets: self.onsets_held,
            },
            metadata,
            weather,
            movie: self.movie_held.clone(),
            picture: self.picture_held.clone(),
            queue: self.queue_entries.clone(),
            browse: self.browse_dressed(),
            queue_art: self.queue_art_dressed(),
            standby: self.standby_held,
            themes: self.themes_dressed(),
            queue_position: self.queue_position_held,
        }
    }
}

/// How many of a browse answer's items have their covers fetched, in
/// the list's order; the rest wear their icons.
const BROWSE_ART_MOST: usize = 48;
/// The previews fetched for a page of themes: the first of its items.
const THEMES_ART_MOST: usize = 48;
/// How many of the queue's covers are fetched, and how many of them
/// before the playing track.
const QUEUE_ART_MOST: usize = 48;
const QUEUE_ART_BEFORE: usize = 8;

/// `frame.rate` from the installed `config.txt`, or 30 when that file is absent.
/// Whether the display may lower its frame rate when it cannot keep up:
/// `frame.rate.governor` in the configuration, on unless it says `False`.
pub fn installed_governor() -> bool {
    config_text()
        .and_then(|text| current_value(&text, "frame.rate.governor"))
        .is_none_or(|v| !v.trim().eq_ignore_ascii_case("false"))
}

pub fn installed_frame_rate() -> u32 {
    match config_text().ok_or(()) {
        Ok(text) => frame_rate_from_config(&text),
        Err(_) => DEFAULT_FRAME_RATE,
    }
}

/// Skin from the installed `config.txt`. Size and background come from the
/// selected theme. With no config file the size stays 800×480 and there is
/// no theme background.
pub fn installed_skin() -> SkinDesc {
    installed_skin_named(None)
}

/// The installed skin for one meter of the theme, `None` for the meter the
/// configuration names. Rotation calls this once per switch.
pub fn installed_skin_named(meter: Option<&str>) -> SkinDesc {
    let path = config_path();
    let mut skin = SkinDesc::basic();
    let Some(text) = config_text() else {
        return skin;
    };
    let (width, height) = screen_from_config(&text);
    skin.width = width;
    skin.height = height;
    let meter = meter
        .map(str::to_string)
        .unwrap_or_else(|| current_value(&text, "meter").unwrap_or_default());
    if !meter.is_empty() {
        skin.name = meter;
    }
    let Some(theme) = theme_dir_from(&text, &path) else {
        return skin;
    };
    skin.theme_dir = theme.to_string_lossy().into_owned();
    if let Some(meters) = lead::read_to_string(&theme.join("meters.txt")) {
        if let Some(file) = meter_background(&meters, &skin.name) {
            skin.background = file;
        }
        let (left_at, right_at) = meter_at(&meters, &skin.name);
        skin.left_at = left_at;
        skin.right_at = right_at;
        if let Some(file) = meter_indicator(&meters, &skin.name) {
            skin.indicator = file;
        }
        let (screen, face, front, face_at) = meter_layers(&meters, &skin.name);
        if !screen.is_empty() {
            skin.background = screen;
        }
        skin.face = face;
        skin.front = front;
        skin.face_at = face_at;
        skin.needle = meter_needle(&meters, &skin.name);
        skin.meter = meter_spec(&meters, &skin.name);
        skin.folder_layers = meter_folder_layers(&meters, &skin.name);
        skin.fanart = meter_fanart(&meters, &skin.name);
        skin.video = meter_video(&meters, &skin.name);
        skin.rotation = rotation_settings(&text);
        skin.vinyl = meter_vinyl(&meters, &skin.name, &skin.theme_dir, &skin.rotation);
        skin.tonearm = meter_tonearm(&meters, &skin.name, &skin.theme_dir);
        skin.reels = meter_reels(&meters, &skin.name, &skin.theme_dir, &skin.rotation);
        skin.changer = lead::meter_changer(&meters, &skin.name, &skin.theme_dir);
        skin.indicators = meter_indicators(&meters, &skin.name, &skin.theme_dir);
        skin.transition = transition_settings(&text);
        skin.run = run_settings(&text);
        let (title_at, artist_at) = meter_text_at(&meters, &skin.name);
        skin.title_at = title_at;
        skin.artist_at = artist_at;
        let speeds = scroll_speeds_from_config(&text);
        let mut texts = meter_texts(&meters, &skin.name, skin.width, &speeds);
        let font_path = current_value(&text, "font.path").unwrap_or_default();
        // Every text field may name a font file of its own.
        for field in [
            &mut texts.title,
            &mut texts.artist,
            &mut texts.album,
            &mut texts.sample,
            &mut texts.time,
            &mut texts.time_elapsed,
            &mut texts.time_total,
            &mut texts.volume_value,
            &mut texts.next_title,
            &mut texts.next_artist,
            &mut texts.next_album,
        ]
        .into_iter()
        .flatten()
        {
            resolve_own_font(field, &skin.theme_dir, &font_path);
        }
        if let Some(ticker) = texts.ticker.as_mut() {
            resolve_own_font(&mut ticker.text, &skin.theme_dir, &font_path);
        }
        skin.title = texts.title;
        skin.artist = texts.artist;
        skin.album = texts.album;
        skin.sample = texts.sample;
        skin.time = texts.time;
        skin.time_elapsed = texts.time_elapsed;
        skin.time_total = texts.time_total;
        skin.volume_value = texts.volume_value;
        skin.volume_format = texts.volume_format;
        skin.volume_mute = texts.volume_mute;
        skin.next_title = texts.next_title;
        skin.next_artist = texts.next_artist;
        skin.next_album = texts.next_album;
        skin.ticker = texts.ticker;
        skin.art = meter_art(&meters, &skin.name, &skin.theme_dir);
        let default_mode = current_value(&text, "playinfo.type.mode");
        skin.type_area = meter_type(&meters, &skin.name, default_mode.as_deref());
        skin.skin_icons = theme.join("format-icons").to_string_lossy().into_owned();
    }
    // The clock font and the player's icon set ship in the plugin's home:
    // <home>/fonts and <home>/format-icons, wherever the configuration is
    // (the plugin keeps it under the player's data folder; a remote keeps
    // it under its own home).
    let home = lead::home();
    let plugin_fonts = home.join("fonts");
    skin.plugin_icons = home.join("format-icons").to_string_lossy().into_owned();
    skin.fonts = fonts_from_config(&text, &plugin_fonts);
    skin.data_source = data_source_from_config(&text);
    skin.meter_max = skin.data_source.max_ui;
    // The spectrum configuration sits beside the meter configuration; the
    // meter names which of the theme's spectra it shows and how big.
    let placed = lead::read_to_string(&theme.join("meters.txt"))
        .map(|meters| meter_spectra(&meters, &skin.name))
        .unwrap_or_default();
    if !placed.is_empty() {
        if let Some(config) = lead::read_to_string(&spectrum_config_path()) {
            let settings = spectrum_settings(&config);
            // The spectrum theme carries the meter theme's folder name; the
            // player keeps `spectrum.folder` in step with `meter.folder`, and
            // the theme's own name wins when the two disagree, as after a
            // theme override or before the player has caught up.
            let base = Path::new(&settings.base_folder);
            // A theme beside a `templates_spectrum` tree of its own, as a cut
            // or a package lays one out, brings its twin from there first.
            let beside = theme
                .parent()
                .and_then(Path::parent)
                .zip(theme.file_name())
                .map(|(root, name)| root.join("templates_spectrum").join(name))
                .filter(|dir| lead::is_file(&dir.join("spectrum.txt")));
            let by_theme = theme
                .file_name()
                .map(|name| base.join(name))
                .filter(|dir| lead::is_file(&dir.join("spectrum.txt")));
            let folder = beside
                .or(by_theme)
                .unwrap_or_else(|| base.join(&settings.folder));
            if let Some(spectra) = lead::read_to_string(&folder.join("spectrum.txt")) {
                skin.spectra = placed
                    .iter()
                    .filter_map(|(name, w, h)| {
                        spectrum_from_theme(
                            &spectra,
                            name,
                            (*w, *h),
                            &settings,
                            &folder.to_string_lossy(),
                        )
                    })
                    .collect();
                if !OWN_BANDS.load(std::sync::atomic::Ordering::Acquire) {
                    for spec in &mut skin.spectra {
                        if let Some(look) = spec.look.as_mut() {
                            look.bands = None;
                        }
                    }
                }
                skin.spectrum_max = settings.max_value;
            }
        }
    }
    skin
}

#[derive(Debug, Default, Clone)]
pub struct NowPlaying {
    pub volume: u32,
    pub mute: bool,
    pub random: bool,
    pub repeat: bool,
    pub repeat_single: bool,
    pub volatile: Option<bool>,
    pub uri: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub samplerate: String,
    pub bitdepth: String,
    pub status: String,
    /// Seconds. Zero when the player reports none.
    pub duration: f32,
    /// Seconds. The player reports milliseconds.
    pub seek: f32,
    /// Album art location as reported: a URL, or a path on the player.
    pub albumart: String,
    pub track_type: String,
    pub bitrate: String,
    /// Index of the playing item in the queue; 0 where the player gives
    /// none, which `has_position` tells apart.
    pub position: i64,
    /// Whether the player gave a position at all: a Connect or UPnP
    /// source playing a list of its own gives none.
    pub has_position: bool,
    /// The channels the player reports for what plays, 0 where it says none:
    /// a radio received in mono says 1.
    pub channels: u8,
}

impl NowPlaying {
    /// The fields Glass shows, read leniently from the player's state as
    /// the player pushes it or answers with it: a number may come as a
    /// string, and a missing or null field is its default.
    pub fn from_value(state: &Value) -> Self {
        let text = |key: &str| match state.get(key) {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Number(n)) => n.to_string(),
            _ => String::new(),
        };
        let number = |key: &str| -> Option<f32> {
            match state.get(key)? {
                Value::Number(n) => n.as_f64().map(|n| n as f32),
                Value::String(s) => s.trim().parse().ok(),
                _ => None,
            }
        };
        let flag = |key: &str| state.get(key).and_then(Value::as_bool);
        NowPlaying {
            volume: number("volume").unwrap_or(0.0).clamp(0.0, 100.0) as u32,
            mute: flag("mute").unwrap_or(false),
            random: flag("random").unwrap_or(false),
            repeat: flag("repeat").unwrap_or(false),
            repeat_single: flag("repeatSingle").unwrap_or(false),
            volatile: flag("volatile"),
            uri: text("uri"),
            title: text("title"),
            artist: text("artist"),
            album: text("album"),
            samplerate: text("samplerate"),
            bitdepth: text("bitdepth"),
            status: text("status"),
            duration: number("duration").unwrap_or(0.0),
            seek: number("seek").unwrap_or(0.0) / 1000.0,
            albumart: text("albumart"),
            track_type: {
                // A track of a cue sheet is reported with no type at all:
                // its address says what it is.
                let said = text("trackType");
                if said.is_empty() && text("uri").starts_with("cue://") {
                    "cue".to_string()
                } else {
                    said
                }
            },
            bitrate: text("bitrate"),
            channels: number("channels")
                .map(|c| c.clamp(0.0, 255.0) as u8)
                .unwrap_or(0),
            position: number("position").map(|p| p as i64).unwrap_or(0),
            has_position: number("position").is_some(),
        }
    }
}

/// Current track from Volumio, asked over HTTP. Empty strings when the
/// player does not answer. [`TapSource`] asks once a second while the
/// plugin's channel is not there.
pub fn now_playing() -> NowPlaying {
    let mut playing = NowPlaying::default();
    let (host, _) = player();
    let Some(mut stream) = player_connect(Duration::from_millis(500)) else {
        return playing;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(1500)));
    let _ = stream.write_all(
        format!("GET /api/v1/getState HTTP/1.0\r\nHost: {host}\r\nConnection: close\r\n\r\n")
            .as_bytes(),
    );
    let mut buf = String::new();
    if stream.read_to_string(&mut buf).is_err() {
        return playing;
    }
    let body = buf
        .split_once("\r\n\r\n")
        .map(|(_, body)| body)
        .unwrap_or(&buf);
    if let Ok(state) = serde_json::from_str::<Value>(body) {
        playing = NowPlaying::from_value(&state);
    }
    playing
}

pub fn input_from_records(
    meter: &[u8],
    spectrum: &[u8],
    spectrum_bins: usize,
    meter_max: f32,
) -> Input {
    let levels = decode_meter(meter)
        .map(|(left, right)| {
            Conditioner::new(DataSourceSpec {
                max_ui: meter_max,
                max_pipe: meter_max,
                ..DataSourceSpec::default()
            })
            .condition(left, right)
        })
        .unwrap_or_default();
    let bins = decode_spectrum(spectrum, spectrum_bins).unwrap_or_default();
    Input {
        heard: Vec::new(),
        movie: None,
        picture: None,
        language: String::new(),
        play_here: Default::default(),
        player_page: false,
        levels,
        bins: Bins {
            values: bins,
            ..Bins::default()
        },
        metadata: lead::Metadata::default(),
        weather: None,
        queue: Default::default(),
        browse: None,
        queue_art: Default::default(),
        standby: false,
        themes: None,
        queue_position: None,
        away: false,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_theme_that_cannot_be_drawn_is_said_in_a_line() {
        let base = std::env::temp_dir().join(format!("glass-missing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let config = base.join("meter.txt").to_string_lossy().into_owned();
        let text = |folder: &str, meter: &str| {
            format!(
                "[current]\nbase.folder = {}\nmeter.folder = {folder}\nmeter = {meter}\n",
                base.display()
            )
        };
        let mut skin = SkinDesc::basic();
        // No theme named at all.
        let none = format!(
            "[current]\nbase.folder = {}\nmeter.folder =\n",
            base.display()
        );
        assert_eq!(
            theme_missing_in(&none, &config, &skin).as_deref(),
            Some("no theme is named in the configuration (meter.folder)")
        );
        // Named, not there.
        let why = theme_missing_in(&text("gone", "random"), &config, &skin).unwrap();
        assert!(
            why.starts_with("the theme on show, gone, is not installed"),
            "{why}"
        );
        // There, without meters.txt; then with an empty one.
        std::fs::create_dir_all(base.join("bare")).unwrap();
        assert_eq!(
            theme_missing_in(&text("bare", "random"), &config, &skin).as_deref(),
            Some("the theme on show, bare, has no meters.txt")
        );
        std::fs::write(base.join("bare/meters.txt"), "# nothing\n").unwrap();
        assert_eq!(
            theme_missing_in(&text("bare", "random"), &config, &skin).as_deref(),
            Some("the theme on show, bare, has no meter in its meters.txt")
        );
        // A theme with a meter: drawn for random, for that meter, not for another.
        std::fs::write(
            base.join("bare/meters.txt"),
            "[blue]\nmeter.type = circular\n",
        )
        .unwrap();
        skin.name = "random".into();
        assert_eq!(
            theme_missing_in(&text("bare", "random"), &config, &skin),
            None
        );
        skin.name = "blue".into();
        assert_eq!(
            theme_missing_in(&text("bare", "blue"), &config, &skin),
            None
        );
        skin.name = "gold".into();
        assert_eq!(
            theme_missing_in(&text("bare", "gold"), &config, &skin).as_deref(),
            Some("the meter gold is not in the theme on show, bare")
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    use super::*;

    fn queued(title: &str, uri: &str) -> QueueItem {
        QueueItem {
            title: title.into(),
            artist: "A".into(),
            album: "X".into(),
            duration: 100.0,
            uri: uri.into(),
            albumart: String::new(),
        }
    }

    fn changer_source(queue: Option<Vec<QueueItem>>) -> TapSource {
        let mut source = TapSource::new(1, 100.0).without_player();
        source.changer_slots = 3;
        source.queue_held = queue;
        source
    }

    /// With no position from the player, the playing disc is found in the
    /// queue by its location, and the window stands about it.
    #[test]
    fn the_playing_disc_is_found_in_the_queue_by_its_location_without_a_position() {
        let mut source = changer_source(Some(
            (0..6)
                .map(|i| queued(&format!("T{i}"), &format!("u:{i}")))
                .collect(),
        ));
        let playing = NowPlaying::from_value(&serde_json::json!({
            "status": "play", "title": "T3", "artist": "A", "uri": "u:3"
        }));
        assert!(!playing.has_position);
        let discs = source.discs_for(&playing, true);
        assert_eq!(
            discs.iter().map(|d| d.index).collect::<Vec<_>>(),
            vec![2, 3, 4]
        );
        assert_eq!(
            discs.iter().map(|d| d.playing).collect::<Vec<_>>(),
            vec![false, true, false]
        );
    }

    /// A position the player gives is taken when the item there is the
    /// track, which tells two queuings of one track apart; a position that
    /// names another item is passed over for the track's location.
    #[test]
    fn a_position_the_player_gives_is_taken_when_its_item_is_the_track() {
        let mut items: Vec<QueueItem> = (0..6)
            .map(|i| queued(&format!("T{i}"), &format!("u:{i}")))
            .collect();
        items[4] = queued("T1", "u:1");
        let mut source = changer_source(Some(items));
        let at_four = NowPlaying::from_value(&serde_json::json!({
            "status": "play", "title": "T1", "artist": "A", "uri": "u:1", "position": 4
        }));
        let discs = source.discs_for(&at_four, true);
        assert_eq!(
            discs.iter().map(|d| d.index).collect::<Vec<_>>(),
            vec![3, 4, 5]
        );
        assert!(discs[1].playing);
        let stale = NowPlaying::from_value(&serde_json::json!({
            "status": "play", "title": "T1", "artist": "A", "uri": "u:1", "position": 5
        }));
        let discs = source.discs_for(&stale, true);
        assert_eq!(
            discs.iter().map(|d| d.index).collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
        assert!(discs[1].playing);
    }

    /// The player's own disc stands in when its track is not in the queue:
    /// one disc from the state, playing while the player is engaged, with
    /// an index that stays for the same track and moves on for a new one,
    /// with a queue of other tracks and with no queue at all.
    #[test]
    fn the_players_own_disc_stands_in_when_its_track_is_not_in_the_queue() {
        let mut source = changer_source(Some(
            (0..3)
                .map(|i| queued(&format!("Local {i}"), &format!("mnt/{i}.flac")))
                .collect(),
        ));
        let iris = NowPlaying::from_value(&serde_json::json!({
            "status": "play", "title": "Iris", "artist": "The Goo Goo Dolls",
            "album": "Dizzy Up the Girl", "uri": "spotify:track:1",
            "albumart": "", "service": "soloist_connect"
        }));
        let discs = source.discs_for(&iris, true);
        assert_eq!(discs.len(), 1, "{discs:?}");
        assert_eq!(discs[0].title, "Iris");
        assert_eq!(discs[0].uri, "spotify:track:1");
        assert!(discs[0].playing);
        let first = discs[0].index;
        assert_eq!(
            source.discs_for(&iris, true)[0].index,
            first,
            "the same track keeps its index"
        );
        assert!(
            !source.discs_for(&iris, false)[0].playing,
            "paused or stopped: not playing"
        );
        let next = NowPlaying::from_value(&serde_json::json!({
            "status": "play", "title": "Slide", "artist": "The Goo Goo Dolls",
            "uri": "spotify:track:2", "albumart": ""
        }));
        let discs = source.discs_for(&next, true);
        assert_eq!(discs[0].index, first + 1, "a new track moves the row on");
        let mut without_queue = changer_source(None);
        let discs = without_queue.discs_for(&iris, true);
        assert_eq!(discs.len(), 1);
        assert_eq!(discs[0].title, "Iris");
        let nothing = NowPlaying::from_value(&serde_json::json!({"status": "stop"}));
        assert!(without_queue.discs_for(&nothing, false).is_empty());
    }

    #[test]
    fn folder_pictures_come_from_the_manager_on_a_remote() {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let mut seen = Vec::new();
            for _ in 0..2 {
                let (mut s, _) = listener.accept().unwrap();
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).unwrap();
                let first = String::from_utf8_lossy(&buf[..n])
                    .lines()
                    .next()
                    .unwrap_or("")
                    .to_string();
                if first.contains("name=back.png") {
                    let body = b"PNGBYTES";
                    write!(
                        s,
                        "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    )
                    .unwrap();
                    s.write_all(body).unwrap();
                } else {
                    write!(
                        s,
                        "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    )
                    .unwrap();
                }
                seen.push(first);
            }
            seen
        });
        let home = std::env::temp_dir().join(format!("glass-track-{}", std::process::id()));
        let files = fetch_folder_files(
            &format!("http://{addr}"),
            home.to_str().unwrap(),
            "music-library/INTERNAL/Queen/Opera/01.flac",
            &[vec!["Back.png".to_string(), "back.png".to_string()]],
        );
        let seen = server.join().unwrap();
        assert_eq!(
            seen.len(),
            2,
            "the first name was refused, the second served"
        );
        assert!(seen[0].contains("name=Back.png") && seen[1].contains("name=back.png"));
        assert_eq!(files.len(), 1);
        assert!(files[0].ends_with("/back.png"), "{}", files[0]);
        assert_eq!(std::fs::read(&files[0]).unwrap(), b"PNGBYTES");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn records_become_ui_levels_and_bins() {
        let input = input_from_records(&[50, 0, 25, 0], &[100, 0, 0, 0, 0, 0, 0, 0], 2, 100.0);
        assert_eq!(input.levels.left, 50.0);
        assert_eq!(input.levels.right, 25.0);
        assert_eq!(input.levels.mono, 37.5);
        assert_eq!(input.bins.values, vec![100.0, 0.0]);
    }

    #[test]
    fn hops_between_two_looks_merge_into_their_loudest() {
        let hop = |seq: u64, peak: f32, bin: f32| tap::Frame {
            seq,
            time_ns: seq * 10,
            frames: seq * 1024,
            peak: [peak, peak / 2.0],
            rms: [peak / 2.0, peak / 4.0],
            spectrum: [vec![bin, 0.1], vec![0.0, bin]],
            ..tap::Frame::default()
        };
        let merged =
            merge_hops([hop(5, 0.2, 0.5), hop(6, 0.9, 0.1), hop(7, 0.4, 0.3)].into_iter()).unwrap();
        assert_eq!(merged.peak, [0.9, 0.45]);
        assert_eq!(merged.rms, [0.45, 0.225]);
        assert_eq!(merged.spectrum[0], [0.5, 0.1]);
        assert_eq!(merged.spectrum[1], [0.0, 0.5]);
        assert_eq!(
            (merged.seq, merged.frames, merged.time_ns),
            (7, 7 * 1024, 70)
        );
        assert!(merge_hops(std::iter::empty()).is_none());
    }

    #[test]
    fn player_state_is_read_leniently() {
        let state: Value = serde_json::from_str(
            r#"{"status":"play","title":"Wonder","artist":null,"duration":218.051,"seek":1994.96,"volume":"46","mute":false,"repeatSingle":true,"position":3,"samplerate":"44.1 kHz","bitdepth":"16-bit","bitrate":320,"trackType":"flac"}"#,
        )
        .unwrap();
        let playing = NowPlaying::from_value(&state);
        assert_eq!(playing.status, "play");
        assert_eq!(playing.title, "Wonder");
        assert_eq!(playing.artist, "", "null reads as empty");
        assert_eq!(playing.duration, 218.051);
        assert!(
            (playing.seek - 1.99496).abs() < 1e-5,
            "seek comes in milliseconds"
        );
        assert_eq!(playing.volume, 46, "a number in a string still counts");
        assert!(playing.repeat_single);
        assert!(!playing.repeat);
        assert_eq!(playing.position, 3);
        assert_eq!(playing.samplerate, "44.1 kHz");
        assert_eq!(playing.bitrate, "320", "a number reads as its text");
        assert_eq!(playing.track_type, "flac");
        assert_eq!(playing.volatile, None);
    }

    #[test]
    fn a_picture_the_theme_brings_stands_in_where_the_tracks_folder_has_none() {
        let theme = std::env::temp_dir().join(format!("glass-standin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&theme);
        std::fs::create_dir_all(&theme).unwrap();
        std::fs::write(theme.join("CoverSamp.jpg"), b"a sample back cover").unwrap();
        let dir = theme.to_string_lossy().into_owned();
        let names = |list: &[&str]| list.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        let layers = vec![
            names(&["back.png", "Back.png", "back.jpg", "CoverSamp.jpg"]),
            names(&["logo.png"]),
            names(&["../CoverSamp.jpg", "sub/CoverSamp.jpg"]),
        ];
        let none = vec![String::new(); 3];
        let stood = theme_stand_ins(&dir, &layers, none.clone());
        assert_eq!(stood[0], theme.join("CoverSamp.jpg").to_string_lossy());
        assert_eq!(stood[1], "", "the theme brings none of that layer's names");
        assert_eq!(stood[2], "", "a name that walks is no name");
        // What the track's folder has stands before the theme's.
        let own = vec![
            "/music/album/back.jpg".to_string(),
            String::new(),
            String::new(),
        ];
        assert_eq!(
            theme_stand_ins(&dir, &layers, own.clone())[0],
            "/music/album/back.jpg"
        );
        // No theme folder: as found.
        assert_eq!(theme_stand_ins("", &layers, none.clone()), none);
        let _ = std::fs::remove_dir_all(&theme);
    }

    #[test]
    fn a_track_of_a_cue_sheet_is_of_the_type_cue() {
        let of = |text: &str| NowPlaying::from_value(&serde_json::from_str::<Value>(text).unwrap());
        let cue = r#"{"status":"play","title":"Sacrifice","uri":"cue://NAS/Test/Disc1/CD1.cue@0","samplerate":"44.1 kHz","service":"mpd"}"#;
        assert_eq!(of(cue).track_type, "cue");
        // A type the player names stands, whatever the address.
        let named = r#"{"status":"play","uri":"cue://NAS/a.cue@1","trackType":"flac"}"#;
        assert_eq!(of(named).track_type, "flac");
        // And another address with no type stays without one.
        let none = r#"{"status":"play","uri":"mnt/NAS/a.flac"}"#;
        assert_eq!(of(none).track_type, "");
    }

    #[test]
    fn levels_are_conditioned_as_the_engine_conditions_them() {
        let mut plain = Conditioner::new(DataSourceSpec::default());
        assert_eq!(
            plain.condition(80, 40),
            Levels {
                left: 80.0,
                right: 40.0,
                mono: 60.0
            }
        );
        let mut quiet = Conditioner::new(DataSourceSpec {
            gain_db: -6.0,
            ..DataSourceSpec::default()
        });
        let l = quiet.condition(80, 40);
        assert_eq!(
            (l.left, l.right),
            (40.0, 20.0),
            "-6 dB halves, floored as the engine floors"
        );
        let mut smooth = Conditioner::new(DataSourceSpec {
            smooth: 2,
            mono: "maximum".into(),
            ..DataSourceSpec::default()
        });
        smooth.condition(0, 0);
        let l = smooth.condition(80, 40);
        assert_eq!(
            (l.left, l.right, l.mono),
            (40.0, 20.0, 40.0),
            "mean of the last two; mono is the maximum"
        );
        let mut averaged = Conditioner::new(DataSourceSpec {
            stereo: "average".into(),
            ..DataSourceSpec::default()
        });
        averaged.condition(80, 80);
        assert_eq!(
            averaged.condition(0, 0).left,
            20.0,
            "average with the previous averaged value"
        );
    }

    #[test]
    fn an_override_replaces_or_adds_a_current_value() {
        let text = "[current]\nmeter = gold\nmeter.folder = a\n[data.source]\nmeter = x\n";
        let out = with_current(text, "meter", "random");
        assert!(
            out.contains("[current]\nmeter = random\nmeter.folder = a\n"),
            "{out}"
        );
        assert!(
            out.contains("[data.source]\nmeter = x\n"),
            "other sections keep theirs: {out}"
        );
        let added = with_current(
            "[current]\nmeter = gold\n[x]\n",
            "random.meter.interval",
            "5",
        );
        assert!(
            added.contains("meter = gold\nrandom.meter.interval = 5\n[x]"),
            "{added}"
        );
        assert_eq!(with_current("", "meter", "a"), "[current]\nmeter = a\n");
    }

    /// A rotation as the meter engine reads one, a second apart, not on the
    /// title.
    fn rotation(random: bool, names: Vec<String>) -> Rotation {
        Rotation {
            names,
            random,
            interval: Duration::from_secs(1),
            on_title: false,
        }
    }

    /// A rotation of one meter, or of the meter on show alone, moves on to
    /// nothing; a rotation of two moves on to the other, random or listed.
    #[test]
    fn a_rotation_of_one_meter_has_nothing_to_move_on_to() {
        let mut one = Selector::seeded(rotation(false, vec!["a".into()]), 1);
        assert_eq!(one.next_other("a"), None);
        assert_eq!(
            one.next_other("z"),
            Some("a".into()),
            "a fixed meter moves on to the rotation's one"
        );
        let mut list = Selector::seeded(rotation(false, vec!["a".into(), "b".into()]), 1);
        for _ in 0..6 {
            assert_eq!(list.next_other("a"), Some("b".into()));
        }
        let mut random = Selector::seeded(rotation(true, vec!["a".into(), "b".into()]), 7);
        for _ in 0..20 {
            assert_eq!(random.next_other("a"), Some("b".into()));
        }
        let mut three =
            Selector::seeded(rotation(true, vec!["a".into(), "b".into(), "c".into()]), 3);
        let drawn: Vec<String> = (0..30).filter_map(|_| three.next_other("a")).collect();
        assert_eq!(drawn.len(), 30, "a rotation of three always has another");
        assert!(
            drawn.iter().all(|n| n != "a"),
            "the meter on show is never handed back"
        );
        assert!(drawn.iter().any(|n| n == "b") && drawn.iter().any(|n| n == "c"));
        let mut none = Selector::seeded(rotation(true, Vec::new()), 7);
        assert_eq!(none.next_other("a"), None);
    }

    #[test]
    fn a_meter_shown_by_name_is_where_the_walk_goes_on_from() {
        let names: Vec<String> = ["a", "b", "c", "d"].map(String::from).to_vec();
        let mut list = Selector::seeded(rotation(false, names.clone()), 1);
        assert_eq!(list.next(), Some("a".into()));
        list.shown("c");
        assert_eq!(
            list.next(),
            Some("d".into()),
            "the meter after the one shown"
        );
        assert_eq!(list.next(), Some("a".into()));
        list.shown("c");
        list.shown("not of this theme");
        assert_eq!(
            list.next(),
            Some("d".into()),
            "an unknown name moves nothing"
        );
        let mut random = Selector::seeded(rotation(true, names), 5);
        let first = random.next().unwrap();
        let other = ["a", "b", "c", "d"]
            .into_iter()
            .find(|n| *n != first)
            .unwrap();
        random.shown(other);
        let rest: Vec<String> = (0..2).filter_map(|_| random.next()).collect();
        assert!(
            rest.iter().all(|n| n != other && *n != first),
            "a random round does not draw the shown meter again: {rest:?}"
        );
    }

    /// A step by hand: the meter after or before the one on show, in the
    /// list's order for a list, in the theme's at random and with one
    /// meter set, round at both ends; the walk goes on from where it lands.
    #[test]
    fn a_step_by_hand_goes_to_the_meter_beside_the_one_on_show() {
        let theme: Vec<String> = ["a", "b", "c", "d"].map(String::from).to_vec();
        let list: Vec<String> = ["d", "b"].map(String::from).to_vec();
        // A list: its own order, whatever the theme's.
        assert_eq!(stepped(&list, &theme, "d", 1), Some("b".into()));
        assert_eq!(stepped(&list, &theme, "b", 1), Some("d".into()), "round");
        assert_eq!(stepped(&list, &theme, "d", -1), Some("b".into()));
        // All meters at random: the rotation holds the theme's order.
        assert_eq!(stepped(&theme, &theme, "b", 1), Some("c".into()));
        assert_eq!(stepped(&theme, &theme, "b", -1), Some("a".into()));
        assert_eq!(stepped(&theme, &theme, "d", 1), Some("a".into()), "round");
        assert_eq!(
            stepped(&theme, &theme, "a", -1),
            Some("d".into()),
            "round the other way"
        );
        // One meter set: no rotation, the theme's order.
        assert_eq!(stepped(&[], &theme, "c", 1), Some("d".into()));
        assert_eq!(stepped(&[], &theme, "c", -1), Some("b".into()));
        // A meter on show that the order does not hold steps in at an end.
        assert_eq!(stepped(&list, &theme, "a", 1), Some("d".into()));
        assert_eq!(stepped(&list, &theme, "a", -1), Some("b".into()));
        // Nothing to step to: one meter in all, none at all, no step.
        let one: Vec<String> = vec!["a".into()];
        assert_eq!(stepped(&[], &one, "a", 1), None);
        assert_eq!(stepped(&one, &theme, "a", -1), None);
        assert_eq!(stepped(&[], &[], "a", 1), None);
        assert_eq!(stepped(&theme, &theme, "a", 0), None);
        // The walk goes on from the meter stepped to: a list's next
        // rotation is the one after it, a random round leaves it out.
        let mut walk = Selector::seeded(rotation(false, theme.clone()), 1);
        assert_eq!(walk.step("a", 1, &theme), Some("b".into()));
        assert_eq!(walk.next(), Some("c".into()), "the walk follows the step");
        assert_eq!(walk.step("c", -1, &theme), Some("b".into()));
        assert_eq!(walk.next(), Some("c".into()));
        let mut random = Selector::seeded(rotation(true, theme.clone()), 5);
        assert_eq!(
            random.step("a", 1, &theme),
            Some("b".into()),
            "at random a step is still the next of the theme"
        );
        let mut fixed = Selector::seeded(rotation(false, Vec::new()), 1);
        assert_eq!(
            fixed.step("b", 1, &theme),
            Some("c".into()),
            "one meter set: the step moves through the theme"
        );
        assert_eq!(fixed.next(), None, "and nothing rotates by itself");
    }

    #[test]
    fn the_selector_draws_every_name_before_repeating_and_cycles_a_list() {
        let names: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
        let mut random = Selector::seeded(rotation(true, names.clone()), 7);
        for round in 0..3 {
            let mut drawn: Vec<String> = (0..3).map(|_| random.next().unwrap()).collect();
            drawn.sort();
            assert_eq!(drawn, names, "round {round} draws each name once");
        }
        let mut list = Selector::seeded(rotation(false, names.clone()), 1);
        let walk: Vec<String> = (0..4).map(|_| list.next().unwrap()).collect();
        assert_eq!(walk, ["a", "b", "c", "a"]);
        let mut fixed = Selector::seeded(rotation(true, Vec::new()), 1);
        assert!(!fixed.rotates());
        assert_eq!(fixed.next(), None);
    }

    #[test]
    fn a_picture_is_known_by_how_it_begins() {
        assert_eq!(
            picture_kind(&[0xff, 0xd8, 0xff, 0xe0, 0, 16]),
            Some("image/jpeg")
        );
        assert_eq!(
            picture_kind(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0]),
            Some("image/png")
        );
        assert_eq!(picture_kind(b"GIF89a\x01\x00"), Some("image/gif"));
        assert_eq!(
            picture_kind(b"RIFF\x10\x00\x00\x00WEBPVP8 "),
            Some("image/webp")
        );
        assert_eq!(picture_kind(b"<!doctype html><html>"), None);
        assert_eq!(
            picture_kind(b"RIFF\x10\x00\x00\x00WAVEfmt "),
            None,
            "a sound is no picture"
        );
        assert_eq!(picture_kind(b""), None);
        assert_eq!(picture_kind(&[0xff, 0xd8]), None, "too short to tell");
    }

    /// One answer from a server on this machine, as written, to whoever asks.
    #[cfg(not(target_arch = "wasm32"))]
    fn serve_once(answer: Vec<u8>) -> String {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut asked = [0u8; 2048];
                let _ = stream.read(&mut asked);
                let _ = stream.write_all(&answer);
            }
        });
        format!("http://127.0.0.1:{port}/cover-{}", lead::epoch_nanos())
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_changers_slots_show_the_queue_around_the_playing_track() {
        // A new play: the first slot, the next tracks after it.
        assert_eq!(disc_window(10, 3, 0), 0..3);
        // Playing on: the track before, the one playing, the next.
        assert_eq!(disc_window(10, 3, 1), 0..3);
        assert_eq!(disc_window(10, 3, 5), 4..7);
        // Near the end the window stays on the queue.
        assert_eq!(disc_window(10, 3, 9), 7..10);
        assert_eq!(disc_window(10, 3, 8), 7..10);
        // A queue shorter than the bar: every track, slots left empty.
        assert_eq!(disc_window(2, 3, 1), 0..2);
        assert_eq!(disc_window(1, 3, 0), 0..1);
        assert_eq!(disc_window(0, 3, 0), 0..0);
        assert_eq!(disc_window(5, 0, 2), 0..0);
        // Five slots, the playing track second from the left.
        assert_eq!(disc_window(20, 5, 7), 6..11);
    }

    #[test]
    fn album_art_a_server_sends_unlabelled_is_taken_by_its_content() {
        let jpeg = [0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10, b'J', b'F', b'I', b'F'];
        let answer = |head: &str, body: &[u8]| {
            let mut out = format!(
                "HTTP/1.1 200 OK\r\n{head}Content-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .into_bytes();
            out.extend_from_slice(body);
            out
        };
        // No word from the server on what it sends, as a proxy that only passes the bytes on.
        let unlabelled = serve_once(answer("", &jpeg));
        let file = fetch_art(&unlabelled).expect("a picture by its content");
        assert_eq!(std::fs::read(&file).unwrap(), jpeg);
        let _ = std::fs::remove_file(file);
        // Another word than image for a picture.
        let mislabelled = serve_once(answer("Content-Type: application/octet-stream\r\n", &jpeg));
        let file = fetch_art(&mislabelled).expect("a picture whatever it is called");
        let _ = std::fs::remove_file(file);
        // A page is no picture, labelled or not.
        let page = serve_once(answer(
            "Content-Type: text/html\r\n",
            b"<html>no cover</html>",
        ));
        assert!(fetch_art(&page).is_none());
        let bare = serve_once(answer("", b"<html>no cover</html>"));
        assert!(fetch_art(&bare).is_none());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_art_cache_keeps_the_newest_pictures_and_what_is_taken_up_again() {
        let dir = std::env::temp_dir().join(format!("glass-art-test-{}", lead::epoch_nanos()));
        std::fs::create_dir_all(&dir).unwrap();
        let at = |n: u64| std::time::UNIX_EPOCH + Duration::from_secs(1_000_000 + n);
        let picture = |name: &str, n: u64| {
            let path = dir.join(name);
            std::fs::write(&path, b"x").unwrap();
            let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
            file.set_modified(at(n)).unwrap();
            path
        };
        let oldest = picture("a.img", 1);
        let old = picture("b.img", 2);
        let newer = picture("c.img", 3);
        let newest = picture("d.img", 4);
        let other = picture("notes.txt", 0);
        // Room for three: the oldest goes, what is no picture stays.
        prune_art(&dir, 3, &newest);
        assert!(!oldest.exists());
        assert!(old.exists() && newer.exists() && newest.exists() && other.exists());
        // The one spared is kept though it is the oldest of what is left.
        prune_art(&dir, 2, &old);
        assert!(old.exists(), "what is on show is never dropped");
        assert!(!newer.exists() && newest.exists());
        // Within the room nothing goes.
        prune_art(&dir, 8, &newest);
        assert!(old.exists() && newest.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_cover_on_show_stays_while_the_same_tracks_next_address_is_fetched() {
        let shown = ("/tmp/glass-art/a.img".to_string(), "track one".to_string());
        // The wanted one is there: that one.
        assert_eq!(
            cover_to_show("/tmp/glass-art/b.img", "http://x/b", "track one", &shown),
            "/tmp/glass-art/b.img"
        );
        // Another address of the same track's cover, not fetched yet: the one on show stays.
        assert_eq!(
            cover_to_show("", "http://x/cover?ms=2", "track one", &shown),
            "/tmp/glass-art/a.img"
        );
        // A new track: its cover is waited for with none on show.
        assert_eq!(cover_to_show("", "http://x/c", "track two", &shown), "");
        // No location at all: none, the same track or not.
        assert_eq!(cover_to_show("", "", "track one", &shown), "");
        // Nothing was on show yet.
        let nothing = (String::new(), String::new());
        assert_eq!(cover_to_show("", "http://x/a", "", &nothing), "");
    }

    #[test]
    fn the_fetcher_holds_the_cover_across_a_new_address_of_the_same_track() {
        // A fetcher that has shown a cover, then is told a new address the
        // host has not brought (nothing answers on that port).
        let mut art = ArtFetcher {
            shown: ("/tmp/glass-art/a.img".to_string(), "one".to_string()),
            ..ArtFetcher::default()
        };
        art.want("http://127.0.0.1:9/cover?ms=2", "one");
        assert_eq!(
            art.file(),
            "/tmp/glass-art/a.img",
            "held while the fetch is under way"
        );
        art.want("http://127.0.0.1:9/other", "two");
        assert_eq!(art.file(), "", "a new track waits with none on show");
        art.want("", "one");
        assert_eq!(art.file(), "", "no cover reported shows none");
    }

    #[test]
    fn the_fanart_show_carries_on_across_a_change_of_meter() {
        let at = Slideshow {
            artist_key: "tina turner".into(),
            refs: vec!["a".into(), "b".into(), "c".into()],
            index: 2,
            last_advance: Some(Moment::now()),
            ..Slideshow::default()
        };
        let stamp = at.last_advance;
        // Another meter with a place for fanart: the same show, where it was.
        let (showing, rested) = fanart_carried(Some(at), None, true);
        let show = showing.expect("the show goes on");
        assert!(rested.is_none());
        assert_eq!(
            (show.artist_key.as_str(), show.index, show.refs.len()),
            ("tina turner", 2, 3)
        );
        assert_eq!(show.last_advance, stamp, "the interval is not begun again");
        // A meter without a place rests it, and the next with one takes it up.
        let (showing, rested) = fanart_carried(Some(show), None, false);
        assert!(showing.is_none());
        let (showing, rested) = fanart_carried(None, rested, true);
        assert!(rested.is_none());
        assert_eq!(showing.expect("taken up again").index, 2);
        // With no show before, a new one, seeded.
        let (showing, rested) = fanart_carried(None, None, true);
        assert!(rested.is_none());
        let fresh = showing.expect("a new show");
        assert!(fresh.seed != 0 && fresh.refs.is_empty());
        // And nothing where there is neither a show nor a place.
        let (showing, rested) = fanart_carried(None, None, false);
        assert!(showing.is_none() && rested.is_none());
    }

    #[test]
    fn the_persist_line_counts_down_on_the_plugin_clock() {
        assert_eq!(persist_left(15, 1_000_000, 1_000_000), 15);
        assert_eq!(persist_left(15, 1_000_000, 1_004_999), 11);
        assert_eq!(persist_left(15, 1_000_000, 1_015_000), 0);
        assert_eq!(
            persist_left(15, 1_000_000, 1_999_000),
            0,
            "never below zero"
        );
        assert_eq!(
            persist_left(15, 1_000_000, 900_000),
            15,
            "a clock behind the start counts nothing"
        );
        assert_eq!(persist_left(0, 1_000_000, 1_000_000), 0);
    }

    #[test]
    fn a_fields_own_font_is_found_in_the_pages_table_as_in_a_theme_folder() {
        // In a browser the theme's files are in the table and nowhere on disk.
        let dir = "/glass-font-test/templates/My Theme";
        lead::vfs::put(&format!("{dir}/fonts/Mine.ttf"), vec![0, 1, 0, 0]);
        let field = |file: &str| TextSpec {
            x: 0,
            y: 0,
            style: lead::TextStyle::Digi,
            size: 32,
            color: [255, 255, 255],
            max_width: 0,
            align: lead::TextAlign::default(),
            speed: 0.0,
            font_file: file.to_string(),
            box_as: String::new(),
        };
        let mut spec = field("fonts/Mine.ttf");
        resolve_own_font(&mut spec, dir, "");
        assert_eq!(spec.font_file, format!("{dir}/fonts/Mine.ttf"));
        // On disk, in the theme folder, as before.
        let home = std::env::temp_dir().join(format!("glass-own-font-{}", std::process::id()));
        std::fs::create_dir_all(home.join("fonts")).unwrap();
        std::fs::write(home.join("fonts/Disk.ttf"), b"x").unwrap();
        let mut spec = field("fonts/Disk.ttf");
        resolve_own_font(&mut spec, &home.to_string_lossy(), "");
        assert_eq!(
            spec.font_file,
            home.join("fonts/Disk.ttf").to_string_lossy()
        );
        // Not found anywhere: the field keeps its style's font.
        let mut spec = field("fonts/None.ttf");
        resolve_own_font(&mut spec, &home.to_string_lossy(), "");
        assert_eq!(spec.font_file, "");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn the_persist_file_gives_mode_and_seconds_left() {
        let dir = std::env::temp_dir().join(format!("glass-persist-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("persist");
        std::fs::write(&file, "15:1000000:countdown").unwrap();
        let path = file.to_string_lossy().into_owned();
        assert_eq!(persist_state(&path, 1_004_000), ("countdown".into(), 11));
        assert_eq!(persist_state(&path, 1_020_000), ("countdown".into(), 0));
        std::fs::write(&file, "30:1000000").unwrap();
        assert_eq!(persist_state(&path, 1_000_000), ("freeze".into(), 30));
        assert_eq!(
            persist_state(&dir.join("none").to_string_lossy(), 1),
            (String::new(), 0)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn icons_are_found_ignoring_case_and_in_order() {
        let dir = std::env::temp_dir().join(format!("glass-icons-{}", std::process::id()));
        let skin = dir.join("skin");
        let plugin = dir.join("plugin");
        std::fs::create_dir_all(&skin).unwrap();
        std::fs::create_dir_all(&plugin).unwrap();
        std::fs::write(skin.join("flac.png"), b"x").unwrap();
        std::fs::write(plugin.join("YouTube.svg"), b"x").unwrap();
        std::fs::write(plugin.join("flac.svg"), b"x").unwrap();
        let skin_s = skin.to_string_lossy().into_owned();
        let plugin_s = plugin.to_string_lossy().into_owned();
        assert!(resolve_icon("flac", "flac", &skin_s, &plugin_s).ends_with("skin/flac.png"));
        assert!(
            resolve_icon("youtube", "youtube", &skin_s, &plugin_s).ends_with("plugin/YouTube.svg")
        );
        assert_eq!(resolve_icon("", "", &skin_s, &plugin_s), "");
        // A theme's icon for web radio under the type's own name, where it
        // has none under the key: taken before the player's set.
        std::fs::write(plugin.join("radio.svg"), b"<svg/>").unwrap();
        assert!(resolve_icon("radio", "webradio", &skin_s, &plugin_s).ends_with("plugin/radio.svg"));
        std::fs::write(skin.join("webradio.png"), b"x").unwrap();
        assert!(
            resolve_icon("radio", "webradio", &skin_s, &plugin_s).ends_with("skin/webradio.png")
        );
        // The key's file wins where a theme has both.
        std::fs::write(skin.join("radio.png"), b"x").unwrap();
        assert!(resolve_icon("radio", "webradio", &skin_s, &plugin_s).ends_with("skin/radio.png"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn art_on_the_player_is_fetched_from_the_player() {
        assert_eq!(
            art_url("/albumart?web=a/b/large"),
            "http://127.0.0.1:3000/albumart?web=a/b/large"
        );
        assert_eq!(
            art_url("https://img.example/cover.jpg"),
            "https://img.example/cover.jpg"
        );
        assert_ne!(fnv1a("a"), fnv1a("b"));
        assert_eq!(fnv1a("cover"), fnv1a("cover"));
    }
}

#[cfg(test)]
mod browse_tests {
    use super::*;

    /// An answer a display makes itself to the `themes` ask is held as the
    /// player's is and replaces it; an item of it that names no address
    /// keeps the file it came with, the same between frames.
    #[test]
    fn a_displays_own_themes_answer_is_held_and_keeps_the_files_it_came_with() {
        let mut source = TapSource::new(8, 1.0).without_player();
        assert!(source.poll().themes.is_none());
        source.push_event(
            decode_event(br#"{"kind":"themes","title":"Themes","folder":"","serial":3,"items":[{"title":"gold","folder":"1280x720_gold","on_show":true}]}"#)
                .unwrap(),
        );
        let theirs = source.poll().themes.expect("the player's answer");
        assert_eq!((theirs.serial, theirs.items.len()), (3, 1));
        source.answer_themes(lead::Themes {
            title: "Themes".into(),
            folder: String::new(),
            serial: 4,
            items: vec![
                lead::ThemeItem {
                    title: "wide".into(),
                    folder: "1280x400_wide".into(),
                    art_file: "/cache/1280x400_wide/a.thumb.png".into(),
                    ..Default::default()
                },
                lead::ThemeItem {
                    title: "bare".into(),
                    folder: "1280x400_bare".into(),
                    ..Default::default()
                },
            ],
            modes: Vec::new(),
        });
        let ours = source.poll().themes.expect("this display's answer");
        assert_eq!(ours.serial, 4, "it stands in the player's place");
        assert_eq!(ours.items[0].art_file, "/cache/1280x400_wide/a.thumb.png");
        assert_eq!(ours.items[1].art_file, "", "none came, none is made up");
        let again = source.poll().themes.unwrap();
        assert!(
            std::sync::Arc::ptr_eq(&ours, &again),
            "the same answer between frames"
        );
    }

    /// A browse answer reaches the snapshot as the player gave it, the
    /// same between frames, replaced by the next answer; an item without
    /// a cover of its own has no file, and the snapshot carries none
    /// until an answer came.
    #[test]
    fn a_browse_answer_reaches_the_input_and_stays_until_the_next() {
        let mut source = TapSource::new(8, 1.0).without_player();
        assert!(source.poll().browse.is_none());
        source.push_event(
            decode_event(br#"{"kind":"browse","uri":"","title":"Browse","serial":1,"items":[{"title":"Music Library","icon":"music","uri":"music-library","service":"mpd","type":"source"},{"title":"Web Radio","icon":"radio","uri":"radio","service":"webradio","type":"source"}]}"#)
                .unwrap(),
        );
        let input = source.poll();
        let browse = input.browse.as_ref().expect("an answer");
        assert_eq!(browse.serial, 1);
        assert_eq!(browse.items.len(), 2);
        assert_eq!(browse.items[0].icon, "music");
        assert_eq!(browse.items[0].art_file, "");
        let again = source.poll();
        assert!(
            std::sync::Arc::ptr_eq(browse, again.browse.as_ref().unwrap()),
            "the same answer between frames"
        );
        source.push_event(
            decode_event(br#"{"kind":"browse","uri":"radio","title":"Web Radio","serial":2,"items":[{"title":"Top 500","icon":"star","uri":"radio/top500","service":"webradio","type":"radio-category"}]}"#)
                .unwrap(),
        );
        let next = source.poll();
        assert_eq!(next.browse.as_ref().unwrap().serial, 2);
        assert_eq!(next.browse.as_ref().unwrap().items[0].title, "Top 500");
    }

    /// The face's dates follow the player's language from its config
    /// line, unless the host set a language of its own (a remote's
    /// setting), which the line then does not move.
    #[test]
    fn a_hosts_own_language_holds_against_the_players_config_line() {
        let line = br#"{"kind":"config","version":"7","theme":"t","meter":"m","language":"fr","playHere":false}"#;
        let mut source = TapSource::new(8, 1.0).without_player();
        assert_eq!(source.language(), "");
        source.push_event(decode_event(line).unwrap());
        assert_eq!(
            source.poll().language,
            "fr",
            "the player's, with nothing set"
        );
        let mut own = TapSource::new(8, 1.0).without_player().with_language("de");
        assert_eq!(own.language(), "de");
        own.push_event(decode_event(line).unwrap());
        assert_eq!(own.poll().language, "de", "the host's own stands");
        let mut cleared = TapSource::new(8, 1.0).without_player().with_language("  ");
        cleared.push_event(decode_event(line).unwrap());
        assert_eq!(cleared.poll().language, "fr", "nothing set is the player's");
    }

    /// A remote display that shows from what it kept while its player
    /// cannot be reached: its source has no player behind it.
    #[test]
    fn a_source_with_no_player_behind_it_says_that_nothing_plays_and_sends_nothing() {
        let mut source = TapSource::away().with_language("de");
        assert!(!source.channel_connected());
        assert!(
            !source.command(&Command::new("toggle")),
            "a command has nowhere to go, and says so"
        );
        for _ in 0..3 {
            let input = source.poll();
            assert_eq!(
                input.metadata.status, "",
                "nothing plays as far as it knows"
            );
            assert_eq!(input.metadata.title, "");
            assert!(input.weather.is_none(), "nothing was heard of the player");
            assert_eq!(input.language, "de", "the dates in the language kept");
            assert!(input.away, "and it says that its player is away");
        }
        assert_eq!(source.hop_stats(), (0, 0), "nothing measured");
        assert!(!source.channel_connected());
    }

    /// A host that loses its link to a player that was playing: a remote
    /// says so itself, a page with a line of its own.
    #[test]
    fn a_host_without_its_link_says_that_nothing_plays_until_the_link_is_back() {
        let state = br#"{"kind":"state","state":{"status":"play","title":"A track","artist":"An artist","volume":40}}"#;
        let line = |away: bool| format!(r#"{{"kind":"away","away":{away}}}"#);
        let mut source = TapSource::new(8, 1.0).without_player();
        source.push_event(decode_event(state).unwrap());
        let input = source.poll();
        assert_eq!(input.metadata.status, "play");
        assert_eq!(input.metadata.title, "A track");
        assert!(!input.away, "a source says nothing of a link by itself");
        // A remote's word.
        source.set_away(true);
        for _ in 0..2 {
            let input = source.poll();
            assert!(input.away);
            assert_eq!(input.metadata.status, "", "a track of then, not of now");
            assert_eq!(input.metadata.title, "");
            assert_eq!(input.metadata, lead::Metadata::default());
        }
        // The link is back and the player has said nothing new yet: what
        // was last heard of it stands until it does.
        source.set_away(false);
        let input = source.poll();
        assert!(!input.away);
        assert_eq!(input.metadata.title, "A track");
        // A page's word, by its line, and the player's state on its return.
        source.push_event(decode_event(line(true).as_bytes()).unwrap());
        let input = source.poll();
        assert!(input.away);
        assert_eq!(input.metadata.status, "");
        source.push_event(decode_event(line(false).as_bytes()).unwrap());
        source.push_event(
            decode_event(br#"{"kind":"state","state":{"status":"stop","title":""}}"#).unwrap(),
        );
        let input = source.poll();
        assert!(!input.away);
        assert_eq!(input.metadata.status, "stop");
    }
}

#[cfg(test)]
mod forecast_tests {
    use super::*;

    fn forecast(until: Option<i64>) -> Event {
        let until = until.map_or(String::new(), |at| format!(r#","until":{at}"#));
        decode_event(
            format!(
                r#"{{"kind":"weather","place":"Krakow","unit":"C","now":13.6,"code":3,"day":true,"today":61,"low":8.9,"high":17.2,"at":1760000000{until}}}"#
            )
            .as_bytes(),
        )
        .unwrap()
    }

    /// A face is handed a reading while it holds and not beyond: the
    /// plugin says the moment it ends, and the display lets go of it by
    /// its own clock, with no further word from the plugin. A reading from
    /// a plugin that does not say its end is shown until that plugin
    /// clears it, as ever.
    #[test]
    fn a_reading_is_handed_to_a_face_until_the_moment_the_plugin_said_it_ends() {
        let now = wall_s();
        let mut source = TapSource::new(8, 1.0).without_player();
        assert!(source.poll().weather.is_none(), "no word yet");
        source.push_event(forecast(Some(now + 3600)));
        let shown = source.poll().weather.expect("it holds for an hour yet");
        assert_eq!((shown.high, shown.until), (17.2, now + 3600));
        assert!(source.poll().weather.is_some(), "and at the next frame");
        // Its end has passed: nothing is handed on, though no word came.
        source.push_event(forecast(Some(now - 1)));
        assert!(source.poll().weather.is_none(), "over a second ago");
        assert!(source.poll().weather.is_none(), "and it stays away");
        // A fresh reading brings the forecast back.
        source.push_event(forecast(Some(now + 3 * 3600)));
        assert!(source.poll().weather.is_some());
        // The plugin's own clearing word is taken as ever.
        source.push_event(decode_event(br#"{"kind":"weather","off":true}"#).unwrap());
        assert!(source.poll().weather.is_none());
        // A plugin that does not say the end: shown until it clears it.
        source.push_event(forecast(None));
        let old = source.poll().weather.expect("shown as ever");
        assert_eq!(old.until, 0);
    }

    fn reading(until: i64) -> lead::Weather {
        let Event::Weather(Some(reading), _) = forecast(Some(until)) else {
            panic!("a forecast line");
        };
        reading
    }

    /// A session begun while the player cannot be reached is handed the
    /// reading its host kept of the player: a face has it while it holds
    /// by this display's clock and not beyond, as with one the player
    /// said, and with the player away all the while.
    #[test]
    fn a_reading_kept_of_the_player_is_handed_to_a_face_while_it_holds() {
        let now = wall_s();
        let mut source = TapSource::away().with_weather(reading(now + 3600));
        let input = source.poll();
        assert!(input.away, "no player behind this session");
        let shown = input
            .weather
            .expect("the kept reading holds for an hour yet");
        assert_eq!((shown.place.as_str(), shown.until), ("Krakow", now + 3600));
        assert_eq!(
            source.weather_held().map(|held| held.until),
            Some(now + 3600)
        );
        // One whose end has passed is held and not handed on.
        let mut source = TapSource::away().with_weather(reading(now - 1));
        assert!(source.poll().weather.is_none(), "over a second ago");
        assert!(source.poll().weather.is_none(), "and it stays away");
        assert_eq!(source.weather_held().map(|held| held.until), Some(now - 1));
        // None kept: none held, none shown.
        let mut source = TapSource::away();
        assert!(source.poll().weather.is_none());
        assert!(source.weather_held().is_none());
    }

    /// What a host keeps for a later start is the player's own word of
    /// this session: nothing until the player has said one, then its
    /// last, a reading or that there is none. A reading the session began
    /// with is not that word, and the player's first word stands in its
    /// place.
    #[test]
    fn the_players_word_on_the_forecast_is_told_apart_from_a_reading_kept() {
        let now = wall_s();
        let mut source = TapSource::new(8, 1.0).without_player();
        assert_eq!(
            source.weather_word(),
            None,
            "the player has said nothing yet"
        );
        source.push_event(forecast(Some(now + 3600)));
        source.poll();
        assert_eq!(
            source
                .weather_word()
                .map(|word| word.map(|held| held.until)),
            Some(Some(now + 3600))
        );
        // Over by this display's clock: still the player's last word.
        source.push_event(forecast(Some(now - 1)));
        assert!(source.poll().weather.is_none());
        assert_eq!(
            source
                .weather_word()
                .map(|word| word.map(|held| held.until)),
            Some(Some(now - 1))
        );
        // The player says there is none: that is its word.
        source.push_event(decode_event(br#"{"kind":"weather","off":true}"#).unwrap());
        source.poll();
        assert_eq!(source.weather_word(), Some(None));
        // A kept reading is shown and is not the player's word; the
        // player's first word takes its place.
        let mut source = TapSource::new(8, 1.0)
            .without_player()
            .with_weather(reading(now + 3600));
        assert!(source.poll().weather.is_some());
        assert_eq!(
            source.weather_word(),
            None,
            "kept, not said in this session"
        );
        source.push_event(decode_event(br#"{"kind":"weather","off":true}"#).unwrap());
        assert!(source.poll().weather.is_none(), "the player's word stands");
        assert_eq!(source.weather_word(), Some(None));
    }

    /// The player's word on where the forecast's place is: nothing until
    /// it has said its word on the forecast, then the place its last line
    /// named or that it named none. A reading the host read itself is
    /// shown as one the player said, changes nothing of the place, and
    /// gives way to the player's next word.
    #[test]
    fn the_place_is_the_players_word_and_a_reading_of_the_hosts_own_is_shown_until_its_next() {
        let now = wall_s();
        let mut source = TapSource::new(8, 1.0).without_player();
        assert_eq!(source.weather_place(), None, "no word yet");
        source.push_event(forecast(Some(now + 3600)));
        source.poll();
        assert_eq!(
            source.weather_place(),
            Some(None),
            "a player that names no position"
        );
        let line = format!(
            r#"{{"kind":"weather","off":true,"place":"Oslo","unit":"F","latitude":59.9139,"longitude":10.7522,"until":{}}}"#,
            now + 3600
        );
        source.push_event(decode_event(line.as_bytes()).unwrap());
        assert!(source.poll().weather.is_none(), "none to show");
        let place = source
            .weather_place()
            .flatten()
            .cloned()
            .expect("the place still set");
        assert_eq!(
            (
                place.name.as_str(),
                place.unit.as_str(),
                place.latitude,
                place.longitude
            ),
            ("Oslo", "F", 59.9139, 10.7522)
        );
        // The host reads one itself: shown, held, and the place as it was.
        source.own_weather(reading(now + 7200));
        assert_eq!(
            source.poll().weather.map(|shown| shown.until),
            Some(now + 7200)
        );
        assert_eq!(
            source.weather_held().map(|held| held.until),
            Some(now + 7200)
        );
        assert_eq!(source.weather_place().flatten(), Some(&place));
        // One of the host's own that is over is let go of like any other.
        source.own_weather(reading(now - 1));
        assert!(source.poll().weather.is_none());
        // The player's next word stands over it: here that the forecast is off.
        source.own_weather(reading(now + 7200));
        source.push_event(decode_event(br#"{"kind":"weather","off":true}"#).unwrap());
        assert!(source.poll().weather.is_none());
        assert_eq!(source.weather_place(), Some(None), "off: no place");
    }
}

#[cfg(test)]
mod favourite_tests {
    use super::*;

    /// The player's word on the favourites reaches the snapshot as the
    /// playing track's flag: on when it names that track, off when it
    /// names another or says no, and off again at a change of track until
    /// the player speaks of the new one.
    #[test]
    fn the_favourite_word_is_the_playing_tracks_alone() {
        let mut source = TapSource::new(8, 1.0).without_player();
        source.push_event(
            decode_event(
                br#"{"kind":"state","state":{"status":"play","title":"Two","uri":"mnt/x/2.flac"}}"#,
            )
            .unwrap(),
        );
        assert!(!source.poll().metadata.favourite, "no word yet");
        source.push_event(
            decode_event(br#"{"kind":"favourite","uri":"mnt/x/2.flac","on":true}"#).unwrap(),
        );
        assert!(
            source.poll().metadata.favourite,
            "the word names the playing track"
        );
        source.push_event(
            decode_event(br#"{"kind":"favourite","uri":"mnt/x/9.flac","on":true}"#).unwrap(),
        );
        assert!(
            !source.poll().metadata.favourite,
            "another track's word is not this one's"
        );
        source.push_event(
            decode_event(br#"{"kind":"favourite","uri":"mnt/x/2.flac","on":true}"#).unwrap(),
        );
        assert!(source.poll().metadata.favourite);
        source.push_event(
            decode_event(
                br#"{"kind":"state","state":{"status":"play","title":"Three","uri":"mnt/x/3.flac"}}"#,
            )
            .unwrap(),
        );
        assert!(
            !source.poll().metadata.favourite,
            "a new track, until the player speaks of it"
        );
        source.push_event(
            decode_event(br#"{"kind":"favourite","uri":"mnt/x/3.flac","on":false}"#).unwrap(),
        );
        assert!(!source.poll().metadata.favourite);
    }
}

#[cfg(test)]
mod queue_entries_tests {
    use super::*;

    /// The player's queue reaches the input as entries, every track, made
    /// again when a queue line comes, with the playing track's place from
    /// the state; without a queue the input carries none.
    #[test]
    fn the_queue_reaches_the_input_as_entries_with_the_playing_place() {
        let mut source = TapSource::new(8, 1.0).without_player();
        let input = source.poll();
        assert!(input.queue.is_empty());
        assert_eq!(input.queue_position, None);
        source.push_event(
            decode_event(br#"{"kind":"queue","items":[{"name":"One","artist":"A","album":"X","duration":100,"uri":"mnt/x/1.flac","albumart":"/a1"},{"name":"Two","artist":"B","duration":200,"uri":"mnt/x/2.flac"}]}"#).unwrap(),
        );
        source.push_event(
            decode_event(br#"{"kind":"state","state":{"status":"play","title":"Two","artist":"B","uri":"mnt/x/2.flac","position":1}}"#).unwrap(),
        );
        let input = source.poll();
        assert_eq!(input.queue.len(), 2);
        assert_eq!(input.queue[0].title, "One");
        assert_eq!(input.queue[0].album, "X");
        assert_eq!(input.queue[0].duration, 100.0);
        assert_eq!(input.queue[0].albumart, "/a1");
        assert_eq!(input.queue[1].title, "Two");
        assert_eq!(input.queue[1].uri, "mnt/x/2.flac");
        assert_eq!(input.queue_position, Some(1));
        let again = source.poll();
        assert!(
            std::sync::Arc::ptr_eq(&input.queue, &again.queue),
            "the same entries between frames"
        );
        source.push_event(
            decode_event(br#"{"kind":"queue","items":[{"name":"Three","uri":"mnt/x/3.flac"}]}"#)
                .unwrap(),
        );
        let third = source.poll();
        assert_eq!(third.queue.len(), 1);
        assert!(
            !std::sync::Arc::ptr_eq(&input.queue, &third.queue),
            "made again at a queue line"
        );
    }
}

#[cfg(test)]
mod asked_beside_tests {
    use super::*;

    /// A display with no channel that asks its player itself.
    fn asking(state: fn() -> NowPlaying, queue: fn() -> Vec<AskedTrack>) -> TapSource {
        let mut source = TapSource::new(8, 1.0);
        source.channel = None;
        source.ask_state = state;
        source.ask_queue = queue;
        source
    }

    fn playing(title: &str) -> NowPlaying {
        NowPlaying {
            title: title.to_string(),
            status: "play".to_string(),
            has_position: true,
            ..NowPlaying::default()
        }
    }

    fn no_queue() -> Vec<AskedTrack> {
        Vec::new()
    }

    /// A player that is switched off: every ask of it waits its whole
    /// time. Until 0.11.84 the poll asked in place, whenever the plugin's
    /// channel was gone, and a remote whose player was off drew one or two
    /// frames a second.
    #[test]
    fn a_player_slow_to_answer_never_holds_the_poll() {
        fn slow() -> NowPlaying {
            thread::sleep(Duration::from_millis(900));
            playing("Late")
        }
        let mut source = asking(slow, no_queue);
        // The first answer of a run is waited for, and no longer than that.
        let started = Moment::now();
        assert_eq!(source.poll().metadata.title, "");
        let first = started.elapsed();
        assert!(
            first >= FIRST_ANSWER && first < Duration::from_millis(700),
            "the first poll took {first:?}"
        );
        // From then on a poll takes what has come and waits for nothing.
        let started = Moment::now();
        for _ in 0..30 {
            assert_eq!(source.poll().metadata.title, "");
        }
        assert!(
            started.elapsed() < Duration::from_millis(300),
            "thirty polls took {:?} while the player was being asked",
            started.elapsed()
        );
        // The answer is taken when it has come.
        let started = Moment::now();
        let mut title = String::new();
        while title.is_empty() && started.elapsed() < Duration::from_secs(5) {
            thread::sleep(Duration::from_millis(10));
            title = source.poll().metadata.title;
        }
        assert_eq!(title, "Late");
    }

    /// A display that heard its player by the channel has a picture to
    /// paint from: when the channel goes, the first ask of the player holds
    /// no frame. Until 0.11.89 it was waited for like the first of all,
    /// and a remote stood still for a third of a second as its player went.
    #[test]
    fn the_first_ask_of_a_player_already_heard_holds_no_frame() {
        fn slow() -> NowPlaying {
            thread::sleep(Duration::from_millis(900));
            playing("Late")
        }
        let mut source = asking(slow, no_queue);
        source.push_event(
            decode_event(br#"{"kind":"state","state":{"status":"play","title":"Heard"}}"#).unwrap(),
        );
        assert_eq!(source.poll().metadata.title, "Heard");
        // The channel is gone and the state old enough to ask after.
        source.metadata_every = Some(Duration::ZERO);
        let started = Moment::now();
        assert_eq!(source.poll().metadata.title, "Heard");
        assert!(
            started.elapsed() < FIRST_ANSWER / 2,
            "the poll that began the ask took {:?}",
            started.elapsed()
        );
        // The answer is taken when it has come, as ever.
        let started = Moment::now();
        let mut title = String::from("Heard");
        while title == "Heard" && started.elapsed() < Duration::from_secs(5) {
            thread::sleep(Duration::from_millis(10));
            title = source.poll().metadata.title;
        }
        assert_eq!(title, "Late");
    }

    /// Where the player answers at once, the first frame has what plays
    /// and the line of the next track, as when the poll asked in place.
    #[test]
    fn the_first_poll_has_the_state_and_the_next_track_of_a_player_that_answers() {
        fn state() -> NowPlaying {
            playing("First")
        }
        fn queue() -> Vec<AskedTrack> {
            asked_tracks(
                r#"[{"title":"First","duration":100},{"name":"Second","artist":"A","album":"B","duration":50.5}]"#,
            )
        }
        let mut source = asking(state, queue);
        source.wants_next = true;
        source.queue_mode = true;
        let input = source.poll();
        assert_eq!(input.metadata.title, "First");
        assert_eq!(
            (
                input.metadata.next_title.as_str(),
                input.metadata.next_artist.as_str(),
                input.metadata.next_album.as_str()
            ),
            ("Second", "A", "B"),
            "the next track, by its name where it has no title"
        );
        assert_eq!(
            (input.metadata.queue_before_s, input.metadata.queue_total_s),
            (0.0, 150.5),
            "the queue's progress from the same answer"
        );
    }

    /// A state the plugin pushes while the player is being asked stands:
    /// the answer still on its way is of before it.
    #[test]
    fn an_answer_on_its_way_is_let_go_of_when_a_state_is_pushed() {
        fn slow() -> NowPlaying {
            thread::sleep(Duration::from_millis(500));
            playing("Asked")
        }
        let mut source = asking(slow, no_queue);
        assert_eq!(source.poll().metadata.title, "", "still being asked");
        source.push_event(
            decode_event(br#"{"kind":"state","state":{"status":"play","title":"Pushed"}}"#)
                .unwrap(),
        );
        assert_eq!(source.poll().metadata.title, "Pushed");
        thread::sleep(Duration::from_millis(400));
        assert_eq!(
            source.poll().metadata.title,
            "Pushed",
            "the answer that came meanwhile is not taken"
        );
    }

    /// A host that hands the plugin's words over itself asks the player
    /// nothing, the queue included.
    #[test]
    fn a_host_without_a_player_asks_nothing() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static ASKED: AtomicUsize = AtomicUsize::new(0);
        fn never() -> NowPlaying {
            ASKED.fetch_add(1, Ordering::AcqRel);
            NowPlaying::default()
        }
        fn never_queue() -> Vec<AskedTrack> {
            ASKED.fetch_add(1, Ordering::AcqRel);
            Vec::new()
        }
        let mut source = asking(never, never_queue).without_player();
        source.wants_next = true;
        source.queue_mode = true;
        source.push_event(
            decode_event(br#"{"kind":"state","state":{"status":"play","title":"T"}}"#).unwrap(),
        );
        for _ in 0..3 {
            let input = source.poll();
            assert_eq!(input.metadata.title, "T");
            assert_eq!(input.metadata.next_title, "");
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(ASKED.load(Ordering::Acquire), 0, "the player was asked");
    }

    #[test]
    fn the_players_own_queue_is_read_as_a_list_or_under_its_key() {
        let bare = asked_tracks(r#"[{"title":" One ","artist":"A","album":"B","duration":61}]"#);
        assert_eq!(
            bare,
            vec![AskedTrack {
                title: "One".into(),
                artist: "A".into(),
                album: "B".into(),
                duration: 61.0
            }]
        );
        let keyed =
            asked_tracks(r#"{"queue":[{"name":"Radio"},{"title":"","name":"N","duration":-3}]}"#);
        assert_eq!(keyed.len(), 2);
        assert_eq!(keyed[0].title, "Radio", "the name where there is no title");
        assert_eq!((keyed[1].title.as_str(), keyed[1].duration), ("N", 0.0));
        assert!(asked_tracks("not an answer").is_empty());
        assert!(asked_tracks(r#"{"queue":null}"#).is_empty());
    }
}
