'use strict';
// Where what the player plays goes, read from the player's ALSA file as it
// stands now: the path from Volumio's own PCM (`volumio`) down, each PCM to
// the one it hands on to. Volumio's own outputs (its Play here in a
// browser, Cast, Sonos, a multiroom group) put a switch on that path, a PCM
// of type `volumioswitch` that hands on to whichever PCM a small file
// names at the moment. The switch stands above the tap, so while it names
// a target that does not lead to the tap, the tap is handed nothing: the
// meters rest and Play here has no sound, and no restart changes that.
// The rings alone cannot tell that from a source that plays below the tap;
// the path can.

const fsp = require('fs').promises;

const ASOUND = '/etc/asound.conf';
const START = 'volumio';
const TAP = 'Glass';
// Longer than any chain Volumio builds; a file that names itself in a
// circle ends here.
const MAX_STEPS = 32;

// An ALSA file without its comments: a `#` outside a quoted string to the
// end of its line.
function plain(text) {
  return String(text || '').split('\n').map(function (line) {
    let quoted = false;
    for (let i = 0; i < line.length; i++) {
      if (line[i] === '"') quoted = !quoted;
      else if (line[i] === '#' && !quoted) return line.slice(0, i);
    }
    return line;
  }).join('\n');
}

// The word after `key` in a block's text, quoted or bare.
function wordAfter(body, key) {
  const m = new RegExp('(?:^|[\\s{;])' + key + '\\s+(?:"([^"]*)"|([^\\s;{}"]+))').exec(body);
  return m ? (m[1] !== undefined ? m[1] : m[2]) : null;
}

// Every `pcm.NAME { ... }` of the file: its type, the PCM it hands on to
// (`slave.pcm "X"`, or `pcm "X"` inside a `slave { }`), and for a switch
// the file that names its target. A later definition of a name stands, as
// ALSA has it.
function pcms(text) {
  const src = plain(text);
  const found = {};
  const open = /(?:^|\n)[ \t]*pcm\.(!?[A-Za-z0-9_.-]+)[ \t]*\{/g;
  let m;
  while ((m = open.exec(src)) !== null) {
    let depth = 1;
    let i = open.lastIndex;
    let quoted = false;
    for (; i < src.length && depth > 0; i++) {
      const c = src[i];
      if (c === '"') quoted = !quoted;
      else if (!quoted && c === '{') depth++;
      else if (!quoted && c === '}') depth--;
    }
    if (depth !== 0) break;
    const body = src.slice(open.lastIndex, i - 1);
    let slave = wordAfter(body, 'slave\\.pcm');
    if (slave === null) {
      const inner = /(?:^|[\s{;])slave\s*\{([^{}]*)\}/.exec(body);
      if (inner) slave = wordAfter(inner[1], 'pcm');
    }
    found[m[1].replace(/^!/, '')] = { type: wordAfter(body, 'type'), slave: slave, targetFile: wordAfter(body, 'target_file') };
    open.lastIndex = i;
  }
  return found;
}

// The path from `volumio` down. `readTarget(file)` gives a switch's target
// file as text, or throws. The answer: `route` is `tap` where the path
// reaches Glass's tap, `away` where a switch on it names a target that
// does not lead there, `unknown` where the path could not be followed
// (nothing is claimed then); `switch` is the first switch met above the
// tap, with the PCM its file names now; `steps` the names passed.
async function follow(text, readTarget) {
  const table = pcms(text);
  const steps = [];
  let sw = null;
  let name = START;
  for (let n = 0; n < MAX_STEPS && name; n++) {
    const pcm = table[name];
    if (!pcm || steps.indexOf(name) !== -1) break;
    steps.push(name);
    if (name === TAP && pcm.type === 'evotap') return { route: 'tap', switch: sw, steps: steps };
    if (pcm.type === 'volumioswitch') {
      let target = null;
      try { target = String(await readTarget(pcm.targetFile)).trim().split(/\s+/)[0] || null; } catch (e) { target = null; }
      if (!sw) sw = { pcm: name, target: target };
      // A switch whose file cannot be read: where the sound goes is not known.
      if (!target) return { route: 'unknown', switch: sw, steps: steps };
      name = target;
    } else {
      name = pcm.slave;
    }
  }
  // The path ended short of the tap. Past a switch that is the switch's
  // doing, and its target is where the sound goes; with no switch on the
  // way the file is of a shape this reading does not know.
  return { route: sw && sw.target ? 'away' : 'unknown', switch: sw, steps: steps };
}

// The path on this player now; `unknown` where the ALSA file cannot be read.
async function soundPath(file) {
  let text = '';
  try { text = await fsp.readFile(file || ASOUND, 'utf8'); } catch (e) { return { route: 'unknown', switch: null, steps: [] }; }
  return follow(text, function (target) {
    if (!target) throw new Error('no target file');
    return fsp.readFile(target, 'utf8');
  });
}

module.exports = { soundPath, follow, pcms, ASOUND };
