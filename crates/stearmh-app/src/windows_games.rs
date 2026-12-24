//! Windows games on a Mac: setting up Arak and playing through it.
//! See [`stearmh_library::arak`] for how the two fit together.

use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};
use stearmh_library::InstalledApp;
use stearmh_library::arak::{self, Arak, Problem};
use stearmh_steam::content::CancelToken;

use crate::backend::{PAUSED, S, Update};

/// Whether a Windows game was started, so that Arak has to clean up.
static PLAYED: AtomicBool = AtomicBool::new(false);
/// Setting up and updating are done one at a time.
static SETUP: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn status(s: &S, app_id: u32, text: &str) {
    s.emit(Update::GameStatus {
        app_id,
        text: Some(text.to_owned()),
    });
}

fn explain(problem: Problem) -> String {
    match problem {
        Problem::AppleLicence => "This game needs Apple's D3DMetal.".into(),
        Problem::Cancelled => PAUSED.into(),
        // Arak's messages start in lower case, to follow its name.
        Problem::Other(e) => {
            let mut chars = e.chars();
            chars.next().map_or(e.clone(), |c| {
                c.to_uppercase().collect::<String>() + chars.as_str()
            })
        }
    }
}

/// Runs an Arak command, showing on the game what it is doing.
async fn run(
    s: &S,
    app_id: u32,
    arak: &Arak,
    args: Vec<String>,
    token: CancelToken,
) -> Result<(), Problem> {
    let (s, arak) = (s.clone(), arak.clone());
    tokio::task::spawn_blocking(move || {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        arak.run(
            &args,
            || token.is_cancelled(),
            |phase| status(&s, app_id, phase),
        )
    })
    .await
    .unwrap_or_else(|e| Err(Problem::Other(e.to_string())))
}

/// Finds Arak, or downloads its latest release.
async fn get(s: &S, app_id: u32) -> Result<Arak, String> {
    if let Some(arak) = Arak::find(&s.dirs.data) {
        return Ok(arak);
    }
    status(s, app_id, "Downloading Windows support");
    let failed = |e: &dyn std::fmt::Display| format!("Could not download Windows support: {e}");
    let http = stearmh_steam::net::http_client().map_err(|e| failed(&e))?;
    let get = async |url: &str| {
        http.get(url)
            .timeout(Duration::from_secs(15 * 60))
            .send()
            .await?
            .error_for_status()
    };
    let sums = async { get(arak::SUMS_URL).await?.text().await }
        .await
        .map_err(|e| failed(&e))?;
    let expected = arak::checksum(&sums).ok_or_else(|| failed(&"the release has no checksum"))?;
    let data = s.dirs.data.clone();
    std::fs::create_dir_all(&data).map_err(|e| failed(&e))?;
    let archive = data.join("arak.zip");
    let mut response = get(arak::ARCHIVE_URL).await.map_err(|e| failed(&e))?;
    let mut file = std::fs::File::create(&archive).map_err(|e| failed(&e))?;
    let mut hash = Sha256::new();
    while let Some(part) = response.chunk().await.map_err(|e| failed(&e))? {
        hash.update(&part);
        file.write_all(&part).map_err(|e| failed(&e))?;
    }
    drop(file);
    let result = if hex::encode(hash.finalize()).eq_ignore_ascii_case(expected) {
        let archive = archive.clone();
        tokio::task::spawn_blocking(move || Arak::unpack(&archive, &data))
            .await
            .map_err(|e| failed(&e))?
            .map_err(|e| failed(&e))
    } else {
        Err(failed(&"the checksum does not match"))
    };
    let _ = std::fs::remove_file(&archive);
    result
}

/// Gets everything a Windows game needs in place: Arak, Rosetta 2, the engine
/// and a bottle. Quick when it already is.
pub async fn set_up(s: &S, app_id: u32, token: &CancelToken) -> Result<Arak, String> {
    let _one = SETUP.lock().await;
    let arak = get(s, app_id).await?;
    if arak.is_managed() {
        // The copy that is here does as well when this fails.
        let update = run(s, app_id, &arak, vec!["update".into()], token.clone()).await;
        if let Err(Problem::Other(e)) = update {
            tracing::info!("Arak was not updated: {e}");
        }
    }
    status(s, app_id, "Setting up Windows support");
    run(s, app_id, &arak, vec!["setup".into()], token.clone())
        .await
        .map_err(explain)?;
    Ok(arak)
}

/// Whether Arak knows that a game cannot run on a Mac.
pub async fn is_blocked(arak: &Arak, app_id: u32) -> bool {
    let arak = arak.clone();
    tokio::task::spawn_blocking(move || arak.is_blocked(app_id))
        .await
        .unwrap_or(false)
}

/// Plays a game to its end. `accept_licence` is for when the user has just
/// accepted the licence of Apple's D3DMetal.
pub async fn play(s: &S, app: &InstalledApp, accept_licence: bool) -> Result<(), String> {
    let app_id = app.app_id;
    let running = |running| s.emit(Update::GameRunning { app_id, running });
    running(true);
    status(s, app_id, "Getting ready");
    let token = CancelToken::default();
    let result = async {
        // Not there when the user removed Arak but not its games.
        let arak = match Arak::find(&s.dirs.data) {
            Some(a) => a,
            None => set_up(s, app_id, &token).await.map_err(Problem::Other)?,
        };
        if accept_licence {
            let accept = ["licence", "--accept"].map(str::to_owned).to_vec();
            run(s, app_id, &arak, accept, token.clone()).await?;
        }
        PLAYED.store(true, Ordering::Relaxed);
        let args = vec!["play".into(), arak::key(app_id)];
        match run(s, app_id, &arak, args, token.clone()).await {
            Err(Problem::AppleLicence) => {
                let text = tokio::task::spawn_blocking(move || arak.apple_licence())
                    .await
                    .ok()
                    .flatten()
                    .ok_or_else(|| Problem::Other("Could not read Apple's licence.".into()))?;
                s.emit(Update::AppleLicence { app_id, text });
                Ok(())
            }
            other => other,
        }
    }
    .await;
    running(false);
    result.map_err(explain)
}

/// Has Arak close the Windows Steam client, for when STEArMh is closing.
pub fn finish(dirs: &stearmh_library::Dirs) {
    if PLAYED.load(Ordering::Relaxed)
        && let Some(arak) = Arak::find(&dirs.data)
    {
        arak.finish();
    }
}
