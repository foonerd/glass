'use strict';

const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { readRings, measuring } = require('../rings');

// The clock the rings here are aged against, given to readRings: a
// thousand seconds after a machine's start. No stamp is made from the
// machine's own monotonic clock: that one counts from the machine's start,
// so "written 245 seconds ago" on a machine up for four minutes is a moment
// before its start, which a ring's unsigned stamp cannot hold.
const NOW = 1000n * 1000000000n;

// A measurement ring's header as the tap writes it (crates/tap/src/ring.rs),
// under the magic from before the evotap rename when `old` says so.
function measurementRing(rate, channels, pid, writtenNs, old) {
  const h = Buffer.alloc(256);
  h.write(old ? 'GLASSTAP' : 'EVOMETER', 0, 'latin1');
  h.writeUInt32LE(2, 8);
  h.writeUInt32LE(256, 12);
  h.writeUInt32LE(rate, 16);
  h.writeUInt32LE(channels, 20);
  h.writeUInt32LE(pid, 40);
  h.writeBigUInt64LE(7n, 48);
  h.writeBigUInt64LE(writtenNs, 56);
  return h;
}

// An audio ring's header (crates/tap/src/audio.rs).
function audioRing(rate, channels, format, frameBytes, pid, head, writtenNs, dropped) {
  const h = Buffer.alloc(256);
  h.write('EVOAUDIO', 0, 'latin1');
  h.writeUInt32LE(1, 8);
  h.writeUInt32LE(256, 12);
  h.writeUInt32LE(rate, 16);
  h.writeUInt32LE(channels, 20);
  h.writeUInt32LE(format, 24);
  h.writeUInt32LE(frameBytes, 28);
  h.writeBigUInt64LE(1n << 20n, 32);
  h.writeUInt32LE(pid, 40);
  h.writeUInt32LE(format >= 48 ? 1 : 0, 44);
  h.writeBigUInt64LE(head, 48);
  h.writeBigUInt64LE(writtenNs, 56);
  h.writeBigUInt64LE(dropped, 64);
  h.writeUInt32LE(2, 80);
  return h;
}

test('the sheet reads the measurement rings and the audio rings alike, the audio ring with its format, head and drops', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'glass-rings-'));
  fs.writeFileSync(path.join(dir, 'evometer.glass.4242.0'), measurementRing(48000, 2, 4242, NOW - 100000000n));
  fs.writeFileSync(path.join(dir, 'glasstap.glass.4100.0'), measurementRing(44100, 2, 4100, NOW - 200000000n, true));
  fs.writeFileSync(path.join(dir, 'evoaudio.pub.4242.1'), audioRing(96000, 2, 10, 8, 4242, 123456n, NOW - 50000000n, 0n));
  fs.writeFileSync(path.join(dir, 'evoaudio.dsd.4243.0'), audioRing(88200, 2, 50, 8, 4243, 99n, NOW - 9000000000n, 64n));
  fs.writeFileSync(path.join(dir, 'evotap.demand'), '{}');
  fs.writeFileSync(path.join(dir, 'glasstap.demand'), '{}');
  fs.writeFileSync(path.join(dir, 'other.file'), 'x');
  const rings = await readRings(dir, NOW);
  assert.deepStrictEqual(rings.map((r) => r.name), ['evoaudio.pub.4242.1', 'evometer.glass.4242.0', 'glasstap.glass.4100.0', 'evoaudio.dsd.4243.0'], 'the most recently written first, a ring under the old name read too, the demand files and strangers left out');
  assert.strictEqual(rings[2].tag, 'glass', 'the tag behind the old prefix');
  assert.strictEqual(rings[2].rate, 44100);
  const audio = rings[0];
  assert.strictEqual(audio.audio, true);
  assert.strictEqual(audio.tag, 'pub');
  assert.strictEqual(audio.format, 'S32_LE');
  assert.strictEqual(audio.frameBytes, 8);
  assert.strictEqual(audio.capacity, 1 << 20);
  assert.strictEqual(audio.seq, 123456, 'the head stands where the sequence does');
  assert.strictEqual(audio.rate, 96000);
  assert.strictEqual(audio.live, true);
  assert.strictEqual(audio.healed, 2, 'the audio ring says how often its writer made it again');
  const meter = rings[1];
  assert.strictEqual(meter.audio, false);
  assert.strictEqual(meter.format, undefined);
  assert.strictEqual(meter.seq, 7);
  assert.strictEqual(meter.healed, 0, 'a measurement ring never made again');
  const dsd = rings[3];
  assert.strictEqual(dsd.format, 'DSD_U32_LE');
  assert.strictEqual(dsd.dropped, 64);
  assert.strictEqual(dsd.live, false, 'written nine seconds ago');
  assert.ok(dsd.writtenAgoMs >= 8900);
  assert.deepStrictEqual(await readRings(path.join(dir, 'missing')), []);
  fs.rmSync(dir, { recursive: true, force: true });
});

test('the rings say whether what plays is measured, and why not', async () => {
  // A player as a forum report had it: DSD128 in 32-bit words, the tap's
  // audio ring written a moment ago, its measurement ring quiet for 245 s.
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'glass-rings-'));
  fs.writeFileSync(path.join(dir, 'evoaudio.glass.73997.2'), audioRing(176400, 2, 52, 8, 73997, 1n << 30n, NOW - 20000000n, 0n));
  fs.writeFileSync(path.join(dir, 'evometer.glass.73997.2'), measurementRing(176400, 2, 73997, NOW - 245000000000n));
  assert.deepStrictEqual(measuring(await readRings(dir, NOW)), { state: 'stopped', format: 'DSD_U32_BE' },
    'the sound passes the tap and its measuring stands still: an audio ring written is no measuring');
  // The same tap measuring: its measurement ring written a moment ago.
  fs.writeFileSync(path.join(dir, 'evometer.glass.73997.2'), measurementRing(176400, 2, 73997, NOW - 30000000n));
  assert.deepStrictEqual(measuring(await readRings(dir, NOW)), { state: 'measured', format: null });
  // A ring under the name from before the rename is a measurement ring.
  fs.rmSync(path.join(dir, 'evometer.glass.73997.2'));
  fs.writeFileSync(path.join(dir, 'glasstap.glass.73997.2'), measurementRing(176400, 2, 73997, NOW - 30000000n, true));
  assert.strictEqual(measuring(await readRings(dir, NOW)).state, 'measured');
  fs.writeFileSync(path.join(dir, 'glasstap.glass.73997.2'), measurementRing(176400, 2, 73997, NOW - 9000000000n, true));
  assert.strictEqual(measuring(await readRings(dir, NOW)).state, 'stopped');
  // A tap that passes a format it does not measure makes no measurement
  // ring: 64-bit float here. Another process's quiet ring is not its own.
  fs.rmSync(path.join(dir, 'glasstap.glass.73997.2'));
  fs.writeFileSync(path.join(dir, 'evoaudio.glass.73997.2'), audioRing(96000, 2, 16, 16, 73997, 5n, NOW - 20000000n, 0n));
  assert.deepStrictEqual(measuring(await readRings(dir, NOW)), { state: 'format', format: 'FLOAT64_LE' });
  fs.writeFileSync(path.join(dir, 'evometer.glass.500.0'), measurementRing(44100, 2, 500, NOW - 60000000000n));
  assert.deepStrictEqual(measuring(await readRings(dir, NOW)), { state: 'format', format: 'FLOAT64_LE' });
  fs.writeFileSync(path.join(dir, 'evometer.other.73997.0'), measurementRing(44100, 2, 73997, NOW - 60000000000n));
  assert.strictEqual(measuring(await readRings(dir, NOW)).state, 'format', 'a ring of another tag is another tap');
  // No tap's ring written: what plays reaches the card below the tap.
  fs.writeFileSync(path.join(dir, 'evoaudio.glass.73997.2'), audioRing(96000, 2, 10, 8, 73997, 5n, NOW - 9000000000n, 0n));
  assert.deepStrictEqual(measuring(await readRings(dir, NOW)), { state: 'below', format: null });
  assert.deepStrictEqual(measuring([]), { state: 'below', format: null });
  assert.deepStrictEqual(measuring(undefined), { state: 'below', format: null });
  // No ring written and the sound path says why: a switch of Volumio's own
  // outputs sends the sound away above the tap. Named with the switch's
  // target; a path that leads to the tap, or that is not known, changes
  // nothing.
  const away = { route: 'away', switch: { pcm: 'volumioMultiRoomServer', target: 'volumioMultiRoom' }, steps: [] };
  assert.deepStrictEqual(measuring(await readRings(dir, NOW), away), { state: 'elsewhere', format: null, to: 'volumioMultiRoom' });
  assert.deepStrictEqual(measuring([], away), { state: 'elsewhere', format: null, to: 'volumioMultiRoom' });
  assert.strictEqual(measuring([], { route: 'tap', switch: { pcm: 'volumioMultiRoomServer', target: 'volumioLocalPlayback' }, steps: [] }).state, 'below');
  assert.strictEqual(measuring([], { route: 'unknown', switch: { pcm: 'volumioMultiRoomServer', target: null }, steps: [] }).state, 'below');
  assert.strictEqual(measuring([], { route: 'away', switch: null, steps: [] }).state, 'below');
  // A ring that is written is the tap's own word, whatever the path says:
  // a player that plays in its own multiroom group is measured.
  fs.writeFileSync(path.join(dir, 'evometer.glass.73997.0'), measurementRing(44100, 2, 73997, NOW - 20000000n));
  assert.strictEqual(measuring(await readRings(dir, NOW), away).state, 'measured');
  fs.rmSync(dir, { recursive: true, force: true });
});

test('with no clock given a ring is aged against the machine\'s own, however long the machine has been up', async () => {
  // Two stamps that hold on any machine: a nanosecond after its start, and
  // a moment no machine has reached.
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'glass-rings-'));
  fs.writeFileSync(path.join(dir, 'evometer.glass.1.0'), measurementRing(48000, 2, 1, 1n));
  fs.writeFileSync(path.join(dir, 'evometer.glass.2.0'), measurementRing(48000, 2, 2, 1n << 62n));
  const rings = await readRings(dir);
  assert.deepStrictEqual(rings.map((r) => r.name), ['evometer.glass.2.0', 'evometer.glass.1.0']);
  assert.strictEqual(rings[0].writtenAgoMs, 0, 'a stamp ahead of the reading counts as now');
  assert.strictEqual(rings[0].live, true);
  assert.ok(rings[1].writtenAgoMs > 0, 'written at the machine\'s start: as long ago as the machine has been up');
  fs.rmSync(dir, { recursive: true, force: true });
});
