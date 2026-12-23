'use strict';
// The browser module run as a page runs it, through the moments a page
// meets that no test on a machine can stand in for: a module in a browser
// has no system behind it, and what asks the system there (a clock, a
// thread) stops the module where it stands.
//
//   node scripts/face-module-check.js MODULE.wasm THEME_DIR
//
// MODULE.wasm is the module as built for a browser; THEME_DIR a shipped
// theme. The module is configured and started on the theme as the
// Manager's page does it, told what plays, and then taken through a
// forecast reading's end: the moment the display writes a line to its log.
// Every frame before, at and after that moment must come. A second
// reading arrives already over, as on a device whose clock runs ahead.
// The module's clock is the one this script hands to each frame, so the
// run takes no real time. Exits 1 with the module's own last words where
// it stops.
const fs = require('fs');
const path = require('path');

const [modulePath, themeDir] = process.argv.slice(2);
if (!modulePath || !themeDir) {
  console.error('face-module-check.js MODULE.wasm THEME_DIR');
  process.exit(2);
}
const theme = path.basename(path.resolve(themeDir));
const encoder = new TextEncoder();
const decoder = new TextDecoder();

async function main() {
  const { instance } = await WebAssembly.instantiate(fs.readFileSync(modulePath), {});
  const ex = instance.exports;
  const memory = () => new Uint8Array(ex.memory.buffer);
  const withBytes = (b, fn) => { const ptr = ex.alloc(b.length); memory().set(b, ptr); try { return fn(ptr, b.length); } finally { ex.free(ptr, b.length); } };
  const answer = () => { const ptr = ex.answer_ptr(), len = ex.answer_len(); return decoder.decode(memory().subarray(ptr, ptr + len)); };
  const ask = (name, text) => withBytes(encoder.encode(text), (ptr, len) => ({ code: ex[name](ptr, len), answer: answer() }));
  // A step of the run, named: where the module stops, its own words say why.
  const step = (what, fn) => {
    try { return fn(); } catch (e) {
      let said = '';
      try { said = answer(); } catch (again) { said = String(again && again.message); }
      throw new Error(what + ': the module stopped (' + String(e && e.message) + '); it said: ' + said);
    }
  };

  const config = {
    version: 'v1', theme: theme, meter: 'random',
    files: {
      meter: '[current]\nbase.folder = /data/INTERNAL/glass/templates\nmeter.folder = ' + theme + '\nmeter = random\nfont.path = /volumio/fonts\nframe.rate = 30\n',
      spectrum: '[current]\nbase.folder = /x\nspectrum.folder = ' + theme + '\n'
    },
    assets: { fonts: [], icons: [], webfonts: [], custom: [] }
  };
  const configured = step('configure', () => ask('configure', JSON.stringify(config)));
  if (configured.code) throw new Error('configure: ' + configured.answer);
  for (const name of fs.readdirSync(themeDir)) {
    const file = path.join(themeDir, name);
    if (!fs.statSync(file).isFile()) continue;
    step('put ' + name, () => withBytes(encoder.encode('templates/' + theme + '/' + name), (pp, pl) => withBytes(fs.readFileSync(file), (dp, dl) => ex.put_file(pp, pl, dp, dl))));
  }
  const started = step('start', () => ask('start', ''));
  if (started.code) throw new Error('start: ' + started.answer);
  const width = ex.frame_width(), height = ex.frame_height();

  // A fixed moment for the module's clock, in seconds since 1970.
  const T = 1800000000;
  const line = (object) => step('line ' + object.kind, () => withBytes(encoder.encode(JSON.stringify(object)), (ptr, len) => ex.event(ptr, len)));
  const reading = (until) => ({
    kind: 'weather', place: 'A place', unit: 'C', now: 11.5, code: 3, day: true, today: 61, low: 8.9, high: 17.2, rain: 64,
    at: until - 10800, until: until, hours: [{ hour: 7, temp: 9.5, code: 2, day: true }], days: [{ weekday: 3, code: 61, low: 8.9, high: 17.2 }]
  });
  let frames = 0;
  const frame = (seconds) => {
    const ptr = step('the frame at ' + seconds.toFixed(1) + ' s', () => ex.frame(BigInt(Math.round((T + seconds) * 1000))));
    if (!ptr) throw new Error('the frame at ' + seconds.toFixed(1) + ' s: no frame came');
    frames++;
  };
  const run = (from, to) => { for (let s = from; s <= to; s += 0.1) frame(s); };

  if (line({ kind: 'state', state: { status: 'stop', title: '', artist: '' } })) throw new Error('the state line was not understood');
  // A reading that ends thirty seconds on: frames up to it, across it, past it.
  if (line(reading(T + 30))) throw new Error('the forecast line was not understood');
  run(0, 5);
  run(29, 36);
  // A newer reading brings the forecast back, and ends in its turn.
  if (line(reading(T + 60))) throw new Error('the forecast line was not understood');
  run(36.1, 40);
  run(59, 66);
  // A reading that is over as it arrives: a device whose clock runs ahead.
  if (line(reading(T - 100))) throw new Error('the forecast line was not understood');
  run(66.1, 70);
  console.log('face-module-check: ' + path.basename(modulePath) + ' on ' + theme + ' (' + width + 'x' + height + '): ' + frames + ' frames through three readings\' ends, the module ran on');
}

main().catch((e) => { console.error('face-module-check: ' + e.message); process.exit(1); });
