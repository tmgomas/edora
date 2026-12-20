use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_rc_exe(target: &str) -> Option<PathBuf> {
    if let Ok(path) = Command::new("where").arg("rc.exe").output() {
        if path.status.success() {
            if let Some(first) = String::from_utf8_lossy(&path.stdout).lines().next() {
                let p = PathBuf::from(first.trim());
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }

    let arch = if target.starts_with("i686") { "x86" } else { "x64" };
    let kits_bin = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = std::fs::read_dir(kits_bin) {
        let mut versions: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        versions.sort();
        versions.reverse();
        for ver in versions {
            let candidate = ver.join(arch).join("rc.exe");
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }
    None
}

fn main() {
    println!("cargo:rerun-if-changed=assets/edora.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");

    let target = env::var("TARGET").unwrap_or_default();
    if !target.contains("windows") {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let res_path = out_dir.join("edora.res");

    if let Some(rc) = find_rc_exe(&target) {
        let status = Command::new(rc)
            .args([
                "/nologo",
                "/fo",
                &res_path.to_string_lossy(),
                "assets/edora.rc",
            ])
            .status();
        if let Ok(s) = status {
            if s.success() && res_path.exists() {
                println!("cargo:rustc-link-arg-bins={}", res_path.display());
            }
        }
    }
}
