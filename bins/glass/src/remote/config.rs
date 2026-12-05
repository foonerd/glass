//! What a remote display is set to: the players it knows and the one it
//! shows, how it follows the player's theme or keeps its own, how its
//! window sits, and its gain. Kept as one JSON file, changed from the
//! remote's own page while it runs.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const CONFIG_VERSION: u32 = 1;
pub const DEFAULT_PAGE_PORT: u16 = 5583;
pub const MAX_GAIN_DB: f32 = 12.0;

/// A player this remote knows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Player {
    /// Host name or address, as typed or as discovered.
    pub host: String,
    #[serde(default = "default_manager_port")]
    pub manager_port: u16,
    /// A name for the list, the player's own when discovered.
    #[serde(default)]
    pub name: String,
    /// The theme this remote shows of this player.
    #[serde(default)]
    pub theme: ThemeChoice,
    /// What this remote had under each of the other ways to take a theme,
    /// so a change of the way and back finds it again.
    #[serde(default, skip_serializing_if = "Kept::is_empty")]
    pub theme_kept: Kept,
}

/// The theme choice last left behind under each way to take a theme:
/// following the player (whether its meter is shown too), an own theme of
/// the player's, a theme from this machine's folder. One setting holds the
/// way in force; without these a change from an own theme to the player's
/// and back would have lost the own theme and its meters.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow: Option<ThemeChoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<ThemeChoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local: Option<ThemeChoice>,
}

impl Kept {
    pub fn is_empty(&self) -> bool {
        self.follow.is_none() && self.own.is_none() && self.local.is_none()
    }

    /// Keep a choice under its own way.
    pub fn keep(&mut self, choice: &ThemeChoice) {
        let slot = match choice {
            ThemeChoice::Follow { .. } => &mut self.follow,
            ThemeChoice::Own { .. } => &mut self.own,
            ThemeChoice::Local { .. } => &mut self.local,
        };
        *slot = Some(choice.clone());
    }

    /// Each slot holds a choice of its own way, or nothing: a file edited
    /// by hand may say otherwise.
    fn tidy(&mut self) {
        self.follow
            .take_if(|c| !matches!(c, ThemeChoice::Follow { .. }));
        self.own.take_if(|c| !matches!(c, ThemeChoice::Own { .. }));
        self.local
            .take_if(|c| !matches!(c, ThemeChoice::Local { .. }));
    }
}

fn default_manager_port() -> u16 {
    intake::remote::DEFAULT_MANAGER_PORT
}

/// Follow the player's theme and meter, or keep one of the player's
/// themes as this remote's own, with its own meter choice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "lowercase")]
pub enum ThemeChoice {
    Follow {
        /// Show the meter the player shows, rather than rolling one of
        /// this remote's own under a random or list selection.
        #[serde(default = "default_true")]
        same_meter: bool,
    },
    Own {
        folder: String,
        #[serde(default)]
        meter: MeterChoice,
    },
    /// A theme from the folder on this machine the configuration names
    /// (`themes_dir`): a disk of this machine's, or a share mounted here.
    Local {
        folder: String,
        #[serde(default)]
        meter: MeterChoice,
    },
}

/// Which meters of an own theme show, and how they move on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "select", rename_all = "lowercase")]
pub enum MeterChoice {
    Random {
        #[serde(default = "default_interval")]
        interval_s: u32,
        #[serde(default)]
        on_title: bool,
    },
    List {
        names: Vec<String>,
        #[serde(default = "default_interval")]
        interval_s: u32,
        #[serde(default)]
        on_title: bool,
    },
    Single {
        name: String,
    },
}

fn default_interval() -> u32 {
    60
}

impl Default for ThemeChoice {
    fn default() -> Self {
        ThemeChoice::Follow { same_meter: true }
    }
}

impl Default for MeterChoice {
    fn default() -> Self {
        MeterChoice::Random {
            interval_s: default_interval(),
            on_title: false,
        }
    }
}

impl MeterChoice {
    /// The configuration's `meter` value: a name, a list, or `random`.
    pub fn meter_value(&self) -> String {
        match self {
            MeterChoice::Random { .. } => "random".to_string(),
            MeterChoice::List { names, .. } => names.join(","),
            MeterChoice::Single { name } => name.clone(),
        }
    }

    pub fn interval_s(&self) -> u32 {
        match self {
            MeterChoice::Random { interval_s, .. } | MeterChoice::List { interval_s, .. } => {
                (*interval_s).clamp(15, 1000)
            }
            MeterChoice::Single { .. } => default_interval(),
        }
    }

    pub fn on_title(&self) -> bool {
        match self {
            MeterChoice::Random { on_title, .. } | MeterChoice::List { on_title, .. } => *on_title,
            MeterChoice::Single { .. } => false,
        }
    }
}

/// The folders a themes folder on this machine resolves to: the theme
/// folders, and their spectrum twins. The folder may hold theme folders
/// itself, or a `templates` folder with `templates_spectrum` beside it,
/// as Glass's own data folder is laid out; a `templates` folder named
/// directly finds its twins beside it.
pub fn local_roots(dir: &str) -> (PathBuf, PathBuf) {
    let dir = PathBuf::from(dir.trim());
    if dir.join("templates").is_dir() {
        (dir.join("templates"), dir.join("templates_spectrum"))
    } else if dir.file_name().is_some_and(|n| n == "templates") {
        let beside = dir.parent().map(Path::to_path_buf).unwrap_or_default();
        (dir.clone(), beside.join("templates_spectrum"))
    } else {
        let twins = dir.join("templates_spectrum");
        (dir, twins)
    }
}

/// A theme folder found on this machine.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LocalTheme {
    pub folder: String,
    /// The meters, by section name of `meters.txt`.
    pub meters: Vec<String>,
    /// Whether a spectrum twin exists.
    pub spectrum: bool,
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// Why the theme's text could not be read, where it could not: a
    /// folder listed whose files this program may not open, as on Android
    /// without access to the device's files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
    /// Whether that is the system keeping the file from this program.
    #[serde(skip)]
    pub denied: bool,
}

/// A themes folder on this machine that could not be read: the place with
/// the system's words for it, and whether the system keeps the folder from
/// this program, which is another matter than a folder that is not there.
#[derive(Clone, Debug, PartialEq)]
pub struct Unread {
    pub text: String,
    pub denied: bool,
}

impl Unread {
    pub fn of(path: &Path, e: &std::io::Error) -> Self {
        Unread {
            text: format!("{}: {e}", path.display()),
            denied: e.kind() == std::io::ErrorKind::PermissionDenied,
        }
    }
}

impl std::fmt::Display for Unread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

/// The themes under a folder on this machine: every folder with a
/// `meters.txt`, sorted by name, with the size a `WxH` at the front of the
/// name says.
pub fn local_themes(dir: &str) -> Result<Vec<LocalTheme>, Unread> {
    let (templates, spectrum) = local_roots(dir);
    let entries = std::fs::read_dir(&templates).map_err(|e| Unread::of(&templates, &e))?;
    let mut themes = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with('.') || !path.join("meters.txt").is_file() {
            continue;
        }
        let (text, problem, denied) = match std::fs::read_to_string(path.join("meters.txt")) {
            Ok(text) => (text, None, false),
            Err(e) => (
                String::new(),
                Some(e.to_string()),
                e.kind() == std::io::ErrorKind::PermissionDenied,
            ),
        };
        let (width, height) = size_in_name(name);
        themes.push(LocalTheme {
            folder: name.to_string(),
            meters: section_names(&text),
            spectrum: spectrum.join(name).join("spectrum.txt").is_file(),
            width,
            height,
            problem,
            denied,
        });
    }
    themes.sort_by(|a, b| a.folder.cmp(&b.folder));
    Ok(themes)
}

/// The `[section]` names of a configuration text, in order, without the
/// `[current]` bookmark.
fn section_names(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter_map(|l| l.strip_prefix('[').and_then(|r| r.strip_suffix(']')))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("current"))
        .collect()
}

/// The `WxH` a theme folder's name starts with, when it does.
fn size_in_name(name: &str) -> (Option<u32>, Option<u32>) {
    let head: String = name
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == 'x')
        .collect();
    match head.split_once('x') {
        Some((w, h)) => (w.parse().ok(), h.parse().ok()),
        None => (None, None),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum WindowMode {
    #[default]
    Fullscreen,
    Windowed,
    Frameless,
}

/// Where a theme that does not fill the screen sits: the centre, an edge
/// or a corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Place {
    #[default]
    Center,
    TopLeft,
    Top,
    TopRight,
    Left,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

/// The margins a placed theme keeps off the edges, each a share of the
/// screen's shorter side in percent; the page writes all four equal
/// unless each edge is given its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Margin {
    #[serde(default)]
    pub top: u32,
    #[serde(default)]
    pub right: u32,
    #[serde(default)]
    pub bottom: u32,
    #[serde(default)]
    pub left: u32,
}

impl Margin {
    pub fn clamped(self) -> Self {
        let m = pane::MAX_MARGIN_PERCENT;
        Self {
            top: self.top.min(m),
            right: self.right.min(m),
            bottom: self.bottom.min(m),
            left: self.left.min(m),
        }
    }
}

/// What fills the screen where a smaller theme leaves it bare: what the
/// player says for its own screen, a dark colour, or the album art blurred.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BackdropChoice {
    #[default]
    Player,
    Color,
    Blur,
}

impl BackdropChoice {
    /// Whether the album art is blurred behind the theme, given the
    /// player's own word for its screen.
    pub fn wanted(self, player_says: bool) -> bool {
        match self {
            BackdropChoice::Player => player_says,
            BackdropChoice::Color => false,
            BackdropChoice::Blur => true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Display {
    #[serde(default)]
    pub mode: WindowMode,
    /// Where a windowed or frameless window goes; centred when absent.
    #[serde(default)]
    pub position: Option<(i32, i32)>,
    /// Scale the theme to the window, keeping its shape.
    #[serde(default = "default_true")]
    pub fit: bool,
    /// The theme's size on the screen as a share of its own, a tenth to
    /// 99 percent, never larger than itself; absent, pixel for pixel. A
    /// share set turns `fit` off.
    #[serde(default)]
    pub scale: Option<u32>,
    /// Where the theme sits when it does not fill the screen.
    #[serde(default)]
    pub place: Place,
    /// How far the theme keeps off the edges its place puts it against,
    /// each a share of the screen's shorter side, 0 to 25 percent.
    #[serde(default)]
    pub margin: Margin,
    /// What fills the screen where the theme leaves it bare.
    #[serde(default)]
    pub backdrop: BackdropChoice,
    /// A frame rate of this remote's own; the player's when absent.
    #[serde(default)]
    pub fps: Option<u32>,
    /// The screen the window opens on, by the system's count from 0.
    #[serde(default)]
    pub monitor: u32,
}

fn default_true() -> bool {
    true
}

impl Default for Display {
    fn default() -> Self {
        Self {
            mode: WindowMode::Fullscreen,
            position: None,
            fit: true,
            scale: None,
            place: Place::Center,
            margin: Margin::default(),
            backdrop: BackdropChoice::Player,
            fps: None,
            monitor: 0,
        }
    }
}

/// The remote's configuration.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RemoteConfig {
    #[serde(default = "default_version")]
    pub version: u32,
    /// How this remote shows on the player's Remotes tab.
    #[serde(default)]
    pub name: String,
    /// The players known, by an id of their own.
    #[serde(default)]
    pub players: BTreeMap<String, Player>,
    /// The one shown.
    #[serde(default)]
    pub active: Option<String>,
    #[serde(default)]
    pub display: Display,
    /// Levels scaled on this remote, in decibels, within plus or minus twelve.
    #[serde(default)]
    pub gain_db: f32,
    /// The port of this remote's own page.
    #[serde(default = "default_page_port")]
    pub page_port: u16,
    /// A folder of themes on this machine, for a player's `Local` theme
    /// choice: theme folders, or a `templates` folder with
    /// `templates_spectrum` beside it, as Glass's own data folder is laid out.
    #[serde(default)]
    pub themes_dir: Option<String>,
    /// How much this remote logs: `error`, `warn`, `info`, `verbose` or
    /// `trace`; as started (the environment, else info) when absent.
    #[serde(default)]
    pub log_level: Option<String>,
    /// The share of its height a spectrum bar may fall per frame at most,
    /// 0.5 to 0.99, on this remote; 0 shows the bars as the player sends them.
    #[serde(default)]
    pub spectrum_decay: f32,
    /// When a display that carries a face draws it over the theme. A
    /// display without one has nothing to draw, whatever this says.
    #[serde(default)]
    pub face: FaceShown,
    /// The face's bar of controls on this remote: as the player's look says
    /// (`buttons.show`), shown whatever it says, or hidden whatever it
    /// says, for a remote whose screen takes no finger or one that does
    /// while the player's does not.
    #[serde(default)]
    pub buttons: ButtonsShown,
    /// Whether this remote is offered test releases, as the player's
    /// "Offer test releases": the newest of the repository's last ten
    /// releases, a pre-release among them; off, the latest release only.
    #[serde(default)]
    pub test_releases: bool,
    /// Install from a file: an extra for a remote that cannot reach GitHub,
    /// off unless turned on. Off, the page refuses such uploads.
    #[serde(default)]
    pub upload_install: bool,
    /// The theme's way in the face's gallery: an extra, off unless turned
    /// on. On, the gallery's header on this remote names the three ways
    /// this remote takes its theme, the one in force lit, and a touch on
    /// another changes to it. Off, the gallery shows none of it and the
    /// face's word for such a change is refused.
    #[serde(default)]
    pub theme_labels: bool,
    /// The player's own page from the face's sheet: an extra, off unless
    /// turned on. On, the sheet on this remote carries a tile that opens
    /// the player's Volumio page in this machine's own browser, the one
    /// the system opens an address with. Off, the sheet shows none of it
    /// and the face's word for it is refused.
    #[serde(default)]
    pub player_page: bool,
    /// The UDP port this remote hears the player's frames on, one number a
    /// firewall rule can name; 0 lets the system choose one, as before
    /// 0.9.10. A port in use falls back to one the system chooses.
    #[serde(default = "default_frames_port")]
    pub frames_port: u16,
    /// Play here: the player's sound on this remote, through this
    /// machine's audio output, while the player serves it (its System
    /// tab's switch). Set live from the page and from the face's tile,
    /// never through Apply; kept here across runs.
    #[serde(default)]
    pub play_here: bool,
    /// The volume of that sound on this remote, 0 to 100, the player's
    /// stream being at full level.
    #[serde(default = "default_play_here_gain")]
    pub play_here_gain: u8,
    /// The language of the face's dates on this remote, by its code (`de`,
    /// `fr`, any Volumio names); empty follows the player's, as the Glass
    /// Manager's own Language setting has it.
    #[serde(default)]
    pub language: String,
    /// Play here bit-perfect on a Linux remote: an ALSA device by its name
    /// (`hw:0,0`, `hw:CARD=DAC`), opened directly at the stream's own rate
    /// and width; empty plays through the system's output. A device that
    /// cannot take a stream's shape is said, and that stream goes through
    /// the system's output.
    #[serde(default)]
    pub play_here_device: String,
    /// The movie's decoder on this remote: `own` (unless said) for the
    /// evovpeg the archive carries beside the display, `system` for the
    /// machine's own ffmpeg and ffprobe on the path.
    #[serde(default)]
    pub decoder: String,
}

fn default_frames_port() -> u16 {
    intake::remote::DEFAULT_REMOTE_FRAMES_PORT
}

pub const DEFAULT_PLAY_HERE_GAIN: u8 = 80;

fn default_play_here_gain() -> u8 {
    DEFAULT_PLAY_HERE_GAIN
}

/// When a remote that carries a face shows it: where the player's own
/// screen shows it, always, or never.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FaceShown {
    #[default]
    Follow,
    Always,
    Off,
}

/// The bar of controls on a remote: as the player's look says, shown, or
/// hidden.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ButtonsShown {
    #[default]
    Look,
    Shown,
    Hidden,
}

impl ButtonsShown {
    /// The word this remote lays over the look's `buttons.show`, or none
    /// where the look's own stands.
    pub fn over_look(self) -> Option<&'static str> {
        match self {
            ButtonsShown::Look => None,
            ButtonsShown::Shown => Some("on"),
            ButtonsShown::Hidden => Some("off"),
        }
    }
}

impl FaceShown {
    /// Whether the face is drawn, the player's screen being `owner`'s.
    pub fn shows(self, owner: &str) -> bool {
        match self {
            FaceShown::Follow => owner == "glass-evo",
            FaceShown::Always => true,
            FaceShown::Off => false,
        }
    }
}

fn default_version() -> u32 {
    CONFIG_VERSION
}
fn default_page_port() -> u16 {
    DEFAULT_PAGE_PORT
}

impl Default for RemoteConfig {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            name: String::new(),
            players: BTreeMap::new(),
            active: None,
            display: Display::default(),
            gain_db: 0.0,
            page_port: DEFAULT_PAGE_PORT,
            themes_dir: None,
            log_level: None,
            spectrum_decay: 0.0,
            face: FaceShown::default(),
            buttons: ButtonsShown::Look,
            test_releases: false,
            upload_install: false,
            theme_labels: false,
            player_page: false,
            frames_port: intake::remote::DEFAULT_REMOTE_FRAMES_PORT,
            play_here: false,
            play_here_gain: DEFAULT_PLAY_HERE_GAIN,
            language: String::new(),
            play_here_device: String::new(),
            decoder: String::new(),
        }
    }
}

impl RemoteConfig {
    /// The file, or the default when there is none or it cannot be read.
    /// What a display starts from where no settings file is there yet, an
    /// app just installed: the defaults, and for a display that carries
    /// the Glass interface the interface shown always. Who installs the
    /// build with the interface wants it on this screen, whoever holds
    /// the player's; following the player's screen is the first choice of
    /// "This remote shows", one setting away. A settings file that is
    /// there keeps what it says, and one from before the choice existed
    /// keeps following.
    pub fn first(with_face: bool) -> Self {
        let mut config = Self::default();
        if with_face {
            config.face = FaceShown::Always;
        }
        config
    }

    pub fn load(path: &Path) -> (Self, Option<String>) {
        match std::fs::read(path) {
            Ok(bytes) => match serde_json::from_slice::<RemoteConfig>(&bytes) {
                Ok(mut config) => {
                    config.tidy();
                    (config, None)
                }
                Err(err) => (
                    Self::default(),
                    Some(format!(
                        "{}: {err}; starting from the defaults",
                        path.display()
                    )),
                ),
            },
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => (Self::default(), None),
            Err(err) => (Self::default(), Some(format!("{}: {err}", path.display()))),
        }
    }

    /// Written whole, beside the file and renamed over it.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let part = path.with_extension("json.part");
        std::fs::write(&part, text).map_err(|e| format!("{}: {e}", part.display()))?;
        std::fs::rename(&part, path).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Bring what was read within bounds.
    pub fn tidy(&mut self) {
        self.version = CONFIG_VERSION;
        self.gain_db = if self.gain_db.is_finite() {
            self.gain_db.clamp(-MAX_GAIN_DB, MAX_GAIN_DB)
        } else {
            0.0
        };
        if self.page_port == 0 {
            self.page_port = DEFAULT_PAGE_PORT;
        }
        self.play_here_gain = self.play_here_gain.min(100);
        // A language code as written anywhere: letters, an underscore or a
        // dash, lower case, eight at most.
        self.language = self
            .language
            .trim()
            .to_ascii_lowercase()
            .chars()
            .filter(|c| c.is_ascii_lowercase() || *c == '_' || *c == '-')
            .take(8)
            .collect();
        // An ALSA device name as `aplay -L` lists it: printable, no
        // spaces, sixty-four characters at most.
        self.play_here_device = self
            .play_here_device
            .trim()
            .chars()
            .filter(|c| c.is_ascii_graphic())
            .take(64)
            .collect();
        self.themes_dir = self
            .themes_dir
            .take()
            .map(|d| d.trim().to_string())
            .filter(|d| !d.is_empty());
        self.log_level = self
            .log_level
            .take()
            .filter(|l| logline::Level::parse(l).is_some())
            .map(|l| l.trim().to_ascii_lowercase());
        self.spectrum_decay = if self.spectrum_decay.is_finite() && self.spectrum_decay >= 0.5 {
            self.spectrum_decay.min(0.99)
        } else {
            0.0
        };
        if let Some(fps) = self.display.fps {
            self.display.fps = Some(fps.clamp(lead::MIN_FRAME_RATE, lead::MAX_FRAME_RATE));
        }
        // A share of the theme's size: within its bounds, 100 being no
        // share at all; a share set shows the theme smaller, not fitted.
        if let Some(scale) = self.display.scale {
            let scale = scale.clamp(pane::MIN_SCALE_PERCENT, 100);
            self.display.scale = (scale < 100).then_some(scale);
            if scale < 100 {
                self.display.fit = false;
            }
        }
        self.display.margin = self.display.margin.clamped();
        self.players
            .retain(|id, p| !id.is_empty() && !p.host.trim().is_empty());
        for player in self.players.values_mut() {
            player.host = player.host.trim().to_string();
            if player.manager_port == 0 {
                player.manager_port = default_manager_port();
            }
            player.theme_kept.tidy();
        }
        if self
            .active
            .as_ref()
            .is_some_and(|id| !self.players.contains_key(id))
        {
            self.active = None;
        }
        if self.active.is_none() && self.players.len() == 1 {
            self.active = self.players.keys().next().cloned();
        }
    }

    /// Where a player's theme choice changed from `before`, the choice it
    /// had is kept under its own way. Whoever made the change, the page or
    /// the face: one rule for both, at the one place a setting is kept.
    pub fn keep_themes_of(&mut self, before: &RemoteConfig) {
        for (id, player) in &mut self.players {
            if let Some(was) = before.players.get(id) {
                if was.theme != player.theme {
                    player.theme_kept.keep(&was.theme);
                }
            }
        }
    }

    /// What is wrong with this configuration, if anything.
    pub fn check(&self) -> Result<(), String> {
        if self.page_port < 1024 {
            return Err("the page port must be 1024 or above".to_string());
        }
        if self.frames_port != 0 && self.frames_port < 1024 {
            return Err(
                "the frames port must be 1024 or above, or 0 for one the system chooses"
                    .to_string(),
            );
        }
        for (id, player) in &self.players {
            if let ThemeChoice::Local { folder, .. } = &player.theme {
                if self.themes_dir.is_none() {
                    return Err(format!(
                        "player {id} takes a theme from this machine, but no themes folder is set"
                    ));
                }
                if folder.trim().is_empty() {
                    return Err(format!(
                        "player {id}: no theme is chosen from the themes folder"
                    ));
                }
                if folder.contains(['/', '\\']) {
                    return Err(format!(
                        "player {id}: the theme is a folder name under the themes folder"
                    ));
                }
            }
        }
        for (id, player) in &self.players {
            if !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            {
                return Err(format!(
                    "player id {id:?} may hold letters, digits, - and _ only"
                ));
            }
            if player.host.trim().is_empty() {
                return Err(format!("player {id} has no host"));
            }
            if player.host.contains(['/', ' ']) || player.host.contains("://") {
                return Err(format!(
                    "player {id}: the host is a name or an address, without a scheme or a path"
                ));
            }
            if let ThemeChoice::Own { folder, meter } = &player.theme {
                if folder.trim().is_empty() {
                    return Err(format!("player {id}: an own theme needs a folder"));
                }
                match meter {
                    MeterChoice::List { names, .. } if names.is_empty() => {
                        return Err(format!("player {id}: a list needs at least one meter"));
                    }
                    MeterChoice::Single { name } if name.trim().is_empty() => {
                        return Err(format!("player {id}: one meter needs its name"));
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// The active player.
    pub fn player(&self) -> Option<(&str, &Player)> {
        let id = self.active.as_deref()?;
        self.players.get(id).map(|p| (id, p))
    }

    /// An id for a player from its host or name: lowercase, letters, digits and hyphens.
    pub fn id_for(text: &str) -> String {
        let mut id: String = text
            .trim()
            .to_ascii_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        while id.contains("--") {
            id = id.replace("--", "-");
        }
        let id = id.trim_matches('-').to_string();
        if id.is_empty() {
            "player".to_string()
        } else {
            id
        }
    }

    /// Add or replace a player and make it the active one.
    pub fn put_player(&mut self, player: Player) -> String {
        let base = Self::id_for(if player.name.is_empty() {
            &player.host
        } else {
            &player.name
        });
        let id = self
            .players
            .iter()
            .find(|(_, p)| p.host.eq_ignore_ascii_case(&player.host))
            .map(|(id, _)| id.clone())
            .unwrap_or(base);
        self.players.insert(id.clone(), player);
        self.active = Some(id.clone());
        id
    }
}

/// Where the configuration and the cache live: `--config` and `--cache`,
/// else the user's configuration and cache directories.
pub fn config_path(given: Option<&str>) -> PathBuf {
    if let Some(path) = given {
        return PathBuf::from(path);
    }
    let base = if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        PathBuf::from(xdg)
    } else if let Some(app) = std::env::var_os("APPDATA").filter(|v| !v.is_empty()) {
        PathBuf::from(app)
    } else if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        PathBuf::from(home).join(".config")
    } else {
        std::env::temp_dir()
    };
    base.join("glass-remote").join("config.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_first_start_of_the_build_with_the_interface_shows_it_always() {
        assert_eq!(RemoteConfig::first(true).face, FaceShown::Always);
        assert!(RemoteConfig::first(true).face.shows("kiosk"));
        // A display without the interface has nothing to show: as it was.
        assert_eq!(RemoteConfig::first(false).face, FaceShown::Follow);
        // Nothing else of the first settings differs from the defaults.
        let mut first = RemoteConfig::first(true);
        first.face = FaceShown::Follow;
        assert_eq!(first, RemoteConfig::default());
    }

    #[test]
    fn a_settings_file_that_is_there_keeps_what_it_says_of_the_interface() {
        let dir = std::env::temp_dir().join(format!("glass-remote-first-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        // From before the choice existed: no word of it, and it follows.
        let path = dir.join("before.json");
        std::fs::write(&path, r#"{ "name": "panel", "page_port": 5583 }"#).unwrap();
        let (config, note) = RemoteConfig::load(&path);
        assert_eq!(note, None);
        assert_eq!(config.face, FaceShown::Follow);
        // Written by any release since: its word stands, whichever it is.
        for (word, face) in [
            ("follow", FaceShown::Follow),
            ("always", FaceShown::Always),
            ("off", FaceShown::Off),
        ] {
            let path = dir.join(format!("{word}.json"));
            std::fs::write(&path, format!(r#"{{ "name": "panel", "face": "{word}" }}"#)).unwrap();
            assert_eq!(RemoteConfig::load(&path).0.face, face);
        }
        // What a first start writes is read back as written.
        let path = dir.join("first.json");
        RemoteConfig::first(true).save(&path).unwrap();
        assert_eq!(RemoteConfig::load(&path).0.face, FaceShown::Always);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn following_shows_the_same_meter_unless_told_otherwise() {
        let follow: ThemeChoice = serde_json::from_str(r#"{"mode":"follow"}"#).unwrap();
        assert_eq!(follow, ThemeChoice::Follow { same_meter: true });
        let own_meter: ThemeChoice =
            serde_json::from_str(r#"{"mode":"follow","same_meter":false}"#).unwrap();
        assert_eq!(own_meter, ThemeChoice::Follow { same_meter: false });
        assert_eq!(
            ThemeChoice::default(),
            ThemeChoice::Follow { same_meter: true }
        );
    }

    #[test]
    fn the_defaults_hold_no_player_and_the_file_round_trips() {
        let dir = std::env::temp_dir().join(format!("glass-remote-config-{}", std::process::id()));
        let path = dir.join("config.json");
        let (config, note) = RemoteConfig::load(&path);
        assert!(note.is_none());
        assert!(config.player().is_none());
        let mut config = config;
        let id = config.put_player(Player {
            host: "kitchen.local".into(),
            manager_port: 5582,
            name: "kitchen".into(),
            theme: ThemeChoice::Own {
                folder: "1280x720_x".into(),
                meter: MeterChoice::List {
                    names: vec!["gold".into(), "blue".into()],
                    interval_s: 30,
                    on_title: true,
                },
            },
            theme_kept: Default::default(),
        });
        assert_eq!(id, "kitchen");
        config.gain_db = 3.5;
        config.save(&path).unwrap();
        let (back, note) = RemoteConfig::load(&path);
        assert!(note.is_none());
        assert_eq!(back, config);
        assert_eq!(back.player().unwrap().0, "kitchen");
        if let ThemeChoice::Own { meter, .. } = &back.players["kitchen"].theme {
            assert_eq!(meter.meter_value(), "gold,blue");
            assert_eq!(meter.interval_s(), 30);
            assert!(meter.on_title());
        } else {
            panic!("own theme expected");
        }
        std::fs::write(&path, b"{ not json").unwrap();
        let (fallback, note) = RemoteConfig::load(&path);
        assert!(note.is_some());
        assert_eq!(fallback, RemoteConfig::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_face_is_shown_where_the_players_screen_shows_it_unless_said_otherwise() {
        assert!(FaceShown::Follow.shows("glass-evo"));
        assert!(!FaceShown::Follow.shows("kiosk"));
        assert!(!FaceShown::Follow.shows(""), "a player that does not say");
        assert!(FaceShown::Always.shows("kiosk") && FaceShown::Always.shows(""));
        assert!(!FaceShown::Off.shows("glass-evo"));
        // A configuration from before the setting follows the player.
        let old: RemoteConfig = serde_json::from_str(r#"{"version":1,"name":"k"}"#).unwrap();
        assert_eq!(old.face, FaceShown::Follow);
        let set: RemoteConfig = serde_json::from_str(r#"{"face":"always"}"#).unwrap();
        assert_eq!(set.face, FaceShown::Always);
        assert!(serde_json::to_string(&set)
            .unwrap()
            .contains(r#""face":"always""#));
    }

    #[test]
    fn the_language_is_a_code_as_written_anywhere() {
        let mut c = RemoteConfig {
            language: " PT_br! ".into(),
            ..Default::default()
        };
        c.tidy();
        assert_eq!(c.language, "pt_br");
        c.language = "A language name far too long".into();
        c.tidy();
        assert_eq!(c.language, "alanguag", "letters alone, eight at most");
        c.language = String::new();
        c.tidy();
        assert_eq!(c.language, "", "empty follows the player's");
    }

    #[test]
    fn tidy_and_check_keep_it_within_bounds() {
        let mut config = RemoteConfig {
            gain_db: 40.0,
            page_port: 0,
            display: Display {
                fps: Some(500),
                ..Display::default()
            },
            ..Default::default()
        };
        config.players.insert(
            "one".into(),
            Player {
                host: "  10.0.0.5 ".into(),
                manager_port: 0,
                name: String::new(),
                theme: ThemeChoice::Follow { same_meter: true },
                theme_kept: Default::default(),
            },
        );
        config.active = Some("gone".into());
        config.tidy();
        assert_eq!(config.gain_db, MAX_GAIN_DB);
        assert_eq!(config.page_port, DEFAULT_PAGE_PORT);
        assert_eq!(config.display.fps, Some(lead::MAX_FRAME_RATE));
        assert_eq!(config.players["one"].host, "10.0.0.5");
        assert_eq!(config.players["one"].manager_port, 5582);
        assert_eq!(
            config.active.as_deref(),
            Some("one"),
            "the only player becomes active"
        );
        assert!(config.check().is_ok());
        config.players.get_mut("one").unwrap().theme = ThemeChoice::Own {
            folder: String::new(),
            meter: MeterChoice::default(),
        };
        assert!(config.check().is_err());
        config.players.get_mut("one").unwrap().theme = ThemeChoice::Own {
            folder: "x".into(),
            meter: MeterChoice::List {
                names: vec![],
                interval_s: 60,
                on_title: false,
            },
        };
        assert!(config.check().is_err());
        config.players.get_mut("one").unwrap().host = "http://x".into();
        assert!(config.check().is_err());
    }

    #[test]
    fn a_share_of_the_themes_size_turns_fit_off_and_stays_within_its_bounds() {
        // The defaults: fitted, no share, centred, the player's word behind.
        let d = Display::default();
        assert!(d.fit && d.scale.is_none());
        assert_eq!(
            (d.place, d.backdrop),
            (Place::Center, BackdropChoice::Player)
        );
        // A file without the new keys reads as the defaults.
        let old: Display = serde_json::from_str(r#"{"mode":"fullscreen","fit":true}"#).unwrap();
        assert_eq!(old, Display::default());
        // The keys as the page writes them.
        let set: Display = serde_json::from_str(
            r#"{"mode":"fullscreen","fit":true,"scale":75,"place":"bottom-right","backdrop":"blur"}"#,
        )
        .unwrap();
        assert_eq!(set.scale, Some(75));
        assert_eq!(
            (set.place, set.backdrop),
            (Place::BottomRight, BackdropChoice::Blur)
        );
        let text = serde_json::to_string(&set).unwrap();
        assert!(
            text.contains("\"place\":\"bottom-right\"") && text.contains("\"backdrop\":\"blur\"")
        );
        // Tidied: a share below 100 turns fit off; 100 is no share; the bounds hold.
        let mut c = RemoteConfig {
            display: set,
            ..Default::default()
        };
        c.tidy();
        assert_eq!(c.display.scale, Some(75));
        assert!(
            !c.display.fit,
            "a share set shows the theme smaller, not fitted"
        );
        c.display.scale = Some(100);
        c.display.fit = true;
        c.tidy();
        assert_eq!(c.display.scale, None);
        assert!(c.display.fit, "100 is no share: fit stays as set");
        c.display.scale = Some(250);
        c.tidy();
        assert_eq!(c.display.scale, None);
        c.display.scale = Some(3);
        c.tidy();
        assert_eq!(c.display.scale, Some(pane::MIN_SCALE_PERCENT));
        assert!(!c.display.fit);
    }

    #[test]
    fn a_margin_reads_as_zero_when_absent_and_is_kept_within_a_quarter() {
        let old: Display = serde_json::from_str(r#"{"mode":"fullscreen"}"#).unwrap();
        assert_eq!(old.margin, Margin::default());
        let set: Display =
            serde_json::from_str(r#"{"margin":{"top":3,"right":3,"bottom":3,"left":3}}"#).unwrap();
        assert_eq!(set.margin.left, 3);
        let part: Display = serde_json::from_str(r#"{"margin":{"top":40}}"#).unwrap();
        assert_eq!((part.margin.top, part.margin.left), (40, 0));
        let mut c = RemoteConfig {
            display: part,
            ..Default::default()
        };
        c.tidy();
        assert_eq!(c.display.margin.top, pane::MAX_MARGIN_PERCENT);
        assert!(serde_json::to_string(&c.display)
            .unwrap()
            .contains("\"margin\":{\"top\":25"));
    }

    #[test]
    fn the_backdrop_follows_the_player_unless_this_remote_says_otherwise() {
        assert!(BackdropChoice::Player.wanted(true));
        assert!(!BackdropChoice::Player.wanted(false));
        assert!(!BackdropChoice::Color.wanted(true));
        assert!(BackdropChoice::Blur.wanted(false));
    }

    #[test]
    fn a_theme_choice_left_behind_is_kept_under_its_own_way() {
        let own = ThemeChoice::Own {
            folder: "1280x720_mine".into(),
            meter: MeterChoice::Single {
                name: "blue".into(),
            },
        };
        let mut before = RemoteConfig::default();
        let id = before.put_player(Player {
            host: "player.local".into(),
            manager_port: 5582,
            name: String::new(),
            theme: own.clone(),
            theme_kept: Default::default(),
        });
        // Nothing kept: the settings file reads and writes as it did.
        let text = serde_json::to_string(&before).unwrap();
        assert!(!text.contains("theme_kept"), "{text}");
        assert!(text.contains("\"theme_labels\":false"));
        assert!(text.contains("\"player_page\":false"));
        let old: RemoteConfig = serde_json::from_str(
            r#"{ "players": { "p": { "host": "player.local", "theme": { "mode": "follow" } } } }"#,
        )
        .unwrap();
        assert!(old.players["p"].theme_kept.is_empty() && !old.theme_labels);
        assert!(
            !old.player_page,
            "an extra is off in a settings file from before it"
        );
        // The way changes: what it had is kept, whoever changed it.
        let mut next = before.clone();
        next.players.get_mut(&id).unwrap().theme = ThemeChoice::Follow { same_meter: false };
        next.keep_themes_of(&before);
        assert_eq!(next.players[&id].theme_kept.own, Some(own.clone()));
        assert_eq!(next.players[&id].theme_kept.follow, None);
        // And back: the following is kept in its turn, the own one stays.
        let mut back = next.clone();
        back.players.get_mut(&id).unwrap().theme = own.clone();
        back.keep_themes_of(&next);
        let kept = &back.players[&id].theme_kept;
        assert_eq!(
            (kept.follow.clone(), kept.own.clone()),
            (
                Some(ThemeChoice::Follow { same_meter: false }),
                Some(own.clone())
            )
        );
        // A setting that did not change keeps nothing new.
        let mut same = back.clone();
        same.keep_themes_of(&back);
        assert_eq!(same.players[&id].theme_kept, back.players[&id].theme_kept);
        // It goes through the file and comes back.
        let read: RemoteConfig =
            serde_json::from_str(&serde_json::to_string(&back).unwrap()).unwrap();
        assert_eq!(read.players[&id].theme_kept, back.players[&id].theme_kept);
        // A file edited by hand: a choice under another way's name is let go.
        let mut odd = back.clone();
        odd.players.get_mut(&id).unwrap().theme_kept.local = Some(own);
        odd.tidy();
        assert_eq!(odd.players[&id].theme_kept.local, None);
        assert!(odd.players[&id].theme_kept.own.is_some());
    }

    #[test]
    fn ids_come_from_names_and_a_known_host_is_replaced() {
        assert_eq!(
            RemoteConfig::id_for("Kitchen (Ground Floor)"),
            "kitchen-ground-floor"
        );
        assert_eq!(RemoteConfig::id_for("  "), "player");
        let mut config = RemoteConfig::default();
        let a = config.put_player(Player {
            host: "kitchen.local".into(),
            manager_port: 5582,
            name: String::new(),
            theme: ThemeChoice::Follow { same_meter: true },
            theme_kept: Default::default(),
        });
        assert_eq!(a, "kitchen-local");
        let b = config.put_player(Player {
            host: "KITCHEN.local".into(),
            manager_port: 5590,
            name: "Kitchen".into(),
            theme: ThemeChoice::Follow { same_meter: true },
            theme_kept: Default::default(),
        });
        assert_eq!(b, a, "the same host keeps its id");
        assert_eq!(config.players.len(), 1);
        assert_eq!(config.players[&a].manager_port, 5590);
        let json = serde_json::to_string(&config).unwrap();
        assert!(json.contains("\"mode\":\"follow\""));
    }
}

#[cfg(test)]
mod local_tests {
    use super::*;

    #[test]
    fn a_themes_folder_on_this_machine_lists_its_themes_and_their_twins() {
        let dir = std::env::temp_dir().join(format!("glass-local-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("templates/1280x720_mine")).unwrap();
        std::fs::create_dir_all(dir.join("templates/plain/sub")).unwrap();
        std::fs::create_dir_all(dir.join("templates/.hidden")).unwrap();
        std::fs::create_dir_all(dir.join("templates_spectrum/1280x720_mine")).unwrap();
        std::fs::write(
            dir.join("templates/1280x720_mine/meters.txt"),
            "[first]\nmeter.type = circular\n\n[second]\nmeter.type = linear\n",
        )
        .unwrap();
        std::fs::write(dir.join("templates/plain/meters.txt"), "[only]\n").unwrap();
        std::fs::write(dir.join("templates/.hidden/meters.txt"), "[x]\n").unwrap();
        std::fs::write(
            dir.join("templates_spectrum/1280x720_mine/spectrum.txt"),
            "[s]\n",
        )
        .unwrap();
        // The data folder layout, the templates folder named directly, and a bare folder of themes.
        let text = dir.to_string_lossy().into_owned();
        let (templates, twins) = local_roots(&text);
        assert_eq!(templates, dir.join("templates"));
        assert_eq!(twins, dir.join("templates_spectrum"));
        let (templates, twins) = local_roots(&dir.join("templates").to_string_lossy());
        assert_eq!(templates, dir.join("templates"));
        assert_eq!(twins, dir.join("templates_spectrum"));
        let (bare, bare_twins) = local_roots("/nowhere/skins");
        assert_eq!(bare, PathBuf::from("/nowhere/skins"));
        assert_eq!(
            bare_twins,
            PathBuf::from("/nowhere/skins/templates_spectrum")
        );
        let themes = local_themes(&text).unwrap();
        assert_eq!(
            themes,
            vec![
                LocalTheme {
                    folder: "1280x720_mine".to_string(),
                    meters: vec!["first".to_string(), "second".to_string()],
                    spectrum: true,
                    width: Some(1280),
                    height: Some(720),
                    problem: None,
                    denied: false,
                },
                LocalTheme {
                    folder: "plain".to_string(),
                    meters: vec!["only".to_string()],
                    spectrum: false,
                    width: None,
                    height: None,
                    problem: None,
                    denied: false,
                },
            ]
        );
        assert!(local_themes("/nowhere/at/all").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_local_theme_needs_a_themes_folder_and_a_plain_name() {
        let mut config = RemoteConfig::default();
        config.players.insert(
            "one".to_string(),
            Player {
                host: "player".to_string(),
                manager_port: 5582,
                name: String::new(),
                theme: ThemeChoice::Local {
                    folder: "1280x720_mine".to_string(),
                    meter: MeterChoice::default(),
                },
                theme_kept: Default::default(),
            },
        );
        assert!(config.check().is_err(), "no folder set");
        config.themes_dir = Some(" /media/skins ".to_string());
        config.tidy();
        assert_eq!(config.themes_dir.as_deref(), Some("/media/skins"));
        assert!(config.check().is_ok());
        config.players.get_mut("one").unwrap().theme = ThemeChoice::Local {
            folder: "../etc".to_string(),
            meter: MeterChoice::default(),
        };
        assert_eq!(
            config.check().unwrap_err(),
            "player one: the theme is a folder name under the themes folder",
            "a path is not a folder name"
        );
        // No theme chosen is its own fault, said as that: a list that
        // could not be read leaves nothing to choose from.
        config.players.get_mut("one").unwrap().theme = ThemeChoice::Local {
            folder: " ".to_string(),
            meter: MeterChoice::default(),
        };
        assert_eq!(
            config.check().unwrap_err(),
            "player one: no theme is chosen from the themes folder"
        );
    }

    /// A folder the system keeps from this program is told from one that
    /// is not there, and so is a theme whose text it keeps: what Android
    /// does to an app without access to the device's files.
    #[cfg(unix)]
    #[test]
    fn a_folder_kept_from_this_program_is_said_to_be_denied() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("glass-denied-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("templates/1280x720_a")).unwrap();
        std::fs::create_dir_all(dir.join("templates/1280x720_b")).unwrap();
        std::fs::write(dir.join("templates/1280x720_a/meters.txt"), "[one]\n").unwrap();
        std::fs::write(dir.join("templates/1280x720_b/meters.txt"), "[two]\n").unwrap();
        let text = dir.to_string_lossy().into_owned();
        let mode = |path: &Path, bits: u32| {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(bits)).unwrap();
        };
        let gone = local_themes("/nowhere/at/all").unwrap_err();
        assert!(
            !gone.denied && gone.text.starts_with("/nowhere/at/all: "),
            "{gone:?}"
        );
        // The superuser reads whatever the modes say: nothing to tell there.
        mode(&dir.join("templates/1280x720_b/meters.txt"), 0o000);
        if std::fs::read(dir.join("templates/1280x720_b/meters.txt")).is_err() {
            let themes = local_themes(&text).unwrap();
            assert_eq!(themes.len(), 2);
            assert!(themes[0].problem.is_none() && !themes[0].denied);
            assert_eq!(themes[0].meters, vec!["one".to_string()]);
            assert!(
                themes[1].problem.is_some() && themes[1].denied,
                "{themes:?}"
            );
            assert!(themes[1].meters.is_empty());
            mode(&dir.join("templates"), 0o000);
            let kept = local_themes(&dir.join("templates").to_string_lossy()).unwrap_err();
            assert!(kept.denied, "{kept:?}");
            assert!(
                kept.text
                    .starts_with(&*dir.join("templates").to_string_lossy()),
                "{kept:?}"
            );
            mode(&dir.join("templates"), 0o755);
        }
        mode(&dir.join("templates/1280x720_b/meters.txt"), 0o644);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_log_level_and_the_decay_are_kept_within_what_they_mean() {
        let mut config = RemoteConfig {
            log_level: Some(" Verbose ".to_string()),
            spectrum_decay: 1.5,
            ..Default::default()
        };
        config.tidy();
        assert_eq!(config.log_level.as_deref(), Some("verbose"));
        assert_eq!(config.spectrum_decay, 0.99);
        config.log_level = Some("loud".to_string());
        config.spectrum_decay = 0.2;
        config.tidy();
        assert_eq!(config.log_level, None);
        assert_eq!(config.spectrum_decay, 0.0, "below the range means off");
        config.spectrum_decay = 0.9;
        config.tidy();
        assert_eq!(config.spectrum_decay, 0.9);
    }
}
