'use strict';
// The page's side of Play here while its player goes and comes back: the
// page script as it ships, run with a browser's names stood in
// (fixtures/facepage-standin.js: a clock and timers the test moves, the
// event stream and the sound's link the test speaks on, the player's word
// about Play here as the test sets it). What is tested is when the page
// keeps the sound wanted, when it lets a link go, and when it asks anew.
const test = require('node:test');
const assert = require('node:assert');
const { page } = require('./fixtures/facepage-standin');

const IDS = ['btn-play-here', 'play-here-gain', 'face-state'];
const ON = { on: true, available: true };
const OFF = { on: false, available: true };
const FEED = '{"frames":false,"alive":5000}';
// The sound server's first word on a link it takes, and its only word on
// one it turns away.
const HELLO = '{"type":"hello","version":"0.1.5","tag":"glass"}';
const FULL = '{"type":"full"}';

// A link the player's sound server takes: opened, and its hello said.
function through(socket) { socket.opens(); socket.says(HELLO); }

// A page of a player that serves the sound, its event stream open where
// `shown`, Play here pressed and the sound's link through.
async function listening(shown) {
  const p = page({ elements: IDS, timeouts: true, player: ON });
  await p.settle();
  if (shown) {
    p.face.show();
    p.streams[0].opens();
    p.streams[0].says('feed', FEED);
  }
  p.button = p.elements['btn-play-here'];
  p.line = p.elements['face-state'];
  p.button.press();
  through(p.sockets[0]);
  return p;
}

test('the button shows where the player serves the sound, and a press asks for it at the route', async () => {
  const p = page({ elements: IDS, timeouts: true, player: ON });
  const button = p.elements['btn-play-here'];
  assert.equal(button.classList.contains('hidden'), true, 'hidden until the player said its word');
  await p.settle();
  assert.equal(p.asks, 1);
  assert.equal(button.classList.contains('hidden'), false);
  assert.equal(button.textContent, 'MANAGER_PLAY_HERE');
  button.press();
  assert.equal(p.sockets.length, 1);
  assert.equal(p.sockets[0].url, 'ws://player:5582/anymote/listen');
  assert.equal(button.textContent, 'MANAGER_PLAY_HERE_STOP');
  assert.equal(p.elements['face-state'].textContent, 'MANAGER_PLAY_HERE_CONNECTING');
  p.sockets[0].opens();
  assert.equal(p.elements['face-state'].textContent, 'MANAGER_PLAY_HERE_CONNECTING', 'a link that opened is not yet the sound server\'s word');
  p.sockets[0].says(HELLO);
  assert.equal(p.elements['face-state'].textContent, 'MANAGER_PLAY_HERE_WAITING');
});

test('a link that ends while the player says its switch is off ends Play here on the page', async () => {
  const p = await listening(false);
  p.player = OFF;
  p.sockets[0].ends();
  await p.settle();
  assert.equal(p.button.classList.contains('hidden'), true);
  assert.equal(p.line.textContent, 'MANAGER_PLAY_HERE_OFF');
  p.pass(30);
  assert.equal(p.sockets.length, 1, 'the sound is not asked for again');
});

test('a link that ends while the player answers nothing leaves Play here wanted: the sound is asked for again, a second, two, then four apart', async () => {
  const p = await listening(false);
  // The player is switched off, or restarts: its links end and it answers nothing.
  p.player = 'away';
  p.sockets[0].ends();
  await p.settle();
  assert.equal(p.button.classList.contains('hidden'), false, 'the button stays');
  assert.equal(p.button.textContent, 'MANAGER_PLAY_HERE_STOP', 'the sound stays wanted');
  assert.equal(p.line.textContent, 'MANAGER_PLAY_HERE_CONNECTING', 'not the word of a switch gone off');
  assert.equal(p.sockets.length, 1);
  p.pass(1);
  assert.equal(p.sockets.length, 2, 'a second after');
  p.sockets[1].ends();
  await p.settle();
  p.pass(1);
  assert.equal(p.sockets.length, 2);
  p.pass(1);
  assert.equal(p.sockets.length, 3, 'two seconds after');
  p.sockets[2].ends();
  await p.settle();
  p.pass(3);
  assert.equal(p.sockets.length, 3);
  p.pass(1);
  assert.equal(p.sockets.length, 4, 'four seconds after');
  p.sockets[3].ends();
  await p.settle();
  p.pass(4);
  assert.equal(p.sockets.length, 5, 'and four from then on');
  // The player is back: the try is answered and held.
  p.player = ON;
  through(p.sockets[4]);
  assert.equal(p.line.textContent, 'MANAGER_PLAY_HERE_WAITING');
  p.pass(60);
  assert.equal(p.sockets.length, 5);
  assert.equal(p.sockets[4].closedByPage, false);
  // A link that got through begins the waits anew.
  p.sockets[4].ends();
  await p.settle();
  p.pass(1);
  assert.equal(p.sockets.length, 6);
});

test('a player that has its listeners: the page says so through every try, tries a second, two, then four apart, and gets through when a place is free', async () => {
  const p = page({ elements: IDS, timeouts: true, player: ON });
  await p.settle();
  const button = p.elements['btn-play-here'];
  const line = p.elements['face-state'];
  button.press();
  // The player's sound server opens the link, says full and closes it.
  const turnedAway = async function (socket) { socket.opens(); socket.says(FULL); socket.ends(); await p.settle(); };
  await turnedAway(p.sockets[0]);
  assert.equal(line.textContent, 'MANAGER_PLAY_HERE_FULL');
  assert.equal(button.textContent, 'MANAGER_PLAY_HERE_STOP', 'the sound stays wanted');
  // Each try waits longer, though every one of them opened; the word stands.
  const waits = [1, 2, 4, 4, 4];
  for (let n = 0; n < waits.length; n++) {
    p.pass(waits[n] - 1);
    assert.equal(p.sockets.length, n + 1, 'not before ' + waits[n] + ' s');
    p.pass(1);
    assert.equal(p.sockets.length, n + 2, 'after ' + waits[n] + ' s');
    assert.equal(line.textContent, 'MANAGER_PLAY_HERE_FULL', 'a try says nothing over it');
    p.sockets[n + 1].opens();
    assert.equal(line.textContent, 'MANAGER_PLAY_HERE_FULL', 'nor does a link that only opened');
    if (n < waits.length - 1) await turnedAway(p.sockets[n + 1]);
  }
  // A place is free: this try is told hello.
  const last = p.sockets[p.sockets.length - 1];
  last.says(HELLO);
  assert.equal(line.textContent, 'MANAGER_PLAY_HERE_WAITING');
  // And the waits begin anew: a link that ends is tried a second on, with
  // the word of a try.
  last.ends();
  await p.settle();
  assert.equal(line.textContent, 'MANAGER_PLAY_HERE_CONNECTING');
  const before = p.sockets.length;
  p.pass(1);
  assert.equal(p.sockets.length, before + 1);
});

test('Stop at a player that has its listeners ends the tries, and a new press begins with the word of a try', async () => {
  const p = page({ elements: IDS, timeouts: true, player: ON });
  await p.settle();
  const button = p.elements['btn-play-here'];
  const line = p.elements['face-state'];
  button.press();
  p.sockets[0].opens(); p.sockets[0].says(FULL); p.sockets[0].ends();
  await p.settle();
  assert.equal(line.textContent, 'MANAGER_PLAY_HERE_FULL');
  button.press();
  assert.equal(button.textContent, 'MANAGER_PLAY_HERE');
  p.pass(30);
  assert.equal(p.sockets.length, 1, 'no try after Stop');
  button.press();
  assert.equal(p.sockets.length, 2);
  assert.equal(line.textContent, 'MANAGER_PLAY_HERE_CONNECTING');
});

test('an answer that is not the player\'s own is no word of its switch', async () => {
  const p = await listening(false);
  // Something on the way answers in the place of a player that restarts.
  p.player = 502;
  p.sockets[0].ends();
  await p.settle();
  assert.equal(p.button.classList.contains('hidden'), false);
  assert.equal(p.button.textContent, 'MANAGER_PLAY_HERE_STOP');
  p.pass(1);
  assert.equal(p.sockets.length, 2);
});

test('Stop while the player is away ends the tries', async () => {
  const p = await listening(false);
  p.player = 'away';
  p.sockets[0].ends();
  await p.settle();
  p.button.press();
  assert.equal(p.button.textContent, 'MANAGER_PLAY_HERE');
  p.pass(30);
  assert.equal(p.sockets.length, 1);
});

test('a player gone without a word: the stream given up for silence takes the silent sound link with it, and the stream\'s return brings the sound back at once', async () => {
  const p = await listening(true);
  const first = p.sockets[0];
  // The power goes: no link ends, nothing more is said on either.
  p.player = 'away';
  p.pass(15);
  assert.equal(p.streams.length, 1);
  assert.equal(first.closedByPage, false, 'held while the stream is held');
  p.pass(1);
  assert.equal(p.streams.length, 2, 'the stream is given up');
  assert.equal(first.closedByPage, true, 'and the sound\'s link with it');
  assert.equal(p.button.textContent, 'MANAGER_PLAY_HERE_STOP', 'the sound stays wanted');
  // While the player is off the page tries its stream; the sound waits on it.
  p.pass(45);
  assert.ok(p.streams.length > 3);
  assert.equal(p.sockets.length, 1, 'no try at the sound while the player is not heard');
  assert.equal(p.asks, 1, 'and no ask');
  // What a browser says late of the link let go is not taken for the sound's.
  first.says('{"type":"segment","rate":44100,"channels":2,"format":"S16_LE"}');
  first.ends();
  await p.settle();
  assert.equal(p.sockets.length, 1);
  assert.equal(p.asks, 1);
  // The player is back: the stream opens, and the sound is reached for.
  p.player = ON;
  const stream = p.live()[0];
  stream.opens();
  stream.says('feed', FEED);
  assert.equal(p.sockets.length, 2, 'at once, with the stream');
  assert.equal(p.line.textContent, 'MANAGER_PLAY_HERE_CONNECTING');
  through(p.sockets[1]);
  assert.equal(p.line.textContent, 'MANAGER_PLAY_HERE_WAITING');
  assert.equal(p.button.textContent, 'MANAGER_PLAY_HERE_STOP');
});

test('a sound link that still brings sound is left alone when the stream is given up, and when it opens again', async () => {
  const p = await listening(true);
  const link = p.sockets[0];
  // The stream falls silent; the sound goes on.
  for (let s = 0; s < 40; s++) { p.pass(1); link.says('{"type":"gap","dropped":1}'); }
  assert.ok(p.streams.length > 1, 'the stream was given up');
  assert.equal(link.closedByPage, false);
  const stream = p.live()[0];
  stream.opens();
  stream.says('feed', FEED);
  assert.equal(link.closedByPage, false);
  assert.equal(p.sockets.length, 1);
});

test('a feed event that says only whether frames flow is no opening of the stream: a silent sound link is left alone', async () => {
  const p = await listening(true);
  const link = p.sockets[0];
  // The player stands still, so the sound's link says nothing. The frames'
  // source goes and comes meanwhile, and the feed says so each time.
  for (let s = 0; s < 12; s++) {
    p.pass(5);
    p.streams[0].says('alive', '');
    p.streams[0].says('feed', s % 2 ? '{"frames":true,"alive":5000}' : FEED);
  }
  assert.equal(p.streams.length, 1, 'the stream is held');
  assert.equal(link.closedByPage, false, 'the link is not let go');
  assert.equal(p.sockets.length, 1, 'and the sound is not asked for again');
  assert.equal(p.asks, 1);
  assert.equal(p.button.textContent, 'MANAGER_PLAY_HERE_STOP');
});

test('a try at the sound that hangs is let go with the stream, and a new one is made when the stream is back', async () => {
  const p = await listening(true);
  // A clean shutdown: both links end, the player answers nothing.
  p.player = 'away';
  p.streams[0].fails();
  p.sockets[0].ends();
  await p.settle();
  p.pass(1);
  assert.equal(p.sockets.length, 2, 'a try at the sound');
  const hangs = p.sockets[1];
  // Nothing answers it. The stream's own try is given up after ten seconds.
  p.pass(10);
  assert.ok(p.streams.length > 1);
  assert.equal(hangs.closedByPage, true, 'the hanging try is let go');
  p.pass(40);
  assert.equal(p.sockets.length, 2, 'the sound waits on the stream');
  p.player = ON;
  const stream = p.live()[0];
  stream.opens();
  stream.says('feed', FEED);
  assert.equal(p.sockets.length, 3);
  through(p.sockets[2]);
  assert.equal(p.button.textContent, 'MANAGER_PLAY_HERE_STOP');
});

test('while the page waits for its player the state line is not Play here\'s, and its word returns with the player', async () => {
  const p = await listening(true);
  assert.equal(p.line.textContent, 'MANAGER_PLAY_HERE_WAITING');
  p.player = 'away';
  p.streams[0].fails();
  p.line.textContent = 'the word of the stream';
  p.sockets[0].ends();
  await p.settle();
  assert.equal(p.line.textContent, 'the word of the stream', 'the tries at the sound say nothing over it');
  p.pass(1);
  assert.equal(p.sockets.length, 2);
  assert.equal(p.line.textContent, 'the word of the stream');
  p.player = ON;
  p.streams[0].opens();
  p.streams[0].says('feed', FEED);
  through(p.sockets[p.sockets.length - 1]);
  assert.equal(p.line.textContent, 'MANAGER_PLAY_HERE_WAITING');
});

test('a page shown again finds a silent sound link and makes a new one, and keeps one that plays', async () => {
  const p = await listening(true);
  // The Manager's Face tab is left: no stream is held, the sound goes on.
  p.face.hide();
  assert.equal(p.sockets[0].closedByPage, false);
  p.pass(60);
  p.face.show();
  p.streams[1].opens();
  p.streams[1].says('feed', FEED);
  assert.equal(p.sockets[0].closedByPage, true, 'silent for a minute: not known to be there');
  assert.equal(p.sockets.length, 2);
  through(p.sockets[1]);
  // The same with the sound playing: frames came within the last seconds.
  p.face.hide();
  for (let s = 0; s < 60; s++) { p.pass(1); p.sockets[1].says('{"type":"gap","dropped":1}'); }
  p.face.show();
  p.streams[2].opens();
  p.streams[2].says('feed', FEED);
  assert.equal(p.sockets[1].closedByPage, false);
  assert.equal(p.sockets.length, 2);
});

test('a page that does not play asks the player\'s word again when its stream opens anew, not at its first', async () => {
  const p = page({ elements: IDS, timeouts: true, player: OFF });
  await p.settle();
  const button = p.elements['btn-play-here'];
  assert.equal(button.classList.contains('hidden'), true);
  assert.equal(p.asks, 1);
  p.face.show();
  p.streams[0].opens();
  p.streams[0].says('feed', FEED);
  await p.settle();
  assert.equal(p.asks, 1, 'the page\'s first stream: its word is asked as the page loads');
  // The player restarts with its switch on.
  p.player = ON;
  p.streams[0].fails();
  p.streams[0].opens();
  p.streams[0].says('feed', FEED);
  await p.settle();
  assert.equal(p.asks, 2);
  assert.equal(button.classList.contains('hidden'), false, 'the button follows the switch');
  assert.equal(p.sockets.length, 0, 'and nothing plays unasked');
});
