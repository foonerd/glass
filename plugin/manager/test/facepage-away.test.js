'use strict';
// The page's word to its module that the player is away: the page script
// as it ships, run with a browser's names stood in
// (fixtures/facepage-standin.js), a module standing in that takes the
// page's lines. What is tested is when the page says the player is away,
// when it says nothing, and when it says the player is back.
const test = require('node:test');
const assert = require('node:assert');
const { page } = require('./fixtures/facepage-standin');

// The feed's word as a stream opens: a word at least every five seconds.
const FEED = '{"frames":false,"alive":5000}';

// What the page told its module about its link to the player, in order.
function told(p) {
  return p.lines.map(function (line) { return JSON.parse(line); })
    .filter(function (line) { return line.kind === 'away'; })
    .map(function (line) { return line.away; });
}

// A page on show with its module up and its stream open.
async function shown() {
  const p = page({ elements: ['face-state'], timeouts: true, module: true });
  p.face.show();
  await p.settle();
  p.streams[0].opens();
  p.streams[0].says('feed', FEED);
  return p;
}

// Time passes with the player there: its word on the stream every four
// seconds, inside the feed's five.
function alive(p, seconds) {
  for (let s = 0; s < seconds; s += 4) {
    p.pass(4);
    p.live()[0].says('alive', '');
  }
}

test('a page whose player is there says nothing of it to its module', async () => {
  const p = await shown();
  alive(p, 120);
  assert.deepEqual(told(p), []);
  assert.equal(p.streams.length, 1, 'and keeps its stream');
});

test('a stream that falls silent: the player is away the moment the page gives the stream up', async () => {
  const p = await shown();
  // Three of the feed's periods with no word: the stream is still held.
  p.pass(15);
  assert.deepEqual(told(p), [], 'not sooner');
  assert.equal(p.live().length, 1);
  p.pass(1);
  // Given up and asked for anew; the last word is sixteen seconds old,
  // longer than an absence takes to be one.
  assert.equal(p.streams[0].closed, true);
  assert.deepEqual(told(p), [true]);
  // A night with the player off: said once, through every try.
  p.pass(600);
  assert.deepEqual(told(p), [true]);
  assert.ok(p.streams.length > 10, 'the page went on trying');
  // The player is back: the newest try opens.
  const again = p.live();
  assert.equal(again.length, 1);
  again[0].opens();
  assert.deepEqual(told(p), [true, false], 'back the moment it is heard');
  again[0].says('feed', FEED);
  alive(p, 60);
  assert.deepEqual(told(p), [true, false]);
});

test('a stream that breaks and is back within ten seconds is no absence', async () => {
  // The player's plugin starts again after an update: the stream breaks at
  // once, and the browser's own next try gets through a few seconds on.
  const p = await shown();
  p.pass(3);
  p.streams[0].fails();
  p.pass(7);
  p.streams[0].fails();
  p.pass(2);
  assert.deepEqual(told(p), []);
  p.streams[0].opens();
  p.streams[0].says('feed', FEED);
  alive(p, 60);
  assert.deepEqual(told(p), [], 'nothing was said, then or after');
  assert.equal(p.streams.length, 1, 'the browser\'s own try got through: the same stream');
});

test('a stream that breaks and stays broken: away after ten seconds, said once', async () => {
  const p = await shown();
  p.pass(3);
  p.streams[0].fails();
  p.pass(9);
  assert.deepEqual(told(p), [], 'nine seconds on: not yet');
  p.pass(1);
  assert.deepEqual(told(p), [true], 'ten seconds on');
  // Every later failure of the browser's tries, and every try of the
  // page's own, is the same absence.
  for (let n = 0; n < 12; n++) {
    p.live().forEach(function (stream) { stream.fails(); });
    p.pass(7);
  }
  assert.deepEqual(told(p), [true]);
  p.live()[0].opens();
  assert.deepEqual(told(p), [true, false]);
  // Lost again later: a new absence, counted anew.
  p.live()[0].says('feed', FEED);
  p.pass(2);
  p.live()[0].fails();
  p.pass(9);
  assert.deepEqual(told(p), [true, false]);
  p.pass(1);
  assert.deepEqual(told(p), [true, false, true]);
});

test('a module that comes up while the player is away is told so', async () => {
  const p = page({ elements: ['face-state'], timeouts: true, module: true });
  p.face.show();
  // The stream never opens: the player went as the page was opened.
  p.pass(11);
  assert.deepEqual(told(p), [], 'no module yet to tell');
  await p.settle();
  assert.deepEqual(told(p), [true], 'told as it comes up');
  p.live()[0].opens();
  assert.deepEqual(told(p), [true, false]);
});

test('a tab left and come back to is no absence, however long it was away from', async () => {
  const p = await shown();
  p.face.hide();
  assert.equal(p.live().length, 0, 'the page let its stream go itself');
  p.pass(3600);
  assert.deepEqual(told(p), []);
  p.face.show();
  p.live()[0].opens();
  p.live()[0].says('feed', FEED);
  alive(p, 60);
  assert.deepEqual(told(p), []);
});
