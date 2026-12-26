//! A remote's own forecast while its player cannot be reached.
//!
//! The player's plugin asks the forecast's sources and tells every display
//! what they said (`plugin/manager/weather.js`, `metno.js`). A remote whose
//! player is away asks the same sources itself, for the place the player
//! last named, in the same order and as often: Open-Meteo first, MET
//! Norway when it does not answer, every half hour, sooner after a
//! failure. Its reading ends three hours after it was read, as the
//! player's does. The remote sets nothing of its own: the place and the
//! unit are the player's, and a player with the forecast off leaves the
//! remote with no place to ask for.
//!
//! Pure at the top: the addresses asked and what an answer becomes, read as
//! the plugin reads it. The two readers are held to one reading by the
//! recorded answers under `plugin/manager/test/fixtures/forecast`, which
//! the plugin's tests and the tests here both read. The keeper below does
//! the asking on a thread of its own, with the request and the clock
//! handed in, so it is tested without a network.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use lead::{Day, ForecastPlace, Hour, Weather};
use serde_json::Value;

/// The sources by the names the plugin says them under, in the order asked.
pub const FIRST: &str = "Open-Meteo";
pub const SECOND: &str = "MET Norway";
const FIRST_URL: &str = "https://api.open-meteo.com/v1/forecast";
const SECOND_URL: &str = "https://api.met.no/weatherapi/locationforecast/2.0/compact";
/// What a remote says it is to the sources (MET Norway's terms ask for the
/// application's name and version).
const AGENT: &str = concat!(
    "glass-remote/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/foonerd/glass)"
);

/// A forecast is asked for this often, sooner after a failure, and one
/// older than `STALE_S` is no longer shown: the plugin's own numbers.
pub const EVERY_S: i64 = 30 * 60;
pub const RETRY_S: i64 = 5 * 60;
/// With no network at all (a machine just woken, a link not yet up) the
/// forecast is asked for again soon: after ten seconds, then each wait
/// twice the last, up to the five minutes.
pub const SOON_S: i64 = 10;
pub const STALE_S: i64 = 3 * 60 * 60;
const LIMIT_BYTES: u64 = 256 * 1024;
const TIMEOUT: Duration = Duration::from_secs(15);

/// How long to wait after a failure, `offline` asks in a row having found
/// no network at all.
pub fn retry_after(offline: u32) -> i64 {
    if offline == 0 {
        return RETRY_S;
    }
    RETRY_S.min(SOON_S << (offline - 1).min(8))
}

/// The address the first source is asked at for a place.
pub fn first_url(place: &ForecastPlace) -> String {
    format!(
        "{}?latitude={}&longitude={}&current=temperature_2m,weather_code,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max&hourly=temperature_2m,weather_code,is_day&forecast_days=7&timezone=auto&temperature_unit={}",
        first_base(),
        place.latitude,
        place.longitude,
        if place.unit == "F" { "fahrenheit" } else { "celsius" }
    )
}

/// The address the second source is asked at for a place.
pub fn second_url(place: &ForecastPlace) -> String {
    format!(
        "{}?lat={}&lon={}",
        second_base(),
        place.latitude,
        place.longitude
    )
}

/// The sources' addresses, or the ones a test bench names in their place
/// (`GLASS_FORECAST_FIRST`, `GLASS_FORECAST_SECOND`).
fn first_base() -> String {
    base_of("GLASS_FORECAST_FIRST", FIRST_URL)
}

fn second_base() -> String {
    base_of("GLASS_FORECAST_SECOND", SECOND_URL)
}

fn base_of(variable: &str, own: &str) -> String {
    match std::env::var(variable) {
        Ok(other) if !other.trim().is_empty() => other.trim().to_string(),
        _ => own.to_string(),
    }
}

/// A number of an answer within its bounds, as the plugin takes one: a
/// number, or a text that begins with one.
fn number(value: Option<&Value>, low: f64, high: f64) -> Option<f64> {
    let n = match value? {
        Value::Number(n) => n.as_f64()?,
        Value::String(text) => leading_number(text)?,
        _ => return None,
    };
    (n.is_finite() && n >= low && n <= high).then_some(n)
}

/// The number a text begins with, where it begins with one.
fn leading_number(text: &str) -> Option<f64> {
    let text = text.trim_start();
    let bytes = text.as_bytes();
    let mut end = 0;
    let mut digits = 0;
    if matches!(bytes.first(), Some(b'+' | b'-')) {
        end = 1;
    }
    while bytes.get(end).is_some_and(u8::is_ascii_digit) {
        end += 1;
        digits += 1;
    }
    if bytes.get(end) == Some(&b'.') {
        let mut after = end + 1;
        while bytes.get(after).is_some_and(u8::is_ascii_digit) {
            after += 1;
            digits += 1;
        }
        if digits > 0 {
            end = after;
        }
    }
    if digits == 0 {
        return None;
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let mut after = end + 1;
        if matches!(bytes.get(after), Some(b'+' | b'-')) {
            after += 1;
        }
        let from = after;
        while bytes.get(after).is_some_and(u8::is_ascii_digit) {
            after += 1;
        }
        if after > from {
            end = after;
        }
    }
    text[..end].parse().ok()
}

/// A number rounded as the plugin rounds one: a half goes up.
fn rounded(n: f64) -> f64 {
    let floor = n.floor();
    if n - floor >= 0.5 {
        floor + 1.0
    } else {
        floor
    }
}

/// Days since 1970-01-01 of a date in the Gregorian calendar.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = year - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The digits of `text` from `at`, `count` of them, as a number.
fn digits(text: &[u8], at: usize, count: usize) -> Option<i64> {
    let part = text.get(at..at + count)?;
    part.iter().try_fold(0i64, |sum, byte| {
        byte.is_ascii_digit()
            .then(|| sum * 10 + i64::from(byte - b'0'))
    })
}

/// The day a text names as `YYYY-MM-DD`, in days since 1970.
fn day_of(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    let (year, month, day) = (
        digits(bytes, 0, 4)?,
        digits(bytes, 5, 2)?,
        digits(bytes, 8, 2)?,
    );
    let shaped = bytes.get(4) == Some(&b'-') && bytes.get(7) == Some(&b'-');
    (shaped && (1..=12).contains(&month) && (1..=31).contains(&day))
        .then(|| days_from_civil(year, month, day))
}

/// The moment a text names as `YYYY-MM-DDTHH:MM`, with or without seconds
/// and a closing `Z`, read as universal time: milliseconds since 1970 and
/// the hour it names.
fn moment_of(text: &str) -> Option<(i64, u8)> {
    let bytes = text.as_bytes();
    let days = day_of(text.get(..10)?)?;
    let (hour, minute) = (digits(bytes, 11, 2)?, digits(bytes, 14, 2)?);
    let shaped = bytes.get(10) == Some(&b'T') && bytes.get(13) == Some(&b':');
    let second = match bytes.get(16) {
        None | Some(b'Z') => 0,
        Some(b':') => digits(bytes, 17, 2)?,
        Some(_) => return None,
    };
    (shaped && hour < 24 && minute < 60 && second < 60).then(|| {
        (
            (days * 86_400 + hour * 3600 + minute * 60 + second) * 1000,
            hour as u8,
        )
    })
}

/// The entry of a list an answer carries, where it is a list and has one.
fn at(list: Option<&Value>, index: usize) -> Option<&Value> {
    list?.as_array()?.get(index)
}

/// Whether a value of an answer counts as a number other than nothing, as
/// the plugin counts the hourly day mark: a missing one does.
fn counts(value: Option<&Value>) -> bool {
    match value {
        None => true,
        Some(Value::Null) => false,
        Some(Value::Bool(yes)) => *yes,
        Some(Value::Number(n)) => n.as_f64().is_none_or(|n| n != 0.0),
        Some(Value::String(text)) => {
            let text = text.trim();
            !text.is_empty() && text.parse::<f64>() != Ok(0.0)
        }
        Some(Value::Array(list)) => !list.is_empty(),
        Some(Value::Object(_)) => true,
    }
}

/// Whether a value of an answer is there at all, as the plugin asks it.
fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(yes)) => *yes,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Array(_) | Value::Object(_)) => true,
    }
}

/// What the first source's answer becomes: now, today, the next 24 hours
/// from the next whole hour at the place and the week, the reading ending
/// `STALE_S` after `now_ms`. None where the answer is no forecast.
pub fn first_reading(body: &str, place: &ForecastPlace, now_ms: i64) -> Option<Weather> {
    let json: Value = serde_json::from_str(body).ok()?;
    let (daily, hourly, current) = (json.get("daily"), json.get("hourly"), json.get("current"));
    let of = |part: Option<&Value>, key: &str| part.and_then(|part| part.get(key)).cloned();
    // The source's times are the place's own; its offset from UTC puts now in them.
    let offset = number(json.get("utc_offset_seconds"), -50_400.0, 50_400.0).unwrap_or(0.0);
    let local_now = now_ms + (offset * 1000.0) as i64;
    let (times, temps, codes, marks) = (
        of(hourly, "time"),
        of(hourly, "temperature_2m"),
        of(hourly, "weather_code"),
        of(hourly, "is_day"),
    );
    let mut hours = Vec::new();
    for (i, time) in times
        .as_ref()
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .enumerate()
    {
        if hours.len() >= 24 {
            break;
        }
        let when = time.as_str().and_then(moment_of);
        let temp = number(at(temps.as_ref(), i), -150.0, 150.0);
        let code = number(at(codes.as_ref(), i), 0.0, 99.0);
        let (Some((when, hour)), Some(temp), Some(code)) = (when, temp, code) else {
            continue;
        };
        if when < local_now {
            continue;
        }
        hours.push(Hour {
            hour,
            temp: temp as f32,
            code: code as u8,
            day: counts(at(marks.as_ref(), i)),
        });
    }
    let (dates, lows, highs, skies) = (
        of(daily, "time"),
        of(daily, "temperature_2m_min"),
        of(daily, "temperature_2m_max"),
        of(daily, "weather_code"),
    );
    let mut days = Vec::new();
    for (i, date) in dates
        .as_ref()
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .enumerate()
    {
        if days.len() >= 7 {
            break;
        }
        let when = date.as_str().and_then(day_of);
        let low = number(at(lows.as_ref(), i), -150.0, 150.0);
        let high = number(at(highs.as_ref(), i), -150.0, 150.0);
        let code = number(at(skies.as_ref(), i), 0.0, 99.0);
        let (Some(when), Some(low), Some(high), Some(code)) = (when, low, high, code) else {
            continue;
        };
        days.push(Day {
            weekday: (when + 4).rem_euclid(7) as u8,
            code: code as u8,
            low: low as f32,
            high: high as f32,
        });
    }
    let high = number(at(highs.as_ref(), 0), -150.0, 150.0)?;
    let low = number(at(lows.as_ref(), 0), -150.0, 150.0)?;
    let today = number(at(skies.as_ref(), 0), 0.0, 99.0)?;
    let code = number(of(current, "weather_code").as_ref(), 0.0, 99.0);
    let chances = of(daily, "precipitation_probability_max");
    let rain = number(at(chances.as_ref(), 0), 0.0, 100.0);
    let night = of(current, "is_day")
        .as_ref()
        .and_then(Value::as_f64)
        .is_some_and(|mark| mark == 0.0);
    let at = now_ms.div_euclid(1000);
    Some(Weather {
        place: place.name.clone(),
        unit: place.unit.clone(),
        now: number(of(current, "temperature_2m").as_ref(), -150.0, 150.0).map(|n| n as f32),
        code: code.unwrap_or(today) as u8,
        day: !night,
        today: today as u8,
        low: low as f32,
        high: high as f32,
        rain: rain.map(|chance| rounded(chance) as u8),
        at,
        until: at + STALE_S,
        hours,
        days,
    })
}

/// A moment in the reader's own zone, for the second source, which says
/// its times in universal time: the hour, the weekday (0 Sunday) and the
/// date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Local {
    pub hour: u32,
    pub weekday: u32,
    pub date: (i32, u32, u32),
}

/// A moment as this machine's own zone has it.
pub fn local_here(epoch_ms: i64) -> Local {
    let wall = overlay::Wall::local_at(epoch_ms);
    Local {
        hour: wall.hour,
        weekday: wall.weekday,
        date: (wall.year, wall.month, wall.day),
    }
}

/// MET Norway's sky symbol as a WMO code, the suffix of its time of day
/// dropped; a stranger is a cloud.
fn wmo(symbol: &str) -> u8 {
    let lower = symbol.to_lowercase();
    let kind = ["_day", "_night", "_polartwilight"]
        .iter()
        .find_map(|suffix| lower.strip_suffix(suffix))
        .unwrap_or(&lower);
    if kind.contains("thunder") {
        return if kind.starts_with("heavy") { 96 } else { 95 };
    }
    match kind {
        "clearsky" => 0,
        "fair" => 1,
        "partlycloudy" => 2,
        "cloudy" => 3,
        "fog" => 45,
        "lightrain" => 61,
        "rain" => 63,
        "heavyrain" => 65,
        "lightrainshowers" => 80,
        "rainshowers" => 81,
        "heavyrainshowers" => 82,
        "lightsleet" | "sleet" | "lightsleetshowers" | "sleetshowers" => 66,
        "heavysleet" | "heavysleetshowers" => 67,
        "lightsnow" => 71,
        "snow" => 73,
        "heavysnow" => 75,
        "lightsnowshowers" | "snowshowers" => 85,
        "heavysnowshowers" => 86,
        _ => 3,
    }
}

/// Day or night from the symbol's suffix; a symbol without one, or none,
/// takes the hour: seven to eighteen is day.
fn is_day(symbol: Option<&str>, hour: u32) -> bool {
    let lower = symbol.unwrap_or_default().to_lowercase();
    if lower.ends_with("_night") {
        return false;
    }
    if lower.ends_with("_day") || lower.ends_with("_polartwilight") {
        return true;
    }
    (7..=18).contains(&hour)
}

/// A temperature the second source said in Celsius, in the unit wanted:
/// Fahrenheit to a tenth.
fn degrees(celsius: f64, unit: &str) -> f32 {
    if unit == "F" {
        (rounded((celsius * 9.0 / 5.0 + 32.0) * 10.0) / 10.0) as f32
    } else {
        celsius as f32
    }
}

struct Entry {
    when: i64,
    temp: f64,
    symbol: Option<String>,
    hourly: bool,
    local: Local,
}

/// What the second source's answer becomes, in the very shape the first's
/// has: now from its first entry, the next 24 hourly entries, and the week
/// from the entries of each day (at least two), the hours and the days told
/// in the reader's own zone by `local`. It carries no chance of rain. None
/// where the answer is no forecast.
pub fn second_reading(
    body: &str,
    place: &ForecastPlace,
    now_ms: i64,
    local: &dyn Fn(i64) -> Local,
) -> Option<Weather> {
    let json: Value = serde_json::from_str(body).ok()?;
    let series = json.get("properties")?.get("timeseries")?.as_array()?;
    let unit = place.unit.as_str();
    let mut entries = Vec::new();
    for entry in series {
        let when = entry
            .get("time")
            .and_then(Value::as_str)
            .and_then(moment_of);
        let data = entry.get("data");
        let temp = number(
            data.and_then(|data| data.pointer("/instant/details/air_temperature")),
            -150.0,
            150.0,
        );
        let (Some((when, _)), Some(temp)) = (when, temp) else {
            continue;
        };
        // The sky an entry tells: the next hour's where it has one, else
        // the next six hours', else the next twelve.
        let symbol = ["next_1_hours", "next_6_hours", "next_12_hours"]
            .iter()
            .find_map(|span| {
                data?
                    .get(span)?
                    .pointer("/summary/symbol_code")?
                    .as_str()
                    .filter(|symbol| !symbol.is_empty())
            })
            .map(str::to_string);
        entries.push(Entry {
            when,
            temp,
            symbol,
            hourly: truthy(data.and_then(|data| data.get("next_1_hours"))),
            local: local(when),
        });
    }
    let first = entries.first()?;
    let mut hours = Vec::new();
    for entry in &entries {
        if hours.len() >= 24 {
            break;
        }
        let Some(symbol) = entry.symbol.as_deref() else {
            continue;
        };
        if !entry.hourly || entry.when < now_ms {
            continue;
        }
        hours.push(Hour {
            hour: entry.local.hour as u8,
            temp: degrees(entry.temp, unit),
            code: wmo(symbol),
            day: is_day(Some(symbol), entry.local.hour),
        });
    }
    let mut by_day: Vec<Vec<&Entry>> = Vec::new();
    for entry in &entries {
        match by_day.last_mut() {
            Some(day) if day[0].local.date == entry.local.date => day.push(entry),
            _ => by_day.push(vec![entry]),
        }
    }
    let mut days = Vec::new();
    for day in &by_day {
        if days.len() >= 7 || day.len() < 2 {
            continue;
        }
        let low = day.iter().map(|e| e.temp).fold(f64::INFINITY, f64::min);
        let high = day.iter().map(|e| e.temp).fold(f64::NEG_INFINITY, f64::max);
        // The day's sky is the one told nearest midday, the earlier of two as near.
        let from_noon = |entry: &Entry| (i64::from(entry.local.hour) - 12).abs();
        let mut nearest: Option<&Entry> = None;
        for entry in day.iter().filter(|entry| entry.symbol.is_some()) {
            if nearest.is_none_or(|held| from_noon(entry) < from_noon(held)) {
                nearest = Some(entry);
            }
        }
        let Some(symbol) = nearest.and_then(|entry| entry.symbol.as_deref()) else {
            continue;
        };
        days.push(Day {
            weekday: day[0].local.weekday as u8,
            code: wmo(symbol),
            low: degrees(low, unit),
            high: degrees(high, unit),
        });
    }
    let today = days.first()?.clone();
    let at = now_ms.div_euclid(1000);
    Some(Weather {
        place: place.name.clone(),
        unit: place.unit.clone(),
        now: Some(degrees(first.temp, unit)),
        code: first.symbol.as_deref().map_or(today.code, wmo),
        day: is_day(first.symbol.as_deref(), first.local.hour),
        today: today.code,
        low: today.low,
        high: today.high,
        rain: None,
        at,
        until: at + STALE_S,
        hours,
        days,
    })
}

/// Why a request brought no answer: no network at all (the name not
/// found, no connection), which is asked again soon, or anything else (a
/// refusal, a timeout), which waits the five minutes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    NoNetwork(String),
    Other(String),
}

impl Refusal {
    fn why(&self) -> &str {
        match self {
            Refusal::NoNetwork(why) | Refusal::Other(why) => why,
        }
    }
}

/// One request over the web, the remote identifying itself.
pub fn ask_the_web(url: &str) -> Result<String, Refusal> {
    let refusal = |e: ureq::Error| {
        let why: String = e.to_string().chars().take(120).collect();
        match e {
            ureq::Error::HostNotFound | ureq::Error::ConnectionFailed | ureq::Error::Io(_) => {
                Refusal::NoNetwork(why)
            }
            _ => Refusal::Other(why),
        }
    };
    ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .build()
        .new_agent()
        .get(url)
        .header("User-Agent", AGENT)
        .call()
        .map_err(refusal)?
        .body_mut()
        .with_config()
        .limit(LIMIT_BYTES)
        .read_to_string()
        .map_err(refusal)
}

/// What the keeper says of itself, for the remote's page.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Said {
    /// Why the last ask brought no reading, or what the first source said
    /// when the second served; empty when the first served and before any
    /// ask.
    pub problem: String,
    /// When the next ask is due, in seconds since 1970; 0 while nothing is
    /// asked for.
    pub next_at: i64,
}

#[derive(Default)]
struct State {
    /// The place to ask for and when the reading held was read (0 with
    /// none held); none while nothing is to be asked.
    wanted: Option<(ForecastPlace, i64)>,
    /// A reading read since the last take, and the source that served it.
    fresh: Option<(Weather, &'static str)>,
    said: Said,
}

struct Shared {
    stop: AtomicBool,
    state: Mutex<State>,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// The asking and the keeping of time, a step at a time: the thread steps
/// it four times a second, a test as it likes.
struct Keeper {
    ask: Box<dyn Fn(&str) -> Result<String, Refusal> + Send>,
    now_ms: Box<dyn Fn() -> i64 + Send>,
    local: Box<dyn Fn(i64) -> Local + Send>,
    /// The place the marks below are of.
    place: Option<ForecastPlace>,
    /// When the last reading of this keeper's own was read.
    read_at: i64,
    /// When the last ask failed, and how long to wait after it.
    failed_at: i64,
    wait: i64,
    /// How many asks in a row found no network at all.
    offline: u32,
    /// The problem the log was last told, so one that lasts is said once.
    problem_said: String,
}

impl Keeper {
    fn step(&mut self, shared: &Shared) {
        let wanted = shared.state().wanted.clone();
        let Some((place, held_at)) = wanted else {
            if self.place.take().is_some() {
                shared.state().said = Said::default();
            }
            return;
        };
        if self.place.as_ref() != Some(&place) {
            self.place = Some(place.clone());
            (self.read_at, self.failed_at, self.wait, self.offline) = (0, 0, 0, 0);
            self.problem_said.clear();
        }
        let now_ms = (self.now_ms)();
        let now = now_ms.div_euclid(1000);
        let due = (held_at.max(self.read_at) + EVERY_S).max(self.failed_at + self.wait);
        if now < due {
            shared.state().said.next_at = due;
            return;
        }
        let first = (self.ask)(&first_url(&place)).and_then(|body| {
            first_reading(&body, &place, now_ms).ok_or(Refusal::Other("not a forecast".into()))
        });
        let read = match first {
            Ok(reading) => Ok((reading, FIRST, String::new())),
            Err(first_why) => (self.ask)(&second_url(&place))
                .and_then(|body| {
                    second_reading(&body, &place, now_ms, &*self.local)
                        .ok_or(Refusal::Other("not a forecast".into()))
                })
                .map(|reading| {
                    let said = format!("{FIRST} did not answer ({})", first_why.why());
                    (reading, SECOND, said)
                })
                .map_err(|second_why| (first_why, second_why)),
        };
        let mut state = shared.state();
        // The player answered, or named another place, while this was on its way.
        if state.wanted.as_ref().map(|(wanted, _)| wanted) != Some(&place) {
            return;
        }
        match read {
            Ok((reading, source, problem)) => {
                logline::say!(
                    Info,
                    "forecast",
                    "the player cannot be reached: this remote read the forecast itself from {source}{}; it is shown until {} (seconds since 1970) and asked for again in {} minutes",
                    if problem.is_empty() { String::new() } else { format!(" ({problem})") },
                    reading.until,
                    EVERY_S / 60
                );
                (self.read_at, self.failed_at, self.wait, self.offline) = (reading.at, 0, 0, 0);
                self.problem_said.clear();
                state.said = Said {
                    problem,
                    next_at: reading.at + EVERY_S,
                };
                state.fresh = Some((reading, source));
            }
            Err((first_why, second_why)) => {
                let both_offline = matches!(
                    (&first_why, &second_why),
                    (Refusal::NoNetwork(_), Refusal::NoNetwork(_))
                );
                self.offline = if both_offline { self.offline + 1 } else { 0 };
                self.wait = retry_after(self.offline);
                self.failed_at = now;
                let problem: String = format!(
                    "{FIRST}: {}; {SECOND}: {}",
                    first_why.why(),
                    second_why.why()
                )
                .chars()
                .take(240)
                .collect();
                if self.wait < RETRY_S {
                    logline::say!(
                        Info,
                        "forecast",
                        "this remote's own forecast: no network yet; asking again in {} s",
                        self.wait
                    );
                } else if self.problem_said != problem {
                    logline::say!(
                        Warn,
                        "forecast",
                        "this remote's own forecast was not read: {problem}; asked for again every {} minutes",
                        RETRY_S / 60
                    );
                    self.problem_said.clone_from(&problem);
                }
                state.said = Said {
                    problem,
                    next_at: now + self.wait,
                };
            }
        }
    }
}

/// A remote's own forecast: told each second whether one is wanted and for
/// which place, it asks when one is due and hands over what it read.
/// Dropped with the session, which ends its thread.
pub struct OwnForecast {
    shared: Arc<Shared>,
}

impl OwnForecast {
    /// The keeper on a thread of its own, asking over the web by this
    /// machine's clock and zone. It asks nothing until told a place.
    pub fn start() -> Self {
        let shared = Arc::new(Shared {
            stop: AtomicBool::new(false),
            state: Mutex::new(State::default()),
        });
        let mut keeper = Keeper::new(
            Box::new(ask_the_web),
            Box::new(|| {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_millis() as i64)
            }),
            Box::new(local_here),
        );
        let theirs = shared.clone();
        let spawned = std::thread::Builder::new()
            .name("own-forecast".into())
            .spawn(move || {
                while !theirs.stop.load(Ordering::Acquire) {
                    keeper.step(&theirs);
                    std::thread::sleep(Duration::from_millis(250));
                }
            });
        if let Err(why) = spawned {
            logline::say!(
                Warn,
                "forecast",
                "this remote cannot ask for a forecast of its own: {why}"
            );
        }
        OwnForecast { shared }
    }

    /// Whether a forecast of this remote's own is wanted: the place to ask
    /// for and when the reading held was read (0 with none held), or
    /// nothing while the player is there or no place is known.
    pub fn want(&self, wanted: Option<(&ForecastPlace, i64)>) {
        let mut state = self.shared.state();
        let same = match (&state.wanted, &wanted) {
            (Some((place, at)), Some((wanted, wanted_at))) => place == *wanted && at == wanted_at,
            (None, None) => true,
            _ => false,
        };
        if !same {
            state.wanted = wanted.map(|(place, at)| (place.clone(), at));
            if state.wanted.is_none() {
                state.fresh = None;
            }
        }
    }

    /// A reading read since the last take, and the source that served it.
    pub fn take(&self) -> Option<(Weather, &'static str)> {
        self.shared.state().fresh.take()
    }

    pub fn said(&self) -> Said {
        self.shared.state().said.clone()
    }
}

impl Drop for OwnForecast {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
    }
}

impl Keeper {
    fn new(
        ask: Box<dyn Fn(&str) -> Result<String, Refusal> + Send>,
        now_ms: Box<dyn Fn() -> i64 + Send>,
        local: Box<dyn Fn(i64) -> Local + Send>,
    ) -> Self {
        Keeper {
            ask,
            now_ms,
            local,
            place: None,
            read_at: 0,
            failed_at: 0,
            wait: 0,
            offline: 0,
            problem_said: String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::atomic::AtomicI64;

    const FOLDER: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../plugin/manager/test/fixtures/forecast/"
    );

    fn fixture(name: &str) -> String {
        std::fs::read_to_string(format!("{FOLDER}{name}"))
            .unwrap_or_else(|e| panic!("{FOLDER}{name}: {e}"))
    }

    fn place_of(case: &Value) -> ForecastPlace {
        ForecastPlace::of(
            case["place"]["name"].as_str().unwrap(),
            case["unit"].as_str().unwrap(),
            case["place"]["latitude"].as_f64(),
            case["place"]["longitude"].as_f64(),
        )
        .expect("a place")
    }

    /// The rule's one place: every recorded answer of both sources becomes
    /// here the very reading the plugin's reader made of it, and each
    /// place is asked for at the very address the plugin asks at.
    #[test]
    fn each_recorded_answer_becomes_the_reading_the_plugin_makes_of_it() {
        let cases: Vec<Value> = serde_json::from_str(&fixture("cases.json")).unwrap();
        assert!(cases.len() >= 7, "the cases are there");
        let mut sources = std::collections::BTreeSet::new();
        for case in &cases {
            let name = case["name"].as_str().unwrap();
            let place = place_of(case);
            let now_ms = case["now_ms"].as_i64().unwrap();
            let body = fixture(case["body"].as_str().unwrap());
            let kept: Value =
                serde_json::from_str(&fixture(case["reading"].as_str().unwrap())).unwrap();
            let mut expected: Weather = serde_json::from_value(kept.clone()).unwrap();
            expected.until = expected.at + STALE_S;
            let offset = case["offset_minutes"].as_i64().unwrap() as i32;
            let local = move |ms: i64| {
                let wall = overlay::Wall::at(ms, offset, "");
                Local {
                    hour: wall.hour,
                    weekday: wall.weekday,
                    date: (wall.year, wall.month, wall.day),
                }
            };
            let source = case["source"].as_str().unwrap();
            let (read, url) = if source == FIRST {
                (first_reading(&body, &place, now_ms), first_url(&place))
            } else {
                assert_eq!(source, SECOND, "{name}");
                (
                    second_reading(&body, &place, now_ms, &local),
                    second_url(&place),
                )
            };
            assert_eq!(read, Some(expected), "{name}");
            assert_eq!(url, case["url"].as_str().unwrap(), "{name}: the address");
            assert_eq!(kept["source"].as_str(), Some(source), "{name}");
            sources.insert(source.to_string());
        }
        assert_eq!(
            sources.into_iter().collect::<Vec<_>>(),
            [SECOND, FIRST],
            "both sources are among the cases"
        );
    }

    #[test]
    fn what_is_no_forecast_is_none_and_the_waits_are_the_plugins() {
        let place = ForecastPlace::of("Somewhere", "C", Some(1.0), Some(2.0)).unwrap();
        for body in ["<html>", "{}", "7", r#"{"daily":{"time":["2026-01-01"]}}"#] {
            assert_eq!(first_reading(body, &place, 0), None, "{body}");
        }
        let utc = |_| Local {
            hour: 8,
            weekday: 4,
            date: (2025, 10, 9),
        };
        for body in [
            "<html>",
            r#"{"properties":{"timeseries":[]}}"#,
            r#"{"properties":{"timeseries":[{"time":"2025-10-09T08:00:00Z","data":{"instant":{"details":{}}}}]}}"#,
        ] {
            assert_eq!(second_reading(body, &place, 0, &utc), None, "{body}");
        }
        assert_eq!(
            [
                retry_after(0),
                retry_after(1),
                retry_after(2),
                retry_after(5),
                retry_after(6),
                retry_after(60)
            ],
            [RETRY_S, 10, 20, 160, RETRY_S, RETRY_S]
        );
        assert_eq!(moment_of("2025-10-09T10:00"), Some((1_760_004_000_000, 10)));
        assert_eq!(
            moment_of("2025-10-09T08:00:00Z"),
            Some((1_759_996_800_000, 8))
        );
        assert_eq!(moment_of("2025-10-09 10:00"), None);
        assert_eq!(moment_of("2025-13-09T10:00"), None);
        assert_eq!(day_of("1970-01-01"), Some(0));
        assert_eq!(
            [rounded(63.5), rounded(63.4), rounded(-2.5)],
            [64.0, 63.0, -2.0]
        );
        assert_eq!(
            [
                leading_number("12.5"),
                leading_number(" -3e1x"),
                leading_number("warm"),
                leading_number(".5")
            ],
            [Some(12.5), Some(-30.0), None, Some(0.5)]
        );
        assert_eq!(
            [
                wmo("clearsky_day"),
                wmo("HeavyRainAndThunder"),
                wmo("lightsleetshowers_night"),
                wmo("new_polartwilight")
            ],
            [0, 96, 66, 3]
        );
        assert_eq!(
            [
                is_day(Some("rain"), 6),
                is_day(Some("rain"), 18),
                is_day(Some("fair_night"), 12),
                is_day(None, 7)
            ],
            [false, true, false, true]
        );
        assert_eq!(
            [degrees(10.0, "F"), degrees(20.0, "F"), degrees(-3.7, "C")],
            [50.0, 68.0, -3.7]
        );
    }

    /// A keeper with a clock and a web of the test's own: the answers in
    /// the order asked, and every address asked.
    struct World {
        keeper: Keeper,
        shared: Shared,
        clock: Arc<AtomicI64>,
        asked: Arc<Mutex<Vec<String>>>,
    }

    fn world(answers: Vec<Result<String, Refusal>>) -> World {
        let clock = Arc::new(AtomicI64::new(1_800_000_000_000));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let answers = Mutex::new(VecDeque::from(answers));
        let (theirs, said) = (clock.clone(), asked.clone());
        World {
            keeper: Keeper::new(
                Box::new(move |url| {
                    said.lock().unwrap().push(url.to_string());
                    answers
                        .lock()
                        .unwrap()
                        .pop_front()
                        .unwrap_or(Err(Refusal::Other("nothing more to answer".into())))
                }),
                Box::new(move || theirs.load(Ordering::Acquire)),
                Box::new(|ms| {
                    let wall = overlay::Wall::at(ms, 0, "");
                    Local {
                        hour: wall.hour,
                        weekday: wall.weekday,
                        date: (wall.year, wall.month, wall.day),
                    }
                }),
            ),
            shared: Shared {
                stop: AtomicBool::new(false),
                state: Mutex::new(State::default()),
            },
            clock,
            asked,
        }
    }

    impl World {
        fn want(&self, wanted: Option<(&ForecastPlace, i64)>) {
            self.shared.state().wanted = wanted.map(|(place, at)| (place.clone(), at));
        }
        fn step(&mut self) -> Option<(Weather, &'static str)> {
            self.keeper.step(&self.shared);
            self.shared.state().fresh.take()
        }
        fn pass(&self, seconds: i64) {
            self.clock.fetch_add(seconds * 1000, Ordering::AcqRel);
        }
        fn now(&self) -> i64 {
            self.clock.load(Ordering::Acquire) / 1000
        }
        fn asked(&self) -> usize {
            self.asked.lock().unwrap().len()
        }
    }

    /// An answer of the first source that is a forecast whenever read.
    fn answer() -> Result<String, Refusal> {
        Ok(r#"{"utc_offset_seconds":0,"current":{"temperature_2m":3.5,"weather_code":2,"is_day":1},"daily":{"time":["2027-01-15"],"weather_code":[61],"temperature_2m_max":[5.5],"temperature_2m_min":[-1.5],"precipitation_probability_max":[40]},"hourly":{"time":[],"temperature_2m":[],"weather_code":[],"is_day":[]}}"#.to_string())
    }

    fn oslo() -> ForecastPlace {
        ForecastPlace::of("Oslo, Norway", "C", Some(59.9139), Some(10.7522)).unwrap()
    }

    /// Nothing is asked while nothing is wanted. With a place and no
    /// reading held the ask is at once; with a reading held it waits for
    /// the half hour from when that was read, and then every half hour
    /// from its own.
    #[test]
    fn it_asks_when_a_reading_is_due_and_not_before() {
        let mut w = world(vec![answer(), answer(), answer()]);
        assert_eq!(w.step(), None);
        assert_eq!(w.asked(), 0, "nothing wanted: nothing asked");
        let place = oslo();
        // The player's last reading is ten minutes old as the player goes away.
        let held_at = w.now() - 600;
        w.want(Some((&place, held_at)));
        assert_eq!(w.step(), None);
        assert_eq!(w.asked(), 0, "the reading held is not yet half an hour old");
        assert_eq!(w.shared.state().said.next_at, held_at + EVERY_S);
        w.pass(EVERY_S - 600 - 1);
        assert_eq!(w.step(), None, "a second early");
        w.pass(1);
        let (read, source) = w.step().expect("due: asked and read");
        assert_eq!(source, FIRST);
        assert_eq!(
            (
                read.place.as_str(),
                read.unit.as_str(),
                read.at,
                read.until,
                read.today,
                read.rain
            ),
            (
                "Oslo, Norway",
                "C",
                w.now(),
                w.now() + STALE_S,
                61,
                Some(40)
            )
        );
        assert_eq!(w.asked.lock().unwrap()[0], first_url(&place));
        assert!(first_url(&place).contains("latitude=59.9139&longitude=10.7522&"));
        // The session hands the reading to its source and says so; the next is half an hour on.
        w.want(Some((&place, read.at)));
        w.pass(EVERY_S - 1);
        assert_eq!(w.step(), None);
        assert_eq!(w.asked(), 1);
        w.pass(1);
        assert!(w.step().is_some(), "half an hour after its own reading");
        // A remote started with no reading held, or one long over, asks at once.
        let mut cold = world(vec![answer()]);
        cold.want(Some((&place, 0)));
        assert!(cold.step().is_some());
        // And the player answering ends the asking.
        w.want(None);
        w.pass(10 * EVERY_S);
        assert_eq!(w.step(), None);
        assert_eq!(w.asked(), 2);
        assert_eq!(w.shared.state().said, Said::default());
    }

    /// The first source failing, the second is asked in the same breath
    /// and its reading says so. Both failing waits five minutes; both
    /// finding no network at all waits ten seconds, then twice as long.
    #[test]
    fn the_second_source_serves_when_the_first_does_not_and_failures_wait() {
        let met = fixture("met-norway-reykjavik.json");
        let no_network = || Err(Refusal::NoNetwork("no route".into()));
        let refused = || Err(Refusal::Other("http status: 503".into()));
        let mut w = world(vec![
            refused(),
            Ok(met),
            no_network(),
            no_network(),
            no_network(),
            no_network(),
            refused(),
            no_network(),
            answer(),
        ]);
        let place = oslo();
        // The recorded answer is of its own day: the clock is set into it.
        let cases: Vec<Value> = serde_json::from_str(&fixture("cases.json")).unwrap();
        let recorded = cases
            .iter()
            .find(|case| case["name"] == "met-norway-reykjavik-c")
            .unwrap()["now_ms"]
            .as_i64()
            .unwrap();
        w.clock.store(recorded, Ordering::Release);
        w.want(Some((&place, 0)));
        let (read, source) = w.step().expect("the second source served");
        assert_eq!(source, SECOND);
        assert_eq!(
            (read.hours.len(), read.days.len(), read.rain),
            (24, 7, None)
        );
        assert_eq!(
            w.shared.state().said.problem,
            "Open-Meteo did not answer (http status: 503)"
        );
        assert_eq!(
            *w.asked.lock().unwrap(),
            [first_url(&place), second_url(&place)]
        );
        w.want(Some((&place, read.at)));
        w.pass(EVERY_S);
        assert_eq!(w.step(), None, "no network at either");
        assert_eq!(w.shared.state().said.next_at, w.now() + SOON_S);
        assert_eq!(
            w.shared.state().said.problem,
            "Open-Meteo: no route; MET Norway: no route"
        );
        w.pass(SOON_S - 1);
        assert_eq!(w.step(), None);
        assert_eq!(w.asked(), 4, "not before the ten seconds");
        w.pass(1);
        assert_eq!(w.step(), None, "no network again");
        assert_eq!(w.shared.state().said.next_at, w.now() + 2 * SOON_S);
        w.pass(2 * SOON_S);
        assert_eq!(w.step(), None, "a refusal and no network: not both offline");
        assert_eq!(w.shared.state().said.next_at, w.now() + RETRY_S);
        w.pass(RETRY_S - 1);
        assert_eq!(w.step(), None);
        assert_eq!(w.asked(), 8);
        w.pass(1);
        let (read, source) = w.step().expect("the first source again");
        assert_eq!((source, read.at), (FIRST, w.now()));
        assert_eq!(w.shared.state().said.problem, "");
    }

    /// A reading on its way when the player answers, or names another
    /// place, is not handed over; another place is asked for at once.
    #[test]
    fn a_reading_for_what_is_no_longer_wanted_is_dropped() {
        let mut w = world(vec![answer(), answer()]);
        let (place, other) = (
            oslo(),
            ForecastPlace::of("Bergen, Norway", "F", Some(60.393), Some(5.3242)).unwrap(),
        );
        w.want(Some((&place, 0)));
        assert!(w.step().is_some());
        w.want(Some((&other, 0)));
        let (read, _) = w
            .step()
            .expect("another place with no reading of its own: asked for at once");
        assert_eq!(
            (read.place.as_str(), read.unit.as_str()),
            ("Bergen, Norway", "F")
        );
        assert!(w.asked.lock().unwrap()[1].contains("temperature_unit=fahrenheit"));
        // The public face of it: a want of nothing lets go of what was read.
        let own = OwnForecast {
            shared: Arc::new(Shared {
                stop: AtomicBool::new(true),
                state: Mutex::new(State::default()),
            }),
        };
        own.want(Some((&place, 5)));
        own.shared.state().fresh = Some((read, FIRST));
        own.want(Some((&place, 5)));
        assert!(
            own.shared.state().fresh.is_some(),
            "the same want changes nothing"
        );
        own.want(None);
        assert_eq!(own.take(), None);
        assert_eq!(own.said(), Said::default());
    }
}
