'use strict';

const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const bars = require('../barnumbers');

const FIX = path.join(__dirname, 'fixtures', 'barnumbers');
const fixture = function (name) { return fs.readFileSync(path.join(FIX, name), 'utf8'); };
const scratch = function () { return fs.mkdtempSync(path.join(os.tmpdir(), 'glass-bars-')); };

// The same pairs hold the display's own writing of the rule (a remote's
// folder): a change to one is a change to both.
test('a theme of the old kind is made to say what its designs show, and nothing else of it moves', function () {
  const mixed = bars.evened(fixture('mixed.before.txt'));
  assert.strictEqual(mixed.text, fixture('mixed.after.txt'));
  assert.strictEqual(mixed.measured, 256);
  assert.deepStrictEqual(mixed.changed, [
    { design: 'bars-plain', from: 64, to: 256 },
    { design: 'studio', from: 128, to: 256 }
  ], 'the design at the most, the one without a number, the classic section and [current] are left');

  const over = bars.evened(fixture('over.before.txt'));
  assert.strictEqual(over.text, fixture('over.after.txt'));
  assert.deepStrictEqual(over.changed.map(function (c) { return c.from + '>' + c.to; }), ['64>256', '290>256', '250>256'],
    'a number above what can be measured says what is measured');

  const below = bars.evened(fixture('below.before.txt'));
  assert.strictEqual(below.text, fixture('below.after.txt'));
  assert.strictEqual(below.measured, 96, 'the most the file names, where that is below 256');

  const crlf = bars.evened(fixture('crlf.before.txt'));
  assert.strictEqual(crlf.text, fixture('crlf.after.txt'), 'the line ends and the mark at the start stay');
});

test('a file that says what it shows already is not touched', function () {
  ['same.txt', 'unnamed.txt', 'classic.txt', 'mixed.after.txt', 'over.after.txt', 'below.after.txt', 'crlf.after.txt'].forEach(function (name) {
    const text = fixture(name);
    const result = bars.evened(text);
    assert.strictEqual(result.text, text, name);
    assert.deepStrictEqual(result.changed, [], name);
  });
  assert.strictEqual(bars.measured(fixture('same.txt')), 128);
  assert.strictEqual(bars.measured(fixture('unnamed.txt')), 0, 'no number named');
  assert.strictEqual(bars.measured(fixture('classic.txt')), 0);
  assert.strictEqual(bars.evened('').text, '');
});

test('a file is corrected in place with its original kept beside it once', function () {
  const dir = scratch();
  const file = path.join(dir, 'spectrum.txt');
  fs.writeFileSync(file, fixture('mixed.before.txt'));
  const first = bars.correctFile(file);
  assert.strictEqual(first.error, undefined);
  assert.strictEqual(first.changed.length, 2);
  assert.strictEqual(fs.readFileSync(file, 'utf8'), fixture('mixed.after.txt'));
  assert.strictEqual(fs.readFileSync(path.join(dir, bars.KEPT), 'utf8'), fixture('mixed.before.txt'));
  assert.deepStrictEqual(fs.readdirSync(dir).sort(), ['spectrum.txt', bars.KEPT].sort(), 'nothing left behind');
  // Again: nothing to change, and the kept original is the first one.
  assert.deepStrictEqual(bars.correctFile(file).changed, []);
  // A user's number set since, then asked again on purpose: evened, and
  // the first original still stands.
  fs.writeFileSync(file, fixture('mixed.after.txt').replace('bins = 256\n\n[studio]', 'bins = 128\n\n[studio]'));
  assert.deepStrictEqual(bars.correctFile(file).changed, [{ design: 'bars-plain', from: 128, to: 256 }]);
  assert.strictEqual(fs.readFileSync(path.join(dir, bars.KEPT), 'utf8'), fixture('mixed.before.txt'));
  // No file: nothing to do. A folder in the file's place: said.
  assert.deepStrictEqual(bars.correctFile(path.join(dir, 'absent', 'spectrum.txt')), { changed: [] });
  fs.mkdirSync(path.join(dir, 'odd'));
  fs.mkdirSync(path.join(dir, 'odd', 'spectrum.txt'));
  assert.match(bars.correctFile(path.join(dir, 'odd', 'spectrum.txt')).error, /^read: /);
  fs.rmSync(dir, { recursive: true, force: true });
});

// The states of design/2026-11-29: a first install, an upgrade, a later
// start, a file that cannot be read, a start broken off, themes kept
// through an uninstall.
test('the themes a player holds are corrected once, and the marker says what was done', function () {
  const root = scratch();
  const base = path.join(root, 'templates_spectrum');
  const put = function (folder, name) {
    fs.mkdirSync(path.join(base, folder), { recursive: true });
    fs.writeFileSync(path.join(base, folder, 'spectrum.txt'), fixture(name));
  };
  put('1280x720_mixed', 'mixed.before.txt');
  put('1280x720_same', 'same.txt');
  put('1280x720_classic', 'classic.txt');
  fs.mkdirSync(path.join(base, '1280x720_empty'));
  fs.mkdirSync(path.join(base, '1280x720_odd', 'spectrum.txt'), { recursive: true });
  assert.strictEqual(bars.marker(root), null, 'not run yet');

  // The upgrade's first start.
  const first = bars.correctOnce(root, base, '9.9.9');
  assert.strictEqual(first.ran, true);
  assert.strictEqual(first.markerError, undefined);
  assert.deepStrictEqual(Object.keys(first.record.themes), ['1280x720_mixed']);
  assert.strictEqual(first.record.themes['1280x720_mixed'].length, 2);
  assert.deepStrictEqual(Object.keys(first.record.failed), ['1280x720_odd'], 'what could not be read is said, the rest done');
  assert.strictEqual(first.record.version, '9.9.9');
  assert.strictEqual(fs.readFileSync(path.join(base, '1280x720_mixed', 'spectrum.txt'), 'utf8'), fixture('mixed.after.txt'));
  assert.strictEqual(fs.readFileSync(path.join(base, '1280x720_same', 'spectrum.txt'), 'utf8'), fixture('same.txt'));
  assert.ok(!fs.existsSync(path.join(base, '1280x720_same', bars.KEPT)), 'no copy where nothing changed');
  assert.deepStrictEqual(bars.marker(root), first.record);

  // Any later start, and a theme brought in since with numbers of its
  // own: nothing is done, the numbers stand.
  put('1280x720_later', 'mixed.before.txt');
  const later = bars.correctOnce(root, base, '9.9.10');
  assert.strictEqual(later.ran, false);
  assert.deepStrictEqual(later.record, first.record);
  assert.strictEqual(fs.readFileSync(path.join(base, '1280x720_later', 'spectrum.txt'), 'utf8'), fixture('mixed.before.txt'));

  // A start broken off before the marker: the next runs again and finds
  // the corrected files with nothing left to change.
  fs.rmSync(path.join(root, bars.MARKER));
  fs.rmSync(path.join(base, '1280x720_later'), { recursive: true });
  const again = bars.correctOnce(root, base, '9.9.9');
  assert.strictEqual(again.ran, true);
  assert.deepStrictEqual(again.record.themes, {});
  fs.rmSync(root, { recursive: true, force: true });

  // A first install: no themes' folder yet. The marker is written all the
  // same, so every theme after it follows its numbers.
  const fresh = scratch();
  const none = bars.correctOnce(fresh, path.join(fresh, 'templates_spectrum'), '9.9.9');
  assert.deepStrictEqual([none.ran, none.record.themes, none.record.failed], [true, {}, {}]);
  assert.ok(bars.marker(fresh));
  fs.rmSync(fresh, { recursive: true, force: true });
});

test('a theme\'s facts say what it is measured at and whether its designs differ', function () {
  const dir = scratch();
  const file = path.join(dir, 'spectrum.txt');
  fs.writeFileSync(file, fixture('mixed.before.txt'));
  assert.deepStrictEqual(bars.facts(file), {
    measured: 256,
    designs: [
      { design: 'bars-plain', bins: 64 },
      { design: 'studio', bins: 128 },
      { design: 'glow', bins: 256 },
      { design: 'none', bins: 0 }
    ],
    differ: true
  });
  fs.writeFileSync(file, fixture('mixed.after.txt'));
  assert.strictEqual(bars.facts(file).differ, false, 'a design without a number does not differ');
  fs.writeFileSync(file, fixture('over.before.txt'));
  assert.deepStrictEqual(bars.facts(file).designs.map(function (d) { return d.bins; }), [64, 256, 250], 'a number above the most reads as the most');
  assert.strictEqual(bars.facts(path.join(dir, 'absent.txt')), null);
  fs.rmSync(dir, { recursive: true, force: true });
});
