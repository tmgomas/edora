pub mod designcraft;
pub mod indesign;
pub mod template_ops;

use crate::models::{ExportConfig, PageConfig, PaperConfig, Setup};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportTarget {
    DesignCraft,
    InDesignCS6,
    InDesignCC,
}

impl ExportTarget {
    pub fn default_for_paper(paper: &PaperConfig) -> Self {
        if paper.export_config.use_override {
            if let Some(app) = &paper.export_config.default_app {
                return match app.to_ascii_uppercase().as_str() {
                    "DESIGNCRAFT" => Self::DesignCraft,
                    "CS6" => Self::InDesignCS6,
                    _ => Self::InDesignCC,
                };
            }
        }
        let p = paper.prefix.trim().to_ascii_lowercase();
        let n = paper.name.trim().to_ascii_lowercase();
        if p == "tkn" || p == "vrm" || n.contains("thinakaran") || n.contains("varamanjari") {
            Self::DesignCraft
        } else {
            Self::InDesignCC
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::DesignCraft => "DesignCraft Portable",
            Self::InDesignCS6 => "Adobe InDesign CS6 (32-bit COM)",
            Self::InDesignCC => "Adobe InDesign CC (64-bit COM)",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExportJob {
    pub target: ExportTarget,
    pub paper: PaperConfig,
    pub setup: Setup,
    pub selected_indices: Vec<usize>,
    pub export_config: ExportConfig,
    pub volume: i32,
    pub issue: i32,
    pub designcraft_dir: String,
}

#[derive(Debug, Clone)]
pub struct ExportReport {
    pub created_count: usize,
    pub output_dir: PathBuf,
    pub missing_templates: Vec<String>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum ExportEvent {
    Progress { current: usize, total: usize, message: String },
    Done(ExportReport),
}

pub fn format_page_number(page: &str, pad_zero: bool) -> String {
    let trimmed = page.trim();
    if pad_zero {
        if let Ok(n) = trimmed.parse::<u32>() {
            return format!("{:02}", n);
        }
    }
    trimmed.to_string()
}

pub fn mm_dd_from_date(date: &str) -> String {
    let parts: Vec<&str> = date.trim().split('-').collect();
    if parts.len() == 3 {
        format!("{}-{}", parts[1], parts[2])
    } else {
        date.trim().to_string()
    }
}

pub fn resolve_replacements(job: &ExportJob, page: &PageConfig) -> Vec<(String, String)> {
    let mut pairs = Vec::new();

    // 1. Built-in <Date_line> and <date_line_tab> (overridable via custom_replacements)
    let (default_date_line, default_date_line_tab) = crate::core::placeholders::default_date_lines(
        &job.paper.prefix,
        &job.paper.id,
        &job.setup.date,
    );

    let has_custom_date_line = job
        .export_config
        .custom_replacements
        .iter()
        .any(|r| r.tag.trim().eq_ignore_ascii_case("<Date_line>"));
    let has_custom_date_line_tab = job
        .export_config
        .custom_replacements
        .iter()
        .any(|r| r.tag.trim().eq_ignore_ascii_case("<date_line_tab>"));

    if !has_custom_date_line {
        pairs.push(("<Date_line>".to_string(), default_date_line));
    }
    if !has_custom_date_line_tab {
        pairs.push(("<date_line_tab>".to_string(), default_date_line_tab));
    }

    // 2. Custom replacements from DB (SystemSettings / PaperConfig)
    for r in &job.export_config.custom_replacements {
        let tag = r.tag.trim();
        if tag.is_empty() {
            continue;
        }
        let val = crate::core::placeholders::apply_date_placeholders(&r.value, &job.setup.date);
        pairs.push((tag.to_string(), val));
    }

    // 3. Special page numbering rules (<page_no>)
    let prefix_lc = job.paper.prefix.trim().to_ascii_lowercase();
    let is_roman_group = page.group.trim().eq_ignore_ascii_case("roman");
    let pad_for_paper =
        job.export_config.pad_page_numbers || prefix_lc == "din" || prefix_lc == "sil";

    let display_pg = if is_roman_group {
        page.page.trim().to_string()
    } else if prefix_lc == "sil" {
        if let Ok(n) = page.page.trim().parse::<u32>() {
            if n >= 29 {
                crate::core::roman::to_roman(n - 28)
            } else {
                format_page_number(&page.page, pad_for_paper)
            }
        } else {
            page.page.trim().to_string()
        }
    } else {
        format_page_number(&page.page, pad_for_paper)
    };

    pairs.push(("<page_no>".to_string(), display_pg));
    pairs.push(("<page_count>".to_string(), job.setup.pages_config.len().to_string()));
    pairs.push(("<vol>".to_string(), job.volume.to_string()));
    pairs.push(("<no>".to_string(), job.issue.to_string()));
    pairs
}
