use crate::liberty::config::LibertyPaperConfig;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct VolumeConfig {
    pub base_date: String, // YYYY-MM-DD
    pub base_volume: i32,
    pub base_issue: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SkipDate {
    pub date: String, // YYYY-MM-DD
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomReplacement {
    pub tag: String,
    #[serde(alias = "format", default)]
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportConfig {
    #[serde(default)]
    pub custom_replacements: Vec<CustomReplacement>,
    #[serde(default = "default_true")]
    pub pad_page_numbers: bool,
    #[serde(default)]
    pub default_app: Option<String>, // "CC" | "CS6" | "DESIGNCRAFT"
    #[serde(default)]
    pub use_override: bool,
}

fn default_true() -> bool {
    true
}

impl Default for ExportConfig {
    fn default() -> Self {
        Self {
            custom_replacements: vec![
                CustomReplacement {
                    tag: "<Date_line>".to_string(),
                    value: "{dddd_EN}, {MMMM_EN} {DD}, {YYYY}".to_string(),
                },
                CustomReplacement {
                    tag: "<date_line_tab>".to_string(),
                    value: "{DD}-{MM}-{YYYY}".to_string(),
                },
            ],
            pad_page_numbers: true,
            default_app: None,
            use_override: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaperConfig {
    pub id: String,
    pub name: String,
    pub prefix: String,
    #[serde(default)]
    pub edition: String,
    #[serde(default)]
    pub initials: String,
    #[serde(default = "default_logo_color")]
    pub logo_color: String,
    #[serde(default = "default_logo_text_color")]
    pub logo_text_color: String,
    #[serde(default)]
    pub logo_path: String,

    #[serde(default)]
    pub templates_root: String,
    #[serde(default)]
    pub output_folder: String,

    // Optional compatibility columns from Editorial Production Hub
    #[serde(default)]
    pub final_pages_folder: Option<String>,
    #[serde(default)]
    pub final_pdf_folder: Option<String>,
    #[serde(default)]
    pub transition_folder: Option<String>,
    #[serde(default)]
    pub indd_backup_folder: Option<String>,
    #[serde(default)]
    pub ftp_path: Option<String>,
    #[serde(default)]
    pub ad_ftp_path: Option<String>,
    #[serde(default)]
    pub paper_ai_rules: Option<String>,
    #[serde(default)]
    pub custom_final_paths: Option<String>,

    #[serde(default)]
    pub volume_config: VolumeConfig,
    #[serde(default)]
    pub skip_dates: Vec<SkipDate>,
    #[serde(default)]
    pub sections: Vec<String>,
    #[serde(default)]
    pub variant_map: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub template_map: HashMap<String, String>,
    #[serde(default)]
    pub export_config: ExportConfig,
    #[serde(default)]
    pub liberty_config: LibertyPaperConfig,
}

fn default_logo_color() -> String {
    "#3BB7D9".to_string()
}

fn default_logo_text_color() -> String {
    "#0E0F13".to_string()
}
