'use strict';
// The page script (face-page.js) as it ships, run with a browser's names
// stood in: a clock and timers the test moves, an event stream and a sound
// link the test speaks on, a player whose word about Play here the test
// sets, and the few elements a test names. The module is never brought.
const fs = require('fs');
const path = require('path');
const vm = require('vm');

const source = fs.readFileSync(path.join(__dirname, '..', '..', 'face-page.js'), 'utf8');
const nothing = function () {};

// An element as the page uses one: its classes, text and listeners.
function element(id, hidden) {
  const classes = new Set(hidden ? ['hidden'] : []);
  const listeners = {};
  return {
    id: id,
    textContent: '',
    value: '',
    style: {},
    classList: {
      toggle: function (name, on) { if (on === undefined ? !classes.has(name) : on) classes.add(name); else classes.delete(name); },
      contains: function (name) { return classes.has(name); },
      add: function (name) { classes.add(name); },
      remove: function (name) { classes.delete(name); }
    },
    addEventListener: function (name, fn) { listeners[name] = fn; },
    setAttribute: nothing,
    // A person's tap.
    press: function () { if (listeners.click) listeners.click({}); }
  };
}

// options.elements: the ids the document holds (none unless given; the
// Play here button and its slider begin hidden, as the pages write them).
// options.timeouts: the page's timeouts run by the test's clock (unless
// set none ever runs: a test of the stream alone needs none of them).
// options.player: the player's word about Play here as the page loads.
// options.module: a module stands in for the one a page brings. It takes
// the lines the page hands it (p.lines, in order) and does nothing else;
// what follows a module's load, the theme, is never answered.
function page(options) {
  options = options || {};
  // p.player is the player's word about Play here: undefined never answers,
  // 'away' is a player that cannot be reached, a number is that status from
  // something on the way, an object is the Manager's answer.
  const p = { now: 1700000000000, intervals: new Map(), timeouts: new Map(), streams: [], sockets: [], asks: 0, player: options.player, elements: {}, next: 1 };
  (options.elements || []).forEach(function (id) { p.elements[id] = element(id, id === 'btn-play-here' || id === 'play-here-gain'); });

  function EventSource(url) { this.url = url; this.listeners = {}; this.closed = false; this.onopen = null; this.onerror = null; p.streams.push(this); }
  EventSource.prototype.addEventListener = function (name, fn) { this.listeners[name] = fn; };
  EventSource.prototype.close = function () { this.closed = true; };
  // The stream opens, says an event, or fails, as a browser would tell the
  // page: only what the page listens for is told.
  EventSource.prototype.opens = function () { if (this.onopen) this.onopen({}); };
  EventSource.prototype.says = function (name, data) { if (this.listeners[name]) this.listeners[name]({ data: data }); };
  EventSource.prototype.fails = function () { if (this.onerror) this.onerror({}); };

  // The sound's link. A browser says a link's end some time after the page
  // closed it, or never for a dead one: here only when the test says so.
  function WebSocket(url) { this.url = url; this.readyState = 0; this.closedByPage = false; this.onopen = null; this.onmessage = null; this.onclose = null; this.onerror = null; p.sockets.push(this); }
  WebSocket.prototype.close = function () { this.closedByPage = true; if (this.readyState < 2) this.readyState = 2; };
  WebSocket.prototype.opens = function () { this.readyState = 1; if (this.onopen) this.onopen({}); };
  WebSocket.prototype.says = function (data) { if (this.onmessage) this.onmessage({ data: data }); };
  WebSocket.prototype.ends = function () { this.readyState = 3; if (this.onclose) this.onclose({}); };

  function AudioContext() { this.state = 'running'; this.currentTime = 0; this.destination = {}; }
  AudioContext.prototype.createGain = function () { return { gain: { value: 1 }, connect: nothing }; };
  AudioContext.prototype.resume = function () { this.state = 'running'; return Promise.resolve(); };
  AudioContext.prototype.suspend = function () { this.state = 'suspended'; return Promise.resolve(); };

  // The module's stand-in: memory the page writes a line into, and the
  // line taken as the page hands it over.
  p.lines = [];
  const held = new ArrayBuffer(1 << 16);
  const moduleExports = {
    memory: { buffer: held },
    alloc: function () { return 0; },
    free: nothing,
    answer_ptr: function () { return 0; },
    answer_len: function () { return 0; },
    event: function (ptr, len) { p.lines.push(Buffer.from(held, ptr, len).toString('utf8')); return 0; }
  };
  class RuntimeError extends Error {}
  const standInAssembly = {
    RuntimeError: RuntimeError,
    instantiate: function () { return Promise.resolve({ instance: { exports: moduleExports } }); }
  };
  const answered = function (body) {
    return Promise.resolve({ ok: true, status: 200, json: function () { return Promise.resolve(body); }, arrayBuffer: function () { return Promise.resolve(new ArrayBuffer(0)); } });
  };

  class PageDate extends Date { static now() { return p.now; } }
  const window = { addEventListener: nothing, AudioContext: AudioContext };
  const context = {
    window: window,
    document: { getElementById: function (id) { return p.elements[id] || null; }, addEventListener: nothing, hidden: false },
    navigator: {},
    location: { protocol: 'http:', host: 'player:5582', hostname: 'player' },
    EventSource: EventSource,
    WebSocket: WebSocket,
    Date: PageDate,
    setInterval: function (fn, ms) { const id = p.next++; p.intervals.set(id, { fn: fn, ms: ms, at: p.now + ms }); return id; },
    clearInterval: function (id) { p.intervals.delete(id); },
    setTimeout: function (fn, ms) { const id = p.next++; if (options.timeouts) p.timeouts.set(id, { fn: fn, at: p.now + (ms || 0) }); return id; },
    clearTimeout: function (id) { p.timeouts.delete(id); },
    requestAnimationFrame: function () { return p.next++; },
    cancelAnimationFrame: nothing,
    // The player's word about Play here as the test set it; every other
    // request is never answered: the module is not what is tested here.
    fetch: function (url) {
      if (options.module && String(url) === '/api/face/module') return answered({ module: 'glass', url: '/face/stand-in.wasm', theme: null });
      if (options.module && String(url) === '/face/stand-in.wasm') return answered(null);
      if (String(url) !== '/api/play-here' || p.player === undefined) return new Promise(nothing);
      p.asks++;
      const player = p.player;
      if (player === 'away') return Promise.reject(new TypeError('Failed to fetch'));
      if (typeof player === 'number') return Promise.resolve({ ok: false, status: player, json: function () { return Promise.reject(new Error('no body')); } });
      return Promise.resolve({ ok: true, status: 200, json: function () { return Promise.resolve(player); } });
    },
    TextEncoder: TextEncoder,
    TextDecoder: TextDecoder,
    atob: atob,
    console: console
  };
  if (options.module) context.WebAssembly = standInAssembly;
  vm.runInNewContext(source, context, { filename: 'face-page.js' });
  p.face = window.GlassFace;
  p.face.init({});
  // The clock moves on, a second at a time, and every timer that is due runs.
  p.pass = function (seconds) {
    for (let s = 0; s < seconds; s++) {
      p.now += 1000;
      for (const timer of Array.from(p.intervals.values())) {
        if (p.now >= timer.at) { timer.at = p.now + timer.ms; timer.fn(); }
      }
      for (const [id, timer] of Array.from(p.timeouts.entries())) {
        if (p.now >= timer.at && p.timeouts.delete(id)) timer.fn();
      }
    }
  };
  // What the page awaits (an answer of the player's, its reading) is done.
  p.settle = async function () {
    for (let n = 0; n < 5; n++) await new Promise(function (done) { setImmediate(done); });
  };
  p.live = function () { return p.streams.filter(function (s) { return !s.closed; }); };
  return p;
}

module.exports = { page };
