//! When a hop is shown. The measuring thread holds each hop back until
//! its audio is heard, so the meters keep step with the sound, and three
//! rules say when that is:
//!
//! - **Cadence.** A hop is placed at its own time by the sound, and no
//!   sooner than a hop's length after the one before it, so a period the
//!   player wrote at once fills the ring evenly.
//! - **Closing in.** A hop the cadence placed behind its sound is placed
//!   a little sooner than a hop's length after the one before, by a
//!   [`CLOSING`]th of a hop, and no further behind its sound than
//!   [`BEHIND_MAX_NS`] unless the hop before it stands later still. So
//!   what the cadence takes it gives back: a DAC whose clock runs ahead
//!   of the player's, a reading of the delay that came late, a player
//!   that writes in pieces of any size leave the meters where the sound
//!   is, however long the stream.
//! - **Room.** The queue of hops held back has [`HELD_MAX`] places. When
//!   one more hop comes than it has places, neighbours are joined two
//!   into one, as a reader joins the hops that arrive between two looks
//!   at the ring, and every place stands for twice as many hops from
//!   then on. So the queue reaches as far ahead as the stream's buffer is
//!   deep, no hop is dropped and none is shown before its sound, and the
//!   meters never stand still while the stream is measured.
//!
//! When a hop's audio is heard is the PCM's to say, and it says it of
//! one frame: so many frames stand between the last one it counts as
//! written and the sound. Every piece the player wrote carries its own
//! place in the stream, and the PCM's word is taken together with the
//! place it counts from ([`Word`]). So a piece is placed by where it
//! stands, whatever else the thread happened to hold at that look: the
//! first piece of a write whose rest is still on its way, a write the PCM
//! does not count yet, two writes the player made in one go.
//!
//! [`Timeline`] is the measuring thread's arithmetic with the clock and
//! the PCM's word handed in, so it runs the same under a test's clock.

use std::collections::VecDeque;

use crate::measure::Measure;
use crate::relay::Chunk;
use crate::ring::{merge_hops, Frame};

/// A hop behind its sound closes in by this share of a hop every hop:
/// 3900 parts in a million, above what a sound card's clock may differ
/// from the player's (USB allows 2500).
pub const CLOSING: u64 = 256;
/// The cadence places no hop later than this after its sound.
pub const BEHIND_MAX_NS: u64 = 1_000_000_000;
/// Places in the queue of hops held back for their time.
pub const HELD_MAX: usize = 1024;

/// The placing of hops in time: where the last one went.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pace {
    last: u64,
}

impl Pace {
    pub fn new() -> Self {
        Self::default()
    }

    /// When the hop whose audio is heard at `heard` is shown, a hop being
    /// `hop_ns` long. Never before `heard`, never before the hop placed
    /// before it.
    pub fn place(&mut self, heard: u64, hop_ns: u64) -> u64 {
        let even = self.last + hop_ns;
        let due = if heard >= even {
            heard
        } else {
            (even - hop_ns / CLOSING)
                .min(heard + BEHIND_MAX_NS)
                .max(heard)
                .max(self.last)
        };
        self.last = due;
        due
    }
}

/// One place in the queue: a hop, or hops joined into one, shown when
/// the last of them is heard.
#[derive(Debug)]
struct Place {
    due: u64,
    frame: Frame,
    /// Hops it stands for.
    hops: usize,
}

impl Place {
    /// This place and the one after it as one.
    fn join(self, later: Place) -> Place {
        Place {
            due: later.due,
            hops: self.hops + later.hops,
            frame: merge_hops([self.frame, later.frame].into_iter()).unwrap_or_default(),
        }
    }
}

/// The hops held back for their time, oldest first.
#[derive(Debug)]
pub struct Held {
    queue: VecDeque<Place>,
    room: usize,
    /// Hops a place stands for, at the most: one, and twice as many each
    /// time the places ran out.
    joined: usize,
}

impl Held {
    /// `room` places, two at the least.
    pub fn new(room: usize) -> Self {
        let room = room.max(2);
        Self {
            queue: VecDeque::with_capacity(room),
            room,
            joined: 1,
        }
    }

    /// Places taken.
    pub fn len(&self) -> usize {
        self.queue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// Hops a place stands for, at the most.
    pub fn joined(&self) -> usize {
        self.joined
    }

    /// Hops held, in all.
    pub fn hops(&self) -> usize {
        self.queue.iter().map(|p| p.hops).sum()
    }

    /// Forget what is held; a place is a hop again.
    pub fn clear(&mut self) {
        self.queue.clear();
        self.joined = 1;
    }

    /// The hops held were measured to another bank than the one `empty` is
    /// a hop of: each keeps its levels, its count and its time, and takes
    /// that bank's bins with nothing in them.
    pub fn rebank(&mut self, empty: &Frame) {
        for place in self.queue.iter_mut() {
            let frame = &mut place.frame;
            let bins = frame.spectrum.iter_mut().zip(&empty.spectrum);
            let hold = frame.hold.iter_mut().zip(&empty.hold);
            for (mine, theirs) in bins.chain(hold) {
                mine.clear();
                mine.resize(theirs.len(), 0.0);
            }
            frame.scale = empty.scale;
            frame.window = empty.window;
        }
    }

    /// Hold `frame` until `due`, a time no sooner than that of the hop
    /// held before it.
    pub fn hold(&mut self, due: u64, frame: Frame) {
        let mut hop = Place {
            due,
            frame,
            hops: 1,
        };
        for _ in 0..2 {
            // The newest place takes the hop while it stands for fewer
            // than a place may.
            match self.queue.pop_back() {
                Some(last) if last.hops < self.joined => hop = last.join(hop),
                Some(last) => self.queue.push_back(last),
                None => {}
            }
            if self.queue.len() < self.room {
                break;
            }
            // No place left: neighbours are joined two into one, oldest
            // first, and the hop is tried again.
            self.joined *= 2;
            let places = self.queue.len();
            for _ in 0..places / 2 {
                if let (Some(first), Some(second)) =
                    (self.queue.pop_front(), self.queue.pop_front())
                {
                    self.queue.push_back(first.join(second));
                }
            }
            if places % 2 == 1 {
                // The places were an odd number: the newest had no
                // neighbour, stands first now, and goes last again.
                self.queue.rotate_left(1);
            }
        }
        self.queue.push_back(hop);
    }

    /// When the oldest place is due.
    pub fn next_due(&self) -> Option<u64> {
        self.queue.front().map(|p| p.due)
    }

    /// The oldest place's hop, once its time has come.
    pub fn due(&mut self, now: u64) -> Option<Frame> {
        if self.queue.front().is_some_and(|p| p.due <= now) {
            self.queue.pop_front().map(|p| p.frame)
        } else {
            None
        }
    }
}

/// The PCM's word on the sound: what it says of its delay, and the place
/// in the stream it says it of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Word {
    /// Frames between the last one the PCM counts as written and the sound.
    pub delay: u64,
    /// Where that last frame ends in the stream: the frames of every whole
    /// transfer up to then, as the producer counts them.
    pub at: u64,
}

impl Word {
    /// The word as the thread may take it. The PCM said `delay` between
    /// two readings of the producer's count of whole transfers, `before`
    /// and `after`: the delay is of that count where no transfer ended
    /// meanwhile, and of no place the thread can know where one did.
    pub fn said(before: u64, delay: u64, after: u64) -> Option<Self> {
        (before == after).then_some(Self { delay, at: before })
    }

    /// When the frame at `position` is heard, the word said at `now` of a
    /// stream of `rate` frames a second: after `now` by the frames that
    /// stand before it, or before `now` when it has played already.
    fn heard(&self, position: u64, now: u64, rate: u64) -> u64 {
        let ahead = position as i128 + self.delay as i128 - self.at as i128;
        let ns = ahead * 1_000_000_000 / rate.max(1) as i128;
        (now as i128 + ns).clamp(0, u64::MAX as i128) as u64
    }
}

/// What is known of the sound at one look at the relay.
#[derive(Clone, Copy, Debug)]
pub struct Heard {
    /// The monotonic clock at the look: when the PCM said its word, where
    /// it said one.
    pub now: u64,
    /// The PCM's word, where it says one.
    pub word: Option<Word>,
    /// Frames the player keeps ahead of what is heard, by the buffer and
    /// period it asked for: what stands in where the PCM does not say.
    pub lead: u64,
}

/// One transfer of the player's on its way through: a transfer larger
/// than the relay's piece crosses in several, all marked with its arrival.
#[derive(Clone, Copy, Debug)]
struct Transfer {
    /// When it arrived.
    time_ns: u64,
    /// Frames the buffer held ahead of it then, by the lead.
    ahead: u64,
    /// Frames of it taken so far.
    taken: u64,
}

/// A stream's hops from the pieces the player wrote to the moments they
/// are shown.
#[derive(Debug)]
pub struct Timeline {
    pace: Pace,
    held: Held,
    /// Frames the player has written since the stream began: a stream
    /// starts with an empty buffer, so its first frames are heard at once.
    written: u64,
    /// The transfer the last piece was of.
    transfer: Option<Transfer>,
    /// Where the stream began: a piece from before it is of sound that
    /// was never heard, or of another stream.
    since: u64,
}

impl Default for Timeline {
    fn default() -> Self {
        Self::new()
    }
}

impl Timeline {
    pub fn new() -> Self {
        Self {
            pace: Pace::new(),
            held: Held::new(HELD_MAX),
            written: 0,
            transfer: None,
            since: 0,
        }
    }

    /// A new stream, begun at `since` in the producer's count of frames:
    /// what the old one left behind is not the new one's, neither the hops
    /// held nor a piece still on its way.
    pub fn start(&mut self, since: u64) {
        self.pace = Pace::new();
        self.held.clear();
        self.written = 0;
        self.transfer = None;
        self.since = since;
    }

    /// The hops held back for their time.
    pub fn held(&self) -> &Held {
        &self.held
    }

    /// When the next hop is due.
    pub fn next_due(&self) -> Option<u64> {
        self.held.next_due()
    }

    /// The next hop, once its time has come.
    pub fn due(&mut self, now: u64) -> Option<Frame> {
        self.held.due(now)
    }

    /// One look at the relay: `pieces` are what arrived, `samples` what
    /// they hold, end to end. Each piece of the stream on hand is
    /// measured and its hops placed: where the PCM says its word, by the
    /// piece's own place in the stream against the place the word is of;
    /// where it does not, a transfer is heard from the lead after it
    /// arrived, its later pieces after its earlier ones. A hop is heard
    /// when its last frame plays, and held until then.
    ///
    /// The theme on show may ask for another bank while hops wait their
    /// time. Those were measured to the bank before: their levels are the
    /// sound's all the same and are shown, their bins are not the new
    /// ring's and are left empty.
    pub fn take(&mut self, measure: &mut Measure, samples: &[i16], pieces: &[Chunk], at: Heard) {
        if measure.follow_demand() {
            self.held.rebank(measure.empty());
        }
        let Some(shape) = measure.shape() else {
            return;
        };
        let rate = shape.rate.max(1) as u64;
        let per_frame = (shape.channels as u64).max(1)
            * if shape.layout.is_dsd() {
                shape.layout.bytes() as u64
            } else {
                1
            };
        let hop_ns = measure.hop() as u64 * 1_000_000_000 / rate;
        // The demand may ask for the hops ahead of the sound, for a
        // screen whose own path to the eye runs behind it.
        let ahead_ns = u64::from(measure.demand().ahead_ms) * 1_000_000;
        let mut offset = 0usize;
        let Timeline {
            pace,
            held,
            written,
            transfer,
            since,
        } = self;
        for piece in pieces {
            let n = piece.samples as usize;
            let Some(part) = samples.get(offset..offset + n) else {
                break;
            };
            offset += n;
            if piece.position < *since {
                continue;
            }
            let frames = n as u64 / per_frame;
            // A transfer is heard after whatever the buffer held ahead of
            // it: the lead once the player has filled the buffer, less
            // before. A piece with the arrival of the one before it is
            // more of the same transfer.
            let of = match transfer {
                Some(t) if t.time_ns == piece.time_ns => t,
                _ => transfer.insert(Transfer {
                    time_ns: piece.time_ns,
                    ahead: (*written).min(at.lead),
                    taken: 0,
                }),
            };
            let heard_from = match at.word {
                Some(word) => word.heard(piece.position, at.now, rate),
                None => of.time_ns + (of.ahead + of.taken) * 1_000_000_000 / rate,
            };
            of.taken += frames;
            *written += frames;
            measure.take(part, &mut |frame, frames_in| {
                let heard =
                    (heard_from + frames_in as u64 * 1_000_000_000 / rate).saturating_sub(ahead_ns);
                held.hold(pace.place(heard, hop_ns), frame.clone());
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::measure::{Settings, Shape};
    use crate::sample::Layout;
    use std::path::PathBuf;

    const HOP: u64 = 23_219_954; // 1024 frames at 44100 Hz

    fn frame(n: u64) -> Frame {
        Frame {
            frames: n,
            ..Frame::default()
        }
    }

    #[test]
    fn a_hop_goes_at_its_sound_and_a_written_ahead_period_keeps_the_cadence() {
        let mut pace = Pace::new();
        // Hops heard a hop apart are shown when they are heard.
        for k in 1..=100u64 {
            assert_eq!(pace.place(k * HOP, HOP), k * HOP);
        }
        // A gap in the sound is a gap in the hops.
        assert_eq!(pace.place(200 * HOP, HOP), 200 * HOP);
        // Five hops that say the same moment (a period written at once,
        // where the PCM does not say its delay) follow one another, each
        // a 256th of a hop sooner than a whole hop after the last.
        let mut last = 200 * HOP;
        for _ in 0..5 {
            let due = pace.place(200 * HOP, HOP);
            assert_eq!(due - last, HOP - HOP / CLOSING);
            last = due;
        }
    }

    #[test]
    fn hops_never_go_back_and_never_before_their_sound() {
        let mut pace = Pace::new();
        let mut last = 0;
        // Times that jump about as a delay read in steps of a period does.
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        let mut heard = 1_000_000_000u64;
        for _ in 0..200_000 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let wobble = seed % 60_000_000;
            heard += HOP;
            let said = heard + wobble - 30_000_000;
            let due = pace.place(said, HOP);
            assert!(
                due >= last,
                "a hop is never placed before the one before it"
            );
            assert!(due >= said, "a hop is never placed before its sound");
            assert!(
                due <= heard + 30_000_000 + HOP,
                "a hop stays within the wobble of its sound: {} late",
                due - heard
            );
            last = due;
        }
    }

    /// Hops that come `faster` parts in a million sooner than a hop apart,
    /// for `seconds`: how far behind its sound the last one is shown.
    fn behind_after(faster: u64, seconds: u64) -> u64 {
        let mut pace = Pace::new();
        let apart = HOP - HOP * faster / 1_000_000;
        let mut heard = 0u64;
        let mut behind = 0;
        for _ in 0..seconds * 1_000_000_000 / apart {
            heard += apart;
            behind = pace.place(heard, HOP) - heard;
        }
        behind
    }

    #[test]
    fn a_fast_dac_clock_does_not_leave_the_meters_behind() {
        // A day of one stream on a DAC 100 parts in a million fast, then
        // 2500, the most USB allows: the last hop is shown with its sound.
        assert_eq!(behind_after(100, 86_400), 0);
        assert_eq!(behind_after(2_500, 86_400), 0);
        // The rule as it stood (a whole hop after the last, nothing given
        // back) was 8.6 s behind after that day at 100, and 216 s at 2500.
    }

    #[test]
    fn hops_that_keep_coming_too_fast_stay_a_second_behind_at_the_most() {
        // Nothing the tap measures comes a tenth too fast; were it to,
        // the meters run a second behind, for an hour as for a minute.
        for seconds in [60, 3_600] {
            let behind = behind_after(100_000, seconds);
            assert!(
                behind <= BEHIND_MAX_NS,
                "{} ns behind after {seconds} s",
                behind
            );
            assert!(behind > BEHIND_MAX_NS - 2 * HOP);
        }
    }

    #[test]
    fn a_lag_is_given_back() {
        let mut pace = Pace::new();
        let mut heard = 0u64;
        for _ in 0..100 {
            heard += HOP;
            pace.place(heard, HOP);
        }
        // One reading that came 80 ms late puts a hop 80 ms behind.
        assert_eq!(
            pace.place(heard + HOP + 80_000_000, HOP),
            heard + HOP + 80_000_000
        );
        heard += HOP;
        // The hops after it close in, and are back with their sound
        // within 256 times the lag.
        let mut behind = u64::MAX;
        let mut hops = 0u64;
        while behind > 0 {
            heard += HOP;
            behind = pace.place(heard, HOP) - heard;
            hops += 1;
            assert!(hops < 2_000, "still {behind} ns behind after {hops} hops");
        }
        assert!(hops * HOP <= 257 * 80_000_000);
    }

    /// A hop that is told from every other: a bin of its own.
    fn marked(n: usize, of: usize) -> Frame {
        let mut bins = vec![0.0; of];
        bins[n] = 1.0;
        Frame {
            frames: (n as u64 + 1) * 1024,
            peak: [n as f32, 0.0],
            spectrum: [bins, Vec::new()],
            ..Frame::default()
        }
    }

    #[test]
    fn a_queue_with_room_holds_every_hop_to_its_time() {
        let mut held = Held::new(4);
        for n in 1..=4u64 {
            held.hold(n * 1000, frame(n));
        }
        assert_eq!((held.len(), held.hops(), held.joined()), (4, 4, 1));
        assert_eq!(held.next_due(), Some(1000));
        assert!(held.due(999).is_none(), "no hop before its time");
        assert_eq!(held.due(1000).map(|f| f.frames), Some(1));
        assert!(held.due(1999).is_none());
        // Hops whose time has come go one by one, oldest first.
        assert_eq!(held.due(10_000).map(|f| f.frames), Some(2));
        assert_eq!(held.due(10_000).map(|f| f.frames), Some(3));
        assert_eq!(held.due(10_000).map(|f| f.frames), Some(4));
        assert!(held.due(10_000).is_none());
        assert!(held.is_empty());
        assert_eq!(held.next_due(), None);
    }

    #[test]
    fn a_full_queue_joins_its_hops_two_into_one_and_loses_none() {
        let mut held = Held::new(4);
        for n in 0..4usize {
            held.hold((n as u64 + 1) * 1000, marked(n, 8));
        }
        // A fifth hop: the four are two, each shown when its later half
        // is heard and carrying both; the fifth has a place of its own.
        held.hold(5000, marked(4, 8));
        assert_eq!((held.len(), held.hops(), held.joined()), (3, 5, 2));
        assert_eq!(held.next_due(), Some(2000));
        assert!(held.due(1999).is_none(), "the pair waits for its later hop");
        let pair = held.due(2000).unwrap();
        assert_eq!(pair.frames, 2 * 1024, "the count is the later hop's");
        assert_eq!(pair.peak[0], 1.0, "the peak the higher of the two");
        assert_eq!(
            pair.spectrum[0][..3],
            [1.0, 1.0, 0.0],
            "both hops are in it"
        );
        // The sixth joins the fifth, which stood alone; the seventh has
        // a place of its own again.
        held.hold(6000, marked(5, 8));
        assert_eq!((held.len(), held.hops()), (2, 4));
        held.hold(7000, marked(6, 8));
        assert_eq!((held.len(), held.hops()), (3, 5));
        assert_eq!(held.due(9000).map(|f| f.frames), Some(4 * 1024));
        let pair = held.due(9000).unwrap();
        assert_eq!(pair.spectrum[0][4..6], [1.0, 1.0]);
        // A place that stands for fewer hops than it may goes at its own
        // time when no hop came to join it.
        assert_eq!(held.next_due(), Some(7000));
        assert_eq!(held.due(7000).map(|f| f.frames), Some(7 * 1024));
        assert!(held.is_empty());
        // What is held is forgotten with the stream, and a place is a
        // hop again.
        held.hold(8000, marked(7, 8));
        held.clear();
        assert_eq!((held.len(), held.hops(), held.joined()), (0, 0, 1));
    }

    #[test]
    fn hops_held_take_another_banks_bins_and_keep_their_levels() {
        // Three hops of a bank of eight bins wait their time, each with a
        // bin and a level of its own.
        let mut held = Held::new(4);
        for n in 0..3usize {
            let mut hop = marked(n, 8);
            hop.rms = [0.25, 0.5];
            hop.hold = [vec![0.9; 8], vec![0.9; 8]];
            held.hold((n as u64 + 1) * 1000, hop);
        }
        // Another bank is asked for: five bins, its own scale and window.
        let empty = Frame {
            spectrum: [vec![0.0; 5], vec![0.0; 5]],
            hold: [vec![0.0; 5], vec![0.0; 5]],
            scale: bank::Scale::Mel,
            window: 4096,
            ..Frame::default()
        };
        held.rebank(&empty);
        assert_eq!(
            (held.len(), held.hops(), held.next_due()),
            (3, 3, Some(1000))
        );
        // Hops of the new bank come, one more than the queue has places:
        // the ones that waited are joined with them, and lose none of
        // the new hops' bins for having none of their own.
        for n in 3..5usize {
            let mut hop = marked(n - 3, 5);
            hop.frames = (n as u64 + 1) * 1024;
            hop.scale = bank::Scale::Mel;
            hop.window = 4096;
            hop.hold = [vec![0.0; 5], vec![0.0; 5]];
            held.hold((n as u64 + 1) * 1000, hop);
        }
        assert_eq!((held.len(), held.hops(), held.joined()), (3, 5, 2));
        // The first two that waited, as one: their levels and count, the
        // new bank's bins with nothing in them.
        let pair = held.due(2000).unwrap();
        assert_eq!(pair.frames, 2 * 1024);
        assert_eq!((pair.peak[0], pair.rms), (1.0, [0.25, 0.5]));
        assert_eq!(pair.spectrum, [vec![0.0; 5], vec![0.0; 5]]);
        assert_eq!(pair.hold, [vec![0.0; 5], vec![0.0; 5]]);
        assert_eq!((pair.scale, pair.window), (bank::Scale::Mel, 4096));
        // The third with the first of the new bank: the level of the one
        // that waited, the bins of the new one.
        let pair = held.due(4000).unwrap();
        assert_eq!(pair.frames, 4 * 1024);
        assert_eq!(pair.peak[0], 2.0);
        assert_eq!(pair.spectrum[0], [1.0, 0.0, 0.0, 0.0, 0.0]);
        let last = held.due(5000).unwrap();
        assert_eq!(last.spectrum[0], [0.0, 1.0, 0.0, 0.0, 0.0]);
        assert!(held.is_empty());
    }

    #[test]
    fn no_hop_is_lost_or_shown_before_its_time_however_deep_the_queue_runs() {
        // Six thousand hops a millisecond apart through queues of small
        // sizes, each hop due `deep` hops after it comes, the reader
        // taking what is due at moments of no pattern.
        const HOPS: usize = 6_000;
        for (room, deep) in [
            (2usize, 1_000usize),
            (3, 2_000),
            (4, 1_000),
            (5, 0),
            (8, 5_000),
            (16, 5_000),
            (64, 5_000),
            (64, 30),
            (64, 64),
            (64, 65),
        ] {
            let what = format!("room {room}, {deep} deep");
            let due_of = |n: usize| (n + 1 + deep) as u64 * 1_000_000;
            let mut held = Held::new(room);
            let mut seen = vec![false; HOPS];
            let mut last_frames = 0u64;
            let mut take = |held: &mut Held, now: u64| {
                while let Some(frame) = held.due(now) {
                    assert!(frame.frames > last_frames, "{what}: in order");
                    last_frames = frame.frames;
                    let latest = (frame.frames / 1024 - 1) as usize;
                    assert!(now >= due_of(latest), "{what}: shown before its sound");
                    for (n, bin) in frame.spectrum[0].iter().enumerate() {
                        if *bin > 0.0 {
                            assert!(!seen[n], "{what}: hop {n} twice");
                            assert!(
                                n <= latest && latest - n < held.joined(),
                                "{what}: hop {n} shown with hop {latest}"
                            );
                            seen[n] = true;
                        }
                    }
                }
            };
            let mut seed = 0x1234_5678_9ABC_DEF1u64 + (room * 7919 + deep) as u64;
            for n in 0..HOPS {
                held.hold(due_of(n), marked(n, HOPS));
                assert!(held.len() <= room, "{what}: {} places", held.len());
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                if seed.is_multiple_of(3) {
                    take(&mut held, (n + 1) as u64 * 1_000_000);
                }
            }
            take(&mut held, u64::MAX);
            assert!(held.is_empty(), "{what}");
            assert!(seen.iter().all(|s| *s), "{what}: every hop was shown");
            // Hops are joined no more than the depth asks: the places
            // hold what the stream is deep, and what the reader left a
            // while.
            let most = (deep + 64).div_ceil(room).next_power_of_two();
            assert!(held.joined() <= most, "{what}: joined {}", held.joined());
            if deep + 64 <= room {
                assert_eq!(held.joined(), 1, "{what}");
            }
            if deep > 2 * room {
                assert!(
                    held.joined() >= deep / room / 2,
                    "{what}: joined {}",
                    held.joined()
                );
            }
        }
    }

    // ---- a stream under a clock of the test's own ----------------------

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("glass-pace-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn measure_of(d: &PathBuf, format: i32, rate: u32) -> Measure {
        let mut measure = Measure::new(
            d,
            Settings {
                ring: "pace".into(),
                hop: 0,
                slots: 8,
            },
        );
        measure
            .set_shape(Some(Shape {
                rate,
                channels: 2,
                layout: Layout::from_alsa(format).unwrap(),
            }))
            .unwrap();
        assert_eq!(measure.hop(), 1024, "the bank's hop");
        measure
    }

    /// `frames` frames of stereo silence in each kind's own form: native
    /// DSD as the plugin hands it over, DoP with its markers, linear zeros.
    fn silence(format: i32, dop: bool, from: usize, frames: usize) -> Vec<i16> {
        let layout = Layout::from_alsa(format).unwrap();
        let per_frame = 2 * if layout.is_dsd() { layout.bytes() } else { 1 };
        let mut samples = Vec::with_capacity(frames * per_frame);
        for f in from..from + frames {
            for _ in 0..per_frame {
                samples.push(if layout.is_dsd() {
                    0x69
                } else if dop {
                    (((if f % 2 == 0 { 0x05 } else { 0xFA }) << 8) | 0x69) as i16
                } else {
                    0
                });
            }
        }
        samples
    }

    /// What a stream is: its ALSA format, frames a second, frames the
    /// player writes at once, how many writes its buffer holds, how fast
    /// the DAC's clock runs against the player's in parts per million,
    /// and whether the PCM says its delay.
    #[derive(Clone, Copy, Debug)]
    struct Stream {
        format: i32,
        rate: u32,
        dop: bool,
        write: usize,
        deep: u64,
        ppm: i64,
        told: bool,
    }

    /// What became of it.
    #[derive(Debug)]
    struct Shown {
        /// Frames the player wrote.
        written: u64,
        /// Frames put into the ring: a hop each, or hops joined.
        shown: u64,
        /// Frames the last hop shown counts.
        frames: u64,
        /// Hops a place in the queue stood for at the end, at the most.
        joined: usize,
        /// The longest the meters stood between two hops, in ns.
        longest_wait: u64,
        /// The furthest a hop was shown after its sound and before it, in ns.
        furthest_behind: u64,
        furthest_ahead: u64,
        /// Hops still held when the stream ended.
        held_at_end: usize,
    }

    /// The latest a write comes after its moment, at the most, in ns: a
    /// player is woken when a write's worth has played and takes a while.
    fn late_max(s: &Stream) -> u64 {
        (s.write as u64 * 1_000_000_000 / s.rate as u64 / 4).min(2_000_000)
    }

    /// What a write and the thread's look at it take at the most while
    /// the player fills its buffer, and a second look at the same write,
    /// in ns.
    const FILL_WRITE_NS: u64 = 45_000;
    const LOOK_NS: u64 = 200_000;
    const LOOK_AGAIN_NS: u64 = 90_000;

    /// Where the stream begins in the producer's count of frames: a tap
    /// counts on from stream to stream.
    const BEGAN: u64 = 5_000_000_011;

    /// Play `seconds` of `s` through the measuring and the timeline as
    /// the plugin's thread does, under a clock that is the test's. The
    /// DAC plays from the first write on, at its own clock. The player
    /// fills its buffer at once, then writes `write` frames each time as
    /// many have played, never at the same lateness twice. The thread
    /// looks a moment after each write and wakes for every hop that falls
    /// due. How it comes to see a write is never the same for long: the
    /// whole write with the PCM's word of it; its first pieces in one
    /// look and the rest in a second, the word counting the whole write
    /// both times, as when the thread waited its turn at the PCM; or the
    /// whole write with a word that does not count it yet, as when the
    /// look fell between the hand-over and the PCM's own count.
    fn play(tag: &str, s: Stream, seconds: u64) -> Shown {
        let d = dir(tag);
        let mut measure = measure_of(&d, s.format, s.rate);
        let layout = Layout::from_alsa(s.format).unwrap();
        let stride = 2 * if layout.is_dsd() { layout.bytes() } else { 1 };
        // One write's samples; a write is an even count of frames, so DoP's
        // markers alternate across writes as within them.
        assert!(!s.dop || s.write.is_multiple_of(2));
        let samples = silence(s.format, s.dop, 0, s.write);
        let per_piece = crate::relay::whole_frames(crate::relay::PIECE, stride) / stride;
        let write = s.write as u64;
        // When the DAC plays its frame `n`, and how many it has played by `t`.
        let dac = s.rate as u128 * (1_000_000 + s.ppm) as u128;
        let played_ns = |n: u64| -> u64 { (n as u128 * 1_000_000_000_000_000 / dac) as u64 };
        let played_by = |t: u64| -> u64 { (t as u128 * dac / 1_000_000_000_000_000) as u64 };
        let lead = (s.deep - 1) * write;
        let mut seed = 0x9E37_79B9_7F4A_7C15u64 ^ (write << 20) ^ s.rate as u64;
        let mut random = |below: u64| -> u64 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % below.max(1)
        };
        let mut timeline = Timeline::new();
        timeline.start(BEGAN);
        let mut shown = Shown {
            written: 0,
            shown: 0,
            frames: 0,
            joined: 1,
            longest_wait: 0,
            furthest_behind: 0,
            furthest_ahead: 0,
            held_at_end: 0,
        };
        let mut last_shown = None;
        let mut show = |shown: &mut Shown, frame: &Frame, at: u64| {
            // A hop's sound is its last frame's.
            let heard = played_ns(frame.frames);
            shown.shown += 1;
            assert!(frame.frames > shown.frames, "hops are shown in order");
            shown.frames = frame.frames;
            if let Some(last) = last_shown {
                shown.longest_wait = shown.longest_wait.max(at - last);
            }
            last_shown = Some(at);
            shown.furthest_behind = shown.furthest_behind.max(at.saturating_sub(heard));
            shown.furthest_ahead = shown.furthest_ahead.max(heard.saturating_sub(at));
        };
        let mut written = 0u64;
        let mut looked = 0u64;
        let mut k = 0u64;
        loop {
            // The buffer's fill: one write after another. Then a write
            // when as many frames have played, a little late.
            let arrived = if k < s.deep {
                looked + 5_000 + random(FILL_WRITE_NS - 5_000)
            } else {
                played_ns((k + 1 - s.deep) * write) + random(late_max(&s))
            };
            if arrived >= seconds * 1_000_000_000 {
                break;
            }
            k += 1;
            // The write's pieces, each with its place in the stream.
            let mut pieces = Vec::new();
            let mut left = s.write;
            let mut position = BEGAN + written;
            while left > 0 {
                let n = left.min(per_piece);
                pieces.push(Chunk {
                    time_ns: arrived,
                    samples: (n * stride) as u32,
                    position,
                });
                position += n as u64;
                left -= n;
            }
            written += write;
            // How the thread comes to see it.
            let way = random(3);
            let cut = if way == 1 && pieces.len() > 1 {
                1 + random(pieces.len() as u64 - 1) as usize
            } else {
                pieces.len()
            };
            let mut now = arrived + 20_000 + random(LOOK_NS - 20_000);
            let mut from = 0usize;
            for (i, look) in [&pieces[..cut], &pieces[cut..]].into_iter().enumerate() {
                if look.is_empty() {
                    continue;
                }
                if i == 1 {
                    now += 30_000 + random(LOOK_AGAIN_NS - 30_000);
                }
                // The hops that fall due before the thread's look.
                while let Some(due) = timeline.next_due().filter(|due| *due <= now) {
                    let frame = timeline.due(due).unwrap();
                    show(&mut shown, &frame, due.max(looked));
                }
                // The word counts this write, or not yet where the sound
                // still has frames counted before it.
                let before = written - write;
                let counted = if way == 2 && before > played_by(now) {
                    before
                } else {
                    written
                };
                let word = s.told.then(|| Word {
                    delay: counted - played_by(now).min(counted),
                    at: BEGAN + counted,
                });
                let n: usize = look.iter().map(|c| c.samples as usize).sum();
                timeline.take(
                    &mut measure,
                    &samples[from..from + n],
                    look,
                    Heard { now, word, lead },
                );
                from += n;
                looked = now;
            }
        }
        shown.held_at_end = timeline.held().hops();
        shown.joined = timeline.held().joined();
        shown.written = written;
        let _ = std::fs::remove_dir_all(&d);
        shown
    }

    const S16: i32 = 2;
    const S32: i32 = 10;
    const DSD_U8: i32 = 48;
    const DSD_U32_BE: i32 = 52;

    fn stream(format: i32, rate: u32, write: usize) -> Stream {
        Stream {
            format,
            rate,
            dop: false,
            write,
            deep: 3,
            ppm: 0,
            told: true,
        }
    }

    fn check(tag: &str, s: Stream, seconds: u64) {
        let shown = play(tag, s, seconds);
        let hop_ns = 1024u64 * 1_000_000_000 / s.rate as u64;
        let what = format!("{s:?} for {seconds} s: {shown:?}");
        // Every hop the stream holds is shown or waits its time, one per
        // 1024 frames written, however the writes are cut, and in order.
        assert_eq!(
            shown.frames / 1024 + shown.held_at_end as u64,
            shown.written / 1024,
            "a hop per 1024 frames written: {what}"
        );
        assert_eq!(shown.frames % 1024, 0, "{what}");
        // A hop has a place of its own in the queue while the stream's
        // buffer is no deeper than the queue has places; a deeper one
        // has its hops joined, no more of them than its depth asks.
        let deep = s.deep * s.write as u64 / 1024;
        let joined = (deep.div_ceil(HELD_MAX as u64)).next_power_of_two();
        assert!(
            shown.joined as u64 <= 2 * joined && (deep > HELD_MAX as u64 || shown.joined == 1),
            "hops joined for no want of room, {deep} deep: {what}"
        );
        if shown.joined == 1 {
            assert_eq!(
                shown.shown * 1024,
                shown.frames,
                "none lost, none twice: {what}"
            );
        }
        // A hop is shown with its sound, from the first of the stream to
        // the last: within what the DAC's clock drifts over the buffer
        // (the delay is frames, the DAC's seconds are its own), a
        // sixteenth of a hop for the cadence, and a tenth of a
        // millisecond for the thread. Where the PCM does not say its
        // delay a write is taken as heard the lead after it came: within
        // how late the player wrote as well, and after its sound by how
        // long the buffer's fill took, which is taken as one moment.
        // Hops joined are shown when the last of them is heard, and are
        // held to that here.
        let buffer_ns = s.deep * s.write as u64 * 1_000_000_000 / s.rate as u64;
        let drift = buffer_ns * s.ppm.unsigned_abs() / 1_000_000;
        let ahead = drift + hop_ns / 16 + 100_000 + if s.told { 0 } else { late_max(&s) };
        let fill = if s.told {
            0
        } else {
            s.deep * (FILL_WRITE_NS + LOOK_NS + LOOK_AGAIN_NS)
        };
        let behind = ahead + fill;
        assert!(
            shown.furthest_behind <= behind,
            "a hop was shown {} us after its sound, {behind} ns allowed: {what}",
            shown.furthest_behind / 1_000
        );
        assert!(
            shown.furthest_ahead <= ahead,
            "a hop was shown {} us before its sound, {ahead} ns allowed: {what}",
            shown.furthest_ahead / 1_000
        );
        // So the meters never stand: a hop follows a hop.
        assert!(
            shown.longest_wait <= shown.joined as u64 * hop_ns + 2 * ahead + fill,
            "the meters stood {} us: {what}",
            shown.longest_wait / 1_000
        );
    }

    #[test]
    fn native_dsd_keeps_its_meters_whatever_the_player_writes() {
        // DSD128 in 32-bit words, as the forum's player had it. With the
        // rule as it stood the last hop of a stream was shown 262 s in
        // where the player wrote 22050 words at a time, 130 s at 8820,
        // 37 s at 4410, 15 s at 2205; each plays well past that here.
        for (i, (write, seconds)) in [
            (22_050usize, 420u64),
            (8_820, 150),
            (4_410, 45),
            (2_205, 20),
            (16_384, 10),
            (4_096, 10),
            (1_000, 10),
            (37, 10),
        ]
        .into_iter()
        .enumerate()
        {
            check(
                &format!("dsd128-{i}"),
                stream(DSD_U32_BE, 176_400, write),
                seconds,
            );
        }
        // The same where the PCM does not say its delay.
        for (i, write) in [22_050usize, 4_410].into_iter().enumerate() {
            let s = Stream {
                told: false,
                ..stream(DSD_U32_BE, 176_400, write)
            };
            check(&format!("dsd128-untold-{i}"), s, 20);
        }
    }

    #[test]
    fn every_dsd_rate_and_word_keeps_its_meters() {
        // DSD64, DSD256 and DSD512 in 32-bit words, DSD64 in bytes, on a
        // DAC a little fast: writes of an eighth of a second, and of a
        // size no hop divides.
        for (i, (format, rate)) in [
            (DSD_U32_BE, 88_200u32),
            (DSD_U32_BE, 352_800),
            (DSD_U32_BE, 705_600),
            (DSD_U8, 352_800),
        ]
        .into_iter()
        .enumerate()
        {
            for (j, write) in [(rate / 8) as usize, 4_410].into_iter().enumerate() {
                let s = Stream {
                    ppm: 150,
                    ..stream(format, rate, write)
                };
                check(&format!("dsd-{i}-{j}"), s, 10);
            }
        }
    }

    #[test]
    fn dop_keeps_its_meters_whatever_the_player_writes() {
        // DSD128 and DSD64 over PCM. With the rule as it stood the last
        // hop was shown 131 s into DSD128 written 22050 frames at a time.
        for (i, (rate, write, seconds)) in [
            (352_800u32, 22_050usize, 150u64),
            (352_800, 44_100, 10),
            (176_400, 4_410, 20),
            (176_400, 8_192, 10),
        ]
        .into_iter()
        .enumerate()
        {
            let s = Stream {
                dop: true,
                ..stream(S32, rate, write)
            };
            check(&format!("dop-{i}"), s, seconds);
        }
    }

    #[test]
    fn linear_audio_is_shown_with_its_sound_on_any_clock() {
        // Writes of the sizes players use; a DAC exact, and at the most
        // USB allows slow and fast; the PCM saying its delay or not. The
        // rule as it stood was 2.5 ms further behind the sound with every
        // second of a DAC that fast.
        for (i, (rate, write, clocks, seconds)) in [
            (44_100u32, 5_512usize, &[0i64, -2_500, 2_500][..], 6u64),
            (44_100, 441, &[2_500][..], 6),
            (48_000, 6_000, &[-2_500, 2_500][..], 5),
            (96_000, 12_000, &[2_500][..], 4),
            (192_000, 24_000, &[0, 2_500][..], 2),
            // A write the relay carries in two pieces.
            (768_000, 96_000, &[2_500][..], 1),
        ]
        .into_iter()
        .enumerate()
        {
            for ppm in clocks {
                for told in [true, false] {
                    let s = Stream {
                        ppm: *ppm,
                        told,
                        ..stream(S16, rate, write)
                    };
                    check(&format!("pcm-{i}-{ppm}-{told}"), s, seconds);
                }
            }
        }
    }

    #[test]
    fn a_stream_deeper_than_the_queue_is_shown_with_its_sound_all_the_same() {
        // Streams whose buffer holds more hops than the queue has places.
        // The rule as it stood dropped each of their hops before its time
        // and the meters never moved. DSD512 in bytes behind the half
        // second a player asks for by itself (1378 hops) and behind two
        // seconds (5512); DSD512 in 32-bit words behind two seconds
        // (1378); 384 kHz behind three (1125).
        for (i, (format, rate, write, deep)) in [
            (DSD_U8, 2_822_400u32, 352_800usize, 4u64),
            (DSD_U8, 2_822_400, 352_800, 16),
            (DSD_U32_BE, 705_600, 35_280, 40),
            (S16, 384_000, 48_000, 24),
        ]
        .into_iter()
        .enumerate()
        {
            let s = Stream {
                deep,
                ppm: 100,
                ..stream(format, rate, write)
            };
            let seconds = if format == S16 { 2 } else { 8 };
            check(&format!("deep-{i}"), s, seconds);
            let untold = Stream { told: false, ..s };
            if format != S16 {
                check(&format!("deep-untold-{i}"), untold, seconds);
            }
        }
    }

    // ---- the timeline's own rules, moment by moment ---------------------

    /// Whether every hop was placed where it was wanted, to the two
    /// nanoseconds the divisions round by.
    fn at_their_moments(got: &[u64], want: &[u64]) -> bool {
        got.len() == want.len() && got.iter().zip(want).all(|(g, w)| g.abs_diff(*w) <= 2)
    }

    /// The times `samples` in `pieces` are placed at, a look at `at`.
    fn placed(
        timeline: &mut Timeline,
        measure: &mut Measure,
        samples: &[i16],
        pieces: &[Chunk],
        at: Heard,
    ) -> Vec<u64> {
        timeline.take(measure, samples, pieces, at);
        let mut times = Vec::new();
        while let Some(due) = timeline.next_due() {
            timeline.due(due).unwrap();
            times.push(due);
        }
        times
    }

    #[test]
    fn where_the_delay_is_not_said_a_transfer_is_one_whatever_its_pieces() {
        // 48 kHz, a buffer the player keeps 4800 frames ahead. A transfer
        // of 4096 frames that arrived at 5 s, the buffer full before it:
        // its hops are heard 100 ms and one, two, three, four hops later.
        let d = dir("transfer");
        let t = 5_000_000_000u64;
        let heard = |arrived: u64| -> Vec<u64> {
            (1..=4u64)
                .map(|h| arrived + (4_800 + h * 1024) * 1_000_000_000 / 48_000)
                .collect()
        };
        let samples = silence(S16, false, 0, 4096);
        let fill = silence(S16, false, 0, 8192);
        let at = |now: u64| Heard {
            now,
            word: None,
            lead: 4_800,
        };
        let piece = |time_ns: u64, frames: u32, position: u64| Chunk {
            time_ns,
            samples: frames * 2,
            position,
        };
        // In one piece; in two the thread sees at once; in three it sees
        // in two looks; and in pieces no hop divides.
        for (tag, looks) in [
            ("one", vec![vec![4096u32]]),
            ("two", vec![vec![1536, 2560]]),
            ("three", vec![vec![1000], vec![2000, 1096]]),
            ("odd", vec![vec![37, 1001], vec![3058]]),
        ] {
            let mut measure = measure_of(&d, S16, 48_000);
            let mut timeline = Timeline::new();
            // The buffer was filled long before.
            let filled = placed(
                &mut timeline,
                &mut measure,
                &fill,
                &[piece(1_000_000_000, 8192, 0)],
                at(1_000_050_000),
            );
            assert_eq!(filled.len(), 8);
            let mut got = Vec::new();
            let mut from = 0usize;
            for (i, look) in looks.iter().enumerate() {
                let mut position = 8192 + from as u64 / 2;
                let pieces: Vec<Chunk> = look
                    .iter()
                    .map(|n| {
                        let p = piece(t, *n, position);
                        position += *n as u64;
                        p
                    })
                    .collect();
                let n: usize = look.iter().map(|n| *n as usize * 2).sum();
                got.extend(placed(
                    &mut timeline,
                    &mut measure,
                    &samples[from..from + n],
                    &pieces,
                    at(t + 60_000 + i as u64 * 90_000),
                ));
                from += n;
            }
            assert!(
                at_their_moments(&got, &heard(t)),
                "a transfer in pieces, {tag}: {got:?}"
            );
            // The transfer after it, when the first has played and a
            // little more, is its own: heard from the lead after it came.
            let next = t + 86_000_000;
            let got = placed(
                &mut timeline,
                &mut measure,
                &samples,
                &[piece(next, 4096, 8192 + 4096)],
                at(next + 70_000),
            );
            assert!(
                at_their_moments(&got, &heard(next)),
                "the transfer after it, {tag}: {got:?}"
            );
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_word_is_taken_only_with_the_place_it_is_of() {
        // No transfer ended while the PCM said it: the word is of the count.
        assert_eq!(
            Word::said(48_000, 9_600, 48_000),
            Some(Word {
                delay: 9_600,
                at: 48_000
            })
        );
        // One did: the delay may count it or not, and is not taken.
        assert_eq!(Word::said(48_000, 9_600, 50_048), None);
        // The moments it says: the frame the delay reaches back to is
        // heard now, the last one counted the delay later, one not yet
        // counted later still, one long played as long ago, and none
        // before the clock began.
        let word = Word {
            delay: 9_600,
            at: 48_000,
        };
        let now = 9_000_000_000u64;
        assert_eq!(word.heard(38_400, now, 48_000), now);
        assert_eq!(word.heard(48_000, now, 48_000), now + 200_000_000);
        assert_eq!(word.heard(52_800, now, 48_000), now + 300_000_000);
        assert_eq!(word.heard(14_400, now, 48_000), now - 500_000_000);
        assert_eq!(word.heard(0, 1_000, 48_000), 0);
    }

    #[test]
    fn where_the_pcm_says_its_word_a_piece_is_placed_by_its_own_place() {
        // 48 kHz, a stream begun at the tap's frame 1,000,000: three
        // transfers of 2048 frames. At 9 s the PCM says 9600 frames stand
        // between the last one it counts and the sound. Whatever the
        // thread holds at its look, and whatever the PCM counts by then,
        // each of the six hops is heard at one moment: as many frames
        // after the look as stand before its last frame.
        let d = dir("told");
        let began = 1_000_000u64;
        let now = 9_000_000_000u64;
        let samples = silence(S16, false, 0, 3 * 2048);
        let pieces: Vec<Chunk> = (0..3u64)
            .map(|i| Chunk {
                time_ns: now - 900_000 + i * 310_000,
                samples: 2048 * 2,
                position: began + i * 2048,
            })
            .collect();
        // The PCM counts all three at 9 s, 9600 frames to the sound.
        let moment = |hop: u64| now + (hop * 1024 + 9_600 - 6_144) * 1_000_000_000 / 48_000;
        let want: Vec<u64> = (1..=6).map(moment).collect();
        // What the PCM says a millisecond later: 48 frames have played.
        let later = now + 1_000_000;
        let word = |counted: u64, played: u64| {
            Some(Word {
                delay: 9_600 - (6_144 - counted) - played,
                at: began + counted,
            })
        };
        type Look<'a> = (std::ops::Range<usize>, u64, Option<Word>);
        let looks: [(&str, Vec<Look>); 5] = [
            // Everything in one look, the word of all of it.
            ("whole", vec![(0..3, now, word(6_144, 0))]),
            // The first transfer alone while the PCM counts all three, as
            // when the thread waited its turn at the PCM and the player
            // wrote on; the rest at the next look.
            (
                "the rest still on its way",
                vec![(0..1, now, word(6_144, 0)), (1..3, later, word(6_144, 48))],
            ),
            // All three while the PCM counts two, as when the look fell
            // between the hand-over and the PCM's own count.
            ("not counted yet", vec![(0..3, now, word(4_096, 0))]),
            // One at a time, each look with what the PCM counted by then.
            (
                "one by one",
                vec![
                    (0..1, now, word(2_048, 0)),
                    (1..2, now, word(4_096, 0)),
                    (2..3, later, word(6_144, 48)),
                ],
            ),
            // The second look's word counts no more than the first's did.
            (
                "counted before it was seen",
                vec![(0..2, now, word(6_144, 0)), (2..3, later, word(6_144, 48))],
            ),
        ];
        for (tag, looks) in looks {
            let mut measure = measure_of(&d, S16, 48_000);
            let mut timeline = Timeline::new();
            timeline.start(began);
            let mut got = Vec::new();
            for (range, at, word) in looks {
                got.extend(placed(
                    &mut timeline,
                    &mut measure,
                    &samples[range.start * 4096..range.end * 4096],
                    &pieces[range],
                    Heard {
                        now: at,
                        word,
                        lead: 123_456,
                    },
                ));
            }
            assert!(at_their_moments(&got, &want), "{tag}: {got:?} for {want:?}");
        }
        // A piece from before the stream on hand began is of sound that
        // is gone: it is not measured, and the stream's own pieces stand
        // where they stand.
        let mut measure = measure_of(&d, S16, 48_000);
        let mut timeline = Timeline::new();
        timeline.start(began + 2_048);
        let got = placed(
            &mut timeline,
            &mut measure,
            &samples,
            &pieces,
            Heard {
                now,
                word: word(6_144, 0),
                lead: 0,
            },
        );
        assert!(at_their_moments(&got, &want[2..]), "after a start: {got:?}");
        // A piece that has played by the time the thread sees it is shown
        // at once, its hops in their order: 85 ms of sound whose last
        // frame played 50 ms before the look.
        let mut measure = measure_of(&d, S16, 48_000);
        let mut timeline = Timeline::new();
        timeline.start(began);
        timeline.take(
            &mut measure,
            &samples[..4096 * 2],
            &[Chunk {
                samples: 4096 * 2,
                ..pieces[0]
            }],
            Heard {
                now,
                word: Some(Word {
                    delay: 0,
                    at: began + 4_096 + 2_400,
                }),
                lead: 0,
            },
        );
        let mut frames = Vec::new();
        while let Some(frame) = timeline.due(now) {
            frames.push(frame.frames);
        }
        assert_eq!(frames, [1024, 2048, 3072, 4096]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_new_stream_starts_from_nothing() {
        let d = dir("start");
        let mut measure = measure_of(&d, S16, 48_000);
        let mut timeline = Timeline::new();
        let samples = silence(S16, false, 0, 4096);
        let piece = |time_ns: u64, position: u64| Chunk {
            time_ns,
            samples: 4096 * 2,
            position,
        };
        // A stream whose hops wait far ahead, two seconds of buffer.
        let now = 3_000_000_000u64;
        timeline.take(
            &mut measure,
            &samples,
            &[piece(now, 0)],
            Heard {
                now,
                word: Some(Word {
                    delay: 96_000,
                    at: 4_096,
                }),
                lead: 0,
            },
        );
        assert_eq!(timeline.held().len(), 4);
        assert!(timeline.next_due().unwrap() > now + 1_900_000_000);
        // The player seeks, or stops it and starts another: none of the
        // old sound's hops is shown, and the new one's first hops go at
        // their sound, not after the old one's.
        timeline.start(4_096);
        measure.reset();
        assert!(timeline.held().is_empty());
        assert_eq!(timeline.next_due(), None);
        // The old sound's last piece is still on its way when the new
        // stream's first comes: the thread sees both at one look, and
        // only the new stream's is measured.
        let now = 3_100_000_000u64;
        let both = [&samples[..], &samples[..]].concat();
        let got = placed(
            &mut timeline,
            &mut measure,
            &both,
            &[piece(now - 40_000_000, 0), piece(now, 4_096)],
            Heard {
                now,
                word: None,
                lead: 9_600,
            },
        );
        // The buffer is empty at a stream's start: heard as it is written.
        assert_eq!(got[0], now + 1024 * 1_000_000_000 / 48_000);
        assert_eq!(got.len(), 4);
        // And again, the new stream's first piece marked with the very
        // moment of the old one's last: it is no more of that transfer.
        timeline.start(8_192);
        measure.reset();
        let got = placed(
            &mut timeline,
            &mut measure,
            &samples,
            &[piece(now, 8_192)],
            Heard {
                now: now + 50_000,
                word: None,
                lead: 9_600,
            },
        );
        assert_eq!(got[0], now + 1024 * 1_000_000_000 / 48_000);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn hops_that_wait_while_the_theme_asks_for_another_bank_are_shown_by_their_levels() {
        let d = dir("rebank");
        let mut measure = measure_of(&d, S16, 48_000);
        let mut timeline = Timeline::new();
        // Two hops wait their time, measured to the bank in force: every
        // bin and every held bin of theirs stands high.
        let old_bins = measure.empty().spectrum[0].len();
        let mut waiting = measure.empty().clone();
        waiting.peak = [0.5, 0.25];
        waiting.rms = [0.3, 0.1];
        for bins in waiting.spectrum.iter_mut().chain(waiting.hold.iter_mut()) {
            bins.fill(0.7);
        }
        let now = 2_000_000_000u64;
        for n in 1..=2u64 {
            waiting.frames = n * 1024;
            timeline.held.hold(now + n * 10_000_000, waiting.clone());
        }
        // The theme on show changes: a bank of half as many bins on
        // another scale.
        let asked = crate::demand::Demand::new(old_bins / 2, 2, bank::Scale::Mel);
        crate::demand::write(&crate::demand::path(&d), &asked).unwrap();
        // The next look measures to it, into a ring of its own.
        let samples = silence(S16, false, 0, 2048);
        timeline.take(
            &mut measure,
            &samples,
            &[Chunk {
                time_ns: now,
                samples: 2048 * 2,
                position: 0,
            }],
            Heard {
                now,
                word: Some(Word {
                    delay: 4_800,
                    at: 2_048,
                }),
                lead: 0,
            },
        );
        assert_eq!(measure.demand().bins, old_bins / 2);
        let empty = measure.empty().clone();
        assert_eq!(empty.spectrum[0].len(), old_bins / 2);
        assert_eq!(empty.scale, bank::Scale::Mel);
        let mut shown = Vec::new();
        while let Some(due) = timeline.next_due() {
            shown.push(timeline.due(due).unwrap());
        }
        assert_eq!(shown.len(), 4);
        // The two that waited: their levels and their counts as they
        // were, and the new bank's bins with nothing in them.
        for (n, hop) in shown[..2].iter().enumerate() {
            assert_eq!(hop.frames, (n as u64 + 1) * 1024);
            assert_eq!((hop.peak, hop.rms), ([0.5, 0.25], [0.3, 0.1]));
            assert_eq!(hop.spectrum, empty.spectrum, "hop {n}");
            assert_eq!(hop.hold, empty.hold, "hop {n}");
            assert_eq!((hop.scale, hop.window), (empty.scale, empty.window));
        }
        // The two measured since are the new bank's own.
        for hop in &shown[2..] {
            assert_eq!(hop.spectrum[0].len(), old_bins / 2);
            assert_eq!((hop.scale, hop.window), (empty.scale, empty.window));
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
