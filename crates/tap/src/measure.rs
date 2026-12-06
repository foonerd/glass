//! What the tap measures from a stream once its shape is known: linear
//! audio through the analyser, one-bit audio by density, every hop
//! published into a ring of the stream's own. Fed with the stream as the
//! relay carries it, piece by piece, every piece from a frame's start:
//! linear audio and DoP as one sample on the 16-bit scale per channel per
//! frame; native DSD as the bytes of each frame, every byte of the first
//! channel's word, then every byte of the next. A piece the relay had to
//! cut short may end inside a frame; that frame is not measured.
//!
//! A hop is a hop's worth of frames whatever the pieces are: what a piece
//! leaves short of a hop is carried into the next piece, for one-bit
//! audio as for linear, so a stream gives the same hops however the
//! player cuts its writes.

use std::path::{Path, PathBuf};

use bank::Demand;

use crate::analysis::Analyser;
use crate::demand::Watch;
use crate::ring::{now_ns, Frame, Writer, MAX_CHANNELS};
use crate::sample::Layout;
use crate::{dop, dsd};

/// The shape of a stream, from the player's hw_params.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub rate: u32,
    pub channels: u32,
    pub layout: Layout,
}

/// How the measurements are made and where they go. What the bank looks
/// like is the demand's, read from its file beside the rings.
#[derive(Clone, Debug)]
pub struct Settings {
    /// The tag in the ring's file name.
    pub ring: String,
    /// Frames between measurements; zero means the bank's own hop.
    pub hop: usize,
    /// Hops the ring keeps.
    pub slots: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            ring: "evotap".to_string(),
            hop: 0,
            slots: 64,
        }
    }
}

pub struct Measure {
    settings: Settings,
    dir: PathBuf,
    shape: Option<Shape>,
    /// The demand in force and its file, looked at as the stream plays.
    demand: Demand,
    watch: Watch,
    analyser: Option<Analyser>,
    writer: Option<Writer>,
    /// The frame published for one-bit audio: a level, no spectrum.
    quiet: Frame,
    /// Bytes per density group for one-bit audio, frames for DoP.
    group: usize,
    frames: u64,
    chans: [Vec<i16>; MAX_CHANNELS],
    /// One-bit audio on its way to a hop: each channel's bytes since the
    /// last hop, less than a hop's worth, carried from piece to piece.
    bits: [Vec<u8>; MAX_CHANNELS],
    /// Whether the linear stream on hand carries DoP, as its last piece
    /// long enough to tell said.
    dop: bool,
}

impl Measure {
    /// Rings go under `dir`.
    pub fn new(dir: impl Into<PathBuf>, settings: Settings) -> Self {
        let dir: PathBuf = dir.into();
        let watch = Watch::new(&dir);
        Self {
            settings,
            demand: watch.current(),
            watch,
            dir,
            shape: None,
            analyser: None,
            writer: None,
            quiet: Frame {
                one_bit: true,
                ..Frame::default()
            },
            group: 0,
            frames: 0,
            chans: [Vec::new(), Vec::new()],
            bits: [Vec::new(), Vec::new()],
            dop: false,
        }
    }

    pub fn shape(&self) -> Option<Shape> {
        self.shape
    }

    /// The demand the bank is measured to.
    pub fn demand(&self) -> Demand {
        self.demand
    }

    /// A hop of the stream's bank whose bins hold nothing: what the bank's
    /// bins, scale and window are.
    pub fn empty(&self) -> &Frame {
        &self.quiet
    }

    /// The ring's file while a stream has one.
    pub fn ring_path(&self) -> Option<&Path> {
        self.writer.as_ref().map(|w| w.path())
    }

    /// A stream of this shape starts, or none: the old ring goes, a new one
    /// is made. Returns what went wrong making the ring, if anything; the
    /// measuring goes on without it.
    pub fn set_shape(&mut self, shape: Option<Shape>) -> Result<(), String> {
        self.shape = shape;
        self.analyser = None;
        self.writer = None;
        self.frames = 0;
        self.dop = false;
        for b in self.bits.iter_mut() {
            b.clear();
        }
        let Some(s) = shape else {
            return Ok(());
        };
        let analyser = Analyser::new(s.rate, s.channels, self.demand, self.settings.hop);
        self.quiet = Frame {
            spectrum: [vec![0.0; analyser.bins()], vec![0.0; analyser.bins()]],
            hold: [vec![0.0; analyser.bins()], vec![0.0; analyser.bins()]],
            scale: analyser.demand().scale,
            window: analyser.fft_size() as u32,
            one_bit: true,
            ..Frame::default()
        };
        self.group = if s.layout.is_dsd() {
            dsd::group_bytes(s.rate as u64 * s.layout.bytes() as u64 * 8)
        } else {
            dop::group_frames(s.rate)
        };
        // Room for a hop of one-bit audio, so none is made while it plays.
        let block = analyser.hop().max(1) * s.layout.bytes().max(1);
        for b in self.bits.iter_mut() {
            b.reserve(block);
        }
        let made = Writer::create(
            &self.dir,
            &self.settings.ring,
            s.rate,
            s.channels,
            analyser.demand(),
            analyser.hop() as u32,
            self.settings.slots,
        );
        self.analyser = Some(analyser);
        match made {
            Ok(w) => {
                self.writer = Some(w);
                Ok(())
            }
            Err(e) => Err(format!("no ring: {e}")),
        }
    }

    /// Forget the stream so far; the next hop starts from silence.
    pub fn reset(&mut self) {
        if let Some(a) = self.analyser.as_mut() {
            a.reset();
        }
        for b in self.bits.iter_mut() {
            b.clear();
        }
    }

    /// Frames between measurements for the stream on hand.
    pub fn hop(&self) -> usize {
        self.analyser.as_ref().map(|a| a.hop()).unwrap_or(bank::HOP)
    }

    /// Look at the demand file: a new demand measures the stream anew,
    /// into a new ring of the new shape.
    pub fn follow_demand(&mut self) -> bool {
        let Some(demand) = self.watch.changed(now_ns()) else {
            return false;
        };
        self.demand = demand;
        let _ = self.set_shape(self.shape);
        true
    }

    /// Measure one piece of the stream, from a frame's start and laid out
    /// as the stream's shape says, and hand `sink` every hop it completes,
    /// with how many of this piece's frames had gone in when the hop
    /// completed, so the caller can place the hop in time. Frames are
    /// words for one-bit audio. What the piece leaves short of a hop waits
    /// for the next piece; what it leaves short of a frame is not measured.
    pub fn take(&mut self, samples: &[i16], sink: &mut dyn FnMut(&Frame, usize)) {
        self.follow_demand();
        let (Some(shape), Some(hop)) = (self.shape, self.analyser.as_ref().map(|a| a.hop())) else {
            return;
        };
        let channels = (shape.channels as usize).max(1);
        if shape.layout.is_dsd() {
            // One-bit audio has no spectrum to show; the level stands in.
            self.by_density(samples, channels, shape.layout.bytes().max(1), hop, sink);
            return;
        }
        let n = samples.len() / channels;
        if n == 0 {
            return;
        }
        let used = channels.min(MAX_CHANNELS);
        for (ch, out) in self.chans.iter_mut().enumerate().take(used) {
            out.clear();
            out.extend(samples.iter().skip(ch).step_by(channels).take(n));
        }
        // DoP is told from its markers by a piece long enough to carry
        // them; a shorter piece is what the stream was.
        if n >= dop::TELLS {
            let dop = dop::is_stream(&self.chans[0]);
            if self.dop && !dop {
                for b in self.bits.iter_mut() {
                    b.clear();
                }
            }
            self.dop = dop;
        }
        if self.dop {
            // The DSD byte of a DoP frame is the low byte of its sample.
            self.by_density(&samples[..n * channels], channels, 1, hop, sink);
            return;
        }
        let Some(analyser) = self.analyser.as_mut() else {
            return;
        };
        let slices: [&[i16]; MAX_CHANNELS] = [&self.chans[0], &self.chans[1]];
        analyser.feed(&slices[..used], n, sink);
        self.frames += n as u64;
    }

    /// One-bit audio by density: every frame holds `width` bytes of each
    /// of `channels` channels, a channel's bytes together; a hop is `hop`
    /// frames, each channel from its own bytes, carried across pieces.
    fn by_density(
        &mut self,
        samples: &[i16],
        channels: usize,
        width: usize,
        hop: usize,
        sink: &mut dyn FnMut(&Frame, usize),
    ) {
        let stride = channels * width;
        let used = channels.min(MAX_CHANNELS);
        let block = hop.max(1) * width;
        let group = self.group;
        for (f, frame) in samples.chunks_exact(stride).enumerate() {
            for (ch, bits) in self.bits.iter_mut().enumerate().take(used) {
                bits.extend(frame[ch * width..(ch + 1) * width].iter().map(|v| *v as u8));
            }
            if self.bits[0].len() < block {
                continue;
            }
            let level = |bits: &[u8]| dsd::level(bits.iter().copied(), group) as f32 / 32767.0;
            let left = level(&self.bits[0]);
            let right = if used > 1 { level(&self.bits[1]) } else { left };
            for b in self.bits.iter_mut() {
                b.clear();
            }
            self.frames += hop.max(1) as u64;
            self.quiet.frames = self.frames;
            self.quiet.peak = [left, right];
            self.quiet.rms = [left, right];
            sink(&self.quiet, f + 1);
        }
    }

    /// Put a frame into the stream's ring, if it has one.
    pub fn publish(&mut self, frame: &Frame) {
        if let Some(w) = self.writer.as_mut() {
            w.publish(frame);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ring::Reader;
    use std::time::Duration;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("glass-measure-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn settings() -> Settings {
        Settings {
            ring: "test".into(),
            hop: 128,
            slots: 8,
        }
    }

    #[test]
    fn linear_audio_is_analysed_into_the_stream_s_ring() {
        let d = dir("linear");
        let mut m = Measure::new(&d, settings());
        assert!(m.ring_path().is_none());
        let shape = Shape {
            rate: 48_000,
            channels: 2,
            layout: Layout::from_alsa(2).unwrap(),
        };
        m.set_shape(Some(shape)).unwrap();
        let path = m.ring_path().unwrap().to_path_buf();
        assert!(path.exists());
        // A half-scale left channel and a quiet right one, interleaved.
        let mut samples = Vec::new();
        for i in 0..1024 {
            let s = (0.5
                * (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / 48_000.0).sin()
                * 32767.0) as i16;
            samples.push(s);
            samples.push(0);
        }
        let mut got: Vec<(Frame, usize)> = Vec::new();
        m.take(&samples, &mut |f, n| got.push((f.clone(), n)));
        for (f, _) in &got {
            m.publish(f);
        }
        let reader = Reader::open(&path).unwrap();
        assert_eq!(
            got.iter().map(|g| g.1).collect::<Vec<_>>(),
            (1..=8).map(|k| k * 128).collect::<Vec<_>>(),
            "each hop says how many frames had gone in"
        );
        let frame = reader.latest().expect("a frame after eight hops");
        assert!(
            (frame.peak[0] - 0.5).abs() < 0.02,
            "left peak {}",
            frame.peak[0]
        );
        assert_eq!(frame.peak[1], 0.0);
        assert_eq!(frame.frames, 1024);
        assert_eq!(reader.info().rate, 48_000);
        // A new shape makes a new ring and the old file goes.
        m.set_shape(Some(Shape {
            rate: 44_100,
            ..shape
        }))
        .unwrap();
        assert!(!path.exists());
        assert_ne!(m.ring_path().unwrap(), path);
        m.set_shape(None).unwrap();
        assert!(m.ring_path().is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Native DSD as the plugin hands it over: every frame the bytes of
    /// the left channel's word, then the bytes of the right one's.
    fn dsd_words(frames: usize, width: usize, left: u8, right: u8) -> Vec<i16> {
        let mut samples = Vec::with_capacity(frames * width * 2);
        for _ in 0..frames {
            samples.extend(std::iter::repeat_n(left as i16, width));
            samples.extend(std::iter::repeat_n(right as i16, width));
        }
        samples
    }

    /// DoP as the plugin hands it over: the top sixteen bits of each
    /// frame's two samples, the marker above a DSD byte.
    fn dop_frames(from: usize, frames: usize, left: u8, right: u8) -> Vec<i16> {
        let mut samples = Vec::with_capacity(frames * 2);
        for i in from..from + frames {
            let marker: u16 = if i % 2 == 0 { 0x05 } else { 0xFA };
            samples.push(((marker << 8) | left as u16) as i16);
            samples.push(((marker << 8) | right as u16) as i16);
        }
        samples
    }

    fn hops(m: &mut Measure, samples: &[i16]) -> Vec<(Frame, usize)> {
        let mut got: Vec<(Frame, usize)> = Vec::new();
        m.take(samples, &mut |f, n| got.push((f.clone(), n)));
        got
    }

    #[test]
    fn one_bit_audio_is_measured_by_density_and_dop_is_told_apart() {
        let d = dir("dsd");
        let mut m = Measure::new(&d, settings());
        // Native DSD64 in 32-bit words, as a DSD DAC takes it.
        let dsd = Shape {
            rate: 88_200,
            channels: 2,
            layout: Layout::from_alsa(52).unwrap(),
        };
        m.set_shape(Some(dsd)).unwrap();
        let path = m.ring_path().unwrap().to_path_buf();
        // Half density on the left, all ones on the right: quiet and
        // beyond full. Four hops of 128 words.
        let got = hops(&mut m, &dsd_words(4 * 128, 4, 0x55, 0xFF));
        assert_eq!(
            got.iter().map(|g| g.1).collect::<Vec<_>>(),
            [128, 256, 384, 512],
            "a hop per 128 words, and how many words had gone in"
        );
        for (f, _) in &got {
            m.publish(f);
        }
        let reader = Reader::open(&path).unwrap();
        let frame = reader.latest().expect("a density frame");
        assert_eq!(frame.peak[0], 0.0, "the left needle is the left channel's");
        assert_eq!(
            frame.peak[1], 1.0,
            "the right needle is the right channel's"
        );
        assert!(frame.one_bit, "a density frame says what it is");
        assert!(
            frame.spectrum[0].iter().all(|v| *v == 0.0),
            "no spectrum for one-bit audio"
        );
        assert_eq!(frame.frames, 512, "frames are words");
        // The other way round, in 16-bit words and in bytes: each needle
        // its own channel in every word size.
        for (format, width) in [(51, 2usize), (48, 1)] {
            m.set_shape(Some(Shape {
                layout: Layout::from_alsa(format).unwrap(),
                ..dsd
            }))
            .unwrap();
            let got = hops(&mut m, &dsd_words(128, width, 0xFF, 0x55));
            assert_eq!(got.len(), 1);
            assert_eq!(got[0].0.peak, [1.0, 0.0], "words of {width} bytes");
        }
        // DoP inside 24-bit frames: markers in the high byte, DSD bits below.
        let dop = Shape {
            rate: 176_400,
            channels: 2,
            layout: Layout::from_alsa(32).unwrap(),
        };
        m.set_shape(Some(dop)).unwrap();
        let path = m.ring_path().unwrap().to_path_buf();
        let got = hops(&mut m, &dop_frames(0, 2048, 0xFF, 0x55));
        assert_eq!(got.len(), 16);
        for (f, _) in &got {
            m.publish(f);
        }
        std::thread::sleep(Duration::from_millis(5));
        let frame = Reader::open(&path).unwrap().latest().expect("a DoP frame");
        assert_eq!(frame.peak[0], 1.0, "all ones is beyond full scale");
        assert_eq!(frame.peak[1], 0.0, "half density is silence");
        assert!(frame.one_bit);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn one_bit_audio_gives_the_same_hops_however_the_player_cuts_its_writes() {
        let d = dir("cuts");
        let mut m = Measure::new(&d, settings());
        let dsd = Shape {
            rate: 176_400,
            channels: 2,
            layout: Layout::from_alsa(52).unwrap(),
        };
        // 10000 words of a stream whose level changes from hop to hop.
        let mut stream = Vec::new();
        for hop in 0..79usize {
            let left = [0x55u8, 0x77, 0xFF, 0x5F][hop % 4];
            let right = [0xFFu8, 0x55, 0x57, 0x77][hop % 4];
            stream.extend(dsd_words(128, 4, left, right));
        }
        stream.truncate(10_000 * 8);
        m.set_shape(Some(dsd)).unwrap();
        let whole: Vec<Frame> = hops(&mut m, &stream).into_iter().map(|g| g.0).collect();
        assert_eq!(whole.len(), 10_000 / 128, "78 hops and 16 words over");
        assert_eq!(whole.last().unwrap().frames, 78 * 128);
        // The same stream in writes of every kind: none makes a hop more,
        // a hop less or a hop of another level, and each hop says where
        // in its write it completed.
        for write in [1usize, 37, 100, 127, 128, 129, 1000, 2205, 9999] {
            m.set_shape(Some(dsd)).unwrap();
            let mut cut: Vec<Frame> = Vec::new();
            let mut words = 0usize;
            for piece in stream.chunks(write * 8) {
                for (f, n) in hops(&mut m, piece) {
                    assert_eq!(
                        (words + n) % 128,
                        0,
                        "writes of {write}: a hop ends on its 128th word"
                    );
                    cut.push(f);
                }
                words += piece.len() / 8;
            }
            assert_eq!(cut, whole, "writes of {write} words");
        }
        // After a reset what was carried is forgotten: the next hop is
        // the next 128 words, not the rest of the old ones.
        m.set_shape(Some(dsd)).unwrap();
        assert!(hops(&mut m, &dsd_words(100, 4, 0xFF, 0xFF)).is_empty());
        m.reset();
        assert!(hops(&mut m, &dsd_words(127, 4, 0x55, 0x55)).is_empty());
        let got = hops(&mut m, &dsd_words(1, 4, 0x55, 0x55));
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].0.peak, [0.0, 0.0], "none of the old stream's ones");
        // DoP is cut the same way.
        let dop = Shape {
            rate: 176_400,
            channels: 2,
            layout: Layout::from_alsa(32).unwrap(),
        };
        for write in [8usize, 100, 128, 1000] {
            m.set_shape(Some(dop)).unwrap();
            let mut count = 0;
            let mut at = 0usize;
            while at < 5_000 {
                let n = write.min(5_000 - at);
                count += hops(&mut m, &dop_frames(at, n, 0xFF, 0x55)).len();
                at += n;
            }
            assert_eq!(count, 5_000 / 128, "DoP in writes of {write} frames");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_write_too_short_to_tell_is_what_the_stream_was() {
        let d = dir("short");
        let mut m = Measure::new(&d, settings());
        let shape = Shape {
            rate: 176_400,
            channels: 2,
            layout: Layout::from_alsa(32).unwrap(),
        };
        m.set_shape(Some(shape)).unwrap();
        // DoP in writes of 100 frames with one of three frames between
        // each: every hop is a density hop, none the full-scale noise the
        // markers would read as linear audio.
        let mut at = 0usize;
        let mut got = Vec::new();
        for _ in 0..40 {
            got.extend(hops(&mut m, &dop_frames(at, 100, 0x55, 0x55)));
            at += 100;
            got.extend(hops(&mut m, &dop_frames(at, 3, 0x55, 0x55)));
            at += 3;
        }
        assert_eq!(got.len(), 40 * 103 / 128);
        for (f, _) in &got {
            assert!(f.one_bit, "a density hop");
            assert_eq!(f.peak, [0.0, 0.0], "silence in DoP reads as silence");
        }
        // Linear audio after DoP in the same stream is linear again, from
        // its first write long enough to tell.
        let tone: Vec<i16> = (0..1024)
            .flat_map(|i| {
                let s = (0.5
                    * (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / 176_400.0).sin()
                    * 32767.0) as i16;
                [s, s]
            })
            .collect();
        let got = hops(&mut m, &tone);
        assert_eq!(got.len(), 8);
        assert!(!got[7].0.one_bit);
        assert!(
            (got[7].0.peak[0] - 0.5).abs() < 0.02,
            "peak {}",
            got[7].0.peak[0]
        );
        // And a short write of it stays linear.
        assert!(hops(&mut m, &tone[..6]).is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_piece_cut_short_inside_a_frame_does_not_move_the_channels() {
        let d = dir("cut");
        let mut m = Measure::new(&d, settings());
        // Native DSD in 32-bit words: half density left, all ones right.
        m.set_shape(Some(Shape {
            rate: 176_400,
            channels: 2,
            layout: Layout::from_alsa(52).unwrap(),
        }))
        .unwrap();
        let whole = dsd_words(128, 4, 0x55, 0xFF);
        // Sixty words and three bytes of the next: the relay had no room
        // for more. The pieces after it start with a frame, as every piece.
        assert!(hops(&mut m, &whole[..60 * 8 + 3]).is_empty());
        let got = hops(&mut m, &whole);
        assert_eq!(
            got.len(),
            1,
            "sixty words carried, sixty-eight more make the hop"
        );
        assert_eq!(got[0].1, 68);
        assert_eq!(got[0].0.peak, [0.0, 1.0], "each needle its own channel");
        let got = hops(&mut m, &whole);
        assert_eq!(got[0].0.peak, [0.0, 1.0]);
        // Linear audio the same: a tone left, silence right, a piece that
        // ends with half a frame.
        m.set_shape(Some(Shape {
            rate: 48_000,
            channels: 2,
            layout: Layout::from_alsa(2).unwrap(),
        }))
        .unwrap();
        let tone: Vec<i16> = (0..1024)
            .flat_map(|i| {
                let s = (0.5
                    * (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / 48_000.0).sin()
                    * 32767.0) as i16;
                [s, 0]
            })
            .collect();
        hops(&mut m, &tone[..201]);
        let got = hops(&mut m, &tone);
        let last = &got.last().unwrap().0;
        assert!(last.peak[0] > 0.4, "left {}", last.peak[0]);
        assert_eq!(last.peak[1], 0.0, "the right channel took none of the left");
        let _ = std::fs::remove_dir_all(&d);
    }
}
