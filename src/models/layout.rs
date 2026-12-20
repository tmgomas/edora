use serde::{Deserialize, Deserializer, Serialize};

fn deserialize_page_string<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    let val = serde_json::Value::deserialize(deserializer)?;
    match val {
        serde_json::Value::String(s) => Ok(s),
        serde_json::Value::Number(n) => Ok(n.to_string()),
        _ => Ok(String::new()),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PageConfig {
    #[serde(deserialize_with = "deserialize_page_string")]
    pub page: String,
    #[serde(default)]
    pub section: String,
    #[serde(default)]
    pub variant: String,
    #[serde(default = "default_group")]
    pub group: String,
}

fn default_group() -> String {
    "Main".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutTemplate {
    pub id: String,
    pub paper_id: String,
    pub layout_name: String,
    #[serde(default)]
    pub pages_config: Vec<PageConfig>,
}
