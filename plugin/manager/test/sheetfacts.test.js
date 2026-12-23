'use strict';

const test = require('node:test');
const assert = require('node:assert');
const { evo, remoteRows, REMOTE_CLOCK_S, themeFonts, themeFiles, themeFilesSummary, fileIsOptional, keyMatches, older, unknownSkies } = require('../sheetfacts');

const NOW = Date.parse('2026-10-08T12:00:00Z');

function facts(over) {
  return Object.assign({
    component: { installed: { version: '0.2.4', available: true, requires: '0.9.3' }, least: '0.2.4', outdated: false, previous: { version: '0.2.3' } },
    owner: { owner: 'glass-evo', mode: 'own-x' },
    displayBinary: '/data/INTERNAL/glass/evo/bin/glass-evo',
    displayStartedAt: '2026-10-08T11:00:00Z',
    componentInstalledAt: '2026-10-08T10:00:00Z',
    module: { mode: 'follow', face: true, has: true, version: '0.2.4' },
    pages: 2,
    look: {
      settings: { theme: 'Mine', 'idle.picture': 'lake.jpg', 'idle.wait': 'persist', 'weather.span': 'week' },
      builtIn: { 'idle.wait': 'none', 'weather.span': 'today' },
      looks: [{ name: 'Mine', shipped: false }, { name: 'Example', shipped: true }],
      files: [{ path: 'skies/rain.gif' }, { path: 'skies/clear-day.png' }],
      themeLook: { folder: '1280x400_Theme' },
      frostSuits: true
    },
    themeSkies: ['snow.gif'],
    picture: { found: true },
    persistS: 15,
    faceSize: 'large',
    weather: { place: { name: 'Bergen, Vestland, Norway', latitude: 60.39, longitude: 5.32 }, unit: 'C', reading: { at: NOW / 1000 - 900, source: 'MET Norway' }, error: '', firstError: 'ENETUNREACH', served: { name: 'MET Norway', url: 'https://www.met.no/en' } },
    now: NOW
  }, over || {});
}

test('the glass-evo section carries the component, the owner, the views, the look, the picture, the forecast', () => {
  const s = evo(facts());
  assert.deepStrictEqual(s.component, { version: '0.2.4', available: true, requires: '0.9.3' });
  assert.strictEqual(s.least, '0.2.4');
  assert.strictEqual(s.previous, '0.2.3');
  assert.strictEqual(s.owner, 'glass-evo');
  assert.strictEqual(s.holdMode, 'own-x');
  assert.strictEqual(s.displayOlder, false, 'started after the install');
  assert.deepStrictEqual(s.views, { mode: 'follow', face: true, has: true, version: '0.2.4' });
  assert.strictEqual(s.pages, 2);
  assert.deepStrictEqual(s.look, { name: 'Mine', source: 'user', skies: 2, themeBrings: true, themeFolder: '1280x400_Theme', themeSkies: 1, unknownSkies: [] });
  assert.deepStrictEqual(s.picture, { name: 'lake.jpg', found: true });
  assert.strictEqual(s.idleWait, 'persist');
  assert.strictEqual(s.persistS, 15);
  assert.strictEqual(s.faceSize, 'large');
  assert.strictEqual(s.buttons, true, 'the buttons show unless a key says off');
  assert.strictEqual(s.motion, true, 'the skies move unless the setting says off');
  assert.strictEqual(s.smallBoard, false);
  assert.deepStrictEqual(s.weather, { on: true, place: 'Bergen, Vestland, Norway', unit: 'C', span: 'week', today: 'none', now: false, readingAgeS: 900, error: '', source: 'MET Norway', firstError: 'ENETUNREACH' }, 'the source that served the reading, and what the first said');
  assert.deepStrictEqual(s.problems, []);
});

test('the look is read as the face composes it: the user\'s over the theme\'s over the look\'s over the built-in, word for word', () => {
  const look = function (settings, chosen, brought) {
    return { look: {
      settings: Object.assign({ theme: 'Mine' }, settings),
      builtIn: { 'idle.wait': 'none', 'weather.span': 'today', 'weather.motion': 'on', 'idle.guard': 'off', 'idle.guard.px': '6', 'idle.guard.every': '3' },
      looks: [{ name: 'Mine', shipped: false, keys: chosen || {} }],
      themeLook: brought ? { folder: '1280x400_Theme', keys: brought } : null,
      files: []
    } };
  };
  const of = function (settings, chosen, brought) { return evo(facts(look(settings, chosen, brought))); };
  // Each of the forecast's views by its own word, the hours with the rest.
  ['today', 'hours2', 'hours3', 'hours4', 'hours6', 'week'].forEach(function (word) {
    assert.strictEqual(of({ 'weather.span': word }).weather.span, word);
  });
  assert.strictEqual(of({ 'weather.span': ' Hours3 ' }).weather.span, 'hours3', 'as the face reads the word');
  assert.strictEqual(of({}).weather.span, 'today', 'unsaid everywhere is the built-in');
  // A look's own view is what the screen shows where the user said none.
  assert.strictEqual(of({}, { 'weather.span': 'week' }).weather.span, 'week', 'the look chosen');
  assert.strictEqual(of({}, { 'weather.span': 'week' }, { 'weather.span': 'hours6' }).weather.span, 'hours6', 'the theme on show over the look');
  assert.strictEqual(of({ 'weather.span': 'hours2' }, { 'weather.span': 'week' }, { 'weather.span': 'hours6' }).weather.span, 'hours2', 'the user over both');
  assert.strictEqual(of({ 'weather.span': 'hourly' }, { 'weather.span': 'week' }).weather.span, 'week', 'a word the face does not take leaves what stood');
  // The skies, the idle wait and the burn-in guard through the same layers.
  assert.strictEqual(of({}, { 'weather.motion': 'off' }).motion, false);
  assert.strictEqual(of({ 'weather.motion': 'on' }, { 'weather.motion': 'off' }).motion, true);
  assert.strictEqual(of({ 'weather.motion': 'perhaps' }, { 'weather.motion': 'off' }).motion, false);
  assert.strictEqual(of({}, { 'idle.wait': 'Persist' }).idleWait, 'persist');
  assert.strictEqual(of({ 'idle.wait': 'none' }, { 'idle.wait': 'persist' }).idleWait, 'none', 'every layer that says the key sets it');
  assert.deepStrictEqual(of({}, { 'idle.guard': 'on', 'idle.guard.px': '40' }, { 'idle.guard.every': '5' }).guard, { on: true, px: 16, every: 5 }, 'held to the face\'s bounds');
  assert.deepStrictEqual(of({ 'idle.guard': 'off', 'idle.guard.px': '6px' }, { 'idle.guard': 'on', 'idle.guard.px': '9' }).guard, { on: false, px: 9, every: 3 }, 'no number, no change');
  assert.deepStrictEqual(of({}).guard, { on: false, px: 6, every: 3 });
  // Today's place with the week, through the same layers, and whether the
  // reading holds the temperature now it needs.
  assert.strictEqual(of({}).weather.today, 'none');
  assert.strictEqual(of({ 'weather.week.today': 'Lead' }).weather.today, 'lead');
  assert.strictEqual(of({}, { 'weather.week.today': 'line' }).weather.today, 'line', 'a look\'s own');
  assert.strictEqual(of({ 'weather.week.today': 'first' }, { 'weather.week.today': 'column' }).weather.today, 'column', 'a word the face does not take leaves what stood');
  const read = function (reading) { return evo(facts({ weather: { place: { name: 'X' }, unit: 'C', reading: reading } })).weather.now; };
  assert.strictEqual(read({ at: NOW / 1000, now: -9 }), true);
  assert.strictEqual(read({ at: NOW / 1000, now: null }), false, 'a reading without a temperature now');
  assert.strictEqual(read(null), null, 'no reading, no word on it');
});

test('a display started before the component was installed is a problem, under glass-evo alone', () => {
  const s = evo(facts({ displayStartedAt: '2026-10-08T09:00:00Z' }));
  assert.strictEqual(s.displayOlder, true);
  assert.deepStrictEqual(s.problems, ['display-older-than-component']);
  const kiosk = evo(facts({ displayStartedAt: '2026-10-08T09:00:00Z', owner: { owner: 'kiosk', mode: null } }));
  assert.strictEqual(kiosk.displayOlder, false, 'the kiosk\'s display is not the component\'s');
  assert.deepStrictEqual(evo(facts({ displayStartedAt: null })).problems, [], 'no display, nothing to say');
});

test('a component older than this Glass works with, a look or a picture named but missing, a place with no reading', () => {
  assert.deepStrictEqual(evo(facts({ component: { installed: { version: '0.2.0' }, least: '0.2.4', outdated: true } })).problems, ['component-outdated']);
  const gone = evo(facts({ look: Object.assign(facts().look, { settings: { theme: 'Gone' } }) }));
  assert.strictEqual(gone.look.source, 'missing');
  assert.deepStrictEqual(gone.problems, ['look-missing']);
  const noPicture = evo(facts({ picture: { found: false } }));
  assert.deepStrictEqual(noPicture.picture, { name: 'lake.jpg', found: false });
  assert.deepStrictEqual(noPicture.problems, ['picture-missing']);
  const noReading = evo(facts({ weather: { place: { name: 'X' }, unit: 'F', reading: null, error: 'timed out' } }));
  assert.deepStrictEqual(noReading.weather, { on: true, place: 'X', unit: 'F', span: 'week', today: 'none', now: null, readingAgeS: null, error: 'timed out', source: null, firstError: '' });
  assert.deepStrictEqual(noReading.problems, ['no-reading']);
});

test('the built-in look, a shipped look, no picture, the forecast off, and nothing installed', () => {
  const plain = evo(facts({ look: { settings: { 'weather.motion': 'off' }, builtIn: {}, looks: [], files: [], themeLook: null, frostSuits: false }, themeSkies: [], picture: null, persistS: undefined, weather: { place: null, unit: 'C', reading: null, error: '' } }));
  assert.deepStrictEqual(plain.look, { name: null, source: 'builtin', skies: 0, themeBrings: false, themeFolder: null, themeSkies: 0, unknownSkies: [] });
  assert.strictEqual(plain.picture, null);
  assert.strictEqual(plain.idleWait, 'none');
  assert.strictEqual(plain.persistS, null);
  assert.strictEqual(plain.motion, false);
  assert.strictEqual(plain.smallBoard, true);
  assert.deepStrictEqual(plain.weather, { on: false, place: null, unit: 'C', span: 'today', today: 'none', now: null, readingAgeS: null, error: '', source: null, firstError: '' });
  const shipped = evo(facts({ look: Object.assign(facts().look, { settings: { theme: 'Example' }, files: [] }) }));
  assert.strictEqual(shipped.look.source, 'shipped');
  assert.strictEqual(shipped.look.skies, 0);
  const none = evo({});
  assert.strictEqual(none.component, null);
  assert.strictEqual(none.owner, 'kiosk');
  assert.strictEqual(none.views, null);
  assert.deepStrictEqual(none.problems, []);
});

test('the buttons as the face composes them: the user over the theme on show, over the look chosen, over the built-in', () => {
  const look = facts().look;
  const over = (more) => evo(facts({ look: Object.assign({}, look, more) })).buttons;
  assert.strictEqual(over({}), true, 'unsaid everywhere is on');
  assert.strictEqual(over({ settings: Object.assign({}, look.settings, { 'buttons.show': 'off' }) }), false, 'the user says off');
  assert.strictEqual(over({ settings: Object.assign({}, look.settings, { 'buttons.show': ' Off ' }) }), false, 'as the face reads a word');
  assert.strictEqual(over({ themeLook: { folder: 'T', keys: { 'buttons.show': 'off' } } }), false, 'the theme on show hides them');
  assert.strictEqual(over({ themeLook: { folder: 'T', keys: { 'buttons.show': 'off' } }, settings: Object.assign({}, look.settings, { 'buttons.show': 'on' }) }), true, 'the user over the theme');
  assert.strictEqual(over({ looks: [{ name: 'Mine', shipped: false, keys: { 'buttons.show': 'off' } }] }), false, 'the look chosen');
  assert.strictEqual(over({ looks: [{ name: 'Mine', shipped: false, keys: { 'buttons.show': 'off' } }], themeLook: { folder: 'T', keys: { 'buttons.show': 'on' } } }), true, 'the theme over the look chosen');
  assert.strictEqual(over({ builtIn: { 'buttons.show': 'off' } }), false, 'the built-in');
  assert.strictEqual(over({ builtIn: { 'buttons.show': 'off' }, looks: [{ name: 'Mine', shipped: false, keys: { 'buttons.show': 'on' } }] }), true, 'the look chosen over the built-in');
  assert.strictEqual(evo({}).buttons, true);
  // Whether the bar leaves the idle screen too, composed the same way; unsaid is stay.
  const idle = (more) => evo(facts({ look: Object.assign({}, look, more) })).buttonsIdle;
  assert.strictEqual(idle({}), 'stay');
  assert.strictEqual(idle({ settings: Object.assign({}, look.settings, { 'buttons.idle': 'leave' }) }), 'leave');
  assert.strictEqual(idle({ settings: Object.assign({}, look.settings, { 'buttons.idle': ' Away ' }) }), 'leave', 'as the face reads the word');
  assert.strictEqual(idle({ settings: Object.assign({}, look.settings, { 'buttons.idle': 'nonsense' }) }), 'stay');
  assert.strictEqual(idle({ themeLook: { folder: 'T', keys: { 'buttons.idle': 'leave' } } }), 'leave', 'the theme on show');
  assert.strictEqual(idle({ themeLook: { folder: 'T', keys: { 'buttons.idle': 'leave' } }, settings: Object.assign({}, look.settings, { 'buttons.idle': 'stay' }) }), 'stay', 'the user over the theme');
  assert.strictEqual(idle({ looks: [{ name: 'Mine', shipped: false, keys: { 'buttons.idle': 'leave' } }] }), 'leave', 'the look chosen');
  assert.strictEqual(evo({}).buttonsIdle, 'stay');
  // What the More sheet's arrows step, composed the same way; unsaid is the meters of the theme on show.
  const arrows = (more) => evo(facts({ look: Object.assign({}, look, more) })).arrows;
  assert.strictEqual(arrows({}), 'meters');
  assert.strictEqual(arrows({ settings: Object.assign({}, look.settings, { 'sheet.arrows': ' Themes ' }) }), 'themes', 'the user says the themes, as the face reads the word');
  assert.strictEqual(arrows({ settings: Object.assign({}, look.settings, { 'sheet.arrows': 'looks' }) }), 'meters', 'a word that is none');
  assert.strictEqual(arrows({ looks: [{ name: 'Mine', shipped: false, keys: { 'sheet.arrows': 'themes' } }] }), 'themes', 'the look chosen');
  assert.strictEqual(arrows({ looks: [{ name: 'Mine', shipped: false, keys: { 'sheet.arrows': 'themes' } }], settings: Object.assign({}, look.settings, { 'sheet.arrows': 'meters' }) }), 'meters', 'the user over the look');
  assert.strictEqual(evo({}).arrows, 'meters');
  // How many meters the theme on show has, where the plugin said.
  assert.strictEqual(evo(facts({ meters: 8 })).meters, 8);
  assert.strictEqual(evo(facts()).meters, null, 'unsaid: unknown');
});

test('the remotes each with their product, version and standing, through the standing handed in', () => {
  const standing = function (r, latest) { return { product: r.face ? 'glass-evo' : 'Glass', version: r.release, latest: latest.Glass, behind: r.release !== latest.Glass }; };
  const rows = remoteRows([{ name: 'kitchen', release: '0.9.5', clockAheadS: -412 }, { id: 'abc', release: '0.9.4', face: 'glass-evo 0.2.4' }], { Glass: '0.9.5' }, standing);
  assert.deepStrictEqual(rows, [
    { name: 'kitchen', product: 'Glass', version: '0.9.5', latest: '0.9.5', behind: false, clockAheadS: -412, clockOffMin: -7 },
    { name: 'abc', product: 'glass-evo', version: '0.9.4', latest: '0.9.5', behind: true, clockAheadS: null, clockOffMin: null }
  ]);
  assert.deepStrictEqual(remoteRows(null, {}, standing), []);
});

test('a remote\'s clock is said in minutes only from where it is off the player\'s, the same on both sides', () => {
  const off = function (s) { return remoteRows([{ name: 'r', clockAheadS: s }], {}, null)[0].clockOffMin; };
  assert.strictEqual(off(0), null);
  assert.strictEqual(off(REMOTE_CLOCK_S - 1), null);
  assert.strictEqual(off(-(REMOTE_CLOCK_S - 1)), null);
  assert.strictEqual(off(REMOTE_CLOCK_S), 5);
  assert.strictEqual(off(-REMOTE_CLOCK_S), -5);
  assert.strictEqual(off(450), 8);
  assert.strictEqual(off(-450), -8);
  assert.strictEqual(off(4 * 3600), 240);
  assert.strictEqual(off(undefined), null);
  assert.strictEqual(off('300'), null);
});

test('a theme\'s own fonts are resolved as the display resolves them, each named once', () => {
  const here = new Set(['/templates/T/fonts/Mine.ttf', '/usr/share/fonts/Other.ttf', '/abs/Abs.otf']);
  const exists = function (p) { return here.has(p); };
  const text = [
    'meter.folder = T',
    'time.font = fonts/Mine.ttf',
    'playinfo.title.font = /Other.ttf',
    'playinfo.artist.font = fonts/Mine.ttf',
    'volume.value.font = /abs/Abs.otf',
    'time.font = fonts/Mine.ttf',
    'playinfo.album.font = fonts/Gone.ttf',
    'font.light = Light.ttf'
  ].join('\n');
  assert.deepStrictEqual(themeFonts(text, '/templates/T/', '/usr/share/fonts', exists), [
    { key: 'time.font', file: 'fonts/Mine.ttf', found: '/templates/T/fonts/Mine.ttf' },
    { key: 'playinfo.title.font', file: '/Other.ttf', found: '/usr/share/fonts/Other.ttf' },
    { key: 'playinfo.artist.font', file: 'fonts/Mine.ttf', found: '/templates/T/fonts/Mine.ttf' },
    { key: 'volume.value.font', file: '/abs/Abs.otf', found: '/abs/Abs.otf' },
    { key: 'playinfo.album.font', file: 'fonts/Gone.ttf', found: null }
  ]);
  assert.deepStrictEqual(themeFonts('', '/t', '', exists), []);
  assert.deepStrictEqual(themeFonts('time.font = x.ttf', '', '', exists), [{ key: 'time.font', file: 'x.ttf', found: null }], 'no folder, nowhere to look');
});

test('a file under skies that is no sky is named, from the look and from the theme on show', () => {
  assert.deepStrictEqual(unknownSkies(['skies/rain.gif', 'skies/Rainy.png', 'skies/clear-day.webp', 'skies/clear-day.svg', 'snow.jpeg', 'storm.gif', '.DS_Store']), ['Rainy.png', 'clear-day.svg', 'storm.gif']);
  assert.deepStrictEqual(unknownSkies([]), []);
  const s = evo(facts({ look: Object.assign(facts().look, { files: [{ path: 'skies/rainy.gif' }] }), themeSkies: ['snow.gif', 'notes.txt'] }));
  assert.deepStrictEqual(s.look.unknownSkies, ['rainy.gif', 'notes.txt']);
});

test('every file a theme names is found, missing, optional or elsewhere, as the display reads it', () => {
  const here = new Set(['/t/gold/gold-bgr.png', '/t/gold/play.png', '/t/gold/fonts/Mine.ttf', '/t/gold/vinyl_disc.png', '/usr/share/fonts/Other.ttf', '/abs/Abs.otf']);
  const exists = function (p) { return here.has(p); };
  const text = [
    '[gold]', 'meter.type = circular', '# a comment',
    'bgr.filename = gold-bgr.png', 'fgr.filename = gold-fgr.png',
    'button.play.image = play.png, play-lit.png',
    'vinyl.filename = disc.png,vinyl_disc.png',
    'volume.knob.image = knob.png',
    'time.total.font = fonts/Mine.ttf', 'playinfo.title.font = /Other.ttf', 'playinfo.album.font = fonts/Gone.ttf', 'volume.value.font = /abs/Abs.otf',
    'font.light = Light.ttf', 'albumart.mask = none', 'reel.left.filename = tape.png,reel-left.png',
    '[silver]', 'bgr.filename = gold-bgr.png', 'fgr.filename = gold-fgr.png'
  ].join('\n');
  const files = themeFiles(text, '/t/gold/', '/usr/share/fonts', exists);
  // The same file named by two meters is one entry naming both, in the text's order.
  assert.deepStrictEqual(files[0].sections, ['gold', 'silver']);
  assert.deepStrictEqual(files[1].sections, ['gold', 'silver']);
  assert.deepStrictEqual(files[2].sections, ['gold']);
  assert.deepStrictEqual(files.map(function (f) { return [f.key, f.file, f.state]; }), [
    ['bgr.filename', 'gold-bgr.png', 'found'],
    ['fgr.filename', 'gold-fgr.png', 'missing'],
    ['button.play.image', 'play.png', 'found'],
    ['button.play.image', 'play-lit.png', 'missing'],
    ['vinyl.filename', 'vinyl_disc.png', 'found'],
    ['volume.knob.image', 'knob.png', 'optional'],
    ['time.total.font', 'fonts/Mine.ttf', 'found'],
    // The old form with a leading slash: found under font.path, as the display finds it.
    ['playinfo.title.font', '/Other.ttf', 'found'],
    ['playinfo.album.font', 'fonts/Gone.ttf', 'optional'],
    ['volume.value.font', '/abs/Abs.otf', 'elsewhere'],
    ['reel.left.filename', 'reel-left.png', 'missing']
  ]);
  assert.strictEqual(files[6].found, '/t/gold/fonts/Mine.ttf');
  assert.strictEqual(files[7].found, '/usr/share/fonts/Other.ttf');
  assert.deepStrictEqual(themeFilesSummary(files), { named: 11, found: 6, missing: 3, optional: 2 });
  assert.ok(fileIsOptional('time.elapsed.font') && fileIsOptional('progress.knob.image') && !fileIsOptional('bgr.filename') && !fileIsOptional('font.light'));
  assert.ok(keyMatches('*.marker.*.image', 'volume.marker.3.image') && keyMatches('reel.*.filename', 'reel.right.filename') && !keyMatches('*.icon', 'a.b.icon'));
  // A lens over the record, the art or a reel is a picture of the theme's own, never a list.
  assert.ok(keyMatches('**.lens.filename', 'vinyl.lens.filename') && keyMatches('**.lens.filename', 'reel.left.lens.filename') && keyMatches('**.lens.filename', 'albumart.lens.filename'));
  const lensed = themeFiles('[t]\nvinyl.filename = disc.png\nvinyl.center = 1,1\nvinyl.lens.filename = grooves.png\nalbumart.lens.filename = glint.png\n', '/t/gold', '', exists);
  assert.deepStrictEqual(lensed.map((f) => [f.key, f.file, f.state]), [
    ['vinyl.filename', 'disc.png', 'missing'],
    ['vinyl.lens.filename', 'grooves.png', 'missing'],
    ['albumart.lens.filename', 'glint.png', 'missing']
  ]);
  assert.deepStrictEqual(themeFiles('', '/t', '', exists), []);
});

test('versions compare by their three numbers', () => {
  assert.strictEqual(older('0.9.5', '0.10.0'), true);
  assert.strictEqual(older('0.10.0', '0.9.5'), false);
  assert.strictEqual(older('0.9.5', '0.9.5'), false);
  assert.strictEqual(older('', '0.1.0'), true);
});
