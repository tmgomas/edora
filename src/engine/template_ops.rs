use crate::core::template_matcher::{find_fixed_template, scan_template_files};
use crate::models::PaperConfig;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct TemplateCheckRow {
    pub section: String,
    pub variant: String,
    pub matched_path: Option<PathBuf>,
}

/// Scans `paper.templates_root` recursively and checks every `(section, variant)` pair.
pub fn verify_paper_templates(paper: &PaperConfig) -> Vec<TemplateCheckRow> {
    let root = Path::new(paper.templates_root.trim());
    let files = scan_template_files(root);
    let mut rows = Vec::new();

    for section in &paper.sections {
        let variants = paper
            .variant_map
            .get(section)
            .cloned()
            .unwrap_or_else(|| vec!["Standard".to_string()]);
        if variants.is_empty() {
            let matched = find_fixed_template(section, "", &paper.template_map, &files);
            rows.push(TemplateCheckRow {
                section: section.clone(),
                variant: String::new(),
                matched_path: matched,
            });
        } else {
            for variant in variants {
                let matched = find_fixed_template(section, &variant, &paper.template_map, &files);
                rows.push(TemplateCheckRow {
                    section: section.clone(),
                    variant,
                    matched_path: matched,
                });
            }
        }
    }
    rows
}

/// Generates a consistent safe filename for imported or newly created templates.
pub fn canonical_template_filename(section: &str, variant: &str, ext: &str) -> String {
    let clean_part = |s: &str| -> String {
        s.chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect::<String>()
            .trim_matches('_')
            .to_string()
    };
    let sec = clean_part(section);
    let var = clean_part(variant);
    let clean_ext = ext.trim_start_matches('.');
    if var.is_empty() {
        format!("{}.{}", sec, clean_ext)
    } else {
        format!("{}_{}.{}", sec, var, clean_ext)
    }
}

/// Copies a selected source template file into `templates_root` using consistent naming.
pub fn import_template_file(
    templates_root: &str,
    section: &str,
    variant: &str,
    source_path: &Path,
) -> Result<PathBuf, String> {
    let root = Path::new(templates_root.trim());
    if templates_root.trim().is_empty() {
        return Err("Templates Root Folder is not configured.".to_string());
    }
    fs::create_dir_all(root).map_err(|e| format!("Failed to create templates folder: {}", e))?;

    let ext = source_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("indd");
    let target_name = canonical_template_filename(section, variant, ext);
    let dest = root.join(target_name);
    fs::copy(source_path, &dest).map_err(|e| format!("Failed to copy template file: {}", e))?;
    Ok(dest)
}

/// Writes an InDesign JSX helper script to create a blank `.indd` document inside `templates_root`.
/// Execution of COM/VBS happens cleanly in Phase 5; for now this creates the `.jsx` script ready to run.
pub fn create_blank_template_jsx(
    templates_root: &str,
    section: &str,
    variant: &str,
) -> Result<PathBuf, String> {
    let root = Path::new(templates_root.trim());
    if templates_root.trim().is_empty() {
        return Err("Templates Root Folder is not configured.".to_string());
    }
    fs::create_dir_all(root).map_err(|e| format!("Failed to create templates folder: {}", e))?;

    let indd_name = canonical_template_filename(section, variant, "indd");
    let indd_path = root.join(indd_name);
    let escaped = indd_path.to_string_lossy().replace('\\', "\\\\");

    let jsx = format!(
        "var doc = app.documents.add();\ndoc.save(new File(\"{}\"));\ndoc.close(SaveOptions.NO);\n",
        escaped
    );
    let jsx_path = std::env::temp_dir().join("tm_create_blank.jsx");
    fs::write(&jsx_path, jsx).map_err(|e| format!("Failed to write JSX script: {}", e))?;
    Ok(jsx_path)
}
