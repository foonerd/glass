//! The plugin's channel: a local socket the plugin serves, one JSON object
//! per line, or the same over TCP for a remote display. A display that
//! connects gets a greeting, then the player's state, the queue and the
//! infinity flag as the plugin last saw them, then every change as it
//! comes, and word when the configuration changes; it sends commands for the player back,
//! and a remote says who it is. Nothing here blocks the frame loop: the
//! socket is non-blocking, a poll reads what has arrived, and a remote's
//! link to its player is made by a try beside the caller, since a player
//! that is switched off answers nothing and a try waits its whole time.

use std::io::{ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
#[cfg(unix)]
use std::os::unix::net::UnixStream;
#[cfg(unix)]
use std::path::PathBuf;
use std::sync::{mpsc, Arc};
use std::time::Duration;

use lead::Moment;

use serde::Serialize;
use serde_json::Value;

/// What the plugin sent.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The plugin's greeting: the protocol it speaks and its version.
    Hello { protocol: u32, plugin: String },
    /// The player's state as the player pushes it.
    State(Value),
    /// Whether infinity playback is on.
    Infinity(bool),
    /// The configuration changed: its version, the theme on show and the meter.
    Config {
        version: String,
        theme: String,
        meter: String,
        /// The version moved only because the one meter set was stepped by
        /// hand to `meter`: a display that shows the player's meter takes
        /// the version and the meter and carries on; nothing else changed.
        stepped: bool,
        /// The player's language code, for the words a face draws.
        language: String,
        /// Whether the player serves its sound to a page (Play here).
        play_here: bool,
    },
    /// Play here as the host that draws the face does it: whether it plays
    /// the sound now and at what gain (0 to 100), and, where the host says
    /// so, whether the player serves it. A line a page makes for its own
    /// module; it never travels.
    PlayHere {
        served: Option<bool>,
        on: bool,
        gain: u8,
    },
    /// The host's word that it has no link to its player, or has one
    /// again: a page whose stream from the player fell silent. A line a
    /// page makes for its own module; it never travels. A remote display
    /// says the same to its source directly.
    Away { away: bool },
    /// The meter the player's own display shows, for remotes that follow it.
    Showing { theme: String, meter: String },
    /// A meter the player's own display is asked to show: a button pressed
    /// in a browser view, carried to the screen.
    Show { meter: String },
    /// The forecast for the place the user chose, or that there is none to
    /// show: for a face to draw. Beside it where the place is, while the
    /// player has one set and says so (from Glass 0.12.1): for a remote
    /// that asks for itself while its player cannot be reached.
    Weather(Option<lead::Weather>, Option<lead::ForecastPlace>),
    /// The player's word on the movie, for a remote display.
    Movie(lead::MovieLine),
    /// The player's word on the picture for when nothing plays, while the
    /// pictures show in turn; an empty name hands the choice back to the look.
    Picture(lead::PictureLine),
    /// The player's queue as the plugin pushes it, on connect and on every
    /// change: the tracks in order, for the next line and the queue's length.
    Queue(Vec<QueueItem>),
    /// The persist period after a stop or a pause, as the plugin times it:
    /// the mode (`countdown` or `freeze`, empty when cleared), its length
    /// in seconds and when it began (epoch milliseconds), for a display
    /// that cannot read the persist file, a browser face.
    Persist {
        mode: String,
        seconds: u32,
        started_ms: u64,
    },
    /// The plugin asks the display to calibrate its touch panel: the
    /// display shows targets, reads the fingers and reports the map.
    Calibrate { points: u32 },
    /// The plugin's answer to a remote's probe request: how many probe
    /// datagrams it sent to the remote's frames port, and where to.
    Probed { sent: u32, to: String },
    /// The player's word on the panel: its power, or a toggle of it, a
    /// brightness for a backlight, or a bare ask for the panel's state.
    Screen(ScreenRequest),
    /// The player's word on a track's standing among its favourites: the
    /// track's location and whether it is one. It follows every state, and
    /// an answer to the `favourite` command.
    Favourite { uri: String, on: bool },
    /// The player's answer to this display's `browse` or `search`
    /// command: what it lists at the location asked.
    Browse(Box<lead::Browse>),
    /// The player's word on power: whether it can go to standby, a board
    /// whose plugin put a standby handler in Volumio's hands.
    Power { standby: bool },
    /// The player asks for a picture of the screen, the window's pixels as
    /// shown, written to this path.
    Grab { path: String },
    /// The player's answer to this display's `themes` ask: the installed
    /// themes, or one theme's variants.
    Themes(Box<lead::Themes>),
}

/// What the player asks of the panel: power on or off, a toggle instead,
/// a brightness for a backlight; each absent when not asked. All absent,
/// the player asks for the state alone.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScreenRequest {
    pub power: Option<bool>,
    pub toggle: bool,
    pub brightness: Option<u32>,
    /// How long the backlight takes to reach the brightness, in
    /// milliseconds; zero is at once.
    pub fade_ms: u32,
}

/// One track of the player's queue, as the plugin's `queue` line carries it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct QueueItem {
    pub title: String,
    pub artist: String,
    pub album: String,
    /// Seconds; 0 when the player does not say.
    pub duration: f32,
    /// The track's location and its cover's, as the player reports them;
    /// empty from a plugin before 0.9.39.
    pub uri: String,
    pub albumart: String,
}

fn queue_item(item: &Value) -> QueueItem {
    let text = |key: &str| {
        item.get(key)
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let title = text("title");
    QueueItem {
        title: if title.is_empty() {
            text("name")
        } else {
            title
        },
        artist: text("artist"),
        album: text("album"),
        duration: item
            .get("duration")
            .and_then(Value::as_f64)
            .unwrap_or(0.0)
            .max(0.0) as f32,
        uri: text("uri"),
        albumart: text("albumart"),
    }
}

/// A command for the player, sent to the plugin.
#[derive(Debug, Clone, PartialEq)]
pub struct Command {
    pub name: String,
    pub value: Option<Value>,
}

#[derive(Serialize)]
struct Wire<'a> {
    kind: &'static str,
    name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<&'a Value>,
}

impl Command {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            value: None,
        }
    }

    pub fn with(name: &str, value: Value) -> Self {
        Self {
            name: name.to_string(),
            value: Some(value),
        }
    }

    /// The line the plugin reads, newline included.
    pub fn line(&self) -> String {
        let mut line = serde_json::to_string(&Wire {
            kind: "command",
            name: &self.name,
            value: self.value.as_ref(),
        })
        .unwrap_or_default();
        line.push('\n');
        line
    }
}

/// Who a remote display is, said once after connecting.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RemoteHello {
    pub id: String,
    pub name: String,
    pub release: String,
    pub screen: [u32; 2],
    /// The remote's own settings page, when it serves one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub page: String,
    /// The face the display was built with, by its name and version; left
    /// out by a display without one (the standalone remote).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub face: String,
    /// The UDP port this remote hears frames on, for the plugin's probe;
    /// left out where there is none (a display on the player itself).
    #[serde(default, skip_serializing_if = "port_is_none")]
    pub frames_port: u16,
}

fn port_is_none(port: &u16) -> bool {
    *port == 0
}

impl RemoteHello {
    /// The line the plugin reads, newline included. It says this
    /// machine's wall clock as the line is written (`clock`, seconds since
    /// 1970): a forecast is let go of by the display's own clock, so the
    /// plugin tells its user of a remote whose clock is not the player's.
    pub fn line(&self) -> String {
        let clock = lead::epoch_nanos() / 1_000_000_000;
        let mut line =
            serde_json::json!({ "kind": "hello", "remote": self, "clock": clock }).to_string();
        line.push('\n');
        line
    }
}

/// How long a gone socket rests before it is tried again.
const RETRY: Duration = Duration::from_secs(2);
/// A line longer than this is not the plugin's; what was buffered is dropped.
const LINE_MAX: usize = 1 << 20;
/// How long a TCP connect may take.
const TCP_CONNECT: Duration = Duration::from_secs(2);
/// A remote's link asks its player for a sign of life after this much
/// silence,
#[cfg(not(target_arch = "wasm32"))]
const ALIVE_AFTER: Duration = Duration::from_secs(5);
/// again this often while none comes,
#[cfg(not(target_arch = "wasm32"))]
const ALIVE_EVERY: Duration = Duration::from_secs(2);
/// and is over when this many asks in a row went unanswered: eleven
/// seconds from the player's last word.
#[cfg(not(target_arch = "wasm32"))]
const ALIVE_ASKS: u32 = 3;

/// A remote's link checks that its player is still there. A player whose
/// power went says no goodbye, and a link nobody writes on would stand for
/// ever: the remote showing the last state, its page saying connected, deaf
/// to the player's return. So the link asks the other end for a sign of
/// life after [`ALIVE_AFTER`] of silence and every [`ALIVE_EVERY`] after,
/// and is over when [`ALIVE_ASKS`] went unanswered; the read that follows
/// fails and the channel tries for its player again. This is TCP's own
/// keepalive: the two systems ask and answer with nothing said on the
/// channel, so a player of any release is checked, and one that is only
/// busy is never taken for gone. Where the system has a limit for words on
/// their way (Linux, Android), what the remote said and the player never
/// took ends the link in the same time; without it such a word holds the
/// asks back until the system gives up on the word itself.
#[cfg(not(target_arch = "wasm32"))]
fn watch(stream: &TcpStream) -> std::io::Result<()> {
    let link = socket2::SockRef::from(stream);
    link.set_tcp_keepalive(
        &socket2::TcpKeepalive::new()
            .with_time(ALIVE_AFTER)
            .with_interval(ALIVE_EVERY)
            .with_retries(ALIVE_ASKS),
    )?;
    #[cfg(any(target_os = "linux", target_os = "android"))]
    link.set_tcp_user_timeout(Some(ALIVE_AFTER + ALIVE_EVERY * ALIVE_ASKS))?;
    Ok(())
}

/// How a link to a player at `host:port` is made: the name resolved and
/// each address tried, or none. It waits on the network, up to
/// [`TCP_CONNECT`] an address and as long as the resolver takes, so it is
/// never called by the one who draws: a try runs it on a thread of its own.
type Dial = Arc<dyn Fn(&str) -> Option<TcpStream> + Send + Sync>;

fn dial_tcp(address: &str) -> Option<TcpStream> {
    address
        .to_socket_addrs()
        .ok()?
        .find_map(|addr| TcpStream::connect_timeout(&addr, TCP_CONNECT).ok())
}

enum Target {
    #[cfg(unix)]
    Path(PathBuf),
    Tcp(String),
}

// In a browser no link is ever made: the page hands the plugin's words over.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
enum Link {
    #[cfg(unix)]
    Unix(UnixStream),
    Tcp(TcpStream),
}

impl Read for Link {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            #[cfg(unix)]
            Link::Unix(s) => s.read(buf),
            Link::Tcp(s) => s.read(buf),
        }
    }
}

impl Write for Link {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            #[cfg(unix)]
            Link::Unix(s) => s.write(buf),
            Link::Tcp(s) => s.write(buf),
        }
    }
    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            #[cfg(unix)]
            Link::Unix(s) => s.flush(),
            Link::Tcp(s) => s.flush(),
        }
    }
}

/// A connection to the plugin's channel, made again when it goes.
pub struct Channel {
    target: Target,
    stream: Option<Link>,
    pending: Vec<u8>,
    queued: Vec<Event>,
    /// When the last try for the link ended, or when the link went: the
    /// next try comes [`RETRY`] after it.
    tried_at: Option<Moment>,
    /// Said again after every connect, so the plugin knows the remote across reconnects.
    hello: Option<RemoteHello>,
    /// How a player's TCP link is made.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    dial: Dial,
    /// A try for the player's TCP link under way beside the caller: its
    /// answer when it has ended, the link or none.
    dialling: Option<mpsc::Receiver<Option<TcpStream>>>,
}

impl Channel {
    /// Connects now when the socket is there; otherwise the first poll
    /// after two seconds tries again.
    #[cfg(unix)]
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self::to(Target::Path(path.into()), Arc::new(dial_tcp))
    }

    /// Elsewhere there is no local channel: one that never connects, until
    /// `with_channel` puts a player's TCP channel in its place.
    #[cfg(not(unix))]
    pub fn at(_path: impl AsRef<std::path::Path>) -> Self {
        Self::to(Target::Tcp(String::new()), Arc::new(dial_tcp))
    }

    /// The same over TCP, `host:port`, for a remote display. The first try
    /// for the link begins here and is taken up by a poll
    /// ([`Channel::pump`], [`Channel::await_state`]) when it has ended.
    pub fn tcp(address: impl Into<String>) -> Self {
        Self::to(Target::Tcp(address.into()), Arc::new(dial_tcp))
    }

    /// The same, the link made as `dial` makes it: for a test that needs a
    /// player slow to answer, or one that never does.
    #[cfg(test)]
    fn tcp_dialled(address: &str, dial: Dial) -> Self {
        Self::to(Target::Tcp(address.to_string()), dial)
    }

    fn to(target: Target, dial: Dial) -> Self {
        let mut channel = Self {
            target,
            stream: None,
            pending: Vec::new(),
            queued: Vec::new(),
            tried_at: None,
            hello: None,
            dial,
            dialling: None,
        };
        channel.reach();
        channel
    }

    /// Where the channel connects, for a log line.
    pub fn name(&self) -> String {
        match &self.target {
            #[cfg(unix)]
            Target::Path(path) => path.display().to_string(),
            Target::Tcp(address) => address.clone(),
        }
    }

    /// Say who this remote is on every connect, starting with the one made
    /// already when there was one.
    pub fn with_hello(mut self, hello: RemoteHello) -> Self {
        self.hello = Some(hello);
        if self.stream.is_some() {
            self.say_hello();
        }
        self
    }

    pub fn connected(&self) -> bool {
        self.stream.is_some()
    }

    /// Whether a try for the player's TCP link is under way.
    fn reaching(&self) -> bool {
        self.dialling.is_some()
    }

    /// The link made where it is gone. The plugin's local socket is
    /// connected in place: it is there or it is not, at once. A player's
    /// TCP link is tried beside the caller, and a try that has ended is
    /// taken up here: the link, or the rest before the next try. Whether
    /// there is a link now.
    fn reach(&mut self) -> bool {
        let rested = self.tried_at.is_none_or(|at| at.elapsed() >= RETRY);
        match &self.target {
            #[cfg(unix)]
            Target::Path(path) => {
                if !rested {
                    return false;
                }
                self.tried_at = Some(Moment::now());
                match UnixStream::connect(path) {
                    Ok(stream) if stream.set_nonblocking(true).is_ok() => {
                        self.take_up(Link::Unix(stream));
                        true
                    }
                    _ => false,
                }
            }
            Target::Tcp(_) => self.reach_player(rested),
        }
    }

    /// A player's TCP link: the try that has ended taken up, or the next
    /// begun on a thread of its own once the last has `rested`.
    #[cfg(not(target_arch = "wasm32"))]
    fn reach_player(&mut self, rested: bool) -> bool {
        if let Some(trying) = self.dialling.as_ref() {
            let ended = match trying.try_recv() {
                Ok(answer) => answer,
                Err(mpsc::TryRecvError::Empty) => return false,
                // The try went without an answer: as one that failed.
                Err(mpsc::TryRecvError::Disconnected) => None,
            };
            self.dialling = None;
            self.tried_at = Some(Moment::now());
            return match ended {
                Some(stream) if stream.set_nonblocking(true).is_ok() => {
                    let _ = stream.set_nodelay(true);
                    // A link without the check is the link as it was: it
                    // is taken up, and the log says what it lacks.
                    if let Err(error) = watch(&stream) {
                        logline::say!(
                            Warn,
                            "channel",
                            "the link to the player cannot check that the player is there: {error}"
                        );
                    }
                    self.take_up(Link::Tcp(stream));
                    true
                }
                _ => false,
            };
        }
        // No address is a channel that never connects (a host with no
        // local socket, before its player's channel is put in).
        let address = match &self.target {
            Target::Tcp(address) if rested && !address.is_empty() => address.clone(),
            _ => return false,
        };
        let dial = self.dial.clone();
        let (tx, rx) = mpsc::channel();
        let began = std::thread::Builder::new()
            .name("glass-channel".to_string())
            .spawn(move || {
                // Nobody waits any more when the channel was dropped
                // meanwhile: the link, if one was made, goes with it.
                let _ = tx.send(dial(&address));
            });
        match began {
            Ok(_) => self.dialling = Some(rx),
            // No thread to try on: tried again after the rest.
            Err(_) => self.tried_at = Some(Moment::now()),
        }
        false
    }

    /// In a browser there is no link to try: the page hands the plugin's
    /// words over itself, and its module has no thread to try on.
    #[cfg(target_arch = "wasm32")]
    fn reach_player(&mut self, _rested: bool) -> bool {
        false
    }

    /// A link just made is the channel's from here on, and the remote says
    /// who it is.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    fn take_up(&mut self, link: Link) {
        self.stream = Some(link);
        self.pending.clear();
        self.say_hello();
    }

    fn say_hello(&mut self) {
        if let Some(hello) = self.hello.clone() {
            self.send_line(&hello.line());
        }
    }

    fn drop_stream(&mut self) {
        self.stream = None;
        self.pending.clear();
        self.tried_at = Some(Moment::now());
    }

    /// The events that arrived since the last poll. While the link is
    /// gone it is tried for again, two seconds after the last try ended;
    /// this never waits for a try.
    pub fn pump(&mut self) -> Vec<Event> {
        let mut events = std::mem::take(&mut self.queued);
        if self.stream.is_none() && !self.reach() {
            return events;
        }
        let mut chunk = [0u8; 8192];
        // A dropped stream ends the loop through its condition.
        while let Some(stream) = self.stream.as_mut() {
            match stream.read(&mut chunk) {
                Ok(0) => self.drop_stream(),
                Ok(n) => {
                    self.pending.extend_from_slice(&chunk[..n]);
                    self.take_lines(&mut events);
                    if self.pending.len() > LINE_MAX {
                        self.pending.clear();
                    }
                }
                Err(err) if err.kind() == ErrorKind::WouldBlock => break,
                Err(err) if err.kind() == ErrorKind::Interrupted => {}
                Err(_) => self.drop_stream(),
            }
        }
        events
    }

    fn take_lines(&mut self, events: &mut Vec<Event>) {
        while let Some(end) = self.pending.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.pending.drain(..=end).collect();
            if let Some(event) = decode(&line[..end]) {
                events.push(event);
            }
        }
    }

    /// Waits up to `limit` for the state that follows a connect, so the
    /// first frame is not painted from nothing: for the try for a
    /// player's link that is under way as well, within the same limit.
    /// With no link and no try it does not wait. What arrives is kept for
    /// the next [`Channel::pump`].
    pub fn await_state(&mut self, limit: Duration) {
        let started = Moment::now();
        while (self.connected() || self.reaching()) && started.elapsed() < limit {
            let events = self.pump();
            let got_state = events.iter().any(|e| matches!(e, Event::State(_)));
            self.queued.extend(events);
            if got_state {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Sends a command. False when there is no connection or the write
    /// could not be made.
    pub fn send(&mut self, command: &Command) -> bool {
        self.send_line(&command.line())
    }

    /// Ask the plugin to send probe datagrams to this remote's frames port,
    /// so the remote can tell an open UDP path from a blocked one. The
    /// answer comes as [`Event::Probed`].
    pub fn ask_probe(&mut self) -> bool {
        self.send_line("{\"kind\":\"probe\"}\n")
    }

    /// Tell the plugin which meter this display shows, so remotes that
    /// follow the player can show the same one.
    pub fn report_showing(&mut self, theme: &str, meter: &str, rate: u32) -> bool {
        let mut line =
            serde_json::json!({ "kind": "showing", "theme": theme, "meter": meter, "rate": rate })
                .to_string();
        line.push('\n');
        self.send_line(&line)
    }

    /// Tell the plugin the panel's state: on or off, how the display
    /// switches it (`backlight`, `dpms`, or `dark` for black pixels alone),
    /// the backlight's brightness and its top where there is one, and
    /// whether the screen is the display's own.
    pub fn report_screen(
        &mut self,
        on: bool,
        by: &str,
        brightness: Option<(u32, u32)>,
        ours: bool,
    ) -> bool {
        let mut line = serde_json::json!({
            "kind": "screen",
            "power": if on { "on" } else { "off" },
            "by": by,
            "brightness": brightness.map(|b| b.0),
            "max": brightness.map(|b| b.1),
            "ours": ours,
        })
        .to_string();
        line.push('\n');
        self.send_line(&line)
    }

    /// The player's own display says what it does with the picture of the
    /// video file the player plays: `value` as the display composed it
    /// (the file, its size and rate, the state in words, the output's
    /// delay as measured), for the Manager's Status row and Find a problem.
    pub fn report_movie(&mut self, value: &Value) -> bool {
        let mut line = serde_json::json!({ "kind": "movie" });
        if let (Some(line), Some(value)) = (line.as_object_mut(), value.as_object()) {
            for (k, v) in value {
                line.insert(k.clone(), v.clone());
            }
        }
        let mut line = line.to_string();
        line.push('\n');
        self.send_line(&line)
    }

    fn send_line(&mut self, line: &str) -> bool {
        let Some(stream) = self.stream.as_mut() else {
            return false;
        };
        match stream.write_all(line.as_bytes()) {
            Ok(()) => true,
            Err(err) if err.kind() == ErrorKind::WouldBlock => false,
            Err(_) => {
                self.drop_stream();
                false
            }
        }
    }
}

/// One line from the plugin. Lines that are not JSON objects with a known
/// `kind` are ignored, so a newer plugin may say more than this reads.
/// One line of the plugin's, a JSON object with a `kind`, as an event;
/// `None` for a line of another kind or none at all.
pub fn decode(line: &[u8]) -> Option<Event> {
    let value: Value = serde_json::from_slice(line).ok()?;
    let text = |key: &str| {
        value
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    match value.get("kind")?.as_str()? {
        "hello" => Some(Event::Hello {
            protocol: value.get("protocol").and_then(Value::as_u64).unwrap_or(0) as u32,
            plugin: text("plugin"),
        }),
        "state" => value
            .get("state")
            .filter(|state| state.is_object())
            .cloned()
            .map(Event::State),
        "infinity" => Some(Event::Infinity(
            value.get("on").and_then(Value::as_bool).unwrap_or(false),
        )),
        "config" => Some(Event::Config {
            version: text("version"),
            theme: text("theme"),
            meter: text("meter"),
            stepped: value
                .get("stepped")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            language: text("language"),
            play_here: value
                .get("playHere")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        }),
        "play-here" => Some(Event::PlayHere {
            served: value.get("served").and_then(Value::as_bool),
            on: value.get("on").and_then(Value::as_bool).unwrap_or(false),
            gain: value
                .get("gain")
                .and_then(Value::as_u64)
                .unwrap_or(0)
                .min(100) as u8,
        }),
        // The word must be there and a yes or a no: a line that only
        // names the kind says nothing, and is no line.
        "away" => value
            .get("away")
            .and_then(Value::as_bool)
            .map(|away| Event::Away { away }),
        "showing" => Some(Event::Showing {
            theme: text("theme"),
            meter: text("meter"),
        }),
        "show" => Some(Event::Show {
            meter: text("meter"),
        }),
        // A line that says `off`, or is no forecast, clears the one held.
        // Either kind names the place where the player has one set.
        "weather" => Some(Event::Weather(
            if value.get("off").and_then(Value::as_bool).unwrap_or(false) {
                None
            } else {
                serde_json::from_value(value.clone()).ok()
            },
            lead::ForecastPlace::of(
                &text("place"),
                &text("unit"),
                value.get("latitude").and_then(Value::as_f64),
                value.get("longitude").and_then(Value::as_f64),
            ),
        )),
        "movie" => Some(Event::Movie(lead::MovieLine {
            on: value.get("on").and_then(Value::as_bool).unwrap_or(false),
            url: text("url"),
            file: text("file"),
            delay_ms: value
                .get("delay")
                .and_then(Value::as_u64)
                .unwrap_or(0)
                .min(5000) as u32,
            lead_ms: value
                .get("lead")
                .and_then(Value::as_u64)
                .unwrap_or(0)
                .min(200) as u32,
        })),
        "picture" => Some(Event::Picture(lead::PictureLine {
            name: text("name"),
            url: text("url"),
            stamp: value.get("stamp").and_then(Value::as_u64).unwrap_or(0),
            transition: match text("transition").as_str() {
                "fade" => "fade".to_string(),
                "merge" => "merge".to_string(),
                _ => "none".to_string(),
            },
            ms: value
                .get("ms")
                .and_then(Value::as_u64)
                .unwrap_or(0)
                .min(10_000) as u32,
            motion: value
                .get("motion")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            span: value
                .get("span")
                .and_then(Value::as_u64)
                .unwrap_or(0)
                .min(86_400_000) as u32,
        })),
        "queue" => Some(Event::Queue(
            value
                .get("items")
                .and_then(Value::as_array)
                .map(|items| items.iter().map(queue_item).collect())
                .unwrap_or_default(),
        )),
        "persist" => Some(Event::Persist {
            mode: text("mode"),
            seconds: value.get("seconds").and_then(Value::as_u64).unwrap_or(0) as u32,
            started_ms: value.get("startedAt").and_then(Value::as_u64).unwrap_or(0),
        }),
        "calibrate" => Some(Event::Calibrate {
            points: value
                .get("points")
                .and_then(Value::as_u64)
                .unwrap_or(5)
                .clamp(3, 9) as u32,
        }),
        "screen" => {
            let power = text("power");
            Some(Event::Screen(ScreenRequest {
                power: match power.as_str() {
                    "on" => Some(true),
                    "off" => Some(false),
                    _ => None,
                },
                toggle: power == "toggle",
                brightness: value
                    .get("brightness")
                    .and_then(Value::as_u64)
                    .map(|level| level.min(u32::MAX as u64) as u32),
                fade_ms: value
                    .get("fade")
                    .and_then(Value::as_u64)
                    .map(|ms| ms.min(60_000) as u32)
                    .unwrap_or(0),
            }))
        }
        "browse" => serde_json::from_value::<lead::Browse>(value.clone())
            .ok()
            .map(|browse| Event::Browse(Box::new(browse))),
        "themes" => serde_json::from_value::<lead::Themes>(value.clone())
            .ok()
            .map(|themes| Event::Themes(Box::new(themes))),
        "favourite" => Some(Event::Favourite {
            uri: text("uri"),
            on: value.get("on").and_then(Value::as_bool).unwrap_or(false),
        }),
        // A picture of the screen, written where the player says.
        "grab" => Some(Event::Grab { path: text("path") }),
        "power" => Some(Event::Power {
            standby: value
                .get("standby")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        }),
        "probed" => Some(Event::Probed {
            sent: value
                .get("sent")
                .and_then(Value::as_u64)
                .unwrap_or(0)
                .min(u32::MAX as u64) as u32,
            to: text("to"),
        }),
        _ => None,
    }
}

#[cfg(test)]
mod decode_tests {
    use super::*;

    /// The picture line while the pictures show in turn: the name, the
    /// address with the stamp, the transition held to the three it may be,
    /// its length bounded, the motion; a field left out is its default.
    #[test]
    fn the_picture_line_names_the_picture_its_transition_and_its_motion() {
        let line = decode(br#"{"kind":"picture","name":"hall.jpg","url":"/api/backgrounds/hall.jpg/file?v=7","stamp":7,"transition":"merge","ms":800,"motion":true,"span":600000}"#);
        assert_eq!(
            line,
            Some(Event::Picture(lead::PictureLine {
                name: "hall.jpg".into(),
                url: "/api/backgrounds/hall.jpg/file?v=7".into(),
                stamp: 7,
                transition: "merge".into(),
                ms: 800,
                motion: true,
                span: 600_000
            }))
        );
        let bare =
            decode(br#"{"kind":"picture","name":"hall.jpg","transition":"wipe","ms":99999}"#);
        assert_eq!(
            bare,
            Some(Event::Picture(lead::PictureLine {
                name: "hall.jpg".into(),
                url: String::new(),
                stamp: 0,
                transition: "none".into(),
                ms: 10_000,
                motion: false,
                span: 0
            })),
            "a transition not known is none; the length is bounded"
        );
        assert!(
            matches!(decode(br#"{"kind":"picture","name":""}"#), Some(Event::Picture(lead::PictureLine { name, .. })) if name.is_empty()),
            "an empty name is a line, which hands the choice back to the look"
        );
    }

    /// The player's answer to a browse: the location, the items with what
    /// the face needs of each, the serial of the ask; a field the plugin
    /// leaves out is its default, and a line that is no answer is nothing.
    #[test]
    fn the_config_line_says_whether_play_here_is_served_and_the_hosts_line_what_it_does() {
        let served = decode(br#"{"kind":"config","version":"v","theme":"t","meter":"m","language":"de","playHere":true}"#);
        assert_eq!(
            served,
            Some(Event::Config {
                version: "v".into(),
                theme: "t".into(),
                meter: "m".into(),
                stepped: false,
                language: "de".into(),
                play_here: true
            })
        );
        assert!(
            matches!(
                decode(
                    br#"{"kind":"config","version":"v","theme":"t","meter":"m","stepped":true}"#
                ),
                Some(Event::Config { stepped: true, .. })
            ),
            "the one meter stepped by hand: said so, for a display to carry on"
        );
        let unsaid = decode(br#"{"kind":"config","version":"v","theme":"t","meter":"m"}"#);
        assert!(
            matches!(
                unsaid,
                Some(Event::Config {
                    play_here: false,
                    ..
                })
            ),
            "an older plugin says nothing: not served"
        );
        assert_eq!(
            decode(br#"{"kind":"play-here","served":true,"on":true,"gain":80}"#),
            Some(Event::PlayHere {
                served: Some(true),
                on: true,
                gain: 80
            })
        );
        assert_eq!(
            decode(br#"{"kind":"play-here","on":false,"gain":250}"#),
            Some(Event::PlayHere {
                served: None,
                on: false,
                gain: 100
            }),
            "the gain is held to a hundred; the served word is the host's to give or not"
        );
    }

    #[test]
    fn a_hosts_word_that_its_player_is_away_is_a_yes_or_a_no_and_nothing_else() {
        assert_eq!(
            decode(br#"{"kind":"away","away":true}"#),
            Some(Event::Away { away: true })
        );
        assert_eq!(
            decode(br#"{"kind":"away","away":false}"#),
            Some(Event::Away { away: false })
        );
        for line in [
            &br#"{"kind":"away"}"#[..],
            br#"{"kind":"away","away":"yes"}"#,
            br#"{"kind":"away","away":1}"#,
            br#"{"kind":"away","away":null}"#,
        ] {
            assert_eq!(
                decode(line),
                None,
                "no word, no line: {}",
                String::from_utf8_lossy(line)
            );
        }
    }

    #[test]
    fn the_browse_line_is_decoded() {
        let line = br#"{"kind":"browse","uri":"music-library","title":"Music Library","prev":"","serial":3,"items":[{"title":"NAS","icon":"server","uri":"music-library/NAS","service":"mpd","type":"folder","leaf":false},{"title":"One","subtitle":"A - X","art":"/albumart?path=x","uri":"mnt/x/1.flac","service":"mpd","type":"song","leaf":true,"duration":100}]}"#;
        let Some(Event::Browse(browse)) = decode(line) else {
            panic!("a browse answer");
        };
        assert_eq!(browse.uri, "music-library");
        assert_eq!(browse.title, "Music Library");
        assert_eq!(browse.serial, 3);
        assert_eq!(browse.info, None);
        assert_eq!(browse.items.len(), 2);
        assert_eq!(browse.items[0].icon, "server");
        assert_eq!(browse.items[0].kind, "folder");
        assert!(!browse.items[0].leaf && !browse.items[0].heading);
        assert_eq!(browse.items[1].subtitle, "A - X");
        assert_eq!(browse.items[1].art, "/albumart?path=x");
        assert_eq!(
            browse.items[1].art_file, "",
            "no cover has landed on the line"
        );
        assert!(browse.items[1].leaf);
        assert_eq!(browse.items[1].duration, 100.0);
        assert_eq!(decode(br#"{"kind":"browse","items":"no"}"#), None);
    }

    /// The player's word on a track among its favourites: the location and
    /// whether it is one; no word on that is not one.
    #[test]
    fn the_favourite_line_is_decoded() {
        assert_eq!(
            decode(br#"{"kind":"favourite","uri":"mnt/NAS/a.flac","on":true}"#),
            Some(Event::Favourite {
                uri: "mnt/NAS/a.flac".to_string(),
                on: true
            })
        );
        assert_eq!(
            decode(br#"{"kind":"power","standby":true}"#),
            Some(Event::Power { standby: true })
        );
        assert_eq!(
            decode(br#"{"kind":"grab","path":"/data/INTERNAL/glass/screen.png"}"#),
            Some(Event::Grab {
                path: "/data/INTERNAL/glass/screen.png".into()
            })
        );
        match decode(br#"{"kind":"themes","title":"Themes","folder":"","serial":3,"items":[{"title":"Akai 77","subtitle":"1 variant","art":"http://127.0.0.1:5582/api/themes/a/preview/b?thumb=1","folder":"1280x720_Akai_77","on_show":true}]}"#) {
            Some(Event::Themes(themes)) => {
                assert_eq!((themes.serial, themes.items.len()), (3, 1));
                assert_eq!(themes.items[0].folder, "1280x720_Akai_77");
                assert!(themes.items[0].on_show && themes.items[0].meter.is_empty());
            }
            other => panic!("not a themes line: {other:?}"),
        }
        assert_eq!(
            decode(br#"{"kind":"power"}"#),
            Some(Event::Power { standby: false }),
            "unsaid, the board has no standby"
        );
        assert_eq!(
            decode(br#"{"kind":"favourite","uri":"mnt/NAS/a.flac"}"#),
            Some(Event::Favourite {
                uri: "mnt/NAS/a.flac".to_string(),
                on: false
            })
        );
    }

    /// The plugin's answer to a probe request: how many datagrams went
    /// where; a count that is no number is none sent.
    #[test]
    fn the_probed_line_is_decoded() {
        assert_eq!(
            decode(br#"{"kind":"probed","sent":3,"to":"10.0.0.7:5585"}"#),
            Some(Event::Probed {
                sent: 3,
                to: "10.0.0.7:5585".to_string()
            })
        );
        assert_eq!(
            decode(br#"{"kind":"probed","sent":"x"}"#),
            Some(Event::Probed {
                sent: 0,
                to: String::new()
            })
        );
    }

    /// The persist line carries the mode, the seconds and when it began;
    /// a cleared one has an empty mode; an unknown kind is nothing.
    #[test]
    fn the_persist_line_is_decoded_and_an_unknown_kind_is_not() {
        assert_eq!(
            decode(
                br#"{"kind":"persist","mode":"countdown","seconds":15,"startedAt":1700000000000}"#
            ),
            Some(Event::Persist {
                mode: "countdown".into(),
                seconds: 15,
                started_ms: 1_700_000_000_000
            })
        );
        assert_eq!(
            decode(br#"{"kind":"persist","mode":"","seconds":0,"startedAt":0}"#),
            Some(Event::Persist {
                mode: String::new(),
                seconds: 0,
                started_ms: 0
            })
        );
        assert_eq!(decode(br#"{"kind":"whatever"}"#), None);
        assert_eq!(
            decode(br#"{"kind":"calibrate","points":5}"#),
            Some(Event::Calibrate { points: 5 })
        );
        assert_eq!(
            decode(br#"{"kind":"calibrate"}"#),
            Some(Event::Calibrate { points: 5 }),
            "five targets unless said"
        );
        assert_eq!(
            decode(br#"{"kind":"calibrate","points":99}"#),
            Some(Event::Calibrate { points: 9 }),
            "nine at most"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    #[cfg(unix)]
    use std::os::unix::net::UnixListener;
    use std::thread;

    #[cfg(unix)]
    fn socket_path(tag: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("glass-channel-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        path
    }

    fn pump_until(channel: &mut Channel, count: usize) -> Vec<Event> {
        let started = Moment::now();
        let mut events = Vec::new();
        while events.len() < count && started.elapsed() < Duration::from_secs(5) {
            events.extend(channel.pump());
            thread::sleep(Duration::from_millis(5));
        }
        events
    }

    #[cfg(unix)]
    #[test]
    fn lines_arrive_whole_or_in_pieces_and_a_command_goes_back() {
        let path = socket_path("lines");
        let listener = UnixListener::bind(&path).unwrap();
        let server = thread::spawn(move || {
            let (mut conn, _) = listener.accept().unwrap();
            conn.write_all(
                b"{\"kind\":\"hello\",\"protocol\":1,\"plugin\":\"0.5.7\"}\n{\"kind\":\"sta",
            )
            .unwrap();
            thread::sleep(Duration::from_millis(20));
            conn.write_all(b"te\",\"state\":{\"status\":\"play\",\"title\":\"Wonder\"}}\n")
                .unwrap();
            conn.write_all(
                b"not json\n{\"kind\":\"later\",\"x\":1}\n{\"kind\":\"infinity\",\"on\":true}\n",
            )
            .unwrap();
            let mut line = String::new();
            BufReader::new(conn).read_line(&mut line).unwrap();
            line
        });
        let mut channel = Channel::at(&path);
        assert!(channel.connected());
        channel.await_state(Duration::from_secs(5));
        let events = pump_until(&mut channel, 3);
        assert_eq!(
            events[0],
            Event::Hello {
                protocol: 1,
                plugin: "0.5.7".into()
            }
        );
        assert!(matches!(&events[1], Event::State(state) if state["title"] == "Wonder"));
        assert_eq!(events[2], Event::Infinity(true));
        assert_eq!(
            events.len(),
            3,
            "the line that is not JSON and the unknown kind are ignored"
        );
        assert!(channel.send(&Command::with("volume", Value::from(30))));
        assert_eq!(
            server.join().unwrap(),
            "{\"kind\":\"command\",\"name\":\"volume\",\"value\":30}\n"
        );
        assert_eq!(
            Command::new("toggle").line(),
            "{\"kind\":\"command\",\"name\":\"toggle\"}\n"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[cfg(unix)]
    #[test]
    fn a_missing_socket_is_tried_again_after_the_rest() {
        let path = socket_path("missing");
        let mut channel = Channel::at(&path);
        assert!(!channel.connected());
        assert!(channel.pump().is_empty());
        let listener = UnixListener::bind(&path).unwrap();
        assert!(channel.pump().is_empty(), "no try before the rest is over");
        assert!(!channel.connected());
        // The rest is over: a moment never tried is due at once.
        channel.tried_at = None;
        assert!(channel.pump().is_empty());
        assert!(channel.connected());
        drop(listener);
        let _ = std::fs::remove_file(&path);
    }

    #[cfg(unix)]
    #[test]
    fn the_peer_leaving_ends_the_connection() {
        let path = socket_path("leaving");
        let listener = UnixListener::bind(&path).unwrap();
        let server = thread::spawn(move || {
            let (conn, _) = listener.accept().unwrap();
            drop(conn);
        });
        let mut channel = Channel::at(&path);
        assert!(channel.connected());
        server.join().unwrap();
        let started = Moment::now();
        while channel.connected() && started.elapsed() < Duration::from_secs(5) {
            channel.pump();
            thread::sleep(Duration::from_millis(5));
        }
        assert!(!channel.connected());
        assert!(!channel.send(&Command::new("toggle")));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn over_tcp_a_remote_says_hello_first_and_hears_of_the_configuration() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut conn, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(conn.try_clone().unwrap());
            let mut hello = String::new();
            reader.read_line(&mut hello).unwrap();
            conn.write_all(
                b"{\"kind\":\"hello\",\"protocol\":1,\"plugin\":\"0.7.0\"}\n{\"kind\":\"config\",\"version\":\"abcd1234\",\"theme\":\"1280x720_x\",\"meter\":\"gold\"}\n",
            )
            .unwrap();
            let mut command = String::new();
            reader.read_line(&mut command).unwrap();
            (hello, command)
        });
        let mut channel = Channel::tcp(address.to_string()).with_hello(RemoteHello {
            id: "kitchen".into(),
            name: "Kitchen".into(),
            release: "0.7.0".into(),
            screen: [1280, 720],
            page: "http://10.0.0.7:5583/".into(),
            face: String::new(),
            frames_port: 5585,
        });
        assert_eq!(channel.name(), address.to_string());
        // The link is made beside the caller and taken up by a poll.
        let events = pump_until(&mut channel, 2);
        assert!(channel.connected());
        assert_eq!(
            events[1],
            Event::Config {
                language: String::new(),
                play_here: false,
                version: "abcd1234".into(),
                theme: "1280x720_x".into(),
                meter: "gold".into(),
                stepped: false
            }
        );
        assert!(channel.send(&Command::new("toggle")));
        let (hello, command) = server.join().unwrap();
        assert!(hello.ends_with('\n'));
        let said: Value = serde_json::from_str(&hello).unwrap();
        assert_eq!(
            said["remote"],
            serde_json::json!({ "frames_port": 5585, "id": "kitchen", "name": "Kitchen", "page": "http://10.0.0.7:5583/", "release": "0.7.0", "screen": [1280, 720] })
        );
        assert_eq!(said["kind"], "hello");
        // Its own wall clock as the line was written, for the plugin to
        // hold against the player's.
        let now = (lead::epoch_nanos() / 1_000_000_000) as i64;
        let clock = said["clock"].as_i64().expect("the clock, in whole seconds");
        assert!((now - 5..=now).contains(&clock), "{clock} against {now}");
        assert_eq!(
            said.as_object().unwrap().len(),
            3,
            "the kind, who it is and its clock: {hello}"
        );
        assert_eq!(command, "{\"kind\":\"command\",\"name\":\"toggle\"}\n");
    }

    #[test]
    fn the_meter_on_show_is_parsed_and_reported() {
        let event = decode(br#"{"kind":"showing","theme":"1280x720_x","meter":"gold"}"#)
            .expect("a showing line");
        assert_eq!(
            event,
            Event::Showing {
                theme: "1280x720_x".into(),
                meter: "gold".into()
            }
        );
        assert_eq!(
            decode(br#"{"kind":"show","meter":"gold"}"#),
            Some(Event::Show {
                meter: "gold".into()
            }),
            "a meter asked for by name"
        );
        assert_eq!(decode(br#"{"kind":"unknown"}"#), None);
    }

    #[test]
    fn the_forecast_is_parsed_and_off_or_a_broken_line_clears_it() {
        let line = br#"{"kind":"weather","place":"Krakow","unit":"C","now":13.6,"code":3,"day":true,"today":61,"low":8.9,"high":17.2,"rain":64,"at":1760000000}"#;
        let Some(Event::Weather(Some(weather), None)) = decode(line) else {
            panic!("a forecast line of a player that names no position");
        };
        assert_eq!(
            (
                weather.place.as_str(),
                weather.unit.as_str(),
                weather.now,
                weather.code,
                weather.day
            ),
            ("Krakow", "C", Some(13.6), 3, true)
        );
        assert_eq!(
            (
                weather.today,
                weather.low,
                weather.high,
                weather.rain,
                weather.at
            ),
            (61, 8.9, 17.2, Some(64), 1_760_000_000)
        );
        let bare = br#"{"kind":"weather","place":"x","unit":"F","now":null,"code":0,"day":false,"today":0,"low":-4,"high":1,"rain":null,"at":1}"#;
        let Some(Event::Weather(Some(weather), None)) = decode(bare) else {
            panic!("a forecast with no current values");
        };
        assert_eq!((weather.now, weather.rain, weather.low), (None, None, -4.0));
        assert_eq!(
            decode(br#"{"kind":"weather","off":true}"#),
            Some(Event::Weather(None, None))
        );
        assert_eq!(
            decode(br#"{"kind":"weather","high":"warm"}"#),
            Some(Event::Weather(None, None)),
            "no forecast in the line: none is shown"
        );
    }

    /// A player with a place set says where it is in every forecast line,
    /// the one that clears included; a line that names no whole position
    /// names no place.
    #[test]
    fn the_forecast_line_names_the_place_where_the_player_has_one_set() {
        let krakow = lead::ForecastPlace {
            name: "Krakow".into(),
            unit: "F".into(),
            latitude: 50.0614,
            longitude: 19.9366,
        };
        let line = br#"{"kind":"weather","place":"Krakow","unit":"F","now":13.6,"code":3,"day":true,"today":61,"low":8.9,"high":17.2,"at":1760000000,"until":1760010800,"latitude":50.0614,"longitude":19.9366}"#;
        let Some(Event::Weather(Some(reading), place)) = decode(line) else {
            panic!("a forecast line");
        };
        assert_eq!(reading.until, 1_760_010_800);
        assert_eq!(place, Some(krakow.clone()));
        assert_eq!(
            decode(br#"{"kind":"weather","off":true,"place":"Krakow","unit":"F","latitude":50.06140001,"longitude":19.9366}"#),
            Some(Event::Weather(None, Some(krakow))),
            "none to show now, and the place still set: kept to four places"
        );
        for line in [
            &br#"{"kind":"weather","off":true,"place":"Krakow","latitude":50.0614}"#[..],
            br#"{"kind":"weather","off":true,"place":"","latitude":50.0614,"longitude":19.9366}"#,
            br#"{"kind":"weather","off":true,"place":"Krakow","latitude":91,"longitude":19.9366}"#,
            br#"{"kind":"weather","off":true,"place":"Krakow","latitude":"50","longitude":"19"}"#,
        ] {
            assert_eq!(decode(line), Some(Event::Weather(None, None)));
        }
        let celsius = br#"{"kind":"weather","off":true,"place":" Oslo ","latitude":59.9139,"longitude":10.7522}"#;
        let Some(Event::Weather(None, Some(place))) = decode(celsius) else {
            panic!("a place");
        };
        assert_eq!((place.name.as_str(), place.unit.as_str()), ("Oslo", "C"));
    }

    #[test]
    fn the_queue_is_parsed_with_the_name_for_a_title_and_no_duration_as_zero() {
        let event = decode(
            br#"{"kind":"queue","items":[{"name":"One","artist":"A","album":"X","duration":12.5,"uri":"mnt/x","albumart":"/albumart?x"},{"title":"Two","name":"not this"}]}"#,
        )
        .expect("a queue line");
        assert_eq!(
            event,
            Event::Queue(vec![
                QueueItem {
                    title: "One".into(),
                    artist: "A".into(),
                    album: "X".into(),
                    duration: 12.5,
                    uri: "mnt/x".into(),
                    albumart: "/albumart?x".into(),
                },
                QueueItem {
                    title: "Two".into(),
                    ..Default::default()
                },
            ])
        );
        assert_eq!(
            decode(br#"{"kind":"queue"}"#),
            Some(Event::Queue(Vec::new()))
        );
    }

    #[test]
    fn a_player_that_is_not_there_is_tried_again_later() {
        let mut channel = Channel::tcp("127.0.0.1:1");
        assert!(!channel.connected());
        assert!(channel.pump().is_empty());
        assert!(!channel.send(&Command::new("toggle")));
    }

    /// A player that is switched off answers nothing, and a try for its
    /// link waits its whole time. Until 0.11.84 the try was made by the
    /// poll itself, on the loop that draws: a remote whose player was off
    /// drew one or two frames a second.
    #[test]
    fn a_player_that_answers_nothing_never_holds_the_one_who_draws() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let tries = Arc::new(AtomicUsize::new(0));
        let counted = tries.clone();
        let dial: Dial = Arc::new(move |_| {
            counted.fetch_add(1, Ordering::AcqRel);
            thread::sleep(Duration::from_millis(1500));
            None
        });
        let started = Moment::now();
        let mut channel = Channel::tcp_dialled("a-player:5581", dial);
        for _ in 0..40 {
            assert!(channel.pump().is_empty());
            assert!(!channel.connected());
            thread::sleep(Duration::from_millis(5));
        }
        channel.await_state(Duration::from_millis(100));
        assert!(
            started.elapsed() < Duration::from_millis(1000),
            "forty polls and a short wait took {:?} while one try takes 1500 ms",
            started.elapsed()
        );
        assert_eq!(tries.load(Ordering::Acquire), 1, "one try at a time");
    }

    #[test]
    fn a_try_that_failed_rests_before_the_next() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let tries = Arc::new(AtomicUsize::new(0));
        let counted = tries.clone();
        let dial: Dial = Arc::new(move |_| {
            counted.fetch_add(1, Ordering::AcqRel);
            None
        });
        let mut channel = Channel::tcp_dialled("a-player:5581", dial);
        let started = Moment::now();
        while started.elapsed() < Duration::from_millis(400) {
            assert!(channel.pump().is_empty());
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            tries.load(Ordering::Acquire),
            1,
            "the next try comes two seconds after this one ended"
        );
        assert!(!channel.reaching(), "the try that ended was taken up");
    }

    #[test]
    fn no_address_is_never_tried() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let tries = Arc::new(AtomicUsize::new(0));
        let counted = tries.clone();
        let dial: Dial = Arc::new(move |_| {
            counted.fetch_add(1, Ordering::AcqRel);
            None
        });
        let mut channel = Channel::tcp_dialled("", dial);
        assert!(channel.pump().is_empty());
        assert!(!channel.reaching());
        assert_eq!(tries.load(Ordering::Acquire), 0);
    }

    /// The wait for the first state covers the try for the link, within
    /// the one limit: a remote's first frame is not painted from nothing
    /// where its player answers, and waits no longer where it does not.
    #[test]
    fn the_first_state_is_waited_for_through_the_try_and_no_longer_than_the_limit() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut conn, _) = listener.accept().unwrap();
            conn.write_all(
                b"{\"kind\":\"state\",\"state\":{\"status\":\"play\",\"title\":\"T\"}}\n",
            )
            .unwrap();
            thread::sleep(Duration::from_millis(300));
        });
        let slow: Dial = Arc::new(|address| {
            thread::sleep(Duration::from_millis(100));
            dial_tcp(address)
        });
        let mut channel = Channel::tcp_dialled(&address.to_string(), slow);
        assert!(!channel.connected(), "the try is under way");
        channel.await_state(Duration::from_secs(5));
        assert!(channel.connected());
        assert!(
            channel
                .pump()
                .iter()
                .any(|event| matches!(event, Event::State(_))),
            "the state that came during the wait is kept for the poll"
        );
        server.join().unwrap();

        let never: Dial = Arc::new(|_| {
            thread::sleep(Duration::from_millis(1500));
            None
        });
        let mut channel = Channel::tcp_dialled("a-player:5581", never);
        let started = Moment::now();
        channel.await_state(Duration::from_millis(200));
        let waited = started.elapsed();
        assert!(
            waited >= Duration::from_millis(200) && waited < Duration::from_millis(1000),
            "waited {waited:?} for a limit of 200 ms"
        );
        assert!(!channel.connected());
    }

    /// A player whose power went says no goodbye. The link asked nothing of
    /// the other end, so the remote showed the last state for ever, said
    /// connected, and never followed the player's return. Every link taken
    /// up over TCP asks for signs of life, however it was made. (That
    /// unanswered asks end the link is the system's own work: the journal's
    /// proof takes a player off its network and reads the remote.)
    #[test]
    fn a_link_to_a_player_asks_for_signs_of_life() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let mut channel = Channel::tcp(address.to_string());
        let started = Moment::now();
        while !channel.connected() && started.elapsed() < Duration::from_secs(5) {
            channel.pump();
            thread::sleep(Duration::from_millis(5));
        }
        let Some(Link::Tcp(stream)) = channel.stream.as_ref() else {
            panic!("no link over TCP was taken up");
        };
        let link = socket2::SockRef::from(stream);
        assert!(link.keepalive().unwrap(), "the link asks at all");
        assert_eq!(link.tcp_keepalive_time().unwrap(), ALIVE_AFTER);
        assert_eq!(link.tcp_keepalive_interval().unwrap(), ALIVE_EVERY);
        assert_eq!(link.tcp_keepalive_retries().unwrap(), ALIVE_ASKS);
        #[cfg(any(target_os = "linux", target_os = "android"))]
        assert_eq!(
            link.tcp_user_timeout().unwrap(),
            Some(ALIVE_AFTER + ALIVE_EVERY * ALIVE_ASKS),
            "a word on its way is given up in the same time"
        );
    }
}

#[cfg(test)]
mod screen_lines {
    use super::*;

    /// The player's screen line: a power, a toggle, a brightness, or a
    /// bare ask; the display's answer carries the state and its means.
    #[test]
    fn a_screen_line_names_the_power_a_toggle_a_brightness_or_asks() {
        let screen = |line: &[u8]| match decode(line) {
            Some(Event::Screen(request)) => request,
            other => panic!("not a screen line: {other:?}"),
        };
        assert_eq!(
            screen(br#"{"kind":"screen","power":"off"}"#),
            ScreenRequest {
                power: Some(false),
                toggle: false,
                brightness: None,
                fade_ms: 0
            }
        );
        assert_eq!(
            screen(br#"{"kind":"screen","power":"on"}"#).power,
            Some(true)
        );
        // A fade rides with a brightness, in milliseconds, held to a minute; unsaid is at once.
        let faded = screen(br#"{"kind":"screen","brightness":30,"fade":1000}"#);
        assert_eq!((faded.brightness, faded.fade_ms), (Some(30), 1000));
        assert_eq!(
            screen(br#"{"kind":"screen","brightness":30,"fade":999999}"#).fade_ms,
            60_000
        );
        assert_eq!(screen(br#"{"kind":"screen","brightness":30}"#).fade_ms, 0);
        let toggle = screen(br#"{"kind":"screen","power":"toggle"}"#);
        assert!(toggle.toggle && toggle.power.is_none());
        assert_eq!(
            screen(br#"{"kind":"screen","brightness":120}"#).brightness,
            Some(120)
        );
        assert_eq!(screen(br#"{"kind":"screen"}"#), ScreenRequest::default());
        assert_eq!(
            screen(br#"{"kind":"screen","power":"dim"}"#),
            ScreenRequest::default()
        );
    }
}
