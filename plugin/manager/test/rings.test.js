'use strict';

const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { readRings, measuring } = require('../rings');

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
  const now = process.hrtime.bigint();
  fs.writeFileSync(path.join(dir, 'evometer.glass.4242.0'), measurementRing(48000, 2, 4242, now - 100000000n));
  fs.writeFileSync(path.join(dir, 'glasstap.glass.4100.0'), measurementRing(44100, 2, 4100, now - 200000000n, true));
  fs.writeFileSync(path.join(dir, 'evoaudio.pub.4242.1'), audioRing(96000, 2, 10, 8, 4242, 123456n, now - 50000000n, 0n));
  fs.writeFileSync(path.join(dir, 'evoaudio.dsd.4243.0'), audioRing(88200, 2, 50, 8, 4243, 99n, now - 9000000000n, 64n));
  fs.writeFileSync(path.join(dir, 'evotap.demand'), '{}');
  fs.writeFileSync(path.join(dir, 'glasstap.demand'), '{}');
  fs.writeFileSync(path.join(dir, 'other.file'), 'x');
  const rings = await readRings(dir);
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
  const now = process.hrtime.bigint();
  fs.writeFileSync(path.join(dir, 'evoaudio.glass.73997.2'), audioRing(176400, 2, 52, 8, 73997, 1n << 30n, now - 20000000n, 0n));
  fs.writeFileSync(path.join(dir, 'evometer.glass.73997.2'), measurementRing(176400, 2, 73997, now - 245000000000n));
  assert.deepStrictEqual(measuring(await readRings(dir)), { state: 'stopped', format: 'DSD_U32_BE' },
    'the sound passes the tap and its measuring stands still: an audio ring written is no measuring');
  // The same tap measuring: its measurement ring written a moment ago.
  fs.writeFileSync(path.join(dir, 'evometer.glass.73997.2'), measurementRing(176400, 2, 73997, now - 30000000n));
  assert.deepStrictEqual(measuring(await readRings(dir)), { state: 'measured', format: null });
  // A ring under the name from before the rename is a measurement ring.
  fs.rmSync(path.join(dir, 'evometer.glass.73997.2'));
  fs.writeFileSync(path.join(dir, 'glasstap.glass.73997.2'), measurementRing(176400, 2, 73997, now - 30000000n, true));
  assert.strictEqual(measuring(await readRings(dir)).state, 'measured');
  fs.writeFileSync(path.join(dir, 'glasstap.glass.73997.2'), measurementRing(176400, 2, 73997, now - 9000000000n, true));
  assert.strictEqual(measuring(await readRings(dir)).state, 'stopped');
  // A tap that passes a format it does not measure makes no measurement
  // ring: 64-bit float here. Another process's quiet ring is not its own.
  fs.rmSync(path.join(dir, 'glasstap.glass.73997.2'));
  fs.writeFileSync(path.join(dir, 'evoaudio.glass.73997.2'), audioRing(96000, 2, 16, 16, 73997, 5n, now - 20000000n, 0n));
  assert.deepStrictEqual(measuring(await readRings(dir)), { state: 'format', format: 'FLOAT64_LE' });
  fs.writeFileSync(path.join(dir, 'evometer.glass.500.0'), measurementRing(44100, 2, 500, now - 60000000000n));
  assert.deepStrictEqual(measuring(await readRings(dir)), { state: 'format', format: 'FLOAT64_LE' });
  fs.writeFileSync(path.join(dir, 'evometer.other.73997.0'), measurementRing(44100, 2, 73997, now - 60000000000n));
  assert.strictEqual(measuring(await readRings(dir)).state, 'format', 'a ring of another tag is another tap');
  // No tap's ring written: what plays reaches the card below the tap.
  fs.writeFileSync(path.join(dir, 'evoaudio.glass.73997.2'), audioRing(96000, 2, 10, 8, 73997, 5n, now - 9000000000n, 0n));
  assert.deepStrictEqual(measuring(await readRings(dir)), { state: 'below', format: null });
  assert.deepStrictEqual(measuring([]), { state: 'below', format: null });
  assert.deepStrictEqual(measuring(undefined), { state: 'below', format: null });
  fs.rmSync(dir, { recursive: true, force: true });
});
