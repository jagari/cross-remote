use anyhow::{bail, Context, Result};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter};
use tokio::fs::File;
use tokio::io::AsyncWriteExt;
use tracing::{info, warn};

const GITHUB_RELEASES_LATEST_URL: &str =
    "https://api.github.com/repos/jagari/cross-remote/releases/latest";

pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_url: String,
    pub release_notes: String,
    pub asset_name: Option<String>,
    pub download_url: Option<String>,
    pub asset_size: Option<u64>,
    pub expected_sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateProgress {
    pub stage: String, // "downloading" | "verifying" | "installing" | "restarting" | "error"
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: u8,
    pub message: String,
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    size: u64,
    #[serde(default)]
    digest: Option<String>,
}

fn parse_semver(v: &str) -> Option<(u64, u64, u64)> {
    let clean = v.trim().trim_start_matches(['v', 'V']);
    let core = clean.split('-').next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => latest.trim_start_matches(['v', 'V']) != current.trim_start_matches(['v', 'V']),
    }
}

fn select_platform_asset(assets: &[GhAsset]) -> Option<&GhAsset> {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        assets
            .iter()
            .find(|a| a.name.ends_with("aarch64.dmg"))
            .or_else(|| assets.iter().find(|a| a.name.ends_with(".dmg")))
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        assets
            .iter()
            .find(|a| a.name.ends_with("x64.dmg"))
            .or_else(|| assets.iter().find(|a| a.name.ends_with(".dmg")))
    }
    #[cfg(target_os = "windows")]
    {
        assets
            .iter()
            .find(|a| a.name.ends_with("-setup.exe"))
            .or_else(|| assets.iter().find(|a| a.name.ends_with(".msi")))
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        assets.first()
    }
}

pub async fn check_for_updates() -> Result<UpdateInfo> {
    let client = reqwest::Client::builder()
        .user_agent(format!("CrossRemote/{}", current_version()))
        .timeout(std::time::Duration::from_secs(12))
        .build()?;

    let resp = client
        .get(GITHUB_RELEASES_LATEST_URL)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .context("failed to reach GitHub Releases API")?;

    if !resp.status().is_success() {
        bail!("GitHub Releases API returned HTTP {}", resp.status());
    }

    let release: GhRelease = resp.json().await.context("invalid GitHub Release JSON")?;
    let current = current_version().to_string();
    let latest = release.tag_name.trim_start_matches(['v', 'V']).to_string();
    let update_available = is_newer_version(&current, &latest);

    let asset = select_platform_asset(&release.assets);
    let expected_sha256 = asset.and_then(|a| {
        a.digest
            .as_deref()
            .and_then(|d| d.strip_prefix("sha256:"))
            .map(|s| s.to_ascii_lowercase())
    });

    Ok(UpdateInfo {
        current_version: current,
        latest_version: latest,
        update_available,
        release_url: release.html_url,
        release_notes: release.body,
        asset_name: asset.map(|a| a.name.clone()),
        download_url: asset.map(|a| a.browser_download_url.clone()),
        asset_size: asset.map(|a| a.size),
        expected_sha256,
    })
}

fn emit_progress(app: &AppHandle, stage: &str, dl: u64, total: u64, message: impl Into<String>) {
    let percent = if total > 0 {
        ((dl as f64 / total as f64) * 100.0).round().clamp(0.0, 100.0) as u8
    } else {
        0
    };
    let _ = app.emit(
        "update-progress",
        UpdateProgress {
            stage: stage.into(),
            downloaded_bytes: dl,
            total_bytes: total,
            percent,
            message: message.into(),
        },
    );
}

pub async fn download_and_install_update(app: AppHandle, info: UpdateInfo) -> Result<()> {
    let download_url = info
        .download_url
        .clone()
        .context("no installer asset found for this OS")?;
    let file_name = info
        .asset_name
        .clone()
        .unwrap_or_else(|| "CrossRemote-update".into());

    let dest_dir = std::env::temp_dir().join("cross-remote-updates");
    tokio::fs::create_dir_all(&dest_dir).await?;
    let dest_path = dest_dir.join(&file_name);

    emit_progress(&app, "downloading", 0, info.asset_size.unwrap_or(0), "Downloading update...");

    let client = reqwest::Client::builder()
        .user_agent(format!("CrossRemote/{}", current_version()))
        .build()?;

    let resp = client
        .get(&download_url)
        .send()
        .await
        .context("failed to download update")?;

    if !resp.status().is_success() {
        bail!("Download failed with HTTP {}", resp.status());
    }

    let total = resp.content_length().or(info.asset_size).unwrap_or(0);
    let mut file = File::create(&dest_path).await?;
    let mut stream = resp.bytes_stream();
    let mut hasher = Sha256::new();
    let mut downloaded = 0u64;
    let mut last_pct = 255u8;

    while let Some(chunk) = stream.next().await {
        let bytes = chunk.context("error while streaming update")?;
        file.write_all(&bytes).await?;
        hasher.update(&bytes);
        downloaded += bytes.len() as u64;
        let pct = if total > 0 {
            ((downloaded as f64 / total as f64) * 100.0).round().clamp(0.0, 100.0) as u8
        } else {
            0
        };
        if pct != last_pct {
            last_pct = pct;
            emit_progress(&app, "downloading", downloaded, total, format!("{}%", pct));
        }
    }
    file.flush().await?;
    drop(file);

    // SHA-256 verification if GitHub provided a digest
    emit_progress(&app, "verifying", downloaded, total, "Verifying SHA-256 checksum...");
    if let Some(expected) = &info.expected_sha256 {
        let actual = format!("{:x}", hasher.finalize());
        if actual != expected.to_ascii_lowercase() {
            let _ = tokio::fs::remove_file(&dest_path).await;
            bail!("SHA-256 checksum mismatch for downloaded installer");
        }
        info!("Update SHA-256 verified: {}", actual);
    }

    emit_progress(&app, "installing", total, total, "Installing update...");

    let install_path = dest_path.clone();
    let install_res = tokio::task::spawn_blocking(move || install_downloaded_asset(&install_path))
        .await
        .context("installer task panicked")?;

    match install_res {
        Ok(should_exit) => {
            emit_progress(&app, "restarting", total, total, "Restarting Cross Remote...");
            if should_exit {
                let app_clone = app.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(600)).await;
                    app_clone.exit(0);
                });
            }
            Ok(())
        }
        Err(err) => {
            emit_progress(&app, "error", total, total, err.to_string());
            Err(err)
        }
    }
}

#[cfg(target_os = "macos")]
fn install_downloaded_asset(installer_path: &Path) -> Result<bool> {
    use std::process::Command;

    // Detect if we are currently running inside an `.app` bundle
    let current_exe = std::env::current_exe().ok();
    let target_app: PathBuf = current_exe
        .as_deref()
        .and_then(|p| p.parent()) // MacOS
        .and_then(|p| p.parent()) // Contents
        .and_then(|p| p.parent()) // Cross Remote.app
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("app"))
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("/Applications/Cross Remote.app"));

    if installer_path.extension().and_then(|e| e.to_str()) == Some("dmg") {
        let mount_point = std::env::temp_dir().join(format!("cr-dmg-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&mount_point);

        let attach = Command::new("hdiutil")
            .args([
                "attach",
                "-nobrowse",
                "-readonly",
                "-mountpoint",
                mount_point.to_str().unwrap_or("/tmp/cr-dmg"),
                installer_path.to_str().unwrap_or(""),
            ])
            .status();

        if attach.map(|s| s.success()).unwrap_or(false) {
            let bundled_app = std::fs::read_dir(&mount_point)
                .ok()
                .and_then(|entries| {
                    entries
                        .flatten()
                        .map(|e| e.path())
                        .find(|p| p.extension().and_then(|e| e.to_str()) == Some("app"))
                });

            if let Some(src_app) = bundled_app {
                let backup = target_app.with_extension("app.old");
                let _ = std::fs::remove_dir_all(&backup);
                let moved = if target_app.exists() {
                    std::fs::rename(&target_app, &backup).is_ok()
                } else {
                    true
                };

                let copied = if moved {
                    Command::new("ditto")
                        .arg(&src_app)
                        .arg(&target_app)
                        .status()
                        .map(|s| s.success())
                        .unwrap_or(false)
                } else {
                    false
                };

                let _ = Command::new("hdiutil")
                    .args(["detach", "-quiet", mount_point.to_str().unwrap_or("")])
                    .status();
                let _ = std::fs::remove_dir_all(&mount_point);

                if copied {
                    let _ = std::fs::remove_dir_all(&backup);
                    info!("Updated macOS app at {:?}; relaunching", target_app);
                    let _ = Command::new("open").arg("-n").arg(&target_app).spawn();
                    return Ok(true);
                } else if backup.exists() {
                    let _ = std::fs::rename(&backup, &target_app);
                }
            } else {
                let _ = Command::new("hdiutil")
                    .args(["detach", "-quiet", mount_point.to_str().unwrap_or("")])
                    .status();
            }
        }

        // Fallback: open the DMG directly so user can drag & replace
        warn!("Automatic .app swap unavailable; opening DMG installer instead");
        Command::new("open").arg(installer_path).spawn()?;
        return Ok(false);
    }

    Command::new("open").arg(installer_path).spawn()?;
    Ok(false)
}

#[cfg(target_os = "windows")]
fn install_downloaded_asset(installer_path: &Path) -> Result<bool> {
    use std::process::Command;

    if installer_path.extension().and_then(|e| e.to_str()) == Some("msi") {
        Command::new("msiexec")
            .arg("/i")
            .arg(installer_path)
            .spawn()
            .context("failed to launch MSI installer")?;
    } else {
        Command::new(installer_path)
            .spawn()
            .context("failed to launch Windows setup installer")?;
    }
    Ok(true)
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn install_downloaded_asset(_installer_path: &Path) -> Result<bool> {
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_versions_correctly() {
        assert!(is_newer_version("0.2.0", "0.3.0"));
        assert!(is_newer_version("0.2.0", "v0.2.1"));
        assert!(is_newer_version("0.9.9", "1.0.0"));
        assert!(!is_newer_version("0.3.0", "0.3.0"));
        assert!(!is_newer_version("0.3.0", "0.2.9"));
    }
}
