'use strict';
// The numbers of bars in a theme's spectrum.txt, made to say what its
// designs show.
//
// A design (a section with `style`) names its number of bars with `bins`,
// and the display draws that many. Before it did, a theme was drawn whole
// at the most bands any of its sections named, whatever each design said:
// a file could say 64 in one design and 256 in another and both showed
// 256. A file written then is corrected once, so that it says what it
// shows and looks the same when its numbers are followed: every design's
// number that differs from what the theme was measured at is set to that.
// Nothing else of the file moves: its comments, its spacing, its order,
// its line ends.
//
// The correction runs once for the themes a player holds when it first
// starts as a version that follows the numbers, and on a single theme when
// the Manager is asked. A marker kept with the themes records that it ran,
// what it changed and what it could not read or write.

const fs = require('fs');
const path = require('path');

// The most bands a theme can be measured at.
const MOST = 256;
// The styles the analyser draws; any other section is no design.
const STYLES = ['bars', 'graph', 'area', 'line', 'dots', 'waterfall', 'spectrogram'];
// The original of a corrected file, kept beside it.
const KEPT = 'spectrum.txt.before-bars';
// The marker, in the folder the themes' folders stand in.
const MARKER = '.bar-numbers.json';

// A spectrum.txt as its lines, each with its line end kept apart, and its
// sections: for each its name, whether it is a design, and the lines that
// name its number.
function read(text) {
  const lines = String(text).split('\n').map(function (raw) {
    const cr = raw.endsWith('\r');
    return { body: cr ? raw.slice(0, -1) : raw, end: cr ? '\r' : '' };
  });
  const sections = [];
  let current = null;
  lines.forEach(function (line, index) {
    const body = index === 0 ? line.body.replace(/^﻿/, '') : line.body;
    const head = /^\s*\[([^\]]+)\]\s*$/.exec(body);
    if (head) {
      current = { name: head[1].trim(), design: false, bins: [] };
      sections.push(current);
      return;
    }
    if (!current || /^\s*[#;]/.test(body)) return;
    const style = /^\s*style\s*=\s*(.*)$/.exec(body);
    if (style) { current.design = STYLES.indexOf(style[1].trim().toLowerCase()) !== -1; return; }
    const bins = /^(\s*bins\s*=\s*)(\d+)(.*)$/.exec(body);
    if (bins) current.bins.push({ index: index, value: parseInt(bins[2], 10), before: bins[1], after: bins[3] });
  });
  return { lines: lines, sections: sections };
}

// A section's number as the player reads it: the last one it names.
function numberOf(section) {
  return section.bins.length ? section.bins[section.bins.length - 1].value : 0;
}

// What a theme is measured at, as the plugin takes it from the file: the
// most bands any section but `current` names, at most 256; 0 where none
// names a number.
function measured(text) {
  const most = read(text).sections
    .filter(function (s) { return s.name !== 'current'; })
    .reduce(function (m, s) { return Math.max(m, numberOf(s)); }, 0);
  return Math.min(MOST, most);
}

// The text with every design's number set to what the theme is measured
// at, and what was changed: [{ design, from, to }]. The same text, and
// nothing changed, where every design says it already or none names one.
function evened(text) {
  const parsed = read(text);
  const to = measured(text);
  const changed = [];
  if (to > 0) {
    parsed.sections.forEach(function (section) {
      const from = numberOf(section);
      if (!section.design || section.name === 'current' || from <= 0 || from === to) return;
      section.bins.forEach(function (line) {
        const kept = parsed.lines[line.index];
        // A byte order mark before the first line stays where it was.
        const mark = line.index === 0 && kept.body.charCodeAt(0) === 0xFEFF ? '﻿' : '';
        kept.body = mark + line.before + String(to) + line.after;
      });
      changed.push({ design: section.name, from: from, to: to });
    });
  }
  return {
    text: changed.length ? parsed.lines.map(function (l) { return l.body + l.end; }).join('\n') : String(text),
    changed: changed,
    measured: to
  };
}

// One theme's file corrected in place: the original kept beside it the
// first time, the new text written beside and moved over it. Says what
// was changed, or `error` with the reason where the file could not be read
// or written; a theme without the file is nothing to do.
function correctFile(file) {
  let text;
  try {
    text = fs.readFileSync(file, 'utf8');
  } catch (e) {
    return e && e.code === 'ENOENT' ? { changed: [] } : { changed: [], error: 'read: ' + (e && e.message ? e.message : e) };
  }
  const result = evened(text);
  if (!result.changed.length) return { changed: [], measured: result.measured };
  try {
    const kept = path.join(path.dirname(file), KEPT);
    if (!fs.existsSync(kept)) fs.writeFileSync(kept, text);
    const tmp = file + '.bars-tmp';
    fs.writeFileSync(tmp, result.text);
    fs.renameSync(tmp, file);
  } catch (e) {
    return { changed: [], measured: result.measured, error: 'write: ' + (e && e.message ? e.message : e) };
  }
  return { changed: result.changed, measured: result.measured };
}

// The marker of a themes' root, or null where the correction has not run.
function marker(root) {
  try {
    const record = JSON.parse(fs.readFileSync(path.join(root, MARKER), 'utf8'));
    return record && typeof record === 'object' ? record : null;
  } catch (e) {
    return null;
  }
}

// Every theme under a spectrum themes' folder corrected, once: where the
// marker in `root` is there nothing is done and it is given back. Else each
// folder's spectrum.txt is corrected, and the marker written with the
// version, the time, what was changed per theme and what failed per theme.
// A marker that cannot be written is said (`markerError`): the correction
// then runs again at the next start, and finds nothing left to change.
function correctOnce(root, spectrumBase, version) {
  const done = marker(root);
  if (done) return { ran: false, record: done };
  const record = { version: String(version || ''), at: new Date().toISOString(), themes: {}, failed: {} };
  let folders = [];
  try {
    folders = fs.readdirSync(spectrumBase, { withFileTypes: true })
      .filter(function (d) { return d.isDirectory() && d.name.charAt(0) !== '.'; })
      .map(function (d) { return d.name; })
      .sort();
  } catch (e) { /* no spectrum themes yet */ }
  folders.forEach(function (folder) {
    const result = correctFile(path.join(spectrumBase, folder, 'spectrum.txt'));
    if (result.error) record.failed[folder] = result.error;
    else if (result.changed.length) record.themes[folder] = result.changed;
  });
  const out = { ran: true, record: record };
  try {
    fs.mkdirSync(root, { recursive: true });
    const tmp = path.join(root, MARKER + '.tmp');
    fs.writeFileSync(tmp, JSON.stringify(record, null, 1));
    fs.renameSync(tmp, path.join(root, MARKER));
  } catch (e) {
    out.markerError = e && e.message ? e.message : String(e);
  }
  return out;
}

// What a theme's file says of its designs' numbers, for the sheet and Find
// a problem: what it is measured at, each design's own number, and whether
// they differ among themselves. Null where there is no file.
function facts(file) {
  let text;
  try { text = fs.readFileSync(file, 'utf8'); } catch (e) { return null; }
  const designs = read(text).sections
    .filter(function (s) { return s.design && s.name !== 'current'; })
    .map(function (s) { return { design: s.name, bins: Math.min(MOST, numberOf(s)) }; });
  const named = designs.filter(function (d) { return d.bins > 0; }).map(function (d) { return d.bins; });
  return {
    measured: measured(text),
    designs: designs,
    differ: named.some(function (n) { return n !== named[0]; })
  };
}

module.exports = { MOST, KEPT, MARKER, measured, evened, correctFile, correctOnce, marker, facts };
