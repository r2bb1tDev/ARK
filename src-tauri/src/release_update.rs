//! Optional, deliberately separate release transport. Does not read the knowledge vault.
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
use std::time::Duration;
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_updater::{Update, UpdaterExt};

const FEED: &str = "https://github.com/r2bb1tDev/ARK/releases/latest/download/latest.json";
const KEY: Option<&str> = option_env!("ARK_RELEASE_PUBLIC_KEY");

pub fn enabled() -> bool {
    option_env!("ARK_ENABLE_PUBLIC_UPDATES") == Some("yes")
        && KEY.is_some_and(|k| !k.trim().is_empty())
}

pub fn register(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    let builder = builder.manage(UpdateBook::default());
    if enabled() {
        builder.plugin(
            tauri_plugin_updater::Builder::new()
                .pubkey(KEY.unwrap())
                .build(),
        )
    } else {
        builder
    }
}

#[derive(Default)]
struct UpdateBook {
    busy: AtomicBool,
    pending: Mutex<Option<Update>>,
}
struct Busy<'a>(&'a AtomicBool);
impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}
fn acquire(book: &UpdateBook) -> Result<Busy<'_>, String> {
    book.busy
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .map_err(|_| "update_busy".to_string())?;
    Ok(Busy(&book.busy))
}

fn authorize(app: &AppHandle, window: &WebviewWindow) -> Result<(), String> {
    if window.label() != "main" || app.try_state::<crate::SmokeState>().is_some() {
        return Err("update_restricted".into());
    }
    Ok(())
}

fn expected_url(version: &str) -> String {
    format!("https://github.com/r2bb1tDev/ARK/releases/download/v{version}/ARK-{version}-windows-x64-compact-setup.exe")
}
fn allowed_asset(version: &str, url: &str) -> bool {
    !version.is_empty()
        && version.len() < 64
        && version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
        && url == expected_url(version)
}

#[tauri::command]
pub fn release_update_status(app: AppHandle, window: WebviewWindow) -> Result<Value, String> {
    authorize(&app, &window)?;
    Ok(json!({"enabled": enabled(), "current_version": env!("CARGO_PKG_VERSION"), "feed": FEED}))
}

#[tauri::command]
pub async fn release_update_check(app: AppHandle, window: WebviewWindow) -> Result<Value, String> {
    authorize(&app, &window)?;
    if !enabled() {
        return Ok(json!({"status":"disabled"}));
    }
    let book = app.state::<UpdateBook>();
    let _busy = acquire(&book)?;
    book.pending
        .lock()
        .map_err(|_| "update_unavailable")?
        .take();
    let updater = app
        .updater_builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|_| "update_unavailable")?;
    let Some(update) = updater.check().await.map_err(|_| "update_check_failed")? else {
        return Ok(json!({"status":"current"}));
    };
    if update.signature.trim().is_empty()
        || !allowed_asset(&update.version, update.download_url.as_str())
    {
        return Err("update_invalid_asset".into());
    }
    let v = update.version.clone();
    *book.pending.lock().map_err(|_| "update_unavailable")? = Some(update);
    // Availability is not authenticity: the plugin checks signed version and package before install.
    Ok(json!({"status":"available","version":v}))
}

#[tauri::command]
pub async fn release_update_install(
    app: AppHandle,
    window: WebviewWindow,
    version: String,
    confirmed: bool,
) -> Result<Value, String> {
    authorize(&app, &window)?;
    if !enabled() || !confirmed {
        return Err("update_restricted".into());
    }
    let book = app.state::<UpdateBook>();
    let _busy = acquire(&book)?;
    let update = book
        .pending
        .lock()
        .map_err(|_| "update_unavailable")?
        .take()
        .ok_or("update_check_required")?;
    if version != update.version || !allowed_asset(&version, update.download_url.as_str()) {
        return Err("update_invalid_asset".into());
    }
    // No unsigned or version-mismatched package can reach install. The plugin also rechecks on install.
    // On Windows a successful install exits the current app. Failure leaves it running.
    let bytes = update
        .download(|_, _| {}, || {})
        .await
        .map_err(|_| "update_download_failed")?;
    update
        .verify(&bytes)
        .map_err(|_| "update_signature_failed")?;
    update.install(bytes).map_err(|_| "update_install_failed")?;
    Ok(json!({"status":"installer_started"}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_asset_allowlist() {
        assert!(allowed_asset("0.5.1", &expected_url("0.5.1")));
        for url in [
            "http://github.com/r2bb1tDev/ARK/releases/download/v0.5.1/ARK-0.5.1-windows-x64-compact-setup.exe",
            "https://github.com.evil.example/r2bb1tDev/ARK/releases/download/v0.5.1/ARK-0.5.1-windows-x64-compact-setup.exe",
            "https://github.com/r2bb1tDev/ARK/releases/download/v0.5.0/ARK-0.5.0-windows-x64-compact-setup.exe",
            "https://github.com/r2bb1tDev/ARK/releases/download/v0.5.1/ARK-0.5.1-windows-x86-compact-setup.exe",
            "https://github.com/r2bb1tDev/ARK/releases/download/v0.5.1/ARK-0.5.1-windows-x64-compact-setup.exe?token=bad",
        ] { assert!(!allowed_asset("0.5.1",url)); }
        assert!(!allowed_asset("../evil", &expected_url("../evil")));
    }
    #[test]
    fn concurrent_operations_are_excluded() {
        let book = UpdateBook::default();
        let guard = acquire(&book).unwrap();
        assert!(acquire(&book).is_err());
        drop(guard);
        assert!(acquire(&book).is_ok());
    }
}
