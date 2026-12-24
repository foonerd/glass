'use strict';

// The words themselves, in every language Glass ships.

const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const path = require('path');

const DIR = path.join(__dirname, '..', '..', 'i18n');
const LANGUAGES = fs.readdirSync(DIR)
  .map(function (f) { const m = /^strings_([a-z]+)\.json$/.exec(f); return m ? m[1] : null; })
  .filter(Boolean)
  .sort();

function strings(language) {
  return JSON.parse(fs.readFileSync(path.join(DIR, 'strings_' + language + '.json'), 'utf8')).GLASS;
}

// A language is written in its own letters. These are spellings without
// the accent or the umlaut that the word always carries, each of them no
// word of its language as written here: a text holding one was typed on a
// keyboard that lacks the letter and never read again. With them, the
// plain slips the oldest texts of the settings page carried.
const UNSPELLED = {
  fr: ['apres', 'arret', 'defaut', 'systeme', 'desactive', 'desactiver', 'definir', 'deviation', 'immediat',
    'redemarrer', 'evite', 'preferez', 'hebreu', 'integree', 'a rebours', 'bibliotheque', 'eleves', 'reduisent',
    'negatives', 'sensibilite', 'personnalisees', 'bloquees', 'metre', 'metres', 'ecran', 'reglage', 'reglages',
    'parametre', 'parametres', 'duree', 'deja', 'theme', 'themes', 'selectionner', 'qualite', 'echelle',
    'aleatoire', 'periode', 'methode', 'lumiere', 'arriere', 'fenetre', 'etre', 'meme', 'tres'],
  de: ['fuer', 'ueber', 'waehrend', 'aendern', 'aenderung', 'moeglich', 'ermoeglicht', 'urspruenglich',
    'urspruengliches', 'lautstaerke', 'wiedergabelautstaerke', 'uebersteuert', 'nuetzlich', 'unterstuetzung',
    'sprachunterstuetzung', 'hebraeisch', 'zurueck', 'koennen', 'waehlen', 'auswaehlen', 'groesse', 'geraet',
    'verfuegbar', 'loeschen', 'heissen', 'menue', 'laenge', 'hoehe', 'staerke', 'spaeter', 'naechste',
    'zufaellig', 'gewuenscht', 'ausfuehren', 'erhoehen', 'verzoegerung', 'oeffnen', 'schliessen',
    'bildschimschoner', 'verticale', 'resourcen', 'zuhaben', 'benden', 'modis', 'vu_meter', 'größstmöglichen',
    'größstmögliche'],
};

// One word for one thing. A theme is a theme and a meter a meter in every
// text of a language: these are the second words the oldest texts carried
// beside the one the rest of the product uses, and two names that never
// were the product's (the predecessor's, renamed blindly, and its folder).
// A language without spaces between words is matched by the piece alone.
const SECOND_WORDS = {
  all: ['glassmeter', 'peppy_screensaver'],
  en: ['skin', 'skins'],
  de: ['thema', 'themas', 'themen', 'skin', 'skins'],
  es: ['skin', 'skins'],
  fr: ['compteur', 'compteurs', 'vu-mètre', 'vu-mètres', 'mètre', 'mètres', 'skin', 'skins'],
  it: ['skin'],
  nl: ['skin', 'skins'],
  pl: ['skórka', 'skórki', 'skórce', 'skórkę', 'skórek'],
  pt: ['skin', 'skins'],
  ru: ['скин', 'скины', 'скина', 'скине', 'скинов'],
};
const SECOND_PIECES = { ja: ['スキン'], zh: ['皮肤'] };

const PLUGIN = path.join(__dirname, '..', '..');
const UICONFIG = JSON.parse(fs.readFileSync(path.join(PLUGIN, 'UIConfig.json'), 'utf8'));
const KEY = /^TRANSLATE\.GLASS\.([A-Z0-9_]+)$/;

// Every control of the settings page, with the section it stands in.
function controls() {
  const out = [];
  for (const section of UICONFIG.sections) {
    for (const control of section.content || []) out.push(control);
  }
  return out;
}

// What the plugin's own code is, as one text: the page's definition, the
// plugin, the Manager and its pages. The tests and the texts themselves
// are no user of a text.
function source() {
  const parts = [];
  (function walk(dir) {
    for (const name of fs.readdirSync(dir).sort()) {
      const full = path.join(dir, name);
      if (fs.statSync(full).isDirectory()) {
        if (name === 'node_modules' || name === 'i18n' || name === 'test') continue;
        walk(full);
      } else if (/\.(js|json|html|sh|tmpl)$/.test(name)) {
        parts.push(fs.readFileSync(full, 'utf8'));
      }
    }
  })(PLUGIN);
  return parts.join('\n');
}

test('a language is written in its own letters', () => {
  const english = strings('en');
  const found = [];
  for (const language of Object.keys(UNSPELLED)) {
    assert.ok(LANGUAGES.includes(language), language + ' is shipped');
    const words = new RegExp('(^|[^\\p{L}])(' + UNSPELLED[language].join('|') + ')(?![\\p{L}])', 'iu');
    const own = strings(language);
    for (const key of Object.keys(own)) {
      const text = own[key];
      // A text still in English is another check's matter, and a name in
      // code or in braces is not prose.
      if (typeof text !== 'string' || text === english[key]) continue;
      const prose = text.replace(/\{[^}]*\}|`[^`]*`|<[^>]*>/g, ' ');
      const m = words.exec(prose);
      if (m) found.push(language + ' ' + key + ': "' + m[2] + '"');
    }
  }
  assert.deepStrictEqual(found, [], 'texts written without their language\'s letters');
});

test('one word for one thing in every language', () => {
  const found = [];
  for (const language of LANGUAGES) {
    const list = SECOND_WORDS.all.concat(SECOND_WORDS[language] || []);
    const words = new RegExp('(^|[^\\p{L}])(' + list.join('|') + ')(?![\\p{L}])', 'iu');
    const pieces = SECOND_PIECES[language] || [];
    const own = strings(language);
    for (const key of Object.keys(own)) {
      const prose = String(own[key]).replace(/<[^>]*>/g, ' ');
      const m = words.exec(prose);
      if (m) found.push(language + ' ' + key + ': "' + m[2] + '"');
      for (const piece of pieces) {
        if (prose.includes(piece)) found.push(language + ' ' + key + ': "' + piece + '"');
      }
    }
  }
  assert.deepStrictEqual(found, [], 'texts that use a second word for a thing, or a name that never was the product\'s');
});

test('a text that names a setting names it as its own settings page shows it', () => {
  // Every section, setting and choice of the page whose English name has
  // three words or more: a name that long is not said by accident.
  const english = strings('en');
  const keys = new Set();
  (function collect(node) {
    if (Array.isArray(node)) { node.forEach(collect); return; }
    if (!node || typeof node !== 'object') return;
    const m = typeof node.label === 'string' ? KEY.exec(node.label) : null;
    if (m && english[m[1]] && english[m[1]].trim().split(/\s+/).length >= 3) keys.add(m[1]);
    Object.keys(node).forEach(function (k) { collect(node[k]); });
  })(UICONFIG);
  assert.ok(keys.size >= 30, 'the page\'s longer names were found: ' + keys.size);
  const found = [];
  const escape = function (s) { return s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'); };
  for (const language of LANGUAGES) {
    const own = strings(language);
    for (const key of keys) {
      const label = own[key];
      if (typeof label !== 'string' || label.length < 8) continue;
      const lower = label.charAt(0).toLowerCase() + label.slice(1);
      const anyCase = new RegExp(escape(label), 'giu');
      const foreign = (label !== english[key]) ? new RegExp(escape(english[key]), 'iu') : null;
      for (const other of Object.keys(own)) {
        if (other === key) continue;
        const text = String(own[other]);
        for (const m of text.matchAll(anyCase)) {
          if (m[0] !== label && m[0] !== lower) found.push(language + ' ' + other + ' writes ' + key + ' as "' + m[0] + '"');
        }
        if (foreign && foreign.test(text)) found.push(language + ' ' + other + ' names ' + key + ' in English');
      }
    }
  }
  assert.deepStrictEqual(found, [], 'settings named otherwise than their page shows them');
});

test('every text of the settings page has a user, and every text asked for is there', () => {
  const english = strings('en');
  const code = source();
  // The Manager builds many of its keys at run time, so only the page's
  // family is held to having a user named in the code: nothing there is
  // built but the limit toasts, which name a setting's own label.
  const unused = Object.keys(english).filter(function (key) {
    if (key.indexOf('MANAGER_') === 0) return false;
    return !new RegExp('(^|[^A-Z0-9_])' + key + '(?![A-Z0-9_])').test(code);
  });
  assert.deepStrictEqual(unused, [], 'texts nothing shows');
  const asked = new Set();
  for (const m of fs.readFileSync(path.join(PLUGIN, 'UIConfig.json'), 'utf8').matchAll(/TRANSLATE\.GLASS\.([A-Z0-9_]+)/g)) asked.add(m[1]);
  // A name the plugin writes whole is asked for as it stands; one it ends
  // by a choice's value ('GLASS.INTERACTIVE_' + ...) is the start of a
  // family, and the family is there.
  const families = [];
  for (const m of fs.readFileSync(path.join(PLUGIN, 'index.js'), 'utf8').matchAll(/'GLASS\.([A-Z][A-Z0-9_]*)'(\s*\+)?/g)) {
    if (m[2]) families.push(m[1]); else asked.add(m[1]);
  }
  assert.ok(asked.size >= 150, 'the texts asked for were found: ' + asked.size);
  const missing = Array.from(asked).filter(function (key) { return typeof english[key] !== 'string'; });
  assert.deepStrictEqual(missing, [], 'texts asked for and not there');
  const empty = families.filter(function (start) {
    return !Object.keys(english).some(function (key) { return key.indexOf(start) === 0 && key.length > start.length; });
  });
  assert.deepStrictEqual(empty, [], 'families of texts asked for and not there');
  // A value held to its limits says so under the setting's own name.
  const limited = [];
  for (const m of fs.readFileSync(path.join(PLUGIN, 'index.js'), 'utf8').matchAll(/self\.minmax\('([A-Z0-9_]+)'/g)) limited.push(m[1]);
  assert.ok(limited.length >= 10, 'the settings held to limits were found: ' + limited.length);
  assert.deepStrictEqual(limited.filter(function (key) { return typeof english[key] !== 'string'; }), [], 'limits said under a name that is not there');
});

test('every choice of the settings page is in the page\'s language', () => {
  // A choice's words come from the texts. What stays as written: a
  // language's own name, and the X display by its number.
  const plain = [];
  for (const control of controls()) {
    if (control.id === 'language') continue;
    for (const option of control.options || []) {
      if (!KEY.test(String(option.label)) && !/^Display=\d$/.test(String(option.label))) plain.push(control.id + ': "' + option.label + '"');
    }
    if (control.value && typeof control.value === 'object' && control.value.label && !KEY.test(control.value.label) && !/^Display=\d$/.test(control.value.label)) {
      plain.push(control.id + ' (shown): "' + control.value.label + '"');
    }
  }
  assert.deepStrictEqual(plain, [], 'choices written in the page\'s definition in one language');
  // And the plugin sets no choice's words itself, but the display's number.
  const set = fs.readFileSync(path.join(PLUGIN, 'index.js'), 'utf8').split('\n')
    .filter(function (line) { return /\.value\.label\s*=\s*'/.test(line) && !/=\s*'Display='/.test(line); });
  assert.deepStrictEqual(set, [], 'choices written in the plugin in one language');
});

// What a fresh install has, read from what ships: the display's own
// configuration as the plugin writes it first, and the plugin's settings.
function shipped() {
  const out = {};
  for (const line of fs.readFileSync(path.join(PLUGIN, 'config', 'meter.txt.tmpl'), 'utf8').split('\n')) {
    const m = /^\s*([a-z][a-z0-9.]*)\s*=\s*(.*?)\s*$/.exec(line);
    if (m && !(m[1] in out)) out[m[1]] = m[2];
  }
  const config = JSON.parse(fs.readFileSync(path.join(PLUGIN, 'config.json'), 'utf8'));
  for (const key of Object.keys(config)) out['config:' + key] = String(config[key].value);
  return out;
}

// Each help text that states a default, with where the default ships. A
// text that states one and is not here fails: a default is said from what
// ships, or it is not said. 'hint' is the field's own hint, for a default
// that is the plugin's fallback and in no shipped file.
const DEFAULTS = {
  TIMEOUT_DOC: 'config:timeout',
  PERSIST_DURATION_DOC: 'config:persist_duration',
  PERSIST_DISPLAY_DOC: 'config:persist_display',
  RANDOMINTERVAL_DOC: 'random.meter.interval',
  SMOOTH_BUFFER_DOC: 'smooth.buffer.size',
  METER_SENSITIVITY_DOC: 'hint',
  FRAME_RATE_DOC: 'frame.rate',
  FORMAT_TYPE_MODE_DOC: 'playinfo.type.mode',
  ROTATION_QUALITY_DOC: 'rotation.quality',
  ROTATION_FPS_DOC: 'rotation.fps',
  ROTATION_SPEED_DOC: 'rotation.speed',
  SPOOL_LEFT_SPEED_DOC: 'spool.left.speed',
  SPOOL_RIGHT_SPEED_DOC: 'spool.right.speed',
  CHANGER_SPEED_DOC: 'changer.speed',
  REEL_DIRECTION_DOC: 'reel.direction',
  SCROLLING_MODE_DOC: 'scrolling.mode',
  SCROLLING_SPEED_ARTIST_DOC: 'scrolling.speed.artist',
  SCROLLING_SPEED_TITLE_DOC: 'scrolling.speed.title',
  SCROLLING_SPEED_ALBUM_DOC: 'scrolling.speed.album',
  QUEUE_MODE_DOC: 'queue.mode',
  TRANSITION_DURATION_DOC: 'hint',
  TRANSITION_COLOR_DOC: 'first',
  TRANSITION_OPACITY_DOC: 'hint',
};

test('a default a help text states is the default that ships', () => {
  const english = strings('en');
  const ships = shipped();
  const faults = [];
  const stated = [];
  for (const control of controls()) {
    const m = typeof control.doc === 'string' ? KEY.exec(control.doc) : null;
    if (!m) continue;
    const doc = m[1];
    const text = english[doc] || '';
    if (!/default/i.test(text.replace(/System default/g, ''))) continue;
    stated.push(doc);
    const from = DEFAULTS[doc];
    if (!from) { faults.push(doc + ' states a default and is not held to what ships'); continue; }
    const hint = control.attributes ? control.attributes[0].placeholder : undefined;
    let value = from === 'hint' ? String(hint) : from === 'first' ? String(control.options[0].value) : ships[from];
    if (value === undefined) { faults.push(doc + ': nothing ships under ' + from); continue; }
    // A field's own hint says the same as what ships.
    if (control.element === 'input' && Number(hint) !== Number(value)) faults.push(doc + ': the field\'s hint says ' + hint + ', what ships is ' + value);
    // The choice that ships, by the name the page gives it.
    let name = null;
    if (control.element === 'select') {
      const option = (control.options || []).find(function (o) { return String(o.value) === String(value); });
      if (!option) { faults.push(doc + ': no choice has the value that ships, ' + value); continue; }
      name = english[KEY.exec(option.label)[1]];
    }
    const said = /<b>Default: ([^<]*)<\/b>/.exec(text);
    if (said) {
      const first = said[1].split(' ')[0];
      if (name ? said[1] !== name : Number(first) !== Number(value)) faults.push(doc + ' says "Default: ' + said[1] + '", what ships is ' + (name || value));
      // The same number stands in every language's text.
      if (!name) {
        for (const language of LANGUAGES) {
          const own = String(strings(language)[doc]).replace(/<[^>]*>/g, ' ');
          if (!new RegExp('(^|[^0-9.,])' + first.replace('.', '[.,]') + '(?![0-9])').test(own)) faults.push(language + ' ' + doc + ' does not say the default ' + first);
        }
      }
      continue;
    }
    // Or one line of the choices is marked, and it is the one that ships.
    const marked = text.split('<br />').filter(function (line) { return /\(default[^)]*\)/.test(line); });
    if (marked.length !== 1) { faults.push(doc + ' marks ' + marked.length + ' lines as the default'); continue; }
    const head = /^<b>([^<]*):<\/b>/.exec(marked[0]);
    if (!head) { faults.push(doc + ': the default\'s line names no choice'); continue; }
    const right = name ? (name === head[1] || name.indexOf(head[1] + ' ') === 0)
      : Number(head[1].replace('%', '')) === Number(value);
    if (!right) faults.push(doc + ' marks "' + head[1] + '" as the default, what ships is ' + (name || value));
  }
  // A setting held here keeps saying its default: with the sentence would
  // go the reading of its field's hint.
  for (const doc of Object.keys(DEFAULTS)) {
    if (!stated.includes(doc)) faults.push(doc + ' no longer states its default');
  }
  assert.deepStrictEqual(faults, [], 'defaults stated that do not ship');
  assert.ok(stated.length >= 20, 'the help texts that state a default were found: ' + stated.length);
});
