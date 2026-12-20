use super::layout::PageConfig;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Setup {
    pub id: String,
    pub date: String,       // YYYY-MM-DD
    pub paper_code: String, // e.g., "cdn", "suo", "sil"
    #[serde(default)]
    pub layout_name: String,
    #[serde(default)]
    pub pages_config: Vec<PageConfig>,
    pub total_pages: i32,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
}
