//! The lines Glass's programs write to their standard output, which the
//! plugin relays to the player's journal. A level from `GLASS_LOG`
//! (`error`, `warn`, `info`, `verbose`, `trace`; `info` when unset) says
//! how much, and at the two finest levels `GLASS_LOG_TARGETS`, a comma
//! list, narrows it to the targets named. Errors and warnings go to the
//! standard error stream, the rest to the standard output.

use std::fmt::Arguments;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

/// How much is said, from the least to the most.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Error,
    Warn,
    Info,
    Verbose,
    Trace,
}

impl Level {
    /// The level at an index, in the order declared; the finest past the end.
    fn from_index(index: u8) -> Level {
        match index {
            0 => Level::Error,
            1 => Level::Warn,
            2 => Level::Info,
            3 => Level::Verbose,
            _ => Level::Trace,
        }
    }

    /// The level a word names, or none.
    pub fn parse(word: &str) -> Option<Level> {
        match word.trim().to_ascii_lowercase().as_str() {
            "error" | "errors" | "off" => Some(Level::Error),
            "warn" | "warning" | "warnings" => Some(Level::Warn),
            "info" => Some(Level::Info),
            "verbose" | "debug" => Some(Level::Verbose),
            "trace" => Some(Level::Trace),
            _ => None,
        }
    }
}

struct Settings {
    level: Level,
    targets: Vec<String>,
    prefix: &'static str,
}

static SETTINGS: OnceLock<Settings> = OnceLock::new();

/// A level set while running, over the environment's: 0 for none, else
/// the level's index plus one.
static OVERRIDE: AtomicU8 = AtomicU8::new(0);

/// Say this much from now on, whatever the environment said; a program's
/// settings page uses this.
pub fn set_level(level: Level) {
    OVERRIDE.store(level as u8 + 1, Ordering::Relaxed);
}

/// Back to the environment's level.
pub fn clear_level() {
    OVERRIDE.store(0, Ordering::Relaxed);
}

fn current_level() -> Level {
    match OVERRIDE.load(Ordering::Relaxed) {
        0 => settings().level,
        n => Level::from_index(n - 1),
    }
}

/// Read the environment once, and name the program in every line. A
/// second call changes nothing.
pub fn init(prefix: &'static str) {
    let _ = SETTINGS.get_or_init(|| Settings {
        level: std::env::var("GLASS_LOG")
            .ok()
            .and_then(|v| Level::parse(&v))
            .unwrap_or(Level::Info),
        targets: std::env::var("GLASS_LOG_TARGETS")
            .unwrap_or_default()
            .split(',')
            .map(|t| t.trim().to_ascii_lowercase())
            .filter(|t| !t.is_empty())
            .collect(),
        prefix,
    });
}

fn settings() -> &'static Settings {
    init("glass");
    SETTINGS.get().expect("initialised above")
}

/// The level in force.
pub fn level() -> Level {
    current_level()
}

/// Whether a line at `level` about `target` is written: within the level,
/// and, at verbose and trace, among the targets when any are named.
pub fn on(level: Level, target: &str) -> bool {
    let s = settings();
    if level > current_level() {
        return false;
    }
    if level >= Level::Verbose && !s.targets.is_empty() && !s.targets.iter().any(|t| t == target) {
        return false;
    }
    true
}

/// How many of the last lines written are kept for a report.
const RECENT_LINES: usize = 200;
static RECENT: std::sync::Mutex<std::collections::VecDeque<(u64, String)>> =
    std::sync::Mutex::new(std::collections::VecDeque::new());

/// The last lines written, oldest first, each with its time in seconds
/// since 1970: what a remote's support bundle carries of its own log.
pub fn recent() -> Vec<(u64, String)> {
    RECENT
        .lock()
        .map(|r| r.iter().cloned().collect())
        .unwrap_or_else(|e| e.into_inner().iter().cloned().collect())
}

/// Seconds since 1970 for a line that is kept. A machine has a clock to
/// ask. A browser module has none, and the standard library's stops the
/// module where it is asked: there the host says the time, as it says it
/// for every frame ([`set_clock_s`]), and it is zero until it has.
#[cfg(not(target_arch = "wasm32"))]
fn now_s() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(target_arch = "wasm32")]
static CLOCK_S: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[cfg(target_arch = "wasm32")]
fn now_s() -> u64 {
    CLOCK_S.load(Ordering::Relaxed)
}

/// The time of the lines kept from here on, in seconds since 1970: what a
/// host without a system clock says before it steps a frame.
#[cfg(target_arch = "wasm32")]
pub fn set_clock_s(seconds: u64) {
    CLOCK_S.store(seconds, Ordering::Relaxed);
}

fn keep(level: Level, target: &str, text: &str) {
    let at = now_s();
    let word = match level {
        Level::Error => "error",
        Level::Warn => "warn",
        Level::Info => "info",
        Level::Verbose => "verbose",
        Level::Trace => "trace",
    };
    let mut recent = RECENT.lock().unwrap_or_else(|e| e.into_inner());
    if recent.len() >= RECENT_LINES {
        recent.pop_front();
    }
    recent.push_back((at, format!("{word} {target}: {text}")));
}

/// Write one line, when the level and target allow it.
pub fn say(level: Level, target: &str, args: Arguments) {
    if !on(level, target) {
        return;
    }
    keep(level, target, &format!("{args}"));
    let prefix = settings().prefix;
    #[cfg(target_os = "android")]
    {
        android::write(level, prefix, &format!("{args}"));
    }
    #[cfg(not(target_os = "android"))]
    if level <= Level::Warn {
        eprintln!("{prefix}: {args}");
    } else {
        println!("{prefix}: {args}");
    }
}

/// On Android the lines go to the system log, read with `adb logcat -s
/// glass`, since a program there has no terminal.
#[cfg(target_os = "android")]
mod android {
    use super::Level;
    use std::ffi::{c_char, c_int, CString};

    #[link(name = "log")]
    extern "C" {
        fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
    }

    pub fn write(level: Level, tag: &str, text: &str) {
        let priority = match level {
            Level::Error => 6,
            Level::Warn => 5,
            Level::Info => 4,
            _ => 3,
        };
        let (Ok(tag), Ok(text)) = (CString::new(tag), CString::new(text)) else {
            return;
        };
        // SAFETY: two C strings that live for the call, which copies them.
        unsafe {
            __android_log_write(priority, tag.as_ptr(), text.as_ptr());
        }
    }
}

/// `say!(Info, "display", "meter={name}")`: a line at a level about a target.
#[macro_export]
macro_rules! say {
    ($level:ident, $target:expr, $($arg:tt)*) => {
        $crate::say($crate::Level::$level, $target, format_args!($($arg)*))
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_parse_and_order() {
        assert_eq!(Level::parse("Verbose"), Some(Level::Verbose));
        assert_eq!(Level::parse("off"), Some(Level::Error));
        assert_eq!(Level::parse("loud"), None);
        assert!(
            Level::Trace > Level::Verbose
                && Level::Verbose > Level::Info
                && Level::Info > Level::Warn
        );
    }

    /// The last lines are kept, oldest first, with their time; only what
    /// the gate lets through is kept.
    #[test]
    fn the_last_lines_are_kept_for_a_report() {
        say(Level::Warn, "test-keep", format_args!("one {}", 1));
        say(Level::Error, "test-keep", format_args!("two"));
        let lines: Vec<String> = recent()
            .into_iter()
            .filter(|(_, l)| l.contains("test-keep"))
            .map(|(at, l)| {
                assert!(at > 1_700_000_000, "a time since 1970");
                l
            })
            .collect();
        assert_eq!(lines, vec!["warn test-keep: one 1", "error test-keep: two"]);
        let before = recent().len();
        say(
            Level::Trace,
            "test-keep",
            format_args!("not within the level"),
        );
        assert_eq!(
            recent().len(),
            before + usize::from(on(Level::Trace, "test-keep"))
        );
    }

    #[test]
    fn the_gate_reads_the_environment_once() {
        // The environment is read at first use; the tests run in one process,
        // so the level is whatever the first reader saw: info unless set.
        assert!(on(Level::Error, "display"));
        assert!(on(Level::Warn, "display"));
        assert_eq!(on(Level::Trace, "display"), level() >= Level::Trace);
    }
}
