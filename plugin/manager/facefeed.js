'use strict';
// The feed behind the Face tab: what a browser page needs live, as one
// server-sent event stream. The frames come from glass-serve's pages
// socket, one upstream connection shared by every page and opened only
// while a page is connected; the plugin's own lines (state, infinity,
// config, showing, queue) come from the plugin as it pushes them to
// displays.
//
// Events, as the page sees them:
//   event: hop      data: <the frames datagram, base64>
//   event: plugin   data: <a line of the plugin's, the JSON object with its kind>
//   event: feed     data: {"frames":bool} whether frames flow; as a page
//                         opens, also "alive": the period below
//   event: alive    data: {} a word every ALIVE_MS while a page is connected
// A page that connects gets the plugin's last config, the state as it
// stands now (the position moved on while the player plays), showing,
// infinity and queue first, so its first frame is not painted from nothing.
//
// The link checks that its other end is still there, each end its own way,
// since a stream only one end writes on cannot leave it to the system (a
// word on its way holds the system's own asks back). A player whose power
// went says no goodbye: the page is told how often a word comes at least,
// counts the silence and asks anew. A page whose machine went, or that
// sleeps, takes nothing: what waits for each page is looked at with every
// word, and a page is let go when more than PENDING_MAX has waited for it,
// and no less than a period before, for BEHIND_PERIODS running.

const http = require('http');

const RETRY_MIN_MS = 1000;
const RETRY_MAX_MS = 15000;
// A word at least this often to every page, said to the page as it opens.
const ALIVE_MS = 5000;
// What may wait for a page, written and not taken: some seven hundred
// frames of the largest kind, seconds of them. More than this is not by
// itself a page that went: a long queue is more in one line, and a page
// that is there takes it in a moment. So the bound is held over time: a
// page is let go when more than this waits for it at a look and no less
// than at the look before, this many periods running. A page that catches
// up, however slowly, is left alone; one that takes nothing, or falls ever
// further behind, would have all of it kept in memory without end.
const PENDING_MAX = 1 << 20;
const BEHIND_PERIODS = 2;

class FaceFeed {
  constructor(opts) {
    this.socketPath = opts.socketPath;
    this.logger = opts.logger || { info() {}, warn() {} };
    // What the plugin holds now, for a page that connects before any push:
    // `{ state, infinity, showing, queue }` as the channel keeps them.
    this.current = typeof opts.current === 'function' ? opts.current : function () { return {}; };
    // For tests: the period of the word and the bound on what a page leaves untaken.
    this.aliveMs = opts.aliveMs > 0 ? opts.aliveMs : ALIVE_MS;
    this.pendingMax = opts.pendingMax > 0 ? opts.pendingMax : PENDING_MAX;
    this.alive = null;
    // Per page: what waited for it at the last look, and for how many
    // periods running it has been over the bound without getting less.
    this.waits = new Map();
    this.clients = new Set();
    this.upstream = null;
    this.upstreamLive = false;
    this.retry = null;
    this.backoff = RETRY_MIN_MS;
    this.last = { picture: null, config: null, state: null, showing: null, infinity: null, queue: null, persist: null, views: null, weather: null, favourite: null, power: null, movie: null };
    this.hops = 0;
  }

  // A browser page connects: the headers of an event stream, the plugin's
  // last words, then everything as it comes.
  attach(req, res) {
    const self = this;
    res.writeHead(200, {
      'Content-Type': 'text/event-stream',
      'Cache-Control': 'no-cache',
      Connection: 'keep-alive',
      'X-Accel-Buffering': 'no'
    });
    res.write('retry: 2000\n\n');
    self.clients.add(res);
    var now = {};
    try { now = self.current() || {}; } catch (e) { /* nothing held */ }
    var opening = {
      config: self.last.config,
      state: now.state ? JSON.stringify({ kind: 'state', state: now.state }) : self.last.state,
      showing: self.last.showing || (now.showing ? JSON.stringify({ kind: 'showing', theme: now.showing.theme, meter: now.showing.meter }) : null),
      infinity: self.last.infinity || (now.infinity !== undefined && now.infinity !== null ? JSON.stringify({ kind: 'infinity', on: !!now.infinity }) : null),
      queue: self.last.queue || (Array.isArray(now.queue) ? JSON.stringify({ kind: 'queue', items: now.queue }) : null),
      persist: self.last.persist || (now.persist ? JSON.stringify(now.persist) : null),
      views: self.last.views,
      weather: self.last.weather || (now.weather ? JSON.stringify(now.weather) : null),
      favourite: self.last.favourite || (now.favourite ? JSON.stringify(now.favourite) : null),
      power: self.last.power || (now.power ? JSON.stringify(now.power) : null),
      movie: self.last.movie || (now.movie ? JSON.stringify(now.movie) : null),
      // The picture in turn as last told, so a page that opens mid-show starts on it.
      picture: self.last.picture
    };
    ['config', 'state', 'showing', 'infinity', 'queue', 'persist', 'views', 'weather', 'favourite', 'power', 'movie', 'picture'].forEach(function (kind) {
      if (opening[kind]) self.write(res, 'plugin', opening[kind]);
    });
    self.write(res, 'feed', JSON.stringify({ frames: self.upstreamLive, alive: self.aliveMs }));
    req.on('close', function () { self.gone(res); });
    if (self.clients.size && !self.alive) {
      self.alive = setInterval(function () { self.look(); }, self.aliveMs);
      if (self.alive.unref) self.alive.unref();
    }
    self.connect();
  }

  // A page left, or was let go: with the last one the word stops and the
  // upstream closes.
  gone(res) {
    this.waits.delete(res);
    if (!this.clients.delete(res)) return;
    if (this.clients.size) return;
    if (this.alive) { clearInterval(this.alive); this.alive = null; }
    this.disconnect();
  }

  // A line of the plugin's, the object a display would get over the
  // channel; the last of each kind is kept for the next page.
  push(message) {
    if (!message || typeof message !== 'object' || !message.kind) return;
    const line = JSON.stringify(message);
    if (Object.prototype.hasOwnProperty.call(this.last, message.kind)) this.last[message.kind] = line;
    for (const res of this.clients) this.write(res, 'plugin', line);
  }

  write(res, event, data) {
    try { res.write('event: ' + event + '\ndata: ' + data + '\n\n'); } catch (e) { /* the page is going */ }
  }

  // Once a period: a look at what waits for each page, then the word to
  // those that stay. A page that is let go and is there after all asks
  // again by itself, and starts from the last words.
  look() {
    for (const res of Array.from(this.clients)) {
      const waits = res.writableLength || 0;
      const was = this.waits.get(res);
      // A period counts when the page was over the bound at both its ends
      // and had no less waiting at the end than at the start.
      const behind = waits > this.pendingMax && was && was.bytes > this.pendingMax && waits >= was.bytes ? was.periods + 1 : 0;
      if (behind >= BEHIND_PERIODS) {
        this.logger.info('glass: face: a page left ' + waits + ' bytes waiting and took none of it in time, let go');
        try { res.destroy(); } catch (e) { /* gone already */ }
        this.gone(res);
        continue;
      }
      this.waits.set(res, { bytes: waits, periods: behind });
      this.write(res, 'alive', '{}');
    }
  }

  broadcast(event, data) {
    for (const res of this.clients) this.write(res, event, data);
  }

  // The upstream: glass-serve's pages socket, while a page is connected.
  connect() {
    const self = this;
    if (self.upstream || !self.clients.size) return;
    const req = http.request({ socketPath: self.socketPath, path: '/events', method: 'GET' }, function (res) {
      if (res.statusCode !== 200) {
        self.logger.warn('glass: face: the frames socket answered ' + res.statusCode);
        res.resume();
        return;
      }
      self.upstreamLive = true;
      self.backoff = RETRY_MIN_MS;
      self.broadcast('feed', JSON.stringify({ frames: true }));
      let pending = '';
      res.setEncoding('utf8');
      res.on('data', function (chunk) {
        pending += chunk;
        let at;
        while ((at = pending.indexOf('\n\n')) !== -1) {
          const block = pending.slice(0, at);
          pending = pending.slice(at + 2);
          block.split('\n').forEach(function (line) {
            if (line.indexOf('data: ') === 0) {
              self.hops++;
              self.broadcast('hop', line.slice(6));
            } else if (line.indexOf(':') === 0) {
              // A keepalive: pass it on, so a page that went away is found too.
              for (const client of self.clients) { try { client.write(': keepalive\n\n'); } catch (e) { /* going */ } }
            }
          });
        }
        if (pending.length > 65536) pending = '';
      });
      res.on('end', function () { self.lost('ended'); });
      res.on('error', function (err) { self.lost(err && err.message ? err.message : String(err)); });
    });
    req.on('error', function (err) { self.lost(err && err.code ? err.code : String(err)); });
    req.end();
    self.upstream = req;
  }

  lost(why) {
    const self = this;
    if (self.upstreamLive) self.logger.info('glass: face: frames socket ' + why);
    self.upstreamLive = false;
    self.upstream = null;
    if (!self.clients.size) return;
    self.broadcast('feed', JSON.stringify({ frames: false }));
    if (self.retry) clearTimeout(self.retry);
    self.retry = setTimeout(function () {
      self.retry = null;
      self.connect();
    }, self.backoff);
    if (self.retry.unref) self.retry.unref();
    self.backoff = Math.min(self.backoff * 2, RETRY_MAX_MS);
  }

  disconnect() {
    if (this.retry) { clearTimeout(this.retry); this.retry = null; }
    if (this.upstream) {
      try { this.upstream.destroy(); } catch (e) { /* already gone */ }
      this.upstream = null;
    }
    this.upstreamLive = false;
  }

  // Every page told to go, the upstream closed.
  stop() {
    for (const res of this.clients) { try { res.end(); } catch (e) { /* going */ } }
    this.clients.clear();
    this.waits.clear();
    if (this.alive) { clearInterval(this.alive); this.alive = null; }
    this.disconnect();
  }

  // For the status page: pages connected and whether frames flow.
  status() {
    return { pages: this.clients.size, frames: this.upstreamLive, hops: this.hops };
  }
}

module.exports = { FaceFeed };
