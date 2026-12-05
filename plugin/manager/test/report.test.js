'use strict';

const test = require('node:test');
const assert = require('node:assert');
const R = require('../report');

const HEAD = ['Glass report: The forecast is missing', 'What I did and what I saw: waited', 'Reproduced between Oct 08 07:40:00 and Oct 08 07:41:30, with Glass logging at verbose (otherwise info).', 'System log: http://logs.example.org/x.html'];

test('the report is the head, a blank line, the diagnosis and the sheet, the diagnosis ending in one blank line', () => {
  const made = R.compose(HEAD, 'Diagnosis\n  Checked: a\n', 'volumio · Glass 0.9.8\n\nPlayer\n  Glass: 0.9.8\n');
  assert.strictEqual(made.text, HEAD.join('\n') + '\n\nDiagnosis\n  Checked: a\n\nvolumio · Glass 0.9.8\n\nPlayer\n  Glass: 0.9.8\n');
  assert.strictEqual(made.rest, 'Diagnosis\n  Checked: a\n\nvolumio · Glass 0.9.8\n\nPlayer\n  Glass: 0.9.8\n');
  assert.strictEqual(R.compose(HEAD, '', 'sheet\n').text, HEAD.join('\n') + '\n\nsheet\n', 'no diagnosis, no blank line for it');
  assert.strictEqual(R.compose(HEAD, 'Diagnosis\n\n\n', '').text, HEAD.join('\n') + '\n\nDiagnosis\n\n', 'extra blank lines after the diagnosis are one');
});

test('a forum post carries the whole report where it fits, else the start of it and a word on where the whole is', () => {
  const short = R.forForum('a short report\nof two lines', '[cut]');
  assert.deepStrictEqual(short, { text: 'a short report\nof two lines', trimmed: false });
  const lines = [];
  for (let i = 0; i < 4000; i++) lines.push('line ' + i + ' of the sheet');
  const long = lines.join('\n');
  assert.ok(long.length > R.FORUM_MAX);
  const post = R.forForum(long, '[The sheet is in the downloaded report.]');
  assert.strictEqual(post.trimmed, true);
  assert.ok(post.text.length <= R.FORUM_MAX, 'fits a post: ' + post.text.length);
  assert.ok(post.text.endsWith('\n\n[The sheet is in the downloaded report.]'));
  assert.ok(/of the sheet\n\n\[/.test(post.text), 'cut at a line end');
  const tiny = R.forForum('abcdefghij', '[n]', 8);
  assert.deepStrictEqual(tiny, { text: 'abc\n\n[n]', trimmed: true }, 'with no line end to cut at, cut where there is room');
});

test('an issue by link carries the report in a fenced block while the link can, else the head and the paste note', () => {
  const body = R.issueBody(HEAD, 'Diagnosis\n  Checked: a\n\nsheet\n', 'paste it');
  assert.strictEqual(body, HEAD.join('\n') + '\n\n```\nDiagnosis\n  Checked: a\n\nsheet\n```\n');
  const big = R.issueBody(HEAD, 'x'.repeat(10000), 'The full report is on your clipboard: paste it here.');
  assert.strictEqual(big, HEAD.join('\n') + '\n\nThe full report is on your clipboard: paste it here.');
  assert.strictEqual(R.issueBody(HEAD, 'small', 'paste', 10), HEAD.join('\n') + '\n\npaste', 'the limit is the encoded length');
});

test('the downloaded report is named by the player and the minute, in safe characters', () => {
  const at = new Date(2026, 9, 8, 7, 5).getTime();
  assert.strictEqual(R.fileName('volumio', at), 'glass-report-volumio-2026-10-08-07-05.txt');
  assert.strictEqual(R.fileName('my player/one', at), 'glass-report-my-player-one-2026-10-08-07-05.txt');
  assert.strictEqual(R.fileName('', at), 'glass-report-player-2026-10-08-07-05.txt');
});

const BOXES = { volumio: '4.231', glass: '0.11.74', device: 'Raspberry Pi 5 Model B Rev 1.0, 7.8 GB', screen: 'screen 1920x1080 \u00b7 theme 1920x1080\nHDMI-A-1: 1920\u00d71080', theme: '1920x1080_example \u00b7 One meter: Example Touch', source: '', profile: 'Custom \u00b7 30 fps', log: 'http://logs.example.org/x.html' };
const asked = (link) => new URL(link).searchParams;

test('an issue\'s title is what it is about and the reporter\'s words in one line, cut without halving a character', () => {
  assert.strictEqual(R.issueTitle('The forecast is missing', '  waited\n and  saw nothing '), 'The forecast is missing: waited and saw nothing');
  assert.strictEqual(R.issueTitle('Remote', 'x'.repeat(200)), 'Remote: ' + 'x'.repeat(70));
  const emoji = R.issueTitle('Remote', 'y'.repeat(69) + '\ud83c\udfb5 after');
  assert.strictEqual(emoji, 'Remote: ' + 'y'.repeat(69), 'a character of two halves at the cut is left out whole');
  assert.doesNotThrow(() => encodeURIComponent(emoji));
});

test('the link opens the form and fills its text boxes by their ids; a box the reporting side does not know is left out', () => {
  const link = R.issueLink('foonerd/glass', 'The forecast is missing: waited', BOXES, HEAD, 'Diagnosis\n  Checked: a\n\nsheet\n', 'paste it');
  assert.ok(link.startsWith('https://github.com/foonerd/glass/issues/new?template=report-a-problem.yml&title='), link.slice(0, 90));
  const q = asked(link);
  assert.strictEqual(q.get('template'), R.ISSUE_FORM);
  assert.strictEqual(q.get('title'), 'The forecast is missing: waited');
  assert.strictEqual(q.get('volumio'), '4.231');
  assert.strictEqual(q.get('glass'), '0.11.74');
  assert.strictEqual(q.get('device'), 'Raspberry Pi 5 Model B Rev 1.0, 7.8 GB');
  assert.strictEqual(q.get('screen'), 'screen 1920x1080 \u00b7 theme 1920x1080; HDMI-A-1: 1920\u00d71080', 'a box of one line carries its lines as one');
  assert.strictEqual(q.get('profile'), 'Custom \u00b7 30 fps');
  assert.strictEqual(q.get('log'), 'http://logs.example.org/x.html');
  assert.strictEqual(q.get('happened'), R.issueBody(HEAD, 'Diagnosis\n  Checked: a\n\nsheet\n', 'paste it'), 'What happened is the report as an issue carries it');
  ['source', 'expected', 'steps', 'body', 'reproduced'].forEach((id) => assert.strictEqual(q.get(id), null, id + ' is not in the link'));
  const known = ['template', 'title'].concat(R.ISSUE_BOXES);
  Array.from(q.keys()).forEach((key) => assert.ok(known.includes(key), key + ' is the form\'s'));
  assert.deepStrictEqual(Array.from(q.keys()), ['template', 'title', 'volumio', 'glass', 'device', 'screen', 'theme', 'profile', 'happened', 'log'], 'in the form\'s order');
  assert.strictEqual(asked(R.issueLink('foonerd/glass-evo', 't', null, HEAD, 'r\n', 'p')).get('happened'), R.issueBody(HEAD, 'r\n', 'p'), 'with no box known the report still goes');
});

test('the link stays within what an address carries: the report gives way to the paste note, a long account is cut before it, a long box is cut', () => {
  const size = (link) => link.slice(link.indexOf('?') + 1).length;
  const big = R.issueLink('foonerd/glass', 'a title', BOXES, HEAD, 'x'.repeat(10000), 'The full report is on your clipboard: paste it here.');
  assert.ok(size(big) <= R.ISSUE_MAX, 'a long report: ' + size(big));
  assert.strictEqual(asked(big).get('happened'), HEAD.join('\n') + '\n\nThe full report is on your clipboard: paste it here.');
  // The boxes take of the room the report has: one that fits alone gives way beside them.
  const rest = 'y'.repeat(R.ISSUE_MAX - encodeURIComponent(R.issueBody(HEAD, '\n', 'paste')).length - 50) + '\n';
  assert.ok(R.issueBody(HEAD, rest, 'paste').includes('```'), 'fits an address alone');
  assert.strictEqual(asked(R.issueLink('foonerd/glass', 'a title', BOXES, HEAD, rest, 'paste')).get('happened'), HEAD.join('\n') + '\n\npaste');
  const longHead = [HEAD[0], 'What I did and what I saw: ' + '\u97f3\u4e50 '.repeat(4000), HEAD[2], HEAD[3]];
  const cutLink = R.issueLink('foonerd/glass', 'a title', BOXES, longHead, 'sheet\n', 'paste it here');
  assert.ok(size(cutLink) <= R.ISSUE_MAX, 'a long account: ' + size(cutLink));
  const happened = asked(cutLink).get('happened');
  assert.ok(happened.startsWith(HEAD[0] + '\nWhat I did and what I saw: \u97f3\u4e50 '), 'the account\'s start is there');
  assert.ok(happened.endsWith('\n\npaste it here'), 'and the note after the cut');
  const wide = Object.assign({}, BOXES, { screen: '\u5c4f\u5e55'.repeat(500), theme: 'z'.repeat(5000) });
  const wideLink = R.issueLink('foonerd/glass', 'a title', wide, HEAD, 'sheet\n', 'paste');
  assert.ok(size(wideLink) <= R.ISSUE_MAX, 'long boxes: ' + size(wideLink));
  assert.ok(encodeURIComponent(asked(wideLink).get('screen')).length <= R.BOX_MAX && asked(wideLink).get('screen').startsWith('\u5c4f\u5e55'));
  assert.strictEqual(asked(wideLink).get('theme'), 'z'.repeat(R.BOX_MAX));
});

test('half a character in the reporter\'s words does not stop the link', () => {
  const head = [HEAD[0], 'What I did and what I saw: broken \ud83c here', HEAD[2], HEAD[3]];
  let link = '';
  assert.doesNotThrow(() => { link = R.issueLink('foonerd/glass', R.issueTitle('A', 'broken \ud83c here'), BOXES, head, 'sheet\n', 'paste'); });
  assert.ok(asked(link).get('happened').includes('broken  here'));
});

test('the boxes are named once each, the boxes of several lines among them', () => {
  assert.strictEqual(new Set(R.ISSUE_BOXES).size, R.ISSUE_BOXES.length);
  R.ISSUE_AREAS.forEach((id) => assert.ok(R.ISSUE_BOXES.includes(id), id));
});
