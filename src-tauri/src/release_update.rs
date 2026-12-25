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

// Receipt is public-only and can be inspected without initializing a vault or a window.
fn publisher_fingerprint(key: &str) -> Option<String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use sha2::{Digest, Sha256};
    let text = String::from_utf8(STANDARD.decode(key.trim()).ok()?).ok()?;
    let mut lines = text.trim_end().lines();
    if !lines.next()?.starts_with("untrusted comment: ") { return None; }
    let raw = STANDARD.decode(lines.next()?).ok()?;
    if lines.next().is_some() || raw.len() != 42 || &raw[..2] != b"Ed" { return None; }
    Some(format!("{:x}", Sha256::digest(&raw[10..])))
}

pub fn enabled() -> bool {
    option_env!("ARK_ENABLE_PUBLIC_UPDATES") == Some("yes")
        && KEY.and_then(publisher_fingerprint).is_some()
}

pub fn channel_receipt() -> Value {
    json!({
        "schema": "ARK-RELEASE-CHANNEL-1",
        "version": env!("CARGO_PKG_VERSION"),
        "enabled": enabled(),
        "publisher_fingerprint": if enabled() { KEY.and_then(publisher_fingerprint) } else { None },
        "feed": FEED,
        "automatic_network": false
    })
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
    fn publisher_fingerprint_matches_independent_fixture() {
        let f: Value = serde_json::from_str(include_str!("../../tools/release-signature-test.json")).unwrap();
        assert_eq!(publisher_fingerprint(f["pubkey"].as_str().unwrap()).as_deref(), Some("bc1145082197d36ab4f11f01daa706343839530e8eae9de78bed72febed8acce"));
        assert!(publisher_fingerprint("invalid").is_none());
    }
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

    #[test]
    fn actual_updater_verifies_disposable_cli_signatures_offline() {
        use base64::{engine::general_purpose::STANDARD, Engine};
        use tauri::test::{mock_builder, mock_context, noop_assets};
        let fixture: Value = serde_json::from_str(include_str!("../../tools/release-signature-test.json")).unwrap();
        let data = STANDARD.decode(fixture["data"].as_str().unwrap()).unwrap();
        let conf: Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let config = conf["plugins"]["updater"].clone();
        assert_eq!(config["requireSignedVersion"], true);
        assert_eq!(config["allowDowngrades"], false);
        assert_eq!(config["endpoints"][0], FEED);
        assert_eq!(config["pubkey"], "");
        // Mock runtime, no real window, vault, network, download or installer.
        let mut ctx = mock_context(noop_assets());
        ctx.package_info_mut().version = "0.5.1".parse().unwrap();
        ctx.config_mut().plugins.0.insert("updater".into(), config);
        let app = mock_builder()
            .plugin(tauri_plugin_updater::Builder::new().pubkey(fixture["pubkey"].as_str().unwrap()).build())
            .build(ctx).unwrap();
        let updater = app.updater_builder().build().unwrap();
        let metadata = |version: &str, member: &str| {
            json!({"version":version,"url":expected_url(version),"signature":fixture[member]})
        };
        let restore = |version: &str, member: &str| {
            updater.restore_update(metadata(version, member)).unwrap().unwrap()
        };
        let update = restore("0.5.2", "signature");
        assert_eq!(update.version, "0.5.2");
        assert!(update.verify(&data).is_ok());
        let mut altered = data.clone();
        altered[0] ^= 1;
        assert!(update.verify(&altered).is_err());
        assert!(restore("0.5.2", "wrong_signature").verify(&data).is_err());
        assert!(restore("0.5.3", "signature").verify(&data).is_err());
        assert!(restore("0.5.2", "legacy_signature").verify(&data).is_err());
        assert!(restore("0.5.3", "forged_signature").verify(&data).is_err());
        assert!(updater.restore_update(metadata("0.5.0", "signature")).unwrap().is_none());
        assert!(updater.restore_update(metadata("0.5.1", "signature")).unwrap().is_none());
    }
}
