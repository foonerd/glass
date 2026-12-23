'use strict';

// The guided diagnosis: for the symptom a user names, the checks the
// Manager can run itself over facts it already has, the status sheet, the
// screen's facts, the release state and Glass's last lines in the journal.
// Every check is pure, facts in and a finding or nothing out, and stands
// for one cause the Troubleshooting page knows. A finding names its check,
// its kind (a likely cause, something worth knowing, or a thing checked
// and found right), the string that says it with the values to fill in,
// and the Manager's tab where it is set, when there is one.

const SYMPTOMS = ['no-meters', 'not-moving', 'restarts', 'touch', 'screen', 'artwork', 'remotes', 'face', 'look', 'forecast', 'browse', 'play-here', 'movie', 'slow', 'other'];
const graphicsFault = require('./graphics').fault;
// How long a forecast reading holds, in seconds: the forecast's own word.
const STALE_S = require('./weather').STALE_MS / 1000;
// From how far a remote's clock is said to differ from the player's: the
// sheet's own word, so the row and the check agree.
const REMOTE_CLOCK_S = require('./sheetfacts').REMOTE_CLOCK_S;

// A size as the sheet writes it, `1280x720`, as numbers; null for anything else.
function sizeOf(text) {
  const m = /^(\d+)x(\d+)$/.exec(String(text || '').trim());
  return m ? { w: parseInt(m[1], 10), h: parseInt(m[2], 10) } : null;
}

// A segment's shape as the lite says it, in words: `44100 Hz, 16-bit, 2 ch`.
function shapeOf(segment) {
  if (!segment) return '-';
  return segment.rate + ' Hz, ' + segment.bits + '-bit, ' + segment.channels + ' ch' + (segment.capped ? ' (capped)' : '') + (segment.one_bit ? ' (DSD)' : '');
}

const cause = (check, key, fill, go) => ({ check, kind: 'cause', key, with: fill || {}, go: go || null });
const note = (check, key, fill, go) => ({ check, kind: 'note', key, with: fill || {}, go: go || null });
const ok = (check, key, fill) => ({ check, kind: 'ok', key, with: fill || {}, go: null });

// A journal line's time: the short-iso stamp it opens with.
function lineTime(line) {
  const m = /^(\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2})([+-]\d{2}):?(\d{2})/.exec(String(line));
  return m ? Date.parse(m[1] + m[2] + ':' + m[3]) : NaN;
}

// Glass's lines since the backend last started: what an earlier run said
// is no evidence about this one.
function linesOfThisRun(f) {
  const up = Number(f.status && f.status.sheet && f.status.sheet.player && f.status.sheet.player.backendUptimeS);
  const since = f.now && up >= 0 ? f.now - up * 1000 : NaN;
  return (f.log || []).filter(function (line) {
    const at = lineTime(line);
    return isNaN(since) || isNaN(at) || at >= since - 1000;
  });
}

const playing = (f) => f.status.channel && f.status.channel.status === 'play';

// The PCM a switch of Volumio's own outputs sends the sound to, where the
// sound path says that it does not lead to the tap (manager/soundpath.js);
// null otherwise, and from a Manager that says nothing of the path.
function switchedAway(f) {
  const p = f.status.soundPath;
  return p && p.route === 'away' && p.switch && p.switch.target ? p.switch.target : null;
}
const megabytes = (bytes) => Math.round(bytes / 1048576);

const CHECKS = [
  // ---- for every symptom ---------------------------------------------
  {
    id: 'release', symptoms: SYMPTOMS,
    run(f) {
      const u = f.update;
      if (!u || !u.latest || !u.latest.version) return null;
      return u.available ? note('release', 'DIAG_RELEASE_NEWER', { current: u.current, latest: u.latest.version }, 'system')
        : ok('release', 'DIAG_RELEASE_CURRENT', { current: u.current });
    }
  },
  {
    // The last upgrade of Glass that took left glass-evo where it was:
    // the release that goes with the new Glass could not be brought along
    // (not reachable, not checking out, a misfit). The pair still works
    // by the least; Update on the System tab brings it. Worth knowing
    // under every symptom.
    id: 'evo-stayed', symptoms: SYMPTOMS,
    run(f) {
      const last = f.update && f.update.last;
      if (!last || last.phase !== 'done' || !last.ok || !last.evo || !last.evo.stayed) return null;
      return note('evo-stayed', 'DIAG_EVO_STAYED', { glass: last.to, version: last.evo.stayed, reason: last.evo.reason || '-' }, 'system');
    }
  },
  {
    id: 'legacy', symptoms: SYMPTOMS,
    run(f) { return f.status.legacy ? cause('legacy', 'DIAG_LEGACY_ON') : null; }
  },
  {
    id: 'binary', symptoms: SYMPTOMS,
    run(f) { return f.status.binary === false ? cause('binary', 'DIAG_NO_BINARY', { arch: f.status.arch || '?' }) : null; }
  },
  {
    id: 'disk', symptoms: SYMPTOMS,
    run(f) {
      const free = f.status.diskFree;
      return typeof free === 'number' && free < 100 * 1048576 ? cause('disk', 'DIAG_DISK_FULL', { mb: megabytes(free) }) : null;
    }
  },
  {
    id: 'journal', symptoms: SYMPTOMS,
    run(f) {
      const house = f.status.sheet && f.status.sheet.housekeeping;
      const problems = house && Array.isArray(house.problems) ? house.problems : [];
      return problems.length ? note('journal', 'DIAG_JOURNAL_PROBLEMS', { lines: problems.join('\n') }, 'system') : null;
    }
  },

  // ---- the meters never appear ----------------------------------------
  {
    id: 'output', symptoms: ['no-meters'],
    run(f) { return f.status.headless ? cause('output', 'DIAG_HEADLESS') : null; }
  },
  {
    id: 'playing', symptoms: ['no-meters', 'not-moving'],
    run(f) {
      const status = (f.status.channel && f.status.channel.status) || '?';
      return playing(f) ? ok('playing', 'DIAG_PLAYING') : cause('playing', 'DIAG_NOT_PLAYING', { status, timeout: f.status.timeout });
    }
  },
  {
    id: 'somewhere', symptoms: ['no-meters', 'restarts', 'screen'],
    run(f) {
      const sc = f.screen;
      if (!sc || !sc.fact || !sc.now) return null;
      // Where glass-evo holds the screen the kiosk is not meant to run: its
      // unit standing as failed (a take before 0.8.18 left it so) is no cause.
      const evo = !!(sc.owner && sc.owner.owner === 'glass-evo');
      if (sc.fact.kiosk === 'failed' && !evo) return cause('somewhere', 'DIAG_KIOSK_FAILED');
      if (sc.now.wouldDraw || (sc.now.display && sc.now.display.running)) return null;
      return !sc.fact.panel && !sc.fact.xserver ? cause('somewhere', 'DIAG_NO_PANEL') : cause('somewhere', 'DIAG_KIOSK_ON_ITS_WAY', { kiosk: sc.fact.kiosk || '?' });
    }
  },
  {
    id: 'display', symptoms: ['no-meters'],
    run(f) {
      if (!playing(f) || f.status.headless) return null;
      return f.status.running ? ok('display', 'DIAG_DISPLAY_UP') : note('display', 'DIAG_DISPLAY_NOT_UP', { timeout: f.status.timeout });
    }
  },
  {
    id: 'deaths', symptoms: ['no-meters', 'restarts'],
    run(f) {
      const lines = linesOfThisRun(f);
      if (lines.some((l) => /missing or is the wrong CPU/.test(l))) return cause('deaths', 'DIAG_LOG_WRONG_BINARY', { arch: f.status.arch || '?' });
      // A window that would not open, in the display's own words: SDL's
      // for a driver or a window it could not have, or the display's for
      // a player with nothing to draw on. The line that sums a death up
      // repeats them and is not counted twice.
      const window = lines.filter((l) => !/the display did not run/.test(l) &&
        /glass: (SDL error: |x11 not available|wayland not available|kmsdrm not available|No available video device|no screen to draw on)/.test(l));
      if (window.length) return cause('deaths', 'DIAG_LOG_NO_WINDOW', { count: window.length, last: window[window.length - 1].replace(/^.*?glass:\s*/, '') });
      const died = lines.filter((l) => /the display died \d+ s after launch/.test(l));
      if (died.length) return cause('deaths', 'DIAG_LOG_DIED', { count: died.length, last: died[died.length - 1].replace(/^.*?glass:\s*/, '') }, 'system');
      return ok('deaths', 'DIAG_LOG_NO_DEATHS', { lines: lines.length });
    }
  },

  {
    // Whether the system's graphics can draw on a screen of the display's
    // own (the Manager's check: the display's probe, the kiosk's X log).
    id: 'graphics', symptoms: ['no-meters', 'restarts', 'screen'],
    run(f) {
      const g = f.screen && f.screen.graphics;
      if (!g || !g.asked) return null;
      if (g.applies && g.ok === false) {
        // The system faults the Troubleshooting page knows, each with its cure, before the plain verdict.
        const which = graphicsFault(g);
        if (which === 'no-gpu') return cause('graphics', 'DIAG_GRAPHICS_NO_GPU', { driver: g.driver, reason: g.reason }, 'screen');
        if (which === 'no-right') return cause('graphics', 'DIAG_GRAPHICS_NO_RIGHT', { reason: g.reason }, 'screen');
        if (which === 'mesa') {
          const parts = Object.keys(g.mesa.versions).map(function (k) { return k + ' ' + g.mesa.versions[k]; }).join(', ');
          return cause('graphics', 'DIAG_GRAPHICS_MESA', { reason: g.reason, parts: parts }, 'screen');
        }
        return cause('graphics', 'DIAG_GRAPHICS_BROKEN', { reason: g.reason }, 'screen');
      }
      if (g.x && g.x.state === 'software') return note('graphics', 'DIAG_GRAPHICS_X_SOFTWARE', { detail: g.x.detail });
      if (g.applies && g.ok && g.software) return note('graphics', 'DIAG_GRAPHICS_SOFTWARE', { renderer: g.renderer });
      return g.applies && g.ok ? ok('graphics', 'DIAG_GRAPHICS_OK', { reason: g.reason }) : null;
    }
  },

  // ---- the meters show but do not move ---------------------------------
  {
    // The tap in the sound path, as the player's ALSA file has it. Where a
    // switch of Volumio's own outputs stands above it and sends the sound
    // away, that is said here while nothing plays; while the player plays,
    // the check that follows says it as the cause.
    id: 'tap', symptoms: ['not-moving', 'remotes'],
    run(f) {
      const audio = f.status.sheet && f.status.sheet.audio;
      if (!audio) return null;
      if (!audio.tapInChain) return cause('tap', 'DIAG_TAP_OUT');
      const to = switchedAway(f);
      if (to && !playing(f)) return note('tap', 'DIAG_TAP_PASSED', { target: to });
      return ok('tap', 'DIAG_TAP_IN');
    }
  },
  {
    // Measured, or why not: the sound passes the tap and the measuring
    // has stopped (a fault of Glass, a new stream brings it back); it
    // passes in a format the tap does not measure; Volumio's own outputs
    // switch it away above the tap; or it reaches the card below the tap.
    id: 'measured', symptoms: ['not-moving', 'remotes'],
    run(f) {
      if (!playing(f)) return null;
      if (f.status.measured) return ok('measured', 'DIAG_MEASURED');
      const m = f.status.measuring || {};
      if (m.state === 'stopped') return cause('measured', 'DIAG_MEASURING_STOPPED');
      if (m.state === 'format') return cause('measured', 'DIAG_FORMAT_NOT_MEASURED', { format: m.format || '?' });
      if (m.state === 'elsewhere') return cause('measured', 'DIAG_PLAYS_ELSEWHERE', { target: m.to || '?' });
      return cause('measured', 'DIAG_NOT_MEASURED', { service: (f.status.channel && f.status.channel.service) || '?' });
    }
  },

  // ---- touch and the controls ------------------------------------------
  {
    id: 'interactive', symptoms: ['touch'],
    run(f) {
      const mode = f.status.interactive;
      if (mode === 'off') return cause('interactive', 'DIAG_INTERACTIVE_OFF', {}, 'system');
      if (mode === 'theme') return note('interactive', 'DIAG_INTERACTIVE_THEME', {}, 'system');
      return mode === 'on' ? ok('interactive', 'DIAG_INTERACTIVE_ON') : null;
    }
  },
  {
    id: 'pointing', symptoms: ['touch'],
    run(f) {
      const inputs = f.screen && f.screen.probe && f.screen.probe.inputs;
      if (!inputs) return null;
      const found = (inputs.touch || []).concat(inputs.mice || []);
      return found.length ? ok('pointing', 'DIAG_POINTING', { names: found.map((d) => d.name).join(', ') }) : cause('pointing', 'DIAG_NO_POINTING');
    }
  },
  {
    id: 'touch-map', symptoms: ['touch'],
    run(f) {
      const sc = f.screen;
      if (!sc || !sc.touch) return null;
      if (!sc.free) return note('touch-map', 'DIAG_TOUCH_UNDER_KIOSK');
      const c = sc.touch.calibration || {};
      if (c.state === 'failed') return cause('touch-map', 'DIAG_CALIBRATION_FAILED', {}, 'screen');
      return note('touch-map', sc.touch.mapping === 'auto' ? 'DIAG_TOUCH_MAP_AUTO' : 'DIAG_TOUCH_MAP_SET', { mapping: sc.touch.mapping }, 'screen');
    }
  },
  {
    id: 'channel', symptoms: ['touch', 'browse'],
    run(f) {
      if (!f.status.running || !f.status.channel) return null;
      return f.status.channel.clients > 0 ? ok('channel', 'DIAG_CHANNEL_UP') : cause('channel', 'DIAG_CHANNEL_DOWN');
    }
  },

  // ---- the picture on the screen ---------------------------------------
  {
    id: 'panel-power', symptoms: ['screen', 'no-meters', 'face'],
    run(f) {
      const p = f.power;
      if (!p || !p.display) return null;
      if (p.power !== 'off') {
        // On, and dimmed while the player stands still: as set, worth knowing.
        const i = p.idle;
        if (i && i.on && i.dimmed) return note('panel-power', 'DIAG_PANEL_DIMMED', { level: i.level === null ? '-' : i.level, max: p.maxBrightness === null ? '?' : p.maxBrightness, bright: i.bright === null ? '-' : i.bright }, 'screen');
        return null;
      }
      return p.by === 'dark' ? cause('panel-power', 'DIAG_PANEL_DARK', {}, 'screen')
        : cause('panel-power', 'DIAG_PANEL_OFF', { by: p.by || '-' }, 'screen');
    }
  },
  {
    id: 'backdrop', symptoms: ['screen', 'artwork'],
    run(f) {
      const d = f.display;
      if (!d) return null;
      const theme = sizeOf(f.status.themeSize);
      const screenSize = f.status.sheet && f.status.sheet.screen && f.status.sheet.screen.size;
      const screen = sizeOf(screenSize);
      // A theme at a share of its size is smaller than the screen by its own
      // choice, whatever the sizes. Otherwise both sizes are needed: fitted,
      // a theme of another shape leaves bars; as it is, a smaller one leaves
      // a band. A player drawing on the screen itself reports no size from
      // X, and the check says nothing.
      let bare;
      if (d.scale) bare = true;
      else if (!theme || !screen) return null;
      else bare = d.fit ? Math.abs(theme.w * screen.h - theme.h * screen.w) > screen.w * screen.h / 100 : theme.w < screen.w || theme.h < screen.h;
      if (!bare) return null;
      return d.backdrop ? ok('backdrop', 'DIAG_BACKDROP_ON')
        : note('backdrop', 'DIAG_BACKDROP_OFF', { theme: f.status.themeSize || '-', screen: screenSize || '-' }, 'artwork');
    }
  },
  {
    // The theme sits on the screen by the Display section's own setting:
    // fitted inset by margins, at a share at its place off the edges, or at
    // a set position. Said, so a report carries it and a likeness that
    // disagrees has its cause named; nothing where the theme fills the
    // screen or stands centred at its own size.
    id: 'placement', symptoms: ['look', 'screen'],
    run(f) {
      const d = f.display;
      if (!d) return null;
      const m = d.margin || {};
      const margins = ['top', 'right', 'bottom', 'left'].map((e) => m[e] || 0);
      const off = margins.some((v) => v > 0);
      if (d.position === 'manual') return ok('placement', 'DIAG_PLACEMENT_AT', { x: d.x || 0, y: d.y || 0 });
      if (d.fit) return off ? ok('placement', 'DIAG_PLACEMENT_FIT', { margins: margins.join('/') }) : null;
      const place = String(d.place || 'center').toLowerCase();
      if (!d.scale && !off && place === 'center') return null;
      return ok('placement', 'DIAG_PLACEMENT_PLACED', { scale: d.scale || 100, place: 'MANAGER_PLACE_' + place.toUpperCase().replace(/-/g, '_'), margins: margins.join('/') });
    }
  },
  {
    // The X server brought up for the face standing while no register
    // names glass-evo: a leftover of an uninstall before 0.10.51. The
    // plugin's start heals it; where it has, the register says so.
    id: 'leftover-x', symptoms: ['screen', 'face'],
    run(f) {
      const sc = f.screen;
      if (!sc) return null;
      const register = sc.owner && sc.owner.register;
      if (register && register.leftoverAt) return ok('leftover-x', 'DIAG_LEFTOVER_HEALED', { when: register.leftoverAt });
      const ownX = !!(sc.fact && sc.fact.ownX);
      const evoOwns = !!(register && register.owner === 'glass-evo' && !register.gaveBackAt);
      if (ownX && !evoOwns) return cause('leftover-x', 'DIAG_LEFTOVER_X', {}, 'screen');
      return null;
    }
  },
  {
    // The Display Configuration plugin's files for the X server (a touch
    // matrix, a resolution) stay under /etc/X11 and apply to the X server
    // Glass brings up for itself; with the plugin off they are nobody's.
    id: 'x-confs-left', symptoms: ['screen', 'touch'],
    run(f) {
      const sc = f.screen;
      if (!sc || !sc.probe || !sc.probe.holders) return null;
      const h = sc.probe.holders;
      const confs = Array.isArray(h.displayConfigurationConfs) ? h.displayConfigurationConfs : [];
      const ownX = !!(sc.fact && sc.fact.ownX);
      if (ownX && confs.length && !h.displayConfiguration) return note('x-confs-left', 'DIAG_X_CONFS_LEFT', { files: confs.join(', ') }, 'screen');
      return null;
    }
  },
  {
    id: 'whose', symptoms: ['screen'],
    run(f) {
      if (!f.screen) return null;
      return f.screen.free ? ok('whose', 'DIAG_SCREEN_GLASS') : note('whose', 'DIAG_SCREEN_KIOSK', {}, 'screen');
    }
  },
  {
    id: 'rotation', symptoms: ['screen', 'touch'],
    run(f) {
      const sc = f.screen;
      if (!sc || !sc.free || !sc.probe || !sc.probe.suggestion) return null;
      const suggested = sc.probe.suggestion.rotation || 0;
      const rotation = sc.rotation || 0;
      if (rotation === suggested) return ok('rotation', 'DIAG_ROTATION_AS_SUGGESTED', { rotation });
      const fill = { rotation, suggested, panel: sc.probe.suggestion.panel || '?' };
      return rotation === 0 ? cause('rotation', 'DIAG_ROTATION_PORTRAIT', fill, 'screen') : note('rotation', 'DIAG_ROTATION_DIFFERS', fill, 'screen');
    }
  },
  {
    id: 'size', symptoms: ['screen', 'slow'],
    run(f) {
      const screen = f.status.sheet && f.status.sheet.screen && f.status.sheet.screen.size;
      const theme = f.status.themeSize;
      if (!screen || !theme || screen === theme) return null;
      return note('size', 'DIAG_THEME_SIZE', { theme, screen }, 'artwork');
    }
  },

  // ---- pictures --------------------------------------------------------
  {
    id: 'fanart', symptoms: ['artwork', 'slow'],
    run(f) {
      const a = f.status.artwork;
      if (!a) return null;
      if (f.symptom === 'slow') return a.enabled ? note('fanart', 'DIAG_FANART_COSTS', {}, 'artwork') : null;
      return a.enabled ? ok('fanart', 'DIAG_FANART_ON') : cause('fanart', 'DIAG_FANART_OFF', {}, 'artwork');
    }
  },
  {
    id: 'places', symptoms: ['artwork'],
    run() { return note('places', 'DIAG_ARTWORK_PLACES'); }
  },

  // ---- remote displays, the Face, Anymote ------------------------------
  {
    id: 'serving', symptoms: ['remotes'],
    run(f) {
      const r = f.status.remotes;
      if (!r) return null;
      if (!r.enabled) return note('serving', 'DIAG_SERVING_OFF', {}, 'remotes');
      if (!r.serving || r.problem) return cause('serving', 'DIAG_SERVING_DOWN', { problem: r.problem || '-' }, 'remotes');
      return ok('serving', 'DIAG_SERVING', { frames: r.ports.frames, channel: r.ports.channel });
    }
  },
  {
    id: 'receiving', symptoms: ['remotes'],
    run(f) {
      const r = f.status.remotes;
      if (!r || !r.enabled || !r.serving) return null;
      if (r.connected === 0) return note('receiving', 'DIAG_NO_REMOTES', {}, 'remotes');
      return r.receiving < r.connected ? cause('receiving', 'DIAG_NOT_RECEIVING', { connected: r.connected, receiving: r.receiving, port: r.ports.frames }, 'remotes')
        : ok('receiving', 'DIAG_RECEIVING', { connected: r.connected });
    }
  },
  {
    // A display lets go of a forecast by its own clock, at the moment the
    // player said the reading ends: a remote whose clock is not the
    // player's does so that much early or late. The remote whose clock is
    // furthest off is named, from five minutes.
    id: 'remote-clock', symptoms: ['remotes', 'forecast'],
    run(f) {
      const said = (Array.isArray(f.status.remoteList) ? f.status.remoteList : []).filter(function (r) { return typeof r.clockAheadS === 'number'; });
      if (!said.length) return null;
      const worst = said.reduce(function (a, b) { return Math.abs(b.clockAheadS) > Math.abs(a.clockAheadS) ? b : a; });
      const minutes = Math.round(Math.abs(worst.clockAheadS) / 60);
      if (Math.abs(worst.clockAheadS) < REMOTE_CLOCK_S) return ok('remote-clock', 'DIAG_REMOTE_CLOCKS', { remotes: said.length });
      return worst.clockAheadS > 0 ? cause('remote-clock', 'DIAG_REMOTE_CLOCK_AHEAD', { name: worst.name, minutes, hours: STALE_S / 3600 })
        : note('remote-clock', 'DIAG_REMOTE_CLOCK_BEHIND', { name: worst.name, minutes });
    }
  },
  {
    id: 'face', symptoms: ['remotes'],
    run(f) {
      const face = f.status.face;
      if (!face || !face.pages) return null;
      if (face.frames) return ok('face', 'DIAG_FACE_FRAMES', { pages: face.pages });
      return playing(f) && f.status.measured ? cause('face', 'DIAG_FACE_NO_FRAMES') : note('face', 'DIAG_FACE_RESTS');
    }
  },

  // ---- it is slow ------------------------------------------------------
  {
    id: 'governed', symptoms: ['slow', 'restarts'],
    run(f) {
      const p = f.status.performance;
      const rate = f.status.showing && f.status.showing.rate;
      if (!p || !p.values || !rate || !f.status.running) return null;
      return rate < p.values.frameRate ? cause('governed', 'DIAG_GOVERNED', { rate, set: p.values.frameRate }, 'system') : null;
    }
  },
  {
    id: 'rate', symptoms: ['slow'],
    run(f) {
      const p = f.status.performance;
      if (!p || !p.values || !p.profiles || !p.profiles[p.auto]) return null;
      const suits = p.profiles[p.auto].frameRate;
      const board = (p.board && p.board.model) || '?';
      return p.values.frameRate > suits ? note('rate', 'DIAG_RATE_ABOVE_BOARD', { rate: p.values.frameRate, suits, board }, 'system')
        : ok('rate', 'DIAG_RATE_SUITS', { rate: p.values.frameRate, board });
    }
  },

  // ---- glass-evo: the face, the look panel, the forecast ----------------
  // The facts are the status sheet's glass-evo section (sheetfacts.evo) and
  // the theme's own fonts; a sheet without them, a Glass before 0.9.6 or a
  // read that failed, says nothing here.
  {
    id: 'evo-component', symptoms: ['face', 'look', 'forecast', 'browse', 'remotes', 'other'],
    run(f) {
      const e = f.status.evo;
      if (!e) return null;
      if (!e.component) return cause('evo-component', 'DIAG_EVO_NOT_INSTALLED', {}, 'system');
      if (e.outdated) return cause('evo-component', 'DIAG_EVO_OUTDATED', { version: e.component.version, least: e.least || '?' }, 'system');
      if (!e.component.available) return cause('evo-component', 'DIAG_EVO_NO_BINARY', { version: e.component.version, arch: f.status.arch || '?' }, 'system');
      return ok('evo-component', 'DIAG_EVO_COMPONENT', { version: e.component.version });
    }
  },
  {
    id: 'evo-owner', symptoms: ['face', 'forecast'],
    run(f) {
      const e = f.status.evo;
      if (!e || !e.component) return null;
      return e.owner === 'glass-evo' ? ok('evo-owner', 'DIAG_EVO_OWNS') : cause('evo-owner', 'DIAG_EVO_KIOSK_OWNS', {}, 'screen');
    }
  },
  {
    // The display that runs where glass-evo owns the screen: started after
    // the component's install, and with the component's binary.
    id: 'evo-display', symptoms: ['face', 'look', 'forecast', 'restarts', 'other'],
    run(f) {
      const e = f.status.evo;
      if (!e || !e.component || e.owner !== 'glass-evo' || !e.displayStartedAt) return null;
      if (e.displayOlder) return cause('evo-display', 'DIAG_EVO_DISPLAY_OLDER', { version: e.component.version }, 'screen');
      if (!e.displayBinary) return cause('evo-display', 'DIAG_EVO_GLASS_BINARY', {}, 'screen');
      return ok('evo-display', 'DIAG_EVO_DISPLAY_FACE', { version: e.component.version });
    }
  },
  {
    // The module the views and the look panel draw with: the component's,
    // present, and in this page the installed one.
    id: 'evo-module', symptoms: ['look', 'remotes', 'browse'],
    run(f) {
      const e = f.status.evo;
      if (!e || !e.component || !e.views) return null;
      if (e.views.mode === 'face' && !e.views.has) return cause('evo-module', 'DIAG_EVO_NO_MODULE', { version: e.component.version }, 'system');
      if (!e.views.face) return note('evo-module', 'DIAG_EVO_VIEWS_THEME_ALONE', {}, 'screen');
      const page = f.page && f.page.module;
      if (page && page !== e.component.version) return cause('evo-module', 'DIAG_EVO_MODULE_STALE', { page, installed: e.component.version });
      return ok('evo-module', 'DIAG_EVO_MODULE', { version: e.views.version || e.component.version });
    }
  },
  {
    id: 'evo-look', symptoms: ['face', 'look'],
    run(f) {
      const e = f.status.evo;
      if (!e || !e.component || !e.look) return null;
      const l = e.look;
      if (l.source === 'missing') return cause('evo-look', 'DIAG_EVO_LOOK_MISSING', { name: l.name }, 'screen');
      if (l.themeBrings) return note('evo-look', 'DIAG_EVO_THEME_LOOK', { folder: l.themeFolder || '?' }, 'screen');
      return l.name ? ok('evo-look', 'DIAG_EVO_LOOK', { name: l.name }) : ok('evo-look', 'DIAG_EVO_LOOK_BUILTIN');
    }
  },
  {
    id: 'evo-picture', symptoms: ['face', 'look'],
    run(f) {
      const e = f.status.evo;
      if (!e || !e.component || !e.picture) return null;
      if (!e.picture.found) return cause('evo-picture', 'DIAG_EVO_PICTURE_MISSING', { name: e.picture.name }, 'screen');
      // The pictures in turn with one picture alone in the folder: nothing turns.
      if (e.slide && e.slide.on && typeof e.slide.count === 'number' && e.slide.count < 2) return note('evo-picture', 'DIAG_EVO_PICTURE_ALONE', { name: e.picture.name }, 'screen');
      return ok('evo-picture', 'DIAG_EVO_PICTURE', { name: e.picture.name });
    }
  },
  {
    // The More sheet's arrows step the meters of the theme on show and that
    // theme has one meter: a touch on them changes nothing, by design.
    // Worth saying to a user puzzled by arrows that seem dead, with where
    // the choice is.
    id: 'evo-arrows', symptoms: ['touch', 'face', 'look'],
    run(f) {
      const e = f.status.evo;
      if (!e || !e.component || e.buttons === false || e.arrows !== 'meters' || e.meters !== 1) return null;
      return note('evo-arrows', 'DIAG_EVO_ARROWS_ONE', { theme: f.status.activeTheme || '' }, 'screen');
    }
  },
  {
    // The spectrum of the theme on show has sections of different numbers
    // of bars, and each shows its own. Worth saying to a user who brought
    // in a theme written before a section followed its own number and sees
    // fewer bars than it showed, with where that is put back.
    id: 'bars-differ', symptoms: ['look', 'other'],
    run(f) {
      const b = f.status.bars;
      if (!b || !b.differ) return null;
      return note('bars-differ', 'DIAG_BARS_DIFFER', { theme: f.status.activeTheme || '', min: b.min, max: b.max, to: b.measured }, 'themes');
    }
  },
  {
    // Themes whose numbers the one-time correction could not bring in line
    // when this version first started: their spectrum may show fewer bars
    // than it did, and the theme's card tries again.
    id: 'bars-uncorrected', symptoms: ['look', 'other'],
    run(f) {
      const b = f.status.bars;
      if (!b || !b.uncorrected || !b.uncorrected.length) return null;
      return note('bars-uncorrected', 'DIAG_BARS_UNCORRECTED', { themes: b.uncorrected.join(', ') }, 'themes');
    }
  },
  {
    // The burn-in guard is on: the clock, the date and the forecast shift
    // by a few pixels every few minutes by design. Worth saying to a user
    // puzzled by the movement, with where the switch is.
    id: 'evo-guard', symptoms: ['face', 'look'],
    run(f) {
      const e = f.status.evo;
      if (!e || !e.component || !e.guard || !e.guard.on) return null;
      return note('evo-guard', 'DIAG_EVO_GUARD', { px: e.guard.px, n: e.guard.every }, 'screen');
    }
  },
  {
    id: 'evo-skies', symptoms: ['face', 'look', 'forecast'],
    run(f) {
      const e = f.status.evo;
      const names = e && e.look && e.look.unknownSkies;
      return names && names.length ? note('evo-skies', 'DIAG_EVO_SKIES_UNKNOWN', { names: names.join(', ') }) : null;
    }
  },
  {
    // Play here, the player's sound to a page: off, said and no more; on,
    // the lite missing from the build, the lite's own fault, no live audio
    // ring of the tap while the player plays (Volumio's own outputs switch
    // the sound away above the tap; or the tap not in the chain, or its
    // snippet without `audio 1`), a one-bit stream, every slot taken; else
    // the sound served, as the lite says it.
    id: 'play-here', symptoms: ['play-here', 'other'],
    run(f) {
      const p = f.status.playHere;
      if (!p) return null;
      if (!p.on) return note('play-here', 'DIAG_PLAY_HERE_OFF', {}, 'system');
      if (!p.available) return cause('play-here', 'DIAG_PLAY_HERE_MISSING', {}, 'system');
      if (p.error) return cause('play-here', 'DIAG_PLAY_HERE_LITE', { error: p.error }, 'system');
      const playing = !!(f.status.channel && f.status.channel.status === 'play');
      const ring = (f.status.rings || []).some((r) => r.audio && r.tag === 'glass' && r.live);
      const to = switchedAway(f);
      if (playing && !ring && to) return cause('play-here', 'DIAG_PLAY_HERE_ELSEWHERE', { target: to }, null);
      if (playing && !ring) return cause('play-here', 'DIAG_PLAY_HERE_NO_RING', {}, 'system');
      if (p.segment && p.segment.one_bit) return note('play-here', 'DIAG_PLAY_HERE_DSD', {}, null);
      if (p.running && p.listeners >= p.max) return note('play-here', 'DIAG_PLAY_HERE_FULL', { max: p.max }, null);
      if (p.running && p.segment) return ok('play-here', 'DIAG_PLAY_HERE_OK', { listeners: p.listeners, shape: shapeOf(p.segment) });
      return null;
    }
  },
  {
    // The theme on show cannot be drawn, so the display is not started and
    // the kiosk keeps the screen: the cause wherever the meters are missed.
    id: 'theme-missing', symptoms: ['no-meters', 'screen', 'other'],
    run(f) {
      const m = f.status.themeMissing;
      if (!m || !m.why) return null;
      const keys = {
        'none': 'DIAG_THEME_MISSING_NONE',
        'not-installed': 'DIAG_THEME_MISSING_NOT_INSTALLED',
        'no-meters-file': 'DIAG_THEME_MISSING_NO_METERS_FILE',
        'no-meters': 'DIAG_THEME_MISSING_NO_METERS',
        'meter-unknown': 'DIAG_THEME_MISSING_METER_UNKNOWN'
      };
      const key = keys[m.why];
      if (!key) return null;
      return cause('theme-missing', key, { theme: m.theme || '-', meter: m.meter || '-' }, 'themes');
    }
  },
  {
    // The theme on show names files that are not there: a cause where the
    // display cannot do without them, a note where it does (a field's
    // font, a knob's picture).
    id: 'theme-files', symptoms: ['no-meters', 'screen', 'remotes', 'other'],
    run(f) {
      const files = f.status.themeFiles;
      if (!Array.isArray(files)) return null;
      // A sheet from 0.9.6 to 0.9.13 listed the fonts alone, found or not, without a state.
      const stateOf = (x) => x.state || (x.found ? 'found' : /\.font$/.test(x.key) ? 'optional' : 'missing');
      const list = (state) => files.filter((x) => stateOf(x) === state).map((x) => x.key + ' = ' + x.file).join(', ');
      const theme = f.status.activeTheme || '?';
      if (list('missing')) return cause('theme-files', 'DIAG_THEME_FILE_MISSING', { theme, files: list('missing') }, 'themes');
      if (list('optional')) return note('theme-files', 'DIAG_THEME_FILE_OPTIONAL', { theme, files: list('optional') }, 'themes');
      return null;
    }
  },
  {
    id: 'forecast-place', symptoms: ['face', 'forecast'],
    run(f) {
      const e = f.status.evo;
      if (!e || !e.component || !e.weather) return null;
      return e.weather.on ? ok('forecast-place', 'DIAG_FORECAST_PLACE') : cause('forecast-place', 'DIAG_FORECAST_NO_PLACE', {}, 'screen');
    }
  },
  {
    // The reading: there, fresh (the player asks every hour; three hours is
    // stale), and the last request's error when it had one.
    id: 'forecast-reading', symptoms: ['face', 'forecast'],
    run(f) {
      const e = f.status.evo;
      if (!e || !e.component || !e.weather || !e.weather.on) return null;
      const w = e.weather;
      const error = w.error || '-';
      if (w.readingAgeS === null) return cause('forecast-reading', 'DIAG_FORECAST_NO_READING', { error });
      const minutes = Math.round(w.readingAgeS / 60);
      if (w.readingAgeS > STALE_S) return cause('forecast-reading', 'DIAG_FORECAST_STALE', { minutes, hours: STALE_S / 3600, error });
      if (w.error) return note('forecast-reading', 'DIAG_FORECAST_ERROR', { minutes, error: w.error });
      // The reading came from the second source: the first could not be reached, worth knowing on a network that blocks it.
      if (w.firstError && w.source) return note('forecast-reading', 'DIAG_FORECAST_SECOND', { minutes, source: w.source, error: w.firstError });
      return ok('forecast-reading', 'DIAG_FORECAST_FRESH', { minutes });
    }
  },
  {
    // Today's place with the week takes a temperature now: a reading
    // without one leaves the week as it is, which looks like a setting
    // that does nothing.
    id: 'forecast-week-today', symptoms: ['face', 'forecast'],
    run(f) {
      const e = f.status.evo;
      if (!e || !e.component || !e.weather || !e.weather.on) return null;
      const w = e.weather;
      if (w.span !== 'week' || !w.today || w.today === 'none' || w.now !== false) return null;
      return note('forecast-week-today', 'DIAG_FORECAST_WEEK_TODAY_NO_NOW', {}, 'screen');
    }
  },
  {
    id: 'idle-wait', symptoms: ['face'],
    run(f) {
      const e = f.status.evo;
      if (!e || !e.component || e.idleWait !== 'persist') return null;
      return e.persistS === 0 ? note('idle-wait', 'DIAG_IDLE_WAIT_NO_PERSIST', {}, 'screen')
        : note('idle-wait', 'DIAG_IDLE_WAIT_PERSIST', { seconds: e.persistS === null ? '?' : e.persistS }, 'screen');
    }
  },
  {
    id: 'skies-motion', symptoms: ['slow', 'face'],
    run(f) {
      const e = f.status.evo;
      if (!e || !e.component || e.owner !== 'glass-evo' || !e.weather || !e.weather.on) return null;
      return e.motion && e.smallBoard ? note('skies-motion', 'DIAG_SKIES_MOTION_SMALL', {}, 'screen') : null;
    }
  },

  // ---- the buttons, the last install, what there is to browse -----------
  {
    // The look's buttons: off takes the bar and its sheet off the face, so
    // nothing on it answers a touch and the queue, the browser and search
    // cannot be opened. The cause where touch or browsing is the complaint,
    // worth knowing elsewhere.
    id: 'buttons', symptoms: ['touch', 'face', 'look', 'remotes', 'browse'],
    run(f) {
      const e = f.status.evo;
      if (!e || !e.component || typeof e.buttons !== 'boolean') return null;
      if (e.buttons) return ok('buttons', e.buttonsIdle === 'leave' ? 'DIAG_BUTTONS_SHOWN_IDLE_LEAVES' : 'DIAG_BUTTONS_SHOWN');
      const by = f.symptom === 'touch' || f.symptom === 'browse' ? cause : note;
      return by('buttons', 'DIAG_BUTTONS_HIDDEN', {}, 'screen');
    }
  },
  {
    // The last install that ended, an upgrade, a rollback, a glass-evo
    // install or a return to the stable release: refused for the pair when
    // one zip of the two was given alone, or failed in its own words. One
    // that went through says nothing here; the release check has it.
    id: 'install-job', symptoms: SYMPTOMS,
    run(f) {
      const j = f.job;
      if (!j || j.state !== 'failed' || !j.error) return null;
      const fill = { name: j.name || '?', message: j.error.message || j.error.error || '-' };
      if (j.error.error === 'needs-evo' || j.error.error === 'needs-glass') return cause('install-job', 'DIAG_INSTALL_NEEDS_PAIR', fill, 'system');
      return note('install-job', 'DIAG_INSTALL_FAILED', fill, 'system');
    }
  },
  {
    // A release zip brought by hand that could not go in alone, kept on
    // the player for the other zip of the pair: a Glass waiting for a
    // glass-evo, a glass-evo waiting for a Glass. Worth knowing under
    // every symptom, since the upgrade the user meant has not happened.
    id: 'held-zip', symptoms: SYMPTOMS,
    run(f) {
      const h = f.held;
      if (!h) return null;
      if (h.glass) return note('held-zip', 'DIAG_HELD_GLASS', { version: h.glass.version, needs: h.glass.needs || '-' }, 'system');
      if (h.evo) return note('held-zip', 'DIAG_HELD_EVO', { version: h.evo.version, needs: h.evo.needs || '-' }, 'system');
      return null;
    }
  },
  {
    // What the player offers to browse: the sources of its own Browse page,
    // which the face lists as tiles. None, and the browser is empty for the
    // player's own reason, not Glass's.
    id: 'sources', symptoms: ['browse'],
    run(f) {
      const b = f.browse;
      if (!b || typeof b.count !== 'number') return null;
      return b.count ? ok('sources', 'DIAG_SOURCES', { count: b.count, names: (b.names || []).join(', ') }) : cause('sources', 'DIAG_NO_SOURCES');
    }
  },
  {
    // A source that writes web markup into its names, for the player's
    // classic interface to render: Glass clears it where the names enter,
    // so the lists and the theme show the words alone. Worth knowing when
    // a name looks odd, not a cause.
    id: 'markup', symptoms: ['browse', 'look', 'other'],
    run(f) {
      const m = f.markup;
      if (!m || !m.count) return null;
      return note('markup', 'DIAG_MARKUP_CLEARED', { count: m.count, services: (m.services || []).join(', ') || '-' });
    }
  },
  {
    // The player's state came without fields the player knows, and Glass
    // made it whole from MPD and the UPnP renderer on the player: worth
    // knowing when a logo, a name or a cover is not what Volumio's own
    // page shows.
    id: 'assured', symptoms: ['artwork', 'look', 'other'],
    run(f) {
      const a = f.assured;
      if (!a || !a.count) return null;
      return note('assured', 'DIAG_ASSURED', { count: a.count, fields: (a.fields || []).join(', ') || '-', from: (a.from || []).join(', ') || '-' });
    }
  },
  {
    // The picture of a video file the player plays: the switch, the
    // performance profile's hold, the decoder on the image, the box the
    // meter on show gives, and the display's own word.
    id: 'movie', symptoms: ['movie'],
    run(f) {
      const m = f.status.movie;
      if (!m) return null;
      if (!m.on) return cause('movie', 'DIAG_MOVIE_OFF', {}, 'video');
      if (m.allowed === false) return cause('movie', 'DIAG_MOVIE_HELD', {}, 'system');
      if (m.decoder === false) return cause('movie', m.decoderFile ? 'DIAG_MOVIE_NO_DECODER_FILE' : 'DIAG_MOVIE_NO_DECODER', { version: m.decoderWanted || '', file: m.decoderFile || '' }, 'video');
      if (m.box === false) return cause('movie', 'DIAG_MOVIE_NO_BOX', {}, 'themes');
      const r = m.report;
      const playing = !!(f.status.channel && f.status.channel.status === 'play');
      if (playing && (!r || !r.at || f.now - r.at > 120000)) return note('movie', 'DIAG_MOVIE_NO_VIDEO', {}, null);
      // At the whole screen after a tap in its box: the theme is hidden under it by design; a tap brings it back. Said first.
      if (r && r.state === 'showing' && r.full) return note('movie', 'DIAG_MOVIE_FULL', { w: r.width, h: r.height }, null);
      // The distribution's ffmpeg serves until the player's own decoder is fetched: said beside a picture that shows.
      if (r && r.state === 'showing' && m.decoderSource === 'distribution') return note('movie', 'DIAG_MOVIE_DISTRIBUTION_DECODER', { w: r.width, h: r.height, version: m.decoderWanted || '' }, 'video');
      if (r && r.state === 'showing') {
        // The delay as the listener set it, as measured, or as assumed: each its own sentence.
        const key = r.fixed ? 'DIAG_MOVIE_OK_SET' : (r.measured === null || r.measured === undefined ? 'DIAG_MOVIE_OK_ASSUMED' : 'DIAG_MOVIE_OK');
        return ok('movie', key, { w: r.width, h: r.height, fps: Math.round(r.fps), delay: r.delay });
      }
      if (r && r.state === 'waiting') return note('movie', 'DIAG_MOVIE_WAITING', { w: r.width, h: r.height }, null);
      return null;
    }
  },
  {
    // The theme on show was picked by an edition tag rule for what plays,
    // from the album name, the folder name or the source: worth knowing
    // when the theme is not the one chosen on the Themes tab.
    id: 'theme-rule', symptoms: ['look', 'other'],
    run(f) {
      const r = f.themeRule;
      if (!r || !r.folder) return null;
      const by = { album: 'the album name', folder: 'the folder name', source: 'the source' }[r.by] || r.by || '-';
      return note('theme-rule', 'DIAG_THEME_RULE', { folder: r.folder, tag: r.tag || '-', by: by, home: r.home || '-' }, 'themes');
    }
  },
  {
    // The edition tag rules are held (Do not switch themes by edition tag,
    // for a theme under review): the theme on show stays whatever plays,
    // which a user who forgot the switch reads as the rules not working.
    id: 'theme-rules-held', symptoms: ['look', 'other'],
    run(f) {
      if (!f.status || f.status.themeTagHold !== true) return null;
      return note('theme-rules-held', 'DIAG_THEME_RULES_HELD', {}, 'themes');
    }
  }
];

// The findings for a symptom: likely causes first, then what is worth
// knowing, then what was checked and found right; and whether any cause
// was found. A check that throws on a fact it did not expect says nothing.
function diagnose(symptom, facts) {
  if (SYMPTOMS.indexOf(symptom) === -1) throw new Error('unknown symptom');
  const f = Object.assign({ status: {}, screen: null, update: null, log: [], now: Date.now() }, facts, { symptom });
  const findings = [];
  CHECKS.forEach(function (check) {
    if (check.symptoms.indexOf(symptom) === -1) return;
    let found = null;
    try { found = check.run(f); } catch (e) { found = null; }
    if (found) findings.push(found);
  });
  const order = { cause: 0, note: 1, ok: 2 };
  findings.sort((a, b) => order[a.kind] - order[b.kind]);
  return { symptom, found: findings.some((x) => x.kind === 'cause'), findings };
}

module.exports = { SYMPTOMS, CHECKS, diagnose, lineTime };
