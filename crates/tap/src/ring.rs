//! The shared ring: a file under `/dev/shm` with a header and a ring of
//! slots, written by the tap and read by the display. One file per writing
//! process, so two players loaded with the tap never write over each other;
//! the reader takes the one written most recently.
//!
//! Layout, little-endian, all offsets fixed by the header:
//!
//! - header, 256 bytes: magic `EVOMETER` (`GLASSTAP` before the evotap rename, read too), version, header size, sample rate,
//!   channels, FFT size, bins per channel, slot count, slot size, writer
//!   pid, hop, then the sequence of the last slot published and the time it
//!   was published, both written last with release ordering. The magic
//!   is the last thing written at a file's making, and the first a reader
//!   asks: a file without it is no ring yet, one with it has its header
//!   whole.
//! - slots: sequence, time in nanoseconds since the monotonic clock's
//!   start, frames seen so far, peak per channel, RMS per channel, spectrum
//!   per channel, and the sequence again. A reader whose two sequences
//!   disagree with the header's caught a write in flight and tries again.

#[cfg(unix)]
use std::ffi::CString;
#[cfg(unix)]
use std::fs;
#[cfg(unix)]
use std::io;
#[cfg(unix)]
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// Writers made by this process so far, for their file names.
#[cfg(unix)]
static INSTANCE: AtomicU32 = AtomicU32::new(0);

/// Remove the rings left under `dir` by writers whose process is gone: a
/// player killed outright never drops its writer. Every new writer sweeps
/// first. Returns how many went.
#[cfg(unix)]
pub fn sweep(dir: &Path) -> usize {
    sweep_prefix(dir, PREFIX) + sweep_prefix(dir, OLD_PREFIX)
}

/// The sweep for files of any prefix laid out `<prefix><tag>.<pid>.<n>`:
/// the measurement rings and the audio rings alike.
#[cfg(unix)]
pub fn sweep_prefix(dir: &Path, prefix: &str) -> usize {
    let mut gone = 0;
    let own = std::process::id() as i32;
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(rest) = name.strip_prefix(prefix) else {
            continue;
        };
        // `<tag>.<pid>.<n>`, or `<tag>.<pid>` from earlier releases.
        let fields: Vec<&str> = rest.split('.').collect();
        let pid = match fields.len() {
            n if n >= 3 => fields[n - 2].parse::<i32>().ok(),
            2 => fields[1].parse::<i32>().ok(),
            _ => None,
        };
        let Some(pid) = pid else {
            continue;
        };
        if pid == own {
            continue;
        }
        // A process of another user answers with EPERM: alive.
        let alive = unsafe { libc::kill(pid, 0) } == 0
            || io::Error::last_os_error().raw_os_error() == Some(libc::EPERM);
        if !alive && fs::remove_file(entry.path()).is_ok() {
            gone += 1;
        }
    }
    gone
}

pub const MAGIC: &[u8; 8] = b"EVOMETER";
pub const VERSION: u32 = 2;
pub const DIR: &str = "/dev/shm";
pub const PREFIX: &str = "evometer.";
/// The names before the evotap rename (0.10.50): a ring written by a
/// library an audio process loaded before the rename and keeps until it
/// reopens its device. Read, swept and listed beside the new ones for a
/// release window.
pub const OLD_MAGIC: &[u8; 8] = b"GLASSTAP";
pub const OLD_PREFIX: &str = "glasstap.";
pub const MAX_CHANNELS: usize = 2;
pub const HEADER_BYTES: usize = 256;
/// A ring written longer ago than this is a leftover of a player that stopped.
pub const LIVE_NS: u64 = 3_000_000_000;

/// One hop's measurements. Peak and RMS are linear, 1.0 being full scale;
/// the spectrum is the bank per channel, a full-scale sine reading 1.0 in
/// its band, on `scale` from a `window` samples long FFT; a one-channel
/// bank fills both. The hold is the bank's peak hold in the same layout,
/// and the onsets are its four groups' bits.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    pub seq: u64,
    pub time_ns: u64,
    pub frames: u64,
    pub peak: [f32; MAX_CHANNELS],
    pub rms: [f32; MAX_CHANNELS],
    pub spectrum: [Vec<f32>; MAX_CHANNELS],
    pub hold: [Vec<f32>; MAX_CHANNELS],
    pub onsets: u8,
    pub scale: bank::Scale,
    pub window: u32,
    /// From a ring of version 1: the spectrum is the raw amplitude at
    /// each FFT bin from 0 Hz to half the rate, not a bank, and the hold
    /// is empty. A reader projects it onto a bank (`legacy::project_raw`).
    pub raw: bool,
    /// One-bit audio (DSD, DoP): the peak and RMS are density levels and
    /// the bank is empty.
    pub one_bit: bool,
}

/// The hops that arrived between two looks at the ring, as one: the peaks,
/// RMS and bins take the highest of them, the count and sequence the
/// latest, so a transient inside one frame of a display still shows.
pub fn merge_hops(hops: impl Iterator<Item = Frame>) -> Option<Frame> {
    let mut merged: Option<Frame> = None;
    for frame in hops {
        match merged.as_mut() {
            None => merged = Some(frame),
            Some(m) => {
                for ch in 0..MAX_CHANNELS {
                    m.peak[ch] = m.peak[ch].max(frame.peak[ch]);
                    m.rms[ch] = m.rms[ch].max(frame.rms[ch]);
                    for (a, b) in m.spectrum[ch].iter_mut().zip(frame.spectrum[ch].iter()) {
                        *a = a.max(*b);
                    }
                    for (a, b) in m.hold[ch].iter_mut().zip(frame.hold[ch].iter()) {
                        *a = a.max(*b);
                    }
                }
                m.onsets |= frame.onsets;
                m.one_bit |= frame.one_bit;
                m.scale = frame.scale;
                m.window = frame.window;
                m.raw = frame.raw;
                m.frames = frame.frames;
                m.seq = frame.seq;
                m.time_ns = frame.time_ns;
            }
        }
    }
    merged
}

/// What the header says about the stream and the ring.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Info {
    pub rate: u32,
    pub channels: u32,
    pub fft_size: u32,
    pub bins: u32,
    pub slots: u32,
    pub slot_bytes: u32,
    pub pid: u32,
    pub hop: u32,
    pub seq: u64,
    pub written_ns: u64,
    /// The bank's scale, as `bank::Scale::byte` gives it.
    pub scale: u32,
    /// The ring's version: 2 carries the bank, 1 the raw spectrum.
    pub version: u32,
    /// How many times the writer made the file again after finding it gone.
    pub healed: u32,
}

#[cfg(unix)]
const H_MAGIC: usize = 0;
#[cfg(unix)]
const H_VERSION: usize = 8;
#[cfg(unix)]
const H_HEADER_BYTES: usize = 12;
#[cfg(unix)]
const H_RATE: usize = 16;
#[cfg(unix)]
const H_CHANNELS: usize = 20;
#[cfg(unix)]
const H_FFT: usize = 24;
#[cfg(unix)]
const H_BINS: usize = 28;
#[cfg(unix)]
const H_SLOTS: usize = 32;
#[cfg(unix)]
const H_SLOT_BYTES: usize = 36;
#[cfg(unix)]
const H_PID: usize = 40;
#[cfg(unix)]
const H_HOP: usize = 44;
#[cfg(unix)]
const H_SEQ: usize = 48;
#[cfg(unix)]
const H_WRITTEN: usize = 56;
#[cfg(unix)]
const H_SCALE: usize = 64;
/// How many times the writer made its file again after finding it gone
/// (a logout as the writer's user removes that user's shared memory).
#[cfg(unix)]
const H_HEALED: usize = 68;
/// How often a writer looks whether its file is still there.
#[cfg(unix)]
pub const HEAL_EVERY_NS: u64 = 500_000_000;

#[cfg(unix)]
const S_SEQ: usize = 0;
#[cfg(unix)]
const S_TIME: usize = 8;
#[cfg(unix)]
const S_FRAMES: usize = 16;
#[cfg(unix)]
const S_PEAK: usize = 24;
#[cfg(unix)]
const S_RMS: usize = 32;
#[cfg(unix)]
const S_SPECTRUM: usize = 40;

/// After the tail sequence: the frame's flags, the onset bits in the low
/// nibble and bit 4 for one-bit audio. A slot of an earlier writer has
/// zeros there, or no room, which reads as none.
#[cfg(unix)]
const S_FLAGS_AFTER_TAIL: usize = 8;
#[cfg(unix)]
const FLAG_ONE_BIT: u32 = 1 << 4;

/// The bytes of a slot: the head, the peaks and RMS, the bank per channel,
/// the hold per channel, the tail sequence and the flags.
#[cfg(unix)]
fn slot_bytes(bins: usize) -> usize {
    let raw = S_SPECTRUM + bins * MAX_CHANNELS * 4 * 2 + 8 + 4;
    raw.div_ceil(64) * 64
}

/// Where a slot's tail sequence sits.
#[cfg(unix)]
fn tail_at(bins: usize) -> usize {
    S_SPECTRUM + bins * MAX_CHANNELS * 4 * 2
}

/// A version 1 slot: the raw spectrum per channel and no hold.
#[cfg(unix)]
fn slot_bytes_v1(bins: usize) -> usize {
    let raw = S_SPECTRUM + bins * MAX_CHANNELS * 4 + 8;
    raw.div_ceil(64) * 64
}

#[cfg(unix)]
fn tail_at_v1(bins: usize) -> usize {
    S_SPECTRUM + bins * MAX_CHANNELS * 4
}

/// Nanoseconds of the monotonic clock.
#[cfg(unix)]
pub fn now_ns() -> u64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // A valid clock id and a valid pointer: this cannot fail.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
    ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64
}

/// Elsewhere the ring is not shared between processes, so a monotonic
/// clock of this process's own serves: its origin is as arbitrary as the
/// system clock's, and only differences are ever taken.
#[cfg(not(unix))]
pub fn now_ns() -> u64 {
    use std::sync::OnceLock;
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    let start = START.get_or_init(std::time::Instant::now);
    start.elapsed().as_nanos() as u64
}

/// A mapped file. Unmapped when dropped. Shared with the audio ring.
#[cfg(unix)]
pub(crate) struct Map {
    ptr: *mut u8,
    len: usize,
}

#[cfg(unix)]
impl Map {
    pub(crate) fn open(fd: i32, len: usize, write: bool) -> io::Result<Self> {
        let prot = if write {
            libc::PROT_READ | libc::PROT_WRITE
        } else {
            libc::PROT_READ
        };
        // A shared mapping of `len` bytes of an open file.
        let ptr = unsafe { libc::mmap(std::ptr::null_mut(), len, prot, libc::MAP_SHARED, fd, 0) };
        if ptr == libc::MAP_FAILED {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            ptr: ptr as *mut u8,
            len,
        })
    }

    pub(crate) fn bytes(&self) -> &[u8] {
        // The mapping is `len` bytes long for as long as `self` lives.
        unsafe { std::slice::from_raw_parts(self.ptr, self.len) }
    }

    pub(crate) fn bytes_mut(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.ptr, self.len) }
    }

    pub(crate) fn atomic_u64(&self, at: usize) -> &AtomicU64 {
        // Every atomic offset is 8-aligned within a page-aligned mapping.
        unsafe { &*(self.ptr.add(at) as *const AtomicU64) }
    }

    /// Say what the file is: its first eight bytes, with release ordering,
    /// so whatever was written before them is there for a reader that
    /// finds them.
    pub(crate) fn sign(&self, magic: &[u8; 8]) {
        self.atomic_u64(0)
            .store(u64::from_ne_bytes(*magic), Ordering::Release);
    }

    /// What the file says it is. A reader asks this before it reads
    /// anything else of the file.
    pub(crate) fn says(&self) -> [u8; 8] {
        self.atomic_u64(0).load(Ordering::Acquire).to_ne_bytes()
    }
}

#[cfg(unix)]
impl Drop for Map {
    fn drop(&mut self) {
        unsafe { libc::munmap(self.ptr as *mut libc::c_void, self.len) };
    }
}

// The ring is shared between processes by design; the mapping itself is
// owned by one writer or one reader at a time.
#[cfg(unix)]
unsafe impl Send for Map {}

#[cfg(unix)]
fn put_u32(bytes: &mut [u8], at: usize, v: u32) {
    bytes[at..at + 4].copy_from_slice(&v.to_le_bytes());
}
#[cfg(unix)]
fn get_u32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}
#[cfg(unix)]
fn put_u64(bytes: &mut [u8], at: usize, v: u64) {
    bytes[at..at + 8].copy_from_slice(&v.to_le_bytes());
}
#[cfg(unix)]
fn get_u64(bytes: &[u8], at: usize) -> u64 {
    let mut b = [0u8; 8];
    b.copy_from_slice(&bytes[at..at + 8]);
    u64::from_le_bytes(b)
}
#[cfg(unix)]
fn put_f32(bytes: &mut [u8], at: usize, v: f32) {
    bytes[at..at + 4].copy_from_slice(&v.to_le_bytes());
}
#[cfg(unix)]
fn get_f32(bytes: &[u8], at: usize) -> f32 {
    f32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// Whether the file at `cpath` is gone: `stat` says there is no such
/// file. Any other answer, the file being there or the question failing,
/// reads as not gone. Nothing allocates.
#[cfg(unix)]
pub(crate) fn file_gone(cpath: &CString) -> bool {
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    (unsafe { libc::stat(cpath.as_ptr(), &mut st) }) != 0
        && io::Error::last_os_error().raw_os_error() == Some(libc::ENOENT)
}

/// The inode of the file at `cpath`, or none.
#[cfg(unix)]
pub(crate) fn inode_of(cpath: &CString) -> Option<u64> {
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    (unsafe { libc::stat(cpath.as_ptr(), &mut st) } == 0).then_some(st.st_ino as u64)
}

/// Make a file of `len` bytes at `cpath` and map it for writing; the
/// file is removed again when the mapping fails.
#[cfg(unix)]
fn create_mapped(cpath: &CString, len: usize) -> io::Result<Map> {
    let fd = unsafe {
        libc::open(
            cpath.as_ptr(),
            libc::O_RDWR | libc::O_CREAT | libc::O_CLOEXEC,
            0o644,
        )
    };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    let sized = unsafe { libc::ftruncate(fd, len as libc::off_t) };
    if sized != 0 {
        let err = io::Error::last_os_error();
        unsafe {
            libc::close(fd);
            libc::unlink(cpath.as_ptr());
        }
        return Err(err);
    }
    let map = Map::open(fd, len, true);
    unsafe { libc::close(fd) };
    match map {
        Ok(m) => Ok(m),
        Err(e) => {
            unsafe { libc::unlink(cpath.as_ptr()) };
            Err(e)
        }
    }
}

/// Make a ring's file: `len` bytes at `cpath`, filled by `fill` with all
/// it holds at its making but its first eight bytes, and only then signed
/// with `magic`. The file is there under its name from the first moment,
/// and a reader may open it at any: it asks the magic first, so it finds
/// no ring at all or a header that is whole, never one half written.
/// `fill` leaves the first eight bytes as they are, zeros.
#[cfg(unix)]
pub(crate) fn made(
    cpath: &CString,
    len: usize,
    magic: &[u8; 8],
    fill: impl FnOnce(&mut [u8]),
) -> io::Result<Map> {
    let mut map = create_mapped(cpath, len)?;
    let bytes = map.bytes_mut();
    // A file of this name left by a process of this number long gone
    // says what it was until here.
    bytes[..8].fill(0);
    fill(bytes);
    debug_assert_eq!(
        map.says(),
        [0; 8],
        "a ring's making wrote what the file is before the file was whole"
    );
    map.sign(magic);
    Ok(map)
}

/// The writing side. Creating one creates the file; dropping it removes it.
/// A file found gone (a logout as the writer's user removes that user's
/// shared memory) is made again at the next publish, with every slot it
/// held, at most every [`HEAL_EVERY_NS`]; the header counts the heals.
#[cfg(unix)]
pub struct Writer {
    map: Map,
    path: PathBuf,
    cpath: CString,
    len: usize,
    bins: usize,
    slots: usize,
    slot_bytes: usize,
    seq: u64,
    healed: u32,
    looked_ns: u64,
}

#[cfg(unix)]
impl Writer {
    /// Create the ring for a stream measured as `demand` asks. `slots` is
    /// how many hops are kept; the reader takes the latest, a history view
    /// can take more.
    pub fn create(
        dir: &Path,
        tag: &str,
        rate: u32,
        channels: u32,
        demand: bank::Demand,
        hop: u32,
        slots: usize,
    ) -> io::Result<Self> {
        sweep(dir);
        let demand = demand.clean();
        let bins = demand.bins;
        let slots = slots.max(2);
        let slot_bytes = slot_bytes(bins);
        let len = HEADER_BYTES + slots * slot_bytes;
        // One file per writer: a process may hold more than one tap.
        let instance = INSTANCE.fetch_add(1, Ordering::Relaxed);
        let path = dir.join(format!("{PREFIX}{tag}.{}.{instance}", std::process::id()));
        let cpath = CString::new(path.to_string_lossy().as_bytes())
            .map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
        let map = made(&cpath, len, MAGIC, |bytes| {
            bytes[..len].fill(0);
            put_u32(bytes, H_VERSION, VERSION);
            put_u32(bytes, H_HEADER_BYTES, HEADER_BYTES as u32);
            put_u32(bytes, H_RATE, rate);
            put_u32(bytes, H_CHANNELS, channels.min(MAX_CHANNELS as u32));
            put_u32(bytes, H_FFT, demand.window as u32);
            put_u32(bytes, H_BINS, bins as u32);
            put_u32(bytes, H_SLOTS, slots as u32);
            put_u32(bytes, H_SLOT_BYTES, slot_bytes as u32);
            put_u32(bytes, H_PID, std::process::id());
            put_u32(bytes, H_HOP, hop);
            put_u32(bytes, H_SCALE, u32::from(demand.scale.byte()));
        })?;
        Ok(Self {
            map,
            path,
            cpath,
            len,
            bins,
            slots,
            slot_bytes,
            seq: 0,
            healed: 0,
            looked_ns: now_ns(),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// How many times the file was made again after being found gone.
    pub fn healed(&self) -> u32 {
        self.healed
    }

    /// The file made again if it is gone, with everything the mapping
    /// holds, so a reader finds the ring whole; looked for at most every
    /// [`HEAL_EVERY_NS`]. True when it was made again.
    pub fn heal(&mut self, now: u64) -> bool {
        if now.saturating_sub(self.looked_ns) < HEAL_EVERY_NS {
            return false;
        }
        self.looked_ns = now;
        if !file_gone(&self.cpath) {
            return false;
        }
        let healed = self.healed + 1;
        let held = self.map.bytes();
        let Ok(fresh) = made(&self.cpath, self.len, MAGIC, |bytes| {
            bytes[H_MAGIC + 8..].copy_from_slice(&held[H_MAGIC + 8..]);
            put_u32(bytes, H_HEALED, healed);
        }) else {
            return false;
        };
        self.map = fresh;
        self.healed = healed;
        true
    }

    /// Publish one hop. The frame's `seq` and `time_ns` are set here.
    pub fn publish(&mut self, frame: &Frame) {
        let now = now_ns();
        self.heal(now);
        self.seq += 1;
        let seq = self.seq;
        let time = now;
        let at = HEADER_BYTES + ((seq as usize) % self.slots) * self.slot_bytes;
        let bins = self.bins;
        {
            let bytes = self.map.bytes_mut();
            let slot = &mut bytes[at..at + self.slot_bytes];
            // The sequence at the head marks the slot as being written.
            put_u64(slot, S_SEQ, seq | (1 << 63));
            put_u64(slot, S_TIME, time);
            put_u64(slot, S_FRAMES, frame.frames);
            for ch in 0..MAX_CHANNELS {
                put_f32(slot, S_PEAK + ch * 4, frame.peak[ch]);
                put_f32(slot, S_RMS + ch * 4, frame.rms[ch]);
                let base = S_SPECTRUM + ch * bins * 4;
                for k in 0..bins {
                    let v = frame.spectrum[ch].get(k).copied().unwrap_or(0.0);
                    put_f32(slot, base + k * 4, v);
                }
                let base = S_SPECTRUM + (MAX_CHANNELS + ch) * bins * 4;
                for k in 0..bins {
                    let v = frame.hold[ch].get(k).copied().unwrap_or(0.0);
                    put_f32(slot, base + k * 4, v);
                }
            }
            put_u64(slot, tail_at(bins), seq);
            let flags_at = tail_at(bins) + S_FLAGS_AFTER_TAIL;
            if flags_at + 4 <= self.slot_bytes {
                let one_bit = if frame.one_bit { FLAG_ONE_BIT } else { 0 };
                put_u32(slot, flags_at, u32::from(frame.onsets & 0x0f) | one_bit);
            }
            put_u64(slot, S_SEQ, seq);
        }
        self.map
            .atomic_u64(H_WRITTEN)
            .store(time, Ordering::Release);
        self.map.atomic_u64(H_SEQ).store(seq, Ordering::Release);
    }
}

#[cfg(unix)]
impl Drop for Writer {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// The reading side of one ring.
#[cfg(unix)]
pub struct Reader {
    map: Map,
    path: PathBuf,
    cpath: CString,
    /// The inode mapped: a file made again under the same name is another.
    ino: u64,
    info: Info,
}

#[cfg(unix)]
impl Reader {
    /// Open a ring by path.
    pub fn open(path: &Path) -> io::Result<Self> {
        let meta = fs::metadata(path)?;
        let len = meta.len() as usize;
        if len < HEADER_BYTES {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "ring too short"));
        }
        let cpath = CString::new(path.to_string_lossy().as_bytes())
            .map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
        let fd = unsafe { libc::open(cpath.as_ptr(), libc::O_RDONLY | libc::O_CLOEXEC) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        let ino = {
            let mut st: libc::stat = unsafe { std::mem::zeroed() };
            if unsafe { libc::fstat(fd, &mut st) } == 0 {
                st.st_ino as u64
            } else {
                0
            }
        };
        let map = Map::open(fd, len, false);
        unsafe { libc::close(fd) };
        let map = map?;
        // What the file is, asked before anything else of it is read: a
        // writer says it last, so with it the header is whole.
        let magic = &map.says();
        let bytes = map.bytes();
        let version = get_u32(bytes, H_VERSION);
        // A ring of version 1, from a tap that measured before the bank,
        // is read too: an audio process keeps the tap it loaded until it
        // restarts, and its raw spectrum is projected onto a bank. So is
        // a ring under the magic from before the evotap rename.
        if (magic != MAGIC && magic != OLD_MAGIC) || !(1..=VERSION).contains(&version) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "not an evotap ring",
            ));
        }
        let info = Info {
            rate: get_u32(bytes, H_RATE),
            channels: get_u32(bytes, H_CHANNELS),
            fft_size: get_u32(bytes, H_FFT),
            bins: get_u32(bytes, H_BINS),
            scale: if version >= 2 {
                get_u32(bytes, H_SCALE)
            } else {
                0
            },
            slots: get_u32(bytes, H_SLOTS),
            slot_bytes: get_u32(bytes, H_SLOT_BYTES),
            pid: get_u32(bytes, H_PID),
            hop: get_u32(bytes, H_HOP),
            seq: 0,
            written_ns: 0,
            version,
            healed: 0,
        };
        let expected = if version >= 2 {
            slot_bytes(info.bins as usize)
        } else {
            slot_bytes_v1(info.bins as usize)
        };
        let needed = HEADER_BYTES + info.slots as usize * info.slot_bytes as usize;
        if info.slots == 0 || info.slot_bytes as usize != expected || len < needed {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "ring header disagrees with its size",
            ));
        }
        Ok(Self {
            map,
            path: path.to_path_buf(),
            cpath,
            ino,
            info,
        })
    }

    /// Every ring under `dir`, under either name, the most recently
    /// written first.
    pub fn find(dir: &Path) -> Vec<PathBuf> {
        let mut found: Vec<(u64, PathBuf)> = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                name.starts_with(PREFIX) || name.starts_with(OLD_PREFIX)
            })
            .filter_map(|entry| {
                let path = entry.path();
                let reader = Reader::open(&path).ok()?;
                Some((reader.info().written_ns, path))
            })
            .collect();
        found.sort_by_key(|a| std::cmp::Reverse(a.0));
        found.into_iter().map(|(_, p)| p).collect()
    }

    /// The ring being written right now, if any.
    pub fn open_live(dir: &Path) -> Option<Self> {
        Self::find(dir)
            .into_iter()
            .find_map(|path| Reader::open(&path).ok().filter(Reader::is_live))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The header, with the sequence and time of the last publish, and
    /// how many times the writer made the file again.
    pub fn info(&self) -> Info {
        Info {
            seq: self.map.atomic_u64(H_SEQ).load(Ordering::Acquire),
            written_ns: self.map.atomic_u64(H_WRITTEN).load(Ordering::Acquire),
            healed: if self.info.version >= 2 {
                get_u32(self.map.bytes(), H_HEALED)
            } else {
                0
            },
            ..self.info
        }
    }

    /// Written within the last few seconds, and the file mapped still the
    /// one under its name: a file made again by its writer is another,
    /// and the reader opens it afresh.
    pub fn is_live(&self) -> bool {
        let written = self.map.atomic_u64(H_WRITTEN).load(Ordering::Acquire);
        written != 0
            && now_ns().saturating_sub(written) < LIVE_NS
            && inode_of(&self.cpath) == Some(self.ino)
    }

    /// The last published hop, or `None` before the first, or when the
    /// writer was mid-write three times in a row.
    pub fn latest(&self) -> Option<Frame> {
        let seq = self.map.atomic_u64(H_SEQ).load(Ordering::Acquire);
        if seq == 0 {
            return None;
        }
        self.slot(seq)
    }

    /// The hop with a given sequence, while the ring still holds it.
    pub fn slot(&self, seq: u64) -> Option<Frame> {
        let latest = self.map.atomic_u64(H_SEQ).load(Ordering::Acquire);
        if seq == 0 || seq > latest || latest - seq >= self.info.slots as u64 {
            return None;
        }
        let bins = self.info.bins as usize;
        let raw = self.info.version < 2;
        let tail_offset = if raw { tail_at_v1(bins) } else { tail_at(bins) };
        let at = HEADER_BYTES
            + ((seq as usize) % self.info.slots as usize) * self.info.slot_bytes as usize;
        for _ in 0..3 {
            let bytes = self.map.bytes();
            let slot = &bytes[at..at + self.info.slot_bytes as usize];
            let head = get_u64(slot, S_SEQ);
            let tail = get_u64(slot, tail_offset);
            if head != seq || tail != seq {
                std::hint::spin_loop();
                continue;
            }
            let flags_at = tail_offset + S_FLAGS_AFTER_TAIL;
            let flags = if !raw && flags_at + 4 <= self.info.slot_bytes as usize {
                get_u32(slot, flags_at)
            } else {
                0
            };
            let mut frame = Frame {
                seq,
                time_ns: get_u64(slot, S_TIME),
                frames: get_u64(slot, S_FRAMES),
                onsets: (flags & 0x0f) as u8,
                one_bit: flags & FLAG_ONE_BIT != 0,
                scale: bank::Scale::from_byte(self.info.scale as u8).unwrap_or_default(),
                window: self.info.fft_size,
                raw,
                ..Frame::default()
            };
            for ch in 0..MAX_CHANNELS {
                frame.peak[ch] = get_f32(slot, S_PEAK + ch * 4);
                frame.rms[ch] = get_f32(slot, S_RMS + ch * 4);
                let base = S_SPECTRUM + ch * bins * 4;
                frame.spectrum[ch] = (0..bins).map(|k| get_f32(slot, base + k * 4)).collect();
                if !raw {
                    let base = S_SPECTRUM + (MAX_CHANNELS + ch) * bins * 4;
                    frame.hold[ch] = (0..bins).map(|k| get_f32(slot, base + k * 4)).collect();
                }
            }
            // The head is written last; if it still matches, the copy is whole.
            if get_u64(slot, S_SEQ) == seq {
                return Some(frame);
            }
        }
        None
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("evotap-ring-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn rings_of_dead_processes_are_swept_and_live_ones_kept() {
        // A directory of its own: the other tests write rings in theirs and
        // remove it when they are done.
        let dir = std::env::temp_dir().join(format!("evotap-sweep-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let dead = dir.join(format!("{PREFIX}test.{}.0", i32::MAX));
        let old_style_dead = dir.join(format!("{PREFIX}test.{}", i32::MAX - 1));
        let live = dir.join(format!("{PREFIX}test.{}.7", std::process::id()));
        let other = dir.join("not-a-ring.txt");
        for p in [&dead, &old_style_dead, &live, &other] {
            fs::write(p, b"x").unwrap();
        }
        assert_eq!(sweep(&dir), 2);
        assert!(!dead.exists() && !old_style_dead.exists());
        assert!(live.exists() && other.exists());
        // A new writer sweeps on its way in.
        fs::write(&dead, b"x").unwrap();
        let writer =
            Writer::create(&dir, "test", 48_000, 2, bank::Demand::default(), 128, 4).unwrap();
        assert!(!dead.exists());
        assert!(writer.path().exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_ring_of_the_previous_version_reads_as_a_raw_spectrum() {
        // A directory of its own: the other tests write rings in theirs.
        let dir = std::env::temp_dir().join(format!("evotap-old-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{PREFIX}old.{}.9", std::process::id()));
        let (bins, slots) = (8usize, 2usize);
        let slot_len = slot_bytes_v1(bins);
        let mut bytes = vec![0u8; HEADER_BYTES + slots * slot_len];
        bytes[H_MAGIC..H_MAGIC + 8].copy_from_slice(OLD_MAGIC);
        put_u32(&mut bytes, H_VERSION, 1);
        put_u32(&mut bytes, H_HEADER_BYTES, HEADER_BYTES as u32);
        put_u32(&mut bytes, H_RATE, 44_100);
        put_u32(&mut bytes, H_CHANNELS, 2);
        put_u32(&mut bytes, H_FFT, 16);
        put_u32(&mut bytes, H_BINS, bins as u32);
        put_u32(&mut bytes, H_SLOTS, slots as u32);
        put_u32(&mut bytes, H_SLOT_BYTES, slot_len as u32);
        put_u32(&mut bytes, H_PID, std::process::id());
        put_u32(&mut bytes, H_HOP, 8);
        let at = HEADER_BYTES + (1 % slots) * slot_len;
        {
            let slot = &mut bytes[at..at + slot_len];
            put_u64(slot, S_SEQ, 1);
            put_u64(slot, S_TIME, 5);
            put_u64(slot, S_FRAMES, 16);
            put_f32(slot, S_PEAK, 0.5);
            put_f32(slot, S_RMS, 0.25);
            for k in 0..bins {
                put_f32(slot, S_SPECTRUM + k * 4, k as f32 / 8.0);
            }
            put_u64(slot, tail_at_v1(bins), 1);
        }
        put_u64(&mut bytes, H_SEQ, 1);
        put_u64(&mut bytes, H_WRITTEN, now_ns());
        fs::write(&path, &bytes).unwrap();
        let reader = Reader::open(&path).expect("the old ring, under the old magic, is read");
        assert_eq!(reader.info().version, 1);
        let frame = reader.latest().expect("its frame");
        assert!(frame.raw, "the spectrum is raw");
        assert_eq!(frame.window, 16);
        assert_eq!(frame.spectrum[0][4], 0.5);
        assert!(frame.hold[0].is_empty());
        assert_eq!(frame.peak[0], 0.5);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_frame_published_is_the_frame_read() {
        let dir = temp_dir();
        let demand = bank::Demand::new(32, 2, bank::Scale::Mel);
        let mut writer = Writer::create(&dir, "test", 48_000, 2, demand, 1024, 4).unwrap();
        let reader = Reader::open(writer.path()).unwrap();
        assert_eq!(reader.latest(), None, "nothing before the first publish");
        let frame = Frame {
            frames: 4096,
            peak: [0.5, 0.25],
            rms: [0.3, 0.2],
            spectrum: [
                (0..32).map(|k| k as f32 / 32.0).collect(),
                (0..32).map(|k| 1.0 - k as f32 / 32.0).collect(),
            ],
            hold: [
                (0..32).map(|k| k as f32 / 16.0).collect(),
                (0..32).map(|k| 1.0 - k as f32 / 64.0).collect(),
            ],
            onsets: 0b0011,
            scale: bank::Scale::Mel,
            window: 4096,
            ..Frame::default()
        };
        writer.publish(&frame);
        let read = reader.latest().expect("a frame");
        assert_eq!(read.seq, 1);
        assert_eq!(read.frames, 4096);
        assert_eq!(read.peak, frame.peak);
        assert_eq!(read.rms, frame.rms);
        assert_eq!(read.spectrum, frame.spectrum);
        assert_eq!(read.hold, frame.hold, "the hold travels through the ring");
        assert_eq!((read.scale, read.window), (bank::Scale::Mel, 4096));
        assert_eq!(read.onsets, 0b0011, "the onsets travel through the ring");
        assert!(!read.one_bit && !read.raw);
        assert!(read.time_ns > 0);
        writer.publish(&Frame {
            one_bit: true,
            ..frame.clone()
        });
        let read = reader.latest().expect("a one-bit frame");
        assert!(read.one_bit, "one-bit audio is marked in the slot");
        assert_eq!(read.onsets, 0b0011);
        let info = reader.info();
        assert_eq!(
            (
                info.rate,
                info.channels,
                info.fft_size,
                info.bins,
                info.hop,
                info.slots,
                info.scale
            ),
            (48_000, 2, 4096, 32, 1024, 4, 1)
        );
        assert!(reader.is_live());
        // The ring keeps the last `slots` hops and no more (two published above).
        for _ in 0..5 {
            writer.publish(&frame);
        }
        assert_eq!(reader.info().seq, 7);
        assert!(reader.slot(7).is_some());
        assert!(reader.slot(4).is_some());
        assert!(reader.slot(3).is_none(), "overwritten");
        assert_eq!(Reader::find(&dir).len(), 1);
        assert!(Reader::open_live(&dir).is_some());
        let path = writer.path().to_path_buf();
        drop(writer);
        assert!(!path.exists(), "the file goes with the writer");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_ring_removed_under_its_writer_is_made_again_whole_and_a_reader_tells_the_new_file() {
        let dir = std::env::temp_dir().join(format!("evotap-heal-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let demand = bank::Demand::new(16, 2, bank::Scale::Mel);
        let mut writer = Writer::create(&dir, "heal", 48_000, 2, demand, 1024, 4).unwrap();
        let frame = Frame {
            frames: 1024,
            peak: [0.5, 0.25],
            spectrum: [vec![0.5; 16], vec![0.25; 16]],
            hold: [vec![0.5; 16], vec![0.25; 16]],
            scale: bank::Scale::Mel,
            window: 4096,
            ..Frame::default()
        };
        writer.publish(&frame);
        writer.publish(&frame);
        let old = Reader::open(writer.path()).unwrap();
        assert!(old.is_live());
        assert_eq!(old.info().healed, 0);
        // Gone, as a logout removes it: the writer goes on into the unlinked
        // file until it looks, then makes the file again with its slots.
        fs::remove_file(writer.path()).unwrap();
        assert!(
            !writer.heal(now_ns()),
            "not looked at again within the interval"
        );
        assert!(writer.heal(now_ns() + HEAL_EVERY_NS), "made again");
        assert!(writer.path().exists());
        assert_eq!(writer.healed(), 1);
        assert!(!old.is_live(), "the old mapping is another file now");
        let fresh = Reader::open(writer.path()).unwrap();
        assert_eq!(fresh.info().seq, 2, "the slots came along");
        assert_eq!(fresh.info().healed, 1);
        assert_eq!(fresh.latest().unwrap().peak, [0.5, 0.25]);
        // The writer goes on in the new file, and a publish heals by itself.
        writer.publish(&frame);
        assert_eq!(fresh.info().seq, 3);
        assert!(fresh.is_live());
        fs::remove_file(writer.path()).unwrap();
        // The explicit heal above looked at a moment half a second ahead; past that and the interval.
        std::thread::sleep(std::time::Duration::from_millis(1200));
        writer.publish(&frame);
        assert!(writer.path().exists(), "a publish after the interval heals");
        assert_eq!(writer.healed(), 2);
        assert_eq!(Reader::open(writer.path()).unwrap().info().seq, 4);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_ring_is_no_ring_to_a_reader_until_its_making_is_done() {
        let dir = std::env::temp_dir().join(format!("evotap-made-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        // A whole ring's bytes, as a writer makes them.
        let demand = bank::Demand::new(16, 2, bank::Scale::Mel);
        let writer = Writer::create(&dir, "whole", 48_000, 2, demand, 1024, 4).unwrap();
        let whole = fs::read(writer.path()).unwrap();
        assert_eq!(&whole[..8], MAGIC);
        // The same bytes written into a file of another name as a making
        // writes them, all but what the file is: a reader that opens it
        // there, its header whole but for that, is refused.
        let path = dir.join(format!("{PREFIX}made.1.0"));
        let cpath = CString::new(path.to_string_lossy().as_bytes()).unwrap();
        let map = made(&cpath, whole.len(), MAGIC, |bytes| {
            bytes[8..].copy_from_slice(&whole[8..]);
            assert!(
                Reader::open(&path).is_err(),
                "read before its making was done"
            );
        })
        .unwrap();
        // Signed, it is the ring.
        let info = Reader::open(&path).unwrap().info();
        assert_eq!(
            (info.rate, info.bins, info.slots, info.hop, info.scale),
            (48_000, 16, 4, 1024, u32::from(bank::Scale::Mel.byte()))
        );
        // A file of the name left by a process long gone is a ring to a
        // reader as it lies there, and none from the moment it is made
        // again until that making is done.
        drop(map);
        assert!(Reader::open(&path).is_ok());
        let again = made(&cpath, whole.len(), MAGIC, |bytes| {
            assert!(
                Reader::open(&path).is_err(),
                "the name's last ring was read while a new one was made"
            );
            bytes[8..].copy_from_slice(&whole[8..]);
        })
        .unwrap();
        assert!(Reader::open(&path).is_ok());
        drop(again);
        let _ = fs::remove_dir_all(&dir);
    }
}
