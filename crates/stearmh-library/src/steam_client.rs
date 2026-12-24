//! Runs the official Steam client in the background for games that need it.
//!
//! The Steamworks library inside a game talks to a running, signed-in Steam
//! client on the same machine. Without one, games that rely on it for
//! ownership checks, achievements or multiplayer quit at startup. When such a
//! game is launched, STEArMh starts the installed client with `-silent` (no
//! main window, only the tray icon) and waits until it is signed in. The
//! client keeps a sign-in of its own, so its window is shown once, the first
//! time a game needs it ([`SteamClient::sign_in`]).

use std::collections::VecDeque;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::Error;

/// How long to wait for a client STEArMh has just started. A cold start
/// checks for client updates first, which can take a while.
const START_TIMEOUT: Duration = Duration::from_secs(90);
/// How long to wait for a client that was already open, which is either about
/// to finish signing in or sitting offline or at its sign-in window.
const RUNNING_TIMEOUT: Duration = Duration::from_secs(10);
/// How long the user may take to sign in. The first start also updates the
/// client, which can take many minutes on a slow connection.
const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(30 * 60);
/// How long the client may be gone before its window counts as closed. It
/// restarts itself after an update.
const CLOSED_AFTER: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 12 });
/// Time for the client to save a new sign-in before it is asked to close.
const SAVE_TIME: Duration = Duration::from_secs(if cfg!(test) { 0 } else { 5 });
const CLOSE_TIMEOUT: Duration = Duration::from_secs(20);
const POLL_INTERVAL: Duration = Duration::from_millis(500);
/// Options for a client that stays out of sight: no main window, and no
/// friends window opening by itself.
const HIDDEN_ARGS: [&str; 2] = ["-silent", "-nofriendsui"];
/// Whether STEArMh started the client.
static STARTED: AtomicBool = AtomicBool::new(false);
/// Held while starting the client, so that two launches at once do not start
/// it twice: a second start can make an open client show its window.
static STARTING: Mutex<()> = Mutex::new(());
/// The client accepts game connections slightly after it reports a sign-in.
const SETTLE: Duration = Duration::from_secs(2);

/// Files that games built on Steamworks ship.
const STEAMWORKS_LIBRARIES: [&str; 4] = [
    "steam_api.dll",
    "steam_api64.dll",
    "libsteam_api.so",
    "libsteam_api.dylib",
];
/// Upper bound on directory entries looked at when searching a game's files.
const MAX_SCAN_ENTRIES: usize = 200_000;

/// The state of the background client when a game is about to start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Readiness {
    /// Running and signed in.
    Ready,
    /// Not signed in, or no sign-in was seen in time.
    NotSignedIn,
}

/// Whether a game uses Steamworks or Steam's DRM wrapper, and so needs a
/// Steam client running.
pub fn needs_steam_client(install_path: &Path, program: &Path) -> bool {
    has_steam_drm(program) || ships_steamworks(install_path)
}

/// Steam's DRM wrapper adds a `.bind` section to Windows executables. Section
/// names are in the headers at the start of the file.
fn has_steam_drm(program: &Path) -> bool {
    let mut head = Vec::new();
    let read = std::fs::File::open(program).and_then(|f| f.take(4096).read_to_end(&mut head));
    read.is_ok() && head.starts_with(b"MZ") && head.windows(8).any(|w| w == b".bind\0\0\0")
}

/// Whether a game's files include the Steamworks library.
///
/// Searches breadth-first, since the library usually sits near the top.
pub fn ships_steamworks(install_path: &Path) -> bool {
    let mut queue = VecDeque::from([install_path.to_owned()]);
    let mut seen = 0;
    while let Some(dir) = queue.pop_front() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            seen += 1;
            if seen > MAX_SCAN_ENTRIES {
                return false;
            }
            let name = entry.file_name();
            if STEAMWORKS_LIBRARIES
                .iter()
                .any(|l| name.eq_ignore_ascii_case(l))
            {
                return true;
            }
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                queue.push_back(entry.path());
            }
        }
    }
    false
}

/// An installed official Steam client.
#[derive(Debug, Clone)]
pub struct SteamClient {
    /// The executable, or the app bundle on macOS.
    program: PathBuf,
    /// The client's data directory, which holds its logs.
    root: PathBuf,
    /// Where the client records its process ID.
    #[cfg(not(any(windows, target_os = "macos")))]
    pid_file: PathBuf,
}

impl SteamClient {
    /// Finds the official client, or `None` if it is not installed.
    ///
    /// Flatpak and Snap copies are not used: their sandbox keeps games that
    /// run outside it from connecting.
    pub fn find() -> Option<Self> {
        let base = directories::BaseDirs::new()?;
        platform::find(base.home_dir())
    }

    pub fn is_running(&self) -> bool {
        platform::is_running(self)
    }

    /// Starts the client without a window if it is not running, then waits
    /// until it is signed in. Blocks for up to 90 seconds.
    ///
    /// A client without a remembered sign-in is not started, since it could
    /// only show its sign-in window.
    pub fn ensure_ready(&self) -> Result<Readiness, Error> {
        let _starting = STARTING.lock().unwrap_or_else(|e| e.into_inner());
        let (log_start, timeout) = if self.is_running() {
            (0, RUNNING_TIMEOUT)
        } else if !self.remembers_sign_in() {
            return Ok(Readiness::NotSignedIn);
        } else {
            // Only what the new process logs counts as its sign-in.
            let log_start = self.log_len();
            tracing::info!("starting Steam in the background");
            spawn(platform::hidden_command(&self.program))?;
            STARTED.store(true, Ordering::Relaxed);
            (log_start, START_TIMEOUT)
        };
        let started = timeout == START_TIMEOUT;
        let deadline = Instant::now() + timeout;
        loop {
            if self.is_running() && platform::signed_in(self, log_start) {
                if started {
                    std::thread::sleep(SETTLE);
                }
                return Ok(Readiness::Ready);
            }
            if Instant::now() >= deadline {
                return Ok(Readiness::NotSignedIn);
            }
            std::thread::sleep(POLL_INTERVAL);
        }
    }

    /// Whether the user has to sign in to the client before it can run hidden.
    pub fn needs_sign_in(&self) -> bool {
        !self.remembers_sign_in() && !(self.is_running() && platform::signed_in(self, 0))
    }

    /// Shows the client's own window for the user to sign in, then closes it
    /// so that [`Self::ensure_ready`] can start it hidden. Blocks until then.
    ///
    /// Returns false if the user closed the window without signing in.
    pub fn sign_in(&self) -> Result<bool, Error> {
        let _starting = STARTING.lock().unwrap_or_else(|e| e.into_inner());
        let was_running = self.is_running();
        let log_start = if was_running { 0 } else { self.log_len() };
        spawn(platform::window_command(&self.program))?;
        let deadline = Instant::now() + SIGN_IN_TIMEOUT;
        let mut last_open = Instant::now();
        while !(self.is_running() && platform::signed_in(self, log_start)) {
            if platform::is_open(self) {
                last_open = Instant::now();
            }
            if last_open.elapsed() > CLOSED_AFTER || Instant::now() >= deadline {
                return Ok(false);
            }
            std::thread::sleep(POLL_INTERVAL);
        }
        if was_running {
            return Ok(true);
        }
        STARTED.store(true, Ordering::Relaxed);
        std::thread::sleep(SAVE_TIME);
        // Without "Remember me", closing it would lose the sign-in, so the
        // window stays open for this session.
        if self.remembers_sign_in() {
            self.stop();
            let deadline = Instant::now() + CLOSE_TIMEOUT;
            while platform::is_open(self) && Instant::now() < deadline {
                std::thread::sleep(POLL_INTERVAL);
            }
        }
        Ok(true)
    }

    /// Closes the client if STEArMh started it, so nothing is left behind.
    /// A client the user opened is left alone.
    pub fn stop_if_started(&self) {
        if STARTED.load(Ordering::Relaxed) && self.is_running() {
            self.stop();
        }
    }

    fn stop(&self) {
        if let Err(e) = spawn(platform::stop_command(&self.program)) {
            tracing::warn!("could not close Steam: {e}");
        }
    }

    fn remembers_sign_in(&self) -> bool {
        std::fs::read_to_string(self.root.join("config").join("loginusers.vdf"))
            .is_ok_and(|text| has_remembered_user(&text))
    }

    fn log(&self) -> PathBuf {
        self.root.join("logs").join("connection_log.txt")
    }

    fn log_len(&self) -> u64 {
        std::fs::metadata(self.log()).map_or(0, |m| m.len())
    }
}

fn spawn(mut cmd: Command) -> Result<(), Error> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // Reap the process when it ends. It outlives STEArMh if still open.
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Whether the account last used in the client, as listed in its
/// `loginusers.vdf`, signs in again without asking.
fn has_remembered_user(text: &str) -> bool {
    let Ok(kv) = stearmh_vdf::parse_text(text) else {
        return false;
    };
    let users: Vec<_> = kv
        .obj("users")
        .into_iter()
        .flat_map(|u| u.iter())
        .filter_map(|(_, v)| v.as_object())
        .collect();
    users
        .iter()
        .find(|u| u.str("MostRecent") == Some("1"))
        .or(users.first())
        .is_some_and(|u| {
            u.str("RememberPassword") != Some("0") && u.str("AllowAutoLogin") != Some("0")
        })
}

/// Whether the client's connection log, read from byte `start`, ends in the
/// signed-in state.
#[cfg_attr(windows, allow(dead_code))]
fn log_shows_sign_in(path: &Path, start: u64) -> bool {
    const TAIL: u64 = 256 * 1024;
    let read = || -> std::io::Result<Vec<u8>> {
        let mut file = std::fs::File::open(path)?;
        let len = file.metadata()?.len();
        // A log shorter than before has been rotated: all of it is new.
        let start = if len < start { 0 } else { start };
        file.seek(SeekFrom::Start(start.max(len.saturating_sub(TAIL))))?;
        let mut buf = Vec::new();
        file.take(TAIL).read_to_end(&mut buf)?;
        Ok(buf)
    };
    read().is_ok_and(|buf| {
        String::from_utf8_lossy(&buf)
            .lines()
            .rev()
            .find_map(connection_state)
            == Some("Logged On")
    })
}

/// Reads the state from a line such as
/// `[2026-01-31 12:00:00] [Logged On, 4, 7] [U:1:22202] ...`.
fn connection_state(line: &str) -> Option<&str> {
    let (_, rest) = line.strip_prefix('[')?.split_once("] [")?;
    let (state, _) = rest.split_once(']')?;
    let (name, _) = state.split_once(',')?;
    Some(name)
}

#[cfg(windows)]
mod platform {
    use std::os::windows::process::CommandExt;

    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    use super::*;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    pub fn find(_home: &Path) -> Option<SteamClient> {
        let registered = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(r"Software\Valve\Steam")
            .and_then(|k| k.get_value::<String, _>("SteamPath"))
            .ok()
            .map(PathBuf::from);
        registered
            .into_iter()
            .chain(crate::steam_install_candidates())
            .find_map(|root| {
                let program = root.join("steam.exe");
                program.is_file().then_some(SteamClient { program, root })
            })
    }

    fn active_process(value: &str) -> u32 {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(r"Software\Valve\Steam\ActiveProcess")
            .and_then(|k| k.get_value(value))
            .unwrap_or(0)
    }

    /// The registry keeps the old process ID after a crash, so check that it
    /// still belongs to Steam.
    pub fn is_running(_client: &SteamClient) -> bool {
        let pid = active_process("pid");
        pid != 0 && lists_steam(&format!("PID eq {pid}"))
    }

    /// Also true while the client updates itself, before it records its
    /// process ID.
    pub fn is_open(_client: &SteamClient) -> bool {
        lists_steam("IMAGENAME eq steam.exe")
    }

    fn lists_steam(filter: &str) -> bool {
        Command::new("tasklist")
            .args(["/NH", "/FO", "CSV", "/FI", filter])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .is_ok_and(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .to_ascii_lowercase()
                    .contains("\"steam.exe\"")
            })
    }

    /// `ActiveUser` is the signed-in account, or 0.
    pub fn signed_in(_client: &SteamClient, _log_start: u64) -> bool {
        active_process("ActiveUser") != 0
    }

    pub fn hidden_command(program: &Path) -> Command {
        let mut cmd = Command::new(program);
        cmd.args(HIDDEN_ARGS);
        cmd
    }

    pub fn window_command(program: &Path) -> Command {
        Command::new(program)
    }

    pub fn stop_command(program: &Path) -> Command {
        let mut cmd = Command::new(program);
        cmd.arg("-shutdown");
        cmd
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;

    pub fn find(home: &Path) -> Option<SteamClient> {
        [PathBuf::from("/Applications"), home.join("Applications")]
            .into_iter()
            .map(|d| d.join("Steam.app"))
            .find(|p| p.is_dir())
            .map(|program| SteamClient {
                program,
                root: home.join("Library/Application Support/Steam"),
            })
    }

    pub fn is_running(_client: &SteamClient) -> bool {
        Command::new("pgrep")
            .args(["-x", "steam_osx"])
            .output()
            .is_ok_and(|o| o.status.success())
    }

    pub fn is_open(client: &SteamClient) -> bool {
        is_running(client)
    }

    pub fn signed_in(client: &SteamClient, log_start: u64) -> bool {
        log_shows_sign_in(&client.log(), log_start)
    }

    pub fn window_command(program: &Path) -> Command {
        let mut cmd = Command::new("open");
        cmd.arg("-a").arg(program);
        cmd
    }

    /// Steam ignores a termination signal, and quitting it with AppleScript
    /// makes macOS ask the user for permission. Its own address does neither.
    pub fn stop_command(_program: &Path) -> Command {
        let mut cmd = Command::new("open");
        cmd.args(["-g", "steam://exit"]);
        cmd
    }

    /// `-g` keeps STEArMh in front and `-j` starts the app hidden.
    pub fn hidden_command(program: &Path) -> Command {
        let mut cmd = Command::new("open");
        cmd.args(["-g", "-j", "-a"])
            .arg(program)
            .arg("--args")
            .args(HIDDEN_ARGS);
        cmd
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod platform {
    use std::os::unix::process::CommandExt;

    use super::*;

    pub fn find(home: &Path) -> Option<SteamClient> {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let program = std::env::split_paths(&path)
            .chain([PathBuf::from("/usr/bin"), PathBuf::from("/usr/games")])
            .map(|d| d.join("steam"))
            .find(|p| p.is_file())?;
        // The client maintains ~/.steam/steam as a link to its data directory.
        Some(SteamClient {
            program,
            root: home.join(".steam/steam"),
            pid_file: home.join(".steam/steam.pid"),
        })
    }

    /// The file outlives the client, so check that the process is Steam's.
    pub fn is_running(client: &SteamClient) -> bool {
        std::fs::read_to_string(&client.pid_file)
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok())
            .and_then(|pid| std::fs::read_to_string(format!("/proc/{pid}/comm")).ok())
            .is_some_and(|comm| comm.starts_with("steam"))
    }

    pub fn is_open(client: &SteamClient) -> bool {
        is_running(client)
    }

    pub fn signed_in(client: &SteamClient, log_start: u64) -> bool {
        log_shows_sign_in(&client.log(), log_start)
    }

    pub fn hidden_command(program: &Path) -> Command {
        let mut cmd = window_command(program);
        cmd.args(HIDDEN_ARGS);
        cmd
    }

    /// Its own process group keeps Ctrl+C in STEArMh's terminal from also
    /// closing Steam under a running game.
    pub fn window_command(program: &Path) -> Command {
        let mut cmd = Command::new(program);
        cmd.process_group(0);
        cmd
    }

    pub fn stop_command(program: &Path) -> Command {
        let mut cmd = Command::new(program);
        cmd.arg("-shutdown");
        cmd
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_steamworks_and_drm() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = tmp.path().join("game.exe");
        std::fs::write(&exe, b"MZ plain executable").unwrap();
        assert!(!needs_steam_client(tmp.path(), &exe));

        std::fs::write(&exe, b"MZ..text\0\0\0.bind\0\0\0").unwrap();
        assert!(needs_steam_client(tmp.path(), &exe));

        std::fs::write(&exe, b"MZ plain executable").unwrap();
        let plugins = tmp.path().join("Game_Data/Plugins/x86_64");
        std::fs::create_dir_all(&plugins).unwrap();
        std::fs::write(plugins.join("Steam_API64.dll"), b"").unwrap();
        assert!(needs_steam_client(tmp.path(), &exe));
    }

    #[test]
    fn reads_sign_in_state_from_log() {
        const ON: &str =
            "[2026-01-31 12:00:02] [Logged On, 4, 7] [U:1:22202] processing complete\n";
        const OFF: &str = "[2026-01-31 12:00:01] [Logging On, 4, 7] [U:1:22202] StartLogon\n";
        let tmp = tempfile::tempdir().unwrap();
        let log = tmp.path().join("connection_log.txt");
        assert!(!log_shows_sign_in(&log, 0));

        std::fs::write(&log, format!("{OFF}{ON}\nunrelated line\n")).unwrap();
        assert!(log_shows_sign_in(&log, 0));
        // A sign-in from an earlier run does not count.
        let len = std::fs::metadata(&log).unwrap().len();
        assert!(!log_shows_sign_in(&log, len));
        // A rotated log is read from its start.
        std::fs::write(&log, ON).unwrap();
        assert!(log_shows_sign_in(&log, len));

        std::fs::write(&log, format!("{ON}{OFF}")).unwrap();
        assert!(!log_shows_sign_in(&log, 0));
    }

    #[test]
    fn remembered_sign_in() {
        let users = |body: &str| has_remembered_user(&format!("\"users\" {{ {body} }}"));
        assert!(!users(""));
        assert!(!has_remembered_user("not a \" list"));
        assert!(users(r#""1" { "RememberPassword" "1" "MostRecent" "1" }"#));
        assert!(!users(r#""1" { "RememberPassword" "0" "MostRecent" "1" }"#));
        assert!(!users(r#""1" { "AllowAutoLogin" "0" "mostrecent" "1" }"#));
        // The account last used decides.
        assert!(!users(
            r#""1" { "RememberPassword" "1" "MostRecent" "0" }
               "2" { "RememberPassword" "0" "MostRecent" "1" }"#
        ));
    }

    /// A stand-in `steam` that records its arguments. With no arguments it is
    /// the sign-in window, where `$signs_in` decides what the user does.
    #[cfg(target_os = "linux")]
    fn stand_in(root: &Path, signs_in: bool) -> SteamClient {
        let script = r#"#!/bin/sh
cd "$(dirname "$0")"
echo "$@" >> args
if [ "$1" = -shutdown ]; then touch stop; exit; fi
rm -f stop
if [ -z "$1" ]; then
  [ SIGNS_IN = true ] || exit
  echo '"users" { "1" { "RememberPassword" "1" "MostRecent" "1" } }' > config/loginusers.vdf
fi
echo $$ > steam.pid
echo '[2026-01-31 12:00:00] [Logged On, 4, 7] [U:1:1] ok' >> logs/connection_log.txt
while [ -e steam ] && [ ! -e stop ]; do sleep 0.1; done
"#;
        for dir in ["logs", "config"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        // Another process writes it: a test that forks meanwhile would
        // otherwise hold it open for writing, and it could not be run.
        let made = Command::new("sh")
            .args(["-c", r#"printf %s "$1" > "$2" && chmod +x "$2""#, "sh"])
            .arg(script.replace("SIGNS_IN", &signs_in.to_string()))
            .arg(root.join("steam"))
            .status();
        assert!(made.unwrap().success());
        SteamClient {
            program: root.join("steam"),
            pid_file: root.join("steam.pid"),
            root: root.to_owned(),
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn signs_in_once_then_runs_hidden() {
        let tmp = tempfile::tempdir().unwrap();
        let client = stand_in(tmp.path(), true);

        // Never signed in: starting it hidden would show the window anyway.
        assert!(client.needs_sign_in());
        assert_eq!(client.ensure_ready().unwrap(), Readiness::NotSignedIn);
        assert!(!tmp.path().join("args").exists());

        assert!(client.sign_in().unwrap());
        assert!(!client.is_running(), "the window is closed again");
        assert!(!client.needs_sign_in());
        assert_eq!(client.ensure_ready().unwrap(), Readiness::Ready);
        assert_eq!(client.ensure_ready().unwrap(), Readiness::Ready);
        client.stop_if_started();
        let deadline = Instant::now() + Duration::from_secs(5);
        while client.is_running() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(!client.is_running());
        assert_eq!(
            std::fs::read_to_string(tmp.path().join("args")).unwrap(),
            "\n-shutdown\n-silent -nofriendsui\n-shutdown\n"
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn closing_the_sign_in_window_is_noticed() {
        let tmp = tempfile::tempdir().unwrap();
        let client = stand_in(tmp.path(), false);
        assert!(!client.sign_in().unwrap());
        assert!(client.needs_sign_in());
    }
}
