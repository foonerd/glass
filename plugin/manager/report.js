// The report a capture ends in: its text from the head lines, the diagnosis
// and the sheet; the forms it is handed over in, a forum post, a GitHub
// issue's link, a file. Pure, and one script for the page and for its
// tests: the Manager's page and a remote's page load it as GlassReport.
(function (root, make) {
  if (typeof module === 'object' && module.exports) module.exports = make();
  else root.GlassReport = make();
})(this, function () {
  'use strict';

  // A forum post's size: Discourse allows 32,000 characters; room is left
  // for the poster's own words around the report.
  var FORUM_MAX = 30000;
  // What a link to a new GitHub issue may carry after the question mark,
  // URL-encoded.
  var ISSUE_MAX = 6000;
  // The form a new issue is written through on GitHub, the same file in
  // glass and in glass-evo (.github/ISSUE_TEMPLATE/), and its text boxes by
  // their ids, in the form's order: a link fills a text box by its id, and no
  // other kind of box (the tick is the reporter's own). ISSUE_AREAS are the
  // boxes of several lines. scripts/check.sh holds both lists to the form.
  var ISSUE_FORM = 'report-a-problem.yml';
  var ISSUE_BOXES = ['volumio', 'glass', 'device', 'screen', 'theme', 'source', 'profile', 'happened', 'expected', 'steps', 'log'];
  var ISSUE_AREAS = ['happened', 'expected', 'steps'];
  // What a box of one line may take of the address, URL-encoded.
  var BOX_MAX = 600;

  // The report: the head lines, a blank line, the diagnosis, the sheet.
  // `rest` is what follows the head, for an issue's fenced block.
  function compose(head, diagnosisText, sheetText) {
    var rest = (diagnosisText ? String(diagnosisText).replace(/\n*$/, '\n') + '\n' : '') + (sheetText || '');
    return { text: head.join('\n') + '\n\n' + rest, rest: rest };
  }

  // The report for a forum post: whole where it fits, else cut at a line's
  // end with `note` in the cut's place, which says where the whole is.
  function forForum(text, note, max) {
    max = max || FORUM_MAX;
    text = String(text || '');
    if (text.length <= max) return { text: text, trimmed: false };
    var room = Math.max(1, max - String(note).length - 2);
    var cut = text.lastIndexOf('\n', room);
    if (cut < 1) cut = room;
    return { text: text.slice(0, cut) + '\n\n' + note, trimmed: true };
  }

  // The body of a GitHub issue opened by a link: the report where the link
  // can carry it, else the head and `pasteNote`, the whole being on the
  // clipboard either way.
  function issueBody(head, rest, pasteNote, max) {
    var body = head.join('\n') + '\n\n```\n' + rest + '```\n';
    return enc(body).length > (max || ISSUE_MAX) ? head.join('\n') + '\n\n' + pasteNote : body;
  }

  // A text cut to `max` characters without splitting one that takes two (an
  // emoji): half of one cannot be put into an address.
  function cut(text, max) {
    text = String(text === undefined || text === null ? '' : text);
    if (text.length <= max) return text;
    var end = Math.max(0, max);
    var last = text.charCodeAt(end - 1);
    if (last >= 0xD800 && last <= 0xDBFF) end -= 1;
    return text.slice(0, end);
  }
  // A text as an address carries it; half a character, which cannot be
  // carried, is left out.
  function enc(text) {
    try { return encodeURIComponent(text); } catch (e) {
      return encodeURIComponent(String(text).replace(/([\uD800-\uDBFF][\uDC00-\uDFFF])|[\uD800-\uDFFF]/g, function (all, whole) { return whole || ''; }));
    }
  }
  // The most of `text` that, with `tail` after it, takes `room` in an address.
  function fit(text, tail, room) {
    var lo = 0;
    var hi = text.length;
    while (lo < hi) {
      var mid = Math.ceil((lo + hi) / 2);
      if (enc(cut(text, mid) + tail).length <= room) lo = mid; else hi = mid - 1;
    }
    return cut(text, lo) + tail;
  }

  // An issue's title: what it is about, then the reporter's own words in one
  // line, 70 characters of them.
  function issueTitle(lead, said) {
    return lead + ': ' + cut(String(said || '').replace(/\s+/g, ' ').trim(), 70);
  }

  // The address that opens a new issue on GitHub through the form, its text
  // boxes filled: `boxes` is what the reporting side knows, by id, and a box
  // it does not know is left for the reporter. What happened is the report
  // as an issue's body carries it (issueBody): whole where the address has
  // room for it, else the head and `pasteNote`, and a head too long for the
  // address is cut before the note.
  function issueLink(repository, title, boxes, head, rest, pasteNote, max) {
    max = max || ISSUE_MAX;
    boxes = boxes || {};
    var value = function (id) {
      var text = String(boxes[id] === undefined || boxes[id] === null ? '' : boxes[id]).trim();
      return ISSUE_AREAS.indexOf(id) >= 0 ? text : fit(text.replace(/\s*\n\s*/g, '; '), '', BOX_MAX);
    };
    var before = ['template=' + ISSUE_FORM, 'title=' + enc(title)];
    var after = [];
    var seen = false;
    ISSUE_BOXES.forEach(function (id) {
      if (id === 'happened') { seen = true; return; }
      var text = value(id);
      if (text) (seen ? after : before).push(id + '=' + enc(text));
    });
    var room = max - before.concat(after).join('&').length - '&happened='.length;
    var body = issueBody(head, rest, pasteNote, room);
    if (enc(body).length > room) body = fit(head.join('\n'), '\n\n' + pasteNote, room);
    return 'https://github.com/' + repository + '/issues/new?' + before.concat(['happened=' + enc(body)], after).join('&');
  }

  // The file a downloaded report is saved as: the player's name and the
  // minute, in characters every file system takes.
  function fileName(host, whenMs) {
    var d = new Date(whenMs);
    var two = function (n) { return ('0' + n).slice(-2); };
    var stamp = d.getFullYear() + '-' + two(d.getMonth() + 1) + '-' + two(d.getDate()) + '-' + two(d.getHours()) + '-' + two(d.getMinutes());
    var name = String(host || '').replace(/[^A-Za-z0-9._-]+/g, '-').replace(/^-+|-+$/g, '') || 'player';
    return 'glass-report-' + name + '-' + stamp + '.txt';
  }

  return { compose: compose, forForum: forForum, issueBody: issueBody, issueTitle: issueTitle, issueLink: issueLink, fileName: fileName, FORUM_MAX: FORUM_MAX, ISSUE_MAX: ISSUE_MAX, ISSUE_FORM: ISSUE_FORM, ISSUE_BOXES: ISSUE_BOXES, ISSUE_AREAS: ISSUE_AREAS, BOX_MAX: BOX_MAX };
});
