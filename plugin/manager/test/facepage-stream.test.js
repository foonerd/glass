'use strict';
// The page's side of the event stream's check: the page script as it
// ships, run with a browser's names stood in (fixtures/facepage-standin.js:
// a clock and timers the test moves, an event stream the test speaks on).
// What is tested is when the page gives a stream up and asks anew.
const test = require('node:test');
const assert = require('node:assert');
const { page } = require('./fixtures/facepage-standin');

test('a stream silent for three of the feed\'s periods is given up and asked for anew', () => {
  const p = page();
  p.face.show();
  assert.equal(p.streams.length, 1);
  assert.equal(p.streams[0].url, '/api/face/events');
  p.streams[0].opens();
  p.streams[0].says('feed', '{"frames":false,"alive":5000}');
  p.pass(5);
  p.streams[0].says('alive', '{}');
  p.pass(15);
  assert.equal(p.streams.length, 1, 'three periods to the second: still held');
  p.pass(1);
  assert.equal(p.streams.length, 2, 'past three periods: asked for anew');
  assert.equal(p.streams[0].closed, true, 'the silent one is closed');
  assert.equal(p.live().length, 1);
});

test('a word of any kind is a sign of life: a stream that speaks is never given up', () => {
  const p = page();
  p.face.show();
  const stream = p.streams[0];
  stream.opens();
  stream.says('feed', '{"frames":true,"alive":5000}');
  ['alive', 'hop', 'feed', 'plugin', 'alive', 'hop'].forEach(function (name) {
    p.pass(14);
    stream.says(name, name === 'hop' ? 'AAAA' : name === 'plugin' ? '{"kind":"unknown"}' : '{"frames":true,"alive":5000}');
  });
  assert.equal(p.streams.length, 1);
  assert.equal(stream.closed, false);
});

test('a try nothing answers is given up after ten seconds, and so is each one after it', () => {
  const p = page();
  p.face.show();
  p.pass(10);
  assert.equal(p.streams.length, 1, 'ten seconds to the second: still tried');
  p.pass(1);
  assert.equal(p.streams.length, 2);
  assert.equal(p.streams[0].closed, true);
  p.pass(11);
  assert.equal(p.streams.length, 3);
  assert.equal(p.streams[1].closed, true);
  // The player is back: the try is answered and held.
  p.streams[2].opens();
  p.streams[2].says('feed', '{"frames":false,"alive":5000}');
  p.pass(10);
  assert.equal(p.streams.length, 3);
  assert.equal(p.streams[2].closed, false);
});

test('after an error the browser tries by itself, and that try is timed from the error', () => {
  const p = page();
  p.face.show();
  const stream = p.streams[0];
  stream.opens();
  stream.says('feed', '{"frames":false,"alive":5000}');
  p.pass(14);
  stream.fails();
  p.pass(10);
  assert.equal(p.streams.length, 1, 'the browser\'s own try has its ten seconds');
  p.pass(1);
  assert.equal(p.streams.length, 2);
  assert.equal(stream.closed, true);
});

test('a stream the browser opened again after an error is held', () => {
  const p = page();
  p.face.show();
  const stream = p.streams[0];
  stream.opens();
  stream.says('feed', '{"frames":false,"alive":5000}');
  stream.fails();
  p.pass(3);
  stream.opens();
  stream.says('feed', '{"frames":false,"alive":5000}');
  for (let n = 0; n < 12; n++) { p.pass(5); stream.says('alive', '{}'); }
  assert.equal(p.streams.length, 1);
  assert.equal(stream.closed, false);
});

test('a feed that names no period is never given up for its silence', () => {
  const p = page();
  p.face.show();
  p.streams[0].opens();
  p.streams[0].says('feed', '{"frames":true}');
  p.pass(600);
  assert.equal(p.streams.length, 1);
  assert.equal(p.streams[0].closed, false);
});

test('a page that is hidden holds no stream and watches none, and asks again when shown', () => {
  const p = page();
  p.face.show();
  p.streams[0].opens();
  p.streams[0].says('feed', '{"frames":false,"alive":5000}');
  p.face.hide();
  assert.equal(p.streams[0].closed, true);
  assert.equal(p.intervals.size, 0, 'no timer is left running');
  p.pass(60);
  assert.equal(p.streams.length, 1, 'nothing is asked for while hidden');
  p.face.show();
  assert.equal(p.streams.length, 2);
  assert.equal(p.intervals.size, 1);
});
