use serde::Deserialize;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::process::Command;
use std::sync::mpsc::Sender;
use std::time::Duration;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone)]
pub struct ReleaseInfo {
    pub version: String,
    pub notes: String,
    pub asset_name: String,
    pub download_url: String,
    pub asset_size: u64,
}

#[derive(Debug, Clone)]
pub enum UpdateEvent {
    CheckResult(Result<Option<ReleaseInfo>, String>),
    DownloadProgress { downloaded: u64, total: u64 },
    ReadyToRestart,
    Error(String),
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    size: u64,
}

/// Removes leftover `edora.exe.old` after a previous self-update.
pub fn cleanup_old_exe() {
    if let Ok(exe) = std::env::current_exe() {
        let mut old = exe.as_os_str().to_os_string();
        old.push(".old");
        let _ = fs::remove_file(old);
    }
}

fn parse_semver(v: &str) -> (u32, u32, u32) {
    let clean = v.trim().trim_start_matches(['v', 'V']);
    let clean = clean.split('-').next().unwrap_or(clean);
    let mut parts = clean.split('.').filter_map(|p| p.parse::<u32>().ok());
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

pub fn is_newer_version(latest: &str, current: &str) -> bool {
    parse_semver(latest) > parse_semver(current)
}

pub fn check_latest_release(repo: &str, token: &str) -> Result<Option<ReleaseInfo>, String> {
    let repo = repo.trim().trim_matches('/');
    if repo.is_empty() || !repo.contains('/') {
        return Err("Invalid GitHub repository format (expected owner/repo).".to_string());
    }

    let url = format!("https://api.github.com/repos/{}/releases/latest", repo);
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout_read(Duration::from_secs(15))
        .build();

    let mut req = agent
        .get(&url)
        .set("User-Agent", &format!("Edora/{}", CURRENT_VERSION))
        .set("Accept", "application/vnd.github+json");
    if !token.trim().is_empty() {
        req = req.set("Authorization", &format!("Bearer {}", token.trim()));
    }

    let resp = req.call().map_err(|e| match e {
        ureq::Error::Status(404, _) => "No GitHub releases published yet.".to_string(),
        ureq::Error::Status(code, _) => format!("GitHub API HTTP {}", code),
        other => format!("Network error: {}", other),
    })?;

    let body_text = resp
        .into_string()
        .map_err(|e| format!("Failed reading GitHub response: {}", e))?;
    let rel: GhRelease = serde_json::from_str(&body_text)
        .map_err(|e| format!("Failed parsing GitHub JSON: {}", e))?;

    if !is_newer_version(&rel.tag_name, CURRENT_VERSION) {
        return Ok(None);
    }

    // Prefer edora.exe, otherwise any .exe asset
    let asset = rel
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("edora.exe"))
        .or_else(|| {
            rel.assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
        })
        .ok_or_else(|| {
            format!(
                "Release {} found, but no .exe asset is attached.",
                rel.tag_name
            )
        })?;

    // For private repos with token, GitHub requires downloading via API asset `url` with Accept: application/octet-stream
    let dl_url = if !token.trim().is_empty() && !asset.url.is_empty() {
        asset.url.clone()
    } else {
        asset.browser_download_url.clone()
    };

    Ok(Some(ReleaseInfo {
        version: rel.tag_name.trim_start_matches(['v', 'V']).to_string(),
        notes: rel.body.unwrap_or_default(),
        asset_name: asset.name.clone(),
        download_url: dl_url,
        asset_size: asset.size,
    }))
}

pub fn download_and_install_update(
    release: ReleaseInfo,
    token: String,
    tx: Sender<UpdateEvent>,
) {
    let exe_path = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            let _ = tx.send(UpdateEvent::Error(format!("Cannot locate current exe: {}", e)));
            return;
        }
    };

    let mut new_path = exe_path.as_os_str().to_os_string();
    new_path.push(".new");
    let new_path = std::path::PathBuf::from(new_path);

    let mut old_path = exe_path.as_os_str().to_os_string();
    old_path.push(".old");
    let old_path = std::path::PathBuf::from(old_path);

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(60))
        .build();

    let mut req = agent
        .get(&release.download_url)
        .set("User-Agent", &format!("Edora/{}", CURRENT_VERSION));
    if !token.trim().is_empty() {
        req = req
            .set("Authorization", &format!("Bearer {}", token.trim()))
            .set("Accept", "application/octet-stream");
    }

    let resp = match req.call() {
        Ok(r) => r,
        Err(e) => {
            let _ = tx.send(UpdateEvent::Error(format!("Download failed: {}", e)));
            return;
        }
    };

    let total = resp
        .header("Content-Length")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(release.asset_size);

    let mut reader = resp.into_reader();
    let mut out = match File::create(&new_path) {
        Ok(f) => f,
        Err(e) => {
            let _ = tx.send(UpdateEvent::Error(format!("Cannot create temp exe: {}", e)));
            return;
        }
    };

    let mut buf = [0u8; 65536];
    let mut downloaded = 0u64;
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if let Err(e) = out.write_all(&buf[..n]) {
                    let _ = tx.send(UpdateEvent::Error(format!("Disk write error: {}", e)));
                    let _ = fs::remove_file(&new_path);
                    return;
                }
                downloaded += n as u64;
                let _ = tx.send(UpdateEvent::DownloadProgress { downloaded, total });
            }
            Err(e) => {
                let _ = tx.send(UpdateEvent::Error(format!("Download read error: {}", e)));
                let _ = fs::remove_file(&new_path);
                return;
            }
        }
    }
    drop(out);

    // Swap running exe on Windows: rename current -> .old, rename .new -> current, relaunch!
    let _ = fs::remove_file(&old_path);
    if let Err(e) = fs::rename(&exe_path, &old_path) {
        let _ = fs::remove_file(&new_path);
        let _ = tx.send(UpdateEvent::Error(format!(
            "Failed to move running exe: {}",
            e
        )));
        return;
    }

    if let Err(e) = fs::rename(&new_path, &exe_path) {
        // Rollback
        let _ = fs::rename(&old_path, &exe_path);
        let _ = tx.send(UpdateEvent::Error(format!(
            "Failed to install new exe: {}",
            e
        )));
        return;
    }

    if let Err(e) = Command::new(&exe_path).spawn() {
        let _ = tx.send(UpdateEvent::Error(format!(
            "Updated, but failed to relaunch automatically: {}",
            e
        )));
        return;
    }

    let _ = tx.send(UpdateEvent::ReadyToRestart);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_semver_compare() {
        assert!(is_newer_version("v0.1.1", "0.1.0"));
        assert!(is_newer_version("0.2.0", "0.1.9"));
        assert!(is_newer_version("1.0.0", "0.9.9"));
        assert!(!is_newer_version("v0.1.0", "0.1.0"));
        assert!(!is_newer_version("0.0.9", "0.1.0"));
    }
}
