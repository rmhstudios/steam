//! Windows games on a Mac, played through [Arak](https://github.com/rmhstudios/arak).
//!
//! Arak brings the engine: Wine, the layers that turn Direct3D into Metal, a
//! choice of layer and known fixes per game, and the Windows Steam client that
//! most games need. STEArMh downloads the Windows build into the Steam folder
//! of Arak's Windows environment (its "bottle") and has Arak play it.
//!
//! Arak is under the GPL and STEArMh is not, so Arak stays a program of its
//! own that is run through its command line. None of its code is used here.

use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

use crate::{Error, LibraryFolder};

/// The release STEArMh downloads when Arak is not installed.
pub const ARCHIVE_URL: &str =
    "https://github.com/rmhstudios/arak/releases/latest/download/Arak-macos-arm64.zip";
pub const SUMS_URL: &str = "https://github.com/rmhstudios/arak/releases/latest/download/SHA256SUMS";
const ARCHIVE_NAME: &str = "Arak-macos-arm64.zip";

/// Whether this computer can use Arak: a Mac with Apple silicon.
pub const fn supported() -> bool {
    cfg!(all(target_os = "macos", target_arch = "aarch64"))
}

/// Arak's data folder, shared with the Arak app when that is installed too.
pub fn home() -> Option<PathBuf> {
    match std::env::var_os("ARAK_HOME").filter(|h| !h.is_empty()) {
        Some(h) => Some(h.into()),
        None => Some(directories::BaseDirs::new()?.data_dir().join("Arak")),
    }
}

fn steam_folder(home: &Path, bottle: &str) -> LibraryFolder {
    LibraryFolder::new(
        home.join("bottles")
            .join(bottle)
            .join("prefix/drive_c/Program Files (x86)/Steam"),
    )
}

/// The Steam folders of the bottles that have games.
pub fn libraries(home: &Path) -> Vec<LibraryFolder> {
    let mut found: Vec<_> = std::fs::read_dir(home.join("bottles"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some(steam_folder(home, e.file_name().to_str()?)))
        .filter(|l| l.steamapps().is_dir())
        .collect();
    found.sort();
    found
}

/// Whether a library is in a bottle, so that its games are Windows builds.
pub fn holds(home: &Path, library: &LibraryFolder) -> bool {
    library.path.starts_with(home.join("bottles"))
}

/// Where new Windows games go: the Steam folder of Arak's default bottle.
pub fn install_library(home: &Path) -> LibraryFolder {
    let chosen = std::fs::read(home.join("settings.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| Some(v.get("defaultBottle")?.as_str()?.to_owned()))
        .filter(|n| !n.is_empty() && !n.starts_with('.') && !n.contains(['/', '\\', '\0']));
    steam_folder(home, chosen.as_deref().unwrap_or("Main"))
}

/// The checksum of the Mac build in a release's `SHA256SUMS`.
pub fn checksum(sums: &str) -> Option<&str> {
    sums.lines().find_map(|line| {
        let (sum, file) = line.split_once(char::is_whitespace)?;
        (file.trim_start_matches([' ', '*']) == ARCHIVE_NAME && sum.len() == 64).then_some(sum)
    })
}

/// How a run of Arak ended when it did not go well.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// The game needs D3DMetal, and the user has not accepted Apple's licence.
    AppleLicence,
    Cancelled,
    Other(String),
}

/// An installed copy of Arak.
#[derive(Debug, Clone)]
pub struct Arak {
    program: PathBuf,
    /// Whether STEArMh installed this copy, and so keeps it up to date.
    managed: bool,
}

impl Arak {
    /// Finds the user's own copy, or the one STEArMh keeps in `data`.
    pub fn find(data: &Path) -> Option<Self> {
        let user = directories::BaseDirs::new().map(|b| b.home_dir().join("Applications"));
        [
            (Some(PathBuf::from("/Applications")), false),
            (user, false),
            (Some(data.join("arak")), true),
        ]
        .into_iter()
        .filter_map(|(dir, managed)| {
            Some(Self {
                program: dir?.join("Arak.app/Contents/MacOS/arak"),
                managed,
            })
        })
        .find(|a| a.program.is_file())
    }

    /// Unpacks a release whose checksum was verified into `data`.
    pub fn unpack(archive: &Path, data: &Path) -> Result<Self, Error> {
        let dir = data.join("arak");
        let staging = data.join("arak.new");
        let clear = |d: &Path| match std::fs::remove_dir_all(d) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
        clear(&staging)?;
        let ran = |cmd: &mut Command| cmd.stdin(Stdio::null()).output().map(|o| o.status);
        // ditto keeps the links and attributes that the signature covers.
        let unpacked = ran(Command::new("/usr/bin/ditto")
            .args(["-x", "-k"])
            .arg(archive)
            .arg(&staging))?;
        let signed = ran(Command::new("/usr/bin/codesign")
            .args(["--verify", "--deep"])
            .arg(staging.join("Arak.app")))?;
        if !unpacked.success() || !signed.success() {
            clear(&staging)?;
            return Err(Error::Invalid("Arak's download did not unpack.".into()));
        }
        clear(&dir)?;
        std::fs::rename(&staging, &dir)?;
        Ok(Self {
            program: dir.join("Arak.app/Contents/MacOS/arak"),
            managed: true,
        })
    }

    pub fn is_managed(&self) -> bool {
        self.managed
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(&self.program);
        cmd.args(args).stdin(Stdio::null());
        // Ctrl+C in STEArMh's terminal is not meant for the game.
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
        cmd
    }

    /// Runs a command to its end. `on_phase` hears what it is doing. When
    /// `cancelled` turns true, Arak is asked to stop, which it does cleanly.
    pub fn run(
        &self,
        args: &[&str],
        cancelled: impl Fn() -> bool,
        mut on_phase: impl FnMut(&str),
    ) -> Result<(), Problem> {
        let failed = |e: std::io::Error| Problem::Other(format!("Could not run Arak: {e}"));
        let mut child = self
            .command(args)
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(failed)?;
        let (tx, rx) = channel();
        if let Some(stderr) = child.stderr.take() {
            std::thread::spawn(move || {
                for line in std::io::BufReader::new(stderr).split(b'\n') {
                    let Ok(line) = line else { break };
                    if tx
                        .send(String::from_utf8_lossy(&line).into_owned())
                        .is_err()
                    {
                        break;
                    }
                }
            });
        }
        let mut stopping = false;
        let mut error = None;
        loop {
            match rx.recv_timeout(Duration::from_millis(200)) {
                Ok(line) => match read_line(&line) {
                    Line::Phase(p) => on_phase(p),
                    Line::Error(e) => error = Some(e.to_owned()),
                    Line::Other => {}
                },
                Err(RecvTimeoutError::Timeout) => {
                    // A program Arak leaves running may keep the pipe open.
                    if matches!(child.try_wait(), Ok(Some(_))) {
                        break;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
            if !stopping && cancelled() {
                stopping = true;
                let pid = child.id().to_string();
                let _ = Command::new("kill").args(["-INT", &pid]).status();
            }
        }
        let status = child.wait().map_err(failed)?;
        if stopping {
            return Err(Problem::Cancelled);
        }
        if status.success() {
            return Ok(());
        }
        let error = error.unwrap_or_else(|| "Arak stopped unexpectedly.".into());
        Err(if error.contains("D3DMetal") && error.contains("licence") {
            Problem::AppleLicence
        } else {
            Problem::Other(error)
        })
    }

    fn output(&self, args: &[&str]) -> Option<String> {
        let out = self.command(args).stderr(Stdio::null()).output().ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// The licence of Apple's D3DMetal, for the user to read.
    pub fn apple_licence(&self) -> Option<String> {
        let text = self.output(&["licence"])?;
        // It ends with how to accept it in a terminal.
        let text = text.split("\nTo accept it: arak").next()?.trim();
        (!text.is_empty()).then(|| text.to_owned())
    }

    /// Whether Arak knows that a game in a bottle cannot run, because its
    /// anti-cheat refuses anything but Windows.
    pub fn is_blocked(&self, app_id: u32) -> bool {
        self.output(&["library", "--json"])
            .is_some_and(|json| lists_as_blocked(&json, app_id))
    }

    /// Closes the Windows Steam client once no game needs it, in a process
    /// that outlives this one.
    pub fn finish(&self) {
        let ran = self
            .command(&["finish"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        if let Err(e) = ran {
            tracing::warn!("the Windows Steam client may stay open: {e}");
        }
    }
}

/// The name Arak gives a Steam game.
pub fn key(app_id: u32) -> String {
    format!("steam:{app_id}")
}

fn lists_as_blocked(json: &str, app_id: u32) -> bool {
    let key = key(app_id);
    serde_json::from_str::<Vec<serde_json::Value>>(json).is_ok_and(|games| {
        games
            .iter()
            .any(|g| g["key"] == key.as_str() && g["verdict"] == "Blocked")
    })
}

enum Line<'a> {
    Phase(&'a str),
    Error(&'a str),
    Other,
}

/// Arak writes what it is doing to its standard error, one phase a line, and
/// ends with `arak: <reason>` when it fails.
fn read_line(line: &str) -> Line<'_> {
    let line = line.trim();
    if let Some(e) = line.strip_prefix("arak: ") {
        Line::Error(e)
    } else if line.ends_with("closed right away.") {
        Line::Error(line)
    } else if line.is_empty()
        || ["Try: ", "Log: ", "ERROR ", "WARN "]
            .iter()
            .any(|p| line.starts_with(p))
    {
        Line::Other
    } else {
        Line::Phase(line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bottles_are_libraries() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        assert!(libraries(home).is_empty());
        let main = install_library(home);
        assert!(
            main.path
                .ends_with("bottles/Main/prefix/drive_c/Program Files (x86)/Steam")
        );
        assert!(holds(home, &main));
        assert!(!holds(home, &LibraryFolder::new("/elsewhere")));

        std::fs::create_dir_all(main.steamapps()).unwrap();
        std::fs::create_dir_all(home.join("bottles/Empty")).unwrap();
        assert_eq!(libraries(home).as_slice(), std::slice::from_ref(&main));

        std::fs::write(home.join("settings.json"), r#"{"defaultBottle":"Games"}"#).unwrap();
        assert!(
            install_library(home)
                .path
                .starts_with(home.join("bottles/Games"))
        );
        std::fs::write(home.join("settings.json"), r#"{"defaultBottle":"../x"}"#).unwrap();
        assert_eq!(install_library(home), main);
    }

    #[test]
    fn reads_what_arak_says() {
        let sum = "a".repeat(64);
        let sums = format!(
            "{}  Arak-macos-arm64.dmg\n{sum}  Arak-macos-arm64.zip\n",
            "b".repeat(64)
        );
        assert_eq!(checksum(&sums), Some(sum.as_str()));
        assert_eq!(checksum("short  Arak-macos-arm64.zip"), None);

        let json =
            r#"[{"key":"steam:1","verdict":"Blocked"},{"key":"steam:2","verdict":"Doubtful"}]"#;
        assert!(lists_as_blocked(json, 1));
        assert!(!lists_as_blocked(json, 2));
        assert!(!lists_as_blocked(json, 3));
        assert!(!lists_as_blocked("", 1));
    }

    /// Checks against Arak itself. `ARAK_HOME` must be an empty folder:
    /// `ARAK_HOME=/tmp/a ARAK_BIN=…/arak cargo test -p stearmh-library real_arak -- --ignored`
    #[test]
    #[ignore = "needs ARAK_BIN and ARAK_HOME"]
    fn real_arak_sees_our_games() {
        let home = PathBuf::from(std::env::var_os("ARAK_HOME").unwrap());
        assert_eq!(std::fs::read_dir(&home).unwrap().count(), 0);
        let arak = Arak {
            program: std::env::var_os("ARAK_BIN").unwrap().into(),
            managed: false,
        };
        let library = install_library(&home);
        for (app_id, name) in [(620, "Portal 2"), (359_550, "Rainbow Six Siege")] {
            // As it is when Arak is asked, before the download.
            let record = crate::InstalledApp {
                app_id,
                name: name.into(),
                install_dir: name.into(),
                library: library.clone(),
                size_on_disk: 0,
                build_id: 0,
                state_flags: crate::state::UPDATE_REQUIRED | crate::state::UPDATE_RUNNING,
                last_updated: 0,
                installed_depots: std::collections::BTreeMap::new(),
            };
            crate::write_manifest(&record).unwrap();
        }
        std::fs::write(home.join("bottles/Main/bottle.json"), "{}").unwrap();
        let json = arak.output(&["library", "--json"]).unwrap();
        assert!(json.contains("steam:620"), "{json}");
        assert!(!arak.is_blocked(620));
        assert!(arak.is_blocked(359_550), "{json}");

        let licence = arak.apple_licence().unwrap();
        assert!(licence.len() > 1000 && !licence.contains("arak licence"));

        // Found without signing in to Arak; it stops since it is not there.
        let problem = arak
            .run(&["play", &key(620)], || false, |_| {})
            .unwrap_err();
        assert_eq!(problem, Problem::Other("Portal 2 is not installed".into()));
    }

    #[cfg(unix)]
    #[test]
    fn runs_arak() {
        let tmp = tempfile::tempdir().unwrap();
        let program = tmp.path().join("arak");
        // Written by another process, so that no test forks while it is open.
        let script = r#"#!/bin/sh
case "$1" in
  setup) echo "Installing Rosetta 2" >&2; echo " WARN x" >&2; echo "Setting up Main" >&2;;
  play) echo "Getting ready" >&2; echo "arak: $2" >&2; exit 1;;
  crash) echo "Portal closed right away." >&2; echo "Log: /x" >&2; exit 1;;
  wait) echo "Waiting" >&2; trap 'exit 1' INT; while :; do sleep 0.1; done;;
esac
"#;
        let made = Command::new("sh")
            .args([
                "-c",
                r#"printf %s "$1" > "$2" && chmod +x "$2""#,
                "sh",
                script,
            ])
            .arg(&program)
            .status();
        assert!(made.unwrap().success());
        let arak = Arak {
            program,
            managed: false,
        };
        let mut phases = Vec::new();
        arak.run(&["setup"], || false, |p| phases.push(p.to_owned()))
            .unwrap();
        assert_eq!(phases, ["Installing Rosetta 2", "Setting up Main"]);

        let fails = |args: &[&str]| arak.run(args, || false, |_| {}).unwrap_err();
        assert_eq!(
            fails(&[
                "play",
                "this game needs Apple's D3DMetal. Accept its licence first"
            ]),
            Problem::AppleLicence
        );
        assert_eq!(fails(&["play", "no"]), Problem::Other("no".into()));
        assert_eq!(
            fails(&["crash"]),
            Problem::Other("Portal closed right away.".into())
        );
        assert_eq!(
            arak.run(&["wait"], || true, |_| {}).unwrap_err(),
            Problem::Cancelled
        );
    }
}
