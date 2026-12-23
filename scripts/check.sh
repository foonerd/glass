#!/bin/bash
# The workshop pass CI runs: formatting, lints with warnings denied, tests,
# and the documentation with warnings denied. Run it before a commit.
set -euo pipefail
ROOT=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT"

echo "check: format"
cargo fmt --all -- --check

echo "check: clippy"
cargo clippy --workspace --all-targets --locked -- -D warnings

echo "check: tests"
cargo test --workspace --locked

echo "check: glibc"
# The display must load on Volumio's glibc 2.36: a symbol versioned above
# it, even a weak one, makes the loader refuse the whole binary (the
# standard library's process spawn brings two such). The release build
# refuses such a binary (scripts/ship.sh); here the same is asked of this
# machine's build. The verdict is exact only where this machine's glibc is
# 2.36 or older, the builder image's, which CI runs this check and the
# ship gate in: a newer glibc versions functions of its own above 2.36
# (log10f, atan2f and acosf at 2.43, for three), so a build on it refers
# to them whatever the code does. There the symbols are listed, and the
# verdict is the builder's.
cargo build --locked -p glass
host_glibc=$(getconf GNU_LIBC_VERSION 2>/dev/null | awk '{print $2}')
newest=$(readelf -W --dyn-syms target/debug/glass | grep -o 'GLIBC_2\.[0-9]*' | sort -t. -k2,2n -u | tail -n1)
case "$newest" in
  GLIBC_2.3[7-9]|GLIBC_2.[4-9]*|GLIBC_2.[1-9][0-9][0-9])
    if [ "$(printf '%s\n2.36\n' "${host_glibc:-2.36}" | sort -V | tail -n1)" = "2.36" ]; then
      echo "check: the display refers to $newest, newer than Volumio's glibc 2.36:" >&2
      readelf -W --dyn-syms target/debug/glass | grep "$newest" >&2
      exit 1
    fi
    echo "check: this machine's glibc $host_glibc versions functions of its own above 2.36 ($newest); the verdict on Volumio's 2.36 is the builder's, where CI runs this check and the ship gate:"
    readelf -W --dyn-syms target/debug/glass | grep "$newest" | awk '{print "  " $NF}'
    ;;
esac

echo "check: every shipped template rendered headless"
# The display just built draws every meter of every template under plugin/templates
# from a scratch home: one picture per meter the display lists, each of the
# template's size with something in it, and a clean exit (scripts/render-check.sh).
bash scripts/render-check.sh target/debug/glass || { echo "check: the display did not render every shipped template" >&2; exit 1; }

echo "check: browser module"
# The face: the pipeline for a browser, linted and built for its own target.
cargo clippy -p page -p glass-face --target wasm32-unknown-unknown --locked -- -D warnings
cargo build -p glass-face --profile face --target wasm32-unknown-unknown --locked
# A module that can reach the system clock is refused: a browser has none
# to give, and the module stops where it asks (scripts/face-module-gate.sh).
sh scripts/face-module-gate.sh target/wasm32-unknown-unknown/face/glass_face.wasm

echo "check: documentation"
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked

echo "check: ALSA templates"
scripts/asound_check.sh

echo "check: shell scripts"
for script in get-glass.sh scripts/*.sh remote/linux/*.sh plugin/*.sh; do
  sh -n "$script" || { echo "check: $script does not parse" >&2; exit 1; }
done

echo "check: windows installer"
# The installer is run, with -Check, against both layouts it accepts: the
# release archive (bin/glass.exe) and a checkout after the cross build
# (bin/windows-x64/glass.exe); and it must refuse a layout with neither.
# PowerShell on the machine, else the PowerShell image; skipped without both.
if command -v pwsh >/dev/null 2>&1; then
  run_installer() { pwsh -NoProfile -File "$1/remote/windows/install.ps1" "${@:2}"; }
elif command -v docker >/dev/null 2>&1; then
  run_installer() { docker run --rm --user "$(id -u):$(id -g)" -v "$1:/layout:ro" mcr.microsoft.com/powershell pwsh -NoProfile -File /layout/remote/windows/install.ps1 "${@:2}"; }
else
  run_installer() { echo "check: windows installer skipped (no pwsh, no docker)"; return 0; }
fi
if command -v pwsh >/dev/null 2>&1 || command -v docker >/dev/null 2>&1; then
  layout=$(mktemp -d)
  for bin in bin bin/windows-x64; do
    rm -rf "$layout"/* && mkdir -p "$layout/$bin" "$layout/remote/windows"
    cp remote/windows/*.ps1 "$layout/remote/windows/"
    : > "$layout/$bin/glass.exe"; : > "$layout/$bin/SDL2.dll"
    said=$(run_installer "$layout" -Check) || { echo "check: install.ps1 fails with the display under $bin" >&2; rm -rf "$layout"; exit 1; }
    echo "$said" | grep -q "would install from" || { echo "check: install.ps1 -Check said: $said" >&2; rm -rf "$layout"; exit 1; }
  done
  # The bundle's layout: glass-evo's display in the archive is installed as the bundle.
  rm -rf "$layout"/* && mkdir -p "$layout/bin" "$layout/remote/windows"
  cp remote/windows/*.ps1 "$layout/remote/windows/"
  : > "$layout/bin/glass-evo.exe"; : > "$layout/bin/SDL2.dll"
  said=$(run_installer "$layout" -Check) || { echo "check: install.ps1 fails with glass-evo's display under bin" >&2; rm -rf "$layout"; exit 1; }
  echo "$said" | grep -q "would install from .*(the bundle)" || { echo "check: install.ps1 -Check said of the bundle: $said" >&2; rm -rf "$layout"; exit 1; }
  rm -rf "$layout"/* && mkdir -p "$layout/remote/windows" && cp remote/windows/*.ps1 "$layout/remote/windows/"
  if run_installer "$layout" -Check >/dev/null 2>&1; then
    echo "check: install.ps1 must refuse a layout without the display" >&2; rm -rf "$layout"; exit 1
  fi
  rm -rf "$layout"
else
  run_installer ""
fi

echo "check: page scripts"
# The remote's settings page and the manager's page carry their script
# inline; a browser runs all of it or none, so each must parse. The
# scripts stay beside their pages until the lint has read them too.
PAGES="bins/glass/src/remote/page.html plugin/manager/manage.html plugin/manager/anymote.html"
PAGE_SCRIPTS=""
for page in $PAGES; do PAGE_SCRIPTS="$PAGE_SCRIPTS $page.check.js"; done
# shellcheck disable=SC2086
trap 'rm -f $PAGE_SCRIPTS' EXIT
# Node runs the checks of the pages and the plugin's files: here where it
# is installed, else in the node image.
if command -v node >/dev/null 2>&1; then
  with_node() { node "$@"; }
else
  # -i: a script given on standard input must reach the container.
  with_node() { docker run -i --rm -v "$ROOT:/glass" -w /glass node:20-slim node "$@"; }
fi
# shellcheck disable=SC2086
with_node - $PAGES <<'JS'
const fs = require('fs');
for (const page of process.argv.slice(2)) {
  const text = fs.readFileSync(page, 'utf8');
  const blocks = [...text.matchAll(/<script>([\s\S]*?)<\/script>/g)].map((m) => m[1]);
  if (!blocks.length) { console.error('check: ' + page + ' has no script'); process.exit(1); }
  fs.writeFileSync(page + '.check.js', blocks.join('\n'));
}
JS
for page in $PAGES; do
  with_node --check "$page.check.js" || { echo "check: the script of $page does not parse" >&2; exit 1; }
done

echo "check: plugin files"
# Volumio's core reads every plugin's strings at its start: one bad file
# takes the whole backend down, so every JSON the plugin ships must parse.
# A key written twice in one object parses, and the later one silently
# wins: that is refused too.
with_node - plugin/package.json plugin/config.json plugin/UIConfig.json plugin/i18n/*.json <<'JS'
const fs = require('fs');
// Every key of every object as written, in order: a JSON parser keeps the
// last of two, so the text is walked for the keys instead.
function keysWrittenTwice(text) {
  const twice = new Set();
  const stack = [];
  let i = 0;
  const skipString = () => { i++; while (i < text.length && text[i] !== '"') { if (text[i] === '\\') i++; i++; } return text.slice(start + 1, i++); };
  let start = 0;
  while (i < text.length) {
    const c = text[i];
    if (c === '{') { stack.push({ keys: new Set(), expectKey: true }); i++; }
    else if (c === '}') { stack.pop(); i++; }
    else if (c === '[') { stack.push(null); i++; }
    else if (c === ']') { stack.pop(); i++; }
    else if (c === '"') {
      start = i;
      const s = skipString();
      const top = stack[stack.length - 1];
      if (top && top.expectKey) { if (top.keys.has(s)) twice.add(s); top.keys.add(s); top.expectKey = false; }
    }
    else if (c === ':') { i++; }
    else if (c === ',') { const top = stack[stack.length - 1]; if (top) top.expectKey = true; i++; }
    else i++;
  }
  return [...twice].sort();
}
const files = process.argv.slice(2);
for (const file of files) {
  const text = fs.readFileSync(file, 'utf8');
  try { JSON.parse(text); } catch (e) { console.error(file + ': ' + e.message); process.exit(1); }
  const twice = keysWrittenTwice(text);
  if (twice.length) { console.error(file + ': written twice in one object: ' + twice.join(', ')); process.exit(1); }
  if (!text.endsWith('\n') || text.replace(/\n+$/, '') !== text.trimEnd()) { console.error(file + ': must end with one newline and nothing after the JSON'); process.exit(1); }
}
console.log(files.length + ' plugin files parse');
JS

echo "check: browser module runs"
# The module built above, run as a page runs it and taken through a
# forecast reading's end, the moment the display writes to its log: every
# frame must come (scripts/face-module-check.js).
with_node scripts/face-module-check.js target/wasm32-unknown-unknown/face/glass_face.wasm plugin/templates/480x320

echo "check: plugin"
# A test makes no stamp from a clock that counts from the machine's start
# or the program's: "a while ago" is then a moment before that start on a
# machine not up that long, and a test that passes here throws on a build
# machine that has just started. A test hands the code its clock
# (plugin/manager/test/rings.test.js).
if grep -rnE 'process\.hrtime|performance\.now|os\.uptime|process\.uptime' plugin/manager/test; then
  echo "check: a plugin test reads a clock that counts from the machine's start; hand the code under test its clock" >&2
  exit 1
fi
if command -v node >/dev/null 2>&1; then
  node --check plugin/index.js plugin/manager/face-page.js plugin/manager/facefeed.js
  node --test plugin/manager/test/*.test.js
elif command -v docker >/dev/null 2>&1; then
  docker run --rm -v "$ROOT/plugin:/plugin:ro" -w /plugin node:20-slim sh -c 'node --check index.js manager/face-page.js manager/facefeed.js && node --test manager/test/*.test.js'
else
  echo "check: plugin: neither node nor docker found, skipped" >&2
fi

echo "check: undefined names"
# A name nothing defines parses and passes the tests, and throws when its
# line runs: the plugin's scripts, the browser module and the pages' own
# scripts are linted for it, with one pinned ESLint fetched for the run.
ESLINT="eslint@10.11.0"
# shellcheck disable=SC2086
LINT="npx --yes $ESLINT --config scripts/lint/eslint.config.js --no-warn-ignored plugin/index.js plugin/manager/*.js $PAGE_SCRIPTS"
if command -v npx >/dev/null 2>&1; then
  $LINT || { echo "check: a script uses a name nothing defines (or $ESLINT could not be fetched)" >&2; exit 1; }
elif command -v docker >/dev/null 2>&1; then
  docker run --rm -v "$ROOT:/glass:ro" -v glass-check-npm:/root/.npm -w /glass node:20-slim sh -c "$LINT" \
    || { echo "check: a script uses a name nothing defines (or $ESLINT could not be fetched)" >&2; exit 1; }
else
  echo "check: undefined names: neither node nor docker found, skipped" >&2
fi

# The install script carries the release signing key's public half: the
# one in the repository, or the first install verifies against nothing.
if ! grep -qF "$(sed -n '2p' keys/release-signing.pub)" get-glass.sh; then
  echo "check: get-glass.sh does not carry keys/release-signing.pub" >&2
  exit 1
fi

# The install script stops, before any download, on a player whose system
# the plugin's package does not name (volumio_info.os): its list is the
# package's, or the two disagree on where Glass runs.
runs_on=$(sed -n 's/^RUNS_ON="\(.*\)"$/\1/p' get-glass.sh)
declared=$(tr -d ' \n\t\r' < plugin/package.json | sed -n 's/.*"os":\[\([^]]*\)\].*/\1/p' | tr -d '"' | tr ',' ' ')
if [ -z "$runs_on" ] || [ "$runs_on" != "$declared" ]; then
  echo "check: get-glass.sh runs on '$runs_on' and plugin/package.json declares '$declared'" >&2
  exit 1
fi

# The report's link to a new GitHub issue fills the form's text boxes by
# their ids: the boxes plugin/manager/report.js names are the form's inputs
# and textareas in the form's order, its boxes of several lines the
# textareas, and the file it names the form's own, or a report opens a form
# with boxes it cannot fill.
form=.github/ISSUE_TEMPLATE/report-a-problem.yml
form_boxes() { awk -v want="$1" '/^  - type: /{ kind = $3 } /^    id: /{ if (kind ~ want) printf "%s ", $2 }' "$form" | sed 's/ $//'; }
report_list() { sed -n "s/^  var $1 = \[\(.*\)\];\$/\1/p" plugin/manager/report.js | tr -d "'" | sed 's/, */ /g'; }
report_boxes=$(report_list ISSUE_BOXES)
report_areas=$(report_list ISSUE_AREAS)
report_form=$(sed -n "s/^  var ISSUE_FORM = '\(.*\)';\$/\1/p" plugin/manager/report.js)
if [ -z "$report_boxes" ] || [ "$report_boxes" != "$(form_boxes '^(input|textarea)$')" ] || [ "$report_areas" != "$(form_boxes '^textarea$')" ] || [ "$report_form" != "$(basename "$form")" ]; then
  echo "check: plugin/manager/report.js fills '$report_boxes' (of several lines: '$report_areas') of '$report_form'; $form has the text boxes '$(form_boxes '^(input|textarea)$')' (of several lines: '$(form_boxes '^textarea$')')" >&2
  exit 1
fi

# No trace print left in the source: a line printed to find a fault once
# ships to every player's journal at every event it marks (0.9.27 left two
# at the persist event, found in 0.9.39). A print that names itself a trace
# is refused, outside comments.
echo "check: traces"
trace_prints() {
  grep -rnE "(eprintln!|println!|console\.(log|error|warn))\(\s*['\"]TRACE" --include=*.rs --include=*.js . 2>/dev/null \
    | grep -v "target/\|node_modules\|scripts/check.sh" \
    | grep -vE ":[0-9]+:[[:space:]]*(#|//)"
}
if trace_prints >/dev/null; then
  echo "check: a trace print is left in the source:" >&2
  trace_prints >&2
  exit 1
fi

# No python anywhere in Glass: the product is Rust and Node, and a player
# without python3 must install and run it. Looked for as a command run,
# outside comments; this script's own words and the plugin's prose aside.
python_runs() {
  grep -rnE "(^|[^A-Za-z_\"'/.-])python3?( |$|-)" --include=*.sh --include=*.js --include=*.rs --include=*.yml . 2>/dev/null \
    | grep -v "target/\|/\.sdl/\|/build/\|node_modules\|scripts/check.sh" \
    | grep -vE ":[0-9]+:[[:space:]]*(#|//)"
}
if python_runs >/dev/null; then
  echo "check: python is run in the source:" >&2
  python_runs >&2
  exit 1
fi

# No API key in the source: a 32-hex literal in the plugin is one.
if grep -nE "['\"][0-9a-f]{32}['\"]" plugin/index.js plugin/manager/*.js | grep -v "test/" >/dev/null; then
  echo "check: a key-like literal is in the plugin's source:" >&2
  grep -nE "['\"][0-9a-f]{32}['\"]" plugin/index.js plugin/manager/*.js | grep -v "test/" >&2
  exit 1
fi

# evotap's version is its own and moves with the tap: a tap changed under
# a number already released at github.com/foonerd/evotap is refused.
# Where GitHub cannot be asked the verdict is CI's.
echo "check: evotap version"
if verdict=$(scripts/evotap-guard.sh); then
  echo "check: evotap $(scripts/evotap-version.sh) is $verdict"
else
  case $? in
    2) echo "check: GitHub could not be asked about evotap's version; the verdict is CI's" ;;
    *) exit 1 ;;
  esac
fi

echo "check: clean"
