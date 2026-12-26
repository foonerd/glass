'use strict';
// The forecast's two readers on recorded answers. A remote whose player is
// away asks the same sources itself and reads their answers with a reader
// of its own (bins/glass/src/remote/own_forecast.rs); the two must give one
// reading. The files under fixtures/forecast are that rule's one place: an
// answer of each source as it came, and what this reader makes of it. The
// remote's tests read the same files and must make the same of them.
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const path = require('path');
const weather = require('../weather');
const metno = require('../metno');

const FOLDER = path.join(__dirname, 'fixtures', 'forecast');
const CASES = JSON.parse(fs.readFileSync(path.join(FOLDER, 'cases.json'), 'utf8'));

// The second source says its times in universal time; its hours and days
// are told in the reader's own zone, here the one the case names.
function local(offsetMinutes) {
  return function (ms) {
    const d = new Date(ms + offsetMinutes * 60000);
    return { hour: d.getUTCHours(), weekday: d.getUTCDay(), date: d.toISOString().slice(0, 10) };
  };
}

test('each recorded answer becomes the reading kept beside it, and each place is asked for at the address kept', function () {
  assert.ok(CASES.length >= 7, 'the cases are there');
  const sources = {};
  CASES.forEach(function (c) {
    const body = fs.readFileSync(path.join(FOLDER, c.body), 'utf8');
    const expected = JSON.parse(fs.readFileSync(path.join(FOLDER, c.reading), 'utf8'));
    const first = c.source === weather.SOURCE.name;
    const read = first ? weather.reading(body, c.place, c.unit, c.now_ms) : metno.reading(body, c.place, c.unit, c.now_ms, local(c.offset_minutes));
    assert.deepStrictEqual(JSON.parse(JSON.stringify(read)), expected, c.name);
    assert.strictEqual(first ? weather.forecastUrl(c.place, c.unit) : metno.forecastUrl(c.place), c.url, c.name + ': the address');
    assert.strictEqual(expected.source, c.source, c.name);
    assert.strictEqual(expected.hours.length, 24, c.name + ': a day of hours');
    assert.strictEqual(expected.days.length, 7, c.name + ': a week');
    sources[c.source] = true;
  });
  assert.deepStrictEqual(Object.keys(sources).sort(), weather.SOURCES.map(function (s) { return s.name; }).sort(), 'both sources are among the cases');
});

test('a reading made later of the same answer starts at a later hour', function () {
  const by = {};
  CASES.forEach(function (c) { by[c.name] = c; });
  ['open-meteo-kathmandu-f', 'met-norway-adelaide-f'].forEach(function (name) {
    const first = JSON.parse(fs.readFileSync(path.join(FOLDER, by[name].reading), 'utf8'));
    const later = JSON.parse(fs.readFileSync(path.join(FOLDER, by[name + '-later'].reading), 'utf8'));
    assert.ok(by[name + '-later'].now_ms > by[name].now_ms);
    assert.notStrictEqual(later.hours[0].hour, first.hours[0].hour, name);
    assert.strictEqual(later.at, Math.floor(by[name + '-later'].now_ms / 1000), name);
  });
});
