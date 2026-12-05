//! The face's gallery of themes, and its arrows on the themes, on a remote
//! that keeps a theme of its own. A word of the face's about themes
//! concerns the themes of the screen it is on. On a remote that follows
//! the player those are the player's, and the word goes to the player as
//! it came. On a remote that keeps one of the player's themes, or a theme
//! from a folder on this machine, the word is this remote's to act on: its
//! own setting changes, as from its page, and the player is never told.
//!
//! The words are the face's and stay as they are: `themes` asks for the
//! themes or one theme's variants, `theme` picks a theme or one variant of
//! it, or steps to the theme after or before. What a remote does with each
//! is the table in `deed`.
//!
//! One word is a remote's alone: `theme` with a `mode` names the way this
//! remote takes its theme, the player's, an own one, a folder's. It is an
//! extra, off unless the remote's settings turn it on (`theme_labels`): on,
//! every answer the gallery sees carries the three ways for its header, the
//! one in force marked; off, it carries none and the word is refused. A
//! change of the way is this remote's own setting, as from its page, and
//! never told to the player.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use intake::TapSource;
use serde_json::Value;

use super::config::{self, Kept, LocalTheme, MeterChoice, ThemeChoice};
use super::{Reader, RemoteApp};

/// Whose themes a word of the face's concerns on this remote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    /// The player's: this remote follows it.
    Player,
    /// One of the player's themes, kept as this remote's own.
    Own,
    /// A theme from a folder on this machine.
    Folder,
}

pub fn whose(choice: &ThemeChoice) -> Whose {
    match choice {
        ThemeChoice::Follow { .. } => Whose::Player,
        ThemeChoice::Own { .. } => Whose::Own,
        ThemeChoice::Local { .. } => Whose::Folder,
    }
}

/// A word of the face's about themes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Word {
    /// The gallery's ask: the themes (`folder` empty) or one theme's
    /// variants, under a serial its answer carries back.
    Ask { folder: String, serial: u32 },
    /// A pick: one variant of a theme, or the theme as a whole.
    Pick {
        folder: String,
        meter: Option<String>,
    },
    /// The arrows on the themes: the one after (1) or before (-1).
    Step(i32),
    /// The way this remote takes its theme: whose themes it is to show.
    Way(Whose),
}

/// The word in a command of the face's, read as the player's plugin reads
/// it; none for a command that is no word about themes, or names nothing.
pub fn word(command: &intake::Command) -> Option<Word> {
    let text = |v: &serde_json::Map<String, Value>, key: &str| {
        v.get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("")
            .to_string()
    };
    match command.name.as_str() {
        "themes" => {
            let v = command.value.as_ref().and_then(Value::as_object);
            Some(Word::Ask {
                folder: v.map(|v| text(v, "folder")).unwrap_or_default(),
                serial: v
                    .and_then(|v| v.get("serial"))
                    .and_then(Value::as_u64)
                    .unwrap_or(0) as u32,
            })
        }
        "theme" => match command.value.as_ref()? {
            Value::String(said) => match said.trim().to_ascii_lowercase().as_str() {
                "next" => Some(Word::Step(1)),
                "previous" => Some(Word::Step(-1)),
                _ => None,
            },
            Value::Object(v) => {
                match text(v, "mode").as_str() {
                    "follow" => return Some(Word::Way(Whose::Player)),
                    "own" => return Some(Word::Way(Whose::Own)),
                    "local" => return Some(Word::Way(Whose::Folder)),
                    _ => {}
                }
                let folder = text(v, "folder");
                if folder.is_empty() {
                    return None;
                }
                let meter = Some(text(v, "meter")).filter(|m| !m.is_empty());
                Some(Word::Pick { folder, meter })
            }
            _ => None,
        },
        _ => None,
    }
}

/// What this remote does with a word of the face's about themes.
#[derive(Clone, Debug, PartialEq)]
pub enum Deed {
    /// The player's to act on: sent on as it came.
    Player,
    /// The folder on this machine is read and the ask answered here.
    AnswerFolder { folder: String, serial: u32 },
    /// This remote's own theme setting becomes this.
    Set(ThemeChoice),
    /// This remote's own theme moves to the one after or before it in the
    /// list its themes come from.
    Step(i32),
    /// Taken here, and nothing changes: the pick is what stands.
    Nothing,
    /// This remote is to take its theme another way: the choice that way
    /// had last is found, or a first one, and set here.
    Way(Whose),
}

/// The table: the remote's theme setting down, the face's word across.
///
/// | | ask | pick | step | way |
/// |---|---|---|---|---|
/// | follows the player | the player's | the player's | the player's | changed here |
/// | an own theme of the player's | the player's list, marked here | set here | stepped here | changed here |
/// | a theme from a folder here | answered here | set here | stepped here | changed here |
///
/// The way is this remote's in every row, the first as well: the player
/// has no such word and is never sent it. The way in force changes nothing.
pub fn deed(choice: &ThemeChoice, word: &Word) -> Deed {
    match (whose(choice), word) {
        (now, Word::Way(to)) if now == *to => Deed::Nothing,
        (_, Word::Way(to)) => Deed::Way(*to),
        (Whose::Player, _) | (Whose::Own, Word::Ask { .. }) => Deed::Player,
        (Whose::Folder, Word::Ask { folder, serial }) => Deed::AnswerFolder {
            folder: folder.clone(),
            serial: *serial,
        },
        (_, Word::Pick { folder, meter }) => match picked(choice, folder, meter.as_deref()) {
            Some(next) => Deed::Set(next),
            None => Deed::Nothing,
        },
        (_, Word::Step(step)) => Deed::Step(*step),
    }
}

/// The setting a pick makes of a remote's own: one variant alone, or the
/// theme as a whole with all its meters at random at the pace this remote
/// has. None where the remote follows the player, where the pick is what
/// stands, and for the theme as a whole where it is the theme already, as
/// the player leaves a theme that is on alone.
pub fn picked(choice: &ThemeChoice, folder: &str, meter: Option<&str>) -> Option<ThemeChoice> {
    let (now_folder, now_meter, local) = match choice {
        ThemeChoice::Follow { .. } => return None,
        ThemeChoice::Own { folder, meter } => (folder, meter, false),
        ThemeChoice::Local { folder, meter } => (folder, meter, true),
    };
    let next_meter = match meter {
        Some(name) => MeterChoice::Single {
            name: name.to_string(),
        },
        None if now_folder == folder => return None,
        None => MeterChoice::Random {
            interval_s: now_meter.interval_s(),
            on_title: now_meter.on_title(),
        },
    };
    if now_folder == folder && *now_meter == next_meter {
        return None;
    }
    let folder = folder.to_string();
    Some(if local {
        ThemeChoice::Local {
            folder,
            meter: next_meter,
        }
    } else {
        ThemeChoice::Own {
            folder,
            meter: next_meter,
        }
    })
}

/// The theme a step goes to: the one after or before `current` in the
/// list, round at either end; from a theme the list does not hold, the
/// first going on and the last going back, as the player steps. None with
/// nothing else to go to.
pub fn stepped(folders: &[String], current: &str, step: i32) -> Option<String> {
    let n = folders.len();
    if n == 0 {
        return None;
    }
    let to = match folders.iter().position(|f| f == current) {
        Some(at) => (at as i64 + i64::from(step.signum())).rem_euclid(n as i64) as usize,
        None if step >= 0 => 0,
        None => n - 1,
    };
    (folders[to] != current).then(|| folders[to].clone())
}

/// An answer with this remote's own theme and meter as the ones on show,
/// in place of the player's; none where it says so already.
pub fn marked(themes: &lead::Themes, own: &str, meter: &str) -> Option<lead::Themes> {
    let on_show: Vec<bool> = themes
        .items
        .iter()
        .map(|item| {
            if themes.folder.is_empty() {
                item.folder == own
            } else {
                themes.folder == own && item.meter == meter
            }
        })
        .collect();
    if themes
        .items
        .iter()
        .zip(&on_show)
        .all(|(item, on)| item.on_show == *on)
    {
        return None;
    }
    let mut next = themes.clone();
    for (item, on) in next.items.iter_mut().zip(on_show) {
        item.on_show = on;
    }
    Some(next)
}

/// The three ways for the gallery's header on this remote, the one in
/// force marked, or none where the labels are off. The folder's way can be
/// chosen only where the settings name a folder.
pub fn ways(choice: &ThemeChoice, shown: bool, folder_named: bool) -> Vec<lead::ThemeMode> {
    if !shown {
        return Vec::new();
    }
    let now = whose(choice);
    [
        (Whose::Player, "follow", "Player", true),
        (Whose::Own, "own", "Own", true),
        (Whose::Folder, "local", "Folder", folder_named),
    ]
    .into_iter()
    .map(|(way, id, title, open)| lead::ThemeMode {
        id: id.to_string(),
        title: title.to_string(),
        on: way == now,
        open: open || way == now,
    })
    .collect()
}

/// An answer as the face on this remote is to see it: this remote's own
/// theme and meter as the ones on show where it keeps one (`own`), and the
/// ways for the header; none where it is so already.
pub fn dressed(
    themes: &lead::Themes,
    own: Option<&str>,
    meter: &str,
    ways: &[lead::ThemeMode],
) -> Option<lead::Themes> {
    let marks = own.and_then(|own| marked(themes, own, meter));
    if marks.as_ref().unwrap_or(themes).modes == ways {
        return marks;
    }
    let mut next = marks.unwrap_or_else(|| themes.clone());
    next.modes = ways.to_vec();
    Some(next)
}

/// The setting a change of the way makes. The player's: as it was last
/// followed, the same meter shown unless that was turned off. An own theme
/// or a folder's: the one kept from the last time where the list still has
/// it, else `first` where the list has that (the theme the player shows,
/// for an own one), else the list's first. None where the list is empty.
pub fn chosen(
    to: Whose,
    kept: &Kept,
    folders: &[String],
    first: Option<&str>,
) -> Option<ThemeChoice> {
    let has = |folder: &str| folders.iter().any(|f| f == folder);
    match to {
        Whose::Player => Some(
            kept.follow
                .clone()
                .unwrap_or(ThemeChoice::Follow { same_meter: true }),
        ),
        Whose::Own => match &kept.own {
            Some(ThemeChoice::Own { folder, .. }) if has(folder) => kept.own.clone(),
            _ => first
                .filter(|f| has(f))
                .or(folders.first().map(String::as_str))
                .map(|folder| ThemeChoice::Own {
                    folder: folder.to_string(),
                    meter: MeterChoice::default(),
                }),
        },
        Whose::Folder => match &kept.local {
            Some(ThemeChoice::Local { folder, .. }) if has(folder) => kept.local.clone(),
            _ => folders.first().map(|folder| ThemeChoice::Local {
                folder: folder.clone(),
                meter: MeterChoice::default(),
            }),
        },
    }
}

/// A theme's word on a tile, as the player's plugin words it: the folder
/// without the size at its front, underscores as spaces.
pub fn theme_word(folder: &str) -> String {
    let digits = |s: &str| s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let named = (|| {
        let wide = digits(folder);
        let rest = folder[wide..].strip_prefix('x').filter(|_| wide > 0)?;
        let high = digits(rest);
        rest[high..].strip_prefix('_').filter(|_| high > 0)
    })()
    .unwrap_or(folder);
    let word = named.replace('_', " ").trim().to_string();
    if word.is_empty() {
        folder.to_string()
    } else {
        word
    }
}

/// The answer to an ask from the themes of a folder on this machine, in
/// the shape the player's answer has: the themes with the first variant's
/// picture and how many variants each has, or one theme's variants.
/// `picture` gives the file of a theme's meter where this remote has one,
/// else nothing. Which one is on show is marked as for every answer.
pub fn folder_answer(
    list: &[LocalTheme],
    folder: &str,
    serial: u32,
    picture: &dyn Fn(&str, &str) -> String,
) -> lead::Themes {
    let items = if folder.is_empty() {
        list.iter()
            .map(|theme| {
                let n = theme.meters.len();
                lead::ThemeItem {
                    title: theme_word(&theme.folder),
                    subtitle: if n == 1 {
                        "1 variant".to_string()
                    } else {
                        format!("{n} variants")
                    },
                    art_file: theme
                        .meters
                        .first()
                        .map(|meter| picture(&theme.folder, meter))
                        .unwrap_or_default(),
                    folder: theme.folder.clone(),
                    ..Default::default()
                }
            })
            .collect()
    } else {
        list.iter()
            .find(|theme| theme.folder == folder)
            .map(|theme| {
                theme
                    .meters
                    .iter()
                    .map(|meter| lead::ThemeItem {
                        title: meter.clone(),
                        art_file: picture(folder, meter),
                        folder: folder.to_string(),
                        meter: meter.clone(),
                        ..Default::default()
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    lead::Themes {
        title: if folder.is_empty() {
            "Themes".to_string()
        } else {
            theme_word(folder)
        },
        folder: folder.to_string(),
        items,
        serial,
        modes: Vec::new(),
    }
}

/// The folders of the player's themes that have meters, in the player's
/// order, from its Manager: the list an own theme is stepped through, as
/// the remote's page offers it.
fn player_folders(manager: &str) -> Result<Vec<String>, String> {
    player_list(manager).map(|(folders, _)| folders)
}

/// The same list with the theme the player shows, as its Manager names it.
fn player_list(manager: &str) -> Result<(Vec<String>, String), String> {
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(8)))
        .build()
        .new_agent();
    let value: Value = agent
        .get(&format!("{manager}/api/themes"))
        .call()
        .map_err(|e| e.to_string())
        .and_then(|mut r| r.body_mut().read_to_string().map_err(|e| e.to_string()))
        .and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string()))?;
    let active = value
        .get("active")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    Ok((folders_in(&value), active))
}

/// The theme folders in the Manager's answer, those without a meter left out.
fn folders_in(value: &Value) -> Vec<String> {
    value
        .get("themes")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter(|t| t.get("empty").and_then(Value::as_bool) != Some(true))
                .filter_map(|t| t.get("folder").and_then(Value::as_str))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// A setting in a line of the log.
fn said(choice: &ThemeChoice) -> String {
    match choice {
        ThemeChoice::Follow { .. } => "the player's".to_string(),
        ThemeChoice::Own { folder, meter } => format!("{folder}, meter {}", meter.meter_value()),
        ThemeChoice::Local { folder, meter } => {
            format!(
                "{folder} (from this machine), meter {}",
                meter.meter_value()
            )
        }
    }
}

/// The setting kept as the remote's page keeps one: checked, written, and
/// the session begun again with it.
fn set(app: &RemoteApp, id: &str, next: ThemeChoice) {
    let what = said(&next);
    let kept = app.update(|config| {
        if let Some(player) = config.players.get_mut(id) {
            player.theme = next;
        }
    });
    match kept {
        Ok(_) => logline::say!(
            Info,
            "remotes",
            "the face set this remote's own theme: {what}; the player is not told"
        ),
        Err(e) => logline::say!(
            Warn,
            "remotes",
            "the face's theme was not taken ({what}): {e}"
        ),
    }
}

/// A folder read for an ask, off the frame loop.
struct Read {
    folder: String,
    serial: u32,
    templates: PathBuf,
    list: Result<Vec<LocalTheme>, config::Unread>,
}

/// The last ask answered from the folder, kept to answer it again as its
/// pictures land.
struct Asked {
    folder: String,
    serial: u32,
    templates: PathBuf,
    list: Vec<LocalTheme>,
    landed: u64,
}

/// The gallery of a session: what is under way off the frame loop.
pub struct Run {
    reading: Option<mpsc::Receiver<Read>>,
    asked: Option<Asked>,
    /// A step or a change of the way is finding its list: one at a time.
    stepping: Arc<AtomicBool>,
    previews: Previews,
    /// The gallery's last ask, by its folder and serial: what stands open
    /// on the face, which lives through every session of a remote and asks
    /// once. A pick leaves the gallery and lets the ask go. The face does
    /// not say when the gallery is left by its way out: an ask handed on
    /// for a gallery already left is answered and not looked at.
    last_ask: Option<(String, u32)>,
    /// An ask the session before left standing, to be answered by this
    /// one, and since when it is tried.
    again: Option<((String, u32), std::time::Instant)>,
}

/// How long a session tries to answer the ask the one before left
/// standing: the player has to be reached first.
const AGAIN_WITHIN: Duration = Duration::from_secs(20);

impl Run {
    pub fn new(cache: &Path, again: Option<(String, u32)>) -> Self {
        Run {
            reading: None,
            asked: None,
            stepping: Arc::new(AtomicBool::new(false)),
            previews: Previews::new(cache),
            last_ask: again.clone(),
            again: again.map(|ask| (ask, std::time::Instant::now())),
        }
    }

    /// The ask left standing by the session before, as the face's command
    /// was, while it is still to be answered; let go after a while.
    pub fn again(&mut self) -> Option<intake::Command> {
        let ((folder, serial), since) = self.again.as_ref()?;
        if since.elapsed() > AGAIN_WITHIN {
            self.again = None;
            return None;
        }
        Some(intake::Command::with(
            "themes",
            serde_json::json!({ "folder": folder, "serial": serial }),
        ))
    }

    /// The standing ask was taken here or sent to the player.
    pub fn asked_again(&mut self) {
        self.again = None;
    }

    /// The gallery's ask as this session leaves it, for the one that
    /// begins: whatever began it again (a theme picked, the way changed,
    /// the player's own settings), the gallery that stands open on the face
    /// is answered anew and not left asking.
    pub fn standing(&self) -> Option<(String, u32)> {
        self.last_ask.clone()
    }

    /// A command of the face's that is this remote's own word about
    /// themes: taken here, never sent to the player. False for every other
    /// command and on a remote that follows the player.
    pub fn command(
        &mut self,
        app: &Arc<RemoteApp>,
        manager: &str,
        command: &intake::Command,
    ) -> bool {
        let Some(word) = word(command) else {
            return false;
        };
        let config = app.config();
        let Some((id, player)) = config.player() else {
            return false;
        };
        let (id, choice) = (id.to_string(), player.theme.clone());
        let dir = config.themes_dir.clone().unwrap_or_default();
        match &word {
            Word::Ask { folder, serial } => self.last_ask = Some((folder.clone(), *serial)),
            // A pick is the gallery's last word: the face leaves it.
            Word::Pick { .. } => self.last_ask = None,
            _ => {}
        }
        match deed(&choice, &word) {
            Deed::Player => false,
            Deed::Nothing => true,
            Deed::Set(next) => {
                set(app, &id, next);
                true
            }
            Deed::Way(to) => {
                if config.theme_labels {
                    let kept = player.theme_kept.clone();
                    self.way(app, id, kept, dir, manager.to_string(), to);
                } else {
                    // Off, the word is refused: taken here, never the player's.
                    logline::say!(
                        Info,
                        "remotes",
                        "the face's word on the theme's way is not taken: the labels are off on this remote"
                    );
                }
                true
            }
            Deed::AnswerFolder { folder, serial } => {
                self.read(app, dir, folder, serial);
                true
            }
            Deed::Step(step) => {
                self.step(app, id, choice, dir, manager.to_string(), step);
                true
            }
        }
    }

    /// The folder read beside the frame loop: a share may be slow. The
    /// gallery opened on the folder is the user's act: where the read
    /// fails for want of access to the device's files, the system is
    /// asked for it.
    fn read(&mut self, app: &Arc<RemoteApp>, dir: String, folder: String, serial: u32) {
        let (tx, rx) = mpsc::channel();
        let app = app.clone();
        std::thread::spawn(move || {
            let (templates, _) = config::local_roots(&dir);
            let _ = tx.send(Read {
                folder,
                serial,
                templates,
                list: app.folder_themes(&dir, Reader::Act).list,
            });
        });
        // A newer ask stands in an older one's place; its read is let go.
        self.reading = Some(rx);
    }

    /// The step found beside the frame loop: the player's list is asked
    /// of its Manager, the folder's is read.
    fn step(
        &mut self,
        app: &Arc<RemoteApp>,
        id: String,
        choice: ThemeChoice,
        dir: String,
        manager: String,
        step: i32,
    ) {
        if self.stepping.swap(true, Ordering::AcqRel) {
            return;
        }
        let (busy, app) = (self.stepping.clone(), app.clone());
        std::thread::spawn(move || {
            let (current, folders) = match &choice {
                ThemeChoice::Follow { .. } => (String::new(), Ok(Vec::new())),
                ThemeChoice::Own { folder, .. } => (folder.clone(), player_folders(&manager)),
                ThemeChoice::Local { folder, .. } => (
                    folder.clone(),
                    app.folder_themes(&dir, Reader::Act)
                        .list
                        .map(|list| {
                            list.into_iter()
                                .filter(|t| !t.meters.is_empty())
                                .map(|t| t.folder)
                                .collect()
                        })
                        .map_err(|e| e.text),
                ),
            };
            match folders {
                Ok(folders) => {
                    let next =
                        stepped(&folders, &current, step).and_then(|to| picked(&choice, &to, None));
                    match next {
                        Some(next) => set(&app, &id, next),
                        None => logline::say!(
                            Info,
                            "remotes",
                            "the face's step on the themes: no other theme to go to from {current}"
                        ),
                    }
                }
                Err(e) => logline::say!(
                    Warn,
                    "remotes",
                    "the face's step on the themes: the list could not be had: {e}"
                ),
            }
            busy.store(false, Ordering::Release);
        });
    }

    /// The way changed beside the frame loop: the list the new way's
    /// themes come from is asked of the player's Manager or read from the
    /// folder, the choice found in it (`chosen`), and the setting kept.
    fn way(
        &mut self,
        app: &Arc<RemoteApp>,
        id: String,
        kept: Kept,
        dir: String,
        manager: String,
        to: Whose,
    ) {
        if self.stepping.swap(true, Ordering::AcqRel) {
            return;
        }
        let (busy, app) = (self.stepping.clone(), app.clone());
        std::thread::spawn(move || {
            let list = match to {
                Whose::Player => Ok((Vec::new(), String::new())),
                Whose::Own => player_list(&manager),
                Whose::Folder if dir.is_empty() => {
                    Err("no themes folder is named in this remote's settings".to_string())
                }
                Whose::Folder => app
                    .folder_themes(&dir, Reader::Act)
                    .list
                    .map(|list| {
                        let folders = list
                            .into_iter()
                            .filter(|t| !t.meters.is_empty())
                            .map(|t| t.folder)
                            .collect();
                        (folders, String::new())
                    })
                    .map_err(|e| e.text),
            };
            match list {
                Ok((folders, first)) => {
                    let first = Some(first.as_str()).filter(|f| !f.is_empty());
                    match chosen(to, &kept, &folders, first) {
                        Some(next) => set(&app, &id, next),
                        None => logline::say!(
                            Info,
                            "remotes",
                            "the face's word on the theme's way: no theme to take that way"
                        ),
                    }
                }
                Err(e) => logline::say!(
                    Warn,
                    "remotes",
                    "the face's word on the theme's way: the list could not be had: {e}"
                ),
            }
            busy.store(false, Ordering::Release);
        });
    }

    /// Once a frame on a remote that keeps a theme of its own (`own`, its
    /// folder; none where it follows the player) or names the ways in the
    /// gallery's header (`ways`; nothing is done with neither): a
    /// folder read is answered, an answer from the folder is given again
    /// as its pictures land, and in the answer the face is about to see
    /// the theme and the meter on show are this remote's.
    ///
    /// One answer a frame, the newest: the one made in this frame where
    /// there is one, else the one the frame holds. It is marked, and given
    /// once, to the source and to this frame. The frame's own answer is the
    /// one before a new one; marking that and giving it after the new one
    /// put the older answer over the newer, and a picture that had just
    /// landed, or the answer to a new ask, was not seen until the gallery
    /// asked again.
    pub fn tick(
        &mut self,
        own: Option<&str>,
        meter: &str,
        ways: &[lead::ThemeMode],
        source: &mut TapSource,
        input: &mut lead::Input,
    ) {
        if own.is_none() && ways.is_empty() {
            return;
        }
        let read = match self.reading.as_ref().map(mpsc::Receiver::try_recv) {
            Some(Ok(read)) => Some(read),
            Some(Err(mpsc::TryRecvError::Empty)) | None => None,
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.reading = None;
                None
            }
        };
        let mut newest = read.map(|read| {
            self.reading = None;
            self.answer(read)
        });
        let Run {
            asked, previews, ..
        } = self;
        if let Some(asked) = asked.as_mut() {
            let landed = previews.landed();
            if landed != asked.landed {
                asked.landed = landed;
                newest = Some(folder_answer(
                    &asked.list,
                    &asked.folder,
                    asked.serial,
                    &|theme, meter| previews.picture(&asked.templates, theme, meter),
                ));
            }
        }
        let seen = match newest {
            Some(newest) => Some(dressed(&newest, own, meter, ways).unwrap_or(newest)),
            None => input
                .themes
                .as_ref()
                .and_then(|held| dressed(held, own, meter, ways)),
        };
        if let Some(seen) = seen {
            source.answer_themes(seen.clone());
            input.themes = Some(Arc::new(seen));
        }
    }

    /// The folder's answer to an ask, made at once with the pictures there
    /// are; the ones missing are asked of the previews.
    fn answer(&mut self, read: Read) -> lead::Themes {
        let list = match read.list {
            Ok(list) => list,
            Err(e) => {
                logline::say!(
                    Warn,
                    "remotes",
                    "the themes of this machine's folder could not be read: {e}"
                );
                self.asked = None;
                // An empty answer, so the gallery does not wait for one.
                return folder_answer(&[], &read.folder, read.serial, &|_, _| String::new());
            }
        };
        let previews = &mut self.previews;
        if read.folder.is_empty() {
            for theme in &list {
                if let Some(first) = theme.meters.first() {
                    if previews
                        .fresh(&read.templates, &theme.folder, first)
                        .is_none()
                    {
                        previews.want(&read.templates, &theme.folder, Some(first));
                    }
                }
            }
        } else if let Some(theme) = list.iter().find(|t| t.folder == read.folder) {
            if theme
                .meters
                .iter()
                .any(|m| previews.fresh(&read.templates, &theme.folder, m).is_none())
            {
                previews.want(&read.templates, &theme.folder, None);
            }
        }
        let answer = folder_answer(&list, &read.folder, read.serial, &|theme, meter| {
            previews.picture(&read.templates, theme, meter)
        });
        self.asked = Some(Asked {
            folder: read.folder,
            serial: read.serial,
            templates: read.templates,
            list,
            landed: previews.landed(),
        });
        answer
    }
}

/// How wide a preview is drawn, and how long a meter settles before its
/// picture is taken: as the player's Manager draws its own.
const THUMB_WIDTH: &str = "320";
const SETTLE_SECONDS: &str = "0.5";
/// How long the drawing of one theme's previews may take.
const DRAW_WITHIN: Duration = Duration::from_secs(180);

/// The file a meter's preview is kept in, by the name the display gives a
/// snapshot's thumbnail.
fn thumb_name(meter: &str) -> String {
    format!("{}.thumb.png", crate::snapshot_stem(meter))
}

/// A short stable key for a folder's path (FNV-1a).
pub(super) fn key_of(path: &Path) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in path.to_string_lossy().bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// One theme's previews to draw: all of its meters, or one.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Job {
    templates: PathBuf,
    theme: String,
    meter: Option<String>,
}

/// The previews of a folder's themes, which no player draws: this remote
/// draws them as the player's Manager draws its own, by starting this
/// program without a window on the theme, one theme at a time, and keeps
/// them in its cache. A preview is fresh while it is not older than the
/// theme's `meters.txt`; those of another version of this program are
/// removed. An Android app cannot start itself again: there the starter
/// the app carries among its libraries runs the drawing (`starter_beside`).
struct Previews {
    /// `<cache>/local-previews`.
    root: PathBuf,
    /// Grows with every drawing that ended, for the answer to be given again.
    landed: Arc<AtomicU64>,
    /// What is asked for and not drawn yet, and what failed this session.
    known: Arc<Mutex<HashSet<Job>>>,
    jobs: Option<mpsc::Sender<Job>>,
}

impl Previews {
    fn new(cache: &Path) -> Self {
        Previews {
            root: cache.join("local-previews"),
            landed: Arc::new(AtomicU64::new(0)),
            known: Arc::new(Mutex::new(HashSet::new())),
            jobs: None,
        }
    }

    fn landed(&self) -> u64 {
        self.landed.load(Ordering::Acquire)
    }

    /// Where the previews of a folder's themes are kept by this version.
    fn dir(&self, templates: &Path) -> PathBuf {
        self.root.join(format!(
            "{}-{}",
            env!("CARGO_PKG_VERSION"),
            key_of(templates)
        ))
    }

    /// A meter's preview where there is one not older than the theme's text.
    fn fresh(&self, templates: &Path, theme: &str, meter: &str) -> Option<PathBuf> {
        let file = self.dir(templates).join(theme).join(thumb_name(meter));
        let drawn = std::fs::metadata(&file).and_then(|m| m.modified()).ok()?;
        let text = std::fs::metadata(templates.join(theme).join("meters.txt"))
            .and_then(|m| m.modified())
            .ok()?;
        (drawn >= text).then_some(file)
    }

    /// The preview's file for an answer, or nothing.
    fn picture(&self, templates: &Path, theme: &str, meter: &str) -> String {
        self.fresh(templates, theme, meter)
            .map(|file| file.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// Ask for a theme's previews, all or one meter's: drawn in turn beside
    /// the frame loop; what is asked already, or failed this session, is
    /// not asked again.
    fn want(&mut self, templates: &Path, theme: &str, meter: Option<&str>) {
        let job = Job {
            templates: templates.to_path_buf(),
            theme: theme.to_string(),
            meter: meter.map(str::to_string),
        };
        let new = self
            .known
            .lock()
            .map(|mut known| known.insert(job.clone()))
            .unwrap_or(false);
        if !new {
            return;
        }
        let jobs = self.jobs.get_or_insert_with(|| {
            let (tx, rx) = mpsc::channel::<Job>();
            let (root, landed, known) =
                (self.root.clone(), self.landed.clone(), self.known.clone());
            let keep = format!("{}-", env!("CARGO_PKG_VERSION"));
            std::thread::spawn(move || {
                forget_others(&root, &keep);
                for job in rx {
                    let dir = root.join(format!("{keep}{}", key_of(&job.templates)));
                    match draw(&job, &dir) {
                        Ok(n) => {
                            logline::say!(
                                Info,
                                "remotes",
                                "previews: {n} drawn of {} for the gallery",
                                job.theme
                            );
                            if let Ok(mut known) = known.lock() {
                                known.remove(&job);
                            }
                        }
                        // A theme that cannot be drawn stays known: not
                        // tried again while this session lasts.
                        Err(e) => logline::say!(
                            Warn,
                            "remotes",
                            "previews: {} could not be drawn: {e}",
                            job.theme
                        ),
                    }
                    landed.fetch_add(1, Ordering::AcqRel);
                }
            });
            tx
        });
        let _ = jobs.send(job);
    }
}

/// The previews another version of this program drew are removed.
fn forget_others(root: &Path, keep: &str) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        if !entry.file_name().to_string_lossy().starts_with(keep) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// One theme's previews drawn into `dir/<theme>`: this program started
/// without a window on the theme, as the player's Manager starts the
/// display for its previews; the thumbnails it wrote are put in place.
/// The session's home is this process's own environment, so the theme is
/// found under the folder the session shows from, with its fonts. Where it
/// fails, the reason is the exact one: the start, the run's own last words,
/// a folder or a thumbnail that is not there, a file that could not be put
/// in place and the system's word on why.
fn draw(job: &Job, dir: &Path) -> Result<usize, String> {
    let work = dir.join(format!(".work-{}", job.theme));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    let work_text = work.to_string_lossy().into_owned();
    let mut args = vec![
        "--headless",
        "--snapshot",
        work_text.as_str(),
        "--thumb",
        THUMB_WIDTH,
        "--theme",
        job.theme.as_str(),
        "--settle",
        SETTLE_SECONDS,
    ];
    if let Some(meter) = job.meter.as_deref() {
        args.extend(["--meter", meter]);
    }
    let said_file = work.join("said.txt");
    let ran = run_self(&args, &said_file, DRAW_WITHIN);
    let said = last_words(&said_file);
    let with_words = |why: String| match &said {
        Some(words) => format!("{why}; it said: {words}"),
        None => why,
    };
    let moved = ran.map_err(&with_words).and_then(|()| {
        let target = dir.join(&job.theme);
        std::fs::create_dir_all(&target).map_err(|e| format!("{}: {e}", target.display()))?;
        let entries = std::fs::read_dir(work.join(&job.theme))
            .map_err(|e| with_words(format!("the drawing left no folder of pictures ({e})")))?;
        let (mut found, mut placed, mut refused) = (0, 0, None);
        for entry in entries.flatten() {
            let name = entry.file_name();
            if !name.to_string_lossy().ends_with(".thumb.png") {
                continue;
            }
            found += 1;
            match put_in_place(&entry.path(), &target.join(&name)) {
                Ok(()) => placed += 1,
                Err(e) => refused = Some(e),
            }
        }
        match (found, placed, refused) {
            (0, _, _) => Err(with_words("the drawing left no thumbnail".to_string())),
            (_, 0, Some(e)) => Err(format!(
                "{found} drawn, and none could be put in place: {e}"
            )),
            (_, n, _) => Ok(n),
        }
    });
    let _ = std::fs::remove_dir_all(&work);
    moved
}

/// How often, and how far apart, a drawn picture is tried to be moved in
/// place before it is copied instead.
const PUT_TRIES: u32 = 5;
const PUT_WAIT: Duration = Duration::from_millis(150);

/// A drawn picture put in place: moved, tried a few times, and where that
/// is refused each time, copied. On Windows a file just written is often
/// held for a moment by a scanner, which refuses a move and allows a read.
fn put_in_place(from: &Path, to: &Path) -> Result<(), String> {
    let mut refused = String::new();
    for attempt in 0..PUT_TRIES {
        if attempt > 0 {
            std::thread::sleep(PUT_WAIT);
        }
        match std::fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e) => refused = e.to_string(),
        }
    }
    std::fs::copy(from, to)
        .map(|_| ())
        .map_err(|e| format!("not moved ({refused}), not copied ({e})"))
}

/// The last thing a drawing run said, for the reason it gave up.
fn last_words(said: &Path) -> Option<String> {
    let text = std::fs::read(said).ok()?;
    String::from_utf8_lossy(&text)
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(|line| line.chars().take(200).collect())
}

/// This program started again with `args`, what it says kept in `said`,
/// and waited for; ended where it takes longer than `within`. Through
/// `posix_spawn` directly, as the upgrade's try of a new binary is: the
/// standard library's spawn refers to glibc 2.39's `pidfd_spawnp`, which a
/// player's or an older desktop's glibc does not have.
#[cfg(all(unix, not(target_os = "android")))]
fn run_self(args: &[&str], said: &Path, within: Duration) -> Result<(), String> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    extern "C" {
        static environ: *const *mut libc::c_char;
    }
    let exe = std::env::current_exe().map_err(|e| format!("this program's own path: {e}"))?;
    let c = |bytes: &[u8]| CString::new(bytes).map_err(|e| e.to_string());
    let program = c(exe.as_os_str().as_bytes())?;
    let args_c: Vec<CString> = args
        .iter()
        .map(|a| c(a.as_bytes()))
        .collect::<Result<_, _>>()?;
    let mut argv: Vec<*mut libc::c_char> = std::iter::once(&program)
        .chain(args_c.iter())
        .map(|a| a.as_ptr() as *mut libc::c_char)
        .collect();
    argv.push(std::ptr::null_mut());
    let null = c(b"/dev/null")?;
    let said_c = c(said.as_os_str().as_bytes())?;
    let mut pid: libc::pid_t = 0;
    // SAFETY: every pointer handed over lives until the call returns, the
    // argument array ends with a null, and posix_spawn reads and does not
    // keep them; the file actions are made and destroyed here.
    let rc = unsafe {
        let mut actions: libc::posix_spawn_file_actions_t = std::mem::zeroed();
        libc::posix_spawn_file_actions_init(&mut actions);
        libc::posix_spawn_file_actions_addopen(&mut actions, 0, null.as_ptr(), libc::O_RDONLY, 0);
        libc::posix_spawn_file_actions_addopen(
            &mut actions,
            1,
            said_c.as_ptr(),
            libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC,
            0o600,
        );
        libc::posix_spawn_file_actions_adddup2(&mut actions, 1, 2);
        let rc = libc::posix_spawn(
            &mut pid,
            program.as_ptr(),
            &actions,
            std::ptr::null(),
            argv.as_ptr(),
            environ,
        );
        libc::posix_spawn_file_actions_destroy(&mut actions);
        rc
    };
    if rc != 0 {
        return Err(format!(
            "this program does not start again: {}",
            std::io::Error::from_raw_os_error(rc)
        ));
    }
    let started = std::time::Instant::now();
    let mut status = 0;
    loop {
        // SAFETY: waiting on the child started above.
        let done = unsafe { libc::waitpid(pid, &mut status, libc::WNOHANG) };
        if done == pid {
            break;
        }
        if done < 0 {
            return Err("the drawing could not be waited for".to_string());
        }
        if started.elapsed() >= within {
            // SAFETY: ending and reaping the child started above.
            unsafe {
                libc::kill(pid, libc::SIGKILL);
                libc::waitpid(pid, &mut status, 0);
            }
            return Err("the drawing did not end in time".to_string());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    if libc::WIFEXITED(status) && libc::WEXITSTATUS(status) == 0 {
        Ok(())
    } else if libc::WIFEXITED(status) {
        Err(format!(
            "the drawing ended in failure (code {})",
            libc::WEXITSTATUS(status)
        ))
    } else {
        Err("the drawing was ended from outside".to_string())
    }
}

/// On Windows the standard library's own spawn serves: there is no glibc
/// to be newer than the machine's. No console window opens.
#[cfg(windows)]
fn run_self(args: &[&str], said: &Path, within: Duration) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let exe = std::env::current_exe().map_err(|e| format!("this program's own path: {e}"))?;
    let words = std::fs::File::create(said).map_err(|e| format!("{}: {e}", said.display()))?;
    let errors = words
        .try_clone()
        .map_err(|e| format!("{}: {e}", said.display()))?;
    let mut child = std::process::Command::new(exe)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(words)
        .stderr(errors)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("this program does not start again: {e}"))?;
    let started = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => {
                return Err(match status.code() {
                    Some(code) => format!("the drawing ended in failure (code {code})"),
                    None => "the drawing was ended from outside".to_string(),
                })
            }
            Ok(None) => {}
            Err(e) => return Err(format!("the drawing could not be waited for: {e}")),
        }
        if started.elapsed() >= within {
            let _ = child.kill();
            let _ = child.wait();
            return Err("the drawing did not end in time".to_string());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The name the app's starter has among its libraries. Android unpacks,
/// and lets an app run, only what is named as a library is.
#[cfg(any(test, target_os = "android"))]
const STARTER: &str = "libglassdraw.so";

/// The app's starter, which lies beside the app's own library: `library`
/// is that library's file as the system's loader names it. Where an app's
/// libraries stay inside its package (the loader then names the package,
/// an exclamation mark and the place in it) nothing is unpacked and there
/// is no starter to run; neither is there in an app built without one.
#[cfg(any(test, target_os = "android"))]
fn starter_beside(library: &Path) -> Result<PathBuf, String> {
    if library.to_string_lossy().contains("!/") {
        return Err(format!(
            "the app's libraries are not unpacked on this device ({})",
            library.display()
        ));
    }
    let starter = library
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .ok_or_else(|| format!("the app's library has no folder ({})", library.display()))?
        .join(STARTER);
    if starter.is_file() {
        Ok(starter)
    } else {
        Err(format!(
            "the app carries no starter ({})",
            starter.display()
        ))
    }
}

/// On Android an app is no program to start again: the drawing is run by
/// the starter the app carries among its libraries, which loads the app's
/// own library and enters the display with `args` (`android::glass_draw`).
/// The libraries the starter needs lie in its own folder, which the
/// loader is told. The standard library's spawn serves, as on Windows:
/// there is no glibc on Android to be newer than the device's.
#[cfg(target_os = "android")]
fn run_self(args: &[&str], said: &Path, within: Duration) -> Result<(), String> {
    let starter = starter_beside(&crate::android::library_file()?)?;
    let libraries = starter.parent().map(Path::to_path_buf).unwrap_or_default();
    let words = std::fs::File::create(said).map_err(|e| format!("{}: {e}", said.display()))?;
    let errors = words
        .try_clone()
        .map_err(|e| format!("{}: {e}", said.display()))?;
    let mut child = std::process::Command::new(&starter)
        .args(args)
        .env("LD_LIBRARY_PATH", &libraries)
        .stdin(std::process::Stdio::null())
        .stdout(words)
        .stderr(errors)
        .spawn()
        .map_err(|e| format!("the app's starter does not start: {e}"))?;
    let started = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => {
                return Err(match status.code() {
                    Some(code) => format!("the drawing ended in failure (code {code})"),
                    None => "the drawing was ended from outside".to_string(),
                })
            }
            Ok(None) => {}
            Err(e) => return Err(format!("the drawing could not be waited for: {e}")),
        }
        if started.elapsed() >= within {
            let _ = child.kill();
            let _ = child.wait();
            return Err("the drawing did not end in time".to_string());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(not(any(windows, unix)))]
fn run_self(_args: &[&str], _said: &Path, _within: Duration) -> Result<(), String> {
    Err("this program cannot start itself again on this system".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(name: &str, value: Value) -> intake::Command {
        intake::Command::with(name, value)
    }

    fn follow() -> ThemeChoice {
        ThemeChoice::Follow { same_meter: true }
    }

    fn own(folder: &str, meter: MeterChoice) -> ThemeChoice {
        ThemeChoice::Own {
            folder: folder.into(),
            meter,
        }
    }

    fn local(folder: &str, meter: MeterChoice) -> ThemeChoice {
        ThemeChoice::Local {
            folder: folder.into(),
            meter,
        }
    }

    fn random(interval_s: u32, on_title: bool) -> MeterChoice {
        MeterChoice::Random {
            interval_s,
            on_title,
        }
    }

    fn one(name: &str) -> MeterChoice {
        MeterChoice::Single { name: name.into() }
    }

    #[test]
    fn the_faces_words_about_themes_are_read_as_the_player_reads_them() {
        assert_eq!(
            word(&command(
                "themes",
                serde_json::json!({ "folder": "", "serial": 7 })
            )),
            Some(Word::Ask {
                folder: String::new(),
                serial: 7
            })
        );
        assert_eq!(
            word(&command(
                "themes",
                serde_json::json!({ "folder": "1280x720_gold", "serial": 8 })
            )),
            Some(Word::Ask {
                folder: "1280x720_gold".into(),
                serial: 8
            })
        );
        assert_eq!(
            word(&intake::Command::new("themes")),
            Some(Word::Ask {
                folder: String::new(),
                serial: 0
            }),
            "an ask that names nothing asks for the themes"
        );
        assert_eq!(
            word(&command(
                "theme",
                serde_json::json!({ "folder": "a", "meter": "m" })
            )),
            Some(Word::Pick {
                folder: "a".into(),
                meter: Some("m".into())
            })
        );
        for whole in [
            serde_json::json!({ "folder": "a" }),
            serde_json::json!({ "folder": "a", "meter": "" }),
        ] {
            assert_eq!(
                word(&command("theme", whole)),
                Some(Word::Pick {
                    folder: "a".into(),
                    meter: None
                })
            );
        }
        assert_eq!(
            word(&command("theme", serde_json::json!("next"))),
            Some(Word::Step(1))
        );
        assert_eq!(
            word(&command("theme", serde_json::json!(" Previous "))),
            Some(Word::Step(-1))
        );
        // No word about themes: where they went, they go.
        assert_eq!(word(&command("theme", serde_json::json!("sideways"))), None);
        assert_eq!(
            word(&command("theme", serde_json::json!({ "meter": "m" }))),
            None
        );
        assert_eq!(word(&command("theme", serde_json::json!(3))), None);
        assert_eq!(word(&intake::Command::new("theme")), None);
        assert_eq!(word(&intake::Command::new("meter.next")), None);
        assert_eq!(word(&command("volume", serde_json::json!(40))), None);
    }

    #[test]
    fn a_remote_that_follows_the_player_leaves_every_word_to_the_player() {
        let words = [
            Word::Ask {
                folder: String::new(),
                serial: 1,
            },
            Word::Ask {
                folder: "a".into(),
                serial: 2,
            },
            Word::Pick {
                folder: "a".into(),
                meter: Some("m".into()),
            },
            Word::Pick {
                folder: "a".into(),
                meter: None,
            },
            Word::Step(1),
            Word::Step(-1),
        ];
        for choice in [follow(), ThemeChoice::Follow { same_meter: false }] {
            for word in &words {
                assert_eq!(deed(&choice, word), Deed::Player, "{choice:?} {word:?}");
            }
        }
    }

    #[test]
    fn a_remote_with_a_theme_of_its_own_acts_on_itself_and_never_tells_the_player() {
        let ask = Word::Ask {
            folder: "b".into(),
            serial: 5,
        };
        // The player's list is the list of an own theme: the player answers.
        assert_eq!(deed(&own("a", random(90, true)), &ask), Deed::Player);
        // The folder's list is this machine's: answered here.
        assert_eq!(
            deed(&local("a", random(90, true)), &ask),
            Deed::AnswerFolder {
                folder: "b".into(),
                serial: 5
            }
        );
        for (choice, kind) in [
            (own("a", random(90, true)), "own"),
            (local("a", random(90, true)), "folder"),
        ] {
            let keeps_kind = |next: &ThemeChoice| whose(next) == whose(&choice);
            // A variant: that theme with that one meter.
            let Deed::Set(next) = deed(
                &choice,
                &Word::Pick {
                    folder: "b".into(),
                    meter: Some("m".into()),
                },
            ) else {
                panic!("{kind}: a variant picked is set here");
            };
            assert!(keeps_kind(&next), "{kind}: the setting's kind stays");
            assert_eq!(
                said(&next).replace(" (from this machine)", ""),
                "b, meter m"
            );
            // The theme as a whole: all its meters at this remote's pace.
            let Deed::Set(next) = deed(
                &choice,
                &Word::Pick {
                    folder: "b".into(),
                    meter: None,
                },
            ) else {
                panic!("{kind}: a theme applied is set here");
            };
            assert!(keeps_kind(&next));
            match &next {
                ThemeChoice::Own { folder, meter } | ThemeChoice::Local { folder, meter } => {
                    assert_eq!(folder, "b");
                    assert_eq!(meter, &random(90, true), "{kind}: the pace is kept");
                }
                ThemeChoice::Follow { .. } => panic!("{kind}: never the player's"),
            }
            // The theme it has already, as a whole: nothing, as on the player.
            assert_eq!(
                deed(
                    &choice,
                    &Word::Pick {
                        folder: "a".into(),
                        meter: None
                    }
                ),
                Deed::Nothing
            );
            // The arrows on the themes step here.
            assert_eq!(deed(&choice, &Word::Step(1)), Deed::Step(1));
            assert_eq!(deed(&choice, &Word::Step(-1)), Deed::Step(-1));
        }
    }

    #[test]
    fn a_pick_sets_one_variant_or_the_whole_theme_and_what_stands_is_left() {
        // One meter of the theme it has: the theme stays, the meter is set.
        assert_eq!(
            picked(&own("a", random(60, false)), "a", Some("m")),
            Some(own("a", one("m")))
        );
        // The same variant again: nothing to do.
        assert_eq!(picked(&own("a", one("m")), "a", Some("m")), None);
        // Another variant of the same theme.
        assert_eq!(
            picked(&local("a", one("m")), "a", Some("n")),
            Some(local("a", one("n")))
        );
        // Another theme as a whole, from one meter: at random, the pace as
        // it comes, since one meter has none.
        assert_eq!(
            picked(&own("a", one("m")), "b", None),
            Some(own("b", MeterChoice::default()))
        );
        // From a list: the list's names are another theme's, its pace stays.
        let list = MeterChoice::List {
            names: vec!["m".into(), "n".into()],
            interval_s: 120,
            on_title: true,
        };
        assert_eq!(
            picked(&local("a", list), "b", None),
            Some(local("b", random(120, true)))
        );
        // A remote that follows has no theme of its own to set.
        assert_eq!(picked(&follow(), "b", Some("m")), None);
        assert_eq!(picked(&follow(), "b", None), None);
    }

    #[test]
    fn a_step_goes_round_the_list_and_in_from_outside_it() {
        let list: Vec<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
        assert_eq!(stepped(&list, "a", 1).as_deref(), Some("b"));
        assert_eq!(stepped(&list, "c", 1).as_deref(), Some("a"), "round");
        assert_eq!(stepped(&list, "a", -1).as_deref(), Some("c"), "round");
        assert_eq!(stepped(&list, "b", -1).as_deref(), Some("a"));
        // A theme the list does not hold: the first going on, the last back.
        assert_eq!(stepped(&list, "gone", 1).as_deref(), Some("a"));
        assert_eq!(stepped(&list, "gone", -1).as_deref(), Some("c"));
        // Nothing else to go to.
        assert_eq!(stepped(&list[..1], "a", 1), None);
        assert_eq!(stepped(&[], "a", 1), None);
    }

    fn item(folder: &str, meter: &str, on_show: bool) -> lead::ThemeItem {
        lead::ThemeItem {
            folder: folder.into(),
            meter: meter.into(),
            on_show,
            art_file: format!("/kept/{folder}/{meter}"),
            ..Default::default()
        }
    }

    #[test]
    fn the_one_on_show_in_an_answer_is_this_remotes_not_the_players() {
        // The themes: the player shows a, this remote keeps b.
        let themes = lead::Themes {
            title: "Themes".into(),
            folder: String::new(),
            serial: 4,
            items: vec![item("a", "", true), item("b", "", false)],
            modes: Vec::new(),
        };
        let mine = marked(&themes, "b", "m").expect("the marks move");
        assert_eq!(
            mine.items.iter().map(|i| i.on_show).collect::<Vec<_>>(),
            [false, true]
        );
        assert_eq!(
            (mine.serial, mine.items[1].art_file.as_str()),
            (4, "/kept/b/"),
            "nothing else of the answer moves"
        );
        assert_eq!(marked(&mine, "b", "m"), None, "it says so already");
        // The variants of this remote's theme: its own meter.
        let variants = lead::Themes {
            title: "b".into(),
            folder: "b".into(),
            serial: 5,
            items: vec![item("b", "m", false), item("b", "n", true)],
            modes: Vec::new(),
        };
        let mine = marked(&variants, "b", "m").expect("the marks move");
        assert_eq!(
            mine.items.iter().map(|i| i.on_show).collect::<Vec<_>>(),
            [true, false]
        );
        // The variants of another theme: none of them is on show here,
        // whatever the player shows.
        let others = lead::Themes {
            title: "a".into(),
            folder: "a".into(),
            serial: 6,
            items: vec![item("a", "m", true)],
            modes: Vec::new(),
        };
        assert!(!marked(&others, "b", "m").unwrap().items[0].on_show);
    }

    #[test]
    fn a_themes_word_is_its_folder_without_the_size_as_the_player_words_it() {
        assert_eq!(theme_word("1280x720_glass_theatre"), "glass theatre");
        assert_eq!(theme_word("1920x1080_g5_CdTouch"), "g5 CdTouch");
        assert_eq!(theme_word("my_theme"), "my theme");
        assert_eq!(theme_word("1280x720"), "1280x720", "no name after the size");
        assert_eq!(theme_word("1280x720_"), "1280x720_", "an empty word");
        assert_eq!(theme_word("x720_a"), "x720 a", "no width, no size");
        assert_eq!(theme_word("12x_a"), "12x a", "no height, no size");
    }

    fn theme(folder: &str, meters: &[&str]) -> LocalTheme {
        LocalTheme {
            folder: folder.into(),
            meters: meters.iter().map(|m| m.to_string()).collect(),
            spectrum: false,
            width: None,
            height: None,
            problem: None,
            denied: false,
        }
    }

    #[test]
    fn a_folders_answer_has_the_shape_of_the_players() {
        let list = [
            theme("1280x400_wide", &["blue", "red"]),
            theme("1280x720_one", &["only"]),
            theme("1280x720_unread", &[]),
        ];
        let picture = |theme: &str, meter: &str| {
            if theme == "1280x400_wide" {
                format!("/p/{theme}/{meter}")
            } else {
                String::new()
            }
        };
        let themes = folder_answer(&list, "", 9, &picture);
        assert_eq!(
            (themes.title.as_str(), themes.folder.as_str(), themes.serial),
            ("Themes", "", 9)
        );
        let rows: Vec<_> = themes
            .items
            .iter()
            .map(|i| {
                (
                    i.title.as_str(),
                    i.subtitle.as_str(),
                    i.folder.as_str(),
                    i.art_file.as_str(),
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                (
                    "wide",
                    "2 variants",
                    "1280x400_wide",
                    "/p/1280x400_wide/blue"
                ),
                ("one", "1 variant", "1280x720_one", ""),
                ("unread", "0 variants", "1280x720_unread", ""),
            ]
        );
        assert!(themes
            .items
            .iter()
            .all(|i| i.art.is_empty() && i.meter.is_empty() && !i.on_show));
        // One theme's variants.
        let variants = folder_answer(&list, "1280x400_wide", 10, &picture);
        assert_eq!(
            (
                variants.title.as_str(),
                variants.folder.as_str(),
                variants.serial
            ),
            ("wide", "1280x400_wide", 10)
        );
        let rows: Vec<_> = variants
            .items
            .iter()
            .map(|i| (i.title.as_str(), i.meter.as_str(), i.art_file.as_str()))
            .collect();
        assert_eq!(
            rows,
            [
                ("blue", "blue", "/p/1280x400_wide/blue"),
                ("red", "red", "/p/1280x400_wide/red")
            ]
        );
        // A theme the folder does not hold: an answer with nothing in it.
        assert!(folder_answer(&list, "gone", 11, &picture).items.is_empty());
    }

    #[test]
    fn the_players_list_leaves_out_themes_without_a_meter() {
        let value = serde_json::json!({ "themes": [
            { "folder": "a", "meters": ["m"] },
            { "folder": "bare", "meters": [], "empty": true },
            { "folder": "b", "meters": ["n"], "empty": false },
        ]});
        assert_eq!(folders_in(&value), ["a", "b"]);
        assert!(folders_in(&serde_json::json!({})).is_empty());
    }

    #[test]
    fn a_drawn_picture_is_put_in_place_and_a_run_that_gave_up_is_quoted() {
        let base = std::env::temp_dir().join(format!("glass-gallery-put-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("to")).unwrap();
        // Moved where it can be.
        let from = base.join("a.thumb.png");
        std::fs::write(&from, b"png").unwrap();
        let to = base.join("to").join("a.thumb.png");
        assert_eq!(put_in_place(&from, &to), Ok(()));
        assert_eq!(std::fs::read(&to).unwrap(), b"png");
        assert!(!from.exists(), "moved, not left behind");
        // Over one that is there already: the newer drawing stands.
        std::fs::write(&from, b"newer").unwrap();
        assert_eq!(put_in_place(&from, &to), Ok(()));
        assert_eq!(std::fs::read(&to).unwrap(), b"newer");
        // Nothing to put: said with the system's word, after its tries.
        let refused = put_in_place(&base.join("absent.png"), &to).unwrap_err();
        assert!(
            refused.starts_with("not moved (") && refused.contains("not copied ("),
            "{refused}"
        );
        // A run's last words are its last line that says something.
        let said = base.join("said.txt");
        assert_eq!(last_words(&said), None, "it said nothing");
        std::fs::write(
            &said,
            "glass: frame.rate=30\nglass: the snapshot run wrote no picture\n\n  \n",
        )
        .unwrap();
        assert_eq!(
            last_words(&said).as_deref(),
            Some("glass: the snapshot run wrote no picture")
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn the_way_is_this_remotes_word_in_every_row_and_never_the_players() {
        let way = |mode: &str| word(&command("theme", serde_json::json!({ "mode": mode })));
        assert_eq!(way("follow"), Some(Word::Way(Whose::Player)));
        assert_eq!(way("own"), Some(Word::Way(Whose::Own)));
        assert_eq!(way("local"), Some(Word::Way(Whose::Folder)));
        assert_eq!(way("else"), None, "a way nobody knows is no word");
        assert_eq!(
            word(&command(
                "theme",
                serde_json::json!({ "mode": "else", "folder": "1280x720_a" })
            )),
            Some(Word::Pick {
                folder: "1280x720_a".into(),
                meter: None
            }),
            "a pick stays a pick"
        );
        // Every row of the table takes it here: a remote that follows too,
        // whose every other word is the player's.
        for choice in [
            follow(),
            own("1280x720_a", random(60, false)),
            local("1280x720_b", random(60, false)),
        ] {
            for to in [Whose::Player, Whose::Own, Whose::Folder] {
                let expected = if to == whose(&choice) {
                    Deed::Nothing
                } else {
                    Deed::Way(to)
                };
                assert_eq!(deed(&choice, &Word::Way(to)), expected, "{choice:?} {to:?}");
            }
        }
    }

    #[test]
    fn the_ways_are_named_for_the_header_only_where_the_labels_are_on() {
        assert!(
            ways(&follow(), false, true).is_empty(),
            "off: nothing of it is shown"
        );
        let shown =
            |choice: &ThemeChoice, folder_named: bool| -> Vec<(String, String, bool, bool)> {
                ways(choice, true, folder_named)
                    .into_iter()
                    .map(|w| (w.id, w.title, w.on, w.open))
                    .collect()
            };
        let row = |id: &str, title: &str, on: bool, open: bool| {
            (id.to_string(), title.to_string(), on, open)
        };
        assert_eq!(
            shown(&follow(), true),
            [
                row("follow", "Player", true, true),
                row("own", "Own", false, true),
                row("local", "Folder", false, true)
            ]
        );
        // No folder named in the settings: that way cannot be chosen.
        assert_eq!(
            shown(&own("1280x720_a", random(60, false)), false),
            [
                row("follow", "Player", false, true),
                row("own", "Own", true, true),
                row("local", "Folder", false, false)
            ]
        );
        assert_eq!(
            shown(&local("1280x720_b", random(60, false)), true)[2],
            row("local", "Folder", true, true)
        );
    }

    #[test]
    fn an_answer_is_dressed_with_the_ways_and_this_remotes_marks_once() {
        let theirs = lead::Themes {
            title: "Themes".into(),
            folder: String::new(),
            serial: 4,
            items: vec![
                lead::ThemeItem {
                    folder: "1280x720_a".into(),
                    on_show: true,
                    ..Default::default()
                },
                lead::ThemeItem {
                    folder: "1280x720_b".into(),
                    ..Default::default()
                },
            ],
            modes: Vec::new(),
        };
        let on_show =
            |t: &lead::Themes| -> Vec<bool> { t.items.iter().map(|i| i.on_show).collect() };
        // A remote that follows: the player's marks stand, the ways are added.
        let header = ways(&follow(), true, true);
        let seen = dressed(&theirs, None, "", &header).expect("the ways are new");
        assert_eq!(
            (on_show(&seen), seen.modes.len(), seen.serial),
            (vec![true, false], 3, 4)
        );
        assert_eq!(dressed(&seen, None, "", &header), None, "dressed once");
        // A remote with a theme of its own: its marks and the ways together.
        let header = ways(&own("1280x720_b", random(60, false)), true, false);
        let seen = dressed(&theirs, Some("1280x720_b"), "", &header).expect("marks and ways");
        assert_eq!(on_show(&seen), [false, true]);
        assert!(seen.modes[1].on && !seen.modes[2].open);
        assert_eq!(dressed(&seen, Some("1280x720_b"), "", &header), None);
        // The labels off: an answer is marked as before and carries no way.
        let seen = dressed(&theirs, Some("1280x720_b"), "", &[]).expect("marks alone");
        assert!(seen.modes.is_empty());
        assert_eq!(
            dressed(&theirs, None, "", &[]),
            None,
            "nothing to add, nothing changed"
        );
    }

    #[test]
    fn a_change_of_the_way_finds_what_that_way_had_last_or_a_first_theme() {
        let list =
            |names: &[&str]| -> Vec<String> { names.iter().map(|n| n.to_string()).collect() };
        let mut kept = Kept::default();
        // The player's: as last followed, the same meter shown unless that was off.
        assert_eq!(chosen(Whose::Player, &kept, &[], None), Some(follow()));
        kept.keep(&ThemeChoice::Follow { same_meter: false });
        assert_eq!(
            chosen(Whose::Player, &kept, &[], None),
            Some(ThemeChoice::Follow { same_meter: false })
        );
        // An own theme, none kept: the one the player shows, as the screen stands.
        let theirs = list(&["1280x720_a", "1280x720_b", "1280x720_c"]);
        assert_eq!(
            chosen(Whose::Own, &kept, &theirs, Some("1280x720_b")),
            Some(own("1280x720_b", MeterChoice::default()))
        );
        assert_eq!(
            chosen(Whose::Own, &kept, &theirs, Some("gone")),
            Some(own("1280x720_a", MeterChoice::default())),
            "the list's first where the player's own is not in it"
        );
        // One kept: that one, with its meters, while the player still has it.
        let mine = own(
            "1280x720_c",
            MeterChoice::Single {
                name: "blue".into(),
            },
        );
        kept.keep(&mine);
        assert_eq!(
            chosen(Whose::Own, &kept, &theirs, Some("1280x720_b")),
            Some(mine)
        );
        assert_eq!(
            chosen(
                Whose::Own,
                &kept,
                &list(&["1280x720_a"]),
                Some("1280x720_a")
            ),
            Some(own("1280x720_a", MeterChoice::default())),
            "a kept theme the player no longer has is not gone back to"
        );
        // A folder's: the kept one where the folder still holds it, else its first.
        let here = list(&["1280x400_wide", "1280x720_mine"]);
        assert_eq!(
            chosen(Whose::Folder, &kept, &here, None),
            Some(local("1280x400_wide", MeterChoice::default()))
        );
        let last = local("1280x720_mine", random(90, true));
        kept.keep(&last);
        assert_eq!(chosen(Whose::Folder, &kept, &here, None), Some(last));
        // Nothing to take that way: nothing is set.
        assert_eq!(chosen(Whose::Folder, &kept, &[], None), None);
        assert_eq!(
            chosen(Whose::Own, &Kept::default(), &[], Some("1280x720_a")),
            None
        );
    }

    #[test]
    fn a_remote_that_follows_names_its_ways_on_the_players_answer() {
        use intake::Source as _;
        let base = std::env::temp_dir().join(format!("glass-gallery-ways-{}", std::process::id()));
        let mut run = Run::new(&base.join("cache"), None);
        // The player's answer comes; the header's ways are put on it once.
        let mut source = TapSource::new(8, 1.0).without_player();
        source.answer_themes(lead::Themes {
            title: "Themes".into(),
            folder: String::new(),
            serial: 9,
            items: vec![lead::ThemeItem {
                folder: "1280x720_a".into(),
                on_show: true,
                ..Default::default()
            }],
            modes: Vec::new(),
        });
        let header = ways(&follow(), true, false);
        let mut input = source.poll();
        run.tick(None, "", &header, &mut source, &mut input);
        let seen = input.themes.clone().expect("the answer");
        assert_eq!(seen.modes, header);
        assert!(seen.items[0].on_show, "the player's own mark stands");
        let mut input = source.poll();
        let held = input.themes.clone().unwrap();
        run.tick(None, "", &header, &mut source, &mut input);
        assert!(Arc::ptr_eq(&held, input.themes.as_ref().unwrap()), "once");
        // With no ways and no theme of its own, a remote leaves the answer alone.
        let mut plain = Run::new(&base.join("cache"), None);
        let mut source = TapSource::new(8, 1.0).without_player();
        source.answer_themes(lead::Themes::default());
        let mut input = source.poll();
        let before = input.themes.clone().unwrap();
        plain.tick(None, "", &[], &mut source, &mut input);
        assert!(Arc::ptr_eq(&before, input.themes.as_ref().unwrap()));
    }

    #[test]
    fn the_word_on_the_way_is_refused_while_the_labels_are_off_and_taken_while_on() {
        let dir = std::env::temp_dir().join(format!("glass-gallery-word-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mine = own(
            "1280x720_mine",
            MeterChoice::Single {
                name: "blue".into(),
            },
        );
        let mut config = config::RemoteConfig::default();
        config.put_player(config::Player {
            host: "player.local".into(),
            manager_port: 5582,
            name: String::new(),
            theme: mine.clone(),
            theme_kept: Default::default(),
        });
        let app = RemoteApp::new(dir.join("config.json"), dir.join("cache"), config);
        let mut run = Run::new(&dir.join("cache"), None);
        let ask = command("themes", serde_json::json!({ "folder": "", "serial": 5 }));
        let to_player = command("theme", serde_json::json!({ "mode": "follow" }));
        let theme_now = |app: &RemoteApp| app.config().player().map(|(_, p)| p.theme.clone());
        // The gallery asks: on a remote with an own theme that is the player's to answer.
        assert!(!run.command(&app, "http://127.0.0.1:9", &ask));
        // Off: the word is taken here, never the player's, and nothing changes.
        let before = app.generation();
        assert!(run.command(&app, "http://127.0.0.1:9", &to_player));
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(
            (theme_now(&app), app.generation()),
            (Some(mine.clone()), before)
        );
        // On: this remote follows the player from now, what it had is kept,
        // and the gallery's ask stands for the session that begins again.
        app.update(|c| c.theme_labels = true).unwrap();
        assert!(run.command(&app, "http://127.0.0.1:9", &to_player));
        for _ in 0..100 {
            if theme_now(&app) != Some(mine.clone()) {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(theme_now(&app), Some(follow()));
        let config = app.config();
        assert_eq!(config.player().unwrap().1.theme_kept.own, Some(mine));
        assert_eq!(run.standing(), Some((String::new(), 5)));
        // The way in force: taken, and nothing to do.
        let generation = app.generation();
        assert!(run.command(&app, "http://127.0.0.1:9", &to_player));
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(app.generation(), generation);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_gallerys_ask_stands_for_the_session_that_begins_again_until_a_pick_leaves_it() {
        let dir =
            std::env::temp_dir().join(format!("glass-gallery-standing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut config = config::RemoteConfig::default();
        config.put_player(config::Player {
            host: "player.local".into(),
            manager_port: 5582,
            name: String::new(),
            theme: follow(),
            theme_kept: Default::default(),
        });
        let app = RemoteApp::new(dir.join("config.json"), dir.join("cache"), config);
        // The session before left an ask standing: this one offers it as
        // the face's command was, until it is taken or sent.
        let mut run = Run::new(&dir.join("cache"), Some((String::new(), 9)));
        let again = run.again().expect("the standing ask");
        assert_eq!(again.name, "themes");
        assert_eq!(
            again.value,
            Some(serde_json::json!({ "folder": "", "serial": 9 }))
        );
        assert!(run.again().is_some(), "offered until it is answered");
        run.asked_again();
        assert!(run.again().is_none());
        assert_eq!(
            run.standing(),
            Some((String::new(), 9)),
            "and handed on in its turn: the face asked once, sessions ago"
        );
        // The face asks for a theme's variants: that is what stands now.
        let ask = command(
            "themes",
            serde_json::json!({ "folder": "1280x720_a", "serial": 10 }),
        );
        assert!(
            !run.command(&app, "http://127.0.0.1:9", &ask),
            "the player's to answer"
        );
        assert_eq!(run.standing(), Some(("1280x720_a".to_string(), 10)));
        // A pick is the gallery's last word, whoever takes it (here the
        // player, whom this remote follows): the face leaves the gallery,
        // and no ask stands for the session that begins again.
        let pick = command(
            "theme",
            serde_json::json!({ "folder": "1280x720_a", "meter": "blue" }),
        );
        assert!(!run.command(&app, "http://127.0.0.1:9", &pick));
        assert_eq!(run.standing(), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_newest_answer_is_the_one_the_face_sees() {
        use intake::Source as _;
        let base = std::env::temp_dir().join(format!("glass-gallery-tick-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let templates = base.join("themes");
        for (folder, text) in [("1280x720_one", "[a]\n"), ("1280x720_two", "[b]\n")] {
            std::fs::create_dir_all(templates.join(folder)).unwrap();
            std::fs::write(templates.join(folder).join("meters.txt"), text).unwrap();
        }
        let list = vec![theme("1280x720_one", &["a"]), theme("1280x720_two", &["b"])];
        let mut run = Run::new(&base.join("cache"), None);
        let mut source = TapSource::new(8, 1.0).without_player();
        let pictures = |t: &lead::Themes| -> Vec<bool> {
            t.items.iter().map(|i| !i.art_file.is_empty()).collect()
        };
        let on_show =
            |t: &lead::Themes| -> Vec<bool> { t.items.iter().map(|i| i.on_show).collect() };

        // The gallery was asked and answered, no picture drawn yet; the
        // answer is held as it was made, the one on show not yet marked,
        // which is how a frame finds it when the next thing happens at once.
        source.answer_themes(folder_answer(&list, "", 7, &|_, _| String::new()));
        run.asked = Some(Asked {
            folder: String::new(),
            serial: 7,
            templates: templates.clone(),
            list: list.clone(),
            landed: 0,
        });
        // A picture lands, as the drawing leaves it, before the next frame.
        let thumb = run
            .previews
            .dir(&templates)
            .join("1280x720_one")
            .join("a.thumb.png");
        std::fs::create_dir_all(thumb.parent().unwrap()).unwrap();
        std::fs::write(&thumb, b"png").unwrap();
        run.previews.landed.fetch_add(1, Ordering::AcqRel);
        let mut input = source.poll();
        assert_eq!(pictures(input.themes.as_ref().unwrap()), [false, false]);
        run.tick(Some("1280x720_two"), "b", &[], &mut source, &mut input);
        let seen = input.themes.clone().expect("an answer in this frame");
        assert_eq!(
            (pictures(&seen), on_show(&seen)),
            (vec![true, false], vec![false, true]),
            "the picture that landed, on the answer marked as this remote's"
        );
        let held = source.poll().themes.expect("the answer held");
        assert_eq!(
            (pictures(&held), on_show(&held), held.serial),
            (vec![true, false], vec![false, true], 7),
            "the next frame holds it too: the answer before it was not put over it"
        );

        // A frame with nothing new changes nothing.
        let mut input = source.poll();
        run.tick(Some("1280x720_two"), "b", &[], &mut source, &mut input);
        assert!(Arc::ptr_eq(&held, input.themes.as_ref().unwrap()));

        // A new ask is answered (a theme's variants, its picture in hand)
        // in the frame in which the remote's own theme changed, so the
        // answer the frame holds wants other marks: the new answer stands.
        let (tx, rx) = mpsc::channel();
        tx.send(Read {
            folder: "1280x720_one".into(),
            serial: 8,
            templates: templates.clone(),
            list: Ok(list.clone()),
        })
        .unwrap();
        run.reading = Some(rx);
        let mut input = source.poll();
        run.tick(Some("1280x720_one"), "a", &[], &mut source, &mut input);
        let seen = input.themes.clone().expect("the new ask's answer");
        assert_eq!(
            (
                seen.serial,
                seen.folder.as_str(),
                pictures(&seen),
                on_show(&seen)
            ),
            (8, "1280x720_one", vec![true], vec![true]),
            "the variants asked for, the one on show marked"
        );
        assert_eq!(source.poll().themes.map(|t| t.serial), Some(8));

        // Without a new answer the one held is marked anew as the meter on
        // show changes.
        let mut input = source.poll();
        run.tick(Some("1280x720_one"), "z", &[], &mut source, &mut input);
        assert_eq!(on_show(input.themes.as_ref().unwrap()), [false]);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn an_apps_starter_is_the_one_beside_its_unpacked_library() {
        let base =
            std::env::temp_dir().join(format!("glass-gallery-starter-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let libraries = base.join("lib").join("arm64");
        std::fs::create_dir_all(&libraries).unwrap();
        let library = libraries.join("libmain.so");
        // An app built without a starter: said, with where it was looked for.
        let none = starter_beside(&library).unwrap_err();
        assert!(
            none.starts_with("the app carries no starter (") && none.contains(STARTER),
            "{none}"
        );
        // Beside the library, where the app's libraries are unpacked.
        std::fs::write(libraries.join(STARTER), b"elf").unwrap();
        assert_eq!(starter_beside(&library), Ok(libraries.join(STARTER)));
        // Libraries left inside the package: nothing is unpacked to run,
        // whatever lies where the package is.
        let packed = base.join("base.apk!/lib/arm64-v8a/libmain.so");
        let inside = starter_beside(&packed).unwrap_err();
        assert!(
            inside.starts_with("the app's libraries are not unpacked on this device ("),
            "{inside}"
        );
        // A library's name without a folder leads nowhere.
        let bare = starter_beside(Path::new("libmain.so")).unwrap_err();
        assert!(
            bare.starts_with("the app's library has no folder ("),
            "{bare}"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_preview_is_fresh_until_the_themes_text_is_newer() {
        let base = std::env::temp_dir().join(format!("glass-gallery-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let templates = base.join("themes");
        let text = templates.join("1280x400_wide").join("meters.txt");
        std::fs::create_dir_all(text.parent().unwrap()).unwrap();
        std::fs::write(&text, "[blue]\n").unwrap();
        let previews = Previews::new(&base.join("cache"));
        assert_eq!(previews.fresh(&templates, "1280x400_wide", "blue"), None);
        assert_eq!(previews.picture(&templates, "1280x400_wide", "blue"), "");
        // Drawn after the text: fresh, by the snapshot's own file name.
        let file = previews
            .dir(&templates)
            .join("1280x400_wide")
            .join("a_b.thumb.png");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, b"png").unwrap();
        assert_eq!(
            previews.fresh(&templates, "1280x400_wide", "a/b"),
            Some(file.clone()),
            "a meter's name with a slash is kept as the display names it"
        );
        // The text written again later: the preview is stale.
        let later = std::time::SystemTime::now() + Duration::from_secs(3600);
        std::fs::File::options()
            .write(true)
            .open(&text)
            .and_then(|f| f.set_modified(later))
            .unwrap();
        assert_eq!(previews.fresh(&templates, "1280x400_wide", "a/b"), None);
        // Another folder's previews are kept apart, by this version.
        assert_ne!(previews.dir(&templates), previews.dir(&base.join("other")));
        assert!(previews
            .dir(&templates)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with(concat!(env!("CARGO_PKG_VERSION"), "-")));
        // Another version's previews go.
        let old = base.join("cache").join("local-previews").join("0.0.1-abc");
        std::fs::create_dir_all(&old).unwrap();
        forget_others(
            &base.join("cache").join("local-previews"),
            concat!(env!("CARGO_PKG_VERSION"), "-"),
        );
        assert!(!old.exists() && file.exists());
        let _ = std::fs::remove_dir_all(&base);
    }
}
