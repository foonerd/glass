//! The relay between the audio thread and the measuring thread: a ring of
//! samples the audio thread fills without waiting or locking, a ring of
//! chunk marks that say when each transfer arrived and where in the stream
//! it stands, and an event the measuring thread sleeps on. One producer,
//! one consumer, by agreement: the audio thread only pushes, the measuring
//! thread only drains and waits.

use std::os::fd::RawFd;
use std::sync::atomic::{AtomicI16, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

/// One transfer's worth of samples, as the producer handed it over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chunk {
    /// When the producer handed it over, on the monotonic clock.
    pub time_ns: u64,
    /// How many samples of it the relay took.
    pub samples: u32,
    /// Where its first frame stands in the stream, in frames as the
    /// producer counts them: the relay carries the number and gives it no
    /// meaning.
    pub position: u64,
}

/// Chunk marks the relay holds at most; a transfer a period at a time
/// needs a few dozen a second, and the consumer drains them within 50 ms.
const CHUNKS: usize = 1024;

/// Samples the plugin's relay holds at the least: two thirds of a second
/// of stereo at 384 kHz, a fifth of a second of DSD256.
pub const SAMPLES: usize = 1 << 19;
/// And at the most, sixteen megabytes of them: a second and a half of
/// DSD512, three quarters of a second of DSD1024.
pub const SAMPLES_MOST: usize = 1 << 23;
/// Samples the plugin hands over at once, at the most: a larger transfer
/// crosses in pieces of this, all marked with the one arrival.
pub const PIECE: usize = SAMPLES / 4;

/// Samples the relay of a stream holds, its player keeping a buffer of
/// `buffer` frames and writing `period` of them at a time, a frame being
/// `stride` samples: the whole buffer and a period more. A player writes
/// no more than its buffer before it must wait for the sound, so no
/// transfer finds the relay full while the consumer waits its turn at the
/// PCM. Never under [`SAMPLES`], never over [`SAMPLES_MOST`].
pub fn room_for(buffer: usize, period: usize, stride: usize) -> usize {
    buffer
        .saturating_add(period)
        .saturating_mul(stride.max(1))
        .clamp(SAMPLES, SAMPLES_MOST)
        .next_power_of_two()
}

/// The most samples one piece may hold so that it ends with a frame, a
/// frame being `stride` samples and the producer having room for `room`:
/// a transfer larger than that crosses in pieces, and every piece starts
/// with a frame, whatever the channels and the width of a word.
pub fn whole_frames(room: usize, stride: usize) -> usize {
    let stride = stride.max(1);
    if stride >= room {
        room
    } else {
        room - room % stride
    }
}

/// What the consumer sleeps on. A relay wakes it with every push; relays
/// made one after another for the same consumer share one, so the
/// consumer sleeps on the same event whichever relay is filled.
#[derive(Debug)]
pub struct Event {
    fd: RawFd,
}

impl Event {
    pub fn new() -> Result<Self, String> {
        let fd = unsafe { libc::eventfd(0, libc::EFD_NONBLOCK | libc::EFD_CLOEXEC) };
        if fd < 0 {
            return Err(format!("eventfd: {}", std::io::Error::last_os_error()));
        }
        Ok(Self { fd })
    }

    /// Wake the consumer.
    pub fn wake(&self) {
        let one: u64 = 1;
        unsafe {
            libc::write(self.fd, &one as *const u64 as *const libc::c_void, 8);
        }
    }

    /// Consumer: sleep until woken, or `timeout_ms` passes.
    pub fn wait(&self, timeout_ms: i32) {
        let mut fds = libc::pollfd {
            fd: self.fd,
            events: libc::POLLIN,
            revents: 0,
        };
        unsafe {
            libc::poll(&mut fds, 1, timeout_ms);
            let mut count: u64 = 0;
            libc::read(self.fd, &mut count as *mut u64 as *mut libc::c_void, 8);
        }
    }
}

impl Drop for Event {
    fn drop(&mut self) {
        unsafe {
            libc::close(self.fd);
        }
    }
}

pub struct Relay {
    buf: Vec<AtomicI16>,
    mask: usize,
    /// Samples pushed so far; only the producer writes it.
    head: AtomicUsize,
    /// Samples drained so far; only the consumer writes it.
    tail: AtomicUsize,
    chunk_time: Vec<AtomicU64>,
    chunk_len: Vec<AtomicU32>,
    chunk_position: Vec<AtomicU64>,
    chunk_head: AtomicUsize,
    chunk_tail: AtomicUsize,
    /// Samples that found no room and were dropped.
    dropped: AtomicU64,
    event: Arc<Event>,
}

impl Relay {
    /// Room for `capacity` samples, rounded up to a power of two, with an
    /// event of its own.
    pub fn new(capacity: usize) -> Result<Self, String> {
        Self::waking(capacity, Arc::new(Event::new()?))
    }

    /// Room for `capacity` samples, rounded up to a power of two, waking
    /// `event` with every push. Memory the system does not give is an
    /// error, never the end of the process.
    pub fn waking(capacity: usize, event: Arc<Event>) -> Result<Self, String> {
        let capacity = capacity.max(2).next_power_of_two();
        let mut buf = Vec::new();
        buf.try_reserve_exact(capacity)
            .map_err(|e| format!("no room for {capacity} samples: {e}"))?;
        buf.extend((0..capacity).map(|_| AtomicI16::new(0)));
        Ok(Self {
            buf,
            mask: capacity - 1,
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            chunk_time: (0..CHUNKS).map(|_| AtomicU64::new(0)).collect(),
            chunk_len: (0..CHUNKS).map(|_| AtomicU32::new(0)).collect(),
            chunk_position: (0..CHUNKS).map(|_| AtomicU64::new(0)).collect(),
            chunk_head: AtomicUsize::new(0),
            chunk_tail: AtomicUsize::new(0),
            dropped: AtomicU64::new(0),
            event,
        })
    }

    pub fn capacity(&self) -> usize {
        self.mask + 1
    }

    /// Samples waiting to be drained.
    pub fn len(&self) -> usize {
        self.head
            .load(Ordering::Acquire)
            .wrapping_sub(self.tail.load(Ordering::Acquire))
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Samples dropped for want of room since the relay was made.
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    /// Producer: append one transfer's samples, as many as fit, marked with
    /// the time they arrived and the place of their first frame in the
    /// stream, and wake the consumer. Returns how many were taken; none
    /// when there is no room for the mark.
    pub fn push(&self, samples: &[i16], time_ns: u64, position: u64) -> usize {
        let chunk_head = self.chunk_head.load(Ordering::Relaxed);
        let chunk_tail = self.chunk_tail.load(Ordering::Acquire);
        if chunk_head.wrapping_sub(chunk_tail) >= CHUNKS {
            self.dropped
                .fetch_add(samples.len() as u64, Ordering::Relaxed);
            return 0;
        }
        let head = self.head.load(Ordering::Relaxed);
        let tail = self.tail.load(Ordering::Acquire);
        let room = self.capacity() - head.wrapping_sub(tail);
        let taken = samples.len().min(room);
        for (i, s) in samples[..taken].iter().enumerate() {
            self.buf[head.wrapping_add(i) & self.mask].store(*s, Ordering::Relaxed);
        }
        self.head.store(head.wrapping_add(taken), Ordering::Release);
        if taken < samples.len() {
            self.dropped
                .fetch_add((samples.len() - taken) as u64, Ordering::Relaxed);
        }
        let at = chunk_head % CHUNKS;
        self.chunk_time[at].store(time_ns, Ordering::Relaxed);
        self.chunk_len[at].store(taken as u32, Ordering::Relaxed);
        self.chunk_position[at].store(position, Ordering::Relaxed);
        self.chunk_head
            .store(chunk_head.wrapping_add(1), Ordering::Release);
        self.wake();
        taken
    }

    /// Consumer: move every whole chunk waiting to the end of `samples`,
    /// its marks to the end of `chunks`, in order. Returns how many
    /// samples were moved.
    pub fn drain(&self, samples: &mut Vec<i16>, chunks: &mut Vec<Chunk>) -> usize {
        let chunk_tail = self.chunk_tail.load(Ordering::Relaxed);
        let chunk_head = self.chunk_head.load(Ordering::Acquire);
        let mut total = 0usize;
        // The counters run on past their wrap; what waits is their distance.
        for i in 0..chunk_head.wrapping_sub(chunk_tail) {
            let at = chunk_tail.wrapping_add(i) % CHUNKS;
            let chunk = Chunk {
                time_ns: self.chunk_time[at].load(Ordering::Relaxed),
                samples: self.chunk_len[at].load(Ordering::Relaxed),
                position: self.chunk_position[at].load(Ordering::Relaxed),
            };
            total += chunk.samples as usize;
            chunks.push(chunk);
        }
        let tail = self.tail.load(Ordering::Relaxed);
        samples.reserve(total);
        for i in 0..total {
            samples.push(self.buf[tail.wrapping_add(i) & self.mask].load(Ordering::Relaxed));
        }
        self.tail.store(tail.wrapping_add(total), Ordering::Release);
        self.chunk_tail.store(chunk_head, Ordering::Release);
        total
    }

    /// Wake the consumer without pushing, for a stop or a change of stream.
    pub fn wake(&self) {
        self.event.wake();
    }

    /// Consumer: sleep until the producer pushes, or `timeout_ms` passes.
    pub fn wait(&self, timeout_ms: i32) {
        self.event.wait(timeout_ms);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn chunks_cross_in_order_with_their_marks_and_the_overflow_is_counted() {
        let relay = Relay::new(8).unwrap();
        assert_eq!(relay.capacity(), 8);
        assert_eq!(relay.push(&[1, 2, 3], 100, 7_000), 3);
        assert_eq!(relay.push(&[4], 200, 7_003), 1);
        assert_eq!(relay.len(), 4);
        let mut out = Vec::new();
        let mut marks = Vec::new();
        assert_eq!(relay.drain(&mut out, &mut marks), 4);
        assert_eq!(out, [1, 2, 3, 4]);
        assert_eq!(
            marks,
            [
                Chunk {
                    time_ns: 100,
                    samples: 3,
                    position: 7_000
                },
                Chunk {
                    time_ns: 200,
                    samples: 1,
                    position: 7_003
                }
            ]
        );
        assert!(relay.is_empty());
        // Ten into eight: two dropped, the mark says eight.
        let ten: Vec<i16> = (10..20).collect();
        assert_eq!(relay.push(&ten, 300, 7_004), 8);
        assert_eq!(relay.dropped(), 2);
        out.clear();
        marks.clear();
        relay.drain(&mut out, &mut marks);
        assert_eq!(out, (10..18).collect::<Vec<i16>>());
        assert_eq!(marks[0].samples, 8);
        assert_eq!(marks[0].position, 7_004);
        // Wrapping around the ring keeps the order.
        relay.push(&[7, 7, 7, 7, 7], 400, 7_014);
        out.clear();
        marks.clear();
        relay.drain(&mut out, &mut marks);
        relay.push(&[1, 2, 3, 4, 5, 6], 500, 7_019);
        out.clear();
        marks.clear();
        relay.drain(&mut out, &mut marks);
        assert_eq!(out, [1, 2, 3, 4, 5, 6]);
        assert_eq!(marks.len(), 1);
    }

    #[test]
    fn chunks_cross_in_order_while_the_counters_wrap() {
        // A relay that has carried all a counter can count but three
        // samples and two chunks: the next pushes take every counter past
        // its wrap, as a long stream does on a 32-bit player.
        let relay = Relay::new(8).unwrap();
        relay.head.store(usize::MAX - 2, Ordering::Release);
        relay.tail.store(usize::MAX - 2, Ordering::Release);
        relay.chunk_head.store(usize::MAX - 1, Ordering::Release);
        relay.chunk_tail.store(usize::MAX - 1, Ordering::Release);
        let mut out = Vec::new();
        let mut marks = Vec::new();
        let mut next = 0i16;
        for round in 0..6u64 {
            // Three chunks a round, drained together: the second round's
            // marks lie on both sides of the wrap.
            let mut sent = Vec::new();
            for k in 0..3u64 {
                let piece = [next, next + 1];
                next += 2;
                assert_eq!(relay.push(&piece, round * 10 + k, u64::MAX - k), 2);
                sent.extend(piece);
            }
            out.clear();
            marks.clear();
            assert_eq!(relay.drain(&mut out, &mut marks), 6, "round {round}");
            assert_eq!(out, sent, "round {round}");
            assert_eq!(
                marks.iter().map(|m| m.time_ns).collect::<Vec<_>>(),
                [round * 10, round * 10 + 1, round * 10 + 2],
                "round {round}"
            );
            assert_eq!(
                marks.iter().map(|m| m.position).collect::<Vec<_>>(),
                [u64::MAX, u64::MAX - 1, u64::MAX - 2],
                "round {round}"
            );
            assert!(relay.is_empty());
        }
        assert_eq!(relay.dropped(), 0);
        assert!(
            relay.chunk_head.load(Ordering::Acquire) < 100,
            "the counters wrapped"
        );
    }

    #[test]
    fn a_piece_ends_with_a_frame_whatever_the_frame_is() {
        let room = PIECE;
        // Stereo, linear or one-bit in words of any size: the room as it is.
        for stride in [1, 2, 4, 8] {
            assert_eq!(whole_frames(room, stride), room);
        }
        // Six channels, linear and in 32-bit one-bit words; three, five, seven.
        for stride in [3, 5, 6, 7, 24] {
            let n = whole_frames(room, stride);
            assert_eq!(
                n % stride,
                0,
                "a piece of {n} samples cuts a frame of {stride}"
            );
            assert!(room - n < stride, "no more room is left than a frame");
        }
        assert_eq!(whole_frames(8, 0), 8);
        assert_eq!(
            whole_frames(8, 9),
            8,
            "a frame larger than the room crosses as it comes"
        );
    }

    #[test]
    fn a_relay_holds_its_streams_buffer_within_its_bounds() {
        // CD audio behind half a second: the least a relay holds.
        assert_eq!(room_for(22_050, 5_512, 2), SAMPLES);
        // DSD512 in 32-bit words, an eighth of a second a write behind
        // half a second: the buffer and a period, to the power of two.
        let need = (352_800 + 88_200) * 8;
        let room = room_for(352_800, 88_200, 8);
        assert!(room >= need && room < 2 * need, "{room} for {need}");
        assert!(room.is_power_of_two());
        // One write of that stream alone is more than the least holds.
        assert!(88_200 * 8 > SAMPLES && 88_200 * 8 <= room);
        // A buffer of any size: never more than the most, never an overflow.
        assert_eq!(room_for(usize::MAX, usize::MAX, 8), SAMPLES_MOST);
        assert_eq!(room_for(40_000_000, 0, 8), SAMPLES_MOST);
        assert_eq!(room_for(0, 0, 0), SAMPLES);
        // A relay made that large holds a transfer that large, whole.
        let relay = Relay::new(room).unwrap();
        assert_eq!(relay.capacity(), room);
        let write = vec![0x69i16; 88_200 * 8];
        let mut pushed = 0;
        for piece in write.chunks(PIECE) {
            pushed += relay.push(piece, 1, 0);
        }
        assert_eq!(pushed, write.len());
        assert_eq!(relay.dropped(), 0);
    }

    #[test]
    fn relays_of_one_consumer_wake_the_one_event() {
        let event = Arc::new(Event::new().unwrap());
        let first = Relay::waking(8, event.clone()).unwrap();
        let second = Relay::waking(16, event.clone()).unwrap();
        // Nothing pushed: the wait ends at its timeout.
        let started = Instant::now();
        event.wait(20);
        assert!(started.elapsed() >= Duration::from_millis(15));
        // A push to either ends it at once, and so does a wake of either.
        for wake in 0..4 {
            match wake {
                0 => {
                    first.push(&[1], 1, 0);
                }
                1 => {
                    second.push(&[1], 1, 0);
                }
                2 => first.wake(),
                _ => second.wake(),
            }
            let started = Instant::now();
            event.wait(2_000);
            assert!(
                started.elapsed() < Duration::from_millis(400),
                "wake {wake}"
            );
        }
        // The first relay gone, the event lives on with the second.
        drop(first);
        second.wake();
        let started = Instant::now();
        second.wait(2_000);
        assert!(started.elapsed() < Duration::from_millis(400));
    }

    #[test]
    fn a_relay_full_of_marks_takes_nothing_more_until_drained() {
        let relay = Relay::new(1 << 16).unwrap();
        for i in 0..CHUNKS {
            assert_eq!(relay.push(&[1], i as u64, i as u64), 1);
        }
        assert_eq!(relay.push(&[1, 1], 9, 0), 0, "no room for the mark");
        assert_eq!(relay.dropped(), 2);
        let mut out = Vec::new();
        let mut marks = Vec::new();
        assert_eq!(relay.drain(&mut out, &mut marks), CHUNKS);
        assert_eq!(marks.len(), CHUNKS);
        assert_eq!(relay.push(&[1, 1], 10, 0), 2);
    }

    #[test]
    fn the_consumer_wakes_when_the_producer_pushes() {
        let relay = Arc::new(Relay::new(1024).unwrap());
        let producer = relay.clone();
        let handle = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            producer.push(&[42; 100], 1, 0);
        });
        let started = Instant::now();
        let mut out = Vec::new();
        let mut marks = Vec::new();
        while relay.drain(&mut out, &mut marks) == 0 && started.elapsed() < Duration::from_secs(2) {
            relay.wait(500);
        }
        handle.join().unwrap();
        assert_eq!(out.len(), 100);
        assert!(
            started.elapsed() < Duration::from_millis(400),
            "woke by the event, not the timeout"
        );
        // Without a push, the wait ends at the timeout.
        let started = Instant::now();
        relay.wait(20);
        assert!(started.elapsed() >= Duration::from_millis(15));
    }
}
