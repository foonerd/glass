'use strict';
// The feed behind the Face tab: frames from a socket the daemon would
// serve, the plugin's lines, both to every page as one event stream.
const test = require('node:test');
const assert = require('node:assert');
const http = require('http');
const net = require('net');
const os = require('os');
const path = require('path');
const { EventEmitter } = require('events');

const { FaceFeed } = require('../facefeed');

// A page as express hands it over: what was written, and a way to leave.
function page() {
  const req = new EventEmitter();
  const res = { head: null, out: '', writeHead(status, headers) { this.head = { status, headers }; }, write(text) { this.out += text; }, end() { this.ended = true; } };
  return { req, res, events() { return res.out.split('\n\n').filter(Boolean).map(function (block) { const lines = block.split('\n'); return { event: (lines.find(l => l.startsWith('event: ')) || '').slice(7), data: (lines.find(l => l.startsWith('data: ')) || '').slice(6), comment: lines[0].startsWith(':') }; }); } };
}

// A stand-in for glass-serve's pages socket: one chunked event stream.
function daemon(socketPath) {
  const clients = [];
  const server = net.createServer(function (conn) {
    let head = '';
    conn.on('data', function (chunk) {
      head += chunk.toString();
      if (head.indexOf('\r\n\r\n') === -1) return;
      conn.write('HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: close\r\nTransfer-Encoding: chunked\r\n\r\n');
      const emit = (text) => conn.write(text.length.toString(16) + '\r\n' + text + '\r\n');
      emit('retry: 1000\n\n');
      clients.push({ conn, chunk: emit });
    });
  });
  return new Promise(function (resolve) {
    server.listen(socketPath, function () {
      resolve({ send(b64) { clients.forEach(c => c.chunk('data: ' + b64 + '\n\n')); }, keepalive() { clients.forEach(c => c.chunk(': keepalive\n\n')); }, count() { return clients.length; }, close() { clients.forEach(c => c.conn.destroy()); server.close(); } });
    });
  });
}

const wait = (ms) => new Promise(r => setTimeout(r, ms));
const until = async (fn, ms = 2000) => { const end = Date.now() + ms; while (!fn()) { if (Date.now() > end) throw new Error('timed out'); await wait(10); } };

test('a page that connects gets the state as it stands now, not as it was last pushed', () => {
  const feed = new FaceFeed({ socketPath: path.join(os.tmpdir(), 'glass-face-none-' + process.pid + '.sock'), current() { return { state: { status: 'play', title: 'One', seek: 15000 } }; } });
  feed.push({ kind: 'state', state: { status: 'play', title: 'One', seek: 10000 } });
  const p = page();
  feed.attach(p.req, p.res);
  const opening = p.res.out.split('\n\n').map(function (block) { const data = block.split('\n').find(l => l.indexOf('data: ') === 0); return data ? data.slice(6) : ''; }).filter(d => d.indexOf('"kind":"state"') !== -1).map(d => JSON.parse(d))[0];
  assert.equal(opening.state.seek, 15000);
  p.req.emit('close');
});

test('the persist line is kept and replayed like the others', () => {
  const feed = new FaceFeed({ socketPath: path.join(os.tmpdir(), 'glass-face-none2-' + process.pid + '.sock') });
  feed.push({ kind: 'persist', mode: 'countdown', seconds: 15, startedAt: 1000 });
  const p = page();
  feed.attach(p.req, p.res);
  assert.ok(p.res.out.indexOf('{"kind":"persist","mode":"countdown","seconds":15,"startedAt":1000}') !== -1);
  p.req.emit('close');
});

test('a page gets the headers, the plugin\'s last words, then hops and lines as they come', async () => {
  const socketPath = path.join(os.tmpdir(), 'glass-face-test-' + process.pid + '.sock');
  const d = await daemon(socketPath);
  const feed = new FaceFeed({ socketPath });
  feed.push({ kind: 'state', state: { status: 'play', title: 'One' } });
  feed.push({ kind: 'config', version: 'v1', theme: 'T', meter: 'random' });
  const p = page();
  feed.attach(p.req, p.res);
  assert.equal(p.res.head.status, 200);
  assert.equal(p.res.head.headers['Content-Type'], 'text/event-stream');
  await until(() => feed.status().frames);
  d.send('R0xTRg==');
  await until(() => p.res.out.indexOf('R0xTRg==') !== -1);
  feed.push({ kind: 'showing', theme: 'T', meter: 'left' });
  d.keepalive();
  await until(() => p.res.out.indexOf(': keepalive') !== -1);
  const events = p.events();
  assert.equal(events[0].data, '', 'the retry hint comes first');
  assert.ok(p.res.out.startsWith('retry: 2000'));
  const plugin = events.filter(e => e.event === 'plugin').map(e => JSON.parse(e.data));
  assert.deepEqual(plugin.map(m => m.kind), ['config', 'state', 'showing']);
  assert.deepEqual(events.filter(e => e.event === 'hop').map(e => e.data), ['R0xTRg==']);
  assert.ok(events.some(e => e.event === 'feed' && JSON.parse(e.data).frames === true));
  assert.equal(feed.status().pages, 1);
  assert.equal(feed.status().hops, 1);
  p.req.emit('close');
  assert.equal(feed.status().pages, 0);
  await until(() => !feed.status().frames);
  d.close();
});

test('without the daemon the page still gets the plugin, and frames come when it appears', async () => {
  const socketPath = path.join(os.tmpdir(), 'glass-face-test-late-' + process.pid + '.sock');
  const feed = new FaceFeed({ socketPath });
  const p = page();
  feed.attach(p.req, p.res);
  feed.push({ kind: 'infinity', on: true });
  await wait(50);
  assert.ok(p.res.out.indexOf('"infinity"') !== -1);
  assert.ok(p.res.out.indexOf('"frames":false') !== -1);
  const d = await daemon(socketPath);
  await until(() => feed.status().frames, 5000);
  d.send('YWJj');
  await until(() => p.res.out.indexOf('YWJj') !== -1);
  feed.stop();
  assert.equal(feed.status().pages, 0);
  assert.ok(p.res.ended);
  d.close();
});

test('a page that connects before any push gets what the plugin holds now', async () => {
  const socketPath = path.join(os.tmpdir(), 'glass-face-test-now-' + process.pid + '.sock');
  const feed = new FaceFeed({ socketPath, current: () => ({ state: { status: 'pause', title: 'Held' }, infinity: true, showing: { theme: 'T', meter: 'm2' } }) });
  const p = page();
  feed.attach(p.req, p.res);
  const plugin = p.events().filter(e => e.event === 'plugin').map(e => JSON.parse(e.data));
  assert.deepEqual(plugin.map(m => m.kind), ['state', 'showing', 'infinity']);
  assert.equal(plugin[0].state.title, 'Held');
  assert.equal(plugin[1].meter, 'm2');
  assert.equal(plugin[2].on, true);
  feed.stop();
});

test('the queue the plugin holds or pushes reaches a page, the last of its kind', async () => {
  const socketPath = path.join(os.tmpdir(), 'glass-face-test-queue-' + process.pid + '.sock');
  const feed = new FaceFeed({ socketPath, current: () => ({ queue: [{ title: 'One', artist: '', album: '', duration: 1 }] }) });
  const p = page();
  feed.attach(p.req, p.res);
  let plugin = p.events().filter(e => e.event === 'plugin').map(e => JSON.parse(e.data));
  assert.deepEqual(plugin.map(m => m.kind), ['queue']);
  assert.equal(plugin[0].items[0].title, 'One');
  feed.push({ kind: 'queue', items: [{ title: 'Two', artist: '', album: '', duration: 2 }] });
  const later = page();
  feed.attach(later.req, later.res);
  plugin = later.events().filter(e => e.event === 'plugin').map(e => JSON.parse(e.data));
  assert.deepEqual(plugin.map(m => m.kind), ['queue']);
  assert.equal(plugin[0].items[0].title, 'Two', 'the pushed queue replaces what the plugin held');
  feed.stop();
});

// A player whose power went says no goodbye: a page showed the last track
// as live until the browser's own check ended the link, minutes later. The
// feed says a word at least every period and tells the page the period, so
// the page can count the silence itself.
test('a page is told how often a word comes, and hears one each period while it is connected', async () => {
  const feed = new FaceFeed({ socketPath: path.join(os.tmpdir(), 'glass-face-alive-' + process.pid + '.sock'), aliveMs: 20 });
  const p = page();
  feed.attach(p.req, p.res);
  const opening = p.events().filter(e => e.event === 'feed').map(e => JSON.parse(e.data));
  assert.deepEqual(opening, [{ frames: false, alive: 20 }]);
  await until(() => p.events().filter(e => e.event === 'alive').length >= 3);
  const later = page();
  feed.attach(later.req, later.res);
  await until(() => later.events().filter(e => e.event === 'alive').length >= 1);
  later.req.emit('close');
  assert.ok(feed.alive, 'a page is still there: the word goes on');
  p.req.emit('close');
  assert.equal(feed.alive, null, 'the last page left: the word stops');
  const said = p.events().filter(e => e.event === 'alive').length;
  await wait(80);
  assert.equal(p.events().filter(e => e.event === 'alive').length, said);
});

test('the period said by default is five seconds, and the word stops when every page is told to go', () => {
  const feed = new FaceFeed({ socketPath: path.join(os.tmpdir(), 'glass-face-alive2-' + process.pid + '.sock') });
  const p = page();
  feed.attach(p.req, p.res);
  assert.equal(JSON.parse(p.events().find(e => e.event === 'feed').data).alive, 5000);
  assert.ok(feed.alive);
  feed.stop();
  assert.equal(feed.alive, null);
});

// A page whose machine went takes nothing. What was written to it piled up
// in the plugin until the system gave up on the link, a quarter of an hour,
// with the frames' source held open for it all that time.
// What waits for each page is looked at once a period. The looks are made
// by the test here, with what waits set for each.
test('a page with more than the bound waiting, and no less a period later, two periods running, is let go; with the last one the frames\' source is closed', async () => {
  const socketPath = path.join(os.tmpdir(), 'glass-face-held-' + process.pid + '.sock');
  const d = await daemon(socketPath);
  const said = [];
  const feed = new FaceFeed({ socketPath, pendingMax: 1000, logger: { info(line) { said.push(line); }, warn() {} } });
  const there = page();
  const gone = page();
  [there, gone].forEach(function (p) { p.res.writableLength = 0; p.res.destroy = function () { this.destroyed = true; }; });
  feed.attach(there.req, there.res);
  feed.attach(gone.req, gone.res);
  await until(() => feed.status().frames);
  feed.look();
  gone.res.writableLength = 5000;
  feed.look();
  gone.res.writableLength = 5000;
  feed.look();
  assert.equal(feed.status().pages, 2, 'over the bound through one period: it may yet take it');
  gone.res.writableLength = 5020;
  feed.look();
  assert.equal(gone.res.destroyed, true, 'through two periods: the page is let go');
  assert.equal(feed.status().pages, 1, 'the page that takes what comes stays');
  assert.equal(there.res.destroyed, undefined);
  assert.ok(said.some(line => /a page left 5020 bytes waiting/.test(line)));
  const kept = gone.res.out.length;
  feed.push({ kind: 'state', state: { status: 'pause' } });
  feed.look();
  assert.equal(gone.res.out.length, kept, 'nothing more is written to it');
  assert.ok(there.res.out.indexOf('"status":"pause"') !== -1);
  there.res.writableLength = 2000;
  feed.look();
  feed.look();
  feed.look();
  assert.equal(feed.status().pages, 0);
  assert.equal(feed.alive, null, 'the last page let go: the word stops');
  await until(() => !feed.upstream && !feed.status().frames);
  await d.close();
});

// More than the bound waiting is not by itself a page that went: a long
// queue is more than the bound in one line.
test('a burst that is taken, a page that catches up however slowly, and one over the bound now and then are left alone', () => {
  const feed = new FaceFeed({ socketPath: path.join(os.tmpdir(), 'glass-face-none4-' + process.pid + '.sock'), pendingMax: 1000 });
  const p = page();
  p.res.destroy = function () { this.destroyed = true; };
  feed.attach(p.req, p.res);
  const looks = [
    // A long queue in one line, taken before the next look.
    0, 900000, 0,
    // Far behind, and less so at every look.
    9000, 8000, 7000, 6999, 5000, 1001, 0,
    // Over the bound and growing for one period, then under it, again and again.
    5000, 6000, 900, 5000, 6000, 900
  ];
  looks.forEach(function (waits) { p.res.writableLength = waits; feed.look(); });
  assert.equal(p.res.destroyed, undefined);
  assert.equal(feed.status().pages, 1);
  assert.equal(p.events().filter(e => e.event === 'alive').length, looks.length, 'the word at every look');
  p.req.emit('close');
});

// A queue of some thousands of tracks is more than the bound in one line,
// and more than the system's own buffers take at once: for a moment it
// waits in the plugin. That is a page being sent much, not a page that went.
test('over a real link a queue longer than the bound reaches a page whole, and the page is held', async () => {
  const items = [];
  for (let n = 0; n < 20000; n++) items.push({ title: 'Track ' + n, artist: 'An artist', album: 'An album', duration: 200, uri: 'music-library/NAS/Music/An artist/An album/' + n + ' - Track.flac', albumart: '/albumart?cacheid=123&web=An%20artist/An%20album/extralarge&path=%2FNAS%2FMusic%2FAn%20artist%2FAn%20album' });
  const line = JSON.stringify({ kind: 'queue', items });
  assert.ok(line.length > 4 * (1 << 20), 'a line of ' + line.length + ' bytes');
  const feed = new FaceFeed({ socketPath: path.join(os.tmpdir(), 'glass-face-none5-' + process.pid + '.sock'), aliveMs: 50, current() { return { queue: items }; } });
  let res = null;
  let waited = 0;
  const server = http.createServer(function (req, r) { res = r; feed.attach(req, r); waited = r.writableLength; });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  const client = net.connect(server.address().port, '127.0.0.1');
  let got = 0;
  client.on('data', function (chunk) { got += chunk.length; });
  client.on('error', function () {});
  client.write('GET /api/face/events HTTP/1.1\r\nHost: player\r\n\r\n');
  await until(() => got > line.length, 10000);
  assert.ok(waited > (1 << 20), 'more than the bound waited for the page as it opened: ' + waited);
  // Six looks on: the page is there.
  await wait(300);
  assert.equal(feed.status().pages, 1);
  assert.equal(res.destroyed, false);
  client.destroy();
  feed.stop();
  await new Promise(resolve => server.close(resolve));
});

// The same over real links, with the bound as it ships and a short period:
// two pages are sent the same lines, one reads and one reads nothing. For
// the one that reads nothing the system's own buffers fill, then what
// waits in the plugin grows with every line, where it grew without end
// before.
test('over a real link a page that reads is held, and one that reads nothing is let go', async () => {
  const said = [];
  const feed = new FaceFeed({ socketPath: path.join(os.tmpdir(), 'glass-face-none3-' + process.pid + '.sock'), aliveMs: 100, logger: { info(line) { said.push(line); }, warn() {} } });
  const responses = [];
  const server = http.createServer(function (req, res) { responses.push(res); feed.attach(req, res); });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  const ask = function (reads) {
    const client = net.connect(server.address().port, '127.0.0.1');
    client.on('error', function () {});
    if (reads) client.resume(); else client.pause();
    client.write('GET /api/face/events HTTP/1.1\r\nHost: player\r\n\r\n');
    return client;
  };
  const reader = ask(true);
  await until(() => feed.status().pages === 1);
  const sleeper = ask(false);
  await until(() => feed.status().pages === 2);
  const title = 'x'.repeat(65536);
  let lines = 0;
  // 64 KiB every other millisecond, 64 MiB at most: far more than the
  // system's own buffers take on any host.
  while (lines < 1024 && feed.status().pages === 2) {
    feed.push({ kind: 'state', state: { status: 'play', title } });
    lines += 1;
    await wait(2);
  }
  assert.equal(feed.status().pages, 1, 'the page that read nothing is let go');
  assert.equal(responses[1].destroyed, true, 'its link is closed');
  assert.equal(responses[0].destroyed, false, 'the page that reads is held');
  assert.ok(said.some(line => /a page left \d+ bytes waiting/.test(line)));
  // The reader alone, through a few more looks: still held.
  await wait(350);
  assert.equal(feed.status().pages, 1);
  reader.destroy();
  sleeper.destroy();
  feed.stop();
  await new Promise(resolve => server.close(resolve));
});
