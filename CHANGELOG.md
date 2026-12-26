# Changelog

All notable changes to Glass are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.12.1] - 2026-12-26

### Added

- **A remote shows the forecast for as long as it runs, with the player off.** A remote whose player cannot be reached now reads the forecast itself, for the place set on the player: from Open-Meteo, and from MET Norway where Open-Meteo gives no answer, every thirty minutes, as the player does. A remote left on while the player is switched off for the night shows the morning's outlook in the morning. It takes over when the next reading is due, half an hour after the one it holds. A remote started while the player is off shows the reading kept from before while that holds, and asks at once where the kept one is older than half an hour or none is kept. When the player answers again the remote stops asking and shows the player's forecast. Where neither service answers, the reading held stays until its end, three hours after it was read, and the remote asks again every five minutes; with no network yet it asks again after ten seconds, then at doubling waits. Nothing is set on the remote: the place and the unit are the player's, named in the player's forecast line and kept on the remote beside what else it keeps of its player. With the forecast switched off on the player, or no place set there, the remote asks nothing and shows none. An ask of the remote's carries the place's position and names the remote and its version as the client, as the player's asks name the player's Glass. It needs glass-evo 0.12.1 on the remote and Glass 0.12.1 on the player; a remote that has not followed such a player goes on as before, with the player's last reading for up to three hours.
- **The remote's settings page says whose forecast it shows.** While the player is away the Status panel's Forecast row names the reading: "the player's last reading", "the last reading kept" at a start while the player is off, or "this remote's own reading from" with the service's name. It says until when the reading is held, that the remote asks the forecast's sources itself and when next, and what the services said where an ask brought nothing. Where the player named no place it says so. With the player there the row is not shown.

### Changed

- **For a display or an overlay of your own.** The player's forecast line on the channel names the place's position while a place is set: `latitude` and `longitude` beside each reading. The line that says the player has no reading now (`off`) then names `place`, `unit`, `latitude` and `longitude` too; with the forecast switched off or no place set it is `off` alone, as before. A remote's `GET /api/state` says three more things in its status: `forecast_from` (`player`; `kept` for a reading shown at a start while the player is off; the name of the service the remote read it from; empty where none is held), `forecast_next` (the second the remote next asks the services itself, in seconds since 1970, 0 where it does not ask) and `forecast_problem` (what its last ask ran into, empty where nothing). The place is kept in `.forecast-place.json` in the player's folder of the remote's cache home, beside `.forecast.json`, which holds the reading last held, the player's or the remote's own. The Remotes page of the wiki has them.

### Diagnostics

The Troubleshooting page's three rows on a remote's forecast while the player is off are written anew: when a remote shows none (no way to the internet, the forecast off or no place set on the player, a player from before this release), a forecast that is out of date, and a forecast that left the screen. Find a problem and the status sheet have no new line: both run on the player, which is the one that is away. The remote says it itself: on its settings page (the Forecast row) and in its log ("the player names the forecast's place: it is kept"; "the player names no place for the forecast"; "the player cannot be reached: this remote read the forecast itself from" with the service, until when it is shown and when it is asked for again; "this remote's own forecast: no network yet"; "this remote's own forecast was not read:" with what the services said; and at a start while the player is off, "the place the player named for the forecast is kept").

## [0.12.0] - 2026-12-24

**Evergreen, the milestone.** Glass and glass-evo have reached full maturity, and this release gives that state its own number. The pair does what 0.11.92 did; for the milestone the settings page's own words were read whole, in every language, and set right.

For a player on 0.11.82, the public release before this one, it brings everything from 0.11.83 to 0.11.92 at once. Each has its own entry below; in short:

### Added

- **A remote acts on its own while its player is off.** Started while the player is off, a remote shows the player's look from what it kept, with the clock and the idle screen, and the forecast the player last gave for as long as that reading holds. It follows the player the moment the player answers (0.11.90, 0.11.92).
- **Every display says that its player is away.** A remote, and a browser view (the Face tab, Anymote), whose player has gone sets a small mark in the place of the bar's last control, lets go of the track and takes no touch but the one that wakes a dark screen, until the player is heard again (0.11.90).
- **The forecast knows its end.** A reading reaches every display with the moment it ends, three hours after the player read it, and every display lets go of it then by its own clock, also with the player away (0.11.83, 0.11.84).

### Fixed

- **A remote copes with a player that goes.** A remote left running while its player is off no longer slows to one or two frames a second (0.11.85). A player that loses its power is noticed and followed on its return, and so is a remote at the player's end (0.11.86). A browser view notices it too, and the player no longer keeps without limit what it sends to a page that takes nothing (0.11.87). Play here follows a player that goes and comes back (0.11.89).
- **The right cause when one of Volumio's own outputs is on.** With Volumio's own Play here in a browser, a Cast or Sonos speaker or a multiroom group taking the sound, the Status tab and Find a problem say so and where to turn it off, where they told the user to restart (0.11.91).
- **The settings page speaks the page's language in every choice.** The choices of Meter Position, Place, Meter and Random Mode were English in all eleven languages; each is now in the language of the page.
- **The settings page states what ships.** The hint in an emptied field and the default a help text states are the values a fresh install has: 60 seconds for the timeout, 2 for the smoothing, 25 frames a second and speed 2 for the turntable, 10, 8 and 8 for the scrolling speeds. They had said older values. The timeout's field takes four digits, up to its limit of 3600 seconds, where it took two.
- **The theme list offers only themes that are there.** Four sample entries stood in the list of the settings page beside the installed themes, and choosing one was refused. They are gone.
- **The oldest help texts say what Glass does.** The texts of the timeout, the start and stop animation, the mouse support, the active theme, "Do not delete themes", the meter, the random settings, the smoothing, the rotation and the scrolling came from the plugin's predecessor and described it. They are written again from what Glass does, in every language. "Do not delete themes" now says what an uninstall keeps and what it removes.
- **German and French in their own letters, with one word for one thing.** The oldest French and German texts are written with their accents and umlauts. German says "Theme" and French "vumètre" throughout, and the German and French texts of the display output and the frame rate, which still carried the predecessor's meaning, say Glass's. English is in one spelling: colour, behaviour, centred.
- **The Manager names the settings page's setting as the page shows it.** The hint under "When the player stops" on the Face tab names "Keep display active after pause/stop" in the words of the settings page, in English, German and French.

### Removed

- 132 texts that no page showed, from every language.

### Diagnostics

None new: the pair does what 0.11.92 did, whose checks, sheet rows and Troubleshooting lines stand, and the words of the settings page need none.

## [0.11.92] - 2026-12-23

### Added

- **A remote started while the player is off shows the forecast the player last gave.** A remote now keeps the player's last reading of the weather beside what else it keeps of its player. Started while the player is off, it shows that forecast with the kept look for as long as the reading holds. A reading carries its own end, three hours after the player read it; at that moment the forecast leaves the screen, and none is shown until the player answers. A remote started later than that shows none from the start. The remote goes by its own clock, as it does for the forecast of a player that went away while the remote ran. Where the player says that it has no forecast (it is switched off in Glass, or no place is set), the reading kept before is taken away. The remote asks no weather service itself: the forecast stays the player's. It needs glass-evo 0.11.92 on the remote and Glass 0.11.83 or later on the player; the readings of an older player name no end and are not kept.
- **The remote's settings page says it.** While the player is away the Status panel has a Forecast row: "the player's last reading, held until" with the time; "the player's last reading ended" with the date and the time, and that none is shown until the player answers; or "none: no reading of the player is held". With the player there the row is not shown.

### Changed

- **For a display or an overlay of your own.** A remote's `GET /api/state` says `forecast` in its status, whether the display holds a reading of the player's forecast (`held`, `over` once its end has passed by the display's clock, `none`), and `forecast_until`, the second that reading ends or ended, in seconds since 1970, 0 where none is held or the reading names no end. The kept reading is the file `.forecast.json` in the player's folder of the remote's cache home, beside `.player.json`. The Remotes page of the wiki has them.

### Diagnostics

The Troubleshooting page says under the remote displays when a remote started while its player is off shows a forecast and when none (the row is written anew), and has a new row for a forecast that is out of date on a remote whose clock is behind. Find a problem and the status sheet have no new line: both run on the player, which is the one that is away. The remote says it itself: on its settings page (the Forecast row) and in its log ("the player's last reading was kept and holds for" with the minutes left; "the last reading is over"; "no reading of the player is kept"; and "the player's reading is not kept" with the reason where the remote cannot write its cache home).

## [0.11.91] - 2026-12-23

### Fixed

- **Glass names the right cause when one of Volumio's own outputs is on.** Volumio serves its own outputs (its Play here in a browser, a Cast or Sonos speaker, a multiroom group) through a switch of its own that stands above Glass's tap in the player's sound path. While such an output is on, the switch hands the sound to it and nothing comes to the tap: the screen shows the track and the meters rest. Glass took this for a source that plays below the tap. The Status tab's Player line said "not measured: the source plays below the tap" (since 0.7.0), Find a problem said to restart the source's plugin or the player (since 0.7.93), and under "Play here is silent or missing" that the tap writes no audio ring and to restart the player (since 0.11.11). None of it was so, and no restart helped. Glass now follows the sound path as Volumio wrote it, through the switch's current target, and says what it finds. The Player line reads "not measured: one of Volumio's own outputs is on and takes the sound above the tap", with the name Volumio gives the target. Find a problem names that as the cause under "The meters show but do not move" and under "Play here is silent or missing", says that a restart changes nothing and that the output is turned off in Volumio's outputs menu; while nothing plays it notes that the switch leads past the tap. Where the path leads to the tap, or cannot be followed, every line reads as before, and sound that reaches the tap is measured whatever the switch says. The words are in all eleven languages. Reported on the forum.
- **The tap is no longer said to head the sound path.** The Status tab's Audio path row and Find a problem said that the tap heads the ALSA chain. It stands in the chain, below Volumio's switch, and both say so now; the row also says where the switch leads at the moment, to the tap or past it.

### Changed

- **The Manager's status answer carries the sound path.** `/api/status` has `soundPath`: `route` (`tap`, `away` or `unknown`), the first switch on the path with its current target, and the names of the PCMs passed. `measuring.state` has a new value, `elsewhere`, with `to` the switch's target, beside `measured`, `stopped`, `format` and `below`.

### Diagnostics

Find a problem has the new cause in two of its checks (is what plays measured, and Play here) and a new note in a third (the tap), for a player at rest with such an output on. The status sheet's Audio path row says where Volumio's switch leads. The Troubleshooting page says it under "The meters show but do not move", has a new row under "Play here is silent or missing", and a line for what an older release says in this state.

## [0.11.90] - 2026-12-23

### Added

- **A remote started while the player is off shows the player's look.** Until now a remote whose player did not answer at its start said "The player cannot be reached" and showed nothing else until the player was back. A remote keeps what it last brought over from its player, and now starts from it: it gives the player two seconds to answer, the look-up of its name included, then shows the look it last showed, with the clock and the idle screen, and asks the player again every five seconds beside the picture. At the player's first answer it takes the player's look as it now is and goes on as ever. A theme chosen on the remote's settings page in the meantime is taken then. It needs glass-evo 0.11.90 on the remote and the Glass interface shown there. A remote that has not shown this player yet, and one whose settings do not show the Glass interface, has nothing to show the absence with and says "The player cannot be reached" as before. The forecast is not among what is kept: it comes with the player.
- **Every display says that its player is away.** A remote whose link to Glass on its player has been gone for ten seconds, and a browser view (the Face tab, Anymote) ten seconds after its stream broke, takes the player for away. It lets go of the track, the artwork and the progress, which it can no longer vouch for, shuts the sheet and the pages, takes no touch but the one that wakes a dark screen, and sets a small mark, a pulled plug, in the place of the bar's last control. The mark moves with the burn-in guard. The moment the player is heard again the mark goes and the display follows the player as before; a bar that stays comes back by itself, one that leaves waits for a touch, as ever. A restart of the player's plugin that is over within ten seconds shows nothing of this. A remote follows Glass on its player, not Volumio alone: where the plugin is stopped while Volumio plays on, the remote shows the idle screen and the mark after those ten seconds. It needs glass-evo 0.11.90; with an older one a display shows as it did.
- **The remote's settings page says it.** In the Status panel the Channel row says "not connected" and since when the player has not answered, the Synced row says from when the look on the screen was kept and that the player is asked again every few seconds, and the Showing row says "the player is away: showing what was kept". The Play here row says "not reachable: the player does not answer" and reaches for nothing; its switch stands as set for when the player answers.

### Changed

- **For a display or an overlay of your own.** An overlay's `input` carries `away`, true while the display has no link to Glass on its player. A page tells the face module through its `event` export, as the line `{"kind":"away","away":true}`. A remote's `GET /api/state` says `away_since` and `kept_at` in its status, in seconds since 1970, 0 while the player answers. The Contracts and Remotes pages of the wiki have them.

### Fixed

- **A remote whose player is known by a name could stand at its start for most of a minute.** Where nothing answered for the name (the router off with the player, a resolver that is slow), the five seconds a remote gives its player did not cover the look-up of the name, and the remote waited for as long as the system took: 42 seconds on the test machine. Since 0.7.0. The wait now covers the look-up.
- **The settings page never said why a player was not reached.** Its Showing row said "reaching the player" all through the screen "The player cannot be reached": the reason was written after the wait and replaced at once. The same held for a sync that failed. Since 0.7.3. "player unreached" and "sync failed" now stand there with the reason for as long as the screen does.
- **"The player cannot be reached" named `localhost` as the address of the settings page** where the player was known by a name and was off. Since 0.7.3. The screen names the remote's own address.
- **A remote's settings page showed a red error at every opening while its player was off.** "The player's themes could not be read", with the system's own reason. Since 0.7.3. A page whose remote does not reach its player says so in a line under the list of the player's themes, and fetches the list by itself the moment the player is back. The error stays for a list that a player the remote does reach fails to give.
- **A remote stood still for a third of a second, once, as its player went.** Its first ask of Volumio after the link broke held a frame for the answer. Since 0.11.85. A display that has heard its player asks beside the picture from the first ask.

### Diagnostics

The Troubleshooting page has seven new rows under the remote displays: the mark and what it means; "The player cannot be reached" at a start, and which remote still shows it; no forecast at a start from what was kept; and the faults above as an older release shows them. Find a problem and the status sheet have no new line: both run on the player, which is the one that is away. The remote says it itself: on its settings page (the Channel, Synced, Showing and Play here rows) and in its log ("the player does not answer", with the reason and "showing what was kept of it"; "the player has not been reached for 10 seconds: it is taken to be away"; "the player is reached again").

## [0.11.89] - 2026-12-23

### Fixed

- **This release carries 0.11.88, which was not published for Glass.** The release's own check stopped at one of the plugin's tests: it made a moment "245 seconds ago" from a clock that counts from the machine's start, and the build machine had been up for 224 seconds. The test came with 0.11.76 and had passed since on build machines that were older when they reached it. It now hands the code its clock, and the check refuses a plugin test that reads a clock counting from the machine's start. What 0.11.88 lists is in this release unchanged: Play here follows a player that was switched off, restarted or lost its power, on Anymote, the Face tab and a remote display; the player lets go of a listener that went without a word; and a listener turned away by a player that has its eight says so and asks less often.

### Diagnostics

None new: the change is in the build's check. The Troubleshooting rows that came with 0.11.88 name this release as the one that has the fixes.

## [0.11.88] - 2026-12-23

### Fixed

- **Play here on Anymote and the Face tab follows a player that was switched off, restarted or lost its power.** A page took a player that did not answer for a switch turned off: when the player was switched off or restarted, the page said that Play here is off on the player, hid its button, and the sound did not come back with the player. After a loss of power the sound's link had no check of the player at all: the browser's own took the sound up after a short absence, and after some minutes gave it up for good. Since 0.11.11. The page now keeps the sound wanted and its button in place, waits for the player as it does for the picture, and takes the sound up again by itself within seconds of the player's return. Only the player's own switch going off ends it.
- **The player lets go of a listener that went without a word.** A phone out of the network's reach, or a machine asleep, stayed counted as a listener of Play here for as long as the player stood still: it held one of the eight places, and the small sound server never left. Since 0.11.11. The player now checks a listener's link as it checks a remote's, and lets the listener go about a quarter of a minute after its last word. While the player plays, such a listener was let go already.
- **A remote with Play here on notices that its player went, and says so.** Through a loss of power at the player, the remote's Play here row went on saying "waiting for the stream" while the same page said that the player was not connected. Since 0.11.16. The sound's link now asks the player for a sign of life after five seconds of silence and is over when none comes within five more: the remote lets its audio output go, the row says not reachable about a quarter of a minute after the player's last word, and the sound plays again by itself within seconds of the player's return. While a player is off the remote's log has one line for it, where it had two at every try.
- **A listener turned away by a player that has its eight says so, and asks less often.** A remote that found the eight places taken said "reaching the player's sound" in its Play here row and never why, and a remote and a page alike asked the player for the sound again once a second for as long as it lasted. On a remote since 0.11.16, on a page since 0.11.11. The remote's row now says too many listeners on the player, as the page's line does, for as long as it is so; the asks come a second, two, then every four seconds apart; and the sound plays within seconds of a place coming free.

### Diagnostics

The Troubleshooting page has a row for each: Play here stopped on a page after a restart, listeners counted that are gone, a remote's row and log while its player is off, and a remote that never says that too many listen. Find a problem and the status sheet need no new check: the page's line, the remote's Play here row and the Status tab's count of listeners say what is so.

## [0.11.87] - 2026-12-23

### Fixed

- **Anymote and the Face tab notice that the player went without a word, and follow it when it is back.** A player switched off at the wall, or with a cable pulled, says no goodbye, and the page's stream had no check of its own that the player was still there: the page went on showing the last track as live for a minute and more, said nothing, and when the player was back it showed the player again only at the browser's own next try, half a minute later in Chrome. Since 0.7.41. The player now says a word to every page each five seconds and tells the page so; a page that hears nothing for three such periods says "Waiting for the player" in its state line and asks for its stream anew, and a try that a machine switched off never answers is given up after ten seconds and made again. The page says that it waits about a quarter of a minute after the player's last word, and shows the player within seconds of its return. The state line does not show in full screen.
- **The player lets go of a page that takes nothing.** What the player sends to a page it kept until the page took it, without limit: with a page whose machine went or slept (a phone with its screen locked, a laptop with its lid shut), everything sent to it stayed in the player's memory until the system gave up on the link or the page woke. The player now looks at what waits for each page every five seconds, and lets go of a page when more than a megabyte has waited for it, and no less than at the look before, two looks running: ten to fifteen seconds. Such a page asks again by itself when it is back. A page that is only slow and catches up is left alone, and so is a long queue, which is more than a megabyte in one line and taken in a moment.

### Diagnostics

The Troubleshooting page has a row for each: a page that shows the last track after the player's power went, and the player's memory climbing while a page sleeps. Find a problem and the status sheet need no new check: the page says what is so, and the plugin's log has a line each time a page is let go.

## [0.11.86] - 2026-12-23

### Fixed

- **A remote notices that its player went without a word, and follows it when it is back.** A player switched off at the wall, or with a cable pulled, says no goodbye, and the remote's link had no check that the other end was still there: the remote went on showing the last track, its page said connected, and when the player came back the remote did not follow it until it was started again. Since 0.7.0. The link now asks the other end for a sign of life after five seconds of silence, and is over when the asks stay unanswered: the remote says "waiting for the player" some ten seconds after the player's last word, tries for it from then on, and follows it within seconds of its return. On Linux and Android a word the remote itself sent and the player never took ends the link in the same time.
- **The player lets go of a remote that went without a word.** The same check was missing at the player's end: a remote whose machine was switched off at the wall or fell asleep stayed in the Remotes tab's list as connected until the player's restart. It now leaves the list about a quarter of a minute after its last word. One case stays the system's: a line the player wrote to a remote that went in the same seconds is the system's to give up on, and that remote stays listed until it does.

The check is TCP's own keepalive: the two systems ask and answer with nothing said on the channel, so a remote and a player of different releases check each other, and one that is only busy is never taken for gone.

### Diagnostics

The Troubleshooting page has a row for each end: a remote that shows the last track after its player's power went, and a remote listed though it was switched off. Find a problem and the status sheet need no new check: with the fix the remote's page and the player's list say what is so.

## [0.11.85] - 2026-12-23

### Fixed

- **A remote left running while its player is off goes on drawing.** With the player switched off a remote drew one or two frames a second where it draws sixty: its window stood still most of every second, a clock with seconds jumping. The remote tried for its link to the player, and asked Volumio what plays, on the loop that draws, and a machine that is off answers nothing, so every try waited its whole time. Since 0.7.0. The link is now tried, and Volumio asked, beside the drawing loop; a try that has ended is taken up with the next frame, and the next try comes two seconds after it. A remote whose player is there starts and shows as before.
- **The player's own screen asks Volumio beside its drawing as well.** While the plugin's channel is gone the display asks Volumio itself what plays, and for its queue where the theme shows of it. It asked on the drawing loop, where an answer slow to come held the picture.

### Diagnostics

The profile line (`GLASS_PROFILE`) says the longest of its sixty frames, so a loop that stood still for a moment shows where the average hides it; the Logging and Tests pages say so. The Troubleshooting page has a row for a remote whose picture stands still while its player is off. Find a problem and the status sheet need none: the player cannot see how a remote draws, and the remote's own page says "waiting for the player" as before.

## [0.11.84] - 2026-12-23

### Fixed

- **A browser view no longer stops when the display writes to its log.** On the Face tab and in Anymote the face could stop and the page say "The face could not start:". The display stamps each line it logs with the time, and the module a page runs has no system clock to ask: asking stopped it. Any line the display logged in a browser view did this, since 0.9.13; in 0.11.83 the end of a forecast reading logs one, so a view open at that moment stopped for certain. The log's time in a browser is now the page's own, handed in with every frame like the display's. The player's screen and the remotes were not affected.
- **A browser view whose face stopped says the first cause.** It said what the page's next call met in the stopped module ("RefCell already borrowed") in the place of the words that stopped it.

### Diagnostics

The Troubleshooting page has a row for a browser view that says "The face could not start:": the words after it are the module's own and belong in a report. Find a problem and the status sheet need none: the page itself says it. The build now refuses a browser module that can reach the system clock, in the workshop pass and at the release build (`scripts/face-module-gate.sh`), and the workshop pass runs the module as a page does through a forecast reading's end (`scripts/face-module-check.js`).

## [0.11.83] - 2026-12-23

### Fixed

- **A forecast no longer outlives its reading on a remote or in a browser view.** A reading is shown for three hours. At its end the player cleared it on every display it could reach, but a remote, or a page left open, whose player had been switched off in the meantime was never told, and went on showing the last forecast with nothing to say how old it was. The player now says each reading with the moment it ends, and every display lets go of the forecast at that moment by its own clock, with or without the player: the player's screen, a browser view and the remotes alike. The forecast comes back with the player's next reading. It needs glass-evo 0.11.83, on the player and on a remote; an older one shows the forecast as it did. A display's clock should be right: one that is ahead of the player's lets a forecast go that much early. For a display of your own: the channel's `weather` line carries `until`, in seconds since 1970 on the player's clock, and a remote's hello may carry `clock`; the Contracts page of the wiki has both.
- **Find a problem's line on a stale reading named the wrong time.** It called the reading "older than the hour the player asks at". The player asks every half hour and shows a reading for three hours, and the line now says the reading's age beside those three hours.

### Diagnostics

A remote says its own clock when it joins, and the player holds it against its own. Find a problem, under the remotes and under the forecast, names the remote whose clock is furthest from the player's, from five minutes, with the minutes: ahead as a cause, since a forecast leaves that remote early and does not show at all from three hours, and behind as a note. Where every remote's clock is within five minutes it says so. The status sheet's Connected row says the minutes beside such a remote, as "clock 12 min ahead of the player's". A remote that says no clock is not judged. The Troubleshooting page has two new rows: the forecast that left a remote or a page while the player was off, and the remote whose clock is not the player's. On the remote itself the log says once "the last reading is over"; its settings page needs none.

## [0.11.82] - 2026-12-11

### Added

- **Today's weather with the week, three ways to choose from.** The Screen tab's Forecast section has a new choice, "Today", shown while "What it shows" is the week. "Leads the week" sets the sky now large before the days and the temperature now in today's column, where that column's sky stood. "A column before the week" adds a column of its own, NOW, with the sky and the temperature now. "A line above the week" sets today's line, the weather now and the day's lowest and highest, over the days. "None" leaves the week as it was, and is how it comes. The first two make the forecast about a column wider and the third about twice as tall: a size the look comes with is fitted to the forecast's cells as before, and a size you set is kept as you set it. The temperature now takes the heatmap's colour where the heatmap is on. While the reading holds no temperature now, the week shows as it is. It shows on the player's screen, in a browser view and on the remotes alike, and needs glass-evo 0.11.82. A look of your own says it as `weather.week.today`: `none`, `lead`, `column` or `line`. Asked on the forum.

### Diagnostics

The status sheet's Forecast row says the choice beside the week, as "The week (Today: Leads the week)". Find a problem, under the forecast and the face symptoms, notes a choice that cannot show because the reading holds no temperature now. The Troubleshooting page has both in words, and what to do where the wider or taller forecast runs over the screen. The remotes need none: a remote draws what the player's look says.

## [0.11.81] - 2026-12-11

### Fixed

- **The status sheet said Today for the forecast's hours views, and did not read a look's own keys.** The glass-evo section's Forecast row named the week or Today and nothing else: with the forecast set to the next 24 hours it said Today. It names each view by its own words. The same section read the forecast's view, whether the skies move, When the player stops and the burn-in guard from your own settings alone, where the screen also takes them from the look chosen and from what the theme on show brings: a look of your own that sets one of them was reported as the built-in look has it. The section reads them as the screen composes them, as it did the buttons and the arrows, and Find a problem reads the same facts.

### Diagnostics

The sheet's own rows were the diagnostic at fault; none new is needed.

## [0.11.80] - 2026-12-07

### Changed

- **The page a held finger brings on a remote offers the window's other state.** Its first row is **Go full screen** while the remote's window is not full screen and **Leave full screen** while it is. It said Leave full screen in both, which did nothing in a window, so a remote with no keyboard could leave full screen on its screen and not come back to it. Go full screen takes the screen as the F key does, for this run; the Display setting on the remote's page decides how the next start opens, as before. A frameless window counts as not full screen. The words on the screen follow the same state, along a theme's bottom after a start and on the status screen: hold a finger "to go full screen or quit" in a window, "to leave full screen or quit" on the whole screen. Asked on the forum, for a remote with only its touch screen.

### Diagnostics

None new is needed: the remote's log says `the screen's page: going full screen` beside `leaving full screen`, and the wiki's Remotes page and its Troubleshooting row name the row by the window's state.

## [0.11.79] - 2026-12-07

### Fixed

- **On a remote, the page a held finger brings played or paused the player.** A remote that does not draw the Glass interface plays or pauses its player at a touch of its picture. The page a finger held for two seconds brings took its touches, and that rule counted them all the same, since 0.11.4: the lift of the finger that opened the page, and every tap on the page, on a row or beside it, each played or paused the player. Leaving full screen or quitting a remote by touch could start the music or stop it. A touch the page takes is the page's alone; a tap on the picture plays or pauses as before.

### Diagnostics

None new is needed: the player's log says every play and pause as before, and the remote's log says what was asked on its page.

## [0.11.78] - 2026-12-07

### Fixed

- **A remote with no player did not answer a held finger.** The status screen, shown while a remote has no player set or cannot reach it, says to hold a finger on the screen for two seconds to leave full screen or quit, and nothing came when one was held, since 0.11.5: the page came only over a theme. A panel with only its touch screen and no player had no way out on the screen itself. The status screen takes the held finger as a theme does and shows the same page, with Leave full screen, Quit the remote and Cancel.
- **A remote's window answered nothing while it asked for its player.** A remote that cannot reach its player asks again five seconds after each try, for up to five seconds, and while it asked its window was not looked at, since 0.7.3: the F and Escape keys were answered seconds later, and a finger held then was counted late or not at all. The window is looked at through every try, and through the bringing of the player's theme while the status is on show, so a key is answered at once and a finger that is down or a page that is open stays as it is.
- **The status screen's lines were cut at the window's edge.** A line wider than the screen ran off it, and the line on the held finger lost its end. A line goes on in the next, and no word is lost.

### Diagnostics

None new is needed: what a remote's own screen answers is not the Manager's to see. The remote's log says `a finger held: the way out is on the screen` and what was asked on the page, on the status screen as over a theme. The wiki's Troubleshooting row for a panel with no keyboard and no player stands as it is.

## [0.11.77] - 2026-12-07

### Added

- **Shut down the player, on the Manager's System tab.** The player's panel has a third button beside Restart the backend and Reboot the player. It asks first, and the question names the player, since the wrong tab among many Managers is the mistake to stop. The player is then shut down through the backend's own call, as the Volumio menu's Shutdown and the face's Power off do. The page says the player is shutting down and, once the player no longer answers, that it is off and starts again only at the player itself, by its power button or its power supply; it does not wait for it. A player that still answers after ten minutes did not go down, and the panel's own words return. In all eleven languages. Asked on the forum, for the maintenance of many players in a row.

### Changed

- **The Manager's API.** `POST /api/system/shutdown` beside `POST /api/system/reboot` and `POST /api/system/restart-backend`: 202 with `{ "ok": true, "shuttingDown": true }`, the shutdown a second and a half after the answer; 500 `no-shutdown` where the backend offers no such call.

### Diagnostics

None new is needed: the button says on the page what it does and what follows, and a player that is off answers no check. The wiki's Manager page says the three buttons, its API page the three routes.

## [0.11.76] - 2026-12-06

### Fixed

- **On DSD the meters fell behind the sound and stopped after a few minutes.** Native DSD and DoP alike, since 0.7.0, while linear audio was not affected: the needles ran later and later behind the sound from the first second and stood still after a few minutes, the sound playing on. The tap measured one-bit audio in more hops than the stream holds, a hop of its own for whatever a write left short of one, and placed each hop a whole hop after the one before, so the hops waiting for their time grew in number until their line was full; from then on every new hop pushed out the one whose time was next, and none was shown. One-bit audio is measured in a hop per 1024 frames whatever the player writes, what a write leaves short carried into the next. A hop behind its sound closes in on it and is never placed more than a second behind. A full line joins its hops two into one and loses none. Asked on the forum.
- **The meters ran behind the sound.** A hop is shown when its audio is heard, by the delay the sound card says. The tap took that delay as counted from the last frame it had at hand, which it is not while a write crosses in pieces, while the player writes as the tap asks, at a buffer's fill, or where another plugin stands above the tap. The meters then ran behind the sound by up to the length of a write, the more the larger the player's writes: multichannel audio, the highest DSD rates and deep buffers most. Each piece now carries its place in the stream, and the delay is taken only together with the place it counts from. On a test device with a clock of its own every hop of every stream is shown within 5 milliseconds of its sound, where the release before ran from 60 milliseconds to more than a second behind.
- **At the highest rates the meters lost part of what was written.** The line that carries the samples from the audio to the measuring held the same half a million samples for every stream, and a stream whose buffer holds more lost the rest to the meters, DSD512 on every write; the sound itself was never touched. The line holds the stream's own buffer: a megabyte of memory for most streams, sixteen at the most.
- **After a seek the meters showed sound that was not played.** A seek drops what the sound card had not played yet; its hops were shown all the same, and the first hops of the new position came up to 25 milliseconds before their sound. A stream begins where the player prepares it: what was written before is passed over, and what waited is dropped with the sound.
- **On native DSD both needles showed the two channels mixed.** The tap took alternate samples for the channels, where each channel of native DSD has words of its own; left and right read the same. Each channel is measured from its own words. DoP was not affected.
- **A sound card whose clock runs fast left the meters further behind every minute.** A hop that came sooner than a hop after the one before was moved later, and the lag was kept: at the quarter of a percent USB allows, a third of a second after two minutes. The lag is given back.
- **A DoP stream written in very short pieces was read as linear audio.** A piece of fewer than eight samples cannot show DoP's markers and was measured as linear audio, a burst of full level on the meters. It is what the stream's last piece that could tell said it was.
- **Hops that waited while the theme changed went out with the old spectrum's bands.** A theme that asks for other bands, another scale or window while hops wait for their time: those hops went into the new ring with the bands of the one before, cut or padded to fit. They keep their levels and carry the new spectrum's bands empty.
- **A count that wraps on a 32-bit player.** The count of pieces between the audio and the measuring wraps after weeks of unbroken play, and the look that met the wrap lost its pieces. The count is read across its wrap.
- **A ring read in the instant of its making.** A ring's file said what it was, its first eight bytes, before the rest of its header was written, at its making and when it was made again after a logout. A reader that opened it in between, a window of nanoseconds, kept a header with zeros in it for the life of the stream: a spectrum's scale among them, and an audio ring's mark for one-bit audio. What the file is, is written last, and the display and the tap's own tools ask it first. The contract says so for every other reader.
- **One-bit audio is marked as such.** The flag for one-bit audio on a hop, in the ring's and the wire's contract, was not set on the hops the tap published. Every hop of DoP and native DSD carries it.
- **The Status tab said "measured" while the meters stood.** The Player row read "measured" whenever any ring of the tap was written, the audio ring among them, which is written from the sound itself before any measuring. It reads the measurement ring.

### Changed

- **evotap 0.1.2.** The tap with the fixes above. The rings' layouts, the demand and the snippet are as they were; each tap takes memory for its stream's buffer, as the contract says. Released at foonerd/evotap in step.

### Diagnostics

- **Status tab, the Player row.** While something plays it says "measured", or why not: "not measured: the source plays below the tap", "not measured: the sound passes the tap, the measuring has stopped", or "not measured: a format the tap does not measure".
- **Find a problem, "The meters show but do not move".** A measuring that has stopped is named as a likely cause and as a fault in Glass, with what brings the meters back (stop and play again) and the report to make; a format the tap passes on and does not measure is named by its name.
- **A remote's report.** The player state line says "the measuring has stopped" where the player's does.
- **The Manager's API.** `GET /api/status` carries `measuring` beside `measured`: `{ "state": "measured" | "stopped" | "format" | "below", "format" }` while the player plays, null otherwise.
- **Troubleshooting**, "The meters show but do not move", says the three states and what to do in each. The words are in all eleven languages.

## [0.11.75] - 2026-12-05

### Changed

- **The Open a GitHub issue button opens the issue through GitHub's form.** The button of the Manager's report and of a remote's report opened a blank issue with the report as one text, while an issue written by hand on GitHub is asked for twelve answers by the form. The button now opens that form with the boxes the player knows already filled: the Volumio version, the Glass version, the device and its RAM, the screen from the sheet's Screen and Panels rows, the theme on show, the source while something plays or is paused, the performance profile and the log's link. What happened holds your own words and the report's head, with the whole report under them where the address can carry it; a longer report is on the clipboard, and the box says to paste it there. The title is the symptom and your words. What you expected, the steps and the tick for full logging are yours to give on GitHub, and nothing is sent until you send it there. A remote's button fills what a remote knows: its own version and the player's, its machine and the player's device, its screen, the player's theme, source and profile, with addresses hidden as in its report; the log's link is the player's report's to give.

### Fixed

- **A report whose log was sent while another tab was on show came without the Panels row.** The Manager reads the screen's facts for the Status sheet on show alone, and a report took the sheet as it stood. A report now reads them whatever tab is on show.

### Diagnostics

No new check, sheet row or Troubleshooting row: the change is where a report goes. Troubleshooting's "Reporting a problem" and the Manager and Remotes pages say what the button fills and what stays the reporter's.

## [0.11.74] - 2026-12-05

### Fixed

- **The one-line installer told a player that is not Volumio 4 that the release was bad.** Reported on GitHub: on Volumio 3 it downloaded the release and then said "the zip's signature does not verify; it is not the release as published", of a release that was as published. That player's OpenSSL (1.1.1) cannot make the check at all, and the installer took its refusal for a signature that does not hold. The installer now asks the player which Volumio it runs before anything is downloaded and stops there on another than Volumio 4, saying which: "this player runs Volumio 3.x on Debian buster; Glass runs on Volumio 4 (Debian bookworm). Nothing was downloaded and nothing was changed". It reads the system's own word, the one Volumio's plugin manager reads for the same question, and holds it to what the plugin's package declares.
- **An openssl that cannot check is told apart from a signature that does not hold.** The installer first tries the check on a key and a text of its own. Where the player's openssl cannot make it, the installer says so with the version found, downloads nothing, and says that nothing is known against any release. The build's fetch of its components tries its machine's openssl the same way.
- **A release that did not fit where the installer unpacked it was called "not a Glass release zip".** The player's unpacker returns success where the place it writes to is full. The installer now counts what came out against what the zip lists, and says how much came out, how much room is left there, and that nothing says the zip is bad.
- **The installer unpacked the release in the player's memory.** `/tmp` on a player is its memory, half of it at the most. The installer kept there the zip, the release unpacked beside it, and at the hand-over the plugin manager's own copy of the zip: about 280 MB at the most, where a player with 512 MB of memory has no more than 256 MB of `/tmp`. The release is now unpacked for the check on the player's storage, in `/data/glass-installer`, as the player's plugin manager unpacks one, and `/tmp` holds the zip alone: about 143 MB at the most. A zip given with `--zip` is read where it lies and goes into the drop folder only once it is verified, and only for an install. Measured in a replay of the install; not run on a player with 512 MB.
- **An install that was cut off left the release in the player's memory until a restart.** Ctrl-C, a closed terminal or a kill ended the script without its clean-up, and the zip and the unpacked release stayed in `/tmp`. What the script puts on the player for the check is now removed however it ends, a zip in the drop folder after a refusal included. A folder that a run without power left on the storage is cleared by the next run.
- **A download or a copy that finds `/tmp` full says so**, with the room left, and says that nothing is known against the release.
- **A zip that lacks a file its manifest names is told so**, as the Manager tells it; the installer said that the file "does not match".

### Diagnostics

None in the Manager: the installer runs before Glass is on the player, so Find a problem and the sheet have nothing to read. Each of the installer's refusals names its cause in its own sentence, and Troubleshooting's Installing table has a row for each new one and for the folder a run without power leaves.

## [0.11.73] - 2026-12-05

### Fixed

- **On Android a themes folder could not be chosen while the app lacked access to the device's files, and the page did not say why.** Reported on the forum: "Read the folder" answered "Permission denied", and Apply then refused with "the theme is a folder name under the themes folder", which named the wrong fault. The app asked Android for the access in one place alone, at its own start with a folder theme already set, so a remote on the player's theme or on an own theme had no way from its page into a folder's. Android's own question now comes whenever the folder is read at the user's word and the access is missing: from the page (the folder's way chosen, another folder named, "Read the folder"), from the Themes gallery opened on the folder or turned to Folder, and once at the app's start as before. Asked from the page in a browser on the same device, it comes when Glass is in front again: Android opens no screen for an app behind another. Where the storage permission was refused for good Android asks nothing, and the app's own screen in Android's settings opens instead.
- **Android 10 never read a folder under Download, whatever was allowed.** That Android keeps other apps' files from an app that holds the storage permission unless the app asks for the storage of before, and the app did not. It does now (`requestLegacyExternalStorage`): installed over the app before it, it reads the folder with the permission it already has. From Android 11 the access is "All files access", as it was.
- **The page says what stands in the way and what to do.** Beside "Read the folder": the system's own words, that Android has not given the app access to the device's files, that its question opens on the device, and to read the folder again after it. The app knows whether it has the access from Android itself, no longer from a read that failed.
- **No setting could be applied from a remote's page while its theme's list could not be read**, on any system. With an own theme and the player off, or a folder theme and its folder away, Apply sent an empty theme and the remote refused the whole change, whatever had been changed. Where a folder's themes were listed and their texts could not be read, an Apply emptied a saved list of meters without a word. A saved theme now stays the page's choice, marked in its list, and Apply leaves it and its meters as they are. A way with no theme to send is not applied, and the page says what is missing: "No theme is chosen", with the reason. The remote's own refusal of a folder theme with no name says the same.
- **Another folder named and Apply pressed at once saved the new folder with a theme of the folder before.** The page reads the folder when the folder's way is chosen and when another folder is named, Apply waits for a read in flight, and a theme saved from one folder is not carried to another.

### Diagnostics

These are for a remote: its Status panel has a new row, "Themes folder", how the folder's last read went, whoever read it, the page, the gallery or the display's start; its Prerequisites names the Android's API level and whether the app has access to the device's files; its report carries both. Troubleshooting has the rows for Android's access, for Android 10, and for "No theme is chosen". Find a problem and the player's sheet are as they were.

## [0.11.72] - 2026-12-04

### Added

- **An extra for a remote with the Glass interface: the player's Volumio page, from the sheet.** Asked for on the forum, for a phone or a tablet that is the remote and also the hand on the player's own page. With the new switch on, in the settings page's panel The Glass interface, "Open the player's Volumio page from the sheet", the sheet behind More has one more tile, Volumio. A touch on it opens the player's own page in the browser the machine opens an address with: no address to type, and none to know. The switch is off as a remote comes and after an upgrade, and off the sheet is as it was: no tile, and nothing taken.
- **The remote hands the address to the system, and nothing more.** On Linux through `xdg-open`, on Windows as the system opens a link, on Android by Android's own ask, for which the app needs no permission it did not have. Which browser comes, and whether it fills the screen, is that browser's own setting: Glass is tied to no browser. The remote keeps running behind it, and the player is never told. The address is the player's own, the one the remote takes the album art from: port 3000 unless the player says another, and a port a player's status names outside 1 to 65535 is read as 3000, where it was cut down to sixteen bits before.
- **The twelve tiles stand where they stood.** The tile has a column of its own at the sheet's left, at its top, in the row of the arrows, Themes and Power; the cells under it are empty and take a touch without doing anything. The player's own screen, the Face tab and Anymote never show the tile: only a remote display's settings offer it.

### Fixed

- **On Windows, no console window shows when the remote hands an address to the system.** The remote is a windowed program, and it started the system's opener, a console program, without the word that keeps a console window away: one could show for an instant before the browser came, when the settings page opens as the remote starts, and it would have on every touch of the new tile. The opener is started with that word now, as the remote's other program starts on Windows already were.

### Diagnostics

The remote page's Status panel, and the report made from it, have a row "The player's page": where the tile leads and how its last press went ("handed to the system", or "could not open it" with the system's reason), or that it is not offered while the remote shows the theme alone. The remote's log says each press, and a word for the page that reaches a remote whose switch is off is said and not taken. Troubleshooting has a new line: a Volumio tile that is not there, or that opens nothing. Find a problem and the player's sheet are as they were: the switch is a remote's own setting.

## [0.11.71] - 2026-12-03

### Changed

- **A build no longer stops while GitHub's download path is down.** The build takes files from GitHub releases: the two signed components the plugin and the remotes carry, SDL's source for the Android app and its package for Windows, and the signing tool. Each was asked for by the release's download address alone, and on 8 November 2026 that path answered 504 for every repository for over an hour while GitHub's API served the same files: that day's release waited on it. `scripts/fetch.sh`, the build's one download, now asks the API for a release's file that did not arrive by its download address, with the workflow's own token where one is set (`GH_TOKEN`; without one the two questions a file costs count against the sixty an hour GitHub allows an address). `scripts/fetch-components.sh` fetches through it and has no download of its own. That way is taken only on such a day, so CI takes it at every push (`scripts/fetch-check.sh`: one release file fetched with the download address closed, held to its digest), and a break shows there first. What arrives is held as before to its digest, or to the signed sums and manifests, whichever way it came: the way a file travels decides nothing about whether it is trusted. Nothing on a player changes; a player's own downloads are as they were.

### Diagnostics

None new is needed: nothing a user meets is added or changed.

## [0.11.70] - 2026-12-03

### Changed

- **Glass's own code builds without a compiler warning on every target a release ships, and a warning on any of them now refuses the build.** The lints with warnings denied ran for the host and for the browser module alone. The two ARM players, the Windows remote and the Android app were compiled with nothing denied, and sixteen warnings had gathered in code a `cfg` gives to one system: the screen's power switch, which holds a card's handle and an X screen saver only on Linux; play-here's direct ALSA device, kept in memory where there is no ALSA; and the movie's own state on Android, where no movie plays. Each is compiled only where it is used now, with no warning silenced. `scripts/ship.sh`, `scripts/ship-windows.sh` and `scripts/ship-android.sh` lint their own targets first with warnings denied and build nothing where one warns (the two ARM targets, the Windows target, the three Android ABIs; `lint` as the argument stops after that pass), so CI and every release refuse a warning on any target. The Android app's own Java, the activity, had no warning and nothing that would refuse one: the same pass compiles it by itself with every lint of `javac` on and a warning refused. Nothing a user meets changes: built at one version before and after this change, the display, the daemon and the tap for the players come out as the same machine code on all three architectures; the Windows remote and the Android app differ only in the functions that held that code. SDL's own source, compiled as released for the Android app, warns by itself, once in its C on the 64-bit ABIs and in its Java; it is not Glass's code and is neither changed nor silenced.

### Diagnostics

None new is needed: nothing a user meets is added or changed.

## [0.11.69] - 2026-12-03

### Fixed

- **The forecast no longer waits five minutes after a cold start.** A player asks for its forecast as it starts. Where the network came up a few seconds later, as on a wired player whose address is leased after the plugin is up, that first ask failed and the next was five minutes away: the idle screen stood without its forecast for that long, and the sheet listed the failure among the player's recent problems. With no network at all the forecast is now asked for again after ten seconds, then at twice the wait each time, up to the five minutes: it comes within seconds of the network. A source that answers and refuses, or does not answer in time, is asked again after five minutes as before. An ask without network is no longer written as a warning until it has lasted the five minutes, so a start leaves the sheet's recent problems empty.

### Diagnostics

Find a problem's check of the forecast, the Status tab's Forecast row and the sheet are as they were, and say why there is none for as long as that lasts. Troubleshooting's line on a missing forecast says how it is asked for again.

## [0.11.68] - 2026-12-02

### Changed

- **A fresh install of the remote with the Glass interface shows the interface always.** "This remote shows", in the panel The Glass interface of the remote's page, stood at its first choice on a fresh install: the interface while glass-evo holds the player's screen, the theme alone while the kiosk does. Whoever installed the build with the interface beside a player that keeps its kiosk saw no interface until that choice was found. A remote started with no settings yet now begins at "the Glass interface always": the interface on this screen, whoever holds the player's. Following the player's screen remains the first choice, one setting away. A remote that has its settings keeps them through the upgrade, whatever they say, and one whose settings are from before the choice existed keeps following. The remote without the interface is as it was. The remote's log says so at that first start, and the help under the choice says what a fresh install shows.

### Diagnostics

None new is needed: the Status row "Glass interface" says which choice is in force and why, the remote's log says it where a session begins, and Troubleshooting's line on a bundle that shows the theme alone holds for a remote set to its first choice.

## [0.11.67] - 2026-12-02

### Fixed

- **A remote's Status no longer keeps the bar's word of an earlier session.** After the Glass interface had been shown and a session began without it (the player's screen back with the kiosk under a remote that follows it, or the remote set to the theme alone), the row "Controls" went on reading "shown, the look's word" beside "Glass interface: not shown". The word is a session's own now: a session that begins without the interface reads "none: the Glass interface is not shown", and one with it says its own word anew. The remote's report carries the same.

### Changed

- **The Status row "The movie" no longer stands empty.** It reads "none" where no picture of a video file is shown, and the Android app, which shows none, says so.

### Diagnostics

This is one for a remote: its Status panel and its report. Find a problem, the player's sheet and Troubleshooting are as they were.

## [0.11.66] - 2026-12-02

### Changed

- **A remote on an X server with no window manager says that its full screen did not take.** Where no window manager runs, a window asked to be full screen keeps the size it was made at, the theme's, while the display goes on drawing for the whole screen: a theme of another size than the screen shows cut, and nothing on the screen says why. The remote now asks the X server itself for the window's size, two seconds into a session and every ten seconds after. Where that is not the size the display draws for, the page's Status has the row "Window" with both sizes and the two ways out: start a window manager with the X server, or set Window to Windowed in the page's Display panel. The remote's log says the same once, as a warning, and its report carries the row. Nothing is said where the two sizes agree, nor on Wayland, Windows or Android, where the case does not arise.

### Diagnostics

This is one for a remote: its Status panel, its log and its report carry the check. Troubleshooting has the line for a remote's picture cut on an X server with no window manager. Find a problem and the player's sheet are as they were.

## [0.11.65] - 2026-12-02

### Changed

- **The remote page's Status says why the Glass interface is shown or not, and what would show it.** The row "Glass interface" read "shown" or "not shown" and nothing more; the reason was in the remote's log alone. The row now gives it: this remote follows the player's screen, and who holds that screen; or this remote shows the interface always; or it is set to the theme alone. Where the interface is not shown because the kiosk holds the player's screen, the row names the choice that shows it whatever the player's screen does, and the panel that has it. The remote's report carries the same words.
- **Two rows of the Status no longer stand empty.** "Spectrum bars" says that none are measured yet, and "Controls" that there are none while the interface is not shown.

### Diagnostics

This is one for a remote: its Status panel and its report. Troubleshooting's line on a bundle that shows the theme alone now points at the row. Find a problem and the player's sheet are as they were.

## [0.11.64] - 2026-12-02

### Fixed

- **A remote ahead of the release offered says so.** A remote that runs a test release newer than the latest release, with test releases off on it, read "That is the release offered" in its Version panel, as if it ran that one. It now reads "This remote is ahead of the release offered", with that release's number. No older release was offered to take, and none is.

### Diagnostics

The remote's report says it too, on its Version line: the release offered, and that this remote is ahead of it. Find a problem, the sheet and Troubleshooting are as they were.

## [0.11.63] - 2026-12-02

### Fixed

- **The Android app starts on a phone whose Android runs with 16 KB memory pages.** Newer Android devices run with memory pages of 16 KB where earlier ones have 4 KB, and a library laid out for 4 KB pages cannot be loaded there. The app's own display, its C++ runtime and its starter were laid out for 16 KB already; the SDL library was not. On such a device the app closed as it started: Android's own loader died loading that library, before a picture was shown. SDL is now built for 16 KB pages too. Nothing changes on a device with 4 KB pages, and the app installs over the one before it with its settings kept.

### Diagnostics

Troubleshooting has a new line for an app that closes the moment it starts on a new phone. Find a problem and the sheet are as they were: a player cannot tell why an app on a phone did not start.

## [0.11.62] - 2026-12-02

### Fixed

- **A remote says what it draws with, whichever screen opened its window.** A remote's settings page and its report name the driver and the renderer its window draws with, and warn where that is software. They were recorded only where a session opened the window. Where the status screen had opened it first, as on a fresh install with no player set yet, or when the player could not be reached as the remote started, the session kept that window and the record was never made: the page and the report said "no window yet (headless, or not opened)" for as long as the remote ran, while it drew. On a Windows machine without a graphics driver the warning that the window is drawn in software was lost the same way. The record is now made wherever the window is opened.

### Diagnostics

This is one: the Prerequisites row "draws with" on the remote's page, and the same line of its report, are right from the first screen on. Find a problem and the player's sheet are as they were.

## [0.11.61] - 2026-12-02

### Added

- **An extra for a remote with the Glass interface: how it takes its theme, from the Themes gallery.** Asked for on the forum, for a phone or a tablet as the remote of a player across the room. A remote takes its theme in one of three ways, set on its settings page under Theme: the player's, an own theme of the player's, or a theme from a folder on its own machine. With the new switch on, in the page's panel The Glass interface, "Change how this remote takes its theme from the Themes gallery", the gallery's header on that remote names the three as Player, Own and Folder, the one in force lit, and a touch on another changes to it. The gallery stays open and shows that way's themes. The switch is off as a remote comes and after an upgrade, and off nothing of it is shown or taken.
- **Each way keeps what it had.** Changing the way, from the gallery or on the settings page, keeps the theme and the meters the way just left had, and coming back finds them: an own theme of the player's while the player still has it, a folder's theme while the folder still holds it. A way taken for the first time starts from the theme the player shows, or the folder's first. Folder is offered only where the settings name a themes folder; without one it stands dim and takes no touch.
- **The player is never told.** As with every pick on a remote that does not follow the player, a change of the way is this remote's alone. Player means the remote shows what the player shows from then on; it does not carry the remote's theme to the player.

### Diagnostics

The remote page's Status panel, and the report made from it, say whether the ways are offered ("Theme from the gallery"). The remote's log says each change ("the face set this remote's own theme"), and a word on the way that reaches a remote whose switch is off is said and not taken. Troubleshooting has two new lines: a gallery header without the three names, and a Folder that cannot be touched. Find a problem and the player's sheet are as they were: the switch is a remote's own setting.

## [0.11.60] - 2026-12-02

### Fixed

- **A remote with a theme of its own takes the player's other settings as they change.** A remote set to "An own theme of the player's" or "A theme from a folder on this machine" keeps that theme whatever the player shows, and for that it never started its session again when the player's settings changed. So it also took everything else the player hands a display only when its session next began for a reason of its own: who holds the player's screen, the look of the Glass interface, the settings every display takes. With "This remote shows" at "the Glass interface while glass-evo holds the player's screen", such a remote kept the interface after the player's screen went back to the kiosk, and lost it at the next change of any of its own settings; it kept an old look the same way. A remote that follows the player's theme always took all of it at once. A remote with a theme of its own now asks the player when the player's settings change, and starts again only where something it takes of them changed. A change of the player's theme or meters starts nothing on it, as before.

### Diagnostics

The remote's log says when it starts again for this: "the player's settings changed in what this remote takes of them", then "around again". Troubleshooting's line on a bundle that shows the theme alone holds as it stands, and now for every way a remote takes its theme. Find a problem and the sheet are as they were: the player's sheet lists its remotes, not what each has taken.

## [0.11.59] - 2026-12-02

### Fixed

- **A page left open keeps the bar while nothing on the screen moves.** This is glass-evo's fix; Glass itself is unchanged and carries the number in step. The queue, the browser, the Themes gallery, the Power page and Play here each keep the bar for as long as they stand open. They did so only while they were being drawn again, and over a picture that stands still nothing is drawn again. With a look whose bar leaves on the idle screen (`buttons.idle: leave`), nothing playing, and nothing moving behind the page, neither a clock with seconds nor a forecast in motion, the bar left six seconds after the last touch and the page went from the screen with it while it stayed open: the next touches were taken by a page nobody could see, and a touch where a row or a card had been acted on it. An open page now keeps the bar in every frame, drawn again or not, on the player's screen, on a remote and in a browser view.

### Diagnostics

None is needed: the bar's presence is the interface's own, and nothing of it reaches a log or the player's status. Find a problem, the sheet and Troubleshooting are as they were.

## [0.11.58] - 2026-12-02

### Fixed

- **After a remote starts its session again, its bar is where it was.** A remote display starts its session again when its theme is changed from the Themes gallery or by the More sheet's arrows, when its settings are saved, and when the player's own settings change; the Glass interface over it stays as it is through all of them. Each session began the clock the interface reads at nothing, and the interface holds when its bar came and when it is to leave against that clock. After such a start a bar that was there was drawn with nothing of it showing, for as long as the session before had run when the bar last came, while its buttons still took touches; a bar that had left stood on the screen for as long. A Themes gallery open at that moment stood open unseen and took the next touch. The interface is now handed one clock for as long as the display runs.
- **A Themes gallery that stands open on a remote through such a start is answered again.** The gallery asks once for what it shows, and its answer ended with the session. Where the session started again under an open gallery, as when the remote's settings are saved from its page or the player's settings change, the gallery was left on "Asking the player…". The session that begins now asks again in the gallery's place, the player or the remote's own folder, as the remote takes its theme.

### Changed

- **A theme or a variant picked leaves the Themes gallery.** On the player's own screen the display starts again with what was picked, and that shut the gallery. On a remote the Glass interface stays through that start, and the gallery stayed open with it. The gallery is now left by the pick itself, on the player's screen, on a remote and in the Android app alike, and the theme picked is in full view.

### Diagnostics

None is needed: the bar and the gallery are the interface's own, and a remote's log says each start of its session ("around again") as it did. Find a problem, the sheet and Troubleshooting are as they were.

## [0.11.57] - 2026-11-29

### Fixed

- **The Android app shows a folder theme's gallery with its pictures.** On a remote with a theme from a folder on the device, the Themes gallery of the Android app listed the folder's themes by name alone, where a Linux or a Windows remote shows each with its preview. A remote draws those previews by starting the display a second time without a window, and an Android app cannot be started that way, so the app drew none and said nothing. The app now carries a small starter among its libraries, which Android lets an app run from there; it enters the app's own display for the drawing. The previews are drawn as on a desktop: one theme at a time, kept in the app's cache until the theme's `meters.txt` is newer, and shown on their cards as they land.
- **A preview that has just been drawn reaches its card on a slow device too.** On a remote with a theme from a folder, the gallery's answer is given again each time a preview lands. Where that fell in the frame after another answer, the older answer was put over the newer one: the picture just drawn, or the answer to a new ask, was not seen until the gallery was opened again. On a fast machine the two hardly ever met; on a slow one the last preview of a folder regularly stayed off its card. The newest answer is now the one the face is given, on every kind of remote.

### Changed

- **The Android app's libraries are unpacked when it is installed.** Android lets an app run a program only from the folder its libraries are unpacked to, so the package no longer has them read from inside itself. The package is smaller to download for it, about 16 MB where it was 40. It installs over the app before it, and the settings stay.

### Diagnostics

Troubleshooting's line on a folder gallery without pictures now covers Android: the app's log says each drawing, and where one failed the exact reason, among them an app whose libraries were not unpacked and a starter that did not start. Find a problem and the sheet are as they were: a player cannot tell what an app on a phone drew.

## [0.11.56] - 2026-11-29

### Fixed

- **A spectrum's decibel scale stands beside the bars, not under them.** With `scale.y` on, the labels were drawn inside the bars' own area, in its first pixels at the left: a graph's line ran through them along its base, bars rose behind them, and with bass in the music the picture covered them. The labels now stand in a column of their own, as wide as the widest label at `scale.size`, and bars, a graph, dots and a waterfall are laid out beside it and never in it, in every layout, mirrored or not, on the player's screen, in a browser view and on a remote. The faint lines at each step cross the bars alone.

### Added

- **`scale.y` names its side.** `left`, `right` or `both`; `True` is the left, where every theme has it, so no theme changes sides. One column for a run of bars: the two halves of a mirror share it at their outer side, each half of `dual-horizontal` has its own.

### Changed

- **A theme with `scale.y` on shows its bars narrower by the column.** The bars begin beside the labels where they began under them; their height is as it was. A wider `spectrum.size` in the theme's `meters.txt` gives them their former width.
- **In a box too narrow for both, the bars win.** Where the column would leave the bars less than half of their run, the scale is left out and the bars have all of it.
- A `level.range` that is no number (`inf`, `nan`) is not taken; the section keeps the range it had.

### Diagnostics

Troubleshooting has two lines: bars that begin further in than they did, and decibel labels missing in a narrow box. The Spectrum page's `scale.y` row says the sides and the rule. Find a problem and the sheet are as they were: nothing of this can stand wrong on a player in a way the player could tell.

## [0.11.55] - 2026-11-29

### Changed

- **A section of a spectrum theme shows the number of bars its own `bins` names.** A theme was drawn whole at the most bands any of its sections named: `bins = 64` in one section and `bins = 256` in another both showed 256, and changing one section's number changed nothing while another named more. Each section with `style` now draws its own number, on the player's screen, in a browser view and on a remote, gathered from what the theme is measured in; a section that names none draws all that is measured, as before, and none shows more than is measured. The sound is still measured once per theme, at the most bands any section names. Asked on the forum.
- **Themes keep their look: their numbers are made to say what they showed.** A theme written before this may name numbers that never showed. When the player first starts as this version it looks through every theme it holds, once, and sets each section's number that differs from the theme's biggest to that, so every section draws what it drew; the file as it was is kept beside it as `spectrum.txt.before-bars`, nothing else of it moves, and what was done is recorded with the themes. A remote does the same once for a themes folder of its own. The collection's themes of that kind are corrected alike, so an install from the Catalog looks as it did.
- **Even out the bars.** A theme's card in the Themes tab says where its sections name different numbers of bars, and offers the same correction on demand. In all eleven languages.

### Breaking

- **A theme with sections of different numbers that is brought in after the upgrade shows those numbers.** From an old zip, or copied in by hand, such a theme showed its biggest number in every section before; it now shows the number written in each, which may be fewer bars than it showed. Even out the bars on its card puts the former look back.
- **A remote with a theme of its own draws that theme's own numbers.** It drew every section at what the player's theme was measured in. It never shows more bands than the player's theme is measured in: a section that names more shows what is measured, and the remote's page says so. A remote follows the numbers with a player of this version or later; with an older player it draws as before. Upgrade the remotes with the player.

### Diagnostics

The Status tab has a Spectrum bars row: what the theme on show is measured in, the numbers its sections name where they differ, and the themes whose numbers could not be brought in line at the upgrade; the same is in the status and so in the report. Find a problem notes a theme on show whose sections name different numbers, with where to even them, and themes the upgrade could not correct. A remote's Status panel has Spectrum bars, and its log says a section that names more than is measured. Troubleshooting has three lines: fewer bars than before, a changed number that changes nothing, and a remote that shows fewer than its file says.

## [0.11.54] - 2026-11-29

### Fixed

- **A run that draws previews no longer ends well without a picture.** The display's snapshot run, which draws the Manager's previews of a theme, the packager's, and a remote's own previews of a folder's themes, counted a meter's settle time from the start of the run: where the start took longer than that time, nothing was saved for the meter and the run still called itself done. A picture that could not be written was only said, and the run ended well all the same. A meter is now saved once a frame of it was drawn and has stood its settle time; a meter of which no frame comes within twenty seconds is given up and said; and a run that wrote no picture ends in failure with its reason.
- **A remote says exactly why a folder theme's preview could not be drawn, and puts a drawn one in place more patiently.** Its log gave one sentence for three different faults. It now names the one that happened: the drawing's own last words, a folder or a thumbnail that is not there, or a picture that could not be put in place, with the system's word on why. A drawn picture is moved in place over several tries and copied where the move is refused each time, as a virus scanner on Windows may hold a file that was just written. For the report from the forum of a Windows remote whose gallery of a folder's themes showed the names without pictures.

### Diagnostics

A remote's log, and so its report, carries the exact reason where a preview could not be drawn. Troubleshooting's line on a gallery with names and no pictures says where to read it. Find a problem and the sheet are as they were.

## [0.11.53] - 2026-11-29

### Changed

- **On a remote that keeps a theme of its own, glass-evo's Themes tile and its arrows on the themes change that remote, never the player.** A remote set to an own theme of the player's, or to a theme from a folder on its own machine, shows that theme whatever the player shows; the gallery of themes on its face still reached across: it listed the player's themes and a pick changed the player's screen, while the remote stayed as it was. A word of the face about themes now concerns the themes of the screen it is on. On a remote with an own theme the gallery lists the player's themes with the player's previews, the one framed as on show is the remote's own, a variant picked makes that theme with that one meter the remote's own, Apply theme makes the theme the remote's own with all its meters at random at the pace the remote has, and the arrows set to the themes step through the player's themes for the remote alone. On a remote with a theme from a folder the gallery lists the folder's themes, and a pick or a step changes the remote alone. The setting a pick makes is the one the remote's page shows and saves, and the remote starts its session again with it, as after its page. A remote that follows the player is as it was: its gallery is the player's and a pick changes the player. Asked on the forum.
- **A remote draws the previews of a folder's themes itself.** No player has those themes, so the remote draws their previews as the player's Manager draws its own, by starting its own program without a window on the theme, one theme at a time, and keeps them in its cache: fresh while not older than the theme's `meters.txt`, drawn again by another version. The gallery answers at once and the pictures come in as they are drawn. On Linux and Windows; on Android an app cannot start itself again, and the gallery shows the names there.

### Diagnostics

A remote's log says each change its face made to its own theme, and each drawing of previews. Troubleshooting has a line for a theme picked on a remote that does not change the player, and one for names without pictures on Android. Find a problem and the sheet are as they were: they read the player, and a remote's own theme is on the remote's own page.

## [0.11.52] - 2026-11-29

### Fixed

- **Drawing a theme's previews no longer changes what the player says is on show.** When the Manager drew previews, after a theme was installed or given as a zip, when stale previews were drawn again or when a theme was packaged, the run that draws them told the player of every meter it drew as the meter on show. Until the screen next changed its meter, the Status tab named the last meter drawn, the gallery of themes framed the wrong variant or none, a browser view tried to start that meter, and a remote showing the player's meter walked through the meters when it was the theme on show that was drawn. Only the display on the player's screen says what it shows; a run that draws for no screen says nothing.

### Diagnostics

None needed: the fault was a wrong word from the drawing of previews, and the Status tab, Find a problem and the sheet read the screen's own word again; Troubleshooting is as it was.

## [0.11.51] - 2026-11-29

### Fixed

- **A theme's preview in glass-evo's gallery of themes keeps the theme's own shape.** The gallery that the Themes tile opens over the theme drew every preview stretched into its card's box of 16 to 9, so a theme of another shape, 1480x320 or 800x480, looked distorted there, while the Manager's own cards showed the same pictures as they are. The preview now lies within its card in the theme's own shape, in the middle of the box, on the player's screen, on a remote and in a browser view. For it the renderer has a reader that lays a picture within a box in its own shape, `read_within`, beside the one that fills a box and the one that covers it, and the `face` module offers it to a face. Reported on the forum.

### Diagnostics

None needed: the fault was in how a picture is drawn, with no state for Find a problem to read; the sheet and Troubleshooting are as they were.

## [0.11.50] - 2026-11-24

### Added

- **The movie's decoder from a file.** Install from a file took the Glass and glass-evo zips and kept the remotes' archives, while the player's own decoder for the picture of a video file could come only from GitHub, fetched by the player itself: a player that could not reach GitHub, or reached it too slowly, had no way to it. The System tab's Install from a file now has "Choose the decoder's archive" and "Install the decoder". One file is taken: the decoder's release archive for the player's architecture, of the version this Glass names, as GitHub publishes it; the box names the file and its address. The player holds it to the signature it carries inside, with no network, and puts it in place as a fetch does. Any other file is refused with the right file's name and nothing is touched: an archive for another architecture or of another version, a remote's archive, a zip, the decoder's sources. One download serves every player of the same architecture. The Video tab says which file the decoder is and that the player itself downloads it, the browser taking no part, while the decoder is not in place. In all eleven languages. Asked on the forum.

### Diagnostics

Find a problem's finding for a movie without a decoder names the file and the way in from a file. Troubleshooting says the same under "No decoder on the player" and has a line for a file the player does not take. The Status tab's Movie row says what stands, as before.

## [0.11.49] - 2026-11-24

### Changed

- **A download carries on from where it broke.** A download whose connection broke was made again from its first byte, up to three times, and the movie's decoder had one try alone, so on a slow or brittle link to GitHub a file could reach nine tenths and start over, time after time. Now what has arrived is kept and the rest asked for: when the connection breaks, stands silent for a minute or the server fails, after 2, 4 and 8 seconds for tries in a row that brought next to nothing. When those run out the failure is reported and what had arrived stays, so the next try, by the button or by itself, carries on from there. The whole is held to its digest before anything is installed, as before; a kept part that turns out not to be of the file is dropped and the file brought down once more. One rule for the Glass zip, the glass-evo component, the movie's decoder and a theme from the catalog. Asked on the forum.

### Diagnostics

Each carrying on is a line in the player's log, with where the download stood and why it broke, and so is a download that carried on from what an earlier try had left. Troubleshooting's line for a download that fails says that pressing again carries on. Find a problem and the Status sheet are as they were: a job's own words say why it failed.

## [0.11.48] - 2026-11-23

### Added

- **What the More sheet's arrows of glass-evo step is a choice, the meters as it comes.** The Manager's How the screen looks has a new section, More sheet, with "The arrows step": the meters of the theme on show, one touch to the meter before or after the one on show by the rule below, or the installed themes, one touch to the theme before or after this one as the arrows did. The tiles' words follow the choice. In all eleven languages. The Status tab's glass-evo rows say which stands. Asked on the forum.

### Changed

- **A step by hand through a theme's meters follows one rule on every screen, and with one meter set it moves that one.** A theme's own `meter.next` and `meter.previous` buttons stepped differently on the player's screen and in a browser view: the screen showed another meter at random where all meters play at random and did nothing where one meter is set, while a browser view stepped the theme's order. Every screen now steps to the meter after or before the one on show, round at either end: in the list's order where a list of meters is set, in the order of the theme's `meters.txt` where all meters play at random (the rotation goes on from there at its next change) and where one meter is set. With one meter set the meter stepped to becomes that one, saved, and nothing starts again for it: the screen that stepped shows it already, and a remote that shows the player's meter takes the change and carries on. A step on a remote that shows the player's meter now moves the player's screen and every other view with it, as a step in the Face tab does; a remote that keeps a meter of its own steps for itself alone. A remote sends its step only to a player that knows the word, so an older player logs nothing new.

### Diagnostics

The Status tab's glass-evo rows carry what the arrows step. Find a problem notes, under the touch, the face and the look, arrows that step the meters of a theme with one meter: nothing to step to, by design, with where the choice is. Troubleshooting has a line for arrows that show another meter where another theme was expected, and one for arrows that do nothing.

## [0.11.47] - 2026-11-12

### Fixed

- **A film under the theme with `video.zorder = background` now shows, over the theme's background and under what the theme draws over it.** The box's `background` had put the film under the theme's background picture itself, so on a theme whose picture is opaque in the box, as most are, the film never showed, while the fan art's `background` lies over that picture: the one word meant two things, and a bezel drawn in the foreground could not frame a film. The film now lies where the fan art with `background` lies: over the background picture and the background artwork, under the needles and bars, the spectrum, the texts, the overlay artwork and the foreground, so the foreground frames the film and meters sit over it. `overlay` is as it was, the film over everything in the box, and so is the whole screen after a tap. The idle picture of `video.idle` lands at the same place with `background`. The same on the player's screen, the native remotes and the browser pages. The drawing order, with the movie's two places in it, is on the Themes page and the Skin Creation Guide; the Meters Reference row says where each value puts the film. Asked on the forum.

### Diagnostics

A Troubleshooting line for a meter, a text or the foreground over the picture: the box's `background`, by design, and `overlay` the other way. The Find a problem check and the sheet are as they were: the picture shows or it does not, and the theme's keys say where.

## [0.11.46] - 2026-11-12

### Added

- **The album art or the fan art in the video box while no film plays.** A theme's video box has a new key, `video.idle`: `albumart` shows the track's cover there, `fanart` the fan art on show, at the box's size with its scale and zorder, as the film would be; absent, the box shows the theme as it is, as before. The picture goes when a film comes and returns when it ends; a track without a cover shows nothing. On the player's screen, the remotes and the browser pages alike. The Meters Reference has the key.

### Diagnostics

Nothing new: the theme's own keys, read as the others are.

## [0.11.45] - 2026-11-12

### Fixed

- **Volumio's stand-in picture no longer blurs to a dark box behind the theme.** Where a track has no cover, a video file for one, Volumio answers its own dark artwork in place of a cover, and the display took it for one: with the album art set to show behind the theme, the bars around the theme showed that artwork blurred, a dark box, where the Settings page promised the colour. The display now learns the player's stand-in pictures from the player itself and counts one as no cover, on the player's screen and on every remote, so the colour shows, the rows show their own marks, and a remote's Status row says "the dark colour: the track has no cover". Asked on the forum.

### Diagnostics

The remote's Status panel's "On the screen" row says when the colour shows for want of a cover; the display's log says "is the player's stand-in picture: no cover" at the fetch; the Troubleshooting page has the row.

## [0.11.44] - 2026-11-11

### Fixed

- **A remote with a theme of its own shows the film from the moment it connects.** The player tells a remote its word on the movie when the remote connects, but told it before the remote's hello had said it was a remote, so the line never went; a remote that connected while the film already played, or while it stood paused, showed no picture in its own theme's box until something changed the line, which a theme switch on the player happened to do, and then kept the picture when the player's theme was switched back, since it decides from its own theme once it has the line. The line is now told at the hello. Asked on the forum.
- **A native remote shows a film in any container the player serves.** The address a remote fetches the file from came only for the containers a browser plays (MP4, M4V, MOV, WebM, OGV), so a MKV, AVI, TS, MPG or WMV file showed on the player's screen and never on a Linux or Windows remote, though its decoder reads them. The address comes for every video file; the Face tab and Anymote take it only for the containers they play themselves, as before.

### Diagnostics

Nothing new: a remote's Status panel's movie row and the player's Status tab say what shows, as before.

## [0.11.43] - 2026-11-10

**Breaking change for Windows remotes.** A Windows remote at 0.11.41 or earlier cannot bring itself to this release from its Version panel in one piece: the program that unpacks an upgrade is the one being upgraded from, and those releases read Linux archives only, so the movie's decoder is left out; and on a machine with no graphics driver the old display can stop answering Windows at its restart. Bring such a remote to this release once by running the installer from the release's zip (`remote\windows\install.ps1`), which keeps its settings, its players and its menu entries; from then on the Version panel's upgrades work as before and carry the decoder. Linux and Android remotes are not affected.

### Fixed

- **A Windows remote on a machine with no graphics driver no longer freezes.** Where Windows draws the desktop with its own Microsoft Basic Display Adapter (a virtual machine, a server, a card without its driver), the display drew through Direct3D on Microsoft's software rasteriser, and the window stopped answering Windows while the display itself ran on: Windows reported the program as not responding, the picture stood, and an upgrade's restart never came, though the settings page and the log went on. The display now asks Windows which adapter draws the desktop and, where that is Microsoft's stand-in alone, draws its window with SDL's own renderer, saying so in its log and on the Status panel's draws-with line, which also names the adapter. `SDL_RENDER_DRIVER` in the environment overrides the choice.

### Diagnostics

The Status panel's **draws with** line names the renderer and the adapter that draws the desktop; the Troubleshooting page has the symptom, and the one for a Windows remote upgraded from a release that read Linux archives only, which receives the decoder with its following upgrade.

## [0.11.42] - 2026-11-10

### Fixed

- **A remote's own upgrade places the decoder beside the display on Windows too.** The upgrade from the Version panel read the decoder out of a gzipped tar alone, so on Windows, where the release is a zip, the new display went in and the decoder did not, without a word; the remote then said no decoder ran. The decoder is read from either archive form, swapped in beside the display the way the display is (the one before kept as `.prev`, so a decoder that is running is renamed rather than written over), and the log says when an archive carries none.
- **A remote's movie report is no longer a warning on the player.** The player took a movie report from its own display only and logged a remote's as "not a command", a warning in the recent problems at every film a remote showed. A remote's report is heard and kept by no one, as its screen and meter reports are.

### Changed

- **The decoder programs in the Windows archive are signed with the display.** `evovpeg.exe` and `evovprobe.exe` carried the release key's signature on evovpeg's own release, checked before packing, and no Windows code signature; they are now placed before the signing step and signed with Azure Trusted Signing as `glass.exe` and the installer scripts are, in Glass's archive and glass-evo's bundle alike.

### Diagnostics

A remote's log says "beside the display" for each decoder program an upgrade placed, or that the archive carries none; the player's recent problems no longer carry a remote's movie reports; the Remotes page and glass-evo's On a Remote Display page say the decoder programs are signed.

## [0.11.41] - 2026-11-10

### Changed

- **glass-evo's remote bundles carry the movie's decoder too.** The decoder beside the display went into Glass's own remote archives in 0.11.39 and not into glass-evo's bundles, which are packed by glass-evo's release from the same Glass; a remote installed from a glass-evo bundle found no decoder beside it and showed the words in the movie's box. The pair moves together: glass-evo's Linux and Windows bundles now carry evovpeg beside the display as Glass's archives do, fetched and verified through Glass's component script from the Glass they are built on, so the one lock names the decoder both flavours of a remote carry. The script takes another tree to unpack under for that.

### Diagnostics

Nothing new: the words in the box and the status panel's movie row say the same on either flavour.

## [0.11.40] - 2026-11-10

### Fixed

- **The words in a remote's movie box read from across the room.** The words a remote shows in the movie's box when it cannot show the film (0.11.39) were set in one line and shrunk to the box's width, a few pixels tall. They now wrap word by word to the box's width at their own size, the title in bold above, the whole set smaller only when the box is too small for it; the panel is set once for its words and the box and kept while they stay.

### Diagnostics

The words in the box are the diagnostic itself; nothing else changes.

## [0.11.39] - 2026-11-10

### Added

- **The movie's decoder on every surface.** The Linux and Windows remote archives carry Glass's own decoder, evovpeg 0.3.2, beside the display, verified against its signed release before it is packed; the installers put it beside the display and the remote's own upgrade keeps it in step, so a remote shows the film out of the box with no ffmpeg on the machine. A remote that should use the machine's own ffmpeg and ffprobe says so in its settings file (`"decoder": "system"`); its status panel names which decoder runs. The player fetches its own decoder by itself the first time the picture is wanted and none serves, or an older one than the release names, trying again an hour after a failure; the Video tab's button fetches it at once as before. The player's decoder moves to evovpeg 0.3.2, which reads a file over HTTP as well as from the player's storage. Asked on the forum.

### Changed

- **A remote that cannot show the film says so in the movie's box.** A remote with no decoder to run showed the theme with the box standing empty and the reason only on its status panel. The box now carries the words on the screen itself, "No picture on this remote: no decoder ran on this machine", with what to do, and a file that cannot be opened for another reason puts that reason there the same way, until the player plays something else or the picture is turned off.

### Diagnostics

The words in the box are the diagnostic on a remote's screen, its status panel's movie row names the decoder that runs; the Status tab's Movie row on the player says which decoder serves; the Video tab's decoder line says the player fetches it by itself; the Remotes, Manager and Troubleshooting pages say so.

## [0.11.38] - 2026-11-08

### Added

- **A tap in the movie's box brings the picture to the whole screen; the next tap brings it back.** On the player's screen and on the Linux and Windows remotes the decoder is started again at the screen's size, so the film shows at its own resolution rather than the box's; the picture keeps its shape, the bars beside or above it filled by a blurred, dimmed copy of the frame refreshed about once a second, and the theme and the face are hidden under it until the next tap. While the movie shows, a tap in its box is the movie's: the face's controls, the theme's touch rules and exit-on-touch do not see it; a remote's own way out, a finger held two seconds, stays ahead of it. On the Face tab and Anymote the film goes to the whole stage over the theme with a blurred copy behind, and back at the next tap. Each screen answers its own tap. Nothing to set. Asked in the community.

### Diagnostics

The display's movie line carries whether the picture is at the whole screen; the Status tab's Movie row says "at the whole screen after a tap; a tap brings the theme back" while it is; Find a problem notes it under the movie symptom; a remote's Status panel says it in its movie row; the Troubleshooting page has a row for a theme gone behind the film; the Meters Reference, Anymote and Remotes pages say how the tap works.

## [0.11.37] - 2026-11-08

### Fixed

- **The movie's picture came back only with another file after a stop.** When the player stopped, the display let the picture go but kept the file in mind as already probed, so the same file played again was never opened again; Play after a pause from the Face tab or Anymote goes through a stop, which is where it showed. The display forgets the file when the player stops and opens it again the next time it plays. Since the first release of the movie. Found while testing on the player.

### Diagnostics

None needed: Find a problem's movie check already says when the picture is waiting or missing, and the Status tab's Movie row reads the display's report.

## [0.11.36] - 2026-11-08

### Added

- **A burn-in guard for OLED and plasma panels.** The look panel's Backgrounds section ends with **Guard against burn-in**, off unless turned on: on, the clock, the date and the forecast, with their glass, shift as one by up to **Shift, pixels** (1 to 16, 6 unless set) every **Every, minutes** (1 to 30, 3 unless set), the position drawn afresh each time so it spreads over the whole square and no bright pixel stands still for long. The picture behind them does not move. The same keys reach the player's screen, the Face tab, Anymote and the likeness, which shift together. Asked on the forum. Eleven languages.

### Diagnostics

The Status tab's glass-evo section has a row for the guard (off, or the shift and the interval); Find a problem notes a guard that is on under the face and look symptoms, with how far and how often and where the switch is; the Troubleshooting page has a row for a clock that stands a few pixels off or moves slightly; the Screen page and glass-evo's Face Themes page carry the lines and the keys.

## [0.11.35] - 2026-11-08

### Added

- **A second forecast source, with automatic fallback.** The forecast asks Open-Meteo first, as before; when Open-Meteo cannot be reached (a network that blocks it, an error, a timeout, an answer that is no forecast) MET Norway is asked in the same refresh and serves the reading, in the same shape, so the face shows the forecast all the same; the next refresh asks Open-Meteo again. Nothing to set. The credit under the place names the source that served, the Status tab's Forecast row names it, and the place search falls back to OpenStreetMap's Nominatim when Open-Meteo's search does not answer. The player identifies itself to the services as their terms ask. Asked on the forum by a user whose network could not reach the one source. Eleven languages.

### Diagnostics

Find a problem notes a reading that came from the second source, with what the first said; the Status tab's Forecast row carries "from" the source; the Troubleshooting page has a row for a network that cannot reach Open-Meteo; the Screen page and glass-evo's Face Themes page name both sources.

## [0.11.34] - 2026-11-08

### Changed

- **The pair moves forward together.** An upgrade of Glass through the Manager brings glass-evo along to the release that goes with the new Glass: the one of its own version where published, else the newest the new Glass works with, installed first and put back when the upgrade does not go in; before, glass-evo stayed where it worked and the header badge said a newer one was known. A glass-evo that cannot be brought along (its release out of reach, its zip not checking out) does not stop the upgrade: Glass goes in, and the last-upgrade line on the System tab and the Status tab's Last upgrade row say glass-evo stayed and why; Update brings it. A Glass zip installed from a file brings glass-evo along the same way where the player can see GitHub, and installs alone where it cannot. The upgrade confirmation says so. The first upgrade performed by this release brings glass-evo along; the upgrade to this release is performed by the release before it, which leaves glass-evo where it is. Asked on the forum and decided for safety, since the two may depend on each other. Eleven languages.

### Diagnostics

Find a problem notes, under every symptom, a last upgrade that left glass-evo behind, with the reason; the Status tab's Last upgrade row and the System tab's last-upgrade line carry "with glass-evo" or "glass-evo stayed at"; the Troubleshooting page has a row for a glass-evo that did not move with an upgrade; the Manager page's glass-evo paragraph says the rule.

## [0.11.33] - 2026-11-08

### Added

- **The pictures in turn when nothing plays.** The look panel's Backgrounds section has **Pictures in turn**, off unless turned on: on, every picture of the player's folder shows in turn behind the clock and the date, the chosen one first, each for **Change every** minutes (10 unless set), in the folder's order or **In random order**, with a **Transition** between them (none, a fade through the ground, or the two merged) over so many milliseconds, and, with **Motion while a picture shows**, a slow drift and zoom over the picture, the Ken Burns way, held off by the Light and Minimal performance profiles as the movie is. Off, the picture chosen shows alone as before. The player tells the next picture to its own display, the Face tab, Anymote and the remotes as a line over the channel, so the pictures change live, with no restart; a page that opens mid-show starts on the picture showing. Asked on the forum. Eleven languages.

### Diagnostics

Find a problem's picture check notes a show with one picture alone; the Status tab's picture row says the show is on and its interval. The Screen page and glass-evo's Face Themes page carry the lines and the keys.

## [0.11.32] - 2026-11-08

### Fixed

- A backup never took the forecast's place and unit, and a restore never put them back: they live in a file of their own beside the three a backup copied, since the forecast shipped in 0.8.79. A backup now takes that file whenever the player has one, a restore puts it back and the forecast reads it again and asks for a reading, and the zip that moves between players carries it. A backup made before this one has no such file and restoring it leaves the place as it stands. The backup's handling of its files moved into a module of its own with tests: what is taken, what is held to its rules before a restore touches anything, what comes back and what is left alone, and what a backup brought from another player keeps.

### Diagnostics

No new check; the Backups page names the fourth file.

## [0.11.31] - 2026-11-08

### Fixed

- A picture for the screen uploaded again under a name the page had already asked for showed in the look panel's likeness only after a hard refresh of the browser, and a picture replaced by another of the same name showed the old one until then: the likeness painted the picture from a fixed address per name, and a browser remembers what it loaded, or failed to load, at an address for the life of the page. The player now lists each picture with its stamp and the page puts the stamp in the picture's address, so a new picture is a new address and a fresh load, in the likeness, the cards and the thumbnails alike.

### Diagnostics

No new check.

## [0.11.30] - 2026-11-08

### Fixed

- The uninstall of 0.11.28, with "Do not delete themes" on, removed more than it should have: it kept the themes, the fonts and the backups and removed everything else under Glass's Internal Storage, among it files that are the user's and not the plugin's, the pictures for the screen when nothing plays, the forecast's place, and a development key. The uninstall now removes only what the plugin made and can make again, glass-evo and the kept one before it, the decoder, the catalogue's cache, the previews, the kept zips, the Manager's own state, the last picture of the screen and the screen's register, and leaves every other file where it is. With the switch off everything but the backups goes, as before. The lifecycle replayed on two players before the tag.

### Diagnostics

No new check; the Troubleshooting page's Starting over names what goes and what stays.

## [0.11.29] - 2026-11-08

### Fixed

- The panel did not dim after a reboot. "Dim while nothing plays" was scheduled only on a stop that followed playing, so a player that came up standing still kept the brightness at play until a track had played and stopped; the three settings themselves were kept. The panel now dims at a start as it does after a stop, with the same delay the look says, whenever the player stands still and nothing is dimmed or on its way. Since the dim shipped in 0.10.26; reported from a player with a backlight.

### Diagnostics

No new check: the Status tab's screen rows say the panel's brightness and whether it is dimmed. The Screen Power page says the panel dims at a start.

## [0.11.28] - 2026-11-08

### Fixed

- "Do not delete themes" kept more than its words said: with it on, an uninstall kept the whole of Glass's Internal Storage, glass-evo, the decoder, the catalogue's cache, the previews, the kept zips and the Manager's own state. The uninstall now keeps, with the switch on, the themes (meters, spectrum, faces, fonts), the backups and the ask itself, and nothing else; with it off, the backups alone, as before. A reinstall takes its settings from the newest backup, as it did; the Troubleshooting page says so, and how to start truly afresh. Found by the lifecycle replay on two players; the whole lifecycle replayed on both before the tag.

### Diagnostics

No new check; the Troubleshooting page's Starting over says exactly what stays through an uninstall and where a reinstall's settings come from.

## [0.11.27] - 2026-11-07

### Changed

- The Manager's settings sorted by kind, after a report on the forum that the Appearance tab mixed the theme's place with the sound's timing and the movie. The Appearance tab's Display section now holds the theme's place on the screen alone: fit, the blurred art behind, position, scale and the margins. The meters ahead of the sound have a panel of their own on the Screen tab, **The screen and the sound**, since the lead belongs to a screen whose own path to the eye runs behind the sound, whatever theme shows. A new **Video** tab between Screen and System holds everything of the picture of a video file: the switch, the decoder with its fetch and removal, and the sound output delay. Every setting keeps its key, so nothing is migrated and nothing restarts; each of the three panels saves through the one route as before.
- Find a problem's movie causes and their words in the eleven languages send a user to the Video tab; the Troubleshooting lines and the Manager, Settings, Anymote, Remotes and Meters Reference wiki pages say the new places.

### Diagnostics

The movie's three Find a problem causes point at the Video tab; the sheet rows are unchanged; the Troubleshooting lines for the picture, the decoder and the meters' lead name the new tabs.

## [0.11.26] - 2026-11-07

- **Every meter in a package's preview, at a switch.** Package tiles a theme's first nine meters into its preview, three across, a card for the Catalog rather than an inventory (asked on the forum, where a theme of thirty meters was expected to show them all). The Themes tab gains the switch **Every meter in a package's preview**, off by default: on, the package's preview tiles every meter, a theme of thirty meters making a picture eleven rows tall, the packaging taking the settle seconds a meter; the packager takes the count on its command line (`--tiles 9`, `--tiles all`). The Catalog's thumbnail of a contributed theme is the preview at the top of its zip, the package's own or one an author put there by hand.

## [0.11.25] - 2026-11-06

- **The movie's box cleared whole.** Since 0.11.22 the step that leaves the theme's box clear for the picture named its far corner by its size rather than its corner, so the painting stopped short of the box's last rows (and, after a partial repaint, its last columns) and the theme stayed painted there: a 16:9 picture in a box of 396 rows showed its top 348 and looked glued to the top, on the player's screen, the remotes, the Face tab and Anymote alike. The bounds are corners now, as every step's are; a test paints the box and reads its last row and column.

## [0.11.24] - 2026-11-06

- **The Android app builds again.** The movie's tick had lost its guard in 0.11.23, whose release workflow stopped at the Android build and published nothing on either repository; this release carries 0.11.23's change, the movie on the Linux and Windows remotes, whole.

## [0.11.23] - 2026-11-06

- **The movie on the Linux and Windows remotes.** A remote display shows the film in the theme's box as the player's screen does: the player serves the playing file to its remotes while the picture is on, and the remote decodes it with the machine's own `ffmpeg` and `ffprobe` found by name (any distribution's, or the Windows builds from ffmpeg.org; they read the file over HTTP with range seeks), scaled on the way to the box's size and held to the room's sound by the sound output delay the player measured or has set, with the player's own state as the clock, so the remote measures nothing of its own. A seek shows the new place within a second and a half, a pause holds the frame, a stop leaves the box clean. The player tells every remote of the movie at its connect and at each change (the file, the delay, the lead). The remote's page says what the movie does on its Status panel, **The movie**: off on the player, no box in the meter shown, the decoder this machine lacks, or the file showing with the delay applied; a machine without ffmpeg shows the theme without the picture. An Android remote does not show the movie.

## [0.11.22] - 2026-11-06

- **The movie: the picture of a video file the player plays, on the player's screen, the Face tab and Anymote.** When the player plays a video file from a NAS, a USB drive or the internal storage (its sound through the player as any file's), the picture is shown where the theme on show gives it a box: a placed element of the theme, `video.pos`, `video.dimension`, `video.scale` (fit, stretch, cover) and `video.zorder` (overlay, background), drawn by the screen's own scaler at the box's size under the face, so the clock and the controls stay over it; a stop leaves the box clean. The picture is held to the sound by the player's own clock: the sound output's delay on the player (about a second and a half on a Raspberry Pi with the image's buffers) is measured from the film's own loudness against the tap's hops and eased in, and the listener's own number on the Display section (**Sound output delay**, 0 to 2000 ms) is kept as set instead; a seek shows the new place within a second and a half, a pause holds the frame. The decoder is evovpeg, the project's own static FFmpeg built down to decoding, fetched on demand on the Appearance tab's Display section (**Fetch the decoder**), held to the release's signature and the archive's signed manifest before anything is unpacked, scaling the picture to the box's size on the way with a second of frames held where memory allows; until it is fetched the image's own ffmpeg serves where the image has one. On a board whose kernel exposes a stateful decoder the board's own block is tried (`h264_v4l2m2m` and its kin), software when it gives no frame. The Face tab and Anymote show the film in the same box: the browser plays the file itself, muted, served by the player with ranges, held to the player's position less the measured delay; MP4 and WebM with H.264, VP8, VP9 or AV1 play in every browser, HEVC where the device has the block, and an MKV or AVI file gets a word, not a hole. Off unless set: **Show the picture of a video file** on the Appearance tab's Display section and the settings page, held off by the Light and Minimal profiles, the file served to no page while off. The reference theme `1280x720_glass_movie` in the catalogue shows the keys: the main area the movie's box with the fanart beneath it for a sound-only track, one spectrum variant per meter beside it. Find a problem has the symptom **The movie's picture does not show** (the switch, the profile, the decoder and which one serves, the box, the display's word, the delay as measured, assumed or set); the Status row says the same; eleven languages.
- **The Tailor classifies the movie's screen keys** (`screen.movie`, `screen.lead`, `screen.delay`) with the others.

## [0.11.21] - 2026-11-05

- **Do not switch themes by edition tag.** A switch under Theme settings, on the settings page and on the Manager's Themes tab, off by default: on, the edition tag rules are kept and not applied, so the theme on show stays whatever plays, for reviewing a theme against test records that carry tags; off, the rules apply again at once. The Status tab's theme row says "the edition tag rules are held" while it is on, and Find a problem notes it under the look. Asked on the forum. In step: the Status row and the Find a problem note; a Troubleshooting entry; the words in all eleven languages; no sheet row; glass-evo re-pinned, the face unchanged.

## [0.11.20] - 2026-11-04

- **Fanart, back covers and logos in their places after a meter switch.** Since 0.11.14 a meter switch kept the pictures still in use, and a folder layer's or the fanart's slot was kept by its file alone: the next meter asking the same picture into another box got the picture fitted and placed for the box before, so the fanart, the back cover and the logos of a theme with several meters landed at the previous meter's places and sizes until the page was refreshed or the file changed. A slot is now kept by its file and its box; the same file asked into another box is decoded for it, nothing of the old box drawn meanwhile, and a picture two meters share in the same box stands through the switch as 0.11.14 meant. The fanart's handover across a change of picture takes only a picture made for the box. Reported on the forum; seen on the player's screen and in the Face tab alike, right on 0.10.38. In step: the Face tab and Anymote carry the same engine; no Find a problem check, no sheet row, no Troubleshooting line, no new words of the plugin's; glass-evo re-pinned, the face unchanged.

## [0.11.19] - 2026-11-04

- **A remote with no window ends on a termination signal while it plays the sound.** SDL's first initialisation takes SIGINT and SIGTERM for itself and turns them into a quit event; a remote started without a window (`--headless`) pumps no events, so once Play here had opened the system's output through SDL the remote did not end on a termination signal and had to be killed. SDL is now told to leave the signals alone when the sound opens it first; a remote with a window answers the quit event through its pump as before. Found by the bit-perfect proof's timed exits; the three remotes of the proof now end within sixty milliseconds. In step: no Find a problem check, no sheet row, no Troubleshooting line, no new words of the plugin's; glass-evo re-pinned, the face unchanged.

## [0.11.18] - 2026-11-04

- **Play here bit-perfect on a Linux remote.** The remote's page names an ALSA device under **Play here** (`hw:0,0`, `hw:CARD=DAC`, as `aplay -L` lists them), and the remote opens it directly at each stream's own rate and width, with no resampling and no conversion in the library, so the bits reach the DAC untouched at a volume of 100 (below 100 the samples are scaled on the remote in the stream's own format). The library is opened at run time, never linked: a machine without it, a device the system's sound server holds, or one that cannot take a stream's shape is said in the Status panel's Play here row ("the system's output through pulseaudio (hw:0,0 cannot be opened: Device or resource busy)") and that stream goes through the system's output as before; a device that fails mid-stream falls back the same way. Empty, the sound goes through the system's output, converted to what it takes, and the row says so ("the system's output through alsa"). The queue now holds the stream's frames as they came, one queue for both outputs, decoded to floats only for the system's output. The field shows on a Linux remote's page alone. In step: the Remotes page and a Troubleshooting row; no Find a problem check, the remote's own row being the check; no sheet row and no new words of the plugin's; glass-evo re-pinned, the face unchanged.

## [0.11.17] - 2026-11-04

- **A language of Glass's own.** The words of the Manager, Anymote and the face's dates follow the player's language setting in Volumio as before, unless a language is chosen: **Language** on the plugin's page under Glass Manager and on the Manager's System tab, one setting, "As the player's" or one of the eleven languages Glass ships, applied at once (the Manager loads again in the new words; the face's dates follow on every display and page). The plugin's own settings page inside Volumio keeps Volumio's language, which is Volumio's to translate. A player's code with a region (`pt_BR`) now finds its language's words rather than English. A remote display has the same choice for its face's dates on its own page, this remote's own or the player's, and its Status panel says the one in force. The Status tab's Player section has a Language row saying which is in force and whose word it is. `GET /api/settings` carries `language`, `languages` and `playerLanguage`; `POST /api/settings` takes `language`. Asked on the forum. In step: the Status row; no Find a problem check and no Troubleshooting line, a setting that can only stand or follow; the new words in all eleven languages; glass-evo re-pinned, the face unchanged.

## [0.11.16] - 2026-11-03

- **Play here on a remote display.** A Glass remote on Linux, Windows or Android plays the player's sound through its own audio output, as a page does: the stream as the player serves it, over its Manager's port, a quarter second behind the room, converted on the remote to what its output takes. The remote's page has the switch and the volume (0 to 100) under **Play here**, applied at once and kept across runs, never through Apply; a remote that carries the Glass interface has the tile beside Mute and its page with the slider, the host's word on the tile. The page's Status panel says what the sound is doing (off, off on the player, reaching the player's sound, waiting for the stream, playing with the stream's shape, the player stands still, plays on the player only for a DSD stream, too many listeners, not reachable, no audio output here), and the remote's journal says the same once per change. The queue keeps the sound server's rules: the sound starts once a quarter second is queued, pauses when it runs dry until the lead is there again, drops back to the lead when the two clocks drift it past half a second, and empties at the stream's end or a gap; the connection is tried again with a backoff, and the player's refusal while its switch is off is said as such. The face's input says whether the host plays the sound here (`Input.play_here.here`: a page in a browser, a remote); the player's own screen never offers the tile. `GET` and `POST /api/play-here` on the remote's page. In step: a Troubleshooting row for a silent remote; the player's Find a problem counts a remote among the listeners as before; no sheet row and no new words of the plugin's, the remote's page being its own.

## [0.11.15] - 2026-11-03

- **The Play here card's headset as a picture.** The card carried Lucide's thin outline of a pair of headphones over its word, meagre at a card's size; it now carries a headset drawn as a shaded picture in its own greys, the band with a highlight along it, the hinges, and two cups with their pads, drawn by the face at whatever size the card asks. The sheet's small tile keeps the outline. In step: glass-evo's page; a least-only cut of Glass, nothing of the plugin's own changes; no Find a problem check, no sheet row, no new words of the plugin's.

## [0.11.14] - 2026-11-03

- **The Play here page laid out for a hand at arm's length.** The device's own volume as a thick slider with a large knob and its number across the left two thirds of the page, and one large card at the right, Stop in the warm colour while the sound plays and Play while it stands, as the Power page's cards are. The Stop of 0.11.13 was a small button in the header, too small for a car dash. The rest stands: the sheet's tile starts the sound as it opens the page; the page leaves by itself eight seconds after the last touch. In step: glass-evo's page and the Anymote page; no Find a problem check, no sheet row, no new words of the plugin's.

## [0.11.13] - 2026-11-03

- **The Play here page fits its panel and leaves by itself.** 0.11.12's page laid a tile and two lines of prose that overflowed a look's sheet, the foot line across the tile's word and the tile behind the bar. The page is now the header with the way out and a Stop button (Play while stopped), and the slider with its number, in the panel's own height whatever shape the look names; a tap on the sheet's tile starts the sound as it opens the page, and the page leaves by itself eight seconds after the last touch, never under a finger, the sound playing on and the tile saying "Playing here" until Stop. Seen on a player's screen the same hour. In step: glass-evo's page and the Anymote page; no Find a problem check, no sheet row, no new words of the plugin's.

## [0.11.12] - 2026-11-03

- **Play here in the face's More sheet.** The glass-evo face carries a **Play here** tile beside Mute, where the device that draws the face can play the player's sound and the player serves it: on Anymote and the Manager's Face tab, never on the player's own screen. The tile opens a page over the theme, in the shape the look names for lists, with a slider for the device's own volume and one tile, Play here, which becomes Stop while the sound plays; the tile on the sheet wears the accent meanwhile. The player's power moves up to the themes row, beside Themes. The page's asks go to the device, never to the player: the face sends a `play-here` command the page keeps to itself, and the page tells the face what it does on a `play-here` line of its own; the plugin's config line says whether the player serves the sound (`playHere`), so the tile comes and goes with the switch. The display's channel and the face's input carry the new fields (`Input.play_here`); a display or a remote before this release reads nothing new. In step: the Anymote page and glass-evo's own page; no Find a problem check, no sheet row, no new words of the plugin's.

## [0.11.11] - 2026-11-03

- **Play here.** An extra, off unless set on the Manager's System tab: a **Play here** button on Anymote and on the Face tab plays what the player plays on the device that shows the page, a quarter to half a second behind the room, the player's own stream as it is (16-bit as 16-bit, 24-bit as 24-bit, at its rate), at full level before the player's volume, with a volume of the page's own. On a phone the sound goes on with the screen locked, the track on the lock screen with a control to stop. A DSD stream is said to play on the player only; the ninth listener at once is told so. The sound travels over the Manager's own port alone (a WebSocket at `/anymote/listen`, proxied to the loopback); nothing else is opened on the player. The server of the wire is outcast-lite 0.1.5, a signed component the plugin ships beside the display's binary (`components/outcast-lite.lock`, verified at packaging with the evo release key), started when the first listener asks and gone half a minute after the last. **Sends up to** caps the sample rate on the player (as it is, 96 kHz, 48 kHz) for a weak link or a television. Asked on the forum. In step: the Status tab's Audio section says whether the sound is served, to how many and in what shape; Find a problem has the symptom "Play here is silent or missing" with its checks; Troubleshooting has the rows; the Anymote, Manager and Tap pages; the words in all eleven languages.
- **The tap's audio ring is on in Glass's own snippet** (`audio 1` in the three sections), the ring Play here serves from; the exact-bytes gate (`scripts/tap_exact.sh`) proves the stream to the DAC unchanged with the ring on, as it has since 0.10.47. One copy of the stream per period into shared memory, two seconds of it.

## [0.11.10] - 2026-11-03

The maintenance release: the whole backlog, in one cut.

- **Eleven languages.** The plugin's settings page and the Manager speak Spanish, Italian, Japanese, Dutch, Polish, Portuguese, Russian and Chinese beside English, German and French; the player's language picks the file, English where there is none. The diagnostics' words are checked in every language the plugin ships.
- **The names of the days and the months on the face in the player's language.** The plugin tells the display the player's language on its channel, and the glass-evo face names the days and the months in it, on the player's screen and on remotes alike: every language Volumio offers (28, from Catalan to Vietnamese), English where the player names none or one not here.
- **Meters ahead of the sound.** A Display setting in the Manager's Appearance tab, 0 to 200 milliseconds, 0 unless set: for a screen whose own path to the eye runs behind the sound, a TV over HDMI among them. The tap publishes each measurement that much before its audio is heard, so the needles and the sound meet at the eye; remote displays follow it, since the hops reach them the same way. The key is `screen.lead` in the display's configuration; the plugin carries it to the tap in the demand file as `ahead_ms`, which evotap 0.1.1 reads (a demand without it reads as before, and a lead of nothing is left off the file). The Status tab's Screen row says the lead in force. In step: the Status row and a Troubleshooting paragraph; no Find a problem check.
- **Picture of the screen.** A button on the Screen tab asks the player's own display for the window's pixels as it shows them, at its next frame, and shows the picture under the button, upright whatever the screen's rotation: for a report, or a look at a screen out of sight. It works on any screen the display draws on, the kiosk's X server or KMS alike, and for the glass-evo face as for a theme; with no display of the player's own on the screen the tab says so. The API is `GET /api/screen/picture`; the display takes the line `grab` on its channel. In step: the Screen page and a Troubleshooting line; no Find a problem check, no sheet row.
- **Rotation with the display plugins, said whole.** Glass turns a screen only where it draws the panel itself (KMS, or an X server of its own); under a kiosk's X server the Touch Display or Display Configuration plugin's turn stands and Glass's own is not applied. The probe suggests the kernel command line's turn where the Pi Screen Setup plugin wrote one (`video=…,rotate=`), after the Touch Display plugin's angle. Find a problem notes the Display Configuration plugin's files left under `/etc/X11/xorg.conf.d` with the plugin off while Glass draws on an X server of its own. The Screen page carries every case.
- **The look panel's likeness keeps the bar's band without drawing the bar when the look lets it leave the idle screen.** With `buttons.idle = leave` the likeness for "When nothing plays" drew the bar while the screen showed none: the likeness and the screen no longer agreed. The idle likeness draws no bar in that case and keeps its band, as the face keeps the room above the bar; the help under the likeness says so. The look panel's regression checks in a real browser run before every tag.
- **Save as a look.** The look panel keeps the look as adjusted under a name of your own, written as a face theme among the player's own looks (a folder with a face.txt under the player's faces), listed with the looks and chosen at once; **Remove this look**, pressed twice, takes a saved look away. A name a shipped look carries is refused. The API: `POST /api/face/looks`, `DELETE /api/face/looks/:name`.
- **Playback paused before the backend restarts.** Every restart Glass asks for (an upgrade from a release or a file, a rollback, a return to stable, the System tab's restart) pauses a playing player first and gives it three seconds to say so, so the backend goes down with the player at rest rather than mid-track and the display sees a pause rather than a vanished player. The restarted backend stands stopped at the same track, as Volumio's own start leaves it.
- **A remote's controls said.** The remote's Status panel has a Controls row: shown or hidden, by the look's word or by this remote's own, on the path a remote draws through; the journal says the same once per change.
- **A glass-evo update in the header.** The Manager's header badge for a newer glass-evo, as for Glass; the glass-evo release's manifest is published as an asset of its own and read before any download, so the System tab says the least Glass a release needs.
- **A meter switch keeps the pictures still in use.** The pictures a theme's meters share stand through a switch (a slot cleared at the switch decoded again off the frame loop and left a frame without it); a picture asked for in another box shows nothing until the one for that box is ready. The timing tests assert their bound on a machine of ours, not on a shared runner.
- **The changer's sled on the other side of the row.** A theme may put the sled (the pickup under the arm's housing) on either side of the discs' centre line with `changer.sled.side`: `left` or `right` of a vertical row, `above` or `below` a horizontal one; left and above, as before, when the theme leaves it out. The Tailor keeps the word with the theme. Asked on the forum for a skin built from the record changer.
- **evotap 0.1.1.** The tap reads the lead from the demand; nothing else of the rings or the snippet changed. Released at foonerd/evotap in step.
- The browsed play and the plus were proven on a player's own queue; the font rasteriser fault Glass works around since 0.7.96 is reported upstream with its reproduction; files a container had left owned by root under `target` are set aside, so a release build in the repository's own folder works again. In step: the Screen page's table, the Remotes page, the Manager page; a Find a problem note for the Display Configuration files; no sheet row.

## [0.11.8] - 2026-11-02

- **The display is not started without a theme to show, so the kiosk keeps the screen.** When the kiosk owned the screen and the theme the configuration named was not installed, its folder gone or without meters, the display was started as music played and painted a dark screen over the kiosk until the music stopped. Now the plugin does not start the display while the theme on show cannot be drawn (no theme set, its folder not under the templates, no meters.txt in it, no meter in that, or a meter chosen that is not in it) and says why, once, in the journal; the Status tab's Display row reads "not showing · no theme to show" with the reason; Find a problem names it under the meters, the screen and other symptoms. The display checks the same for itself and leaves with exit 3 and the line "no theme to show" before it opens a window, at the start and when the theme goes at a meter change; the plugin takes that exit as no fault and starts it again when a theme is there. A remote shows its status screen without a theme as before, and the glass-evo face runs its own pages. Found on a test player. In step: the Find a problem check, the Status row and the Troubleshooting row.

## [0.11.7] - 2026-11-02

- **A theme's transparency is read: what its pictures leave transparent shows what is behind the theme.** The screen picture (`screen.bgr`) was copied without its alpha, so the colour an editor leaves under a transparent area, usually white, showed on the screen, and a translucent pixel showed its colour whole. Now the screen picture and the face land by their own alpha, and a frame that leaves pixels less than opaque is blended over what is behind the theme: the album art blurred when the Display setting "Blurred album art behind the theme" (the remote's "Behind the theme") is on, else the dark colour. A snapshot, or a picture the display writes, is laid over the dark colour. A theme whose pictures are opaque draws as before, pixel for pixel; a background with anti-aliased edge pixels drawn at a fraction of alpha differs by rounding on those pixels alone. The Status row "Behind a smaller theme" reads "Behind the theme". Asked on the forum. In step: the Troubleshooting row and the Themes, Meters-Reference, Skin-Creation-Guide, Manager and Remotes pages; no Find a problem check, no sheet row.

## [0.11.6] - 2026-11-02

- **Close window closes the page's own browser window.** The remote opens its settings page in a Chromium or Chrome of its own where one is installed, in app mode with a profile of the remote's own, and a second "Glass Remote Settings" launch asks the running remote to open it the same way, so the window is the remote's to close: **Close window** in the top bar ends it. `GLASS_BROWSER` names another program to open the page with. Where the page came up the system's way, in the default browser, the page closes itself if its browser allows a page to, and says so if not. 0.11.5's Close window had closed the remote's own display window instead, which was not the ask; that is gone. In step: the Remotes page and the Troubleshooting row; no Find a problem check, no sheet row.

## [0.11.5] - 2026-11-02

- **Close window on the remote's page, and the way out said on the screen.** The settings page's top bar has **Close window** beside Restart and Quit: the remote's window closes and the remote runs on with its page; the button then reads **Open window** and brings the window back. On the remote's own screen the way out is said where the user looks: the status screen, shown with no player, carries "Hold a finger on the screen for two seconds to leave full screen or quit", and a theme on show carries the same along its bottom for the first ten seconds after the remote starts, gone at the first touch. The page's help names the hold beside Escape, F and Q. In step: the Remotes page and the Troubleshooting row; no Find a problem check, no sheet row.

## [0.11.4] - 2026-11-02

- **A remote can be left from its own screen.** For a panel with only its touch screen, no keyboard and no other device at hand: hold a finger still for two seconds anywhere on the picture, and the display shows a page of its own over everything, with Leave full screen, Quit the remote and Cancel; Quit asks once more; a tap beside the page shuts it. It is the remote's own, there whatever the theme shows and whether or not the Glass interface is on, in the theme's font or the display's own where the theme has none. Nothing of it on the player's screen. In step: the Remotes page and the Troubleshooting row; no Find a problem check, no sheet row.

## [0.11.3] - 2026-11-02

- **0.11.2's build did not ship: the Quit's stop of a user service reached for a newer glibc.** The standard library's spawn refers to glibc 2.39's `pidfd_spawnp`, which Volumio's 2.36 lacks, and the ship gate refused the binaries. The stop is started through `posix_spawnp` directly, as the upgrade's own checks are. 0.11.2 is a tag without a release on both repositories; this release carries everything 0.11.2 meant to.
- **A remote restarts after an upgrade however it was started.** A remote started from the desktop entry left at an upgrade's restart and never came back: it took a service's environment variable, which gnome-shell hands to every app it launches, for a user service of its own, and left expecting a start that nothing gave. The display now becomes the new binary in its own process whoever started it, and tells the user service by its control group, not by a variable. The settings page follows the restart: it says the remote is starting again, reloads itself as the new version's page when the remote answers, on the new port where the settings moved it, and says "stopped" only after ninety seconds of silence. A remote at 0.11.1 or earlier started from the desktop entry leaves at this one upgrade: start it from the menu once.
- **Restart and Quit on the remote's page, Reboot and Restart the backend on the Manager's System tab.** Asked on the forum for a panel with no keyboard: the remote's top bar has Restart (the display starts again in its own process) and Quit (the window goes and the remote leaves; a user service is stopped, so nothing starts it again until asked), each pressed twice within six seconds. The Manager's System tab opens with Reboot the player, through the backend's own reboot, and Restart the backend, each behind the Manager's confirmation, the page following the player down and back. In step: the Remotes page, the Manager page and Troubleshooting rows; no Find a problem check, no sheet row.

## [0.11.2] - 2026-11-02

- **A remote restarts after an upgrade however it was started.** A remote started from the desktop entry left at an upgrade's restart and never came back: it took a service's environment variable, which gnome-shell hands to every app it launches, for a user service of its own, and left expecting a start that nothing gave. The display now becomes the new binary in its own process whoever started it, and tells the user service by its control group, not by a variable. The settings page follows the restart: it says the remote is starting again, reloads itself as the new version's page when the remote answers, on the new port where the settings moved it, and says "stopped" only after ninety seconds of silence. A remote at 0.11.1 or earlier started from the desktop entry leaves at this one upgrade: start it from the menu once.
- **Restart and Quit on the remote's page, Reboot and Restart the backend on the Manager's System tab.** Asked on the forum for a panel with no keyboard: the remote's top bar has Restart (the display starts again in its own process) and Quit (the window goes and the remote leaves; a user service is stopped, so nothing starts it again until asked), each pressed twice within six seconds. The Manager's System tab opens with Reboot the player, through the backend's own reboot, and Restart the backend, each behind the Manager's confirmation, the page following the player down and back. In step: the Remotes page, the Manager page and Troubleshooting rows; no Find a problem check, no sheet row.

## [0.11.1] - 2026-11-02

- **A lens over what turns.** A theme may lay a picture of its own, with alpha, over the record and its art (`vinyl.lens.filename`), over the art alone (`albumart.lens.filename`) or over a reel (`reel.<side>.lens.filename`): grooves over the label, a glass glint, a cassette window. It is drawn right after the picture it covers and under everything that follows, the artwork, the needles, the texts, the tonearm and the foreground, so a texture that belongs over the art and under the arm no longer has to live in the foreground. It stands still while the picture turns under it, or turns with it (`<element>.lens.turning = True`); it is stretched to `<element>.lens.dimension`, else to the record's `vinyl.dimension`, the art's box or its own size. A theme without the keys draws as before, step for step. The fit of a theme to another screen scales the lens with the rest. In step: the theme page's Files section lists a lens file as it lists every picture, the Skin Creation Guide's drawing order and the Meters Reference name the keys, and Troubleshooting has the arm-under-a-texture and lens-missing rows; no new Find a problem check, no sheet row.

## [0.11.0] - 2026-11-01

- **0.11.0, the cutover.** The audio tap stands as evotap: the ALSA plugin `type evotap` in `libevotap.so`, the `evometer` and `evoaudio` rings, the `evotap.demand` file, the readers `evotap-cat` and `evotap-dump`, released on their own at github.com/foonerd/evotap as evotap 0.1.0, the first release there, with the contract. The names from before (`glasstap`) are still answered for a release window. Nothing else changed since 0.10.54: this release gathers what the 0.10.47 to 0.10.54 pre-releases proved. In step: nothing on the player changed, no check, no sheet row.

## [0.10.54] - 2026-11-01

- **evotap's release notes speak of the evo framework.** The evotap release carries a footer of its own (`evotap/release-footer.md`), inviting support of the evo framework at evoframework.org rather than of Glass, and the contract's licence paragraph says the same; evotap is 0.1.1 for it, and the guard reads the working tree, so an uncommitted change to the tap counts. Glass's own notes are as they were. In step: nothing on the player changed, no check, no sheet row.

## [0.10.53] - 2026-11-01

- **evotap has a version of its own.** The tap moves at its own pace, not Glass's: its version is in its crates (0.1.0, with 1.0.0 for the first consumer plugin shipped against it), its library answers `evotap_version` and its readers `--version`, and the Glass release notes say which evotap they ship. The evotap release at github.com/foonerd/evotap is cut only when that version has none yet, tagged with evotap's number and its notes naming the Glass release and commit it was built from; the pass refuses a tap changed under a number already released. The exact-pass gate reads a capture beginning with a dash as a pattern, not an option. In step: the contract and the Tap page say so; nothing on the player changed, no check, no sheet row.

## [0.10.52] - 2026-11-01

- **evotap is released on its own.** The audio tap, built and tested here, is published as its own artefact at github.com/foonerd/evotap: every Glass release cuts an evotap release of the same number, one archive per architecture (`evotap-<version>-<arch>.tar.gz`: the library, `evotap-cat`, `evotap-dump`, the contract and the licence), with `SHA256SUMS` signed by the evo release key and a manifest signed inside each archive. The contract, the rings' layouts, the keys, the readers and how a plugin ships the library under its own folder with its own snippet and tag, is the evotap repository's README and travels in every archive (`evotap/README.md` here). A plugin that wants the audio depends on evotap, not on Glass. The release workflow publishes through a token the repository holds (EVOTAP_RELEASE_TOKEN); without it the signed set is kept as a build artifact and the step says so. In step: the Tap page says where another plugin gets evotap; nothing on the player changed, no check, no sheet row.

## [0.10.51] - 2026-11-01

- **Uninstalling Glass gives the screen back to the kiosk.** While glass-evo held the screen, uninstalling Glass left the player's screen black, with no kiosk, through reboots and reinstalls: Volumio stops the plugin, disables it and runs its uninstall script within seconds, the plugin's own way back looks five seconds after the stop, and by then the uninstall script had cleared the data folder, the screen-owner register and the glass-evo component with it, so nothing was switched back on; the X server brought up for the face stayed enabled, and a reinstall found it and drew Glass's own display on it, dark whenever nothing played. Now the uninstall script gives the screen back itself before it clears anything, as root, from the register in reverse order: the face's X server stopped and disabled, the kiosk units enabled and started as they were; the kiosk plugins the take turned off are noted for the next install, and the register, marked, stays in the backups folder. The plugin's start heals a leftover: the face's X server standing while no register names glass-evo is stopped and disabled, the kiosk started, the noted plugins turned on, and the register says so. A player that ran an older uninstall and went dark comes back to the kiosk by itself when this release is installed; the face is then one press away on the Screen tab. In step: the Status tab's Screen owner row says when a leftover was healed; Find a problem names a leftover under the screen and face symptoms and says a heal; the Troubleshooting rows for a black screen after an uninstall; the Screen page says what an uninstall does with the screen. Found on the test player while replaying the rename; present since glass-evo could take the screen.

## [0.10.50] - 2026-11-01

- **The tap is evotap.** The audio tap carries the evo framework's name throughout: the ALSA type `evotap` and the library `libevotap.so` in the player's chain, the measurement ring `evometer.<tag>.<pid>.<n>` under the magic `EVOMETER` beside the audio ring `evoaudio.<tag>`, the demand file `evotap.demand`, the readers `evotap-dump` and `evotap-cat`, the crate `evotap`. Nothing of what the tap does changes: the same bytes pass, the same measurements are made, the same keys are read. A player upgraded while it plays keeps working through the change: an audio process keeps the library it loaded until it reopens its device, so the library answers to `type glasstap` as well, the display and the Manager read rings under `glasstap.` beside `evometer.`, the plugin writes the demand file under both names and the tap reads either, and the uninstall removes both; all of that for a release window, after which the old names go. The byte-for-byte gate plays through the old type name as well as the new. In step: the sheet's Audio rings row shows the new names (and an old one while a process still writes it); the Troubleshooting rows and the Tap, Contracts, Tests, Stations, Performance and Manager-API pages carry the new names. Find a problem needs no check: a ring under either name reads as a ring.

## [0.10.49] - 2026-11-01

- **The tap's rings come back when a logout removes them.** systemd-logind clears a user's shared memory under `/dev/shm` when that user's last login session ends (its `RemoveIPC` default), and with it the rings of a tap running as the `volumio` user, as Soloist and AirPlay do, and the plugin's demand file; MPD runs as its own user and was spared. The tap kept writing into the unlinked file and made no new one until the stream changed shape, so the meters went dark for Soloist or AirPlay after anyone opened and closed a shell as volumio, in every release since the tap. Now each writer looks every half second whether its file is still there and makes it again under the same name: the measurement ring with every slot it held, the audio ring with its header and an empty data region, the head going on; the header counts the heals. A reader tells a file made again by its inode and opens it afresh, so the display's meters pause for a moment and `evotap-cat` ends its segment and begins the next. The plugin writes its demand file again whenever it reads its configuration and finds the file gone. In step: the sheet's Audio rings row says how often a ring was made again; the Troubleshooting page has the row; the Tap page a section. Find a problem needs no check: the row carries the count. Found on the hanger while proving the audio ring with Soloist.

## [0.10.48] - 2026-11-01

- **The release's own check names the audio ring's reader.** 0.10.47's release did not build: the byte-for-byte gate in the release workflow was not told where the cross build puts `evotap-cat` and looked in the host build's place. Both workflows name the built binary beside the library and `tapdump`. Nothing in the plugin, the display or the tap changed; 0.10.47 is what 0.10.48 ships.

## [0.10.47] - 2026-11-01

- **The tap shares the stream itself, when asked.** Beside the measurement ring the tap can write an audio ring: the stream's own bytes, the frames interleaved as ALSA delivers them at native width, in a file under `/dev/shm` (`evoaudio.<tag>.<pid>.<n>`) with a header that says the rate, the channels, the ALSA format, the bytes per frame, the capacity, the writer, the head and the last write. One ring is one stream of one shape: a change of format or rate, or the stream's close, ends it and the next stream makes the next, so a reader whose file is gone has reached a segment's end. The audio thread copies once and moves the head; it never waits, and a reader that falls behind loses what it missed and counts it. Asked for by `audio 1` in the tap's PCM node, with `audio_seconds` (default 2) for how much it holds; off, nothing of it runs, and Glass's own snippet does not ask, so every chain Glass runs today is as it was byte for byte. `evotap-cat`, a new binary beside `tapdump`, streams a live ring to standard output for an encoder, a recorder or a second output, says the shape as each segment begins, puts silence for lost bytes, exits at a segment's end so a supervisor restarts it with its encoder, follows across segments when told, and widens every linear format to S32_LE when an encoder has no name for the stream's own. The byte-for-byte gate (`scripts/tap_exact.sh`) now also plays four formats through a tap with the ring on and proves the capture is the input, contiguous, nothing lost, and that a tap not asked makes no ring. In step: the sheet's Audio rings row lists an audio ring with its format, head and drops beside the measurement rings; the Troubleshooting page says what an `evoaudio` ring on the row means; the wiki's Tap page carries the layout of both rings, the keys and `evotap-cat`. Find a problem needs no check: a Glass user meets none of it unless another plugin asks. For the stream publisher and any plugin that wants the audio (the forum's Icecast, SHOUTcast and recording wishes).

## [0.10.46] - 2026-10-31

- **A track streamed from JRiver keeps its names and its type while it plays.** A media server that puts a query after the file's name in a track's address (JRiver's `F40522.wav?Reader=84`) left a track started by hand with the file's name and the query as its title, no artist, no album and no type, which the state made whole in 0.10.44 did not mend: the title with a query after its extension did not count as a file's name, so the queue was not asked for it; the player's own track type rule takes the tail after the last dot before cutting the query, thirteen characters there, and says nothing, so no wav icon showed; and the queue's item can carry another session number than the stream. Now a title whose part before the query is a file's name counts as one, as does one equal to the address's last part with its query; the queue's item is found by the address as given, as plain text, and failing both by the file's path alone where the path ends in a file's name and the address carries a query (an address that names its track in the query, `stream?id=N`, is never matched by the path); and the type takes the player's rule first and, where that gives nothing, cuts the query first and applies it again, so the stream is a wav and the YouTube address stays YouTube. Tests from the shape a player pushed. In step: the Player row's tally, the assured check and the Troubleshooting row already cover the fill; nothing new to add.

## [0.10.45] - 2026-10-31

- **The look panel's likeness places the theme's frame as the display does, with its Scale, Place and Margin.** Since 0.10.40 the player's screen shows the theme at a share of its size, at a place, off the edges by margins, and since 0.10.41 fitted into the screen inset by the margins; the likeness under How the screen looks kept the rule from before, fitted to the whole screen or at the theme's own size, centred, so once any of those were set it showed the frame at another size or place than the screen (asked on the forum; right in 0.10.38, where none of them existed). The likeness now takes the display's own rule line for line, in the look model the page and its tests share, with the pane's own numbers as its tests: fitted, the frame fills the screen inset by the margins with its shape kept and sits centred in that box; placed, it sits at its share at its place, off the edges it sits against by the margins and never past the other; a set position wins over both. A setting without a share, a place or margins draws as it did. In step: Find a problem says the placement in force under the look and screen symptoms, in the page's language, where the theme is fitted inset by margins, shown at a share or at a place, or at a set position, and says nothing where it fills the screen or stands centred at its own size; the sheet's On the screen row already carried it; the Troubleshooting page has the row.

## [0.10.44] - 2026-10-31

- **A track browsed from a media server keeps its names while it plays.** A track played from a media server on the player's own Browse page showed its file's name as the title, no artist and no album the moment it played, until pause and play: the player knows the names, its queue carries them and the state it pushes between tracks says them, but while the track plays it builds the state from MPD's bare stream address instead. The player's own queue is now the first source the state is made whole from, before MPD and the UPnP renderer: the item that is the state's track gives the names, the cover and the length the state lacks, at no cost and with nothing asked; MPD and the renderer are asked only for what the queue could not give. In step: the Find a problem note and the Troubleshooting row name the queue among the sources; the sheet's Player row counts it (asked on the forum, found on a player).

## [0.10.43] - 2026-10-31

- **A remote's screen and meter reports are taken quietly, and the Face row says when the player stands still.** A remote's display tells the player of its own screen's power and its own meter as the player's display does; the channel logged those lines as "not a command" at warning level, so every remote that connected left a line in Recent problems on the Status tab and a journal note under every symptom of Find a problem. The lines are the remote's own and are taken quietly now. The Status tab's Face row said "no frames from the daemon" whenever nothing played, as if something were wrong; it says "no frames: the player stands still" then, and keeps the daemon's words for music playing without frames. In step: the two Troubleshooting rows; nothing else to diagnose.

## [0.10.42] - 2026-10-31

- **The player's state made whole from the player's own sources.** Volumio's state can arrive without fields the player knows: the track type after an automatic change within a queue, where the backend builds the state from the queue entry and some plugins leave it bare, so a theme's logo of the track's kind vanished mid-album; and a track pushed from a DLNA controller named by its file, with no artist, no album and no cover, since the push reaches Volumio through MPD without the controller's names. Where a playing state lacks such a field, the plugin now asks the player's own sources once, bounded in time: MPD, which plays the track and reports its file, tags and format, for the track type by Volumio's own rule, the names, the length and the format; and the UPnP renderer on the player, found by its own announcement, which holds the names and the cover the controller sent. A field is filled only when the source plays the same track, MPD at the state's position and the renderer at MPD's address, so a track from Spotify or AirPlay never borrows MPD's last song; what the state carries is never overwritten; a state that arrives meanwhile supersedes the ask; nothing is written anywhere. Every Glass surface shows the whole state: the player's screen, the Face tab, Anymote and the remotes. Volumio's own page still lacks the fields, which is the player's or the source plugin's to mend, as answered on the forum. In step: the Status sheet's Player row says how many times and which fields from which source, Find a problem notes it under artwork, the look and something else, and the Troubleshooting page has the row; the remotes take the whole state from the channel and need nothing (asked on the forum).

## [0.10.41] - 2026-10-31

- **A fitted theme fills the screen inset by the margins.** The margins kept a placed theme off the edges and did nothing under Fit. Fitted, the theme now fills the screen inset by the margins on every edge, its shape kept: equal margins centre it, unequal ones shift it, so a theme on a screen of any size is sized and placed in percent without knowing the screen's pixels, on the player's screen and the remotes alike. A placed theme keeps off the edges as before, and no margin set changes nothing. In step: the pages' help and the Status words say it, the Remotes, Manager and Settings pages likewise, and the Troubleshooting page has the row; nothing new to diagnose. The plugin's package names the latest release's note alone as its changelog, where every note since the first cut had piled up. This Glass names glass-evo 0.10.41 as the least it works with, since the display's placement changed (asked on the forum).

## [0.10.40] - 2026-10-31

- **The theme on the player's screen at a share of its size, placed, with a margin.** A theme smaller than the player's screen was fitted up to it or shown pixel for pixel in the centre, with nothing between. The Manager's Appearance tab, under Display, has Scale, the theme at a share of its own size, 10 to 99 percent and never larger, so a theme on a screen bigger than it is can sit smaller still; Position gains the centre, the edges and the corners beside X and Y of your own; and Margin keeps a placed theme off the edges its position puts it against, as a share of the screen's shorter side up to a quarter, one share for every edge or each its own, none when centred. A share below 100 turns Fit off. What fills the rest of the screen is the blurred album art, when on, else the dark colour, as before. The settings page has Scale and Place beside Meter position; the keys are `position.scale`, `position.place` and `position.margin` with `.top`, `.right`, `.bottom` and `.left` in the meter configuration, which the cutter keeps when a theme is cut to another size. A player whose configuration names none of them shows as before (asked on the forum, in step with the remotes). In step: the Status sheet's screen rows gain "On the screen", saying how the theme sits and the margins in force; Find a problem's backdrop check counts a theme at a share as one that leaves the screen bare; the Troubleshooting page has the row; the Settings, Manager and Manager API pages say the keys. This Glass names glass-evo 0.10.40 as the least it works with, since the display's placement changed.

## [0.10.39] - 2026-10-31

- **A theme drawn at a size other than its own is scaled smoothly.** A theme fitted to a larger screen, or shown at a share of itself, was sampled pixel by pixel as blocks, which on a large panel or a TV looked jagged; it is now sampled linearly, as a panel's own scaler does, on the player's screen, the Face tab, Anymote and the remotes alike, under X and on the screen itself. A theme at its own size lands on its own pixels and is as it was. In step: the Troubleshooting row on a jagged theme says so, and the remote's help no longer warns of it; nothing to diagnose. This Glass names glass-evo 0.10.39 as the least it works with, since on a screen glass-evo holds the display is glass-evo's own binary (asked on the forum).

## [0.10.38] - 2026-10-24

- **The source words of the edition tag rules cover their families.** Spotify plays under two ids, the Spotify plugin's and Soloist Connect's, and the word Spotify now answers for both. Radio answers for web radio, the RTL-SDR tuner and every radio plugin, Radio Paradise, Radio Browser, FIP, Radio France, Personal Radio, Calm Radio, Controradio, JP Radio, Mother Earth Radio and Radio 357 among them, where it answered for web radio alone. FM and DAB are words of their own for the tuner, read from the station playing, and win over Radio; Podcast is a word too. A rule by a source's own id still wins over its family word, and a tag in the name over any source; the rules that matched before match as before. The help text and the Settings page say the families (asked on the forum, a follow-up). In step: nothing new to diagnose; the sheet row and the Find a problem note of the rules say which word picked the theme as before.

## [0.10.37] - 2026-10-24

- **The source stands in for the edition tag where the name carries none.** The edition tag rules pick a theme from the last `[tag]` in the album or folder name, which a web radio stream or a YouTube video cannot carry, having no name of the listener's making. Where the name has no tag the source the music plays from now stands in: Radio, YouTube, YouTubeMusic, Spotify, Bandcamp, SoundCloud, Mixcloud, Jellyfin, AirPlay, Local for the files on the player, or any source by the service id the player reports, so `tidal=` and `qobuz=` work without a word of Glass's and a plugin that comes later needs no change. A tag in the name wins over the source; the rules that matched before match as before. The rules' matcher is a module of its own now, with a table test it never had, and the help text on the settings page and the Manager's Themes panel says the words. In step: the sheet's Theme on show row says when a rule picked the theme, which tag and whether from the album name, the folder name or the source; Find a problem notes it under the look and something else; the Settings page has the words, the ids and a vocabulary of tags for naming rips alike (asked on the forum). The remotes follow the player's theme as before and need nothing.

## [0.10.36] - 2026-10-24

- **Names from a source that writes web markup show as words.** A few sources write markup into their names for the player's classic interface to render: a badge in a span before a track's name, an icon or a picture before a list's title, a colour on the chosen option, entities for ampersands and quotes; Glass showed the markup as text in its lists, and a playing title could carry the badge word glued to it. Every name now passes one plain-text pass where it enters the channel, on every surface: tags, icons and pictures go, entities decode by name and by number, spaces tidy, a badge before a name comes off it and gives the item its icon where it would wear a folder's, and a badge word glued to a playing title from such a source comes off before a capitalised word. Names from every other source gain the entity decoding; a plain name is untouched. In step: the Status sheet's facts count the names cleared and the sources that sent them, Find a problem notes it under browsing, the look and something else, and the Troubleshooting page has the row; the remotes take the cleaned names from the channel and need nothing (asked on the forum).

## [0.10.35] - 2026-10-23

- **A placed theme on a remote keeps a margin off the edges.** A theme placed at an edge or in a corner of a remote's screen sat pressed against the frame. The remote's settings page has Margin beside Place: a share of the screen's shorter side, up to a quarter, kept off the edges the place puts the theme against, one share for every edge or, with "Each edge its own", top, right, bottom and left apart; centred, the theme keeps off none, and a margin never pushes it past the opposite edge, a theme with less spare than the margin keeping what spare there is. The Status row "On the screen" says the margins in force. A remote whose file names no margin shows as before (asked on the forum). In step: glass-evo re-pinned, this Glass naming it as the least, since the pane changed; nothing else moves.

## [0.10.34] - 2026-10-23

- **A remote shows the theme at a share of its size, placed, with a backdrop of its own.** A theme smaller than a remote's screen was fitted up to it, which on a large screen draws it jagged, or shown pixel for pixel in the centre with nothing to say about the rest. The remote's settings page has three settings beside Fit: Scale, the theme at a share of its own size, a tenth to 99 percent and never larger, so nothing is drawn jagged; Place, the centre, an edge or a corner; and "Behind a smaller theme", what fills the screen around it: as the player says for its own screen, which is what a remote did before, a dark colour, or the album art blurred, the remote's own word. A share set turns Fit off; a window that is not full screen is made at the size the theme is shown at; a touch lands where it should at any share. The page's Status has an "On the screen" row saying how the theme sits and whose word the backdrop is; the Remotes page and two Troubleshooting rows say the rest. A remote whose file names none of this shows as before (asked on the forum). In step: glass-evo re-pinned, this Glass naming it as the least, since the pane the face draws through changed; the player's own screen and the Manager are untouched.

## [0.10.33] - 2026-10-17

- **A release zip given alone by file is kept for the other of the pair, and the two go in together when it comes.** From 0.10.0 every Glass goes with a glass-evo of its own; an upgrade by file from an older pair needed both zips chosen together, and a zip given alone was refused after the upload, Glass for wanting a newer glass-evo, glass-evo for wanting a later Glass. The System tab's files box now takes the zips in either order: a zip that needs the other is verified and kept on the player, the box says what it waits for, with Discard, and the other zip, whenever it comes, goes in with it, the glass-evo first, held to the Glass that will run. A Glass zip on a player that reaches GitHub fetches the glass-evo it needs, as the online upgrade does; a kept glass-evo goes in with an online upgrade of Glass that it fits, before any is fetched. One zip of each kind is kept at most, the newer replacing the older; a kept zip survives a restart of the backend and is let go when it becomes moot, the version installed or older than the pair works with. The rule is one table in a module of its own, replayed whole by its test, and the paths were replayed on a player with the release zips (asked on the forum). In step: the sheet's Last install row names a kept zip and what it waits for, Find a problem notes it under every symptom with the way on, and the Troubleshooting page has the row; the remotes have no file path and need nothing.

## [0.10.32] - 2026-10-17

- **In step with glass-evo 0.10.32.** Nothing of Glass's own changes; this Glass names glass-evo 0.10.32 as the least it works with, where the gallery's previews keep their own shape instead of being stretched to a square, the names under them in view again.

## [0.10.31] - 2026-10-17

- **Themes from the face.** The More sheet has a third row at the top: the previous theme, the next theme, each applied at once in the Manager's order, and Themes, a gallery over the theme of the installed themes with the Manager's own previews, three a row, the one on show framed in the accent; a theme opened shows its variants the same way, Apply theme sets the theme as the Manager has it and a variant tapped sets the theme to that variant alone, nothing else offered (asked on the forum). The channel carries a `themes` command answered with a `themes` line and a `theme` command; the previews are named at the player's address, which a remote reaches at the Manager's address it knows and a page through the picture relay. The Power page now redraws by itself while its ring fills or its question counts down. No new check; the Troubleshooting page has the gallery's line. glass-evo 0.10.31 draws the row and the gallery; this Glass names it as the least it works with.

## [0.10.30] - 2026-10-17

- **Power from the face.** The More sheet's modes row has a fourth tile, Power, which opens a page over the theme: Power off and Reboot as large tiles, and Standby where the board has it, each through Volumio's own action, the plugins' hooks first, as the player's own menu does. Nothing happens on one touch: the look's `power.ask`, "Power asks" under Buttons in the look panel, is a second screen with a large Power off and a Cancel that cancels by itself after eight seconds, the one a look starts with since a finger held while driving is unlawful on a car dash, or the tile held for two seconds while a ring fills (asked on the forum). The channel carries a `power` command and a `power` line that says whether standby is there; the Contracts and Troubleshooting pages have them. No new check: the page is the face's own and the plugin logs what it was asked. glass-evo 0.10.30 draws the page; this Glass names it as the least it works with.

## [0.10.29] - 2026-10-16

- **glass-evo 0.10.29 is the least this Glass works with.** The backlight's fade is done by the display, which on a screen glass-evo holds is glass-evo's own binary, so a player upgraded to 0.10.28 alone kept a display that set the brightness at once; this Glass names the glass-evo that fades, and the Manager brings it along with the upgrade.

## [0.10.28] - 2026-10-16

- **The backlight fades between the brightness at play and the brightness when idle.** The dim while nothing plays and the return at play took the panel from one level to the other in a jump; they now go over a second, the display stepping the backlight a level a frame from where it stands and reporting the state once it has arrived. A brightness on the channel and on the glass_screen endpoint may carry `fade`, the milliseconds to get there, up to a minute; without it, and from the Screen tab's slider, the brightness is set at once. glass-evo 0.10.28 carries the display's fade in its bundle; this Glass names 0.10.25 as the least it works with still.

## [0.10.27] - 2026-10-16

- **The Brightness slider is the brightness at play, and stays put while the panel is dimmed.** It showed the backlight as it stood at the moment, which while the panel was dimmed was the brightness when idle, so the two sliders seemed to move together. It now keeps the brightness at play, the user's own, reads "Brightness at play" while "Dim while nothing plays" is on, and the backlight as it is at the moment stays in the Status tab's Panel row. A panel whose brightness was never set on the tab has that brightness kept as the brightness at play the first time the panel dims, so it comes back to it. glass-evo 0.10.27 is in step with nothing of its own.

## [0.10.26] - 2026-10-16

- **The panel may dim while nothing plays.** The Screen tab's power row has "Dim while nothing plays", off unless turned on, with "Brightness when idle" beside the brightness at play, where the panel has a backlight (asked on the forum). On, the backlight goes to the idle level at the moment the clock comes after a stop, at once or after the persist period as the look's "When the player stops" says, and back to the brightness at play when playback begins; only the player's own panel, never a remote's. The glass_screen endpoint takes `dim` and `idleBrightness` the same way and answers an `idle` part in the state, so an IR remote, a script or Home Assistant can set them. The Status tab's Panel row says when the panel dims and when it is dimmed, and Find a problem, asked about the screen, the meters or the face, notes a dimmed panel with both levels. Back to the stable release puts the switch off with the screen's other settings. glass-evo 0.10.26 is in step with nothing of its own.

## [0.10.25] - 2026-10-16

- **The bar may leave the idle screen too.** The look panel's Buttons section has "While the player stands still, the bar": stays, as it was, or leaves, when the bar goes by itself six seconds after the last touch while nothing plays, as it does while music plays, and a touch on the picture brings it back (asked on the forum). A look's `buttons.idle` key carries it, stay or leave. The sheet's Buttons row says "away while the player stands still", and Find a problem names the setting where it checks the buttons. glass-evo 0.10.25 reads the key; this Glass names it as the least it works with.

## [0.10.24] - 2026-10-16

- **Find a problem and the Status tab know the pair as it stands.** Find a problem gains a symptom, "Browsing, search or the queue shows nothing or will not play", whose checks are glass-evo and its module, the display's connection, the look's buttons, and what the player offers to browse, counted and named; and three checks in every language: the look that hides the buttons, the cause where touch or browsing is the complaint and worth knowing on the face, the look and the remotes, with the way to the switch; the last install that was refused for the pair, when one zip of the two was given alone, named under every symptom with the way out, both zips in the one box, and an install that failed otherwise with its words; and a player that offers nothing to browse, which is the player's own. The sheet has two rows more: Buttons under glass-evo, shown or hidden by the look as the face composes its keys, the user's settings over what the theme on show brings over the look chosen; and Last install under Housekeeping, the newest upgrade, rollback, glass-evo install or return to the stable release that ended, gone through or failed with its words, kept until the next or a restart of the backend. Both reach a report. The Troubleshooting page has the queue and the browser as they work, the file path's two zips, and a screen with no controls.

## [0.10.23] - 2026-10-16

- **A look may show no buttons.** The look panel's Buttons section has "Show the buttons", on as it was: off takes the bar of controls and its sheet off the screen for a screen no finger reaches (asked on the forum), the clock, the date and the forecast staying, wherever the look is drawn. A remote has a word of its own on its settings page, "Controls on this remote": as the player's look says, shown, or hidden. glass-evo 0.10.23 reads the key; this Glass names it as the least it works with.

## [0.10.22] - 2026-10-15

- **Covers no longer flicker on the Face tab and Anymote.** The queue's covers and the browser's were fetched into the one picture cache, bounded to the newest 48, where the album art and the fanart live: each list's 48 pushed the other's out, and a page, wanting an evicted cover again, fetched it back and evicted another, round and round; the player's screen and the remotes kept what they fetched and lost a cover instead. The rows' covers now have a cache of their own, bounded to the newest 128, on the player and on a page alike. The pages' module is built from the engine, so glass-evo 0.10.22 carries the fix there; this Glass names it as the least it works with.

## [0.10.21] - 2026-10-15

- **In step with glass-evo 0.10.21.** Nothing of Glass's own changes; this Glass names glass-evo 0.10.21 as the least it works with, where every browsed row carries the player's three verbs, clear and play, add and play and add to queue, with the chevron for what opens as before.

## [0.10.20] - 2026-10-15

- **In step with glass-evo 0.10.20.** Nothing of Glass's own changes; this Glass names glass-evo 0.10.20 as the least it works with, where every browsed row carries the player's three verbs: clear and play, add and play, add to queue.

## [0.10.19] - 2026-10-15

- **Tracks out of the queue.** A display or page can take one track out of the queue (`remove` with its place) or empty it (`clear`), as the player's own interface does; glass-evo 0.10.19 swipes a row to its bin and asks once before clearing. This Glass names glass-evo 0.10.19 as the least it works with.

## [0.10.18] - 2026-10-15

- **Add and play, and the queue's covers.** A browsed track or folder can now be added to the queue and played without the queue being replaced: the `play` command with `add` true puts the list, or the item, in after what is there and playing jumps to the tapped place. The engine fetches the queue's covers around the playing track and hands the face the file of each, so the queue's rows can wear them. glass-evo 0.10.18 draws the add-and-play symbol beside the plus and the covers in the queue. This Glass names glass-evo 0.10.18 as the least it works with.

## [0.10.17] - 2026-10-15

- **The file path's two refusals no longer send a user round in a circle.** From 0.10.0 every Glass goes with a glass-evo of its own, so an upgrade by file from an older pair takes both zips chosen together in the box; one alone was refused with "give its zip with the Glass zip" for Glass and "upgrade Glass first" for glass-evo, and a user who followed each in turn got nowhere (asked on the forum). Both refusals, in English, German and French, now say the one thing to do: choose both zips, Glass and glass-evo, and install the files together; the box says the same before anything is tried.

## [0.10.16] - 2026-10-15

- **In step with glass-evo 0.10.16.** Nothing of Glass's own changes; this Glass names glass-evo 0.10.16 as the least it works with, where the favourite tile stands in the library row of the More sheet.

## [0.10.15] - 2026-10-15

- **A browsed item always has a name, and an album's tracks wear its cover.** An item the player lists without a title (a favourite radio station, a folder) is named by its album, its artist or the last part of its location, so no row is empty; a track without a cover of its own, in an album's list, wears the album's. glass-evo 0.10.15 draws the sources as tiles of glass and a row without a title by the line under it. This Glass names glass-evo 0.10.15 as the least it works with.

## [0.10.14] - 2026-10-15

- **In step with glass-evo 0.10.14.** The face is handed the browse answer's types with the rest of what it is written against, so glass-evo can draw the player's library, playlists, radios and a search over the theme; this Glass names glass-evo 0.10.14 as the least it works with.

## [0.10.13] - 2026-10-15

- **Browsing, the road.** A display or page asks the plugin to browse (`browse` with a location, empty for the sources, or `search` with words) and gets the player's answer as one `browse` line of its own: the items with a title, a line under it, a cover's location or a Lucide icon's name, what each is and whether it plays by itself, with a heading between the player's lists and an album's own header where there is one. `play` with a browsed list's place plays that list from there as the player's own interface does, or an item whole; `queue` adds an item or a folder to the queue. The engine holds the answer for the face and fetches the first covers in the background, as it does a changer's discs; the browser pages get the same line back from the Manager's command route and hand it to their module. This Glass names glass-evo 0.10.13 as the least it works with.

## [0.10.12] - 2026-10-15

- **In step with glass-evo 0.10.12.** Nothing of Glass's own changes; this Glass names glass-evo 0.10.12 as the least it works with, where the heart on the More sheet is drawn whole: Lucide's glyphs are rastered over the whole of their grid, so nothing of a glyph that draws out to the grid's edge is cut.

## [0.10.11] - 2026-10-15

- **The playing track's standing among the favourites, down the channel.** The plugin now carries the player's word on the playing track being one of its favourites as a `favourite` line, after every state and to a display or page that connects later, and takes a `favourite` command that adds the track to the favourites or takes it out (a radio goes to the radio favourites). The engine holds the word for the playing track alone, so glass-evo's face can show a heart and press it; the browser pages carry both the same way. This Glass names glass-evo 0.10.11 as the least it works with.

## [0.10.10] - 2026-10-15

- **In step with glass-evo 0.10.10.** Nothing of Glass's own changes; this Glass names glass-evo 0.10.10 as the least it works with, where the queue's way out stands before its title in every shape and points where the shape leaves.

## [0.10.9] - 2026-10-15

- **A finger's drag on the Face tab is the face's.** On a phone the browser took a drag on the Face tab's picture for page scrolling and cancelled the touch, which reached the face as a lift: the queue could not be scrolled there, and the row under the finger could play instead. The Face tab's picture now keeps a finger's touches for the face, as the Anymote page did already. glass-evo 0.10.9 gives the queue's sheet and drawer a close of their own at the header's right. This Glass names glass-evo 0.10.9 as the least it works with.

## [0.10.8] - 2026-10-15

- **In step with glass-evo 0.10.8.** Nothing of Glass's own changes; this Glass names glass-evo 0.10.8 as the least it works with, where the queue's whole-screen shape draws its way back.

## [0.10.7] - 2026-10-15

- **The queue reaches the Glass interface, and the look chooses the shape of its lists.** The player's queue is now part of what the engine hands a face: every track, with the playing track's place, shared between frames and made again when the queue changes; and the plugin plays from a place in the queue when a face asks. The Manager's look panel gains Lists, with the shape the queue and the browser take on the screen: by the screen (a sheet over the theme on a wide screen, the whole screen on a portrait one), always a sheet, a drawer at the right, or the whole screen. glass-evo 0.10.7 brings the queue view itself: a Queue tile on the More sheet, the list with the playing track marked, a tap playing from a row and a drag scrolling, in the shape chosen, on the player's screen, in the Face tab and on the remotes alike. This Glass names glass-evo 0.10.7 as the least it works with.

## [0.10.6] - 2026-10-15

- **The blurred backdrop switch saves from the plugin's settings page.** The switch stood on the Display section but was not among the fields the section's Apply sent, so the plugin read nothing and wrote the colour back; the setting showed off again when the page reopened, and an Apply of any other Display setting turned a backdrop set on the Manager's Screen tab back off. The field is sent now, and a page that does not send it leaves the setting as it stands. Asked on the forum.
- **The Status tab and Find a problem know the panel's power and the backdrop.** The Status tab's screen rows say whether the panel is on or off and by what means, with a backlight's brightness, and whether the album art shows blurred or the dark colour behind a theme that leaves the screen bare. Find a problem names a panel that was switched off, with the means and where to switch it on, or that was asked off where nothing could switch it; and, for a theme that leaves part of the screen bare, whether the blurred art is on or the switch is off and where it is. The means is reported empty until the display has switched the panel once, where it said "dark" before. This Glass names glass-evo 0.10.6 as the least it works with.

## [0.10.5] - 2026-10-15

- **The screen switched off and on, and a backlight's brightness set, while Glass or glass-evo draws on it.** With glass-evo holding the screen there was no Touch Display plugin to switch the panel, and a remote's power button had nothing to call. The Manager's Screen tab now shows the panel's state with Switch off, Switch on and a brightness slider where the panel has a backlight; Volumio's REST endpoint `glass_screen` takes the same for an IR remote, a script or Home Assistant, with `power` on, off or toggle and a `brightness`, and answers the state. The display switches the panel for real wherever it can and says which way: a backlight through its own file, else the connector's power state through the card it draws on or X's screen saver (DPMS), else nothing but black, reported as dark and not as off. While the panel is off the display draws nothing; a touch on the panel wakes it, and the next frame is drawn whole. Off holds through playback until a hand, the endpoint or a touch; the plugin holds what was asked and tells a display that starts anew. A look of glass-evo that goes black after its idle minutes switches the panel off the same way, and its waking switches it on. The player's own screen alone: a remote display, the Face tab and Anymote are never touched. Run on a Raspberry Pi 5 with a backlight panel and on x86 with an X server; an HDMI screen on a Pi and the first Touch Display have not been run here, and the wiki's Screen power page says so and asks for reports. Asked on the forum. This Glass names glass-evo 0.10.5 as the least it works with, and glass-evo 0.10.5 is needed for the face's part.

## [0.10.4] - 2026-10-15

- **Blurred album art behind the theme.** A theme smaller than the screen, or fitted with its shape kept, left the rest of the screen the dark colour, where PeppyMeter's smaller window used to let the kiosk's page show through with its blurred album art. A switch in the plugin's Display settings and on the Manager's Screen tab, off unless you turn it on, fills what the theme does not cover with the album art blurred and dimmed, as Volumio's own page shows it behind its controls. Nothing the theme paints changes: a theme's own screen picture and everything over it stay as they are, so a theme that fills the screen looks the same either way, and without a cover the colour stays. The picture is made once per track at a quarter of the screen's size, so a change of track costs a few milliseconds and a frame nothing. The theme-cutter keeps the setting with the others of the player's own. Asked on the forum. This Glass names glass-evo 0.10.4 as the least it works with.

## [0.10.3] - 2026-10-14

- **The CD changer's laser comes back wherever the read was lost.** Once the disc was up to speed, the pickup read the lead-in only with the sled at the inner stop. A frame in which the player named no playing disc put the read out at once, and with the sled out on the track the laser then stayed out, the disc turning, until the next change of disc brought the sled home. Every meter switch used to hide that by starting the mechanism over; since 0.10.2 the mechanism carries on across a switch, and a laser it had lost stayed lost, which is how it showed. The pickup now finds its place again wherever the sled stands, as a pickup does: the disc up to speed, the laser comes on, the lead-in is read there, and the sled follows the track. At a start nothing changes, the sled standing home then as before. This Glass names glass-evo 0.10.3 as the least it works with.

## [0.10.2] - 2026-10-14

- **The CD changer's mechanism carries on across a meter change.** In random meter mode, or at a change of meter by hand, a theme's next meter started the changer over from the park: the arm travelled out again, the disc spun up again, the sled sought the track again, as a device switched off and on. The mechanism now outlives the meter. At the next meter's first frame its parts are placed in that meter's pixels and go on with what they were doing: the arm over the disc it was over, that disc turning from its own angle with the laser on, the sled at its share of its travel, a travel or a seek under way going on at its own pace. A meter with the changer at another place, the bar upright or the sled's travel another, places the parts anew by the same rules; a meter with a bar of more or fewer slots shows another window of the queue, so the arm stays over its disc in that disc's new slot and the row stands at rest, no disc leaving. A meter without a changer leaves the mechanism as it is, for the next meter that has one. The record and the reels kept turning across a meter switch since 0.10.0; the changer now does the same, on the player's screen and in the Face tab alike. This Glass names glass-evo 0.10.2 as the least it works with.

## [0.10.1] - 2026-10-14

- **Find a problem names the system faults and their cures.** Where the player cannot draw on its screen without the kiosk, the diagnosis gave the loader's words and prescribed a fresh Volumio image. It now tells three faults apart and names each cure: a Raspberry Pi 5 whose GPU driver is not loaded (the screen is the panel's own card and the kernel offers no render node; the `dtoverlay=vc4-kms-v3d-pi5,cma-512` line above the panel's in `/boot/userconfig.txt`), a display user without the render group (as a plugin install that failed halfway leaves it; the next install that completes puts it back), and Mesa out of step (`mesa-libgallium` behind the rest, so `libEGL_mesa` will not load; the package upgrade, as the wiki's Troubleshooting page has it). For that the display's probe says whether the kernel offers a render node and why the card would not open, and `mesa-libgallium` is counted among Mesa's parts on the status sheet and in the report, where the five others alone agreed with each other while it was the one left behind. No cure is a fresh image, and the Screen tab's help says so too. This Glass names glass-evo 0.10.1 as the least it works with.

## [0.10.0] - 2026-10-13

- **The CD changer.** A theme kind of its own, beside the turntable and the reels: the queue's discs stand in a row of slots with their covers on them, and the mechanism moves as the device does. A start is a load: the arm sets out from its park, the sled carries the disc up and shows its reading picture while the table of contents is read, and the disc spins up to the scaled CD speed; at a track change the old disc spins down under the staying arm, dissolves in its slot, and the row slides the next one under the head; a pause brings everything to rest while the display persists, and a stopped player's arm parks. Each disc keeps its own angle through a shift, and an arm on its way turns nothing it passes over. The theme's light casts each moving part's shadow from its own alpha. The engine places the theme's pictures and moves them; nothing is drawn in the engine. The keys are `changer.slots`, `changer.pos`, `changer.pitch`, `changer.orientation`, `changer.disc.filename`, `changer.disc.size`, `changer.label.mask`, `changer.rail.filename`, `changer.rail.pos`, `changer.head.filename`, `changer.head.park`, `changer.sled.filename`, `changer.sled.start`, `changer.sled.end`, `changer.shadow`, `changer.rotation.speed`, `changer.spin.up`, `changer.spin.down`, `changer.seek.duration`, `changer.toc.duration`, `changer.travel.duration`, `changer.shift.duration` and `changer.fade.duration`; the player's own rotation speed for the changer is a setting of its own (`changer.speed`), separate from the vinyl's.
- **The record and the reels keep turning across a meter switch.** With `random.change.title` on, every new track is a meter switch, and the switch built the motion anew: the record jumped to the sprite's mark and the reels to their start at every track end. The turn now carries from the meter leaving to the meter arriving.
- **Glass and glass-evo carry one version from 0.10.0.** This Glass names glass-evo 0.10.0 as the least it works with, and glass-evo 0.10.0 names this Glass.

## [0.9.44] - 2026-10-12

- **An About tab in the Manager.** The Glass phoenix, the projects and their credits (Glass, glass-evo and the evo framework, each with its address and a QR code to scan from a phone), the theme contributors credited through Glass Templates, and the ways to support the work. The phoenix is licensed artwork and may be used only in reference to Glass, glass-evo or the evo framework, and for nothing else; the tab says so. This Glass names glass-evo 0.2.44 as the least it works with.

## [0.9.43] - 2026-10-12

- **The pair goes back together.** 0.9.42 held Glass and glass-evo to each other, and the way back then stuck: a Glass going back refused while the glass-evo here needed the newer Glass, and glass-evo's own way back refused while the running Glass named the newer least. A Glass going back now takes glass-evo back with it to the one kept before, held to the pair about to run and not to the one running; only a kept glass-evo that fits no Glass that old is refused, and nothing changes then. This Glass names glass-evo 0.2.43 as its least, and 0.2.43 names this Glass.

## [0.9.42] - 2026-10-12

- **The engine's configuration lives out of the folder an install replaces.** The display's `meter.txt` and `spectrum.txt`, the theme on show, the meter selection and the values the Settings page writes, lived in the plugin's own folder, which Volumio's plugin manager replaces whole at every install: the selection came back as random after one, and until 0.9.41 the theme as the template's. They now live under `/data/INTERNAL/glass/config`, where an install, an update or an uninstall leaves them alone, and the display is told where they are. A release's files live where that release reads them, and only that release's own start makes or moves them: at its start the plugin takes a live file an older release or a tool left in its folder over the data folder's, else keeps the data folder's, else copies the template. An update through the Manager carries everything across; the way back to an older release, the Manager's or the installer's, puts the files where that release reads them; an uninstall removes them with the themes, as Volumio removes the plugin's settings file at the same moment. An update from 0.9.41 through Volumio's own plugin page starts from the templates this once, the Manager's automatic backup holding what stood before, and keeps the files from then on. The clock font and the icon set are found from the plugin's home, wherever the configuration is.
- **Glass and glass-evo are held to each other.** This Glass names glass-evo 0.2.42 as the least it works with, and glass-evo 0.2.42 names this Glass as the least it needs: a Glass update brings the component up first, and neither half runs with an older other, since a glass-evo before 0.2.42 would look for the clock font and the icon set beside the moved configuration.

## [0.9.41] - 2026-10-12

- **The chosen theme comes back at once after a plugin update.** Volumio's plugin manager replaces the plugin's folder on an update, through the Manager's Update button as through its own page, and the engine's configuration in that folder came back from the template, naming the template's own 800x480 folder: the display and the Manager stood on it until the player's next state push put the chosen theme back, and a player standing still stayed on it. At its start the plugin now puts the chosen theme back the moment the configuration names another folder, the same way a theme tag changes the folder, the choice itself untouched. A test holds the rule.

## [0.9.40] - 2026-10-12

- **Two trace lines are gone from the player's journal.** Since 0.9.27 the display and the remotes printed two lines of their own at every persist event the plugin pushes, `TRACE decode persist` and `TRACE arm persist`, left from the work on the persist countdown, and the plugin carried them into the player's journal at every pause and at every countdown's end. Both are gone, and the release check now refuses a print that names itself a trace, so none ships again.

## [0.9.39] - 2026-10-11

- **The Face tab's fanart keeps its place when the meter changes.** Since 0.8.71 the Face tab follows the player's own display to the meter it moves to, and it did so by building the meter's pipeline afresh, the artist's slideshow with it: the set was asked of the player again and the pictures started over at every change of meter, at every title in random mode. The player's screen had kept the slideshow across its meters since 0.8.26; the tab now changes its meter the same way, on the pipeline it has, so the picture on show stays and the set is asked no more than before. A test holds the page to it. Asked on the forum.

## [0.9.38] - 2026-10-11

- **The first install is checked with the player's own tools.** `get-glass.sh` holds every zip it installs, downloaded or given, to the signature inside it, as the Manager's paths have since 0.9.23, using nothing but what every Volumio player has: miniunzip unpacks the zip, openssl checks `MANIFEST.sig` against the project's public key the script carries, sha256sum holds every file to `MANIFEST`, and a file the manifest does not name is refused. A zip that is not the release as published is refused and nothing is installed. The script takes a zip brought by hand, `--zip glass-<version>.zip`, for a player that cannot reach GitHub while another machine can, and `--check` verifies a zip and installs nothing. A release before 0.9.23, asked for by its version, goes in with a warning. Asked on the forum.
- **No python anywhere in Glass, and Node only where the player gives no other way.** The install script's way back to the stable release read the release zip with python3 (0.9.37 had replaced that with a zip reader of its own in Node); the zip is now unpacked and verified by the player's tools, the registry and the versions are read by sh, and the player's Node runs in two places only, each one short-lived process with one job and a time limit: the settings plan of the way back, made by the stable release's own code, and the hand-over to the plugin manager over its socket. The release check refuses a python run in the source; the repository's own checks and the PeppyMeter-era test script that used it are Node or gone.

## [0.9.37] - 2026-10-11

- **The first install is checked.** `get-glass.sh` holds every zip it installs to the signature inside it, as the Manager's paths have since 0.9.23: `MANIFEST`, each file's digest, and `MANIFEST.sig`, checked with the project's public key the script carries, and every file against the manifest, with no network; a zip that is not the release as published is refused and nothing is installed. It also takes a zip brought by hand, `--zip glass-<version>.zip`, for a player that cannot reach GitHub while another machine can, the route a forum user had built for himself by editing the script. A release before 0.9.23, asked for by its version, goes in with a warning.
- **No python anywhere in Glass.** The install script's way back to the stable release read the release zip with python3; the zip is now read by the player's own Node, and the release check refuses python in the source. The repository's own checks and the PeppyMeter-era test script that used it are Node or gone.

## [0.9.36] - 2026-10-11

- **A test that could fail by chance.** The remote's port test bound a free port, let it go and expected a refused connect; once in a while the kernel picked that same port as the connect's source, the connect landed on itself and answered "open". The test takes a port below the range source ports come from.

## [0.9.35] - 2026-10-11

- **The Face tab and Anymote come up by themselves.** The page keeps every file it brings in the browser's own store, by checksum, and a store that did not answer, refused or was full could hold the page at loading, with nothing to do but reload. The store is now passed over after a moment and the file fetched from the player instead, a full store is emptied so it serves again, and a start that failed for any reason, a file the player could not give, a broken stream, is tried again every five seconds while the tab is shown, with the line saying what failed until the page comes up.

## [0.9.34] - 2026-10-10

- **An uploaded font in the browser views again.** From 0.9.28 the Face tab and Anymote drew a style set to an uploaded font in the fallback font, so a title in a script the fallback lacks came out empty, while the player's screen and the remotes drew it. The 0.9.28 fix took the platform's word for a whole path, and in the browser's module the platform calls no slash-led path whole. A path that begins with a slash is whole on every target again, beside the platform's word for a drive's path on Windows. Asked on the forum.

## [0.9.33] - 2026-10-10

- **The album art fetch says why it gave up.** A picture that could not be fetched, read or kept left no line, so a report could narrow the search without naming the fault. Now a cache folder that cannot be made or written is said once, as a warning, and a fetch that fails is said at the verbose level with the address and the reason, under the `artwork` target.

## [0.9.32] - 2026-10-10

- **Album art on Android.** A remote keeps the album art it fetches under the system's temp folder; on Android that folder is the shell's and closed to an app, so every picture was dropped before it was saved and none ever showed. The app now keeps them under its own cache. Asked on the forum.
- **A theme from a folder on an Android device.** Chosen, such a theme showed a grey screen: Android lets an app read what other apps put under Download only with access to the device's files, which the app never asked for; the folder was listed, since listing is allowed while reading is not, and the theme's text came back empty. The app now asks for the access ("All files access" from Android 11, the read permission before) the first time a theme from the device cannot be read, the display logs why a theme's text could not be read, the page's list says which theme cannot be read, and the theme is taken up as soon as the access is there. Asked on the forum.

## [0.9.31] - 2026-10-09

- **The shelf answers a remote.** A remote asks the player's shelf for `glass` or `glass-evo`, its archive's stem, while the shelf named its archives `Glass`, so the list a remote read was empty and the remote went to GitHub as before; found with a remote against a player's own shelf. The shelf now answers by the stem as well as by the name.

## [0.9.30] - 2026-10-09

- **The player's shelf for remotes.** Under "Install from a file" on the System tab the player keeps a release archive for each kind of remote, `glass-<version>-<arch>.tar.gz`, the `windows-x64` zip, glass-evo's for the bundle, and offers them on the network in the shape GitHub's releases have: a remote looks at its player first and at GitHub second, takes the newer of the two, and so a remote that cannot reach GitHub upgrades from its player. An archive put on the shelf is held to the signature it carries inside and named by what it says it is; the shelf holds one per product and platform, a newer one replacing the older, under a ceiling in megabytes (128 unless set, 16 to 2048) with the usage shown; a player's zip, an Android package or an unsigned archive is refused. Behind the same switch: off, nothing is served. `GET /api/shelf`, `POST /api/shelf` (the archive as the body), `DELETE /api/shelf/:name`, `POST /api/shelf/ceiling`, and for remotes `GET /api/shelf/releases?product=` and `GET /api/shelf/files/:name`.
- **A remote's upgrade from the player's shelf.** "Look for a later release" asks the player's Manager for this machine's archive before GitHub; an archive from the shelf is held to the signature inside it before its binary is tried, as one brought by hand is, and the panel says the release offered is from the player's shelf. The bundle has the same.

## [0.9.29] - 2026-10-09

- **No fanart.tv key ships with Glass.** The "Project key" choice is gone: the artist fanart slideshow uses the listener's own fanart.tv key, free to register, and nothing else. A developer may place a key in `dev/fanart.key` under the player's Glass folder, outside every package, which is then used in its place and said so on the Artwork tab; the release check refuses a key-like literal in the plugin's source.

## [0.9.28] - 2026-10-09

- **An uploaded font on a Windows remote.** A font uploaded to the player, chosen for a style, drew in the fallback font on a Windows remote while the player and a Linux remote drew it: the remote keeps its copy under a drive path, which begins with no slash, and the resolver took only a slash-led path for a whole one. A path is now absolute as the platform says. Asked on the forum.

## [0.9.27] - 2026-10-08

- **A remote waits for the persist period before its face.** With "When the player stops: After the persist period", a remote showed the clock the moment the player paused or stopped, while the player's own screen waited: the countdown the plugin pushes over the channel was kept by the remote but never read, since the display looked for the player's persist file first, which a remote does not have. The line pushed over the channel is now read first, on every display; the file where there is no line.

## [0.9.26] - 2026-10-08

The second trial pair, for the online upgrade: nothing new in Glass beyond the version. glass-evo 0.2.26, numbered with it, carries an icon on Windows.

## [0.9.25] - 2026-10-08

- **The glass-evo zip given with a Glass zip that is what runs already now goes in.** Before, the Glass zip was refused as the version installed and the glass-evo zip given with it was dropped. Now Glass is left as it is, the glass-evo zip is installed, and the job says so without a restart.

## [0.9.24] - 2026-10-08

- **Install from a file on a remote.** The remote's Version panel has "Install from a file", off until turned on, for a remote that cannot reach GitHub: this machine's archive from the release, downloaded elsewhere, is held to the signature it carries inside with no network, its binary tried and put in place as an upgrade from GitHub is, the one before kept beside it, and the remote starts again as the new version. An archive of the other kind, Glass's on a bundle remote or glass-evo's on a Glass one, replaces the remote with that kind once the page has asked. `POST /api/upgrade/upload` takes the archive as the body, `?switch=1` says the other kind is wanted. The bundle has the same.
- **A glass-evo zip given with the Glass zip now goes in**, before the Glass does, whatever glass-evo is installed; before, it went in only when the new Glass needed a newer glass-evo than the one here, and was dropped otherwise.

## [0.9.23] - 2026-10-08

- **The signature travels inside the archive.** Every archive of a release, the plugin zip, the remotes' archives and the Windows zip, now carries `MANIFEST`, every file's digest, and `MANIFEST.sig`, the manifest's signature made with the project's key. A file brought by hand is verified with no network at all: the Manager checks the manifest's signature with the public key it carries, then every file in the zip against the manifest, both ways, and only then installs; an archive published before signing is looked up on GitHub as before, and refused where that is out of reach. A user behind a firewall downloads the same two files as anyone, `glass-<version>.zip` and `glass-evo-<version>.zip`, and nothing beside them. The sums beside the assets stay for the online path and for a check by hand.

## [0.9.22] - 2026-10-08

The release of 0.9.21's signing, whose workflow file GitHub rejected before any build (a secret read in a step's condition): the signing step now reads the secret in its shell and publishes unsigned when there is none. Nothing else is new. Every release from here carries `SHA256SUMS` and `SHA256SUMS.sig`.

## [0.9.21] - 2026-10-08

- **Signed releases.** Every release carries `SHA256SUMS`, every asset's digest, and `SHA256SUMS.sig`, that file's Ed25519 signature made in the release workflow with the project's key, checked there against the public key the products carry before anything is published. The Manager holds a release to its signature before installing it, from GitHub or from a file: the signature over the sums, then the zip's digest against the signed line for it; a release that fails either is refused and nothing is installed. A remote display holds its own upgrade to the same signature. A release published before signing carries no signature and installs as it always did, on the digest GitHub states, so the way back to an older release keeps working. The public key is `keys/release-signing.pub`; `scripts/sign-release.sh` makes the sums and the signature.

## [0.9.20] - 2026-10-08

- **A job that failed says so in red**, on the Themes tab, under Glass releases and under glass-evo alike, where the reason stood in grey. A Glass zip chosen as the glass-evo zip, or the other way round, is named as such instead of "no package.json" or "no manifest".

## [0.9.19] - 2026-10-08

- **The Manager's own file buttons.** Install from a file chooses its zips through the Manager's buttons, the name and size chosen shown beside each, and the look panel's picture upload is a button of the same kind: the browser's own file control is no longer shown anywhere on the page.

## [0.9.18] - 2026-10-08

- **Install from a file.** An extra for a player that cannot reach GitHub's files, or reaches them too slowly, while another machine in the house can: the release zips downloaded there, `glass-<version>.zip` and `glass-evo-<version>.zip`, are installed from the System tab. It is off on every player until **Install from a file** is turned on; off, the player refuses such uploads rather than hiding the control. Before anything is touched, each file is looked up by the version it says it is and held to that release's digest, a few kilobytes from GitHub's API: a file that is not the release as published, or whose release cannot be looked up, is refused and nothing is installed. A Glass zip then goes in as the online upgrade does, the settings backed up, the installed plugin kept for going back, the backend restarted; a Glass that needs a newer glass-evo takes the glass-evo zip given with it and is refused without one, by the least version it needs; a glass-evo zip is held to the Glass installed as any release is. Any version but the one installed can be given, an older one included. `POST /api/update/upload` and `POST /api/evo/upload` take the zip as the body; `POST /api/update/upload-switch` sets the switch; `GET /api/update` says whether it is on. The switch stays through "Back to the stable release", as a key brought by hand does.

## [0.9.17] - 2026-10-08

- **A phone's photo stands upright on the screen.** A picture whose metadata carries an orientation tag, as a phone's portrait photo does, was drawn as stored, on its side, while the Manager's preview showed it upright: the screens now decode every picture with the tag applied, the backdrop, the picture when nothing plays, album art, animated pictures, the tailor's resampling and theme pictures alike, and a picture's size is read as shown, so the frame rule for a `*-ext.*` picture takes a portrait photo as portrait. Asked on the forum.

## [0.9.16] - 2026-10-08

- **The files list fits a theme of fifty meters.** On the Themes tab's details and on a remote's Assets panel, the files that are there are listed only with **Show every file** on, a switch the browser remembers and off by default; what is missing, failed, optional or elsewhere always shows, with a line counting the files not listed, so a whole theme is one line and a broken one shows its holes without a scroll. A remote's report carries what is not fine; the downloaded one carries every file.
- **Each row names the meters that name the file**, three by name and the rest counted, in the details, the status sheet, the remote's Assets panel and `GET /api/themes/<folder>/named` and `/api/support` (`sections`), so a maker finds the line in a theme of many meters.

## [0.9.15] - 2026-10-08

The public release of what the pre-releases 0.9.6 to 0.9.14 brought, tried on a player and on remotes of both flavours. Nothing is new in it beyond the version. Glass-evo 0.2.15 is its companion, built on it.

- **Diagnostics on the Status tab** (0.9.6 to 0.9.8): the status sheet with glass-evo's own section, the remotes connected and the files the theme on show names; **Find a problem** over twelve symptoms, each finding a cause or a note with where to go; **Make a report**, copied for the forum, opened as a GitHub issue or downloaded.
- **Test releases on remotes** (0.9.9): a remote's page offers pre-releases with a switch, as the player's System tab does.
- **The Connection panel** (0.9.10, 0.9.13): each path to the player tried from the remote's side, the frames path judged from both ends by a probe the player sends on request, the firewall rules for the remote in the terms a firewall takes, and stickers on every row.
- **Assets and Prerequisites** (0.9.11): every file the theme names, brought, failed, missing or elsewhere; a file that cannot be brought no longer stops the sync; what the machine has for the display to run.
- **The likeness is the screen** (0.9.11, 0.9.12): the look panel draws the theme's frame placed as the display places it, with green hairlines at the frame's and the safe margins' edges behind a switch that is on by default.
- **A report from a remote** (0.9.13): the remote's page makes a report of its own side and the player's, for the forum, an issue or a file.
- **The files a theme names, on the player** (0.9.14): a red count on the theme card, the full list under its details, missing in red and optional where the display does without; the same stickers on the remote.

## [0.9.14] - 2026-10-08

- **The files a theme names, on the player.** The Manager reads every file a theme's text calls for, the pictures of every kind and every `<field>.font`, and looks for each where the display looks. A theme card on the Themes tab carries a red count of the files the theme names and does not have; its **Details** list every file with a sticker, found, **missing** in red (the theme names it and it is not there, so the display draws without it), **optional** in grey (not there, and the display has a fallback it documents: a field's own font falls back to its style's font, a knob's picture to the arc), or elsewhere (a path outside the theme that is there), the missing first. The status sheet's Themes section carries the same for the theme on show, in place of the fonts alone, and Find a problem names the missing files as a cause under "No meters", "The picture is turned, cropped or in the wrong place", "A remote display, the Face or Anymote" and "Something else", the optional ones as a note. A record's, a reel's or the tonearm's list of pictures names the track's own pictures first and the theme's file last, and only the last is looked for. `GET /api/themes/<folder>/named` answers the list.
- **The same on a remote.** The remote's Assets rows carry stickers, green brought, orange failed, red missing, grey optional and elsewhere, the missing first; a file the display does without is optional rather than missing, counted apart; and the theme row's own sticker is red with a file missing, orange with one failed, green with the theme whole. `GET /api/support` carries the optional count.
- The Connection panel's frames row said "receivedd" where it said how many frames arrive a second.

## [0.9.13] - 2026-10-08

- **A remote makes a report, as the player does.** The remote's page has a **Report** panel: say in a line what you did and what you saw, and **Make a report** builds it from everything the remote knows, its Status, Connection with the firewall rules, Assets, Prerequisites and Version panels as text, the player's side as far as the remote can read it from the player's Manager (Glass and glass-evo versions, who owns the screen, the theme on show, remote displays served and on which ports, the player's state and its recent problems), and the remote's own last log lines, which the display now keeps in memory for this. **Copy for the forum** cuts a report longer than a post takes with a word on the file; **Open a GitHub issue** goes to the repository of what the remote is, Glass for the standalone and glass-evo for the bundle; **Download the report** saves the whole as a file with the player's sheet under it as its Manager answered it. Addresses and host names stay hidden unless **Reveal addresses** is pressed. The report's forms are the one script the Manager's page uses, served by the remote itself. `GET /api/support` on the remote's port answers the bundle as JSON.
- **Stickers on the Connection panel.** Each path carries a sticker, green for a part that works, orange for a part that fails, grey for one not tested or only informative, and the panel's own sticker says connected, problem, or no connection in red when nothing answers. The report's text carries the same words in brackets.

## [0.9.12] - 2026-10-08

- **The likeness's safe margins lie over everything, and have a switch.** The green hairlines at the screen's edge and the theme's frame's edge were drawn with the boxes, so a piece of the face that ran over the frame's edge covered them. They are drawn last now, over everything the likeness draws, and a **Safe margins** switch under the likeness hides them, on unless turned off, the choice kept by the browser.
- **The remote's Assets and Prerequisites panels, carried by 0.9.11 and named here.** 0.9.11's release commit also brought the remote's **Assets** panel (what the theme on show names, each brought as the player offered it, failed with the reason, missing on the player, or a path on the player) and **Prerequisites** panel (the program and how it was started, what draws the frames and whether in software, the screens, the fonts brought, the folders), and a sync that no longer stops at the first file it cannot bring: the display shows with what came and the panel says what is missing. The theme's own text stays the one file without which nothing is shown. The bundle built with glass-evo carries them from the glass-evo release built on this Glass.

## [0.9.11] - 2026-10-08

- **The look panel's likeness is the screen, with the theme's frame on it as the display places it.** The likeness had a fixed 16:9 frame since the panel was made, while every view, the player's screen, the Face tab, Anymote and the remotes, lays the face out on the theme's own frame. With a 16:9 theme the two agreed; with a 16:10 theme the face's pieces spilled past the frame on every view and the likeness alone showed them fitting. The likeness is now the player's screen (its size from the X server where the display draws on X, else the connected panel's size turned by the rotation) with the theme's frame placed on it exactly as the display places it: fitted with its shape kept, or pixel for pixel, centred or at the set position, and cropped where it runs past the screen. The screen's edge and the frame's edge are green hairlines: what lies between is what the screen shows. A theme's frame is its folder's size where the theme carries no `-ext.` picture to measure the screen size from, as before; activating a theme repaints the likeness at its frame. The face settings route carries `screen` and `placement` for it.

## [0.9.10] - 2026-10-08

- **A remote says what is blocked, with no ambiguity.** A remote's page has a **Connection** panel: each path to the player tried from the remote's side (the Manager, the channel and the player's own web over TCP, each open, refused, timed out or unreachable with the words), and the frames path over UDP judged from both ends: Check now asks the player, over the channel, to send three probe datagrams to the remote's frames port, and the verdict says arrived (open) or blocked (the player sent, nothing came), naming the side and the fix. A player older than this release is told apart from a block. The remote now hears frames on one fixed port, 5585 unless its configuration says another (`frames_port`; 0 for one the system chooses, as before), so a firewall rule can name it; the panel prints the rule table for this remote: the program's path, direction, protocol and port for each path. The player's channel answers a remote's probe request (`probe` → `probed`), and the Manager keeps each remote's frames port.

## [0.9.9] - 2026-10-08

- **A remote takes test releases too.** A remote's Version panel offered the latest release only, where the player's System tab has had "Offer test releases" since 0.8.5. The remote's settings page now has the same switch under its Version panel, worded as the player's and off unless said: with it on, the remote is offered the newest of the repository's last ten releases, a test release among them and said so beside its version, as soon as it is published; off, the latest release as before. The switch is applied with the other settings and kept in the remote's configuration. The upgrade's checks stay as they were: the archive against the release's checksum, the new display tried, the one before kept. The bundle built with glass-evo carries the switch from the glass-evo release built on this Glass.

## [0.9.8] - 2026-10-08

- **Make a report, whole.** The report carried the sheet as it was before glass-evo and could only be copied. Now it carries the sheet as it stands, the glass-evo section with it, the addresses and the forecast's place hidden unless revealed; its window line says the log level Glass wrote at in those minutes and the level it goes back to; **Download the report** saves the whole as a text file named by the player and the minute, beside Copy for the forum and the GitHub issue; a report longer than a forum post takes is cut at a line with a word that the file has the whole. The report's forms live in one script the page and the tests share.

## [0.9.7] - 2026-10-08

- **Find a problem knows glass-evo.** The guided diagnosis had no symptom for the face, the look panel or the forecast, and no check on the component. Three symptoms more: the clock, the date, the forecast or the picture wrong or missing on the screen; the look panel's likeness and the screen disagreeing; the forecast missing, stale or for the wrong place. Thirteen checks, each pure with a test, over the status sheet's glass-evo section: the component not installed, older than this Glass works with, or without a binary for the player; the kiosk owning the screen; the display started before the component's install, or running Glass's own binary where glass-evo owns the screen; a component without a browser module, the views at the theme alone, or this page holding an older module than the one installed; a look named but not installed; the theme on show bringing a look of its own; a picture named but missing; files under skies that are no sky's name; a theme's own font file that is not there; no place set; no reading, a reading older than three hours, or a request that failed; the clock waiting for the persist period, and that period at 0 s; the skies moving on a small board. The place is never in a finding. The Troubleshooting page has the checks in words; the status sheet's "When the player stops" row says the persist period's length.

## [0.9.6] - 2026-10-08

- **The status sheet brought up to glass-evo.** Everything the product gained since 0.8.60 was absent from the sheet. A **glass-evo** section after Screen now says: the component's version with the least this Glass works with, whether it is outdated, what Glass it needs and the version kept for going back; who owns the screen and how glass-evo holds it (the screen itself or an X server of its own); which binary the display runs, since when, and when the component was installed, with a word when the display started before the install and runs the old one; what the Face tab and Anymote show and whose module they bring, with the pages open; the look chosen and where it comes from (your own, shipped, or built in, and named but not installed), how many skies it brings, and whether the theme on show brings a look and skies of its own; the picture when nothing plays, found or missing; When the player stops; the face size; the forecast's place (hidden with the addresses until revealed, as a place is personal), unit, span, the reading's age and the last request's error. Network and remotes gains the remotes connected, each with what it is, its version and whether a later release is out; Themes gains the theme on show's own fonts, each found or missing where the display looks; Housekeeping's problems say in words when the display is older than the component's install, the component is older than this Glass works with, the look or the picture named is missing, or a place is set with no reading. Copy as text carries all of it.

## [0.9.5] - 2026-10-08

- **No person named in the plugin's own words.** The help for a settings backup's name gave a forum user's handle as an example; the examples are plain words now, in English, German and French.

## [0.9.4] - 2026-10-07

For a face theme's own skies (glass-evo 0.2.4): the likeness draws a look's skies when the look is chosen, not only when it is saved.

- **The chosen look's name goes to the module with the keys.** The look panel handed the module the look's name only for the saved look; a look chosen on its card went without it, so the likeness could not find the look's skies the page had put. It names the chosen look now, as the saved one, and the built-in look none.
- **Glass names glass-evo 0.2.4 as the least it works with.**

## [0.9.3] - 2026-10-07

For a face theme's own skies (glass-evo 0.2.3): they reach the browser views, the remote displays and the look panel's likeness.

- **A face theme's files, listed and served.** `GET /api/face/theme-files?name=` lists a face theme's own files, its skies under `skies/`, each with its path, its route and its checksum; `GET /api/face/theme-file?name=&file=` serves one. The module route's `theme` carries the list beside the theme's text.
- **The Face tab and Anymote** put the chosen look's skies into the module's table beside its `face.txt` before the first frame; **the look panel** puts the look's skies into its likeness module's table when the look is chosen, and paints the likeness again, so it draws the look's skies as the screen does.
- **A remote display** that carries the face brings the look's skies beside its `face.txt`, each checked against its checksum, from the files the player's configuration lists.
- **Glass names glass-evo 0.2.3 as the least it works with.**

## [0.9.2] - 2026-10-07

For a face theme's own skies (glass-evo 0.2.2), asked for on the forum: groundwork on the display's side, nothing to see on its own.

- **A picture file as the frames of a sky.** `expose::read_frames(path, side)`, for a face as `overlay::face::read_frames`: an animated GIF's frames each with the milliseconds it stands (its own delays), or one frame for a still picture, each fitted inside a transparent square of the side, centred.
- **Glass names glass-evo 0.2.2 as the least it works with**, which brings the browser-view font fix of 0.2.1 to every player with it.

## [0.9.1] - 2026-10-07

A theme whose time fields name `fonts/font.ttf` beside its `meters.txt` was set in the digital font in the browser views. With glass-evo 0.2.1.

- **A field's own font reaches the Face tab and Anymote.** A text or time field's `.font` is looked for as an absolute path, in the theme folder and under `font.path`, and the display found it on a player and on a remote but never in a browser view, where the theme's files live in the page's table and not on any disk: the view set such a field in its style's font. The candidates are now tried where the display reads its files, the table included, so the Face tab and Anymote draw the field in the font the theme names, as the player's screen does. The player's screen and the remotes were right before.

## [0.9.0] - 2026-10-07

Glass 0.9.0 gathers the 0.8 series, 0.8.0 to 0.8.90, 1 to 8 October 2026, into one release with glass-evo 0.2.0. Every change below has its own entry under its number.

- **The Glass interface on the player's own screen, glass-evo, from a preview to the pair this release names.** Got, updated and removed on the System tab, chosen on the Screen tab, the screen handed over and back by itself where the face cannot hold it (0.8.0 to 0.8.1, 0.8.16 to 0.8.18, 0.8.27 to 0.8.30, 0.8.37, 0.8.40, 0.8.46, 0.8.49). Glass names glass-evo 0.2.0 as the least it works with.
- **The idle screen on a grid.** The clock, the date and the forecast each on nine cells above the bar, aligned inside them with a margin of the user's own, a piece larger than its cells running over on the side it is aligned to; sizes drawn as set, up to four times the look's, over the edges (0.8.8, 0.8.72 to 0.8.77).
- **The weather.** Today's forecast for a place of the user's choosing, from Open-Meteo, in the Forecast section and on the grid; the span, today as a line or the next 24 hours or the week as columns; the heatmap, every temperature in the colour of its degree, the week's days and the date by their switches; the skies in colour, moving at their own pace, thunder flashing by its switch (0.8.79 to 0.8.86).
- **The look panel drawn by glass-evo itself.** Every piece of the likeness, the clock in its faces, the date and a clock in type in the look's own font, the forecast, drawn by the component's module as the screen draws them, the module fetched by the installed version (0.8.12, 0.8.78, 0.8.89). Each piece's own colour, strength, background and background colour from the look's Colours and Backgrounds, the buttons' included; How solid moving every background at its distance (0.8.84, 0.8.90).
- **A picture of your own when nothing plays**, chosen on the Screen tab from the player's `glass/backgrounds` or uploaded, darkened as you say, on the player's screen and, from 0.8.87, on the Face tab, Anymote and the remote displays; the screen off after minutes with nothing playing, over a fade (0.8.63 to 0.8.64, 0.8.67 to 0.8.68, 0.8.87).
- **When the player stops**, the idle screen at once or after the plugin's persist period, chosen in the Backgrounds section (0.8.88).
- **The browser views carry the face.** The Face tab and Anymote show glass-evo's clock, date and controls over the theme, drawn by its module, and its buttons act on the player; the Screen tab says what the views show; they tell the truth when the player stands still (0.8.5 to 0.8.7, 0.8.9 to 0.8.10, 0.8.19, 0.8.36, 0.8.51).
- **Remote displays with the face, bringing themselves up to date.** A remote built with glass-evo shows the face and brings the look and the picture; a Linux, Windows or Android remote upgrades itself from its settings page, the archive checked, the one before kept; the Remotes tab says which are behind (0.8.20 to 0.8.24, 0.8.53 to 0.8.54, 0.8.58 to 0.8.59, 0.8.61).
- **The System tab.** Test releases, offered to this player as soon as they are published; Back to the stable release, part by part, with a backup first, and from a shell with `get-glass.sh --stable`; downloads that break tried again (0.8.5, 0.8.13, 0.8.52, 0.8.55, 0.8.62).
- **Themes.** Text fields with a font and size of their own, radio and format icons by the most telling name, a theme's own stand-in for a folder layer, rotation quality pacing the turning as before, cue tracks, the sample rate aligned as the theme says, a negative position, fanart carrying on across meters (0.8.11, 0.8.26, 0.8.33, 0.8.47, 0.8.56 to 0.8.57, 0.8.60, 0.8.65 to 0.8.66, 0.8.69 to 0.8.71).
- **The player.** Covers from a Lyrion server through Squeezelite, recognised by content and held across address changes; the caches of covers and fanart bounded; a two-sided spectrum kept through a mono recording; a volume fader dragged as drawn; the display doing less where nothing changes (0.8.2 to 0.8.3, 0.8.15, 0.8.31 to 0.8.32, 0.8.34, 0.8.48).
- **Finding what is wrong.** The reasons a display cannot start, named from the libraries' own words; the Graphics row and the kiosk left stopped, not failed; settings backups of your own never removed; the downloads folder cleared at start (0.8.28, 0.8.35, 0.8.38 to 0.8.39, 0.8.41 to 0.8.45).

## [0.8.90] - 2026-10-07

The Buttons section had no background of its own where every other piece has one. With glass-evo 0.1.54.

- **The buttons' own background, behind More in the Buttons section.** Background (how solid the bar's glass is; as the Backgrounds section's How solid unless moved) and Background colour (the bar's and the More sheet's; the look's unless said), as the clock, the date and the forecast have theirs; the likeness draws the bar with them. Keys `buttons.glass`, `buttons.tint`.
- **How solid moves the forecast's background too.** It had moved the sheet's, the clock's and the date's, each at its distance, and left the forecast's where it was; it moves the forecast's and a buttons' own background the same way now.
- **Glass names glass-evo 0.1.54 as the least it works with.**

## [0.8.89] - 2026-10-07

A likeness that did not agree with the screen until the player was rebooted.

- **The likeness's module is the installed component's, always.** The look panel fetched glass-evo's module once, by a bare address a browser may keep from before an update. It now asks the Manager which component is installed and fetches the module by that version, and brings the module again when a component job finishes, so the likeness is drawn by the module the screen runs.

## [0.8.88] - 2026-10-07

The idle screen came at once on a pause or a stop, whatever the plugin's persist period said. With glass-evo 0.1.53.

- **When the player stops, in the Backgrounds section of the look panel.** "The clock at once" (as before, unless the look says) or "After the persist period": with the second, the screen glass-evo holds keeps the theme, with its countdown where the plugin's Keep Display Active After Pause/Stop says so, and shows the clock, the date, the forecast and the picture when that period ends. Kept with the look as every setting is; key `idle.wait`.
- **Glass names glass-evo 0.1.53 as the least it works with.**

## [0.8.87] - 2026-10-07

The picture when nothing plays (0.8.63) had been built for the player's own screen alone. With glass-evo 0.1.52.

- **The picture when nothing plays reaches the browser views.** A face in the Face tab or on Anymote asks the page for the picture the look names as it asks for the album art: wanted under the home at `backgrounds/<name>`, fetched by the page from `/api/backgrounds/<name>/file` and put into its table, marked missing when the player has none. The theme shows until it is in, as on the player. `intake::host_picture`, for a face as `overlay::face::host_picture`; the table keeps two such pictures at most.
- **And the remote displays.** `/api/remote/config` carries, in its `face` part, `picture: { name, url }` when the look names a picture the player has; a remote's sync brings it to `backgrounds/<name>` under its home beside the faces, the folder emptied first, and the remote names the folder in `GLASS_BACKGROUNDS`. The configuration's version already covers the face part, so a change of picture reaches the remotes at once.

## [0.8.86] - 2026-10-07

Step 4 of the weather: the skies move. With glass-evo 0.1.51.

- **The skies move, in the likeness as on the screen.** In the Forecast section, "Skies move" (on unless the look says) lets each sky keep its shape and gain one small motion at its own pace; the likeness draws the forecast again eight times a second while the panel is on show, so it moves with the screen. "Thunder flashes" (off unless the look says) lights the bolt and the cloud for a tenth of a second every eight to twenty seconds. Off, every sky stands still and nothing about the screen's refresh changes. Keys `weather.motion`, `weather.thunder`.
- **Skies in colour** (on unless the look says): a yellow sun, red when scorching, a pale moon, clouds and fog in greys, drizzle and rain in blues, white snow, the storm dark with a yellow bolt, heavy weather murkier with more falling. Off, every sky is in the forecast's colour as before. Key `weather.colour`.
- **Glass names glass-evo 0.1.51 as the least it works with.**

## [0.8.85] - 2026-10-07

Step 3 of the weather: a heatmap for the temperatures, numbers only, with switches for the week's days and the date. With glass-evo 0.1.50.

- **The forecast's heatmap.** In the Forecast section, "Heatmap" sets every temperature the forecast shows in the colour of its degree, numbers only: from "Cold" at −10 °C, through the forecast's own colour at 12 °C, to "Warm" at 30 °C, each a colour of your own (blue and red unless said). "Also the week's days" colours the week's lows and highs too; "Also the date" sets the date in the colour of the temperature now, with the date's own colour in the middle of the scale, the one link between pieces, by your switch. Every switch is off unless the look says. Keys `weather.heat`, `weather.cold`, `weather.warm`, `weather.heat.days`, `weather.heat.date`.
- **The likeness draws it through the module**, which now takes the player's reading for the date's line as well as the forecast's.
- **Glass names glass-evo 0.1.50 as the least it works with.**

## [0.8.84] - 2026-10-07

The forecast's own colour and background were linked to the date's; a piece's own settings modify the look's, never another piece's. With glass-evo 0.1.47.

- **The forecast's colour, strength, background and background colour are its own.** 0.8.83 had them follow the date's where the look left them so; nothing links one piece to another now. "Same as the rest" means the look's own ink and tint, as it does for the clock and the date, and the likeness draws the forecast's glass from its own settings alone.
- **Glass names glass-evo 0.1.47 as the least it works with.**

## [0.8.83] - 2026-10-07

The forecast's background did not show in the likeness, the date's Background controls were missing on the grid, and the forecast's own settings were wrongly named. With glass-evo 0.1.46.

- **The forecast's own background shows in the likeness.** The likeness drew a forecast's glass as the date's whatever the look said; it draws the forecast's own strength and colour now, the date's where the look leaves them so (`lookmodel.weatherGlassKey`, `weatherTint`, tested), as the screen does.
- **The date's Background and Background colour show on the grid.** They were shown only with the date at the top of the screen, where it first had a glass of its own; a date on the grid has one too.
- **The forecast's own colour, strength and background say "As the date's".** They are the date's unless given their own, which "Same as the rest" did not say: changing the date's colour changes a forecast that has none of its own, and a forecast given its own keeps it whatever the date's.

## [0.8.82] - 2026-10-07

The Forecast section's What it shows showed nothing of what was chosen. With glass-evo 0.1.46, which draws today's line and the span's columns as chosen from the mockups.

- **"What it shows" shows what is chosen.** The page painted a choice only for the clock's face and dial; the forecast's span is painted as one of its six words now, today unless said (`lookmodel.span`, tested).
- **Glass names glass-evo 0.1.46 as the least it works with.**

## [0.8.81] - 2026-10-07

Step 2 of the weather: the next day every few hours, or the week. With glass-evo 0.1.45.

- **The forecast's span.** The Forecast section's "What it shows" is today as a line, the next 24 hours every 2, 3, 4 or 6 hours, or the week; the face and the likeness draw the hours and the week as columns in the forecast's cells, each its time, its sky and its temperature (the week each day's low and high). The key is `weather.span`, `today` unless said.
- **The reading carries the hours and the week.** The plugin asks Open-Meteo for the hourly forecast beside the daily one, seven days in one request every half hour as before, and the `weather` line carries `hours` (24 from the next whole hour at the place: `hour`, `temp`, `code`, `day`) and `days` (7 from today: `weekday`, `code`, `low`, `high`) beside what it carried. The overlay crate names `Hour` and `Day`. A display that does not know the fields ignores them.
- **Glass names glass-evo 0.1.45 as the least it works with.**

## [0.8.80] - 2026-10-07

Found on the player's page before it was handed over, with glass-evo 0.1.44.

- **The Forecast section's size, grid and More controls show.** 0.8.79 never set the section's own visibility flag, as the Clock and Date sections have theirs, so "On the grid", "Inside its cells", "Margin", the size and the finer settings stayed hidden; they show now while the forecast is on, as the other sections' do.

## [0.8.79] - 2026-10-07

The weather on the idle screen's grid, as the clock and the date are. With glass-evo 0.1.44.

- **Today's forecast, for a place the user chooses.** The Forecast section on the Screen tab: on or off, a place found by name (a town or a city; the first eight matches to pick from), the degrees in °C or °F, and the reading as the player holds it. The plugin asks Open-Meteo once a place is set, every half hour, keeps the reading across restarts and drops one older than three hours; "Weather data by Open-Meteo" stands in the section, as its licence asks. The display hears a `weather` line on the channel (`place`, `unit`, `now`, `code`, `day`, `today`, `low`, `high`, `rain`, `at`; `off` when there is nothing), and `GET /api/weather`, `GET /api/weather/search?name=` and `POST /api/weather` serve the section.
- **On the grid and only, as the clock and the date are.** The section has "On the grid" (the bottom row across the three columns unless the look says), "Inside its cells", "Margin" and a size of its own, and behind More its own colour, strength and background, each the date's unless said. The forecast on the same cells as the clock or the date, aligned the same, shares their glass in the order clock, date, forecast.
- **The likeness, drawn by the module.** glass-evo's module draws the forecast line from the player's own reading, in the look's font, as it draws the date and the clock: a sky, the temperature now, a sky, today's low and high. Nothing shows until a place is chosen, on the likeness as on the screen.
- **The overlay crate names `Weather`, `Sky` and `sky_of`**, and `Input` carries the reading, so a face can draw it; Glass names glass-evo 0.1.44 as the least it works with.

## [0.8.78] - 2026-10-07

The date on the grid was set in the browser's type in the likeness and in the face's own on the glass, and the two did not agree. With glass-evo 0.1.43.

- **The module draws every piece of the likeness.** The date, and a clock in type, are set by glass-evo's own module in the look's bold font, brought from the player, as the face sets them on the screen: the same shapes, the same room, pixel for pixel at the likeness's scale. A drawn clock face was already the module's. Nothing stands in for the module: until it and the font are here, the likeness shows no type.
- **For the face's types,** the overlay crate names `FontFiles` beside `Input`, `Metadata` and `TextStyle`, so a page's module can load fonts the way the display does.
- **Glass names glass-evo 0.1.43 as the least it works with**, so a player takes the module that draws the lines before this page.

## [0.8.77] - 2026-10-07

The date on the grid, wired exactly as the clock is. With glass-evo 0.1.42.

- **The date on the grid, as the clock is.** The Date section has the same nine cells ("On the grid", with "As the look places it" to leave them), "Inside its cells" and "Margin" as the Clock section; `date.place` takes cells beside its three words, `date.align` and `date.margin` are the date's own. The Where words show only while the date is off the grid, and the section's summary says "On the grid" while it is on it.
- **The likeness as the screen.** The date on the grid stands in its cells as the face sets it: a size the look comes with fitted to the cells, a size the user set kept, the margin from every side, and a date larger than its cells running over the side it is aligned to. The clock and the date on the same cells with the same alignment stand one under the other on one glass, the clock first, each against the side the block is aligned to; the date is set first and the clock takes what it leaves of the cells' height. A date off the grid stands as before, and the clock with it.
- **Glass names glass-evo 0.1.42 as the least it works with**, so the two halves move together.

## [0.8.76] - 2026-10-07

A clock larger than its row on the grid aligned the wrong way about. With glass-evo 0.1.41.

- **A clock larger than its cells runs over on the side it is aligned to, in the likeness as on the screen.** Before, the likeness kept the margin only on the sides the clock was aligned to and set the clock's edge there, so a clock larger than its cells hung off the far side and "top" moved it down. Now the margin is kept from every side of the cells, as the face keeps it, and a clock whose glass is larger than the cells less the margin stands the margin from the far side instead, its excess over the side named: "top" always moves it up and "left" always left. A clock that fits its cells stands exactly as before. `lookmodel.turned` and `lookmodel.flexed` name the rule, tested.

## [0.8.75] - 2026-10-07

0.8.74's release failed at the signing's own check, as 0.8.73's had: the runner's `osslsigncode`, installed fresh from Ubuntu at every run, is 2.8 now and reports a timestamp as "Timestamp time" where the version before listed the timestamp authority's certificates. The binary was signed and timestamped all along.

- **The signing's check recognises both outputs.** The time-stamp request is as it was for every release before; the second time-stamp service added in 0.8.74 is taken out again, since it was not the cause.

## [0.8.74] - 2026-10-07

The clock on the idle screen's grid, the first step of the grid, with a margin of the user's own. The face draws it from glass-evo 0.1.40; this is the Manager's part, for the clock alone, as 0.8.72 and 0.8.73 carried it before the night's rollback.

- **The clock on the grid, in the look panel.** With glass-evo 0.1.40 the Clock section gets "On the grid": nine cells to press, one for a cell and then another for the block between them, with "As the look places it" to take the clock off the grid again; "Inside its cells", nine squares for where the clock stands inside what it occupies; and "Margin", units of a 720th of the height between the clock's glass and the sides of its cells it is aligned to, 20 as before and 0 for the corner. The likeness draws the clock in its cells by the face's rules: the margin kept from the side it is aligned to, the glass giving way as the clock takes more, a size the look comes with fitted to the cells and a size the user set kept.
- Keys for a look or a face theme: `clock.place`, `clock.align`, `clock.margin`. Shown only where the glass-evo installed knows them. Nothing else changes.
- **The Windows signing asks a second time-stamp service** when Microsoft's does not answer (DigiCert's), with more retries; 0.8.73's release failed three times for want of a timestamp. A failed verification now says what it saw.

## [0.8.73] - 2026-10-07

The clock placed in a corner of the grid wanted a margin of the user's own. The face has it from glass-evo 0.1.40.

- **Margin** in the Clock section, shown while the clock is on the grid: units of a 720th of the height between the clock's glass and the sides of its cells it is aligned to; 20 as before, 0 for the corner. The likeness keeps the same margin (`clock.margin`).

## [0.8.72] - 2026-10-07

The first step of the idle screen's grid: the clock on it. The face draws it from glass-evo 0.1.39; this is the Manager's part, for the clock alone.

- **The clock on the grid, in the look panel.** With glass-evo 0.1.39 the Clock section gets "On the grid": nine cells to press, one for a cell and then another for the block between them, with "As the look places it" to take the clock off the grid again; and "Inside its cells", nine squares for where the clock stands inside what it occupies. The likeness draws the clock in its cells by the face's rules: the margin kept from the side it is aligned to, the glass giving way as the clock takes more, a size the look comes with fitted to the cells and a size the user set kept.
- Keys for a look or a face theme: `clock.place`, `clock.align`. Shown only where the glass-evo installed knows them. Nothing else changes.

## [0.8.71] - 2026-10-06

Reported on the forum: a theme's button with `button.nextmeter.action = meter.next` "changes the skin on the computer (FACE) but does not simultaneously change the skin on the RPi."

- **A meter stepped to in the Manager's Face tab is shown on the player's screen too.** A `meter.next` or `meter.previous` button pressed on the screen already moved the Face tab and every remote that follows the player; pressed in the Face tab it moved that page alone. The page now hands the meter to the plugin (`POST /api/face/meter`), the plugin asks the player's own display for it over the channel (`{"kind":"show","meter":"..."}`), and the display's answer brings the other views along. The display shows it when the theme on show has a meter of that name, and its own next step goes on from there. With no display of the player's own running, the page keeps its meter to itself as before.

## [0.8.70] - 2026-10-06

Asked on the forum: "an option to add custom fonts for: artist, title and album. In the same manner as we can do for total and elapsed time."

- **A text field takes a font of its own.** `playinfo.title.font = fonts/MyTitle.ttf` sets the title in that file, found as a time field's font is: an absolute path, a file in the theme folder, or a file under `font.path`; not found, the font of the field's style as before. `playinfo.title.fontsize` gives it a size of its own, the style's size without it. The same two keys for `playinfo.artist`, `playinfo.album`, `playinfo.samplerate`, `playinfo.ticker` and `playinfo.next.title`, `.artist`, `.album`. A theme that names none of them draws as it did.

## [0.8.69] - 2026-10-06

The radio icons of 0.8.66 looked squashed on the screen, DAB and FM with the indicator starting below the line. Chosen from three mockups, then adjusted twice (MONO dead centred, the bars clear of the M and the same distance from the letters in every set), and with the plugin's coming STEREO word taken on.

- **The radio icons redrawn.** The FM and DAB letters at their full height, the five signal bars standing on the letters' baseline with their tops on a parabola, rounded, the unlit ones outlined; MONO dead centred under smaller FM letters. The names and the lookup are unchanged, so a theme's own icons stay as they are.
- **FM in stereo.** The radio plugin will name a stereo station `FM STEREO ◦◦●●●`; the icon is looked for under `fm_stereo_3`, `fm_stereo`, `fm_3`, `fm`, as a mono one is under its own word, and the plugin brings `fm_stereo_0` to `fm_stereo_5` and `fm_stereo` beside the mono set.
- The type shown as text reads `FM MONO` and `FM STEREO`, not `FM_MONO`.

## [0.8.68] - 2026-10-06

The screen-off of 0.8.67 was abrupt; asked for gradual.

- **The screen goes black and comes back over a fade.** "Over, milliseconds" beside "Screen off after" in the look panel: how long the screen takes to go black and to come back, 500 (half a second) unless said, 0 for at once, up to 120000 (two minutes). The face's setting `face.idle.fade`, in a face theme `[idle] fade`. Drawn by glass-evo from 0.1.36.

## [0.8.67] - 2026-10-06

Asked by a user with an AMOLED screen, which must not show the same picture for hours: a screen timeout for glass-evo, since it turns off the kiosk's own. Glass's half; glass-evo does it from its 0.1.35.

- **"Screen off after, minutes" in the look panel.** In the Backgrounds section of "How the screen looks": the minutes with nothing playing and no touch after which the screen glass-evo holds goes black; 0, the default, never. A tap wakes it and is the wake alone, and music starting wakes it too. It is the face's setting `face.idle.off`, kept with the look, in a face theme `[idle] off`.
- The screen's pixels go dark; a panel's backlight is not touched. On an OLED that is the screen off; on an LCD it is a black picture.
- Not yet: a slideshow when idle. The picture when nothing plays (0.8.63) stands still; a show of several is a later stage.

## [0.8.66] - 2026-10-06

Found while the FM/DAB radio plugin was being developed: a station received in mono had no icon.

- **An icon for FM in mono, and icons by signal level for FM and DAB.** The radio plugin names what plays as `FM` or `DAB` with its signal after it, five dots of which the filled ones count (`FM ◦◦●●●` is 3 of 5), and says a mono station with one channel. The icon for what plays is now looked for under the most telling name first and the plainest last: `fm_mono_3`, `fm_mono`, `fm_3`, `fm`, and the type's own name; the first found is drawn. The plugin brings the set: `fm_0` to `fm_5` and `dab_0` to `dab_5` with the signal as bars beside the letters, `fm_mono_0` to `fm_mono_5` with MONO under the letters, and `fm_mono` without bars. A theme brings its own under the same names in its `format-icons` folder, as before, and may bring only some: a theme with `fm_mono.svg` and no levels shows it at every level.
- A type the player reports with one channel is looked for under its `_mono` name first, whatever the source; where no such icon is there the plain one shows, so nothing changes for a mono file.
- The display reads the state's `channels`.

## [0.8.65] - 2026-10-04

Asked for after a theme maker put the volume on a meter as a number: the number as a full text of the theme's own.

- **The volume number takes an alignment, the italic style, words around it and a word for muted.** `volume.value.pos = x,y[,style]` has written the volume as a number since the first themes of Glass, with `fontsize`, `color`, `maxwidth` and `font`. Four things are new, each optional, and a theme that sets none draws as before:
  - `volume.value.align = left | center | right`: where the number stands in its `maxwidth`; absent, as the meter aligns its texts.
  - `italic` as a style in `pos`, beside `light`, `regular`, `bold` and `digi`.
  - `volume.value.format`: words around the number, `{}` where it goes: `VOL {} %` shows "VOL 45 %". A pattern with no `{}` is none.
  - `volume.value.mute`: what stands in the number's place while the player is muted, such as `MUTE`; absent, the number shows as ever.
- The cutter keeps the three new keys as written when it cuts a theme to another size.

## [0.8.64] - 2026-10-04

A small flaw of 0.8.63's look panel.

- **The picture's tile is marked while its chooser is open.** "Picture when nothing plays" opened its chooser without showing that it was the tile in hand: the mark was taken off again with the looks' own. It keeps it now.

## [0.8.63] - 2026-10-04

Asked on the forum: a photograph of one's own behind the clock and the date when nothing plays, in the theme's place. Glass's half; glass-evo draws it from its 0.1.32.

- **A picture when nothing plays, chosen in the look panel.** After the row of looks on the Screen tab stands one more tile, "Picture when nothing plays". It opens the pictures to choose from: none (the theme shows, as before), each picture on the player, and an upload. The picture is apart from the looks and goes with whichever is chosen. The likeness under "When nothing plays" shows it behind the clock and the date, and the Backgrounds section gains "Darken the picture" while one is chosen. Nothing reaches the screen until Save, as with the rest of the panel.
- **Where the pictures are kept.** In `glass/backgrounds` on the player's Internal Storage share (`/data/INTERNAL/glass/backgrounds`): put them there over the network, or upload them from the tile. JPEG, PNG and WebP, told by their first bytes, at most 32 MB; an uploaded one is kept under a name of letters, digits, spaces and `. _ ( ) -` with the ending of what it is, and only files so named are listed. Removing the picture that is on show takes the choice with it.
- The choice and the darkening are the face's settings `face.idle.picture` and `face.idle.dim`, kept with the look: a settings backup holds them, and "Back to the stable release" asks about them with the look.
- Routes: `GET /api/backgrounds`, `GET /api/backgrounds/<name>/file`, `POST /api/backgrounds/upload?name=`, `DELETE /api/backgrounds/<name>`; `GET /api/face` lists `backgrounds`.
- For a face: `face::read_covering(path, w, h)` reads a picture scaled to cover a screen and cut from its middle, and the launcher names the folder in `GLASS_BACKGROUNDS`.
- Not yet: the picture on remote displays and in the browser views that carry the Glass interface; they show the theme.

## [0.8.62] - 2026-10-04

The way back to the stable release for a player whose Manager does not come up.

- **`get-glass.sh --stable`.** The installer run with `--stable` on a player that has Glass does from a shell what the System tab's "Back to the stable release" does, for the case where the Manager cannot be reached to press it: `curl -fsSL https://raw.githubusercontent.com/foonerd/glass/main/get-glass.sh | sh -s -- --stable`, as the volumio user. It fetches the latest release that is no test release, writes a settings backup named `before-stable` that the Backups tab restores, hands the release to the player's plugin manager as an update where another version is installed, lays the settings as that release's own plan makes them (its defaults, with the screen's and the network's set-up kept and test releases off), and restarts the backend. It asks nothing: the answers are the suggested ones.
- It leaves glass-evo and whose the screen is as they are; the Manager, once it is back, steps glass-evo and offers the screen's question.
- The plan is not the script's: it runs `manager/stable.js` out of the release's own zip, so the shell and the Manager cannot come to differ. A release older than 0.8.52 has none, and the script says so.

## [0.8.61] - 2026-10-04

The last stage of upgrades on a remote display: Android.

- **An Android remote says when a later release is out, and links it.** The Version panel is shown in the Android app's settings page too: it looks at the latest release of what the remote is, and where a later one is out it links that release's package. Opening the link hands it to Android's own installer, which asks, checks the package's signature against the installed app's, and installs it over the app with the settings kept. The app does not install anything by itself, and `POST /api/upgrade/install` answers 400 `by-hand` there. `GET /api/state` says `upgradeInPlace`, false on Android.
- The Remotes tab's line on a remote that is behind says how each system is brought up to date.
- Not tried on an Android device or emulator: the look at the releases is the one Linux and Windows use.

## [0.8.60] - 2026-10-04

Asked by a theme maker: a universal back cover for the albums that have none.

- **A picture the theme brings stands in for a folder layer.** A folder layer (`folderlayer.files`) shows the first of its names found in the playing track's folder, a back cover, a logo. Where the track's folder has none of them, the same names are now looked for in the theme's own folder, in the layer's order, and the first found there is shown: a skin that ships `CoverSamp.jpg` and lists it after `back.png, Back.png, back.jpg` shows the album's own back cover where there is one and the sample where there is none. What the track's folder has always stands before the theme's, and a layer whose names the theme does not bring stays empty as before. It travels with the theme's folder, so remote displays and the browser views show the same; on those the stand-in appears once the look at the track's folder has come back with nothing.

## [0.8.59] - 2026-10-04

The second stage of upgrades on a remote display: Windows.

- **A remote on Windows brings itself up to date.** The Version panel on its settings page works there as on Linux: it looks at the latest release of what the remote is and upgrades to it. The release's zip is fetched and checked against its size and checksum, `glass.exe` (or the bundle's display) is taken out of it and tried, the one that runs is renamed to `glass.prev.exe`, the new one takes its name, and it is started while the old one leaves; the new one waits a moment for the old one's page port. A new version that cannot hold on is given up for the one before at its third start, and kept as `glass.failed.exe`. `SDL2.dll` stays as installed.
- From 0.8.54 to 0.8.58 the panel showed on Windows and Android and answered that no upgrade is offered there. It is not shown on a machine it cannot upgrade: Android, until its own stage.
- Tried under Wine, not yet on a Windows machine.

## [0.8.58] - 2026-10-04

The Manager's part of upgrades on a remote display.

- **The Remotes tab says which remotes are behind.** Each connected remote is listed as what it is, the standalone at its Glass or the bundle by its face's name and version with the Glass it is built on, and a remote for which a later release is out is marked "<product> <version> is out", with a line on how it is brought up to date: its own settings page does it on Linux, a new install over it on Windows and Android. The Manager only says so; it upgrades nothing on a remote. A remote is compared with the latest release the Manager last saw of exactly its product; where that is a test release, which no remote is offered, nothing is said.
- `GET /api/remote/status` gives each remote its `face` and `upgrade` (`product`, `version`, `latest`, `behind`: true, false, or null where it cannot be said).

## [0.8.57] - 2026-10-04

A setting carried over from PeppyMeter Screensaver that Glass read and never applied.

- **Rotation quality paces the turning again.** PeppyMeter Screensaver drew a turning record, a tape reel and turning album art anew only so many times a second, in steps of so many degrees: Low 4 times in steps of 12, Medium 8 in steps of 6, High 15 in steps of 3, and Custom at `rotation.fps` (with a step of 45 over that number, between 1 and 12). Glass has read `rotation.quality` and `rotation.fps` since its first turntable and applied only the speed: the pictures turned at every frame, whatever the setting, the performance profiles and the wiki said. The pace is applied now. Between two of its moments a turning picture stands exactly as last drawn, and a picture that stands is not painted again, which is the saving the setting is for on a small board. How fast a record turns is unchanged.
- What this changes on a screen: with Custom at a number near the frame rate (the template's 25) nothing to the eye; with Low, Medium or High a record turns in visible steps, as it did under PeppyMeter Screensaver. The performance profiles set this quality, and their rotation column now does what it says.
- A scene carries the pace (`turn_pace`, times a second and degrees), so remote displays and the browser views turn alike.

## [0.8.56] - 2026-10-04

Asked by a theme maker: which icon name a track of a cue sheet takes.

- **A track of a cue sheet has a type, `cue`.** The player reports no type at all for such a track, so the type area stayed empty and no icon name could match. Where the player names no type and the track's address is a cue sheet's (`cue://`), the type is `cue`: a theme's `format-icons/cue.png` or `cue.svg` shows, and the label reads the same. A type the player does name stands as before.

## [0.8.55] - 2026-10-04

Found by running "Back to the stable release" on a player for the first time.

- **After the way back, the test release left behind is not offered again.** The Manager keeps the release it last saw for a day. A player that took test releases had a test release kept there, and after "Back to the stable release" turned test releases off, the System tab still offered that test release until the next daily look. The act now forgets what was last seen, of Glass and of glass-evo, when test releases are not kept, so the next look asks for the stable release.
- The act itself went as written on a Raspberry Pi 5 with glass-evo holding its screen: both stepped back to their stable releases, the screen stayed where it was kept, the kept parts of the settings stayed and the rest went to the defaults, and the backup named `before-stable` brought the settings back.

## [0.8.54] - 2026-10-04

0.8.53 was tagged and never released: its build was refused, rightly, and this release is that one made to load on a player.

- **The display loads on Volumio again with the remote's upgrade in it.** The upgrade of 0.8.53 tried and started the new binary through the standard library's process calls, which refer to two functions of glibc 2.39; a binary that refers to them, even weakly, is refused whole by the loader of Volumio's glibc 2.36. The release build checks for exactly that and stopped, so nothing of 0.8.53 was published. Both places go through `posix_spawn` and `execv` directly now, as the display's one other start of a program always did.
- The same check runs in the workshop pass (`scripts/check.sh`, "glibc") on the machine's own build, so a change that brings such a symbol in is stopped before a tag, wherever the machine's glibc is newer than the player's.
- Everything 0.8.53's notes say holds for this release: the Version panel on a Linux remote's settings page, the upgrade checked, tried and kept reversible, `Overlay::origin`, `glass --version`.

## [0.8.53] - 2026-10-04

A remote display brings itself up to date, on Linux; the first stage of upgrades offered on a remote.

- **The remote's settings page has a Version panel.** It says what the remote is (Glass, or the display built with a face and the Glass it is built on), looks at the latest release of exactly that on GitHub when asked, soon after every start and once a day, and where a later release is there offers **Upgrade to** it. The upgrade fetches the archive for the machine, checks it against the size and the checksum the release states, takes the display's binary out of it, tries it (it must start on this machine and say the release's version), puts it in place of the one that runs with the one before kept beside it as `glass.prev`, and starts the display again as the new version: by the user service where that keeps it running, by replacing itself where it was started any other way. Settings, players and the cache stay as they are.
- **A new version that cannot hold on does not stay.** Until a start has lived a minute the upgrade is on trial: the third start that finds it so puts the version before back in place and runs it, and the one given up is kept as `glass.failed`.
- **What is fetched is not the request's to say.** The page's two routes, `POST /api/upgrade/check` and `POST /api/upgrade/install`, take nothing: the repository, the archive's name and the file inside it are fixed by what the display is, the address must be the release's own on GitHub, and only the latest release that is no test release is ever taken. `GET /api/state` says `product` (name, repository, version) and `upgrade` (phase, the latest release, whether it is later, the last error).
- A display built with a face says where it is released through the contract (`Overlay::origin`, an `Origin` of repository, archive name, binary name and version); one that says nothing is offered no upgrade, since Glass's own release would take the face away. glass-evo says it from its 0.1.28.
- `glass --version` answers `glass <version>`.
- Not yet: Windows and Android remotes (the panel is not shown there), and the Manager's Remotes tab marking a remote that is behind.

## [0.8.52] - 2026-10-04

The way out that test releases need, and a known state to ask for when something is wrong.

- **Back to the stable release, on the System tab.** One act puts the latest release that is not a test release in place, of Glass and of glass-evo where it is installed, newer or older than what runs, and the settings back to what that release comes with. Before it does anything it asks, part by part, what is kept, yes or no, each with an answer suggested: the screen's set-up (rotation, touch, calibration, position, output) and the network set-up (remote displays, ports, the Manager's address, the share) are kept unless the answer is no; glass-evo on the player's screen, the theme on show with the fonts and the fanart show, glass-evo's look, when the display shows and what a touch does, performance and logging, and taking test releases go back to the default unless the answer is yes. A question is asked only where it means something on this player. Then the whole is said once more, with the versions it goes from and to, and nothing happens before "Go back to the stable release".
- What the user brought is not touched by any answer: installed themes, fonts, looks and backups, the fanart key, and whether an uninstall leaves the themes.
- **In an order that changes nothing before what it needs is here.** The stable Glass is downloaded and checked first; a settings backup named `before-stable` is written, and without it nothing is changed; glass-evo is stepped to its stable release, held to the Glass that will be here; the screen is given back to the kiosk unless kept; the settings are laid as answered over the defaults of the stable release itself, read from its own zip; Glass is replaced through the player's plugin manager and the backend restarts. On a player that already runs the stable release only the settings change and the backend restarts on them. A step that fails puts the settings back from the backup and glass-evo back to the version before. The backup is on the Backups tab: restoring it brings the settings back as they were.
- A setting a later release wrote and the stable one does not know goes with the reset. Every setting the plugin ships, reads or writes is named in one table with the part it belongs to (`plugin/manager/stable.js`), and a test fails when one is added without it.
- Routes: `GET /api/stable` says what the act would do here (`glass` and `evo`, each `{ action: none | back | forward, from, to }`, the `questions` with their suggested answers, the `facts` they follow from); `POST /api/stable` with `{ "keep": { "<part>": true | false } }` starts it as a job, an answer left out being the suggested one; 409 `busy` while an upgrade runs.

## [0.8.51] - 2026-10-04

A leftover removed: the black a player was to show after standing still past its countdown.

- **The theme stands behind a player that stands still, without a black frame at the countdown's end.** Where the screen is the display's own (glass-evo holding it, a remote or a browser view that carries the face), the display turned the picture black once a player that does not play had a persist period in `countdown` mode with no second left. The plugin clears that period at the moment it ends, so the black never stood: it could show for a frame or a few at the end of the countdown, longer in a browser view whose line from the plugin came late, and after a plugin that stopped in the middle of a countdown it stayed until the next play. What stands on a still screen is the theme under the clock, and that is now all there is: the black and what decided on it are gone from the display's loop and from the browser's pipeline (`overlay::stands_black` and `overlay::Black` are removed; no face used them).

## [0.8.50] - 2026-10-04

Glass's half of a meter theme that brings a look for the face; glass-evo draws it from its 0.1.26.

- **A face is told which theme is on show.** What a face sees each frame (`overlay::View`) now names the folder of the theme on show (`theme_dir`, empty where there is none), on the player's screen, on a remote and in a browser alike. A theme's whole folder already travels to remotes and to the pages, so what a theme brings for a face beside its `meters.txt` is there wherever the theme is drawn. A face written against the contract fills or ignores the new field; one built against an earlier Glass is unchanged until it is built against this one.
- **The look panel shows what the theme on show brings.** Where the theme on show has a `face.txt`, `GET /api/face` gives its keys as `themeLook` (`{ folder, keys }`, else null), and the panel under Screen lays them where the face does: over the look chosen there, under the user's own adjustments. The likeness shows the result, and a line under the looks says that the theme brings a look of its own and which stands over which.
- **A save leaves alone what is stored as it stands.** The panel named every key at a save and removed each that agreed with the look beneath it. With a theme's look in between, an adjustment of the user's that the theme on show happened to agree with would have been removed, and missed under the next theme. A key stored with the value it has now is no longer named; one moved back to what stands beneath it is removed, as before.

## [0.8.49] - 2026-10-04

A precaution for the graphics check of 0.8.37.

- **The probe never holds the screen's card.** The first process to open a graphics card that has no master becomes its master, and SDL passes over a card it cannot be master of. The probe opens the screen's card to look at it; run at a moment when nothing holds the screen, it was the card's master for the fraction of a second it runs, and a display starting in exactly that moment would have been refused the card. The probe gives the card up as soon as it has opened it. Not seen to happen; the two can now not meet.

## [0.8.48] - 2026-10-04

Found while a finding of the wiki's review was checked against PeppyMeter Screensaver and the collection.

- **A bar is dragged the way it is drawn.** A touch on a volume or progress bar was turned into a value by the shape of the bar's box alone: left to right in a box wider than tall, whatever the bar's own direction. A fader that moves up and down in a wide box, as ninety-four meters of the collection have their volume, was drawn bottom to top and read left to right: a finger moved along the fader changed nothing, a finger moved across it did. A bar is read now as it is drawn (`controls::gauge_fraction`): bottom to top where it is vertical, by `slider.orientation` or, where that says neither way, by its box; left to right otherwise. A knob, an arc and a number are read by their box as before.
- What a slider's orientation means is unchanged and is PeppyMeter Screensaver's rule: `vertical` or `horizontal` as written; a volume bar that says nothing is vertical and a progress bar horizontal; any other word goes by the box. No theme of the collection has a volume bar that says nothing in a wide box.

## [0.8.47] - 2026-10-04

Asked by a theme maker whose `webradio.png` did not show.

- **A theme's format icon may carry the type's own name.** The icon a theme brings for what plays is looked for in its `format-icons` folder under the type's key, and the key of web radio is `radio`: a file named `webradio.png`, as the player itself calls the type, was never looked for, and the player's own radio icon showed in its place. The same held for every type whose key is shorter than its name (`tidal_connect` for `tidal`, `dab_radio` for `dab`, and the like). A theme's folder is searched under the key first, as before, and then under the type's name as the player reports it (`lead::format_name`: lower case, spaces as underscores), `.png` before `.svg` for each. The player's and Volumio's own sets are found by the key, as before.

## [0.8.46] - 2026-10-04

Found on a Raspberry Pi 5 with a DSI panel: glass-evo could not take the screen, three starts ending in "kmsdrm not available", on a player where it had held the screen for days.

- **The display tells SDL which card has the screen.** On a screen with no X server SDL looks for the card to draw on by going through `/dev/dri` in the order the system lists it, and its search (SDL 2.26.5, `get_driindex`) does not stop at the card it can use: a card listed after it that has connectors and nothing connected makes it forget what it found, and it ends with "kmsdrm not available". A Raspberry Pi with its panel on DSI and nothing on HDMI has exactly that pair of cards, and which is listed first is decided by the order the kernel made them in at boot. So the same player drew on its screen after one boot and could not after another: glass-evo failed three times and the kiosk took the screen back, and a display on a player with no kiosk died at every start. SDL takes the card's number from `SDL_KMSDRM_DEVICE_INDEX` where it is set, and searches for nothing. The display sets it now before it opens the screen, to the card of the connected connector as the kernel lists the connectors (`pane::kms`), the choice the graphics check makes too; and the plugin sets the same in the display's environment, so a glass-evo built before this release is told as well. A number set from outside stands. With two screens connected the first by name is taken, the same at every start.

## [0.8.45] - 2026-10-04

Found while the wiki was read against the code.

- **The cutter leaves flags, shares and comments as they are.** A theme cut to another size has every position and length scaled, by what kind each key is. Three things were classed wrongly, each ending in a warning under the cut where nothing was amiss. `flip.left.x` and `flip.right.x` are switches, not positions: the cutter tried to scale "True". A marker's `pos` on a volume or progress gauge (`*.marker.*.pos`) is a share of the gauge from 0 to 100, one number and no pixels in it: the cutter took it for a pair of coordinates, one warning for every marker of every meter, sixteen hundred of them across the collection's themes. And a line that opens with a semicolon is a comment to the display and was a key to the cutter: a position commented out that way was scaled inside its comment, and any other such line drew a warning. All three are left as written now, without a word.

## [0.8.44] - 2026-10-04

Found while the wiki was read against the code.

- **The help of "Adaptive spool speeds" says what the spools do.** It said the left spool slows as the tape depletes and the right one speeds up, the reverse of what is drawn and of what a tape does. The spool the tape leaves turns faster as it empties and the one that takes it up slower as it fills, each from half to one and a half times its set speed over the track; with the reels turning counter-clockwise the left spool is the one that empties, clockwise the right. The text says so now, in English, German and French. Nothing changes in what is drawn.

## [0.8.43] - 2026-10-04

Found while the wiki was read against the code.

- **Find a problem recognises a window the display could not open.** For a display that dies or keeps restarting, the diagnosis looked in Glass's lines for "could not open the window", a sentence nothing has ever written, so that finding never came and the cause was left to the general "the display died". It looks now for what the display does write: SDL's own words for a driver or a window it could not have ("SDL error: ...", "x11 not available", "No available video device") and the display's for a player with nothing to draw on ("no screen to draw on"). The finding quotes the last of them and points to the status sheet's Kiosk and Graphics rows, in English, German and French.

## [0.8.42] - 2026-10-04

Found while the wiki was read against the code.

- **The clock digits can be set in one of the player's own fonts.** The Appearance tab offers the player's fonts for every text style, the clock digits among them, and writes the chosen font by its bare file name. The display looked for the four text styles' fonts under `font.path` and took the clock's (`font.digi`) as written, so a player font chosen for the digits was a name it could not open, and the clock was drawn in no face at all. `font.digi` is found under `font.path` now as the others are; `builtin` is still DSEG7, and an uploaded font, a whole path to a file that is there, is still taken as it is.

## [0.8.41] - 2026-10-04

Found while the wiki was read against the code.

- **A backup you make is never pruned, whatever you name it.** The backups an upgrade writes on its own are kept to the newest five, and one made before backups carried a mark was known by its name, `before-<version>`. A backup made by hand under such a name was taken for one of them and removed with the oldest. A backup now says in its manifest whether an upgrade wrote it or a user did (`automatic`, true or false), and only what the manifest leaves unsaid is judged by its name (`update.automaticBackup`). Backups made by hand before this release under such a name are still judged by it.

## [0.8.40] - 2026-10-04

Found while the wiki was read against the code.

- **A change of the screen's owner that does not finish says why.** When handing the screen to glass-evo, or giving it back, failed part of the way, the Screen tab said "The change did not finish:" and nothing after it: the reason was sent under `data.message`, where the page, and every other error of the Manager, has `message`. `POST /api/screen/owner` answers `GLASS.MANAGER_OWNER_FAILED` with the reason as `message` now, and the page shows it.

## [0.8.39] - 2026-10-04

Found while the wiki was read against the code: the Backups tab promised what the uninstaller did not keep.

- **An uninstall keeps the settings backups, always.** The uninstaller removed Glass's whole folder under Internal Storage, the backups in it, unless "Do not delete themes" was on, while the Backups tab's own words say a backup survives an uninstall and is what a player is put back from after one. Without that switch an uninstall now removes the themes, the catalog's files, the previews, glass-evo and the rest, and leaves `backups/`; where nothing was backed up the folder goes whole, as before. With the switch on everything stays, as before.

## [0.8.38] - 2026-10-04

Found while the wiki was read against the code.

- **The downloads folder is cleared at the start, folders and all.** What a run leaves under `catalog/downloads/`, the zip of an interrupted install, a package kept for its Download link, the folders a cut, a package or an uploaded backup was staged in, was meant to go when the plugin starts. The clearing removed files only and stopped at the first folder it met, leaving that folder and everything listed after it: on a player where themes had been packaged or cut, the leftovers piled up for good. Each entry is removed by itself now, a folder with what it holds, and one that will not go is named in the log and does not keep the rest.

## [0.8.37] - 2026-10-04

From a take that failed on a player whose graphics libraries did not work, where the kiosk's own X log had said so all along and nothing looked.

- **The Manager asks whether the screen can be drawn on before it is handed over.** On a screen with no X server the display draws through GBM and EGL, the system's graphics libraries; where they do not work, a take left the screen black until the kiosk had it back, with one sentence of SDL's for a reason. Three things say it beforehand now.
  - **A probe the display runs itself**, `glass --probe-graphics`: the steps SDL takes, one by one and without drawing, so it runs while a kiosk holds the screen. The screen's card with its kernel driver and its connector, a GBM device on it, every EGL vendor library the system registers loaded by itself, an EGL display for the device, its initialising, and who renders, by the renderer's own name. It prints one line of JSON: whether it works, the step that failed, and why in the loader's own words, which libglvnd keeps to itself when a vendor library is there and will not load. A screen Mesa has no renderer for is drawn on in software, by the processor: that passes and is said. A screen the kernel does not drive through KMS at all, a framebuffer-only one, is said to be drawn on through an X server only.
  - **The kiosk's X server's own word**: its log says whether it draws with the GPU ("glamor X acceleration enabled on ...") or fell back to software ("eglGetDisplay() failed"), and the Manager reads it.
  - **Mesa's parts**, which belong together, and whether they are of one version.
- **A take that could not hold is held back, with the reason.** "Use glass-evo on the screen" asks afresh first, where the screen would be drawn on itself: when the probe fails nothing is turned off, and the Screen tab says what the probe found. The take stays possible at the user's own word, **Try glass-evo on the screen anyway**, for a check that should ever be wrong; a failed try gives the screen back as before. Where glass-evo draws on an X server brought up for it, the probe has no say.
- **The status sheet has a Graphics row** in its Screen section: whether drawing on the screen itself works and who renders (the GPU, or in software), the screen's driver and connector, what the kiosk's X server says of itself, and Mesa's version or the parts that differ. Copy as text and a report carry it, and the journal has a line of it when it changes. Find a problem names graphics that cannot draw as the cause, for a display that dies and for a screen that stays the kiosk's.
- Routes: `GET /api/screen` answers `graphics` and `owner.blocked`; `POST /api/screen/owner` takes `force: true` and may answer `GLASS.MANAGER_OWNER_NO_GRAPHICS` with the reason as `message`.

## [0.8.36] - 2026-10-04

Asked on the forum: what is the difference between "what the player's screen shows" and "the theme alone"?

- **The first choice of "The Face tab and Anymote show" says what it does.** It read "what the player's screen shows", which reads as a copy of the screen, the kiosk's own pages included; the browser views show Glass's theme and never a copy of the kiosk's screens, and the choice only says when glass-evo's clock and controls lie over the theme. It reads "the Glass interface while glass-evo holds the player's screen" now, in English, German and French, and the same on a bundle remote's settings page ("This remote shows"). The line under the choice names "the first choice" and says that the pages are never a copy of the kiosk's screens. Nothing changes in what the choices do, or in the configuration (`follow`, `face`, `theme`; on a remote `follow`, `always`, `off`).

## [0.8.35] - 2026-10-04

From the first real failure the reason of 0.8.28 was read in.

- **Mesa's notes that it has no `drirc` are not quoted as the reason.** A display that died as it started is started again with the graphics libraries' own words on, and what reads as a fault among them joins the reason on the Screen tab. Asked to speak, Mesa notes at every start that it cannot open `/etc/drirc` and `~/.drirc`, a settings file hardly any system has; "No such file or directory" read as a fault, and in the one report that came, those two lines were all the reason added, pointing at a file that does not matter. They are left out (`relaunch.reason`).

## [0.8.34] - 2026-10-04

For a player that gives one cover many addresses: the Squeezelite plugin stamps the address of a Lyrion server's cover with the time of every state it pushes, so each play, pause and change of volume names the same cover anew.

- **The cover on show stays while the same track's next address is fetched.** A cover went dark from the moment its address changed until the picture at the new address had arrived, which was right for a new track and wrong for the same one: the cover blinked at every pause, every change of volume and three seconds into every song. The picture on show is kept now for as long as the track is the same (its place, title, artist and album) and replaced when the next one is there; a new track's cover is waited for with none on show, as before (`intake::cover_to_show`). On the player's screen, on a remote and in the browser views.
- **The Manager's route for the browser views takes the addresses the player reported of late.** It fetched only the one address the player's state names now, so a page asking for the address it was told a moment before, with another state pushed in between, was answered "not found" and showed no cover until the next state. The last eight addresses the player reported are known to the route (`picture.reported`); anything the player did not report is refused as before.

## [0.8.33] - 2026-10-04

Reported by theme makers: the sample rate would not sit under the format icon.

- **The sample rate line is aligned as the theme says.** The line (`playinfo.samplerate.pos`) was always drawn from the left of its box, whatever the theme asked of its texts. PeppyMeter Screensaver placed it in its box as the meter's other texts are placed, by `playinfo.align` or `playinfo.center`, and that is what themes are drawn for: of the 1,554 meters of the collection that show the line, 1,368 centre their texts and give the line a box (`playinfo.samplerate.maxwidth`), so in all of them it stood left of where its maker put it. It is centred or right aligned in its box now as the meter says. A line with no width of its own in a meter that gives its texts one (`playinfo.maxwidth`) is aligned in a box as wide as the widest line expected, "-44.1 kHz 24 bit-" set in its own type, as PeppyMeter Screensaver measured it, and is not cut by that box. New: `playinfo.samplerate.align = left`, `center` or `right` aligns the line by itself, over the meter's word. `playinfo.type.align` is the format icon's and label's own, as before. A line with no box at all starts at its position.
- For a face built against Glass: `plot::Text` and `lead::TextSpec` have one field more, `box_as`, a text whose width is the box where `max_width` is zero; empty for none.

## [0.8.32] - 2026-10-04

Found while reading for 0.8.31: what is fetched to be shown was never let go.

- **The pictures fetched for the display are kept to the newest 48.** A cover arrives with every track, a fanart set with every artist, and none was ever dropped: on a player and on a remote each address left a file in the temp dir's `glass-art` for as long as the system was up, and in the Face tab or Anymote each left its picture in the page's memory for as long as the page was open. A player up for weeks and a tablet on the wall for days grew without bound, and faster with a source that stamps its cover's address with the time, as the Squeezelite plugin does at every state it pushes. Now the art cache keeps its newest 48 files (`prune_art`; a picture taken up again counts as new), and the host's table keeps 48 files in each of the folders that fill track by track, covers with fanart and the track folders' pictures, dropping what was asked for longest ago (`lead::vfs::bound`); the notes of pictures a player does not have are bounded with them. Forty-eight is a whole fanart set, thirty at most, with the covers beside it. What is on show is never dropped, and what is wanted again is fetched again. A theme's own files, fonts and icons are kept as before.

## [0.8.31] - 2026-10-04

Reported from a player of a Lyrion server: the cover showed on Volumio's own page and not in Anymote.

- **A cover is known by its content.** Album art was taken only from a server that called it an image in its `Content-Type`. The Squeezelite plugin hands a Lyrion server's covers on through a proxy of its own on the player, and that proxy passes the bytes with no `Content-Type` at all: a browser's own picture element shows such a cover, and Glass refused it, on the player's screen, on a remote display, and in the Face tab and Anymote, while covers that came by a plain address, a radio station's for one, showed. A picture is told by its first bytes now, as the display has always decoded it: JPEG, PNG, GIF or WebP is taken whatever the server calls it, and what is none of them is refused whatever it is called. In the display (`intake::picture_kind`) and in the Manager's route for the browser views (`manager/picture.js`, which passes the picture on under its own type). On a player whose screen glass-evo holds, the screen follows with the glass-evo built on this release; the Face tab and Anymote need only this Glass.

## [0.8.30] - 2026-10-02

A line of the log that named the wrong file.

- **The launcher names the binary it tried.** When the display's binary does not answer, the launcher said "expected" and then Glass's own path, with the architecture left empty where glass-evo is the display: `.../glass/bin//glass`, a file nobody had tried. It says "tried" now and the binary it ran, glass-evo's or Glass's.

## [0.8.29] - 2026-10-02

Found on an x86 player, by making glass-evo fail there as it had on the Raspberry Pi of the report.

- **A second try is as quick as the first.** The count of starts that died, which sets the wait before the next one, went on across a change of the screen's owner. A first try of "Use glass-evo on the screen" that could not hold gave the screen back in fourteen seconds, as 0.8.27 meant; a second try straight after waited 8, 16 and 32 seconds between its starts, and a third a minute each. The count and the wait begin again now when the screen is handed to glass-evo and when the kiosk gets it back: another display on another screen, of which the deaths before say nothing.

## [0.8.28] - 2026-10-02

From the same report: "SDL error: Can't load EGL/GL library on window creation" does not say what would not load.

- **A display that cannot open the screen says why.** Of a screen it cannot open SDL keeps one sentence, whichever step failed: a library that is not on the player, or the graphics driver refusing the screen's device. Three things tell them apart now. A display that died as it started is started again with the graphics libraries' own words switched on (`EGL_LOG_LEVEL=debug`, `LIBGL_DEBUG=verbose`), so the journal has what Mesa tried and what failed; a first start is as before. The line that says a display did not run, and the reason the Screen tab gives when the screen went back from glass-evo, put the display's last word first and after it what was said before that reads as a fault, each once (`relaunch.reason`); the Screen tab's reason may be 600 characters, from 300. And where the words speak of the graphics libraries, the system's loader is asked for EGL, OpenGL (or OpenGL ES) and the buffer manager, and one it does not know is named with the line that installs it.

## [0.8.27] - 2026-10-02

Reported from a Raspberry Pi 5 with an HDMI panel, where glass-evo could not start.

- **A take that cannot hold gives the screen back in seconds.** A display that dies as it starts is started again after a wait that grows, and that wait was counted from the screensaver's delay everywhere. On a screen that is the display's own the screensaver's delay has no part: the screen's watcher starts the display as soon as it is found gone. So where glass-evo was handed the screen and could not start, its three tries stood the screensaver's delay apart and more, and the screen stayed black for a minute and a half at a delay of thirty seconds before the kiosk had it back. On a screen of the display's own the waits begin at a second now (`relaunch.base`): three failed starts and the screen's return take about ten seconds. A display on a player with no kiosk is tried again after 1, 2, 4 seconds and so on up to a minute; over a kiosk nothing changes.

## [0.8.26] - 2026-10-02

Reported from a player whose meters rotate at random.

- **The fanart slideshow carries on across a change of meter.** The show was made anew whenever the meter on show changed, so with meters rotating, by a timer or with the title, the artist's pictures started again at every change: from the first picture, or from a new random one, with the interval begun again and what was remembered per artist lost. The show is the artist's now, not the meter's: its place among the pictures and the time of its last advance are kept when the meter changes, a meter with no place for fanart rests the show, and the next meter that has one takes it up where it was. The same on a remote display, in the Face tab and in Anymote. On a player whose screen glass-evo holds, the screen follows with the glass-evo built on this release.

## [0.8.25] - 2026-10-02

Found on an x86 player with glass-evo on its screen.

- **A theme's previews are the theme alone.** Where glass-evo held the player's screen, the previews on the Manager's Themes tab were rendered with glass-evo's clock, date and bar of controls over them: the render ran in the display's own environment, which there names glass-evo's binary and the screen as its own. A preview is rendered by Glass's own display now, with no face (`GLASS_BIN` and `GLASS_SCREEN_OURS` are left out of its environment), and a `--snapshot` session takes no face whatever binary runs it. Each preview carries the version that drew it, so after the upgrade the old ones are out of date: **Render missing previews** on the Themes tab, or a theme's Details, renders them again. A package's pictures never carried a face.

## [0.8.24] - 2026-10-02

For a remote display on Android built with a face; nothing changes on the player, or in the app as Glass ships it.

- **The Android app's entry is the display's own.** What the app's `SDL_main` did (the app's storage for the configuration and the cache, landscape, the display run as a remote) lived in the shell crate `glass-android`, where an app built with a face could not reach it. It is `glass::android::enter` now, taking the face the app was built with, or none; Glass's own app calls it with none and is the app it was.
- `remote/README.md`: the bundle exists for Windows (glass-evo 0.1.19) and for Android (glass-evo 0.1.20); on Android both flavours are the one app under the one key, and Android refuses an app built on an older Glass than the one installed.

## [0.8.23] - 2026-10-02

For a remote display on Windows built with a face; nothing changes on the player or on the standalone remote.

- **A face on Windows is given the local time.** The time of day a face is handed (`Wall::now`) was universal time on Windows: the system's zone was read on a player only. Windows itself is asked now (`SystemTimeToTzSpecificLocalTime`, by the zone's own rules for the date), not the C runtime, which reads a `TZ` variable of another system's making in its own way. The zone's name is not read there; its distance from universal time is.
- **The Windows installer installs either flavour and says which**, as the Linux one does since 0.8.21: `glass-evo.exe` in the archive is the bundle and is installed in the standalone's place, under the same name, with the same Start menu entries; `-Check` names the flavour.

## [0.8.22] - 2026-10-02

The remote's settings page, for a remote built with a face; nothing changes on the player or on the standalone remote.

- **A remote says which flavour it is.** A face has a name (`Overlay::name`, none unless the face gives one). A display built with one names it under the page's title ("with glass-evo 0.1.18"), in `GET /api/state` (`face`, null on the standalone remote) and to the player in its `hello` line (`face`, left out by the standalone remote).
- **When the face shows is chosen on the page.** On a remote built with a face the page has "The Glass interface": what the player's screen shows, the Glass interface always, or the theme alone (`face` in the configuration: `follow`, `always`, `off`). The Status says whether it is shown now. The choice applies while the display runs, like every other setting. The standalone remote's page is as it was.

## [0.8.21] - 2026-10-02

The remote's installer and its instructions; nothing changes on the player.

- **A remote comes in two flavours, and the installer says which it installed.** Standalone, from Glass's releases: the player's theme and nothing over it, as before. Bundle, from glass-evo's releases: the same display with the Glass interface in it. The Linux installer installs whichever its archive holds, in the same place under the same name, so one takes the other's place and the settings, the cache and the menu entries stay; it names the flavour, what it shows, that the controls need a touch screen or a mouse, and where the other flavour is. `remote/README.md` opens with the two flavours and a table of what each platform has; the Windows installer says that its archive is the standalone and that Anymote shows the Glass interface in a browser until the bundle is built for Windows.

## [0.8.20] - 2026-10-02

A remote display can carry a face. Nothing changes for the remote Glass ships, which carries none.

- **A remote's sessions take the face the display was built with.** A display built with a face over it (`glass::run_with`, as glass-evo is) lost it when started as a remote: a remote's session was given none. It is handed on now, and a face on a remote has the window as it has a screen of the display's own: it shows its clock while the player stands still, the picture behind it goes black past the countdown as on the player, and a touch beside it does nothing, where a remote without a face plays or pauses on a touch.
- **The remote knows whose the player's screen is, and brings the look.** `GET /api/remote/config` gains `face`: `owner` (`glass-evo` where its face holds the player's screen) and `theme`, the face theme the player's settings name as `name` and `text` (the user's before a shipped one of its name; null where none is named). The remote keeps the text at `faces/<name>/face.txt` in its home, where a face reads its themes, and nothing else there. The configuration's version covers both, so a remote starts its session again when the screen changes hands or the look changes. The face's own settings travelled already, in the meter configuration.
- **When a remote shows its face** is the remote's to say: `face` in its configuration, `follow` (the default: where the player's own screen shows it), `always` or `off`. A remote's log says which it is and why.

## [0.8.19] - 2026-10-02

No change in what is shown; one change in how it is made.

- **The screen and the browser views lay a face over the picture with the same code.** The display's loop and the browser's pipeline each had their own copy of it: when a player standing still goes black, the black picture kept between frames, the copy a face draws on, and when a standing face over a standing picture is not drawn again. It is one piece now, in the `overlay` crate (`stands_black`, `Black`, `Laid`), with its own tests, and both call it, so what a face shows on the player's screen and in the Face tab or Anymote cannot come to differ there. For a face built against Glass: `overlay::Laid` and its companions are new; nothing a face is written against has changed.

## [0.8.18] - 2026-10-02

One fix, for a player whose screen glass-evo took from a running kiosk.

- **The kiosk is left stopped, not failed, and Find a problem does not blame it.** On a player whose image runs its own kiosk (x86), handing the screen to glass-evo stopped the kiosk's unit, whose `startx` leaves with an error when its X server goes: the unit stood as failed for as long as glass-evo held the screen. Find a problem then named it as the cause for "the screen", "the meters never appear" and "the display keeps restarting", and advised turning the Touch Display plugin off and on, with nothing wrong. The take now clears the unit's state once it has stopped it, and the diagnosis takes a failed kiosk for a cause only where the kiosk is meant to run. A player already in that state needs nothing done: the diagnosis is right at once, and the unit's state goes at the next take or restart.

## [0.8.17] - 2026-10-02

One fix, to how a display that cannot start is started again.

- **A display that dies at launch is tried again after a growing wait.** It was started again at the screensaver's own delay for as long as music played: with a delay of one second, a process and two lines in the player's log every second, without end. Each death at launch in a row now doubles the wait (1, 2, 4, 8 seconds and on, with a one-second delay), a minute at most unless the screensaver's delay is longer, and the log line says how many times in a row and when the next attempt comes. A display that ran for ten seconds, left by itself, or was ended by the plugin starts the count again, and so does a glass-evo component installed or put back. The same wait holds for the starts the screen's watcher makes on a screen that is the display's own.

## [0.8.16] - 2026-10-02

One fix, to the installer.

- **The display starts on a player that never had a kiosk.** On a fresh Volumio without the Touch Display plugin the display died at once, every time it was started, with `SDL error: EGL not initialized`. To draw on a screen of its own, with no X server, SDL loads EGL and OpenGL by name; its package does not depend on them, and the installer asked for SDL alone. A player with a kiosk has both through its X server, which is why this went unseen. The installer now brings `libegl1` and `libgl1` with `libsdl2-2.0-0` (about 5 MB), on a new install and on an upgrade, and says so in the install dialog when one of them could not be installed. On an earlier version: `sudo apt-get install -y libegl1 libgl1`.

## [0.8.15] - 2026-10-02

One fix, to a spectrum look laid out for two channels.

- **What plays no longer changes a look's layout.** A look with a dual layout drew as `single` whenever its two channels read alike: through a mono recording its two sides became one area across the box, in the single palette where the theme names only `palette.left` and `palette.right`, and came apart again at the next stereo track. 0.8.3 took silence out of that rule; the rule itself is gone. How many channels a look draws is the theme's to say: a section that asks for a one-channel bank (`channels = 1`) draws one, the two channels' mean; any other draws what its `layout` asks, and a recording alike on both channels shows the same on both sides.

## [0.8.14] - 2026-10-02

One fix, to the strings of the Status sheet.

- **"none" agrees with its row.** Four rows of the Status sheet (the last upgrade, the newest backup, the other plugins, the audio rings) shared one string for "none", and the strings files carried that string twice, so the later one stood for all four: in German "keine" for an upgrade, in French "aucun" for an upgrade and a backup. Each row has its own string now. The check refuses a strings file, or any JSON the plugin ships, in which a key is written twice in one object.

## [0.8.13] - 2026-10-02

One fix, to the Manager's downloads.

- **A download whose connection breaks is made again.** A Glass update, the glass-evo component or a theme pack whose connection was reset part way failed at once with "network", and the button had to be pressed again. Such a download is now made again from its first byte, after 2, 4 and 8 seconds, before the failure is reported; each new attempt is a line in the player's log. Only a broken connection or a failing server (a 5xx answer) is tried again: a file that is not the one its release or the catalog names, or an answer that it is not there, fails as before. Underneath, a connection that broke inside the body was not classed as a network failure by the Manager's own fetch; it is now, like one that breaks before the body.

## [0.8.12] - 2026-10-02

Clock faces in the look panel, for glass-evo 0.1.15.

- **The clock's face is chosen on the Screen tab.** Under Clock: the time in type as before, in 7 segments, in 16 segments, as a flip clock, or as a dial with hands, and for a dial its style (station, numbers, Roman numerals, marks only). Behind "More": how much of an unlit segment shows; a dial's hands, its marks and numerals, its second hand and the disc behind them, each as the face comes or in a colour of the user's; a flip clock's cards. The rows show where the glass-evo installed knows clock faces (0.1.15 or later).
- **The likeness shows a drawn clock as glass-evo draws it.** The panel brings the module the glass-evo component carries for a browser and has it draw the clock alone (`clock_preview`), at the size and in the colours being chosen, before anything is saved: the same code that draws it on the screen. A clock in type is set by the page as before.

## [0.8.11] - 2026-10-02

One change, to where the picture may be placed.

- **A position may be negative.** With the position set by hand, X and Y were taken from 0 up: a theme could be pushed right and down from the screen's corner, never left or up. The display always took a signed position; the Manager's Appearance tab, the plugin's check behind it and the settings page did not. X now runs from -7680 to 7680 and Y from -4320 to 4320 in the Manager (-3840 to 3840 and -2160 to 2160 on the settings page), so a theme larger than the screen, or a tailored one with a margin drawn into it, can be laid where it looks right.

## [0.8.10] - 2026-10-02

The Face tab and Anymote show glass-evo's face, with glass-evo 0.1.14 or later.

- **The views show what the player's screen shows.** Where glass-evo holds the screen, the Face tab and Anymote bring the module the glass-evo component carries, Glass's pipeline with the face over the theme: the clock and the date when the player stands still, the bar and its sheet at a touch, in the look and the sizes chosen for the player, drawn by the same code that draws them on the screen. A touch on the bar acts on the player. The page's own banner about a player standing still is left out there, the clock saying it.
- **What the views show is the user's to choose**, on the Screen tab where a glass-evo that carries its face for a browser is installed: what the player's screen shows (the face under glass-evo, the theme alone under the kiosk; as it comes), the Glass interface always (the face in the browser even while the player's own screen keeps the kiosk: a tablet on Anymote is then a Glass interface by itself), or the theme alone, as before. A page that is open brings the other module when the choice or the screen's owner changes.
- The System tab's installer carries the browser module out of the component, checked against the digest the manifest names; a component that names one and does not hold it, or holds another, is not installed.
- `GET /api/face/module` says which module a page brings and gives the face theme's text; `POST /api/face/views` with `{"mode": "follow" | "face" | "theme"}` sets the choice; `GET /api/screen` says `views`; the feed carries a `views` line when what the pages should carry changes.

## [0.8.9] - 2026-10-02

Groundwork for showing glass-evo's face in the Face tab and Anymote. Nothing changes on a player or in a page yet.

- **The contract of a face is a crate of its own, free of the window.** `Overlay`, `View`, `Cover` and the types a face is written against moved from the display's crate into `crates/overlay`, which builds for a browser as it does for a player; `glass` offers them as before, so a face written against `glass::` reads unchanged. `View` gains `wall`, the time of day where the player is, broken down (`Wall`): the display reads it from the system once a frame, and a face no longer has to ask the system itself.
- **The browser module is a library with room for a face.** `crates/page` is the pipeline the Face tab and Anymote run, as before, and now takes a face over the theme: asked what it covers, drawn on its own copy of the frame, offered every pointer event before the theme's controls, with black behind it once the player has stood still past the countdown, as on a screen of the display's own. `page::exports!` writes the module's raw exports into whichever crate is its root; `glass-face` is that one line, and a module that carries a face is the same line with the face named. Three exports are new: `zone` (the page's minutes east of universal time and the zone's name), `taken` (what a face asked of the player at a frame) and `overlaid`.
- The page tells the module its zone and takes what was asked after every frame; with no face in the module both do nothing.

## [0.8.8] - 2026-10-02

One change, to the look panel of the Manager's Screen tab, for glass-evo 0.1.13.

- **A clock as large as you set it.** glass-evo 0.1.13 draws a clock or a date at the size the user set, whatever it runs over, where it used to set it smaller to keep a margin and the glass's room. The size controls of the clock and the date now reach four times the look's own size (they stopped at two and a half), enough for any clock format to fill the screen; the likeness shows a size of the user's own as set, running over its edges as it will over the screen's, with the glass giving up its room as the words take more; and it fits a size the look comes with as the face now does, in the whole width. This Glass works with glass-evo 0.1.13 or later, and the System tab offers it.

## [0.8.7] - 2026-10-02

One fix, completing 0.8.6, which was published as a test release and not made the latest.

- **A page opened on a player that already stood still is told that the display stays.** 0.8.6 sent the word with the persist period, which starts at a stop or a pause: on a player that had stood still since before the plugin started, after an update for one, no period had ever been sent, and the Face tab and Anymote still said the display had left the screen. The plugin now says it once after its start, whatever the player does, and again when the screen changes hands.

## [0.8.6] - 2026-10-02

One fix, to what the Face tab and Anymote say of a player that stands still.

- **The pages no longer say the display has left the screen where it has not.** Under the kiosk the display leaves the screen when the persist period ends after a stop or a pause, and the Face tab and Anymote say so over the standing picture. On a screen that is the display's own, with glass-evo holding it or with no kiosk at all, the display stays, and the pages told the same story all the same. The line that carries the persist period to a page now says whether the display stays (`stays`), told again when the screen changes hands; the pages then say only that the player is stopped or paused and that the meters move again when it plays. The first of two steps: the pages do not yet show glass-evo's clock and bar.

## [0.8.5] - 2026-10-02

One addition, to how releases reach a player.

- **Test releases.** From the next release on, a release of Glass or of glass-evo is published as a pre-release, tried on the project's own players, and then made the latest; until that last step no player is offered it. The System tab has a switch, "Offer test releases", for a player that wants them at once: with it on, the Manager looks at the repository's last ten releases and offers the newest, a pre-release among them (marked "test release" on the tab), for Glass and for glass-evo alike; with it off, as on every player until someone turns it on, it asks for the latest as before. The choice is looked up the moment it is made. `POST /api/update/test` with `{"test": true}` sets it, `/api/update` and `/api/evo` say `test`, and the status sheet's housekeeping says which releases the player is offered.

## [0.8.4] - 2026-10-02

One fix, to the look panel of the Manager's Screen tab.

- **The likeness shows the clock as large as the screen will, and no larger.** glass-evo sets a line of the idle screen no wider than the picture leaves beside its glass and its margins, the date no taller than a quarter of the picture, and the clock in what the date and the bar leave, never taller than half. The likeness set them at the size asked for, however large: a clock pushed up to the widest ran from edge to edge in the Manager and stood inside its margins on the player. The likeness now makes the same fit (`fitted` and `idleMost` in the look model), again whenever the panel changes size, and its glass keeps the margins the screen's has.

## [0.8.3] - 2026-10-02

One fix, to the analyser while the player stands still.

- **A two-sided look keeps its two sides through silence.** The display takes two channels that read the same for a one-channel analyser and draws them as one, whatever layout the look asks for. Stopped or paused, both channels read nothing, which is the same too: the look fell back to one area in the one-channel palette. Bars showed nothing of it; a waterfall wrote its silent rows across both sides in that palette's lowest colour, the classic palette's green in a look that names only `palette.left` and `palette.right`. Silence now leaves the layout as the look asks. On the player's screen, in the Face tab, in Anymote and on remotes alike; a face built on this Glass has it, which for glass-evo is 0.1.12.

## [0.8.2] - 2026-10-02

The display does less where there is nothing new to show, and the status sheet says more of the player. The figures are a Raspberry Pi 5 at sixty frames a second with a spectrum across the whole screen, glass-evo on the screen; a face built on this Glass has them, which for glass-evo is 0.1.11.

- **A face costs nothing while it draws nothing.** The display made a new copy of the whole picture for a face on every frame, whether the face drew on it or not: megabytes asked of the system sixty times a second. The face is now asked first (`Overlay::covers`), and the copy it draws on is kept from frame to frame. Steady play: 52 percent of a core before, 46.5 after, the same as the display with no face.
- **A picture that stands is not sent again.** Black, a clock that says the same minute, a bar nobody touches: where the same things lie over a picture that did not move, the window is left as it is. A face says so with `Cover::Same`.
- **A player standing still is drawn fifteen times a second.** On a screen that is the display's own, three seconds after the player last played or the screen was last touched, the display slows to fifteen frames a second, and is back at its full rate with the next touch or the next note. Paused with a clock on the screen: 60 percent of a core before, 24 after.
- **Nothing is drawn behind a black screen.**
- **The status sheet's Player section** has the player's memory (all of it, in use, available, and swap in use) and the other plugins installed, each with its version, whether it is on, and whether it puts itself in the audio path. Both are in a report made from "Find a problem", where a board's name said nothing of its memory and a DSP plugin went unseen.

## [0.8.1] - 2026-10-01

On x86 a theme of another size than the screen fills the screen under glass-evo. The plain X server brought up for glass-evo ran no window manager, and it is the window manager that makes a full screen window the size of the screen: the face's window kept the theme's size, so a 1920x1080 theme on a 1280x720 screen was cut off, a smaller one stood small, and "fit the theme to the screen" did nothing. The session now runs the window manager the kiosk's own session runs (openbox). Give the screen back and hand it over again for it to take effect.

## [0.8.0] - 2026-10-01

glass-evo, the Glass interface for the player's own screen, can be got and chosen from the Manager. It is a preview: verified on a Raspberry Pi 5 with a DSI screen and the Touch Display plugin, and on an x86 player; other screens are untried. Nothing changes on a player that does not get it, where the kiosk stays the interface as before.

- **Getting it.** The System tab has glass-evo under Glass's own release: get it, update it, go back to the version before, remove it. The release is read from GitHub, its zip checked against the release's checksum, and this player's binary checked against the component's own list; the version in place is kept for going back. It is removed only while the kiosk owns the screen.
- **Versions that go together.** The two name the least of each other they work with: the component the least Glass, Glass the least glass-evo (0.1.10 for this release). A component outside either is not installed. An upgrade of Glass that needs a newer glass-evo installs that first, and puts it back if the upgrade does not go in.
- **The screen's owner.** On the Screen tab the screen is handed to glass-evo and back. A take turns the kiosk off, with every change recorded, and the way back restores exactly what was changed.
- **On x86 the X server stays.** There the picture may reach the screen through X alone, with no kernel driver for the graphics card. A take stops the kiosk and its browser and brings up a plain X server in their place, with glass-evo as its only client; the way back stops it before the kiosk starts its own. A Raspberry Pi keeps drawing on the screen itself, with no X server at all.
- **No take where there is nothing to draw on.** A player with neither a screen the kernel drives nor an X server is told so, and nothing is turned off.
- **A screen that goes back by itself.** While glass-evo owns the screen the kiosk is off, so the screen returns to the kiosk without being asked when the face cannot hold it: it failed to start three times in a row, its component is gone, or Glass was turned off or removed. An upgrade of Glass keeps the screen. The Screen tab says why it went back.
- **How the screen looks**, the face size and the owner on the status sheet, as 0.7.97 brought them, on a player that has glass-evo.
- **Routes.** `GET /api/evo`, `POST /api/evo/check`, `/api/evo/install`, `/api/evo/rollback`, `/api/evo/remove`; `GET /api/screen` carries how the screen would be held (`owner.mode`, `owner.holdable`) and whether an X server of Glass's own is up (`ownX`).

## [0.7.99] - 2026-10-01

An X server of the display's own. Where the kernel does not drive the screen, the picture comes through an X server; `GLASS_SCREEN_OURS=1` from the launcher tells the display that the X server it draws on is there for it alone, with no kiosk on it. The display then treats that screen as it does one it draws on itself: it never leaves it, shows black after the countdown rather than what lies under it, a touch outside a control does not end it, and it turns the picture itself. Nothing changes under a kiosk's X server.

## [0.7.98] - 2026-10-01

Three faults found on an x86 player with the image's own kiosk.

The one-line installer no longer leaves Glass installed and off. `get-glass.sh` restarted the player's backend as soon as the plugin manager said Glass was enabled, and the manager writes that to its registry a moment later; on a fast player the restart came first and the player came back with Glass installed but not enabled, its Manager unreachable. The installer now waits until the registry on disk says enabled before it restarts, and says so if it never does.

On a player whose image runs its own kiosk (x86, and the products with a built-in screen), the display shows without a restart of the kiosk. There the X server runs as root and admits only root; Glass's install adds the player's own user for every session to come, and the session already running was left out, so the display was refused ("Authorization required") and nothing showed until the kiosk started again or the player was restarted. The install now admits the user to the running session as well.

The display no longer runs with nothing to draw on. On a player with no X server, no Wayland and no KMS/DRM device, the graphics library fell back to a driver that draws to nowhere: the display ran, reported itself as running, and the screen stayed empty. It now stops with "no screen to draw on", which the log and the Manager show; a driver of that kind is still taken when it is asked for by name (`SDL_VIDEODRIVER`).

## [0.7.97] - 2026-10-01

The plugin's side of glass-evo, the Glass interface for the player's own screen. Nothing shows and nothing changes on a player that does not have the glass-evo component; the kiosk stays the player's interface there, as before.

- **The screen's owner.** Where the component is installed, the Manager's Screen tab says who owns the screen, the kiosk or glass-evo, and hands it over and back. A take turns the kiosk's plugins off through the player's own plugin manager, stops the kiosk's units, and records each change with what it was before; the way back restores exactly what the take changed, and only where it is still as the take left it. While glass-evo owns the screen the launcher runs its binary in the display's place.
- **The face size.** Normal, large for a hand at arm's length, or car for a glance while driving.
- **How the screen looks.** A row of looks to choose from, the one that follows the artwork and every face theme, the user's own and those glass-evo ships; a likeness of the player's screen, when nothing plays and while music plays; and the adjustments in plain words, a section each for colours, backgrounds, the clock, the date and the buttons, each saying in a line how it stands. A click on a part of the likeness opens its section. Nothing reaches the player until the save, and only what differs from the look is kept.
- **The status sheet** names the screen's owner, the component and what the last take changed.
- **Routes.** `GET` and `POST /api/face` for the face's settings, `POST /api/screen/owner` for the take and the way back; `GET /api/screen` carries the owner and the face size.

The continuous build also covers the `evo` branch, where the next stages of this work are made.

## [0.7.96] - 2026-10-01

A letter no longer comes out as a grey smear. The outline rasteriser Glass sets its text with miscounts a glyph whose points land exactly on pixel edges, which a pen standing at a quarter or a half of a pixel can bring about: the bold face's w at 25 pixels with the pen three quarters of a pixel across, the w of "The Show Must Go On" in a theme's title, was drawn as a grey block with a faint letter in it, on the player's screen, on remotes and on the Face alike; the regular face's T and backslash did the same at 25 and 50 pixels. Six such cases in four million tried over the built-in faces. Every glyph is now set a 1024th of a pixel to the right of its pen, which nothing sees and which takes the points off the edges; none of the four million is miscounted with it.

For a face over the display: what a face drew is no longer left behind when it stops drawing. The display showed the whole picture while a face drew and went back to showing what the theme changed when it stopped, so the last frame of a bar fading out stayed, faintly, wherever the theme stood still; the frame after is shown whole now. `GLASS_GRAB_AFTER=N` makes the grab aid (`GLASS_GRAB`) wait N frames rather than thirty, to look at a screen later in a run.

## [0.7.95] - 2026-10-01

A face is handed its own settings. Every `face.<name>` key of the display's configuration reaches a face drawn over the display through its view, by name and as written, the writer's backslash before a `#` taken off so a colour arrives as `#rrggbb`; the display reads none of them but the size, and their meaning is the face's, so a new setting of glass-evo needs no change in Glass. The library surface a face is built on also carries the renderer's picture reading, scaling and blur, for a face that takes its colours from the cover and frosts what lies under its glass. Nothing changes for the display itself.

## [0.7.94] - 2026-10-01

Make a report. Whatever Find a problem's checks say, a report can follow, so a finding that does not settle the matter is where a report begins rather than where the page ends. Glass logs in full while the problem is reproduced, the display starting again so that its own lines are full too; when it has happened you say in a line what you did and what you saw, and the player's system log goes out through Volumio's own submitter, the call the player's dev page makes: the kernel's and the player's journal with Glass's lines of those minutes among them, the configuration and the network details, passwords left out, filed under the Glass version, the symptom and your line. The report holds your words, the minutes it was reproduced in by the player's clock, the log's link, what the checks found and the status sheet. Two ways to hand it over: Open a GitHub issue, for a defect, with the report in the issue where a link can carry it and on the clipboard either way; Copy for the forum, for a question or anything else. Nothing is sent before Start is pressed and the page says what goes where.

The log level is put back by the plugin, not the page: when the report is made, on Cancel, after ten minutes, and at the next start when the backend went down in between, which is how some problems are reproduced; a capture under way is picked up by a page opened later. A change of the log level is written to disk at once. Where the log cannot be sent, a player with no way out, the report says so and the log file is offered as a download to attach. `GET /api/diagnose/capture` says where a capture stands; `POST /api/diagnose/capture` with a symptom starts one, `.../finish` with the text makes the report, `.../cancel` ends it; `GET /api/diagnose/log` downloads a log that stayed on the player.

## [0.7.93] - 2026-10-01

Find a problem. The Status tab has a guided diagnosis: it asks what is wrong, nine symptoms taken from the Troubleshooting page (the meters never appear, they show but do not move, the display dies or keeps restarting, touch or the controls, the picture's turn and place, pictures missing, remote displays and the Face, slowness, something else), and runs the checks the Manager can run itself over what it already knows: the status sheet, the screen's facts, the release state, and Glass's lines in the journal since the backend started. Each check stands for one known cause, among them a player that is not playing, a display set to no screen of its own, a kiosk that failed or is on its way, a display that died and why, the audio tap out of the sound path, a source playing below the tap, interactive controls off, no touch panel, a failed calibration, a portrait panel not turned, remotes not served or not receiving, a frame rate the display had to lower. A finding is a likely cause, something worth knowing, or a thing checked and found right, in that order, with a button to the tab where it is set. Copy as text carries the findings with the sheet. `GET /api/diagnose` lists the symptoms and `POST /api/diagnose` with one returns the findings.

## [0.7.92] - 2026-10-01

The status sheet carries the screen whole. The Status tab's Screen section now says what the display draws on and through which renderer, whose the screen is, the kiosk service, the X server and the kiosk's plugins with the Touch Display plugin's angle, the screen's rotation and pointer, the touch mapping and its calibration, the panels with their native sizes, the touch panels, mice and keyboards with their event nodes, and the backlights; Copy as text carries all of it into a report. These facts are read for the sheet on show only, so the page's start costs what it did. The Screen tab keeps what it acts on: what the display draws on, whose the screen is, and its controls with the suggestion beside them, with a button to the sheet for the rest; the list of what the player has and its Look again button are gone from there. `GET /api/screen` names the renderer in `now.display.renderer`.

For those who build Glass: `scripts/check.sh` lints the plugin's scripts, the browser module and the pages' inline scripts for a name nothing defines, with one pinned ESLint fetched for the run.

## [0.7.91] - 2026-10-01

Theme previews render again on a player whose log level is below Info. The Manager learned which pictures a preview render had made from the display's own lines on its output, and those lines are held back below Info, so such a player rendered every theme and was told there were no pictures, at every upgrade that made the previews stale; reported from the community after 0.7.90. The pictures the render wrote are read from their folder now, shown in the display's order where it says one, else the theme's.

## [0.7.90] - 2026-09-30

A screen save goes through again. 0.7.89 read the face size of an unset key as the word "undefined", and its save path, which keeps the size as it stands unless one is given, then refused every save of rotation or pointer on the Screen tab; the size is read in one place now, normal unless the key says large or car. Also the Save row of the screen settings stood alone while the kiosk held the screen, its layout rule outranking the hidden flag; the flag outranks every display rule now.

## [0.7.89] - 2026-09-30

The turn stays the screen's own. With a rotation set for a panel the display draws on itself, the display applied the same turn under X too, on top of the turn the X server already makes, and the theme came out turned twice; since 0.7.83 that was the state of any player with a rotation kept and the kiosk back on. The rotation applies only where the display draws on the screen itself now; under X it is 0, as the Screen page always said.

A face size, for glass-evo. One key in the display's configuration, `face.size`, normal, large or car, that the display hands to a face as a scale, 1, 1.4 or 2, so a face draws its controls and its clock for a hand at arm's length or for a glance while driving; `GET` and `POST /api/screen` carry it as `faceSize`. The display itself draws nothing differently.

## [0.7.88] - 2026-09-30

A track inside a cue sheet finds its folder's pictures. Volumio names such a track `cue://<path>@<track>`, and both the display and the Manager took anything with a scheme for a stream with no folder, so a theme's folder pictures, back.jpg among them, never showed for CUE albums; reported from the community with a CUE + FLAC test. The sheet's folder is the track's now, on the player and for remote displays alike. Also: the watcher restarts a kiosk unit only for a failure that happened after the display stepped aside, not for one left from before.

## [0.7.87] - 2026-09-30

The display can carry a face. This is the library surface glass-evo is built on, and nothing changes for the display itself: `glass::run_with` takes an `Overlay`, drawn over the picture after the theme, offered every touch before the theme's controls, and sending the commands it hands back the way the theme's buttons go; `expose::ui` gives a face its primitives: a fill with an alpha, a blit with an alpha, a line of text in the theme's fonts. With no face, which is every player today, the loop is as it was.

## [0.7.86] - 2026-09-30

The screen watcher, lighter. It read the kiosk unit's two facts with two processes at every tick; one `systemctl show` answers both, and answers for a unit in any state. It ticks every two seconds only while the display draws on the screen itself, where it must step aside fast, and every five seconds otherwise.

## [0.7.85] - 2026-09-30

No launch against an X server that is closing. When the kiosk went, the display could be started twice on X in the second before the fact said the screen was free, each try failing with "x11 not available" in the log. A display lost to an X server closing under it, and the moment the screen turns free, both hold launches for three seconds; the watcher then brings the display up where it belongs.

## [0.7.84] - 2026-09-30

The kiosk's plugin counts by its running state. Volumio keeps a plugin's enabled flag and its running status apart: the flag set on its own brings nothing until the next boot, and 0.7.83 read the flag, so a flag set without a start left the screen dark for a kiosk that was not coming. The fact now takes the Touch Display or Display Configuration plugin as bringing the kiosk when it is started or starting; the flag alone counts only in the first two minutes after Glass starts, when plugins come up one after another at boot.

## [0.7.83] - 2026-09-30

The screen by fact, and the kiosk always first. Since 0.7.74 the Screen tab offered "Drawn by: the screen itself" and told users to turn the Touch Display plugin off to get it. That could leave a player with a screensaver and no interface, and the kiosk is the interface, at times the only way into the player. The choice is gone. The plugin reads the fact at every start and every two seconds: an X server up, the kiosk unit running, starting or enabled at boot, the Touch Display or the Display Configuration plugin on, a panel connected. While the kiosk runs or is on its way, Glass draws on X as a screensaver and shows no screen controls. Only when no kiosk uses the screen at all does Glass draw on the screen itself, stay on it, and offer rotation, pointer and touch; and the moment the kiosk comes back, the display steps aside, starting the kiosk again if it failed against the display. The Screen tab says what the display draws on now and why. A driver key set through the old choice goes back to Auto.

## [0.7.82] - 2026-09-30

The calibration judges each touch against the map made from the others. A single touch that missed its target was spread over every sample by the fit from all five, so a miss of a tenth of the panel left a worst error under the tolerance and the map was kept. Each touch is now also held against the map fitted from the other four, where its own miss shows in full, and that miss must be inside the tolerance too; a refused calibration reports it.

## [0.7.81] - 2026-09-30

The touch calibration reads only the touches it asked for. A finger lifted before the targets appeared, a tap to see whether the display stays, say, was kept and paired with the first target, so every sample sat one target off, the map came out wrong with an error in the hundreds of pixels, and the display took it anyway. The display now keeps lifts only while the targets are on the screen, and a map whose worst miss is past a twentieth of the screen's diagonal is refused: the Screen tab says so with the error, and the mapping in force stays.

## [0.7.80] - 2026-09-30

Two reports from the community. The settings page's "Fit to screen" switch could turn the fit off but never on: the page did not send the switch with its section, so a save read it as off; it is sent now. A rotation of one meter, a theme with one, or one chosen from the list, with a change interval set, loaded that same meter again at every interval, a visible reload; the display now moves on only to a meter that is not the one on show, and a rotation of one stays put.

## [0.7.79] - 2026-09-30

Touch set right, and a screen that is never empty. A finger's share of the panel now goes through a matrix before it becomes a pixel, `touch.matrix`, so a panel whose touch frame is swapped, mirrored, offset or scaled against the picture is set right without X. The Screen tab's Touch section offers three ways: as the panel reports, swap or mirror switches, or calibrated: the display shows five targets on the screen, one touch each, computes the map with the least error, keeps it and uses it at once, and the tab says the worst error left or why it could not fit. When the display draws through KMS/DRM the screen is Glass's alone, so it never lands on the console: the display is started with the plugin and again whenever it is found gone, it stays on the screen with the player stopped, black after the countdown, and a touch outside a control does nothing there.

## [0.7.78] - 2026-09-30

The Screen tab. The Manager reads what the player has for a screen from the kernel and the system when the tab opens: the panels and their native sizes, with a portrait panel named as such; the touch panels, mice and keyboards, an HDMI remote told apart from a mouse; the backlights; and who holds the screen, the kiosk, the Touch Display or Display Configuration plugin, an X server. From that it suggests the rotation and the pointer. The settings moved here from the System tab and gained the pointer: shown, hidden, or Auto, which shows it with a mouse and hides it with a touch panel alone, resolved by the plugin from what the player has, at every save and at every start. `screen.pointer` and `screen.pointer.shown` are the keys. The probe's parsers are tested on texts captured from a player.

## [0.7.77] - 2026-09-30

Touch on a screen with no X server. The display took its taps from the mouse events SDL makes of a finger, and on KMS/DRM none reach it, so every touch counted as a bare touch and the display left. A finger now arrives as a finger, its place a share of the window turned back the same way as the picture, and the mouse SDL makes of a touch is dropped once a finger has been seen as one, so a touch counts once under X and once on KMS/DRM. A real mouse counts as before.

## [0.7.76] - 2026-09-30

The browser face tells the truth when the player stops. The persist countdown the player's screen shows after a stop or a pause now shows on the Face and on Anymote too: the plugin pushes the period as a line beside the file the display reads, and the engine counts it down on the page's own wall clock, which the page now hands it, so a theme's clocks are true there as well. When the period ends and the player's display has left the screen, the page says so in a banner over the picture, stopped or paused, until the player plays again. The red last ten seconds of a track, drawn by the engine from the position, reach the browser face now that its position is right.

## [0.7.75] - 2026-09-30

A Face, an Anymote page or a display that attached while a track played showed it as just begun, until a pause or a play brought it in line: the plugin replayed the player's state as Volumio had last pushed it, with the position of that moment. The kept state is now stamped when it arrives, and a replay hands out the position moved on by the time since, no further than the track's end.

## [0.7.74] - 2026-09-30

The screen without X. Two settings the display reads, `screen.driver` (`auto`, `x11`, `wayland`, `kmsdrm`) and `screen.rotation` (0, 90, 180, 270), set on a Screen panel of the Manager's System tab: with `kmsdrm` the display draws through the kernel's KMS/DRM directly, with no X server and no kiosk browser on the device, and turns the picture and touch by the rotation, the same angle the Touch Display plugin uses, for panels that are portrait by nature. The panel refuses KMS/DRM while the kiosk holds the screen. Both settings default to what the display did before, so nothing changes for a player that does not choose them. `GLASS_GRAB=PATH` writes the window's pixels, as shown, to a PNG after the first frames, so a screen with no X server can be checked from a terminal. Measured on a Pi 5 with the same theme and music: 903 MB used with the kiosk browser and X, 609 MB with the display alone on KMS/DRM.

## [0.7.73] - 2026-09-30

The theme collection and the fonts repository carry Glass's name: the Manager's Catalog reads `glass_templates`, and the package fetches its fonts from `glass_fonts`. Players on earlier releases keep working, since GitHub serves the old names as well.

## [0.7.72] - 2026-09-29

A cut theme's disc and reels turn about the right point: `vinyl.center` and the reels' centres are points on the screen and take the letterbox offset like the pictures' positions, where the cutter had scaled them alone, so a disc could be drawn twice, once at its place and once about the wrong centre. A theme's `screen.bgr`, which the engine puts at the screen's top left whatever the meter's place, is set on a canvas of the new size at the offset instead of scaled alone, so it stays under the theme.

## [0.7.71] - 2026-09-29

Package says what it is doing. The job row counts the meters shown as the display reports each snapshot, with a bar and the seconds to go, the theme's card shows "Packaging…" or "Cutting…" in place of the button while its job runs, and a finished package keeps a Download link in its row beside the download that starts on its own.

## [0.7.70] - 2026-09-29

Tailor and Package on the Manager's Themes tab. Tailor cuts a copy of a theme to another screen size on the player, the theme on show's size offered first, with the choice to stretch to the screen's shape instead of keeping the theme's, and installs the copy beside the original with its previews drawn. Package makes the theme's catalogue zip with a preview of every meter and hands it to the browser when it is ready. Both run as jobs the tab follows.

## [0.7.69] - 2026-09-29

A theme named by its whole path keeps its size. The screen size came from the folder setting as written, so a theme given as a path, as `--package` and `--tailor` give one, fell back to 800x480 and the package's preview showed the meters cropped. The size now comes from the last part of the path.

## [0.7.68] - 2026-09-29

The package. `glass --package --theme FOLDER|NAME --out DIR` writes a theme as the catalogue takes it: the display snapshots every meter headless, for `--settle` seconds each, tiles them into one `preview.png` in the theme's own width, and writes `DIR/<name>.zip` with the theme, its spectrum twin and the preview in the collection's layout, ready for a pull request or the Manager's upload. `--tailor` with `--package` cuts first and packages the cut. A theme given by its own path brings its spectrum twin from beside it, as a cut lays one out.

## [0.7.67] - 2026-09-29

The cutter. `glass --tailor WIDTHxHEIGHT --theme FOLDER --out DIR` writes a copy of a theme and its spectrum twin at another size: every position, size, length and font size in the two text files scaled by a table that classifies each key the parser reads, with a test that holds the parser to it; every picture resampled; comments, order and unknown keys kept and the unknown named. One scale factor keeps the theme's shape, centred, with `--stretch` for the screen's shape instead; `--from WxH` gives the size of a theme whose folder name does not. A creator shrinks a 4K theme to check it on a smaller screen, or lifts a small one, and works on the differences.

## [0.7.66] - 2026-09-29

A theme removed stays removed. The install brought PeppyMeter Screensaver's themes and the four bundled ones into Glass's folder at every install and upgrade, without overwriting, so a theme removed from Glass's folder came back at the next upgrade while the old plugin's folder still held it. Both are copied once now, when Glass's theme folder is first made. The Manager's System tab shows, while the old plugin's folder still holds themes, how many and how much space, and offers to wipe its two theme trees behind a confirmation; nothing else of that folder is touched.

## [0.7.65] - 2026-09-29

The fitted theme can be placed. Fit and position are two settings now: `position.fit = True` scales the theme to the screen with its shape kept, and `position.type` says where it goes, centred or with its top left at `position.x`, `position.y`, fitted or not; `position.type = fit` from 0.7.64 still reads as fitted and centred. The plugin's settings page has a Fit to screen switch above Meter Position, and the Manager's Appearance tab gains a Display section at its top with the same controls, applied at once. The window draws the fitted frame into a rectangle of its own and maps touches through it.

## [0.7.64] - 2026-09-29

A theme of another size fits the player's screen. `position.type = fit`, the third choice of the settings page's Meter Position, scales the theme to the screen with its shape kept and centres it, so every size in the catalogue can show on any player; touches land on the theme's controls as before. The scale is the window's own, as a remote display fits a theme, and costs the player nothing on the software path beyond what a remote pays.

## [0.7.63] - 2026-09-29

Two analyser keys close the last of the evo looks. `blend = add` makes the box's own drawing add its colour to what is under it within the box instead of covering it, so overlapping channels, a trail's wake or a glow's halo bloom and saturate as in evo's prism; the box still sits on the theme as its alpha says. `dot.hold = True` sits each dot of the dots style at the band's held peak and lets it fall with it, evo's peak constellation, with no separate peak mark. The fanart interval's help on the plugin's settings page says the seconds count from the last change and that a new track moves the picture on as well.

## [0.7.62] - 2026-09-29

The Catalog installs a theme whose zip moved on since the index was fetched. A download is checked against the index as kept on the player; when the catalogue had been updated since, the install failed with "response larger than allowed" or a size mismatch. The Manager now fetches the index again and downloads once more against the entry as it stands, and the Catalog tab refreshes an index older than ten minutes on its own.

The radial look costs less: each channel's ring is walked from its base circle to the frame's furthest tip instead of every pixel of the circle, and an angle's band comes from a table built once per layout.

## [0.7.61] - 2026-09-29

The fanart slideshow keeps its interval. The check that moves the picture on ran only when the player pushed a state, so a picture changed at a track change, a pause or a volume step and not every interval; the display now gives the slideshow the player's artist and track once a second between states, and the interval, the order and the transition run as set.

## [0.7.60] - 2026-09-29

The Face shows the next track. The plugin pushes the player's queue down its channel, `{"kind":"queue","items":[...]}` on connect and on every change, and a display takes the track after the playing one and the queue's length from it; the Face, which cannot ask the player itself, had nothing to draw in a theme's next-track rows. The player's own display and remotes read the same line, so a reordered queue moves their next line at once, and a display asks the player for the queue only while it has not been given one.

## [0.7.59] - 2026-09-29

A meter shows several spectrum boxes. `spectrum.name` takes a comma list of sections, one box each in that order, `spectrum.size` for all of them or `spectrum.2.size`, `spectrum.3.size` and so on for a box of its own size. A spectrum section says which channel it draws with `channel = left`, `right` or `mean` when the analyser's layout is `single`, so a classic layout with a face per channel takes a spectrum per face, and the Manager measures two channels when a section asks for one.

## [0.7.58] - 2026-09-29

The Manager removes any theme its Themes tab lists. A folder whose name has no underscore, `1280x400` for one, was listed but refused with "The selected theme cannot be removed"; the removal now accepts every folder the tab shows, hidden ones aside, and counts them the same way when it keeps the last theme.

## [0.7.57] - 2026-09-29

A graph's line, its ribbon width and its glow keep their width across the line on a slope: the column's span grows by the slope's secant, so a steep run reads as wide as a flat one instead of thinning to a thread.

## [0.7.56] - 2026-09-29

Effects that work across the analyser's styles, the organic and atmosphere looks of the evo framework as keys: `trail` keeps a fading wake of the last frame under the new one; `bar.glow` puts a soft halo behind each bar and `bar.fade` dims a bar at its base and brightens it at its tip; `sparkle` throws specks above loud bars; `line.width.max` makes a graph's line a ribbon whose width follows the level and `line.glow` a soft band around it; `echo` draws a ghost of the levels that follows them slowly, a mark per bar or a line of its own on a graph.

## [0.7.55] - 2026-09-29

Two more analyser styles. `style = dots` draws a disc per band at its level, `dot.size` pixels across, the peaks as smaller discs. `style = waterfall` draws a spectrogram: each frame's levels become a row of colour at the base of the box, the palette by level, or the band's colour at the level's opacity by index, and the rows move away `waterfall.speed` rows a frame towards the far edge, or from the far edge towards the base with `waterfall.reverse`; the box keeps as many frames as it has rows. Both take the layouts, the mirror and the onset flash.

## [0.7.54] - 2026-09-29

The analyser answers onsets, a band group rising after quiet as the bank hears it: `onset = flash` brightens that group's bars towards `onset.color` and fades them back, `pulse` grows every bar by up to three tenths and settles it back, `ring` sends a line from the base to the top of the box, a ring out from the base circle in the radial look, fading as it goes. `onset.decay` says how long, `onset.strength` how much, `onset.groups` which of sub-bass, bass, mid and high fire it. This look is Glass's own.

## [0.7.53] - 2026-09-29

The analyser's graph style: `style = graph` joins the band levels into a line across the box, the area under it filled at `fill.alpha` in the palette and the line drawn `line.width` pixels thick; `peaks.line` joins the peaks into a line of their own. Scales: `scale.x` labels the frequencies in a strip under the bars (`note.labels` names the notes instead), `scale.y` labels the decibels at the left with faint lines across, both in the theme's regular font at `scale.size` in `scale.color`. The radial look costs half of what it did: a pixel outside a channel's ring is passed over before its band is worked out.

## [0.7.52] - 2026-09-29

The analyser's radial look: `radial = True` draws the bands round a circle instead of along a baseline, the bars growing out from a base circle of `radius` (a share of the box's radius, 0.3 unless said) to the rim, or, with `radial.invert`, in from the rim towards the centre. `spin` turns the whole picture, in revolutions a minute, clockwise for positive values. The layouts follow: `dual-vertical` puts the left channel outside the base circle and the right inside it, `dual-horizontal` gives each channel half the circle, `dual-combined` lays them over each other; `mirror` runs the bands over half the turn and back. The palettes, colour modes, peaks, `bar.space` and `alpha` apply as before; LEDs, luminance, outlines, rounding and the reflection do not, as in audioMotion. A frame of 256 bands on two channels costs what the other looks do.

## [0.7.51] - 2026-09-28

The analyser's rounded and outlined bars cost what plain bars do: the straight body of a bar is drawn as rectangles and only the rows the corners and the end lines touch are drawn one by one, on the same whole-pixel edges, so a meter of outlined bars that took a whole core of a Raspberry Pi 5 at 60 frames a second takes a fraction of it. A button with three pictures or more shows one per state of its action, in the order its indicator uses: repeat off, all, single and infinity; mute off, muted and zero; random off and on; play, pause, stop and toggle by the play state, stop, pause, play. Two pictures keep their meaning, rest and active. The onset bits the bank works out reach the ring and the wire, and one-bit audio is flagged on the wire, as the contract says. `volume.value.font` is loaded and used. A `single` layout over a stereo bank draws the mean of the two channels. The manager serves a track's pictures only from the folder of the track the player reports.

## [0.7.50] - 2026-09-28

Two keys for a theme's strip: `playinfo.type.label = samplerate` puts the sample rate line beside the format's icon as one centred unit, and `fanart.scale = cover` (`folderlayer.N.scale` too) fills a box keeping the picture's shape, the middle cut out.

## [0.7.49] - 2026-09-28

The analyser draws its bars straight into the frame from a palette lookup, forty times cheaper than the shapes of 0.7.48: a dense look of 256 bands on two channels costs a couple of milliseconds a frame instead of a whole core. Its level range now defaults to -60 to 0 dB, the bank's own scale, where a full-scale sine reads 0 dB in its band. A theme may write the volume as a number beside its gauge with `volume.value.pos`.

## [0.7.48] - 2026-09-28

The analyser: a spectrum section with `style = bars` is drawn as anti-aliased bars from a palette, with peaks that hold and fall or fade, in one of four channel layouts (single, dual-vertical, dual-horizontal, dual-combined), mirrored, reflected, as LEDs, as full-height luminance bars, as outlines, rounded, with each bar's opacity its level, coloured along the bar, by its place or by its level, over a background of any alpha, weighted by the A, B, C, D or ITU-R 468 curve, on a decibel or a linear scale over any frequency range. The keys follow audioMotion-analyzer's controls, name for name with the same defaults, so a configuration ports across; ten palettes ship by name and a theme writes its own as stops. A development reference theme in the catalog, `1280x720_glass_analyser`, shows four looks with the cover, a fanart slot, the track texts and time, the progress and volume sliders and the buttons, for authors to start from.

## [0.7.47] - 2026-09-28

The spectrum measured as a bank, stereo from the tap to every display. The tap runs an overlapped FFT, a window of up to 16384 samples every 1024, and projects it onto the bands a theme asks for, up to 256 per channel over 20 Hz to 20 kHz on a log, mel or linear scale, with a peak hold per band and an onset per band group; the analyser is the `bank` crate, a port of the evo framework's terminus analyser under its own Apache-2.0 licence. A spectrum theme says what it wants with `bins`, `channels`, `scale` and `window` in its sections; the plugin writes the demand of the theme on show beside the rings and the tap follows it within a second. Themes of the previous engine keep their look: their bars are regrouped from the bank on the old logarithmic mapping. The ring is version 2 and the wire protocol 2, carrying the bank per channel and its hold in place of the raw spectrum of the channels' average; remotes upgrade together with their player. An audio process that still runs the previous tap keeps its meters: its ring is read and its raw spectrum projected onto the bank until the process restarts. The ALSA key `fft_size` is accepted and no longer read.

## [0.7.46] - 2026-09-28

The face draws the pictures: the album art, the artist fanart with its slideshow, and the pictures a theme takes from the track's folder, the record and the reels included. The module lists what it wants, the page fetches each picture through the manager and hands it in, or says the manager has none, and the manager fetches only what the player itself reports for the playing track. Underneath, every picture a scene names is decoded and kept by one type in the raster crate, shared by the display and the module, so the two cannot drift again. The SVG icons are drawn without the text engine, which the format icons never used: the display, the remotes and the browser module are smaller for it.

## [0.7.45] - 2026-09-28

The face draws the track's type icon. The browser module brought the icons and found the right one, then painted the label in its place: the display's icon decoding was in the display binary alone. It is now a type in the raster crate the display and the module share, so the Face tab and Anymote show the same icon the player's screen does, in the theme's colour.

## [0.7.44] - 2026-09-28

A button with an active look, asked for by a theme author: `button.<name>.image = rest.png, active.png` draws the second picture while the button is active, which its action decides (play, pause and stop by the player's state, toggle while playing, mute, random and repeat while on) or while a finger is on it (next, previous, meter.next, meter.previous, dismiss), on the player's screen, on remotes and in the browser alike. On Anymote the first tap anywhere takes the screen, and Escape is respected. Anymote introduces itself as any remote, a remote from anywhere.

## [0.7.43] - 2026-09-28

The Status tab as a system sheet: sections for the player, the screen, the audio path, the themes, the network and remotes, the face and Anymote, and the housekeeping, with Volumio's version, the board, the build the zip carries, the screen's size beside the theme's, whether the tap heads the ALSA chain, the last upgrade, the newest backup and the last three warnings or errors from the journal, so a screenshot or its text answers a support question in one go. "Copy as text" puts the sheet on the clipboard; the addresses, with the manager's and Anymote's links in their address form, stay hidden until "Reveal addresses". The face keeps the player's state across a page refresh: lines that arrive before the module is up are kept for it, and a new page gets what the plugin holds even before any push; the face starts on the meter the player's own display shows.

## [0.7.42] - 2026-09-28

The face takes a finger, and Anymote. A tap or a drag on the theme's controls in the browser acts on the player as on its own screen: the same regions, margins, taps and drags, moved out of the display binary into a crate the display, the remotes and the browser module share; the manager runs what the page sends. Anymote, any remote, a remote from anywhere, is the face on a page of its own, `/anymote` on the manager's port, filling the window with a full-screen button, and a web manifest so a phone or a tablet keeps it on the home screen as a full-screen app. A configuration that rotates puts its first meter on show until the player says which; the player's state carries across a change of meter.

## [0.7.41] - 2026-09-28

The face in a browser, the first cut. The Manager's Face tab draws the player's meters live: the display's pipeline compiled to WebAssembly, fed the same configuration, theme, fonts and icons a remote display brings and the same frames the remotes receive, so a phone or a tablet on the network watches what the player's screen shows, following the theme and the meter as they change, full screen on a button. The theme is kept in the browser by checksum and fetched again only when it changes. The frames daemon serves its datagrams to browser pages as an event stream on a local socket and runs whenever the plugin does, the port only while remote displays are served; the manager proxies the stream and adds the player's state. Underneath, the input crates read files and the clock through the host where a target has none, and the remote's hop conditioning and configuration rewriting are shared with the module.

## [0.7.40] - 2026-09-28

Controls under a finger. Every control's touch region is at least 48 pixels on each axis, centred on what is drawn, so a thin bar or a small light answers to a finger a little off it; a tap is tested against the drawn boxes first, then the nearest grown one, and a bar reaches half a margin past both ends so 0 and 100 can be hit; `touch.margin` in a meter tunes it, 0 keeps the drawn boxes. A finger down on the volume or progress bar drags it: the knob follows the finger, the volume goes to the player as it moves and the seek when the finger lifts.

## [0.7.39] - 2026-09-28

Interactive controls, the first step of the face. A tap on a theme's play state, mute, shuffle or repeat indicator acts on the player, a tap on its volume or progress bar sets the volume or seeks to where the tap lands, and a theme draws buttons of its own with `button.<name>.pos`, `size` or `image`, and `action` (toggle, play, pause, stop, next, previous, meter.next, meter.previous, mute, random, repeat, dismiss). A meter says it is meant for fingers with `interactive = True`, or has buttons; the display's setting, on the settings page and the Manager's System tab, takes the theme's word, or turns the controls on or off for every theme. A tap outside a control does what the touch settings say, as before. Remotes act the same way through the channel; their settings follow the player's.

## [0.7.38] - 2026-09-28

Car Dash by the sun. Beside the two times, the switch can follow sunrise and sunset, reckoned by the player itself for the place of its time zone, read from the system's zone table, or for a latitude and longitude of your own; minutes after sunset and before sunrise on top, and the two times standing in on a day without either. Nothing is fetched from the network.

## [0.7.37] - 2026-09-28

Car Dash: two themes by the clock. On the Manager's Themes tab, a day theme from one time and a night theme from another; the player puts the right one on show at those times and after a start, from its own clock, with no scheduler outside the plugin. Remotes that follow the player follow the switch. For a screen in a car, or a dark theme for the evening in a room.

## [0.7.36] - 2026-09-27

A full screen remote can be set up from the machine it covers. Escape now leaves full screen and keeps the remote showing in a window, so its settings page can be used in a browser beside it; F takes the screen again; Q quits, as Escape did before. The page has the same two buttons under Display, for a touch screen. The change is for the run; the Display setting says what the next start takes.

## [0.7.35] - 2026-09-27

The remote's page says when the remote is gone. A button pressed after the remote stopped (Escape or Q closes its window) or after its page moved used to show the browser's own words, "NetworkError when attempting to fetch resource"; the page now says the remote did not answer and asks for it to be started again and the page reloaded, in the banner and in the toast.

## [0.7.34] - 2026-09-27

The Linux archives of the display are small again. Since 0.7.20 they carried the Android build's leavings from the same checkout, 80 to 97 MB in place of 4 to 5; the archive now takes the display, the tap, the remote installer and its README by name, and the release fails on an archive above 16 MB.

## [0.7.33] - 2026-09-27

The remote's status screen, the one that says where the settings page is or what it waits for, is set in a face of the machine's own, Roboto on Android and the system's sans elsewhere, in place of the bitmap face. On Android the first-run screen names the device's real address for its page, read from the interface list, where it said localhost.

## [0.7.32] - 2026-09-27

The remote's page rounds out its settings. The configuration downloads as a file and a downloaded one uploads and applies at once, so a remote's settings move to another machine. The log level of the remote is set on the page and applies at once, over the environment's. A spectrum decay of the remote's own lets the bars fall by at most a share of their height per frame, as Peppy Remote's decay rate did; off, the bars show as the player sends them.

## [0.7.31] - 2026-09-27

Themes from the remote's own machine. A remote's page takes a themes folder on that machine, a disk of its own or a share mounted there (theme folders, or a `templates` folder with `templates_spectrum` beside it, as the player's data folder is laid out), reads it, and a player's theme choice can be one of those themes with the same meter selection as an own theme of the player's; nothing is brought from the player for it but the fonts and icons. The Display section chooses the screen the window opens on, on a machine with more than one.

## [0.7.30] - 2026-09-27

A fuller Status tab: the theme folders with how many themes and spectrum twins each holds, the face each text style is set in and how many fonts were uploaded, whether the themes are editable over the network share, the artist fanart settings with the artists cached, and the performance profile with its frame rate, the governor and the board.

## [0.7.29] - 2026-09-27

Glass keeps its themes in its own folder. A player that took its themes over from PeppyMeter Screensaver in place, and still read them from that plugin's folder under Internal Storage, has them copied into Glass's folder at the plugin's start, once, and its configuration pointed there; the old folder is left exactly as it was, for a return to that plugin. The installer copies too and no longer moves a preserved folder. The share panel and the guide name Glass's folders only.

## [0.7.28] - 2026-09-27

Text sits where the Python engine set it. A font size is the em in pixels, as FreeType sizes a face for pygame, and the baseline sits the face's ascent below the line's top, rounded up to a whole pixel; the line is ascent to descent high. The raster had taken the size as the face's ascent-to-descent height, which is the em for Lato and DSEG7 but 1.227 em for PeppyFont, so text set in the built-in faces was drawn smaller and higher than the same theme under PeppyMeter. A character taken from the fallback face is set at the same em as the text.

## [0.7.27] - 2026-09-27

Fonts of your own. The Manager's Appearance tab takes a font file, TrueType or OpenType, and keeps it on the player, and each text style, light, regular, bold, italic and the clock, is set in a face of your choice: one of the built-in multi-script faces, one of the player's own fonts (Volumio's Lato), or one you uploaded. A remote brings uploaded fonts from its player with the other fonts and sets its text the same way. In the meter configuration a style's `font.<style>` value is now `builtin`, a file name under `font.path`, or the path of an uploaded font; an older configuration's `use.system.fonts` is read once and folded into those values. The one switch of 0.7.25 became the per-style choice.

## [0.7.26] - 2026-09-27

Themes can be edited in place from a computer on the network again. Volumio shares its Internal Storage folder, where the theme folders live, and a switch on the Manager's System tab, "Let computers on the network edit the themes", makes every theme folder writable over that share, now and for themes installed later; off, the folders go back to the player's own permissions and can be read over the share but not changed. The old plugin had this switch and it had not come across; the setting a player took over from it applies.

## [0.7.25] - 2026-09-27

Text in every script again. The plugin carries the whole PeppyFont set once more, Light, Regular, Bold and Italic, multi-script faces that cover Latin, Cyrillic, Greek, Arabic, Hebrew, Thai, the Indic scripts and the Chinese, Japanese and Korean ones, and the display follows the rule the configuration always had: with `use.system.fonts` false, the default, the light, regular, bold and italic styles are set in PeppyFont; true keeps the fonts `font.path`, `font.light`, `font.regular` and `font.bold` name, Volumio's Lato on a player. A switch on the settings page's Theme section sets it. Since 0.5.0 only the italic face had shipped and the rule had gone unread, so a title in Chinese, Japanese or Korean lost its glyphs in three of the four styles. New with it: a fallback face consulted glyph by glyph, so a line that mixes scripts, a Latin artist with a Japanese title, or a theme's own font that lacks a character, is set whole, the missing glyphs taken from PeppyFont Regular. The three weights are fetched at packaging from the peppy_fonts repository at a pinned commit and checked by digest; a remote brings them from its player like the other fonts.

## [0.7.24] - 2026-09-27

Artist fanart shows on remotes. A remote asked the player for the artist's pictures and fetched them, but kept them under hashed names with no telling extension, and the loader the fanart slot uses chose its decoder by the file's name, so the pictures never appeared; album art took another loader and did. The loader now reads the format from the bytes, on every platform.

## [0.7.23] - 2026-09-27

The first signed release. 0.7.22 signed its binary and then refused its own signature: the check ran on a Linux runner without Microsoft's root certificates, so the chain could not be walked there, and the release was not published. The check now looks for what the runner can see, a signature issued by Microsoft's public code signing authority and a timestamp, and leaves the chain to Windows.

## [0.7.22] - 2026-09-27

The Windows binary and its installer scripts are signed. `glass.exe`, `install.ps1` and `uninstall.ps1` carry an Authenticode signature issued through Azure Artifact Signing under Microsoft's public root and timestamped, so Windows knows the publisher: SmartScreen does not ask, and Smart App Control lets the program run. The file's Properties show the signature on its Digital Signatures tab.

## [0.7.21] - 2026-09-27

The release workflow finds the Android NDK on the runner; 0.7.20's release did not build, so this is the first release that carries the Android app.

## [0.7.20] - 2026-09-27

Glass runs as a remote display on Android. The release carries `glass-<version>-android.apk`: the display as a library inside SDL's Android activity, run as a remote, landscape, the screen kept on, with a Wi-Fi multicast lock so players' announcements arrive. The first start shows the settings page's address on the screen, as on the other platforms; the page is reached from a browser on the phone at `http://127.0.0.1:5583/` or from any machine on the network. The configuration and what is brought from players live in the app's own storage, and the display's lines go to the system log under the tag `glass`. The display's entry point is now a library function, `glass::run`, that the `glass` binary and the Android shell (`bins/glass-android`, `libmain.so`) both call. `scripts/ship-android.sh` builds SDL2 for Android from the SDL source, pinned by checksum, the display for arm64, arm and x86_64 with cargo-ndk, and the app with Gradle; `scripts/android/Dockerfile` is the image with the Android SDK, NDK and emulator for a machine without them.

## [0.7.19] - 2026-09-27

On Windows the display is a windowed program: no console window opens behind the meters when a Start menu entry starts it. Started from a terminal, it attaches to that terminal's console first, so its lines still arrive there, and `glass.exe --help` still answers. The executable carries an icon, the remote's, which Explorer, the taskbar and the Start menu entries show, and a version block that the file's Properties show; both are compiled with windres from the cross build.

## [0.7.18] - 2026-09-27

The remote opens its window on Windows. The display opened a window only when the `DISPLAY` variable named an X11 display, which Windows does not have, so a remote there ran its session, synced the theme and followed the player, and showed nothing; a window now opens on Windows and macOS whenever `--headless` is not given, and on Linux when `DISPLAY` or `WAYLAND_DISPLAY` is set.

## [0.7.17] - 2026-09-27

A remote's settings page works again. Since 0.7.13 its script had not parsed (a parenthesis left open in the Frames row of the status), and a browser runs all of a script or none, so the page showed its form but read nothing, and finding players, adding one and Apply did nothing; the project's checks now parse the scripts of the remote's page and the manager's page. The page also says when it cannot read the remote's state, in a banner at the top with the reason, and tries again every five seconds. The remote says every request its page receives at the verbose level (`page: POST /api/player from 127.0.0.1:52140`), so a report from a machine where the page does nothing tells whether the requests arrive. The Windows installer removes the mark of the web from what it copies, so SmartScreen does not ask about the Start menu entries, and says that Windows Defender Firewall's question about private networks is to be answered yes, since players announce themselves with a broadcast; the wiki's Remotes page has the same, with what Smart App Control does to an unsigned program.

## [0.7.16] - 2026-09-27

The Windows installer finds the display in the release archive. `install.ps1` looked for `glass.exe` under `bin\windows-x64`, the layout of a checkout that ran the cross build, while the archive holds it under `bin`, so an install from the archive stopped with "glass.exe is missing"; it now takes either layout, and `-Check` only says where the files would come from, which the project's checks run against both layouts.

## [0.7.15] - 2026-09-27

Glass runs as a remote display on Windows. The release carries `glass-<version>-windows-x64.zip` with `glass.exe`, the `SDL2.dll` it loads and an installer (`remote\windows\install.ps1`) that puts both under the user's programs folder and two entries in the Start menu, Glass Remote and Glass Remote Settings, with `-Startup` for a display that starts with the session; `uninstall.ps1` takes them out. The configuration lives at `%APPDATA%\glass-remote\config.json` and what is brought from players under `%LOCALAPPDATA%\glass-remote`. The build is a cross-compilation with MinGW-w64 (`scripts/ship-windows.sh`, and `scripts/windows/Dockerfile` for a machine without MinGW) against the SDL project's MinGW package, pinned by checksum; the tap's FIFO, relay, ring and measuring thread, the player's side, are left out of the Windows binary, which shows a player's meters as a remote only.

## [0.7.14] - 2026-09-27

Text on a remote is set in the player's fonts again, and the format icon is drawn. The player's web fonts, the ones its configuration's `font.path` names, are served by the manager as assets with checksums (`/api/remote/asset/webfont/<name>`), and a remote brings them into its `webfonts` folder. Since 0.7.0 the remote had asked the player's web server for them by path and been given the web application's page instead, so the three files it kept were not fonts and its text fell back to the plugin's font. Volumio's own format icons (`mp3`, `flac`, `wav` and the rest, beside its web application) are listed with the plugin's own and served the same way, so a remote has every icon the player has; before, only the plugin's few were brought.

## [0.7.13] - 2026-09-27

The display governs its own frame rate. When frames keep overrunning their period with every painter at work, the rate steps down a ladder, 60, 45, 30, 20, 15, so a theme too heavy for the player runs smoothly at a lower rate instead of stuttering at the set one; the display says so in the journal and tells the plugin with the meter on show, the Status tab and the Performance panel say "lowered to", and a remote's page shows the rate it draws at. A step back up is tried after two minutes, and the wait doubles each time the theme proves too heavy again; every meter starts over at the set rate. A switch on the Performance panel turns it off, for a rate that must be exact; a rate asked for on the command line is exact too. `GLASS_BENCH_DELAY_MS` in the display's environment adds that many milliseconds to every frame's painting, to watch the painters grow and the governor step down on any machine.

## [0.7.12] - 2026-09-27

`glass --dev`, with or without `--remote`, opens a window at the theme's exact size, unfitted, with a title bar that names the theme and the meter on show and follows the meter as it changes, the pointer visible and Escape to close: a window to move about a desktop while a theme or a remote is reviewed. Nothing is written to the configuration; the remote's page keeps saying what the display would be without the switch.

## [0.7.11] - 2026-09-27

The manager has a System tab, before Remotes, for what acts on the player: Glass releases (upgrade and rollback), the performance profile and the logging settings with the log viewer. The Status tab is a picture of the player and nothing else. The header's release badge opens the System tab.

## [0.7.10] - 2026-09-27

Logging and performance profiles, on the Manager's Status tab. What Glass writes to the player's journal is set by a level, errors only, warnings (the default), info, verbose or trace, and at the two finest levels by targets: the audio path, the channel, the display, remotes, themes, artwork, the manager and upgrades, settings. The display's and the frames daemon's lines now reach the journal as they are written and follow the same level from their next start; before, the display's lines were kept until it left and then dropped. The panel shows the last three hundred Glass lines and downloads the last thousand as a file for a report. A performance profile sets the frame rate, the rotation quality and the transitions together: Full, Standard, Light, Minimal, or Auto, which reads the board (a Raspberry Pi 5, 4, 3 or Zero 2 W, or a PC) and picks the row for it; a value changed by hand on the settings page makes the profile Custom. An upgrade now waits until the player's plugin registry shows Glass enabled before it restarts the backend, and sets it when it does not, so an upgrade cannot leave the plugin installed and off.

## [0.7.9] - 2026-09-27

A remote shows the pictures a theme takes from the playing track's folder: folder layers, a record or reel picture from the album. The player's manager serves one picture from the track's folder on request, under the same rule the display applies on the player (the folder under `/mnt`, a plain picture name), and the remote brings the first candidate the player has into its cache home in the background, once per track folder, so a track change costs the remote no frame.

## [0.7.8] - 2026-09-27

One line installs Glass on a player: `get-glass.sh`, fetched with curl and run as the player's user, downloads the latest release (or the one named), hands it to the player's own plugin manager over its socket, enables the plugin and restarts the backend, so the command line tool's staging step, which fails when the zip sits in the folder, is not part of the way in. The damage boxes a frame paints are merged in the order of their geometry, so the same scene always paints the same boxes; they were merged in the order of their steps' keys, which carry picture identities and differ from run to run, and one order of a test scene painted a few pixels over the test's bound.

## [0.7.7] - 2026-09-27

A remote that follows the player shows the meter the player shows. The player's own display tells the plugin which meter it moves to, the plugin passes it to every remote and to a remote that connects, and a following remote switches to that meter instead of rolling its own; "Show the same meter as the player" on the remote's page, on by default, turns it off for a remote that should keep its own rotation. The Status tab names the meter on show.

## [0.7.6] - 2026-09-26

A remote keeps moving across a track change. The frames daemon numbered its datagrams with the ring's own hop count, which starts again with every stream, so after a track change that opened a new stream the remote took the new packets for old ones and dropped them until the count passed the old stream's; the player's own display, reading the ring directly, never saw it. The daemon numbers its datagrams itself now, and the remote also takes a packet whose stamp from the player is later than the last, whatever its number, so it moves with a daemon of an earlier release too.

## [0.7.5] - 2026-09-26

A remote that follows the player follows its whole configuration: a change of the meter selection, the rotation or any other value of the player's meter configuration starts the remote's session again with it, not only a change of theme; and the player sends its configuration to every display that connects to the channel, so a change made while a remote was away is taken up when it returns. The wiki is rewritten around a Quick Start, with Settings, Themes, Meters Reference, Spectrum, Catalog, Backups, Artwork, Troubleshooting and Logging pages, screenshots and diagrams. Names of the development machines, private addresses, dashes and other glyphs are gone from the code's fixtures, the plugin's strings and the pages.

## [0.7.4] - 2026-09-26

A remote's needles and bars move as the player's own do. The frames daemon put the ring's running frame count on the wire, where the field holds the frames in the hop and is sixteen bits wide, so every packet after the first second claimed 65535 frames and the remote's meter decay let the needles fall to each new peak at once. The daemon now sends the frames in the hop, and the remote times its decay by the player's stamps on the packets, which spans a dropped datagram and holds against a daemon of an earlier release. A frame of silence from the daemon is taken as a stop, so the needles fall the way they fall on the player.

## [0.7.3] - 2026-09-26

A remote display is set up on a page of its own, served by the same `glass` binary on port 5583 while it runs: the players it knows (found on the network or typed, one on show), the theme (the player's, followed as it changes, or one of the player's themes kept as the remote's own with its own meter rotation), the window (full screen with the theme fitted to the screen, a window, or a frameless one at a fixed place), the frame rate and a gain for this remote's needles and bars. A change applies while the display runs: the session starts again in the same process and the window stays up. `glass --remote` alone runs as the page says, and a first start shows the page's address on the screen; `--settings` opens the page in a browser, of a remote already running or of the one it starts. The manager's Remotes tab links to each remote's page. The release archives carry `remote/linux/`: an installer with the two desktop entries, "Glass Remote" and "Glass Remote Settings", an icon, and a user service that keeps the display running with the session. The ship script now refuses a binary that needs a glibc newer than Volumio's 2.36: the browser-opening switch had reached, through the standard library's process spawn, a symbol of glibc 2.39 that the player's loader refused, and the switch now spawns through `posix_spawnp` directly.

## [0.7.2] - 2026-09-26

The status tab says whether remote displays are served, on which ports, how many receive frames, and any problem the daemon or the channel reported.

## [0.7.1] - 2026-09-26

Serving remote displays is off until the manager's Remotes tab turns it on, and the three ports are set there, pre-filled with 5580, 5581 and 5579 and checked against each other and the manager's port; a change applies at once, and a port something else holds is reported on the tab. A player with no screen of its own says so in the display setting ("no screen of its own, remote displays only"): it opens no window and serves the remotes, PeppyMeter's server mode. A remote named by hand asks the player's manager for the ports first (`--manager-port` when the manager's port was moved), so moved ports work without a beacon.

## [0.7.0] - 2026-09-26

Remote displays: Glass on another machine shows a player's meters with the player's theme, fonts and icons, drawn by the same pipeline. `glass --remote <player>` (or `discover`) brings the player's configuration, the theme on show, the fonts and the format icons into a home of its own from the manager, each file kept by checksum; subscribes to the player's frames, which `glass-serve` on the player sends over UDP from the tap's ring, one datagram per hop with the peaks and RMS exact and the spectrum in quarter-decibel steps; hears the player over the channel on TCP and says who it is; starts itself again when the player's theme changes; and plays or pauses the player on a touch. The plugin starts the frames daemon, serves the channel over TCP, announces the player with a beacon, and shows the remotes on the manager's Remotes tab. The wire is documented on the wiki's Remotes page. The old peppy_remote is not fed: it ran the Python engine on the remote, and this is its replacement.

## [0.6.11] - 2026-09-26

The measured line reads a ring stamped a hair ahead of the manager's own clock reading as live, the display's own rule; 0.6.10 could call a playing source unmeasured for that.

## [0.6.10] - 2026-09-26

The status tab says whether what plays is measured: while the player reports play, a live ring under `/dev/shm` means the source's stream passes through the tap, and none means it plays below the tap and is heard but not measured. Each ring is listed with its stream and whether it is live or how long it has been quiet.

## [0.6.9] - 2026-09-26

Soloist Connect plays again with Glass running. 0.6.8 sent Soloist to `plug:spotify`, a `plug` put straight on the tap, and libasound's parameter negotiation there ends with an empty interval and aborts Soloist's daemon the moment it plays. Soloist stays on the player's own device, `plug:volumio`, where the tap sits and measures it. What 0.6.8 set out to fix stays fixed another way: Glass nudges Soloist after its own rewrite of the ALSA file and after every later rewrite the player makes as plugins start, and Soloist restarts its daemon only when the device it runs with differs from what the file now says, so a device sampled while the file was half written is corrected within seconds.

## [0.6.8] - 2026-09-26

Soloist Connect meters again after a backend start. Soloist chooses its ALSA device when its daemon starts, from the ALSA file as it stands; at a backend start that file is written in stages, and a device read too early (`softvolume`) sits below the tap, so Soloist's stream was heard but never measured until its plugin was restarted. With its metering flag on and a `pcm.spotify` in the file, Soloist opens `plug:spotify`, which is the tap. Glass now says metering is on after every rewrite of the ALSA file, and off when it is uninstalled; 0.5.10 had said off when it retired the old side outputs, which the tap made wrong. Soloist restarts its daemon only when the device it runs with differs.

## [0.6.7] - 2026-09-26

The settings backups an upgrade or rollback writes on its own are kept to the newest five, pruned after each one is written and when the manager starts; they are marked in their manifest, and the ones earlier releases named `before-<version>` count too. Named backups are never touched.

## [0.6.6] - 2026-09-26

"Open the manager here" opens the manager in this window, inside Volumio's own page with its title bar and way back, instead of a new tab; on the player's own display a new tab had no way to close. Volumio's interface opens every link button in a new tab, so the button now goes through the one button type the interface navigates in place. Inside Volumio's page the manager's inputs take the kiosk's on-screen keyboard, the way the radio plugin's page does.

## [0.6.5] - 2026-09-26

The settings page sets the manager's port and address. A new port is taken at once, the manager moves and the buttons follow; a port something else holds is refused with a message and the old one stays, and a manager that finds its port taken at start says so. The address is what the buttons and the status page name: empty is the player's name with `.local`, or an IP address or host name for networks where `.local` names do not resolve.

## [0.6.4] - 2026-09-26

A settings backup downloads from the manager as a zip, and a zip uploads as a backup: its manifest and files are checked the way a restore checks them before it lands, under its own name or a numbered one when taken. Settings move from one player to another this way.

## [0.6.3] - 2026-09-26

The restart after an upgrade is handed to systemd as one restart job, which it carries out on its own. The stop-then-start of 0.6.1 and 0.6.2 was issued from inside the player's service, and the stop took the process waiting to start it again with it, so the backend stayed down until started by hand. A player that upgraded to 0.6.2 that way needs one `volumio vstart`; from 0.6.3 on the backend comes back by itself. The kept-plugin zip writer no longer leaves an error listener behind per drained write.

## [0.6.2] - 2026-09-26

The manager looks for a new release on its own, a minute after it starts and once a day after, and says so in its header on every tab; the header's notice opens the status tab where the upgrade is. A job left in `restarting` for minutes no longer blocks another upgrade.

## [0.6.1] - 2026-09-26

Glass upgrades itself from the manager's status tab. The latest release is read from GitHub, at most once a day unless asked; when it is newer, one press downloads its plugin zip, checks it against the digest the release carries, writes a settings backup, keeps the installed plugin as a zip for going back, snapshots the meter and spectrum configurations, hands the zip to the player's own plugin manager (which replaces the plugin and runs its install script, keeping the settings), puts the configurations back, and restarts the player's backend so the new code loads. The page follows the job, waits for the new version to answer, and reloads. The kept version goes back the same way. `node --test` covers the version order, the release parsing and the zip writer.

## [0.6.0] - 2026-09-26

The Glass Manager: a web application the plugin serves on its own port (5582, `managerPort`) for everything that manages the display rather than operates it, opened from the settings page in the same window or a tab of its own. Installed themes are shown with previews the display draws itself, every meter of a theme rendered headless and kept until the theme's meters file or the plugin changes; a theme is put on show, its meter rotation set (all at random, a list, or one, on a timer or with the title), or removed. The theme catalog from peppy_templates is fetched with its ETag and browsed by size, kind and state; an install downloads the zip, checks its size and SHA-256 against the catalog, unpacks the folders the catalog names into the meter and spectrum trees through a staging directory that replaces a folder whole, and remembers the checksum so a changed zip shows as an update. A theme zip uploaded from the browser installs the same way, in any of the layouts the catalog holds. The artist fanart settings, the settings backups and a status page (display, player, channel, audio rings, catalog, storage) are the manager's too. The settings page keeps what operates the display and no longer holds the fanart controls, the remove control or the backup sections. The plugin reads zips itself, with no unzip in the path. Restoring a settings backup works again: since the share-access option left, the restore called a helper that no longer existed and every restore failed. `glass --thumb WIDTH` writes a thumbnail beside each snapshot.

## [0.5.13] - 2026-09-26

The tap asks its PCM how many frames stand between the last one written and the sound, from its measuring thread, and places every hop from that; the buffer-and-period estimate remains the fallback when the PCM cannot say. A player that keeps its buffer anywhere between a period and full, as one reading from a pipe does, now meters in step with the sound rather than within a period of it.

## [0.5.12] - 2026-09-26

Hops keep their cadence. When a player writes ahead of the sound, as one does while it fills its buffer or reads from a pipe, each hop now falls due no sooner than one hop after the last, so the ring fills evenly instead of in pairs; and a stream's first frames are timed from an empty buffer, so the meters start with the sound instead of a buffer's length behind it.

## [0.5.11] - 2026-09-26

The meters move as the audio does again. A player that writes a whole period at a time (MPD for local files, NAS and DLNA, the radio's aplay) handed the tap five or six hops in a burst every eighth of a second, and the display, reading the latest hop each frame, saw only one of them; with a half-second buffer the hops also ran ahead of what was heard. The tap's measuring thread now places every hop in time, from when its transfer arrived and the buffer and period the player asked for, and puts it into the ring when its audio plays. One-bit audio is measured a hop at a time too. The relay holds two thirds of a second of stereo at 384 kHz.

## [0.5.10] - 2026-09-26

The plugin sheds what the tap made redundant. The audio selection (modular alsa or DSD native) and the Spotify, Soloist, USB DAC, AirPlay and DSP switches are gone from the settings page and the configuration: every source meters through the tap on the main path, bit-perfect. The MPD side output and its include, the copies mounted over MPD's and AirPlay's configuration templates, Spotify's own PCM and Soloist's metering device are taken back once on the first start after the upgrade, so Spotify, AirPlay and Soloist play to `volumio` again, and on uninstall. The Dummy and Loopback cards are no longer loaded, and the display starts for every service that plays. The ALSA template no longer varies with the settings.

## [0.5.9] - 2026-09-26

Meters for every source, bit-perfect. The tap is an ALSA PCM plugin now (`type glasstap`), at the head of the Glass section for every source: the stream passes through it byte for byte in the format the player and the output agreed, so PCM, DoP and native DSD stay bit-perfect, and it is measured on the way, linear audio for peak, RMS and spectrum, one-bit audio by density. The audio thread only copies and hands the samples across a lock-free relay; a thread of the tap's own measures and publishes. FM and DAB, Tidal Connect, Bluetooth and anything else that plays through `volumio` meter as MPD, Spotify and AirPlay did, in both audio selections and on x64 as on the Pi; the MPD side output is off and the loopback card unused. `scripts/tap_exact.sh` plays raw frames of each format through the tap into a file and proves the bytes; CI runs it. Ring files carry a writer number after the process id.

## [0.5.8] - 2026-09-26

The guard holds. When Glass refuses to start because PeppyMeter Screensaver is enabled, it disables itself, so the two are never both enabled at the next start and the ALSA chain is built without Glass until the switch is made. Glass starts after PeppyMeter Screensaver at boot, so when both are found enabled the transition release steps aside and Glass runs. The guard's messages name PeppyMeter Screensaver where they said Glass, and the German and French files carry their own words where they carried English. PeppyMeter Screensaver 3.5.0, its transition release, mirrors the guard.

## [0.5.7] - 2026-09-26

The channel. The plugin serves a local socket with the player's state and the infinity playback flag, pushed as they change, and takes commands for the player back. The display reads its state from the channel when the plugin runs it, so a track change shows at once and the player is no longer asked once a second; without a channel it asks the player as before. Infinity playback shows on the repeat indicator's fourth state, or on the shuffle indicator's third. The wiki's Contracts page has the lines.

## [0.5.6] - 2026-09-26

The cross builds survive a restored CI cache, which keeps the links of the unpacked sysroot and drops the files behind them: the ship script looks for each target's SDL and ALSA library at its own path and unpacks it again when the file is gone, and the tap's build script runs again when the library it links appears, changes or goes.

## [0.5.5] - 2026-09-26

The chain names the tap. The ALSA contribution puts `glasstap` on the meter PCMs, the display reads the tap's ring instead of the two pipes, and nothing of peppyalsa is left: no library in the package, no pipes made or held by the plugin, no peppy names in the PCMs or the MPD side output, which is `mpd_glass` now and is rewritten on the first start after this release. The meter keeps its fall and the spectrum its bins and smoothing, made in the display from the raw measurements. `tapdump` stays as the way to look at the tap.

## [0.5.4] - 2026-09-26

The release and CI workflows check out the peppyalsa builds the plugin still carries, run the scripts as executables, and use the actions' Node 24 releases; the packaging refuses to make a zip without the ALSA scope for an architecture.

## [0.5.3] - 2026-09-26

The cross builds in CI get the C library headers of each target, which the TLS dependency's C sources need.

## [0.5.2] - 2026-09-26

The workshop. The toolchain is pinned in `rust-toolchain.toml`, the workspace shares one set of lints, the code is formatted by rustfmt and clean under clippy with warnings denied, and `scripts/check.sh` runs formatting, lints, tests and documentation the way CI does. GitHub Actions runs that check and the cross builds on every push, and publishes the plugin zip and per-architecture archives of the display and the tap on every version tag, with the changelog section as the notes. `scripts/package.sh` uses npm when the machine has it and a container otherwise.

## [0.5.1] - 2026-09-26

The audio tap. `glasstap` is an ALSA scope of Glass's own: loaded by the audio player's ALSA chain in place of peppyalsa, it measures the stream a hop at a time, the peak and RMS of each channel and the magnitude spectrum of each channel through a 2048-point window by default, and publishes them into a shared ring under `/dev/shm`, one file per writing process, which the display reads at its own frame rate without anything blocking the player. DSD over PCM is measured by bit density as before. When the configuration names them, the tap also writes the two FIFOs peppyalsa wrote, so both can run side by side; in this release the chain still names peppyalsa and the tap ships beside it. `tapdump` prints what the live ring says. The `tap` crate holds the ring contract, the measurements and their tests.

The display binaries, the tap library and `tapdump` are no longer committed; `scripts/ship.sh` builds them and the plugin zip carries them.

## [0.5.0] - 2026-09-26

Glass is a Volumio plugin. The `plugin` directory holds it and `scripts/package.sh` builds the zip Volumio installs, with the display binaries, the ALSA scope and the node modules. The plugin keeps the audio path up, starts the display after the screensaver timeout while music plays, keeps it up through a pause for the persist time, and serves the settings page, the artist fanart cascade and the settings backups. Glass replaces PeppyMeter Screensaver: the installer refuses while that plugin is enabled, the plugin refuses to start while it is enabled and offers to disable it, and themes and settings are taken over from an installed or a preserved PeppyMeter Screensaver. The bundled themes are the PeppyMeter and PeppySpectrum defaults.

The display reads its configuration from the plugin's home, `GLASS_HOME`, by default `/data/plugins/user_interface/glass`: `config/meter.txt` and `config/spectrum.txt`, with `fonts` and `format-icons` beside them. The run contract's files are `/tmp/glass_running`, `/tmp/glass_dismiss` and `/tmp/glass_persist`, the dismiss marker's variable `GLASS_DISMISS_FILE`, the fade lock `glass_fade_lock`, and the fanart endpoint `glass_artistfanart`.

## [0.4.28] - 2026-09-25

Less memory. Font files are mapped rather than read, so a face costs the pages its glyphs touch and a file named by several styles is mapped once; a turned picture not shown for ten seconds is let go and the turned pictures share 16 MB; the meter foreground keeps only the pixels of its opaque spans. On a Pi 5 the Thorens turntable's resident set went from 125 MB to 87 MB. With `GLASS_PROFILE=1` Glass says what each store holds.

## [0.4.27] - 2026-09-25

Only what changed is painted. A frame's drawing steps are keyed, the boxes of the steps that differ from the last frame's are the only part of the canvas repainted, and only those boxes are uploaded to the window's texture; a frame with nothing changed is not uploaded at all. The result is pixel for pixel the frame a whole repaint gives. A turning picture's box is measured from where it has pixels, so a round record or reel in a square picture claims a box its own size. The profile line says how much of the frame was painted and in how many boxes.

## [0.4.26] - 2026-09-25

A frame is planned, then painted. The drawing steps of a frame are laid out first as read-only operations, and the canvas is painted in row bands that several threads share. By default a frame takes from one thread up to one a core as it needs: painting that overruns its share of the period gets another thread, painting that would fit in half the period with one fewer gives it back. `--threads N` fixes the count. Lines set in type for the type area and the gauges are kept between frames. The turned pictures kept for needles and the tonearm share a byte budget. The screen and face pictures are dropped once the base is composed. Glass says which SDL renderer draws the window at start.

Fixed: the glow of a picture indicator was composed onto black and darkened its surroundings.

## [0.4.25] - 2026-09-25

Fixed: a picture kept turned (a needle or the tonearm) keeps the alpha of its soft edges. The kept copy was composed onto black, so a tonearm with a translucent glow or shadow drew a black surface around the arm since 0.4.23, and needles with soft edges carried a dark fringe since 0.4.20.

## [0.4.24] - 2026-09-25

Fixed: the spectrum theme is taken from the folder that carries the meter theme's own name, falling back to the spectrum configuration's `spectrum.folder`. A meter shown through `--theme`, or before the player has mirrored a theme change into the spectrum configuration, drew no spectrum.

## [0.4.23] - 2026-09-25

Turning pictures cost less. A turned picture visits only the span each frame row covers; records, reels, turning art and knobs take the nearest texel in fixed point, as the engine's plain rotation does, while needles and the tonearm keep bilinear sampling; the tonearm is kept turned per half degree like the needles. On the Pi 5 the Pioneer Gold turntable went from 55 to 25 percent of one core at 30 frames a second and holds 60 frames a second at 41 percent. `--fps N` stands in for `frame.rate` for one run.

## [0.4.22] - 2026-09-25

Theme review. `--list` prints every installed theme with its meters. `--theme FOLDER`, `--meter NAME|random|a,b,c` and `--interval SECONDS` stand in for the installed configuration's theme, meter and rotation without changing the player's files. `--snapshot DIR` shows each meter of the theme, or of the `--meter` list, for `--settle` seconds (default 4) and writes `DIR/<theme>/<meter>.png` before moving on, with or without a window. `--output` writes PNG when the name ends in `.png`.

## [0.4.21] - 2026-09-25

The plugin's run contract. When a window is open the player stands up the run flag `/tmp/peppyrunning` and leaves, fading out when it faded in, within half a second of the plugin removing it, taking the flag down as it goes. With `exit.on.touch` or `stop.display.on.touch`, a lifted finger or mouse button ends the player, writing the marker named in `PEPPY_USER_DISMISS_FILE` first when the run flag still stands, so the plugin re-arms its timeout instead of restarting. `position.type` other than `center` puts the frame's top left at `position.x`, `position.y`; the pointer is hidden. `plugin/run_glass.sh` names the dismiss marker as the engine's launcher does.

## [0.4.20] - 2026-09-25

Performance. The screen picture and meter face are composed once per meter and copied into a frame buffer that is kept between frames; rendered text lines are kept per position until the text, style, size, colour or font changes; needle sprites are kept turned per half degree, so a holding or slowly moving needle costs one plain blit; the meter foreground blends only the opaque span of each row; the window keeps one streaming texture instead of making one per frame. On a Raspberry Pi 5 with a 32-bit system at 1280 by 720 and 30 frames a second, the player's CPU share fell from about 36 percent to about 10 percent of one core. `GLASS_PROFILE=1` prints, every 60 frames, how long the poll, the step, each stage of the raster and the upload take.

## [0.4.19] - 2026-09-25

Start and stop. With `start.animation` the first frame fades in from `transition.color` over `transition.duration` seconds at `transition.opacity`, unless `transition.type` is `none`; every later meter of a rotation fades in the same way; a fade lock file shared with the player's engine keeps two starts within the fade time from fading twice. When the window closes after a fade in, the frame fades out before the player exits. After every start the levels and spectrum bars rise to their values over 0.7 seconds in ten steps, as the engine raises its full scale.

## [0.4.18] - 2026-09-25

Indicators, under `config.extend`. `mute.*`, `shuffle.*`, `repeat.*` and `playstate.*` show a state as an LED (`*.led` size, `*.led.shape` circle or rect, `*.led.color` one triple per state) or as one picture per state (`*.icon`), with an optional glow (`*.led.glow` or `*.icon.glow` radius, `.intensity`, `.color` per state) blurred behind them; a state past the look's last takes the last. Mute is off, muted, or zero volume; shuffle follows random; repeat is off, all, single, with a fourth state for infinity when the look has one; play state is stop, pause, play. `volume.*` and `progress.*` are gauges in the styles `numeric`, `slider` (a rounded bar, or a picture tip on a track with an optional fill tail), `knob` (a picture turned between two angles) and `arc` (a solid ring sector), with markers (`progress.marker.N.*`, picture or label at a percentage) and a head picture that moves with the value. The progress bar draws `progress.border` in `progress.border.color`. The player's controls (volume, mute, random, repeat, repeat single) come with the state.

## [0.4.17] - 2026-09-25

Cassettes. `reel.left.*` and `reel.right.*` (a theme picture or `album,theme` to prefer a file from the track's folder, scaled to the theme reel's size, with `center`) turn at `reel.rotation.speed` while the player plays or a stop is only a transition, in `reel.direction` (the meter's, else the player's, default counter-clockwise). Under `rotation.quality = custom` the player's `spool.left.speed` and `spool.right.speed` scale each reel. With `spool.adaptive` (the meter's or the player's) the supply reel speeds up and the take-up reel slows down as the tape runs, from half to one and a half times the speed. `queue.mode = queue` makes the progress that reels and the tonearm follow run over the whole queue, from the player's queue read every ten seconds, unless the source is a stream.

## [0.4.16] - 2026-09-25

Turntables. `vinyl.filename` (a theme picture, or `album,theme` to prefer a file from the track's folder), `vinyl.pos`, `vinyl.center`, `vinyl.dimension` and `vinyl.direction` put a record under the art that turns at `albumart.rotation.speed` while the player plays, keeps turning through a transitional stop and while the tonearm moves, and slows to a halt over the tonearm's lift after playback stops. `albumart.rotation` turns the art with the record on the record's centre, cut to a circle when it has no mask, with a spindle and ring in `font.color` and a round border. `tonearm.*` places an arm that drops onto the record over `tonearm.drop.duration`, follows the track from `tonearm.angle.start` to `tonearm.angle.end`, lifts over `tonearm.lift.duration` when playback stops, a second and a half before the end, or on a jump, and drops again where the track now is. `rotation.quality`, `rotation.fps` and `rotation.speed` from the player pace and scale the turning; a tonearm with a single reel and no record turns the reel as the record. Needles, records and arms all turn through one routine that maps a pivot in the picture onto a point on screen.

## [0.4.15] - 2026-09-25

Artist fanart. A meter with `fanart.pos` and `fanart.dimension` (plus `fanart.scale` and `fanart.zorder`, default `fit` and `background`) shows the pictures the player resolves for the playing artist through its `peppy_screensaver_artistfanart` endpoint, read from the player's own cache when it is there. The set is asked for when the artist changes and again on every track and every timed interval; the show moves one picture on per track and per interval, in order or at random as the player is set, remembering its place per artist and set. `fade` and `merge` transitions run over the player's duration; `none` cuts. Pictures for fanart and folder layers are now decoded off the frame loop, so a large picture never stalls a frame.

## [0.4.14] - 2026-09-25

Folder layers. `folderlayer.1.*` to `folderlayer.5.*`, and the legacy `folderlayer.*` under `folderlayer.enabled`, each with `pos` and `dimension`, show the first of their `files` found in the playing track's folder under `/mnt`, kept in proportion and centred (`scale = fit`) or stretched, with an optional `border` in `font.color`. `zorder = background` draws the picture over the screen picture and meter face and under the needles; `overlay` draws it over the texts and under the meter foreground. The layers follow the track folder, looked up once per folder. The meter face is now composed before the album art, and the meter foreground is drawn last of all, as the meter engine orders them. GIF and WebP pictures decode.

## [0.4.13] - 2026-09-25

Spectrum analyser. A meter with `config.extend` and `spectrum.visible` shows the spectrum `spectrum.name` names in the theme's `spectrum.txt`, in a `spectrum.size` box placed by the section's `spectrum.x/y` and clipped to it. Backgrounds, bars and reflections come from `color`, `gradient` (first colour at the bottom), `image` or `image.extended` fills; the background and `fgr.filename` are centred in the box. Bars rise from `origin.x/y` in `bar.height / steps` pixel steps, a raw bin rounded up to a whole step against `max.value`; reflections hang `reflection.gap` below the baseline; toppings stay a step above a dropping bar and fall `topping.step` pixels a frame. The pipe record length follows the spectrum configuration's `size`.

## [0.4.12] - 2026-09-25

Meter types. A circular meter may have one channel (`channels = 1`, needle at `mono.origin.x/y` for the mono level), per-channel angles (`left.start.angle`, `left.stop.angle`, `right.start.angle`, `right.stop.angle`, the left pair standing in when the shared `start.angle` and `stop.angle` are absent) and a mirrored needle per channel (`left.needle.flip`, `right.needle.flip`). Origins may lie off screen. A linear meter (`meter.type = linear`) shows the indicator picture up to the width its steps reach: `position.regular` steps of `step.width.regular` pixels, then `position.overload` steps of `step.width.overload`; `direction` is `left-right`, `right-left`, `bottom-top`, `top-bottom`, `edges-center` or `center-edges`; `indicator.type = single` moves the whole picture instead; `flip.left.x` and `flip.right.x` mirror a channel's picture; `mono.x/y` places a one-channel bar. `meter.visible = False` now hides bars as well as needles. A frame written with `--output` is renamed into place, never seen half written.

## [0.4.11] - 2026-09-25

Time fields and the data source. `time.remaining`, `time.elapsed` and `time.total` each take a position with an optional style word, a colour (elapsed and total default to the remaining colour), and for the clock style a font of their own through `time.*.font`, found as an absolute path, in the theme folder or under `font.path`, and `time.*.fontsize`. Elapsed and total show `mm:ss` of the position and the length. While the display persists after a pause, the plugin's persist file drives the remaining field: `countdown` counts the persist period down in orange, `freeze` keeps the track time. The pipe levels are conditioned as the meter engine conditions them, from `[data.source]`: full scales, `volume.gain.db` and the live `volume.gain.db.source` file, the stereo algorithm, the smoothing buffer and the mono algorithm.

Meter selection. `meter = random` walks every section of the theme's meters file, each once before starting over; a comma list cycles in order. The next meter comes after `random.meter.interval` seconds, or with the next title when `random.change.title` is set. `meter.visible = False` under `config.extend` hides the needles.

The remaining time counts whole seconds of position before subtracting, as the player does.

## [0.4.10] - 2026-09-25

Text moves as the player moves it. Every title, artist, album and next line has a box: its own `maxwidth`, else `playinfo.maxwidth`, else the width left on screen minus a margin, or six tenths of the screen when `playinfo.align` (or the legacy `playinfo.center`) centres. A text that fits is placed by the alignment; a wider one bounces between its ends with a pause, at the speed the player's `scrolling.mode` selects: 40 everywhere, the player's custom values, or the meter's `playinfo.scrolling.speed.*`. The ticker (`playinfo.ticker.*`) composes one looping line from artist, title, album and the next track, in its direction, with its separator, spacing and end gap, capped to the visible width, and can replace the separate lines. `playinfo.next.title/artist/album.*` show the track after the current one, read from the player's queue. The `italic` style uses `font.italic` with `font.size.italic`, falling back to regular.

## [0.4.9] - 2026-09-25

The type area: `playinfo.type.pos`, `dimension`, `mode` (`icon`, `text`, `both`, the meter's value before the player's `[current]` setting), `align`, `color` and `fontsize`, with the icon resolved from the theme's `format-icons`, then the player's own set, then Volumio's stock set, case-insensitive. SVG icons are rendered with resvg and tinted with the type colour; PNG icons keep their colours. Album art honours `albumart.mask` (white cut away) and `albumart.border` (drawn in `font.color`). The samplerate line falls back to the bitrate when samplerate and bit depth are empty, and takes `playinfo.type.color` before `font.color`.

## [0.4.8] - 2026-09-25

Album art. `intake` reads the art location from the player and fetches the picture in the background, three seconds at most, into a cache under the temp directory; a location that starts with a slash is served by the player itself. `plot` places the picture from `albumart.pos` and `albumart.dimension` once the file exists. `expose` decodes it by content and stretches it to the box, drawn over the screen picture and under the meter face.

## [0.4.7] - 2026-09-25

Theme text is set in the theme's fonts. `lead` reads `font.path` and the `font.*` files from the player configuration, and each meter's `playinfo.title.pos`, `playinfo.artist.pos`, `playinfo.album.pos`, `playinfo.samplerate.pos` and `time.remaining.pos` with their style word, colour, `font.size.*` and `playinfo.maxwidth`. `intake` carries samplerate, bitdepth, status, duration and a seek position that moves on between the once-a-second reads. `plot` composes the title, the artist with the album when the meter has no album line, the samplerate line and the remaining time as `Scene.texts`; the clock turns red in the last ten seconds. `expose` rasterises them with `ab_glyph`, clipping at `playinfo.maxwidth`.

## [0.4.6] - 2026-09-25

The needle is drawn by sampling its sprite bilinearly at every frame pixel inside its turned bounds, and its alpha channel blends over the face. The meter foreground blends the same way. Edges that were stepped are smooth.

## [0.4.5] - 2026-09-25

Now-playing text is read once a second inside `intake` and carried in `Input.metadata`; the player no longer contacts Volumio on every frame. `--record step.json` writes the skin, input and scene of each step, and `plot` replays every recorded frame under `testdata/frames/` as a test.

## [0.4.4] - 2026-09-24

The theme is drawn at its own pixel size on a fullscreen window. Layer order is the screen picture, the meter face, a needle rotated around the theme origin at `distance`, then the meter foreground. Title and artist stay at `playinfo.title.pos` and `playinfo.artist.pos`.

## [0.4.3] - 2026-09-24

The window covers the display. Needles rotate with the meter level. Title and artist come from Volumio while a track is playing.

## [0.4.2] - 2026-09-24

The window is borderless. The unrotated needle image is not drawn. That image was the thick black bar on each meter.

## [0.4.1] - 2026-09-24

A theme frame no longer paints the placeholder meters or the spectrum staircase. The theme JPEG is shown, and a needle image is placed at `left.origin` and `right.origin`.

## [0.4.0] - 2026-09-24

The selected meter's indicator image is drawn at `left.x`/`left.y` and `right.x`/`right.y`. The visible width follows the channel level. `testdata/show-theme.sh` leaves that frame on the display until Ctrl-C.

## [0.3.0] - 2026-09-24

The frame size follows the selected theme folder. `screen.width` and `screen.height` override that pair when both are set. The theme's meter background is copied at its own resolution.

## [0.2.0] - 2026-09-24

`pane` opens a window when `DISPLAY` is set and uploads one RGBA frame. `plugin/run_glass.sh` sets the X11 driver, and on x64 turns MIT-SHM off, before the process starts. The loop sleeps for `[current] frame.rate` from the plugin `config.txt` (10-60, default 30). `--headless` skips that window. `--output` still writes a PPM.

## [0.1.0] - 2026-09-24

The player reads `/tmp/myfifo` and `/tmp/myfifosa`, plots levels and bars, and rasters one RGBA frame. `--output` writes a PPM. No display library is linked.

## [0.0.1] - 2026-09-24

Initial scaffold. The station line compiles. It does not yet read a FIFO or draw a frame.
