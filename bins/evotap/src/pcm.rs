//! The tap as an ALSA PCM: `type evotap` in the player's chain, with a
//! `slave` like any filter plugin. The stream passes through byte for byte
//! in the format the player and the slave agreed, so PCM, DoP and native
//! DSD stay bit-perfect. On the way the audio thread copies the samples
//! across the relay, and a thread of the tap's own measures them and
//! publishes into the ring: peak, RMS and the spectrum of linear audio,
//! the density level of one-bit audio.
//!
//! Configuration keys beside `slave`: `ring`, `hop`, `slots`,
//! as for the scope.

use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use tap::fifo::ignore_sigpipe;
use tap::measure::{self, Measure, Shape};
use tap::pace::{Heard, Timeline, Word};
use tap::relay::{self, room_for, whole_frames, Chunk, Event, Relay};
use tap::ring::now_ns;
use tap::sample::Layout;

use crate::ffi::{snd_config_t, snd_pcm_t};
use crate::{note, settings_from, Settings};

#[allow(non_camel_case_types)]
mod ext {
    use super::*;

    #[repr(C)]
    pub struct snd_pcm_hw_params_t {
        _private: [u8; 0],
    }
    #[repr(C)]
    pub struct snd_output_t {
        _private: [u8; 0],
    }
    #[repr(C)]
    pub struct snd_pcm_channel_area_t {
        pub addr: *mut c_void,
        pub first: c_uint,
        pub step: c_uint,
    }

    /// The filter plugin handle, as libasound lays it out (protocol 1.0.2).
    #[repr(C)]
    pub struct snd_pcm_extplug_t {
        pub version: c_uint,
        pub name: *const c_char,
        pub callback: *const snd_pcm_extplug_callback_t,
        pub private_data: *mut c_void,
        pub pcm: *mut snd_pcm_t,
        pub stream: c_int,
        pub format: c_int,
        pub subformat: c_int,
        pub channels: c_uint,
        pub rate: c_uint,
        pub slave_format: c_int,
        pub slave_subformat: c_int,
        pub slave_channels: c_uint,
    }

    pub type Transfer = unsafe extern "C" fn(
        *mut snd_pcm_extplug_t,
        *const snd_pcm_channel_area_t,
        c_ulong,
        *const snd_pcm_channel_area_t,
        c_ulong,
        c_ulong,
    ) -> c_long;

    /// The callbacks, in the order libasound declares them.
    #[repr(C)]
    pub struct snd_pcm_extplug_callback_t {
        pub transfer: Option<Transfer>,
        pub close: Option<unsafe extern "C" fn(*mut snd_pcm_extplug_t) -> c_int>,
        pub hw_params:
            Option<unsafe extern "C" fn(*mut snd_pcm_extplug_t, *mut snd_pcm_hw_params_t) -> c_int>,
        pub hw_free: Option<unsafe extern "C" fn(*mut snd_pcm_extplug_t) -> c_int>,
        pub dump: Option<unsafe extern "C" fn(*mut snd_pcm_extplug_t, *mut snd_output_t)>,
        pub init: Option<unsafe extern "C" fn(*mut snd_pcm_extplug_t) -> c_int>,
        pub query_chmaps: Option<unsafe extern "C" fn(*mut snd_pcm_extplug_t) -> *mut c_void>,
        pub get_chmap: Option<unsafe extern "C" fn(*mut snd_pcm_extplug_t) -> *mut c_void>,
        pub set_chmap: Option<unsafe extern "C" fn(*mut snd_pcm_extplug_t, *const c_void) -> c_int>,
    }

    pub const SND_PCM_EXTPLUG_VERSION: c_uint = (1 << 16) | 2;
    pub const SND_PCM_STREAM_PLAYBACK: c_int = 0;

    extern "C" {
        pub fn snd_pcm_extplug_create(
            ext: *mut snd_pcm_extplug_t,
            name: *const c_char,
            root: *mut snd_config_t,
            slave_conf: *mut snd_config_t,
            stream: c_int,
            mode: c_int,
        ) -> c_int;
        pub fn snd_pcm_areas_copy(
            dst: *const snd_pcm_channel_area_t,
            dst_offset: c_ulong,
            src: *const snd_pcm_channel_area_t,
            src_offset: c_ulong,
            channels: c_uint,
            frames: c_ulong,
            format: c_int,
        ) -> c_int;
        pub fn snd_config_search(
            config: *mut snd_config_t,
            key: *const c_char,
            result: *mut *mut snd_config_t,
        ) -> c_int;
        pub fn snd_pcm_hw_params_get_buffer_size(
            params: *const snd_pcm_hw_params_t,
            val: *mut c_ulong,
        ) -> c_int;
        pub fn snd_pcm_hw_params_get_period_size(
            params: *const snd_pcm_hw_params_t,
            val: *mut c_ulong,
            dir: *mut c_int,
        ) -> c_int;
        pub fn snd_pcm_delay(pcm: *mut snd_pcm_t, delayp: *mut c_long) -> c_int;
        pub fn snd_pcm_format_size(format: c_int, samples: c_ulong) -> libc::ssize_t;
    }
}

use ext::*;

/// How long the measuring thread sleeps between looks when nothing comes.
const WAIT_MS: c_int = 100;

/// How many times the measuring thread asks the PCM for its word at one
/// look, at the most.
const ASKS: usize = 4;

/// The stream on hand, from hw_params to the measuring thread.
struct Stream {
    shape: Option<Shape>,
    /// The relay its transfers cross, sized to the stream's buffer.
    relay: Arc<Relay>,
}

/// What the two threads share.
struct Shared {
    /// What the measuring thread sleeps on, the tap's whole life: every
    /// relay of the tap wakes it.
    event: Arc<Event>,
    stream: Mutex<Stream>,
    /// Frames the player keeps ahead of what is heard, as the buffer and
    /// period it asked for say: a period written is heard after them. The
    /// fallback when the PCM cannot say its delay.
    lead: AtomicU32,
    /// The tap's own PCM, for the measuring thread to ask how many frames
    /// stand between the last one written and the sound; the transfer
    /// itself never asks.
    pcm: AtomicPtr<snd_pcm_t>,
    /// Frames of the whole transfers handed over since the tap was
    /// opened, stored as the last thing a transfer does, just before the
    /// PCM counts it: the place in the stream the PCM's word is of.
    handed: AtomicU64,
    /// That count where the stream on hand began: at its hw_params, and
    /// at every prepare since.
    since: AtomicU64,
    /// Bumped by every hw_params; the measuring thread starts afresh.
    generation: AtomicU32,
    reset: AtomicBool,
    stop: AtomicBool,
}

/// The plugin's private data: what the audio thread keeps.
struct Tap {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
    /// The relay of the stream on hand; the measuring thread holds the
    /// same one from the stream's hw_params on.
    relay: Arc<Relay>,
    /// Frames handed over since the tap was opened: where the next
    /// transfer begins in the stream.
    position: u64,
    layout: Option<Layout>,
    channels: usize,
    playback: bool,
    /// Samples of one transfer on their way to the relay, never grown.
    scratch: Vec<i16>,
    /// Set after a panic: the tap copies and nothing more.
    failed: bool,
    /// The tag and the seconds of the audio ring, when the configuration
    /// asks for one; none, and nothing of the ring runs, otherwise.
    audio_asked: Option<(String, u32)>,
    /// The audio ring of the stream on hand: every transfer's bytes as
    /// they are. A new ring per shape, the old gone with its writer.
    audio: Option<tap::audio::Writer>,
    /// Bytes of one frame, every channel, as the stream's format has it.
    frame_bytes: usize,
    /// A transfer whose channels are not interleaved, gathered into frames
    /// for the ring; sized at hw_params to the player's buffer, never grown.
    gather: Vec<u8>,
}

fn tap<'a>(ext: *mut snd_pcm_extplug_t) -> Option<&'a mut Tap> {
    let p = unsafe { (*ext).private_data } as *mut Tap;
    if p.is_null() {
        None
    } else {
        Some(unsafe { &mut *p })
    }
}

impl Tap {
    /// The piece on hand across the relay, marked with its transfer's
    /// arrival and its own place in the stream, a frame being `stride`
    /// samples. Returns the place of the piece after it.
    fn pass(&mut self, now: u64, at: u64, stride: usize) -> u64 {
        self.relay.push(&self.scratch, now, at);
        let frames = (self.scratch.len() / stride.max(1)) as u64;
        self.scratch.clear();
        at + frames
    }

    /// The samples of `frames` frames from `areas`, on the 16-bit scale or
    /// as DSD bytes, across the relay.
    unsafe fn hand_over(
        &mut self,
        areas: *const snd_pcm_channel_area_t,
        offset: usize,
        frames: usize,
    ) {
        let Some(layout) = self.layout else {
            return;
        };
        // The whole transfer arrived now; its hops are placed from here.
        let now = now_ns();
        let width = layout.bytes();
        let dsd = layout.is_dsd();
        // A transfer larger than the scratch crosses in pieces, each of
        // whole frames: the measuring reads every piece from a frame's start.
        let stride = self.channels * if dsd { width } else { 1 };
        let capacity = whole_frames(self.scratch.capacity(), stride);
        // Where the piece on hand begins in the stream.
        let mut at = self.position;
        for f in 0..frames {
            for ch in 0..self.channels {
                let a = &*areas.add(ch);
                let step = a.step as usize;
                let base = (a.addr as *const u8).add((a.first as usize + (offset + f) * step) / 8);
                let bytes = std::slice::from_raw_parts(base, width);
                if dsd {
                    for b in bytes {
                        if self.scratch.len() == capacity {
                            at = self.pass(now, at, stride);
                        }
                        self.scratch.push(*b as i16);
                    }
                } else {
                    if self.scratch.len() == capacity {
                        at = self.pass(now, at, stride);
                    }
                    self.scratch.push(layout.to_i16(bytes));
                }
            }
        }
        if !self.scratch.is_empty() {
            self.pass(now, at, stride);
        }
    }

    /// The bytes of `frames` frames from `areas` into the audio ring, as
    /// they are: one copy when the channels are interleaved, as a player
    /// writes them; gathered frame by frame first when they are not.
    /// Nothing allocates, nothing waits.
    unsafe fn hand_audio(
        &mut self,
        areas: *const snd_pcm_channel_area_t,
        offset: usize,
        frames: usize,
    ) {
        let Tap {
            audio,
            gather,
            frame_bytes,
            channels,
            ..
        } = self;
        let Some(writer) = audio.as_mut() else {
            return;
        };
        let frame_bytes = *frame_bytes;
        let channels = (*channels).max(1);
        if frame_bytes == 0 || frames == 0 {
            return;
        }
        let sample_bytes = frame_bytes / channels;
        let a0 = &*areas;
        let interleaved = a0.step as usize == frame_bytes * 8
            && (0..channels).all(|ch| {
                let a = &*areas.add(ch);
                a.addr == a0.addr
                    && a.step == a0.step
                    && a.first as usize == a0.first as usize + ch * sample_bytes * 8
            });
        if interleaved {
            let base =
                (a0.addr as *const u8).add((a0.first as usize + offset * a0.step as usize) / 8);
            writer.push(std::slice::from_raw_parts(base, frames * frame_bytes));
            return;
        }
        let room = gather.capacity() / frame_bytes;
        if room == 0 {
            return;
        }
        let mut done = 0;
        while done < frames {
            let n = (frames - done).min(room);
            gather.clear();
            for f in done..done + n {
                for ch in 0..channels {
                    let a = &*areas.add(ch);
                    let base = (a.addr as *const u8)
                        .add((a.first as usize + (offset + f) * a.step as usize) / 8);
                    gather.extend_from_slice(std::slice::from_raw_parts(base, sample_bytes));
                }
            }
            writer.push(gather);
            done += n;
        }
    }
}

unsafe extern "C" fn transfer(
    ext: *mut snd_pcm_extplug_t,
    dst_areas: *const snd_pcm_channel_area_t,
    dst_offset: c_ulong,
    src_areas: *const snd_pcm_channel_area_t,
    src_offset: c_ulong,
    size: c_ulong,
) -> c_long {
    // The audio first: it goes through whatever else happens.
    let err = snd_pcm_areas_copy(
        dst_areas,
        dst_offset,
        src_areas,
        src_offset,
        (*ext).channels,
        size,
        (*ext).format,
    );
    if err < 0 {
        return err as c_long;
    }
    if let Some(t) = tap(ext) {
        if !t.failed && t.playback {
            let frames = size as usize;
            let outcome = catch_unwind(AssertUnwindSafe(|| {
                t.hand_over(src_areas, src_offset as usize, frames);
                t.hand_audio(src_areas, src_offset as usize, frames);
            }));
            if outcome.is_err() {
                t.failed = true;
                t.audio = None;
                note("hand-over failed; the tap copies and measures no more");
            }
            // The transfer is whole. Its frames are counted last of all,
            // just before the PCM counts them itself: the measuring
            // thread takes the PCM's word together with this count.
            t.position += frames as u64;
            t.shared.handed.store(t.position, Ordering::Release);
        }
    }
    size as c_long
}

unsafe extern "C" fn hw_params(
    ext: *mut snd_pcm_extplug_t,
    params: *mut snd_pcm_hw_params_t,
) -> c_int {
    let Some(t) = tap(ext) else {
        return 0;
    };
    let e = &*ext;
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        t.playback = e.stream == SND_PCM_STREAM_PLAYBACK;
        t.channels = (e.channels as usize).max(1);
        t.layout = Layout::from_alsa(e.format);
        if t.layout.is_none() {
            note(&format!("format {} passes unmeasured", e.format));
        }
        // A player writes a period when one has played: what it writes is
        // heard after the rest of its buffer.
        let mut buffer: c_ulong = 0;
        let mut period: c_ulong = 0;
        let mut dir: c_int = 0;
        let lead = if snd_pcm_hw_params_get_buffer_size(params, &mut buffer) == 0
            && snd_pcm_hw_params_get_period_size(params, &mut period, &mut dir) == 0
        {
            buffer.saturating_sub(period)
        } else {
            0
        };
        t.shared
            .lead
            .store(lead.min(u32::MAX as c_ulong) as u32, Ordering::Release);
        // The audio ring, when asked for: a new ring for the new shape,
        // the old one gone with its writer. The frame's bytes are what
        // libasound says of the format, so a format the measurements do
        // not read still passes to the ring as it is.
        t.audio = None;
        let per_sample = snd_pcm_format_size(e.format, 1);
        t.frame_bytes = if per_sample > 0 {
            per_sample as usize * t.channels
        } else {
            0
        };
        if let Some((tag, seconds)) = t.audio_asked.clone() {
            if t.frame_bytes == 0 {
                note(&format!("format {} has no size; no audio ring", e.format));
            } else {
                let shape = tap::audio::Shape {
                    rate: e.rate,
                    channels: e.channels,
                    format: e.format,
                    frame_bytes: t.frame_bytes as u32,
                    one_bit: t.layout.is_some_and(|l| l.is_dsd()),
                };
                match tap::audio::Writer::create(Path::new(tap::ring::DIR), &tag, shape, seconds) {
                    Ok(w) => t.audio = Some(w),
                    Err(err) => note(&format!("no audio ring: {err}")),
                }
                // Room to gather a whole buffer of non-interleaved frames.
                let room = (buffer as usize).max(1) * t.frame_bytes;
                if t.gather.capacity() < room {
                    t.gather = Vec::with_capacity(room);
                }
            }
        }
        let shape = t.layout.map(|layout| Shape {
            rate: e.rate,
            channels: e.channels,
            layout,
        });
        // The relay holds the stream's buffer: what the player can write
        // before it must wait for the sound. A stream whose buffer asks
        // for another size gets a relay of its own; the measuring thread
        // takes it with the shape.
        let stride = t.channels
            * match t.layout {
                Some(layout) if layout.is_dsd() => layout.bytes(),
                _ => 1,
            };
        let room = room_for(buffer as usize, period as usize, stride);
        if t.relay.capacity() != room {
            match Relay::waking(room, t.shared.event.clone()) {
                Ok(relay) => t.relay = Arc::new(relay),
                Err(err) => note(&format!("the relay stays as it is: {err}")),
            }
        }
        // The stream on hand begins here in the tap's count of frames.
        t.shared.since.store(t.position, Ordering::Release);
        if let Ok(mut s) = t.shared.stream.lock() {
            s.shape = shape;
            s.relay = t.relay.clone();
        }
        t.shared.generation.fetch_add(1, Ordering::Release);
        t.shared.event.wake();
    }));
    if outcome.is_err() {
        t.failed = true;
        note("hw_params failed; the tap copies and measures no more");
    }
    0
}

unsafe extern "C" fn init(ext: *mut snd_pcm_extplug_t) -> c_int {
    if let Some(t) = tap(ext) {
        // The player prepared the PCM: what it wrote before is gone, and
        // the stream begins again here in the tap's count of frames.
        t.shared.since.store(t.position, Ordering::Release);
        t.shared.reset.store(true, Ordering::Release);
    }
    0
}

unsafe extern "C" fn close(ext: *mut snd_pcm_extplug_t) -> c_int {
    let p = (*ext).private_data as *mut Tap;
    if !p.is_null() {
        (*ext).private_data = std::ptr::null_mut();
        let mut t = Box::from_raw(p);
        t.shared.stop.store(true, Ordering::Release);
        t.shared.event.wake();
        if let Some(worker) = t.worker.take() {
            let _ = worker.join();
        }
    }
    // Made by Box::leak in the open function; libasound is done with it.
    drop(Box::from_raw(ext));
    0
}

static CALLBACKS: snd_pcm_extplug_callback_t = snd_pcm_extplug_callback_t {
    transfer: Some(transfer),
    close: Some(close),
    hw_params: Some(hw_params),
    hw_free: None,
    dump: None,
    init: Some(init),
    query_chmaps: None,
    get_chmap: None,
    set_chmap: None,
};

static NAME: &[u8] = b"evotap\0";

/// The PCM's word on the sound, with the clock at its answer: how many
/// frames stand between the last one it counts as written and the sound,
/// taken together with the tap's own count of whole transfers, which is
/// the place that frame has in the stream.
///
/// libasound locks a PCM for a write, through the transfer and its own
/// count of it, and for this question. Where the tap is the PCM the
/// player writes to, the question waits for a write on its way, and the
/// two counts agree whenever no transfer ended while the PCM answered.
/// Where a plugin above the tap does the writing the question does not
/// wait, and the counts differ only for the moment between the tap's
/// count and the PCM's own. A transfer that ended while the PCM answered
/// leaves the answer without a place, and the thread asks again; after
/// `ASKS` such answers, and where the PCM does not say its delay, there
/// is no word, and the timeline goes by the lead.
fn ask(shared: &Shared) -> (u64, Option<Word>) {
    let pcm = shared.pcm.load(Ordering::Acquire);
    if pcm.is_null() {
        return (now_ns(), None);
    }
    for _ in 0..ASKS {
        let before = shared.handed.load(Ordering::Acquire);
        let mut delay: c_long = -1;
        let said = unsafe { snd_pcm_delay(pcm, &mut delay) } == 0 && delay >= 0;
        let now = now_ns();
        if !said {
            return (now, None);
        }
        let after = shared.handed.load(Ordering::Acquire);
        if let Some(word) = Word::said(before, delay as u64, after) {
            return (now, Some(word));
        }
    }
    (now_ns(), None)
}

/// The measuring thread: takes what the relay holds, measures it for the
/// stream's shape, and puts each hop into the ring when its audio is
/// heard: a hop when its last frame plays. So a period written at once
/// fills the ring evenly, and the meters keep step with the sound. When a
/// hop is shown is the timeline's to say (`tap::pace`); this thread gives
/// it the pieces with their places in the stream, the clock and the PCM's
/// word, and publishes what it hands back.
fn run(shared: Arc<Shared>, mut relay: Arc<Relay>, settings: Settings) {
    let mut measure = Measure::new(
        tap::ring::DIR,
        measure::Settings {
            ring: settings.ring.clone(),
            hop: settings.hop,
            slots: settings.slots,
        },
    );
    let mut seen = 0u32;
    let mut buf: Vec<i16> = Vec::with_capacity(relay.capacity());
    let mut chunks: Vec<Chunk> = Vec::with_capacity(256);
    let mut timeline = Timeline::new();
    while !shared.stop.load(Ordering::Acquire) {
        let now = now_ns();
        let timeout = match timeline.next_due() {
            Some(due) => (due.saturating_sub(now) / 1_000_000).clamp(1, WAIT_MS as u64) as c_int,
            None => WAIT_MS,
        };
        shared.event.wait(timeout);
        // What waits, before anything else is read: a piece in hand was
        // handed over before whatever the thread reads next, so a stream
        // it learns of below has every one of its pieces either here,
        // told apart by its place, or still to come.
        buf.clear();
        chunks.clear();
        relay.drain(&mut buf, &mut chunks);
        let generation = shared.generation.load(Ordering::Acquire);
        if generation != seen {
            seen = generation;
            let stream = shared
                .stream
                .lock()
                .ok()
                .map(|s| (s.shape, s.relay.clone()));
            let shape = stream.and_then(|(shape, next)| {
                if !Arc::ptr_eq(&relay, &next) {
                    // The new stream crosses a relay of its own; what the
                    // old relay held was the old stream's.
                    relay = next;
                    let mut room = Vec::new();
                    if room.try_reserve_exact(relay.capacity()).is_ok() {
                        buf = room;
                    }
                    buf.clear();
                    chunks.clear();
                    relay.drain(&mut buf, &mut chunks);
                }
                shape
            });
            // What the old stream left behind is not the new stream's:
            // a piece from before it began is passed over by its place.
            timeline.start(shared.since.load(Ordering::Acquire));
            if let Err(e) = measure.set_shape(shape) {
                note(&e);
            }
        }
        if shared.reset.swap(false, Ordering::AcqRel) {
            // The player prepared the PCM: its buffer is empty again, and
            // what waited to be shown was of sound that is gone.
            measure.reset();
            timeline.start(shared.since.load(Ordering::Acquire));
        }
        if !chunks.is_empty() && measure.shape().is_some() {
            let lead = shared.lead.load(Ordering::Acquire) as u64;
            let (now, word) = ask(&shared);
            timeline.take(&mut measure, &buf, &chunks, Heard { now, word, lead });
        }
        let now = now_ns();
        while let Some(frame) = timeline.due(now) {
            measure.publish(&frame);
        }
    }
}

/// The mark libasound looks for beside the entry point to accept its
/// protocol version; what it holds does not matter.
#[no_mangle]
pub static __snd_pcm_evotap_open_dlsym_pcm_001: [usize; 3] = [0; 3];

/// The same mark under the name from before the evotap rename, beside
/// the entry point kept for a configuration that still says `type
/// glasstap`; both go after a release window.
#[no_mangle]
pub static __snd_pcm_glasstap_open_dlsym_pcm_001: [usize; 3] = [0; 3];

/// The entry point under the old name, for a chain written before the
/// rename and not yet rewritten.
///
/// # Safety
/// As [`_snd_pcm_evotap_open`].
#[no_mangle]
pub unsafe extern "C" fn _snd_pcm_glasstap_open(
    pcmp: *mut *mut snd_pcm_t,
    name: *const c_char,
    root: *mut snd_config_t,
    conf: *mut snd_config_t,
    stream: c_int,
    mode: c_int,
) -> c_int {
    _snd_pcm_evotap_open(pcmp, name, root, conf, stream, mode)
}

/// The entry point libasound looks for when a PCM's `type` is `evotap`.
///
/// # Safety
/// Called by libasound with live configuration nodes; `pcmp` receives the
/// PCM on success.
#[no_mangle]
pub unsafe extern "C" fn _snd_pcm_evotap_open(
    pcmp: *mut *mut snd_pcm_t,
    name: *const c_char,
    root: *mut snd_config_t,
    conf: *mut snd_config_t,
    stream: c_int,
    mode: c_int,
) -> c_int {
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        let settings = settings_from(conf);
        let key = CString::new("slave").unwrap();
        let mut slave: *mut snd_config_t = std::ptr::null_mut();
        if snd_config_search(conf, key.as_ptr(), &mut slave) < 0 || slave.is_null() {
            note("an evotap PCM needs a slave");
            return -libc::EINVAL;
        }
        ignore_sigpipe();
        // The relay of a stream is made at its hw_params; until then one
        // of the least size stands in.
        let made = Event::new().map(Arc::new).and_then(|event| {
            let relay = Relay::waking(relay::SAMPLES, event.clone())?;
            Ok((event, Arc::new(relay)))
        });
        let (event, relay) = match made {
            Ok(pair) => pair,
            Err(e) => {
                note(&format!("no relay: {e}"));
                return -libc::EIO;
            }
        };
        let shared = Arc::new(Shared {
            event,
            stream: Mutex::new(Stream {
                shape: None,
                relay: relay.clone(),
            }),
            lead: AtomicU32::new(0),
            pcm: AtomicPtr::new(std::ptr::null_mut()),
            handed: AtomicU64::new(0),
            since: AtomicU64::new(0),
            generation: AtomicU32::new(0),
            reset: AtomicBool::new(false),
            stop: AtomicBool::new(false),
        });
        let audio_asked = settings
            .audio
            .then(|| (settings.ring.clone(), settings.audio_seconds));
        let worker_shared = shared.clone();
        let worker_relay = relay.clone();
        let pcm_slot = shared.clone();
        let worker = match std::thread::Builder::new()
            .name("evotap".into())
            .spawn(move || run(worker_shared, worker_relay, settings))
        {
            Ok(h) => h,
            Err(e) => {
                note(&format!("no measuring thread: {e}"));
                return -libc::EIO;
            }
        };
        let tap = Box::new(Tap {
            shared,
            worker: Some(worker),
            relay,
            position: 0,
            layout: None,
            channels: 2,
            playback: stream == SND_PCM_STREAM_PLAYBACK,
            scratch: Vec::with_capacity(relay::PIECE),
            failed: false,
            audio_asked,
            audio: None,
            frame_bytes: 0,
            gather: Vec::new(),
        });
        let ext = Box::leak(Box::new(snd_pcm_extplug_t {
            version: SND_PCM_EXTPLUG_VERSION,
            name: NAME.as_ptr() as *const c_char,
            callback: &CALLBACKS,
            private_data: Box::into_raw(tap) as *mut c_void,
            pcm: std::ptr::null_mut(),
            stream,
            format: 0,
            subformat: 0,
            channels: 0,
            rate: 0,
            slave_format: 0,
            slave_subformat: 0,
            slave_channels: 0,
        }));
        let err = snd_pcm_extplug_create(ext, name, root, slave, stream, mode);
        if err < 0 {
            // Nothing of libasound's holds the handle yet: take it all back.
            let mut t = Box::from_raw(ext.private_data as *mut Tap);
            t.shared.stop.store(true, Ordering::Release);
            t.shared.event.wake();
            if let Some(worker) = t.worker.take() {
                let _ = worker.join();
            }
            drop(Box::from_raw(ext as *mut snd_pcm_extplug_t));
            return err;
        }
        pcm_slot.pcm.store(ext.pcm, Ordering::Release);
        *pcmp = ext.pcm;
        0
    }));
    match outcome {
        Ok(code) => code,
        Err(_) => {
            note("open failed");
            -libc::EINVAL
        }
    }
}
