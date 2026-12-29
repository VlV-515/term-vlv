//! Finds, downloads and installs new versions of the app from its GitHub releases.
//!
//! Every package must be signed with the key whose public half is in `tauri.conf.json`,
//! and for the version it claims to be. Without that key this module does nothing.

use crate::commands::blocking;
use crate::error::{AppError, Result};
use serde::Serialize;
use std::sync::Mutex;
use std::time::Duration;
use tauri::ipc::Channel;
use tauri::{AppHandle, State};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

const CHECK_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Serialize)]
pub struct Release {
    version: String,
    /// Markdown.
    notes: String,
}

impl From<&Update> for Release {
    fn from(update: &Update) -> Self {
        Self { version: update.version.clone(), notes: update.body.clone().unwrap_or_default() }
    }
}

/// The version found, and its package once it is downloaded and verified.
#[derive(Default)]
pub struct Pending(Mutex<Option<(Update, Option<Vec<u8>>)>>);

/// Only a packaged app with a key can replace itself.
fn available(app: &AppHandle) -> bool {
    let has_key = app.config().plugins.0.get("updater").and_then(|u| u["pubkey"].as_str()).is_some_and(|k| !k.is_empty());
    let packaged = std::env::current_exe().is_ok_and(|exe| exe.ancestors().any(|p| p.extension().is_some_and(|e| e == "app")));
    has_key && packaged
}

fn failed(error: Error) -> AppError {
    let code = match error {
        Error::Reqwest(_) | Error::Network(_) | Error::ReleaseNotFound => "update_network",
        Error::Minisign(_) | Error::Base64(_) | Error::SignedVersionMismatch { .. } | Error::MissingSignedVersion => {
            "update_signature"
        }
        _ => "update",
    };
    AppError::new(code, error.to_string())
}

/// Newest release, or `None` when this is the newest or there is none for this processor.
#[tauri::command]
pub async fn update_check(app: AppHandle, pending: State<'_, Pending>) -> Result<Option<Release>> {
    if !available(&app) {
        return Err(AppError::new("update_off", ""));
    }
    let updater = app.updater_builder().timeout(CHECK_TIMEOUT).build().map_err(failed)?;
    let mut found = match updater.check().await {
        Ok(found) => found,
        Err(Error::TargetNotFound(_) | Error::TargetsNotFound(_)) => None,
        Err(error) => return Err(failed(error)),
    };
    if let Some(update) = &mut found {
        // The limit is for the question, not for a download over a slow connection.
        update.timeout = None;
    }
    let release = found.as_ref().map(Release::from);
    let mut pending = pending.0.lock().unwrap();
    // What is already downloaded is what the person accepted.
    if !matches!(*pending, Some((_, Some(_)))) {
        *pending = found.map(|update| (update, None));
    }
    Ok(release)
}

/// Downloads the version found and verifies its signature. Reports the percentage.
#[tauri::command]
pub async fn update_download(pending: State<'_, Pending>, version: String, progress: Channel<u8>) -> Result<()> {
    let update = match &*pending.0.lock().unwrap() {
        Some((update, _)) if update.version == version => update.clone(),
        _ => return Err(AppError::new("update", "")),
    };
    let (mut done, mut last) = (0u64, 0u8);
    let package = update
        .download(
            |size, total| {
                done += size as u64;
                let percent = total.filter(|t| *t > 0).map_or(0, |t| (done * 100 / t).min(100) as u8);
                if percent != last {
                    last = percent;
                    let _ = progress.send(percent);
                }
            },
            || {},
        )
        .await
        .map_err(failed)?;
    *pending.0.lock().unwrap() = Some((update, Some(package)));
    Ok(())
}

/// Replaces the app and opens the new one, which ends every terminal. The interface has
/// already asked about what is running, and saved the session.
#[tauri::command]
pub async fn update_install(app: AppHandle, pending: State<'_, Pending>) -> Result<()> {
    let (update, package) = match &*pending.0.lock().unwrap() {
        Some((update, Some(package))) => (update.clone(), package.clone()),
        _ => return Err(AppError::new("update", "")),
    };
    blocking(move || update.install(package).map_err(failed)).await?;
    app.request_restart();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_for_another_version_is_a_problem_of_the_signature() {
        let other = Error::SignedVersionMismatch { signed: "1.0.0".into(), announced: "2.0.0".into() };
        assert_eq!(failed(other).code, "update_signature");
        assert_eq!(failed(Error::MissingSignedVersion).code, "update_signature");
        assert_eq!(failed(Error::Network("503".into())).code, "update_network");
    }
}
