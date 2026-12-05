//! The display as an Android app's native side. SDL's activity loads
//! `libSDL2.so` and the app's `libmain.so` and calls `SDL_main` there with
//! the arguments the activity gives; that library, Glass's own or one that
//! brings a face, hands them on to [`enter`]. Nothing here draws: it points
//! the display at the app's own storage and runs it as a remote.
//!
//! An app is no program that can be started a second time, as a remote on
//! a desktop starts itself to draw a folder theme's previews. The app
//! carries a starter for that among its libraries, a small program Android
//! lets an app run from there; it loads this library and calls
//! [`glass_draw`] with its arguments.

use std::ffi::{c_char, c_int, CStr, CString};
use std::path::PathBuf;
use std::process::ExitCode;

use crate::{run_with, Overlay};

extern "C" {
    fn SDL_AndroidGetInternalStoragePath() -> *const c_char;
    fn SDL_SetHint(name: *const c_char, value: *const c_char) -> c_int;
    fn SDL_AndroidSendMessage(command: u32, param: c_int) -> c_int;
    fn SDL_OpenURL(url: *const c_char) -> c_int;
    fn SDL_GetError() -> *const c_char;
}

/// Open an address the system's way: SDL's activity asks Android to show
/// it, and Android starts the browser the user has set as theirs. It asks
/// for no permission. An error where Android has nothing that opens an
/// address, in SDL's words.
pub fn open_address(url: &str) -> Result<(), String> {
    let c = CString::new(url).map_err(|_| "the address holds a zero byte".to_string())?;
    // SAFETY: a zero-terminated string that lives across the call; SDL is
    // up, since the display draws through it.
    if unsafe { SDL_OpenURL(c.as_ptr()) } == 0 {
        return Ok(());
    }
    // SAFETY: SDL's own error text, a zero-terminated string it owns.
    let said = unsafe { CStr::from_ptr(SDL_GetError()) }
        .to_string_lossy()
        .into_owned();
    Err(if said.is_empty() {
        "Android opened nothing for the address".to_string()
    } else {
        said
    })
}

/// The message to the app's activity that opens Android's own question
/// or screen where the app is given access to the device's files:
/// `COMMAND_USER + 1` on the Java side (GlassActivity).
const ASK_STORAGE_ACCESS: u32 = 0x8001;
static ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// What the activity told of the access: 0 nothing yet, 1 given, 2 not.
static ACCESS: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
/// The API level of the Android this runs on, as the activity told it; 0 before.
static API: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// What the activity calls (`GlassActivity.storageAccess`) at its start,
/// whenever the app comes to the front and with every answer to the
/// permission's question: whether the app has access to the device's
/// files, and the API level of the Android it runs on. Nothing of Java's
/// is touched: the two values are all there is.
#[no_mangle]
pub extern "system" fn Java_io_github_foonerd_glass_GlassActivity_storageAccess(
    _env: *mut std::ffi::c_void,
    _class: *mut std::ffi::c_void,
    given: u8,
    api: i32,
) {
    use std::sync::atomic::Ordering;
    ACCESS.store(if given != 0 { 1 } else { 2 }, Ordering::Release);
    API.store(api, Ordering::Release);
}

/// Whether the app has access to the device's files, as the activity
/// last told it: Android lets an app read what other apps put under
/// Download only with it, and a theme from a folder on the device lies
/// there. `None` before the activity said anything.
pub fn storage_access() -> Option<bool> {
    match ACCESS.load(std::sync::atomic::Ordering::Acquire) {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

/// The API level of the Android this runs on; 0 before the activity told it.
pub fn api_level() -> i32 {
    API.load(std::sync::atomic::Ordering::Acquire)
}

/// Ask the activity to put Android's question for access to the device's
/// files. `again` for a user's own act, asked every time; without it, as
/// from the display's own start, once per start of the app: a session
/// starts again with every setting applied, and the screen would come
/// back with each. The activity does nothing when the access is there
/// already, and waits for the app to be in front where it is not. Whether
/// the activity was asked.
pub fn ask_storage_access(again: bool) -> bool {
    let before = ASKED.swap(true, std::sync::atomic::Ordering::AcqRel);
    if before && !again {
        return false;
    }
    // SAFETY: SDL's own call, made from any thread (one SDL did not start
    // is attached to Java by it); it posts a message to the activity's
    // handler and reads nothing of ours. Zero is SDL's word for sent.
    unsafe { SDL_AndroidSendMessage(ASK_STORAGE_ACCESS, 0) == 0 }
}

#[allow(unused_unsafe)]
fn set_env(name: &str, value: &str) {
    // SAFETY: called on the first thread before any other thread exists,
    // which is what setting the environment asks for.
    unsafe { std::env::set_var(name, value) };
}

/// What an app's `SDL_main` does: the display as a remote, with the face
/// the app was built with over it, or none. The return value is only
/// logged by SDL.
///
/// # Safety
///
/// `argv` holds `argc` C strings, as SDL passes them.
pub unsafe fn enter(
    argc: c_int,
    argv: *const *const c_char,
    face: Option<Box<dyn Overlay>>,
) -> c_int {
    // The app's files directory holds the configuration and what is brought
    // from players: the display reads XDG_CONFIG_HOME and XDG_CACHE_HOME first.
    let storage = SDL_AndroidGetInternalStoragePath();
    if !storage.is_null() {
        let dir = CStr::from_ptr(storage).to_string_lossy().into_owned();
        set_env("XDG_CONFIG_HOME", &format!("{dir}/config"));
        set_env("XDG_CACHE_HOME", &format!("{dir}/cache"));
        // The system's temp folder on Android, /data/local/tmp, is the
        // shell's and closed to an app: what the display keeps for a while,
        // the album art it fetches among it, goes under the app's cache.
        let tmp = format!("{dir}/cache/tmp");
        let _ = std::fs::create_dir_all(&tmp);
        set_env("TMPDIR", &tmp);
    }
    // A meter theme is landscape; the window turns with the device within that.
    if let (Ok(name), Ok(value)) = (
        CString::new("SDL_ORIENTATIONS"),
        CString::new("LandscapeLeft LandscapeRight"),
    ) {
        SDL_SetHint(name.as_ptr(), value.as_ptr());
    }
    let mut args = arguments(argc, argv);
    if !args.iter().any(|a| a == "--remote") {
        args.insert(1, "--remote".to_string());
    }
    let _ = run_with(args, face);
    0
}

/// The arguments as a command line would give them, the program's name
/// first; "glass" stands in where there is none.
///
/// # Safety
///
/// `argv` holds `argc` C strings.
unsafe fn arguments(argc: c_int, argv: *const *const c_char) -> Vec<String> {
    let count = usize::try_from(argc).unwrap_or(0);
    let mut args: Vec<String> = (0..count)
        .filter_map(|i| {
            let item = *argv.add(i);
            (!item.is_null()).then(|| CStr::from_ptr(item).to_string_lossy().into_owned())
        })
        .collect();
    if args.is_empty() {
        args.push("glass".to_string());
    }
    args
}

/// What the app's starter calls: the display run once with the arguments
/// given, as a program's command line names them, with no window, no
/// remote and no face. This is the run that draws a folder theme's
/// previews for the gallery. The environment is the app's own, handed down
/// by the app that started the starter, so the theme, its fonts and the
/// app's storage are found as the app finds them. Nothing of SDL's or of
/// the activity's is touched: there is no activity in the starter. The
/// answer is the run's exit code.
///
/// # Safety
///
/// `argv` holds `argc` C strings, as a program's `main` is given them.
#[no_mangle]
pub unsafe extern "C" fn glass_draw(argc: c_int, argv: *const *const c_char) -> c_int {
    code_of(run_with(arguments(argc, argv), None))
}

/// An exit code as the number a program ends with. The standard library
/// keeps the number to itself and lets two codes be compared, so it is
/// found among the 256 there are; one that is none of them is a failure.
fn code_of(code: ExitCode) -> c_int {
    (0..=u8::MAX)
        .find(|n| ExitCode::from(*n) == code)
        .map_or(1, c_int::from)
}

/// The file of this library as the system's loader names it: a path under
/// the folder the app's libraries are unpacked to, or one inside the app's
/// package where they are not.
pub fn library_file() -> Result<PathBuf, String> {
    let mut info = libc::Dl_info {
        dli_fname: std::ptr::null(),
        dli_fbase: std::ptr::null_mut(),
        dli_sname: std::ptr::null(),
        dli_saddr: std::ptr::null_mut(),
    };
    // SAFETY: an address of this library's own code, and a record the
    // loader fills in; the name it gives lives as long as the library.
    let found = unsafe { libc::dladdr(library_file as *const libc::c_void, &mut info) };
    if found == 0 || info.dli_fname.is_null() {
        return Err("the app's own library was not found by the loader".to_string());
    }
    // SAFETY: a C string of the loader's, checked not null above.
    let name = unsafe { CStr::from_ptr(info.dli_fname) };
    Ok(PathBuf::from(name.to_string_lossy().into_owned()))
}
