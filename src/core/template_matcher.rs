use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Normalizes text for forgiving template filename matching (lowercase alphanumeric only).
pub fn clean_text(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// Recursively collects template files (`.indd`, `.indt`, `.idml`, `.designcraft`) under `root`.
pub fn scan_template_files(root: &Path) -> Vec<PathBuf> {
    let mut results = Vec::new();
    if !root.is_dir() {
        return results;
    }
    let allowed = ["indd", "indt", "idml", "designcraft"];
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                if allowed.contains(&ext.to_ascii_lowercase().as_str()) {
                    results.push(path);
                }
            }
        }
    }
    results.sort();
    results
}

/// Fixed-template lookup (`templateMap["section|variant"]`), with normalized fallback.
pub fn find_fixed_template(
    section: &str,
    variant: &str,
    template_map: &HashMap<String, String>,
    files: &[PathBuf],
) -> Option<PathBuf> {
    let key = format!("{}|{}", section, variant);
    if let Some(p) = template_map.get(&key) {
        let path = PathBuf::from(p);
        if path.exists() {
            return Some(path);
        }
    }
    find_smart_template(section, variant, files)
}

/// Smart template lookup: exact normalized match -> prefix match -> substring match.
pub fn find_smart_template(section: &str, variant: &str, files: &[PathBuf]) -> Option<PathBuf> {
    let target_full = clean_text(&format!("{}{}", section, variant));
    let target_var = clean_text(variant);
    let target_sec = clean_text(section);

    // 1. Exact stem match
    for f in files {
        if let Some(stem) = f.file_stem().and_then(|s| s.to_str()) {
            if clean_text(stem) == target_full {
                return Some(f.clone());
            }
        }
    }

    // 2. Prefix match
    for f in files {
        if let Some(stem) = f.file_stem().and_then(|s| s.to_str()) {
            let cleaned = clean_text(stem);
            if !target_full.is_empty() && cleaned.starts_with(&target_full) {
                return Some(f.clone());
            }
        }
    }

    // 3. Substring match containing both section & variant
    for f in files {
        if let Some(stem) = f.file_stem().and_then(|s| s.to_str()) {
            let cleaned = clean_text(stem);
            if !target_sec.is_empty()
                && !target_var.is_empty()
                && cleaned.contains(&target_sec)
                && cleaned.contains(&target_var)
            {
                return Some(f.clone());
            }
        }
    }

    // 4. Fallback: variant-only match
    if !target_var.is_empty() {
        for f in files {
            if let Some(stem) = f.file_stem().and_then(|s| s.to_str()) {
                if clean_text(stem) == target_var {
                    return Some(f.clone());
                }
            }
        }
    }

    None
}

/// Returns paper-specific output subfolder for a given page/group.
pub fn get_output_subfolder(paper_prefix: &str, page: &str, group: &str) -> Option<String> {
    let prefix = paper_prefix.trim().to_ascii_lowercase();
    match prefix.as_str() {
        "suo" => {
            let trimmed = group.trim();
            if !trimmed.is_empty() {
                Some(trimmed.to_string())
            } else {
                None
            }
        }
        "sil" => {
            if let Ok(n) = page.trim().parse::<u32>() {
                if n <= 16 {
                    Some("Sec i".to_string())
                } else if n <= 28 {
                    Some("Sec ii".to_string())
                } else {
                    Some("Sec iii".to_string())
                }
            } else {
                Some("Sec iii".to_string())
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clean_and_routing() {
        assert_eq!(clean_text("Page_1 - (Odd)!"), "page1odd");
        assert_eq!(get_output_subfolder("sil", "10", "Main").as_deref(), Some("Sec i"));
        assert_eq!(get_output_subfolder("sil", "20", "Main").as_deref(), Some("Sec ii"));
        assert_eq!(get_output_subfolder("sil", "29", "Main").as_deref(), Some("Sec iii"));
        assert_eq!(get_output_subfolder("sil", "i", "Roman").as_deref(), Some("Sec iii"));
    }
}
