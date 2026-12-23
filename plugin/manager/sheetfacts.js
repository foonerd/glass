'use strict';
// The status sheet's facts of glass-evo, the remotes and a theme's own
// fonts, composed from what the Manager already holds: pure functions,
// facts in and plain values out, so the page sets them in words and the
// tests pin them. Nothing here reads the player; the server hands in what
// it read.

const PICTURE = /\.(gif|png|webp|jpe?g)$/i;
// The skies a theme may bring, by name: a file under `skies/` with another
// name is not drawn.
const SKY_NAMES = ['clear-day', 'clear-hot', 'clear-night', 'partly-day', 'partly-night', 'cloudy', 'fog', 'drizzle', 'rain', 'rain-heavy', 'snow', 'snow-heavy', 'thunder', 'thunder-night'];
const OFF = /^(off|false|no|0)$/i;

// The names under a skies folder that are no sky: not one of the names, or
// not a picture the face reads.
function unknownSkies(names) {
  return (names || []).filter(function (n) {
    const base = String(n).replace(/^.*\//, '');
    if (base[0] === '.') return false;
    return !PICTURE.test(base) || SKY_NAMES.indexOf(base.replace(PICTURE, '')) === -1;
  }).map(function (n) { return String(n).replace(/^.*\//, ''); });
}
// A field's own font: any `<field>.font` key; the display's style fonts are
// `font.<style>` and a size is `<field>.font.size`, neither of which this is.
const OWN_FONT = /^(?!font\.)[a-z][a-z0-9.]*\.font$/;

// Whether a version string a is older than b (1.2.3 against 1.10.0).
function older(a, b) {
  const pa = String(a || '').split('.').map(Number), pb = String(b || '').split('.').map(Number);
  for (let i = 0; i < 3; i++) {
    const x = pa[i] || 0, y = pb[i] || 0;
    if (x !== y) return x < y;
  }
  return false;
}

// How the face takes a word of the look, each as theme.rs reads it: a
// switch, one of the forecast's views, a whole number held to its bounds,
// and the idle wait, which every layer that says the key sets. A word the
// face does not take answers undefined.
const ON = /^(on|true|yes|1)$/i;
const SPANS = ['today', 'hours2', 'hours3', 'hours4', 'hours6', 'week'];
function asSwitch(word) { return ON.test(word) ? true : OFF.test(word) ? false : undefined; }
function asSpan(word) { const w = word.toLowerCase(); return SPANS.indexOf(w) === -1 ? undefined : w; }
function asWhole(least, most) {
  return function (word) { return /^\+?\d+$/.test(word) ? Math.min(most, Math.max(least, parseInt(word, 10))) : undefined; };
}
function asWait(word) { return /^persist$/i.test(word) ? 'persist' : 'none'; }
const WEEK_TODAYS = ['none', 'lead', 'column', 'line'];
function asWeekToday(word) { const w = word.toLowerCase(); return WEEK_TODAYS.indexOf(w) === -1 ? undefined : w; }

// A key of the look as the face composes it (theme.rs, Theme::layered):
// the built-in look, over it the look chosen, over it what the theme on
// show brings, over all the user's own settings. A layer that does not say
// the key leaves what stood, and so does one whose word the face does not
// take. `layers` are in that order; undefined where nothing says it.
function composed(layers, key, taken) {
  let value;
  layers.forEach(function (layer) {
    if (!layer || layer[key] === undefined || layer[key] === null) return;
    const held = taken(String(layer[key]).trim());
    if (held !== undefined) value = held;
  });
  return value;
}

// The glass-evo section: the component and its pairing with this Glass,
// who holds the screen and with which binary, the views, the look and its
// own files, the picture, When the player stops, the face size, the
// forecast. `problems` names what is wrong in codes the page puts in words.
function evo(f) {
  f = f || {};
  const c = f.component || {};
  const installed = c.installed || null;
  const owner = (f.owner && f.owner.owner) || 'kiosk';
  const problems = [];
  const started = f.displayStartedAt ? Date.parse(f.displayStartedAt) : NaN;
  const componentAt = f.componentInstalledAt ? Date.parse(f.componentInstalledAt) : NaN;
  const displayOlder = owner === 'glass-evo' && !isNaN(started) && !isNaN(componentAt) && started < componentAt;
  if (displayOlder) problems.push('display-older-than-component');
  if (installed && c.outdated) problems.push('component-outdated');
  const look = f.look || {};
  const settings = look.settings || {};
  const builtIn = look.builtIn || {};
  const name = String(settings.theme || '').trim();
  const found = name ? (look.looks || []).find(function (l) { return l.name === name; }) : null;
  if (name && !found) problems.push('look-missing');
  // The buttons as the face composes its keys: the user's settings over
  // what the theme on show brings, over the look chosen, over the built-in;
  // unsaid everywhere is on.
  const brought = look.themeLook && look.themeLook.keys ? look.themeLook.keys : {};
  const chosen = found && found.keys ? found.keys : {};
  const buttons = settings['buttons.show'] || brought['buttons.show'] || chosen['buttons.show'] || builtIn['buttons.show'] || 'on';
  const buttonsIdle = settings['buttons.idle'] || brought['buttons.idle'] || chosen['buttons.idle'] || builtIn['buttons.idle'] || 'stay';
  // What the More sheet's arrows step, as the face reads the word through
  // the same layers: the meters of the theme on show unless it says the themes.
  const arrows = String(settings['sheet.arrows'] || brought['sheet.arrows'] || chosen['sheet.arrows'] || builtIn['sheet.arrows'] || 'meters').trim().toLowerCase() === 'themes' ? 'themes' : 'meters';
  // The rest of the look the sheet names, through the same layers word for
  // word as the face takes them: a look's or a theme's own forecast view,
  // skies, idle wait and burn-in guard are what the screen shows.
  const layers = [builtIn, chosen, brought, settings];
  const said = function (key, taken, unsaid) { const v = composed(layers, key, taken); return v === undefined ? unsaid : v; };
  const picture = String(settings['idle.picture'] || '').trim();
  const pictureFound = !!(f.picture && f.picture.found);
  if (picture && !pictureFound) problems.push('picture-missing');
  // The pictures in turn: the switch, the minutes, and how many pictures the folder holds.
  const slideOn = /^(on|true|1|yes)$/i.test(String(settings['idle.slide'] || '').trim());
  const slideEvery = Math.min(240, Math.max(1, parseInt(settings['idle.slide.every'], 10) || 10));
  // The burn-in guard: on, how far and how often, as the face reads them.
  const guardOn = said('idle.guard', asSwitch, false);
  const guardPx = said('idle.guard.px', asWhole(1, 16), 6);
  const guardEvery = said('idle.guard.every', asWhole(1, 30), 3);
  const pictures = typeof f.pictures === 'number' ? f.pictures : null;
  if (picture && slideOn && pictures !== null && pictures < 2) problems.push('slide-alone');
  const w = f.weather || {};
  const reading = w.reading || null;
  const readingAge = reading && reading.at ? Math.max(0, Math.round((f.now || Date.now()) / 1000 - reading.at)) : null;
  if (w.place && !reading) problems.push('no-reading');
  return {
    component: installed ? { version: installed.version, available: !!installed.available, requires: installed.requires || null } : null,
    least: c.least || null,
    outdated: !!(installed && c.outdated),
    previous: c.previous && c.previous.version ? c.previous.version : null,
    owner: owner,
    holdMode: (f.owner && f.owner.mode) || null,
    displayBinary: f.displayBinary || null,
    displayStartedAt: f.displayStartedAt || null,
    componentInstalledAt: f.componentInstalledAt || null,
    displayOlder: displayOlder,
    views: f.module ? { mode: f.module.mode || null, face: !!f.module.face, has: !!f.module.has, version: f.module.version || null } : null,
    pages: typeof f.pages === 'number' ? f.pages : null,
    look: {
      name: name || null,
      source: !name ? 'builtin' : !found ? 'missing' : found.shipped ? 'shipped' : 'user',
      skies: Array.isArray(look.files) ? look.files.filter(function (x) { return PICTURE.test(String(x.path || '')); }).length : 0,
      themeBrings: !!look.themeLook,
      themeFolder: look.themeLook && look.themeLook.folder ? look.themeLook.folder : null,
      themeSkies: Array.isArray(f.themeSkies) ? f.themeSkies.filter(function (n) { return PICTURE.test(String(n)); }).length : 0,
      unknownSkies: unknownSkies((Array.isArray(look.files) ? look.files.map(function (x) { return x.path; }) : []).concat(Array.isArray(f.themeSkies) ? f.themeSkies : []))
    },
    picture: picture ? { name: picture, found: pictureFound } : null,
    slide: { on: !!(picture && slideOn), every: slideEvery, count: pictures },
    guard: { on: guardOn, px: guardPx, every: guardEvery },
    arrows: arrows,
    // How many meters the theme on show has, for the arrows to step through.
    meters: typeof f.meters === 'number' ? f.meters : null,
    idleWait: said('idle.wait', asWait, 'none'),
    // The plugin's persist period, which "After the persist period" waits for.
    persistS: typeof f.persistS === 'number' ? f.persistS : null,
    faceSize: f.faceSize || null,
    buttons: !OFF.test(String(buttons).trim()),
    // Whether the bar leaves the idle screen too, as the face reads the word.
    buttonsIdle: /^(leave|leaves|away)$/i.test(String(buttonsIdle).trim()) ? 'leave' : 'stay',
    motion: said('weather.motion', asSwitch, true),
    smallBoard: look.frostSuits === false,
    weather: {
      on: !!w.place,
      place: w.place && w.place.name ? w.place.name : null,
      unit: w.unit || 'C',
      span: said('weather.span', asSpan, 'today'),
      // Where today stands with the week, and whether the reading holds
      // the temperature now that place needs (null with no reading).
      today: said('weather.week.today', asWeekToday, 'none'),
      now: reading ? typeof reading.now === 'number' : null,
      readingAgeS: readingAge,
      error: w.error || '',
      // The source that served the reading on show, and what the first
      // source said when the second served it.
      source: reading && w.served && w.served.name ? w.served.name : null,
      firstError: w.firstError || ''
    },
    problems: problems
  };
}

// From how far a remote's clock is said to be off the player's, in seconds:
// a display lets go of a forecast by its own clock. The sheet's row and
// Find a problem's check both judge by it.
const REMOTE_CLOCK_S = 5 * 60;

// The remotes connected, each with what it is, its version and whether it
// is behind the latest release of its product; `standing` is
// remotebehind.standing, handed in so this stays pure. And its clock
// against the player's, in seconds, ahead positive, where the remote said
// its clock (null where it did not), and in whole minutes where it is off
// (`clockOffMin`, ahead positive, null within REMOTE_CLOCK_S): what the
// sheet's row says.
function remoteRows(remotes, latest, standing) {
  return (Array.isArray(remotes) ? remotes : []).map(function (r) {
    const s = standing ? standing(r, latest) : { product: null, version: null, latest: null, behind: null };
    const ahead = typeof r.clockAheadS === 'number' ? r.clockAheadS : null;
    const off = ahead !== null && Math.abs(ahead) >= REMOTE_CLOCK_S ? (ahead < 0 ? -1 : 1) * Math.round(Math.abs(ahead) / 60) : null;
    return { name: r.name || r.id || '?', product: s.product || null, version: s.version || null, latest: s.latest || null, behind: s.behind, clockAheadS: ahead, clockOffMin: off };
  });
}

// The keys of a theme's text that name a picture, as the display's own
// reader (lead's tailor) has them: a `*` is one segment, a `**` one or more.
const PICTURE_KEYS = ['bgr.filename', 'fgr.filename', 'indicator.filename', 'bar.filename', 'reflection.filename', 'albumart.mask', 'vinyl.filename', 'reel.*.filename', 'tonearm.filename', '**.lens.filename', 'button.*.image', '*.head.image', '*.knob.image', '*.slider.tip', '*.slider.track', '*.icon', '*.marker.*.image', 'screen.bgr'];
// A record's, a reel's or the tonearm's picture may be a list whose earlier
// names are looked for in the track's own folder; only the last is the theme's.
const LAST_OF_LIST = ['vinyl.filename', 'tonearm.filename', 'reel.*.filename'];

function keyMatches(pattern, key) {
  const go = function (p, k) {
    if (!p.length && !k.length) return true;
    if (!p.length || !k.length) return false;
    if (p[0] === '**') { for (let n = 1; n <= k.length; n++) { if (go(p.slice(1), k.slice(n))) return true; } return false; }
    if (p[0] === '*' || p[0] === k[0]) return go(p.slice(1), k.slice(1));
    return false;
  };
  return go(pattern.split('.'), key.split('.'));
}

// Whether a file the theme names may be absent without harm: the display
// has a fallback it documents. A field's own font falls back to the
// style's font; a knob whose picture is not there is drawn as the arc.
function fileIsOptional(key) {
  const k = String(key).trim().toLowerCase();
  return OWN_FONT.test(k) || keyMatches('*.knob.image', k);
}

// Every file a theme's text names, each with the key that names it,
// resolved as the display resolves it (an absolute path as it is; a
// relative one in the theme folder, a font also under `font.path`) and
// whether it is there: `found`, `missing` (named and not there: the theme
// has a hole), `optional` (missing, and the display does without it),
// `elsewhere` (a path outside the theme that is there).
function themeFiles(metersText, themeDir, fontPath, exists) {
  const out = [];
  const seen = new Map();
  let section = '';
  String(metersText || '').split(/\r?\n/).forEach(function (line) {
    const trimmed = line.trim();
    if (!trimmed || trimmed[0] === '#' || trimmed[0] === ';') return;
    // A file named by the same key in many meters is one entry naming every section.
    if (trimmed[0] === '[') { section = trimmed.replace(/^\[/, '').replace(/\]$/, '').trim(); return; }
    const at = trimmed.indexOf('=');
    if (at === -1) return;
    const key = trimmed.slice(0, at).trim().toLowerCase();
    const value = trimmed.slice(at + 1).trim();
    const font = OWN_FONT.test(key);
    const picture = !font && PICTURE_KEYS.some(function (p) { return keyMatches(p, key); });
    if (!font && !picture) return;
    let files = font ? [value] : value.split(',');
    if (picture && LAST_OF_LIST.some(function (p) { return keyMatches(p, key); })) files = files.slice(-1);
    files.forEach(function (raw) {
      const file = raw.trim();
      if (!file || file.toLowerCase() === 'none') return;
      const id = key + '=' + file;
      if (seen.has(id)) { const have = seen.get(id); if (section && have.sections.indexOf(section) === -1) have.sections.push(section); return; }
      // As the display looks: a font at its absolute path, else inside the
      // theme folder, else under font.path (intake's resolve_own_font); a
      // picture inside the theme folder, or at its absolute path.
      const absolute = file.startsWith('/');
      const candidates = [];
      if (absolute) candidates.push(file);
      if (font) {
        if (themeDir) candidates.push(themeDir.replace(/\/$/, '') + '/' + file.replace(/^\/+/, ''));
        if (fontPath) candidates.push(fontPath.replace(/\/$/, '') + '/' + file.replace(/^\/+/, ''));
      } else if (!absolute && themeDir) {
        candidates.push(themeDir.replace(/\/$/, '') + '/' + file.replace(/^\.\//, ''));
      }
      const found = candidates.find(function (p) { return exists(p); }) || null;
      const state = found ? (found === file ? 'elsewhere' : 'found') : fileIsOptional(key) ? 'optional' : 'missing';
      const item = { key: key, file: file, found: found, state: state, sections: section ? [section] : [] };
      seen.set(id, item);
      out.push(item);
    });
  });
  return out;
}

// The counts a card or a sheet row shows.
function themeFilesSummary(files) {
  const count = function (s) { return files.filter(function (f) { return f.state === s; }).length; };
  return { named: files.length, found: count('found') + count('elsewhere'), missing: count('missing'), optional: count('optional') };
}

// The fonts alone, as the status sheet of 0.9.6 listed them.
function themeFonts(metersText, themeDir, fontPath, exists) {
  return themeFiles(metersText, themeDir, fontPath, exists).filter(function (f) { return OWN_FONT.test(f.key); }).map(function (f) { return { key: f.key, file: f.file, found: f.found }; });
}

module.exports = { evo, remoteRows, REMOTE_CLOCK_S, themeFonts, themeFiles, themeFilesSummary, fileIsOptional, keyMatches, older, unknownSkies, SKY_NAMES };
