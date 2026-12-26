use anyhow::{bail, Context, Result};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter};
use tokio::fs::File;
use tokio::io::AsyncWriteExt;
use tracing::info;

const GITHUB_REPO: &str = "jagari/cross-remote";
const GITHUB_LATEST_MANIFEST_URL: &str =
    "https://github.com/jagari/cross-remote/releases/latest/download/latest.json";
const GITHUB_RELEASES_WEB_LATEST_URL: &str =
    "https://github.com/jagari/cross-remote/releases/latest";
const GITHUB_RELEASES_API_LATEST_URL: &str =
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

/// Selects the fastest in-place patchable release asset for the current OS & architecture.
/// - macOS: prefers `.app.tar.gz` (fast atomic bundle swap without DMG mount) with `.dmg` fallback.
/// - Windows: prefers `-setup.exe` (NSIS silent `/S` in-place patch) with `.msi` fallback.
fn select_platform_asset(assets: &[GhAsset]) -> Option<&GhAsset> {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        assets
            .iter()
            .find(|a| a.name.ends_with("macOS-AppleSilicon.app.tar.gz"))
            .or_else(|| assets.iter().find(|a| a.name.ends_with("aarch64.app.tar.gz")))
            .or_else(|| assets.iter().find(|a| a.name.ends_with("macOS-AppleSilicon.dmg")))
            .or_else(|| assets.iter().find(|a| a.name.ends_with("aarch64.dmg")))
            .or_else(|| assets.iter().find(|a| a.name.ends_with(".dmg")))
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        assets
            .iter()
            .find(|a| a.name.ends_with("macOS-Intel.app.tar.gz"))
            .or_else(|| assets.iter().find(|a| a.name.ends_with("x64.app.tar.gz")))
            .or_else(|| assets.iter().find(|a| a.name.ends_with("macOS-Intel.dmg")))
            .or_else(|| assets.iter().find(|a| a.name.ends_with("x64.dmg")))
            .or_else(|| assets.iter().find(|a| a.name.ends_with(".dmg")))
    }
    #[cfg(target_os = "windows")]
    {
        assets
            .iter()
            .find(|a| a.name.ends_with("Windows-x64-setup.exe"))
            .or_else(|| assets.iter().find(|a| a.name.ends_with("-setup.exe")))
            .or_else(|| assets.iter().find(|a| a.name.ends_with("Windows-x64.msi")))
            .or_else(|| assets.iter().find(|a| a.name.ends_with(".msi")))
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        assets.first()
    }
}

#[derive(Debug, Deserialize)]
struct StaticReleaseManifest {
    version: String,
    #[serde(default)]
    release_url: String,
    #[serde(default)]
    release_notes: String,
    #[serde(default)]
    assets: Vec<StaticManifestAsset>,
}

#[derive(Debug, Deserialize)]
struct StaticManifestAsset {
    name: String,
    download_url: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    sha256: Option<String>,
}

fn extract_tag_from_release_url(url: &str) -> Option<String> {
    let (_, after) = url.split_once("/releases/tag/")?;
    let tag = after.split(['?', '#', '/']).next()?.trim();
    if tag.is_empty() {
        None
    } else {
        Some(tag.to_string())
    }
}

/// Deterministic candidate asset filenames published by our release workflow for the current OS.
fn platform_candidate_asset_names(version: &str) -> Vec<String> {
    let v = version.trim().trim_start_matches(['v', 'V']);
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        vec![
            format!("Cross.Remote_{}_macOS-AppleSilicon.app.tar.gz", v),
            format!("Cross.Remote_{}_macOS-AppleSilicon.dmg", v),
        ]
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        vec![
            format!("Cross.Remote_{}_macOS-Intel.app.tar.gz", v),
            format!("Cross.Remote_{}_macOS-Intel.dmg", v),
        ]
    }
    #[cfg(target_os = "windows")]
    {
        vec![
            format!("Cross.Remote_{}_Windows-x64-setup.exe", v),
            format!("Cross.Remote_{}_Windows-x64.msi", v),
        ]
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = v;
        vec![]
    }
}

/// Primary (Zero Rate-Limit): fetches `latest.json` directly from GitHub's global CDN
/// (`releases/latest/download/latest.json`) — never touches the 60 req/hr `api.github.com` quota.
async fn check_via_cdn_manifest(client: &reqwest::Client) -> Result<UpdateInfo> {
    let resp = client
        .get(GITHUB_LATEST_MANIFEST_URL)
        .send()
        .await
        .context("failed to reach latest.json manifest")?;
    if !resp.status().is_success() {
        bail!("latest.json returned HTTP {}", resp.status());
    }
    let manifest: StaticReleaseManifest = resp
        .json()
        .await
        .context("invalid latest.json manifest")?;

    let current = current_version().to_string();
    let latest = manifest.version.trim_start_matches(['v', 'V']).to_string();
    let update_available = is_newer_version(&current, &latest);

    let gh_assets: Vec<GhAsset> = manifest
        .assets
        .into_iter()
        .map(|a| GhAsset {
            name: a.name,
            browser_download_url: a.download_url,
            size: a.size,
            digest: a.sha256.map(|h| format!("sha256:{}", h)),
        })
        .collect();
    let asset = select_platform_asset(&gh_assets);
    let expected_sha256 = asset.and_then(|a| {
        a.digest
            .as_deref()
            .and_then(|d| d.strip_prefix("sha256:"))
            .map(|s| s.to_ascii_lowercase())
    });

    let release_url = if manifest.release_url.trim().is_empty() {
        format!("https://github.com/{}/releases/tag/v{}", GITHUB_REPO, latest)
    } else {
        manifest.release_url
    };

    Ok(UpdateInfo {
        current_version: current,
        latest_version: latest,
        update_available,
        release_url,
        release_notes: manifest.release_notes,
        asset_name: asset.map(|a| a.name.clone()),
        download_url: asset.map(|a| a.browser_download_url.clone()),
        asset_size: asset.map(|a| a.size),
        expected_sha256,
    })
}

/// Secondary (Zero Rate-Limit): follows the HTTP 302 redirect on `github.com/.../releases/latest`
/// -> `.../releases/tag/vX.Y.Z` and verifies the deterministic OS asset URL via `HEAD`.
/// Works even on releases created before `latest.json` existed, with ZERO GitHub API quota usage!
async fn check_via_web_redirect(client: &reqwest::Client) -> Result<UpdateInfo> {
    let resp = client
        .head(GITHUB_RELEASES_WEB_LATEST_URL)
        .send()
        .await
        .context("failed to reach GitHub Releases page")?;
    if !resp.status().is_success() {
        bail!("GitHub Releases redirect returned HTTP {}", resp.status());
    }

    let final_url = resp.url().as_str().to_string();
    let tag = extract_tag_from_release_url(&final_url)
        .context("could not parse latest release tag from redirect URL")?;
    let current = current_version().to_string();
    let latest = tag.trim_start_matches(['v', 'V']).to_string();
    let update_available = is_newer_version(&current, &latest);

    let mut chosen_name: Option<String> = None;
    let mut chosen_url: Option<String> = None;
    let mut chosen_size: Option<u64> = None;

    for candidate in platform_candidate_asset_names(&latest) {
        let url = format!(
            "https://github.com/{}/releases/download/{}/{}",
            GITHUB_REPO, tag, candidate
        );
        if let Ok(head) = client.head(&url).send().await {
            if head.status().is_success() {
                chosen_size = head.content_length();
                chosen_name = Some(candidate);
                chosen_url = Some(url);
                break;
            }
        }
    }

    Ok(UpdateInfo {
        current_version: current,
        latest_version: latest.clone(),
        update_available,
        release_url: final_url,
        release_notes: format!("Cross Remote v{}", latest),
        asset_name: chosen_name,
        download_url: chosen_url,
        asset_size: chosen_size,
        expected_sha256: None,
    })
}

/// Last-resort fallback: GitHub REST API (subject to 60 req/hr per-IP unauthenticated limit).
async fn check_via_github_api(client: &reqwest::Client) -> Result<UpdateInfo> {
    let resp = client
        .get(GITHUB_RELEASES_API_LATEST_URL)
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

pub async fn check_for_updates() -> Result<UpdateInfo> {
    let client = reqwest::Client::builder()
        .user_agent(format!("CrossRemote/{}", current_version()))
        .timeout(std::time::Duration::from_secs(12))
        .build()?;

    // 1) Fast CDN `latest.json` (unlimited quota + SHA-256)
    if let Ok(info) = check_via_cdn_manifest(&client).await {
        return Ok(info);
    }

    // 2) Web redirect fallback (`releases/latest` -> `releases/tag/vX.Y.Z`, unlimited quota!)
    if let Ok(info) = check_via_web_redirect(&client).await {
        return Ok(info);
    }

    // 3) Legacy REST API fallback
    check_via_github_api(&client).await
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

    emit_progress(&app, "downloading", 0, info.asset_size.unwrap_or(0), "Downloading patch...");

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

    emit_progress(&app, "verifying", downloaded, total, "Verifying SHA-256 checksum...");
    if let Some(expected) = &info.expected_sha256 {
        let actual = format!("{:x}", hasher.finalize());
        if actual != expected.to_ascii_lowercase() {
            let _ = tokio::fs::remove_file(&dest_path).await;
            bail!("SHA-256 checksum mismatch for downloaded update");
        }
        info!("Update SHA-256 verified: {}", actual);
    }

    emit_progress(&app, "installing", total, total, "Applying in-place patch...");

    // Ensure local cursor is always safely released before patching & restarting
    cross_remote_native::exit_cursor_grab();

    let install_path = dest_path.clone();
    let install_res = tokio::task::spawn_blocking(move || stage_and_spawn_patcher(&install_path))
        .await
        .context("patcher task panicked")?;

    match install_res {
        Ok(should_exit) => {
            emit_progress(&app, "restarting", total, total, "Patching & restarting...");
            if should_exit {
                let app_clone = app.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(350)).await;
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

/// macOS true in-place patcher:
/// 1) Extracts `.app` from `.app.tar.gz` (or mounts `.dmg` as fallback) into a staging dir.
/// 2) Spawns a detached shell helper that waits for this PID to exit, atomically swaps
///    the `.app` bundle (with automatic rollback on failure), clears quarantine xattrs,
///    and relaunches the patched app automatically.
#[cfg(target_os = "macos")]
fn stage_and_spawn_patcher(archive_path: &Path) -> Result<bool> {
    use std::process::Command;

    let current_exe = std::env::current_exe().ok();
    let target_app: PathBuf = current_exe
        .as_deref()
        .and_then(|p| p.parent()) // MacOS
        .and_then(|p| p.parent()) // Contents
        .and_then(|p| p.parent()) // Cross Remote.app
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("app"))
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("/Applications/Cross Remote.app"));

    let staging_dir = std::env::temp_dir().join(format!("cr-patch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&staging_dir);
    std::fs::create_dir_all(&staging_dir)?;

    let fname = archive_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");

    let staged_app: Option<PathBuf> = if fname.ends_with(".tar.gz") || fname.ends_with(".tgz") {
        let status = Command::new("tar")
            .args([
                "-xzf",
                archive_path.to_str().unwrap_or(""),
                "-C",
                staging_dir.to_str().unwrap_or(""),
            ])
            .status()
            .context("failed to extract .app.tar.gz")?;
        if !status.success() {
            bail!("tar extraction failed");
        }
        find_app_bundle(&staging_dir)
    } else if fname.ends_with(".dmg") {
        let mount_point = staging_dir.join("dmg_mount");
        std::fs::create_dir_all(&mount_point)?;
        let attach = Command::new("hdiutil")
            .args([
                "attach",
                "-nobrowse",
                "-readonly",
                "-mountpoint",
                mount_point.to_str().unwrap_or(""),
                archive_path.to_str().unwrap_or(""),
            ])
            .status();

        if attach.map(|s| s.success()).unwrap_or(false) {
            let copied = if let Some(src_app) = find_app_bundle(&mount_point) {
                let dst = staging_dir.join("Cross Remote.app");
                let ok = Command::new("ditto")
                    .arg(&src_app)
                    .arg(&dst)
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                if ok {
                    Some(dst)
                } else {
                    None
                }
            } else {
                None
            };
            let _ = Command::new("hdiutil")
                .args(["detach", "-quiet", mount_point.to_str().unwrap_or("")])
                .status();
            copied
        } else {
            None
        }
    } else {
        None
    };

    let Some(new_app) = staged_app else {
        tracing::warn!("Could not stage .app bundle; falling back to opening installer");
        Command::new("open").arg(archive_path).spawn()?;
        return Ok(false);
    };

    // Preserve macOS TCC permissions (Accessibility & Screen Recording) across updates:
    // Clear quarantine xattrs and, if the downloaded release is ad-hoc signed, re-sign it
    // with the exact same local Keychain certificate + fixed bundle identifier so macOS TCC's
    // Designated Requirement continues to match without ever re-prompting for permissions.
    let _ = Command::new("xattr").args(["-cr"]).arg(&new_app).status();
    if !is_officially_signed_developer_id(&new_app) {
        if let Some(identity) = detect_macos_signing_identity(&target_app) {
            info!(
                "Re-signing staged macOS update with '{}' to preserve TCC permissions",
                identity
            );
            let sign_ok = Command::new("codesign")
                .args([
                    "--force",
                    "--deep",
                    "--sign",
                    &identity,
                    "--identifier",
                    "io.crossremote.desktop",
                ])
                .arg(&new_app)
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if sign_ok {
                let verified = Command::new("codesign")
                    .args(["--verify", "--deep", "--strict"])
                    .arg(&new_app)
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                if verified {
                    info!("Verified stable macOS signature on staged update");
                } else {
                    tracing::warn!("Staged macOS re-sign verification failed");
                }
            } else {
                tracing::warn!("Could not re-sign staged update with '{}'", identity);
            }
        }
    }

    // Spawn detached atomic swap + relaunch script that runs right after this PID exits
    let pid = std::process::id();
    let script_path = staging_dir.join("apply_patch.sh");
    let script = format!(
        r#"#!/bin/sh
PID={pid}
NEW_APP="{new_app}"
TARGET_APP="{target_app}"
BACKUP_APP="${{TARGET_APP}}.bak"
ARCHIVE="{archive}"
STAGING="{staging}"

# Wait up to 10s for running app to exit cleanly
i=0
while kill -0 "$PID" 2>/dev/null && [ $i -lt 50 ]; do
  sleep 0.2
  i=$((i + 1))
done

rm -rf "$BACKUP_APP"
if [ -e "$TARGET_APP" ]; then
  mv "$TARGET_APP" "$BACKUP_APP" || exit 1
fi

if mv "$NEW_APP" "$TARGET_APP" 2>/dev/null || ditto "$NEW_APP" "$TARGET_APP"; then
  rm -rf "$BACKUP_APP"
  xattr -dr com.apple.quarantine "$TARGET_APP" 2>/dev/null || true
  open -n "$TARGET_APP"
else
  # Roll back on failure
  if [ -e "$BACKUP_APP" ]; then
    mv "$BACKUP_APP" "$TARGET_APP"
  fi
  open "$ARCHIVE"
fi

rm -rf "$STAGING" "$ARCHIVE"
"#,
        pid = pid,
        new_app = new_app.to_string_lossy(),
        target_app = target_app.to_string_lossy(),
        archive = archive_path.to_string_lossy(),
        staging = staging_dir.to_string_lossy(),
    );

    std::fs::write(&script_path, script)?;
    let _ = Command::new("chmod").arg("+x").arg(&script_path).status();
    Command::new("/bin/sh")
        .arg(&script_path)
        .spawn()
        .context("failed to spawn macOS patch helper")?;

    info!("Spawned macOS atomic in-place patcher for {:?}", target_app);
    Ok(true)
}

#[cfg(target_os = "macos")]
fn find_app_bundle(dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| {
        p.extension().and_then(|e| e.to_str()) == Some("app")
    })
}

#[cfg(target_os = "macos")]
fn is_officially_signed_developer_id(app_path: &Path) -> bool {
    let Ok(out) = std::process::Command::new("codesign")
        .args(["-dvv"])
        .arg(app_path)
        .output()
    else {
        return false;
    };
    let stderr = String::from_utf8_lossy(&out.stderr);
    parse_codesign_authority(&stderr)
        .is_some_and(|auth| auth.starts_with("Developer ID Application:"))
}

#[cfg(target_os = "macos")]
fn detect_macos_signing_identity(target_app: &Path) -> Option<String> {
    // 1) Prefer the exact certificate already signing the installed app so TCC keeps matching.
    if target_app.exists() {
        if let Ok(out) = std::process::Command::new("codesign")
            .args(["-dvv"])
            .arg(target_app)
            .output()
        {
            let stderr = String::from_utf8_lossy(&out.stderr);
            if let Some(auth) = parse_codesign_authority(&stderr) {
                return Some(auth);
            }
        }
    }

    // 2) Otherwise select the best valid code-signing identity from the user's Keychain.
    let out = std::process::Command::new("security")
        .args(["find-identity", "-v", "-p", "codesigning"])
        .output()
        .ok()?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    parse_keychain_identity(&stdout)
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn parse_codesign_authority(codesign_stderr: &str) -> Option<String> {
    for line in codesign_stderr.lines() {
        if let Some(rest) = line.trim().strip_prefix("Authority=") {
            let auth = rest.trim();
            if !auth.is_empty() && !auth.eq_ignore_ascii_case("adhoc") {
                return Some(auth.to_string());
            }
        }
    }
    None
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn parse_keychain_identity(security_stdout: &str) -> Option<String> {
    let mut candidates: Vec<String> = Vec::new();
    for line in security_stdout.lines() {
        if let Some(start) = line.find('"') {
            if let Some(end) = line[start + 1..].find('"') {
                let name = line[start + 1..start + 1 + end].trim();
                if !name.is_empty() {
                    candidates.push(name.to_string());
                }
            }
        }
    }
    candidates
        .iter()
        .find(|c| c.starts_with("Developer ID Application:"))
        .or_else(|| candidates.iter().find(|c| c.starts_with("Apple Development:")))
        .or_else(|| candidates.first())
        .cloned()
}

/// Windows true silent in-place patcher:
/// Spawns a hidden PowerShell helper (`CREATE_NO_WINDOW`) that:
/// 1) Waits for the current Cross Remote PID to exit so binaries are unlocked.
/// 2) Runs the NSIS installer silently (`/S`) — overwriting in-place with zero wizard prompts.
/// 3) Automatically relaunches the freshly patched `cross-remote-app.exe` and cleans up temp files.
#[cfg(target_os = "windows")]
fn stage_and_spawn_patcher(installer_path: &Path) -> Result<bool> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let current_exe = std::env::current_exe().context("cannot resolve current exe path")?;
    let pid = std::process::id();
    let is_msi = installer_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.eq_ignore_ascii_case("msi"))
        .unwrap_or(false);

    let script_path = std::env::temp_dir().join(format!("cr-patch-{}.ps1", pid));
    let installer_str = installer_path.to_string_lossy().replace('\'', "''");
    let exe_str = current_exe.to_string_lossy().replace('\'', "''");

    let install_cmd = if is_msi {
        format!(
            "Start-Process -FilePath 'msiexec.exe' -ArgumentList '/i','\"{}\"' ,'/qn','/norestart' -Wait",
            installer_str
        )
    } else {
        // NSIS silent in-place update (/S) preserves user config and overwrites files cleanly
        format!(
            "Start-Process -FilePath '{}' -ArgumentList '/S' -Wait",
            installer_str
        )
    };

    let ps_script = format!(
        r#"
$ErrorActionPreference = 'SilentlyContinue'
Wait-Process -Id {pid} -Timeout 15
Start-Sleep -Milliseconds 400
{install_cmd}
Start-Sleep -Milliseconds 500
if (Test-Path '{exe}') {{
    Start-Process -FilePath '{exe}'
}} elseif (Test-Path "$env:LOCALAPPDATA\Cross Remote\cross-remote-app.exe") {{
    Start-Process -FilePath "$env:LOCALAPPDATA\Cross Remote\cross-remote-app.exe"
}}
Remove-Item -LiteralPath '{installer}' -Force
Remove-Item -LiteralPath $MyInvocation.MyCommand.Path -Force
"#,
        pid = pid,
        install_cmd = install_cmd,
        exe = exe_str,
        installer = installer_str,
    );

    std::fs::write(&script_path, ps_script)?;

    Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-File",
            script_path.to_str().unwrap_or(""),
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .context("failed to launch silent Windows patcher")?;

    info!("Spawned Windows silent in-place patcher for {:?}", current_exe);
    Ok(true)
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn stage_and_spawn_patcher(_installer_path: &Path) -> Result<bool> {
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

    #[test]
    fn parses_macos_codesign_and_keychain_identities() {
        let codesign_out = "Executable=/Applications/Cross Remote.app/Contents/MacOS/cross-remote-app\n\
Identifier=io.crossremote.desktop\n\
Authority=Apple Development: dev@example.com (TEAM123)\n\
Authority=Apple Root CA\n";
        assert_eq!(
            parse_codesign_authority(codesign_out).as_deref(),
            Some("Apple Development: dev@example.com (TEAM123)")
        );
        assert_eq!(parse_codesign_authority("Signature=adhoc\n"), None);

        let keychain_out = "  1) AAAA \"Self Signed Local\"\n  2) BBBB \"Apple Development: dev@example.com (TEAM123)\"\n     2 valid identities found\n";
        assert_eq!(
            parse_keychain_identity(keychain_out).as_deref(),
            Some("Apple Development: dev@example.com (TEAM123)")
        );
    }

    #[test]
    fn extracts_tag_from_github_web_redirect_url() {
        assert_eq!(
            extract_tag_from_release_url(
                "https://github.com/jagari/cross-remote/releases/tag/v0.8.1"
            )
            .as_deref(),
            Some("v0.8.1")
        );
        assert_eq!(
            extract_tag_from_release_url(
                "https://github.com/jagari/cross-remote/releases/tag/v1.2.3?foo=bar"
            )
            .as_deref(),
            Some("v1.2.3")
        );
        assert_eq!(
            extract_tag_from_release_url("https://github.com/jagari/cross-remote/releases"),
            None
        );
    }
}
