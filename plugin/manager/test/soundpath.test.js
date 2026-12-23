'use strict';

const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { soundPath, follow, pcms } = require('../soundpath');

// A player's ALSA file in the shape Volumio writes it: its own PCM first,
// then each plugin's piece. `SWITCH` is the piece of Volumio's own outputs
// (a switch whose target a file names, the way to the stream, the way to
// the player's own output, and a null), `TAP` Glass's, `OTHER` another
// plugin's tap between the two.
const HEAD = [
  'pcm.!default {',
  '    type             empty',
  '    slave.pcm       "volumio"',
  '}',
  ''
].join('\n');
const first = (to) => ['pcm.volumio {', '    type             empty', '    slave.pcm       "' + to + '"', '}', ''].join('\n');
const SWITCH = (dir, next) => [
  '# This PCM hands on to the PCM a file names { not a block }',
  'pcm.volumioMultiRoomServer {',
  '   type volumioswitch',
  '   target_file "' + dir + '/server.target"',
  '   control_fifo "' + dir + '/server.fifo"',
  '   #$format_append_conf',
  '}',
  'pcm.volumioMultiRoomClient {',
  '   type volumioswitch',
  '   target_file "' + dir + '/client.target"',
  '}',
  'pcm.volumioMultiRoom {',
  '    type plug',
  '    slave {',
  '        pcm "volumioMultiRoomFIFO"',
  '        rate 48000',
  '        format "S16_LE"',
  '    }',
  '    rate_converter "speexrate_medium"',
  '}',
  'pcm.volumioMultiRoomFIFO {',
  '    type volumiofifo',
  '    fifo "' + dir + '/fifo"',
  '}',
  'pcm.volumioLocalPlayback {',
  '    type empty',
  '    slave.pcm "postMultiRoom"',
  '}',
  'pcm.volumioDiscard {',
  '    type null',
  '}',
  'pcm.postMultiRoom {',
  '    type             empty',
  '    slave.pcm       "' + next + '"',
  '}',
  ''
].join('\n');
const OTHER = [
  'pcm.Outcast {',
  '  type evotap',
  '  slave.pcm "postOutcast"',
  '  tag "outcast"',
  '}',
  'pcm.postOutcast {',
  '    type             empty',
  '    slave.pcm       "Glass"',
  '}',
  ''
].join('\n');
const TAP = [
  '#------ Glass section -------',
  'pcm.Glass {',
  '  type evotap',
  '  slave.pcm "postglass"',
  '  tag "glass" # the ring\'s name',
  '  audio 1',
  '}',
  'pcm.spotify {',
  '  type evotap',
  '  slave.pcm "postglass"',
  '}',
  'pcm.postglass {',
  '  type empty',
  '  slave.pcm "postGlass"',
  '}',
  '#------ End of Glass section ------',
  'pcm.postGlass {',
  '    type             empty',
  '    slave.pcm       "volumioOutput"',
  '}',
  'pcm.volumioOutput {',
  '    type plug',
  '    slave.pcm "volumioHw"',
  '}',
  'pcm.volumioHw {',
  '    type hw',
  '    card "Headphones"',
  '}',
  ''
].join('\n');

const names = (targets) => (file) => {
  const key = path.basename(String(file));
  if (!(key in targets)) throw new Error('ENOENT');
  return targets[key];
};

test('the file is read into its PCMs: type, the PCM handed on to, a switch\'s file', function () {
  const table = pcms(HEAD + first('volumioMultiRoomServer') + SWITCH('/tmp/x', 'Glass') + TAP);
  assert.deepStrictEqual(table.default, { type: 'empty', slave: 'volumio', targetFile: null });
  assert.deepStrictEqual(table.volumioMultiRoomServer, { type: 'volumioswitch', slave: null, targetFile: '/tmp/x/server.target' });
  // A slave written as a block, and a comment that holds braces.
  assert.deepStrictEqual(table.volumioMultiRoom, { type: 'plug', slave: 'volumioMultiRoomFIFO', targetFile: null });
  assert.deepStrictEqual(table.Glass, { type: 'evotap', slave: 'postglass', targetFile: null });
  assert.deepStrictEqual(table.volumioDiscard, { type: 'null', slave: null, targetFile: null });
  assert.strictEqual(table.volumioHw.type, 'hw');
  // Bare words, and a later definition of a name stands.
  const bare = pcms('pcm.a {\n type empty\n slave.pcm b\n}\npcm.a {\n type empty\n slave.pcm c\n}\n');
  assert.strictEqual(bare.a.slave, 'c');
  assert.deepStrictEqual(pcms(''), {});
  assert.deepStrictEqual(pcms('pcm.open {\n type empty\n'), {});
});

test('with no switch on the path the sound reaches the tap, and nothing is said of a switch', async function () {
  const path0 = await follow(HEAD + first('Glass') + TAP, names({}));
  assert.deepStrictEqual(path0, { route: 'tap', switch: null, steps: ['volumio', 'Glass'] });
});

test('a switch that names the player\'s own output leads to the tap, another plugin\'s tap between or not', async function () {
  const text = HEAD + first('volumioMultiRoomServer') + SWITCH('/tmp/x', 'Glass') + TAP;
  const local = await follow(text, names({ 'server.target': 'volumioLocalPlayback\n', 'client.target': 'volumioDiscard\n' }));
  assert.strictEqual(local.route, 'tap');
  assert.deepStrictEqual(local.switch, { pcm: 'volumioMultiRoomServer', target: 'volumioLocalPlayback' });
  assert.deepStrictEqual(local.steps, ['volumio', 'volumioMultiRoomServer', 'volumioLocalPlayback', 'postMultiRoom', 'Glass']);
  const between = await follow(HEAD + first('volumioMultiRoomServer') + SWITCH('/tmp/x', 'Outcast') + OTHER + TAP, names({ 'server.target': 'volumioLocalPlayback\n' }));
  assert.strictEqual(between.route, 'tap');
  assert.deepStrictEqual(between.steps.slice(-3), ['Outcast', 'postOutcast', 'Glass']);
});

test('a switch that names Volumio\'s stream, or nothing, sends the sound away from the tap', async function () {
  const text = HEAD + first('volumioMultiRoomServer') + SWITCH('/tmp/x', 'Glass') + TAP;
  const stream = await follow(text, names({ 'server.target': 'volumioMultiRoom\n' }));
  assert.strictEqual(stream.route, 'away');
  assert.deepStrictEqual(stream.switch, { pcm: 'volumioMultiRoomServer', target: 'volumioMultiRoom' });
  assert.deepStrictEqual(stream.steps, ['volumio', 'volumioMultiRoomServer', 'volumioMultiRoom', 'volumioMultiRoomFIFO']);
  const discard = await follow(text, names({ 'server.target': 'volumioDiscard' }));
  assert.strictEqual(discard.route, 'away');
  assert.strictEqual(discard.switch.target, 'volumioDiscard');
  // A target the file does not hold is away all the same: it is not the tap.
  const other = await follow(text, names({ 'server.target': 'somewhereElse\n' }));
  assert.deepStrictEqual([other.route, other.switch.target], ['away', 'somewhereElse']);
});

test('where the path cannot be followed nothing is claimed', async function () {
  const text = HEAD + first('volumioMultiRoomServer') + SWITCH('/tmp/x', 'Glass') + TAP;
  // The switch's file is not there, or empty.
  const gone = await follow(text, names({}));
  assert.deepStrictEqual([gone.route, gone.switch], ['unknown', { pcm: 'volumioMultiRoomServer', target: null }]);
  assert.strictEqual((await follow(text, names({ 'server.target': '\n' }))).route, 'unknown');
  // No switch, and the path ends short of the tap: a shape not known.
  assert.strictEqual((await follow(HEAD + first('somewhere'), names({}))).route, 'unknown');
  assert.strictEqual((await follow('', names({}))).route, 'unknown');
  // A file that names itself in a circle ends.
  const circle = await follow('pcm.volumio {\n type empty\n slave.pcm "b"\n}\npcm.b {\n type empty\n slave.pcm "volumio"\n}\n', names({}));
  assert.deepStrictEqual([circle.route, circle.steps], ['unknown', ['volumio', 'b']]);
  // A PCM named as the tap that is no tap is not taken for it.
  const impostor = await follow(HEAD + first('Glass') + 'pcm.Glass {\n type null\n}\n', names({}));
  assert.strictEqual(impostor.route, 'unknown');
});

test('read from the files themselves: the switch followed as its file says at that moment', async function () {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'glass-soundpath-'));
  try {
    const file = path.join(dir, 'asound.conf');
    fs.writeFileSync(file, HEAD + first('volumioMultiRoomServer') + SWITCH(dir, 'Glass') + TAP);
    fs.writeFileSync(path.join(dir, 'server.target'), 'volumioLocalPlayback\n');
    assert.strictEqual((await soundPath(file)).route, 'tap');
    fs.writeFileSync(path.join(dir, 'server.target'), 'volumioMultiRoom\n');
    const away = await soundPath(file);
    assert.deepStrictEqual([away.route, away.switch.target], ['away', 'volumioMultiRoom']);
    fs.unlinkSync(path.join(dir, 'server.target'));
    assert.strictEqual((await soundPath(file)).route, 'unknown');
    assert.deepStrictEqual(await soundPath(path.join(dir, 'none.conf')), { route: 'unknown', switch: null, steps: [] });
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});
