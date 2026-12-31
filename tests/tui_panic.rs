//! A crash of the TUI must leave a usable terminal with the panic's message
//! on it (issue #71). Runs the real binary in a pseudo-terminal.

use std::fs::{self, File};
use std::io::Read;
use std::mem::MaybeUninit;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::process::{Command, Stdio};
use std::ptr;
use std::thread;
use std::time::{Duration, Instant};

const ENTER_SCREEN: &str = "\x1b[?1049h";
const LEAVE_SCREEN: &str = "\x1b[?1049l";
const SHOW_CURSOR: &str = "\x1b[?25h";
const HIDE_CURSOR: &str = "\x1b[?25l";
const PUSH_TITLE: &str = "\x1b[22;0t";
const POP_TITLE: &str = "\x1b[23;0t";

/// A pseudo-terminal of the README's size: (the terminal's end, the
/// program's end).
fn open_pty() -> (OwnedFd, OwnedFd) {
    let (mut master, mut slave) = (-1, -1);
    let size = libc::winsize {
        ws_row: 30,
        ws_col: 95,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: both descriptors are valid out-pointers, the size outlives the
    // call, and a null name and termios are allowed.
    let rc = unsafe { libc::openpty(&mut master, &mut slave, ptr::null_mut(), ptr::null(), &size) };
    assert_eq!(rc, 0, "openpty: {}", std::io::Error::last_os_error());
    for fd in [master, slave] {
        // SAFETY: a descriptor openpty just returned. Close-on-exec, so the
        // child holds only its three standard streams.
        let rc = unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
        assert_eq!(rc, 0, "fcntl: {}", std::io::Error::last_os_error());
    }
    // SAFETY: openpty succeeded, and nothing else owns either descriptor.
    unsafe { (OwnedFd::from_raw_fd(master), OwnedFd::from_raw_fd(slave)) }
}

/// The terminal's input, output, control and local modes.
fn modes(tty: &OwnedFd) -> [libc::tcflag_t; 4] {
    let mut t = MaybeUninit::<libc::termios>::uninit();
    // SAFETY: an open descriptor and a valid out-pointer.
    let rc = unsafe { libc::tcgetattr(tty.as_raw_fd(), t.as_mut_ptr()) };
    assert_eq!(rc, 0, "tcgetattr: {}", std::io::Error::last_os_error());
    // SAFETY: tcgetattr succeeded, so it filled the struct.
    let t = unsafe { t.assume_init() };
    [t.c_iflag, t.c_oflag, t.c_cflag, t.c_lflag]
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build has the trigger, SCARLETT_TUI_TEST_PANIC"
)]
fn a_panic_leaves_its_message_on_a_restored_terminal() {
    let state_home =
        std::env::temp_dir().join(format!("scarlett-tui-it-panic-{}", std::process::id()));
    let _ = fs::remove_dir_all(&state_home);
    fs::create_dir_all(&state_home).expect("temp state folder");

    let (master, slave) = open_pty();
    let before = modes(&slave);
    assert_ne!(before[3] & libc::ICANON, 0, "a new terminal is not raw");
    let stdio = || Stdio::from(slave.try_clone().expect("clone the terminal"));
    let mut child = Command::new(env!("CARGO_BIN_EXE_scarlett-tui"))
        .args(["--card", "999"])
        .env("SCARLETT_TUI_TEST_PANIC", "1")
        .env("TERM", "xterm-256color")
        .env("XDG_STATE_HOME", &state_home)
        .env("SCARLETT_TUI_LOG", "off")
        .env_remove("RUST_BACKTRACE")
        .stdin(stdio())
        .stdout(stdio())
        .stderr(stdio())
        .spawn()
        .expect("spawn the TUI");

    // Read while it runs, or a full terminal buffer would stop it. The read
    // ends with an error (EIO) once the last copy of `slave` is closed.
    let reader = thread::spawn(move || {
        let (mut seen, mut buf) = (Vec::new(), [0; 4096]);
        let mut master = File::from(master);
        while let Ok(n @ 1..) = master.read(&mut buf) {
            seen.extend_from_slice(&buf[..n]);
        }
        seen
    });
    let deadline = Instant::now() + Duration::from_secs(30);
    let status = loop {
        if let Some(status) = child.try_wait().expect("wait for the TUI") {
            break status;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("the TUI did not panic within 30 s");
        }
        thread::sleep(Duration::from_millis(20));
    };
    let after = modes(&slave);
    drop(slave);
    let seen = reader.join().expect("read the terminal");
    let seen = String::from_utf8_lossy(&seen);
    let _ = fs::remove_dir_all(&state_home);

    assert_eq!(status.code(), Some(101), "a panic's exit code\n{seen:?}");
    assert_eq!(after, before, "raw mode is off, every mode as before");

    let (_, tui) = seen.split_once(ENTER_SCREEN).expect("took the screen");
    assert!(tui.contains("Overview"), "drew a frame: {tui:?}");
    let (on_tui_screen, main_screen) = tui.split_once(LEAVE_SCREEN).expect("gave it back");
    assert!(!on_tui_screen.contains("panicked at"), "{on_tui_screen:?}");

    // Readable: whole, with the line ends a cooked terminal makes, and
    // nothing after it that moves the cursor back over it.
    let (restore, message) = main_screen
        .split_once("thread 'main'")
        .expect("the panic's message on the main screen");
    assert!(message.contains("panicked at"), "{message:?}");
    assert!(
        message.contains("\r\ndeliberate test panic\r\n"),
        "{message:?}"
    );
    assert!(restore.contains(SHOW_CURSOR), "{restore:?}");
    assert!(!main_screen.contains(HIDE_CURSOR), "{main_screen:?}");
    let later = message.replace(SHOW_CURSOR, "");
    assert!(!later.contains('\x1b'), "only text follows: {later:?}");

    // Once each: a second pop would take another program's title.
    assert_eq!(seen.matches(PUSH_TITLE).count(), 1);
    assert_eq!(seen.matches(POP_TITLE).count(), 1);
    assert!(restore.contains(POP_TITLE), "{restore:?}");
}
