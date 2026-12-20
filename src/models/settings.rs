use super::paper::ExportConfig;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSettings {
    pub id: String, // "default"
    #[serde(default)]
    pub export_config: ExportConfig,
    #[serde(default)]
    pub template_map: HashMap<String, String>,
    #[serde(default)]
    pub available_machines: Vec<String>,
}

impl Default for SystemSettings {
    fn default() -> Self {
        Self {
            id: "default".to_string(),
            export_config: ExportConfig::default(),
            template_map: HashMap::new(),
            available_machines: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkAddDefaults {
    pub count: usize,
    pub section: String,
    pub variant_mode: String, // "tabloid" | "standard" | "single"
    pub group: String,
}

impl Default for BulkAddDefaults {
    fn default() -> Self {
        Self {
            count: 8,
            section: "News".to_string(),
            variant_mode: "standard".to_string(),
            group: "Main".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppLocalConfig {
    pub db_path: String,
    #[serde(default)]
    pub designcraft_path: String,
    #[serde(default = "default_github_repo")]
    pub github_repo: String,
    #[serde(default)]
    pub github_token: String,
    #[serde(default = "default_true_flag")]
    pub auto_check_updates: bool,
    #[serde(default)]
    pub bulk_add_defaults: BulkAddDefaults,
    #[serde(default = "default_win_w")]
    pub window_width: f32,
    #[serde(default = "default_win_h")]
    pub window_height: f32,
}

fn default_github_repo() -> String {
    "tmgomas/edora".to_string()
}

fn default_true_flag() -> bool {
    true
}

fn default_win_w() -> f32 {
    1360.0
}

fn default_win_h() -> f32 {
    820.0
}

impl Default for AppLocalConfig {
    fn default() -> Self {
        Self {
            db_path: "template_manager.db".to_string(),
            designcraft_path: String::new(),
            github_repo: default_github_repo(),
            github_token: String::new(),
            auto_check_updates: true,
            bulk_add_defaults: BulkAddDefaults::default(),
            window_width: default_win_w(),
            window_height: default_win_h(),
        }
    }
}

impl AppLocalConfig {
    pub fn load_from(path: &Path) -> Self {
        if let Ok(text) = fs::read_to_string(path) {
            if let Ok(cfg) = serde_json::from_str::<Self>(&text) {
                return cfg;
            }
        }
        Self::default()
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, json).map_err(|e| e.to_string())
    }
}
