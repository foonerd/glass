# Glass

VU meters, spectrum analysers, turntables and cassette decks on a Volumio player's screen, moving with the music. Glass is a Volumio plugin with a native display, written in Rust: the theme format of PeppyMeter Screensaver, painted with about half the processor time and a tenth of the memory; an audio tap that measures every source, files, radio, streaming, AirPlay and Spotify alike, without touching the sound; a manager page for themes, the catalog, artwork and fonts, backups and upgrades, a day and night schedule, touch controls on the themes that offer them, and the meters live in any browser; and remote displays on other screens over the network, on Linux, Windows and Android.

<p align="center"><img src="https://raw.githubusercontent.com/wiki/foonerd/glass/images/display-turntable.png" width="720" alt="Glass on a player's screen"></p>

The workspace version is **0.11.92**.

## Get it

One line on the player installs the latest release, as the `volumio` user:

```sh
curl -fsSL https://raw.githubusercontent.com/foonerd/glass/main/get-glass.sh | sh
```

The [Quick Start](https://github.com/foonerd/glass/wiki/Quick-Start) on the wiki takes it from there, and has the way by hand from the [releases](https://github.com/foonerd/glass/releases). The wiki is the documentation: [Settings](https://github.com/foonerd/glass/wiki/Settings), the [Manager](https://github.com/foonerd/glass/wiki/Manager), [Themes](https://github.com/foonerd/glass/wiki/Themes) and the [meters.txt reference](https://github.com/foonerd/glass/wiki/Meters-Reference), the [Catalog](https://github.com/foonerd/glass/wiki/Catalog), [Backups](https://github.com/foonerd/glass/wiki/Backups), [Remotes](https://github.com/foonerd/glass/wiki/Remotes), [Troubleshooting](https://github.com/foonerd/glass/wiki/Troubleshooting).

| Player | Volumio 4 on a Raspberry Pi 3, 4, 5 or Zero 2 W, or a PC. |
| --- | --- |
| Screen | Anything the Touch Display plugin drives, or none: a player without a screen serves remote displays. |
| Remote display | Any Linux or Windows machine with a screen, or an Android phone or tablet, from the release archives. |

## What is in the box

```mermaid
flowchart LR
    subgraph Player
        S[Sources] --> T[glasstap: the audio tap in the ALSA chain]
        T --> H[Sound card]
        T --> R[(Ring under /dev/shm)]
        R --> G[glass: the display]
        R --> D[glass-serve: frames for remotes]
        P[Plugin: state, commands, channel] --> G
        P --> M[Manager: port 5582]
    end
    D -- UDP --> X[glass --remote on another screen]
    P -- TCP --> X
    M -- themes, fonts, icons --> X
    D -- socket --> M
    M -- module, frames, state --> F[Face tab in a browser]
```

| Part | Where | What it does |
| --- | --- | --- |
| `lead` | `crates/lead` | Reads the configuration and a theme into a skin description: sizes, angles, boxes, keys. |
| `intake` | `crates/intake` | The sources of a frame: the tap's ring or the wire, the player's state over the channel, album art, fanart, the meter rotation, the remote's sync. |
| `plot` | `crates/plot` | Pure: from a skin and one input to a scene, the geometry of everything drawn. Replayable in tests without a display. |
| `expose` | `crates/expose` | Rasters a scene: pictures, fonts, needles, bars, turning pictures, fades; only the boxes that changed. |
| `controls` | `crates/controls` | A meter's controls under a finger: regions, taps and drags, what they ask of the player; the display, the remotes and the browser module share it. |
| `pane` | `crates/pane` | The window: SDL2, full screen or windowed on a chosen screen, a streaming texture, the keys and the pointer in the frame's pixels. |
| `tap` and `glasstap` | `crates/tap`, `bins/glasstap` | The ALSA PCM plugin that stands in the player's chain, passes every stream through byte for byte, PCM, DoP and native DSD, and measures it on its own thread into the ring, as the demand of the theme on show asks. |
| `bank` | `crates/bank` | The spectrum analyser: an overlapped FFT projected onto up to 256 bands per channel on a log, mel or linear scale, with a peak hold and onsets. Apache-2.0, a port of the evo framework's terminus analyser. |
| `glass` | `bins/glass` | The display: reads the ring and the player's state, draws at the frame rate, uploads when `DISPLAY` is set. As `glass --remote`, the same display on another machine, with its own settings page. |
| `glass-serve` | `bins/glass-serve` | Sends the ring's frames to subscribed remotes over UDP, and to browser pages as an event stream on a local socket. |
| `glass-face` | `bins/glass-face` | The pipeline as a WebAssembly module: the manager's Face tab draws the meters in a browser with it. |
| `tapdump`, `evotap-cat` | `crates/tap/src/bin` | Read the rings from the command line: `tapdump` prints the measurements a hop at a time, `evotap-cat` streams the audio ring to standard output for an encoder, a recorder or a second output (the wiki's Tap page). |
| The plugin | `plugin/` | The Volumio plugin: the settings page, the audio path, the channel to the display, the manager, remotes, upgrades. `plugin/README.md` says what is in it. |
| The remote installer | `remote/` | Desktop entries, an icon and a user service for a Linux machine used as a remote display; Start menu entries for a Windows one; the Android app around the display. |

## The display from the command line

`glass` runs without the plugin to review themes: `--list` names the installed themes and their meters; `--theme`, `--meter`, `--interval` and `--fps` stand in for the configuration's values; `--once --headless --output frame.png` writes one frame; `--snapshot DIR` writes every meter of a theme, and `--thumb` a thumbnail of each; `--record` writes the skin, input and scene of a frame as JSON; `--print` prints the levels. `GLASS_PROFILE` in the environment prints where each frame's time goes; `GLASS_BENCH_DELAY_MS` adds that many milliseconds to every frame's painting, to watch the painters grow and the frame rate governor step down on a machine that would never overrun. `glass --remote` runs as a remote display, on Linux, on Windows (`scripts/ship-windows.sh` cross-compiles `glass.exe`) and on Android (`scripts/ship-android.sh` builds the app, `bins/glass-android` being the library SDL's activity enters); the wiki's Remotes page has its switches and settings. `--dev`, with or without `--remote`, opens a window at the theme's exact size with a title bar naming the theme and the meter on show, to move about a desktop while a theme is reviewed; nothing is saved.

## Building

`scripts/check.sh` runs what CI runs: formatting, clippy with warnings denied, the tests, the documentation, every shipped template rendered headless by the display just built (`scripts/render-check.sh`), the ALSA templates, the browser module linted and built for its target, the shell scripts and the plugin's JSON parsed, the inline scripts of the manager's pages and the remote's page parsed, the Windows installer's check mode, the plugin's tests, and the plugin's and the pages' scripts linted for a name nothing defines (one pinned ESLint, fetched for the run; `scripts/lint/eslint.config.js` lists the globals). `scripts/ship.sh` cross builds the display, the daemon, `tapdump` and the tap for `x64`, `armv7` and `armv8` into `bin/<arch>` and `lib/<arch>` (not committed), against Volumio's glibc, and refuses a binary that needs a newer one. The host's lints never compile what a `cfg` gives to another target, so each ship script lints its own targets first, with warnings denied, and builds nothing where one warns: `scripts/ship.sh` the two ARM targets, `scripts/ship-windows.sh` the Windows target, `scripts/ship-android.sh` the three Android ABIs and the app's own Java, the activity, compiled by itself with every lint of `javac` on (SDL's Java beside it is compiled as released); with `lint` as its argument a script stops after that pass. What a build downloads goes through `scripts/fetch.sh`: a connection that fails or stalls is tried again, the file is held to its digest, and a file of a GitHub release that does not arrive by its download address is asked for through GitHub's API, with `GH_TOKEN` where one is set. `scripts/fetch-check.sh` takes that way with the download address closed, and CI runs it at every push. `scripts/package.sh` assembles the plugin zip Volumio installs. `scripts/tap_exact.sh` proves the tap passes every format through byte for byte. The toolchain is pinned in `rust-toolchain.toml`. Every version tag publishes the plugin zip and per-architecture archives, each with the remote installer, as release assets.

## Standards

Commits use [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/). Versions use [Semantic Versioning](https://semver.org/spec/v2.0.0.html), and every cut bumps the patch. The wiki's Standards page has the rules, and its Contracts page the ring's layout and the theme keys as drawn.

## Licence

See `LICENSE`. The themes bundled with the plugin are PeppyMeter's and PeppySpectrum's, by their authors; the community themes are in [glass_templates](https://github.com/foonerd/glass_templates).
