//! Installing, updating and removing voidcalc on Windows.
//!
//! As with voidframe and voidreel, the setup file is voidcalc.exe itself with a short footer after
//! it (`MAGIC` and the length of the app). Installing copies the app part into
//! `%LOCALAPPDATA%\Programs\voidcalc` and registers it with Rune's per-user installer: a Start menu
//! shortcut, an entry under Installed apps, and an `install.json` receipt. Windows runs
//! `voidcalc.exe --uninstall` to remove it, which shows the removal window.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use rune_update::win_install as wi;

use crate::setup::Event;

pub const MAGIC: &[u8; 16] = b"VOIDCALC--SETUP1";
const FOOTER: u64 = 24;
const NAME: &str = "voidcalc";
const EXE: &str = "voidcalc.exe";
/// What the removal window's temporary copy is called, before its process id.
const TEMP_COPY: &str = "voidcalc-uninstall-";

/// What this run of voidcalc.exe is for.
#[derive(Clone, Debug, PartialEq)]
pub enum Mode {
    App,
    Install,
    /// The removal window, for the install at this folder.
    Uninstall(Option<PathBuf>),
    /// The steps without a window.
    Quiet,
}

pub fn mode(args: &[String], is_setup: bool) -> Mode {
    let has = |flag: &str| args.iter().any(|a| a == flag);
    if has("--uninstall-cleanup") || has("--uninstall") && has("--quiet") {
        return Mode::Quiet;
    }
    if has("--uninstall") {
        let root = args.iter().position(|a| a == "--root").and_then(|i| args.get(i + 1));
        return Mode::Uninstall(root.map(PathBuf::from));
    }
    if is_setup {
        Mode::Install
    } else {
        Mode::App
    }
}

/// The length of the app if `exe` ends with a setup footer.
pub fn app_len(exe: &Path) -> Option<u64> {
    let mut f = File::open(exe).ok()?;
    let len = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(len.checked_sub(FOOTER)?)).ok()?;
    let mut tail = [0u8; FOOTER as usize];
    f.read_exact(&mut tail).ok()?;
    let app = u64::from_le_bytes(tail[16..].try_into().ok()?);
    (&tail[..16] == MAGIC && app > 0 && app.checked_add(FOOTER) == Some(len)).then_some(app)
}

fn product() -> wi::ProductSpec {
    let mut spec = wi::ProductSpec::new(NAME, NAME, EXE, crate::update::VERSION);
    // There are no voidcalc:// links.
    spec.scheme = String::new();
    spec
}
pub fn installed() -> Option<PathBuf> {
    wi::installed_root(&product())
}
/// Where voidcalc is installed, or where it goes by default.
pub fn default_root() -> Option<PathBuf> {
    installed().or_else(|| wi::default_root(&product()))
}
pub fn has_desktop_shortcut() -> bool {
    wi::folders::desktop().is_some_and(|d| d.join("voidcalc.lnk").exists())
}
/// Whether this is the installed copy, which can be updated in place.
pub fn is_installed_copy() -> bool {
    let exe = std::env::current_exe().ok();
    installed().zip(exe.as_deref().and_then(Path::parent)).is_some_and(|(root, dir)| wi::same_path(&root, dir))
}

/// Copy the first `len` bytes of `src`, and only replace `dest` once the copy is whole.
pub fn copy_app(src: &Path, len: u64, dest: &Path, progress: &dyn Fn(f32)) -> Result<(), String> {
    let part = dest.with_extension("exe.partial");
    let copy = || -> std::io::Result<()> {
        let mut from = File::open(src)?;
        let mut to = File::create(&part)?;
        let mut buf = vec![0u8; 1 << 18];
        let mut done = 0;
        while done < len {
            let want = ((len - done) as usize).min(buf.len());
            from.read_exact(&mut buf[..want])?;
            to.write_all(&buf[..want])?;
            done += want as u64;
            progress(done as f32 / len as f32);
        }
        to.sync_all()
    };
    if let Err(e) = copy() {
        let _ = std::fs::remove_file(&part);
        return Err(format!("Couldn't copy voidcalc: {e}"));
    }
    // Virus scanners hold new files for a moment.
    let mut last = String::new();
    for _ in 0..40 {
        match std::fs::rename(&part, dest) {
            Ok(()) => return Ok(()),
            Err(e) => last = e.to_string(),
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    let _ = std::fs::remove_file(&part);
    Err(format!("Couldn't put voidcalc in place: {last}"))
}

/// Install into `root`. Takes a moment, so run it in the background.
pub fn install(root: &Path, desktop: bool, send: &dyn Fn(Event)) {
    send(match install_steps(root, desktop, send) {
        Ok(()) => Event::Done,
        Err(e) => Event::Failed(e),
    });
}
fn install_steps(root: &Path, desktop: bool, send: &dyn Fn(Event)) -> Result<(), String> {
    let spec = product();
    let place = wi::InstallLocation::resolve(&spec, Some(root))?;
    let root = place.root().to_path_buf();
    if place.running() {
        send(Event::Step("Closing voidcalc…", 0.0));
        if !place.close_running(Duration::from_secs(8), true) {
            return Err("voidcalc is still open. Close it and try again.".into());
        }
    }
    const COPYING: &str = "Copying voidcalc…";
    send(Event::Step(COPYING, 0.0));
    std::fs::create_dir_all(&root).map_err(|e| format!("Couldn't make {}: {e}", root.display()))?;
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let len = app_len(&me).ok_or("This is not a setup file.")?;
    copy_app(&me, len, &root.join(EXE), &|f| send(Event::Step(COPYING, f * 0.85)))?;
    send(Event::Step("Adding voidcalc to the Start menu…", 0.9));
    wi::write_receipt(&spec, &root)?;
    wi::register(&spec, &root, desktop)
}

/// Remove the install at `root`, and with `data` also that folder of settings.
pub fn uninstall(root: &Path, data: Option<&Path>, send: &dyn Fn(Event)) {
    send(Event::Step("Removing voidcalc…", 0.2));
    let mut c = match std::env::current_exe() {
        Ok(me) => quiet(&me),
        Err(e) => return send(Event::Failed(e.to_string())),
    };
    let status = c.args(["--uninstall", "--quiet", "--root"]).arg(root).status();
    if !status.is_ok_and(|s| s.success()) {
        return send(Event::Failed(
            "Windows didn't let voidcalc be removed. Close voidcalc and try again.".into(),
        ));
    }
    if let Some(dir) = data {
        // Only what voidcalc wrote, then the folder if nothing else is in it.
        for file in ["state.txt", "rates.json"] {
            let _ = std::fs::remove_file(dir.join(file));
        }
        let _ = std::fs::remove_dir(dir);
    }
    send(Event::Done);
}
/// Removal without a window.
pub fn run_quiet() -> ! {
    wi::run_if_asked_with_product(|| Some(product()), || None);
    std::process::exit(0)
}

fn quiet(exe: &Path) -> Command {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut c = Command::new(exe);
    c.creation_flags(CREATE_NO_WINDOW);
    c
}
/// The removal window must not run from the folder it removes: start a copy of it in the
/// temporary folder. Returns whether it did, and this one should then exit.
pub fn hop_out_of(root: &Path) -> bool {
    let Ok(me) = std::env::current_exe() else { return false };
    if !me.parent().is_some_and(|dir| wi::same_path(dir, root)) {
        return false;
    }
    let copy = std::env::temp_dir().join(format!("{TEMP_COPY}{}.exe", std::process::id()));
    std::fs::copy(&me, &copy).is_ok()
        && quiet(&copy).args(["--uninstall", "--root"]).arg(root).current_dir(std::env::temp_dir()).spawn().is_ok()
}
/// Delete the temporary removal copy once it exits. Does nothing in any other copy.
pub fn delete_self_later() {
    let Ok(me) = std::env::current_exe() else { return };
    let ours = me.file_name().is_some_and(|n| n.to_string_lossy().starts_with(TEMP_COPY));
    if !ours || !me.starts_with(std::env::temp_dir()) {
        return;
    }
    // Try every second for a while. Passed raw, as `cmd` does not understand Rust's quoting.
    let p = me.display();
    let again = format!(
        "/d /c for /l %i in (1,1,60) do (if exist \"{p}\" (del /f /q \"{p}\" 2>nul & ping 127.0.0.1 -n 2 >nul))"
    );
    let _ = quiet(Path::new("cmd.exe")).raw_arg(again).current_dir(std::env::temp_dir()).spawn();
}
pub fn launch(root: &Path) {
    let _ = Command::new(root.join(EXE)).spawn();
}

/// Where a downloaded setup file goes.
pub fn update_folder() -> PathBuf {
    std::env::temp_dir().join("voidcalc-update")
}
pub fn sha256(file: &Path) -> Option<String> {
    let mut f = File::open(file).ok()?;
    let hash = wi::file_sha256(&mut f, &mut [0; 64 * 1024]).ok()?;
    Some(hash.iter().map(|b| format!("{b:02x}")).collect())
}

/// Let the taskbar treat the window and the Start menu shortcut as one app.
pub fn identify() {
    #[link(name = "shell32")]
    extern "system" {
        fn SetCurrentProcessExplicitAppUserModelID(id: *const u16) -> i32;
    }
    let id: Vec<u16> = NAME.encode_utf16().chain([0]).collect();
    // SAFETY: `id` ends in a zero and outlives the call.
    unsafe { SetCurrentProcessExplicitAppUserModelID(id.as_ptr()) };
}
