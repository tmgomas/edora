use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SelectionFormat {
    NumberAndPrefix,
    PrefixOnly,
}

impl Default for SelectionFormat {
    fn default() -> Self {
        Self::NumberAndPrefix
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibertyPaperConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub edition_str: String, // e.g. "DNMain", "DMMain", "SILMain"
    #[serde(default)]
    pub page_prefix: String, // e.g. "CDN-Page-", "~sen-page-"
    #[serde(default)]
    pub base_path: String, // e.g. "K:\\Dailynews\\Pages\\"
    #[serde(default)]
    pub file_prefix: String, // e.g. "cdn-", "van-"
    #[serde(default)]
    pub selection_format: SelectionFormat,
    #[serde(default = "default_server_ip")]
    pub server_ip: String, // "192.168.11.45"
    #[serde(default = "default_port")]
    pub server_port: u16, // 81, 82, 83
    #[serde(default)]
    pub publication_param: String, // e.g. "DailyNews", "DinaMina"
    #[serde(default)]
    pub edition_code: String, // e.g. "DNM", "DMM", "SMM", "CTY", "CWY", "SEN"
    #[serde(default)]
    pub bw_pages_from: Option<u32>, // e.g. Some(17) for Daily News
    #[serde(default)]
    pub use_section_folders: bool, // true for Silumina
    #[serde(default)]
    pub senthuram_template_mode: bool, // true for Senthuram
    #[serde(default)]
    pub chain_senthuram: bool, // true for VRMMain
    #[serde(default = "default_menu_offset")]
    pub menu_right_arrows: u32, // default 9
    #[serde(default = "default_cooldown_ms")]
    pub cooldown_ms: u64, // default 1000
}

fn default_server_ip() -> String {
    "192.168.11.45".to_string()
}

fn default_port() -> u16 {
    81
}

fn default_menu_offset() -> u32 {
    9
}

fn default_cooldown_ms() -> u64 {
    1000
}

impl Default for LibertyPaperConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            edition_str: String::new(),
            page_prefix: String::new(),
            base_path: String::new(),
            file_prefix: String::new(),
            selection_format: SelectionFormat::NumberAndPrefix,
            server_ip: default_server_ip(),
            server_port: default_port(),
            publication_param: String::new(),
            edition_code: String::new(),
            bw_pages_from: None,
            use_section_folders: false,
            senthuram_template_mode: false,
            chain_senthuram: false,
            menu_right_arrows: default_menu_offset(),
            cooldown_ms: default_cooldown_ms(),
        }
    }
}

impl LibertyPaperConfig {
    /// Pre-seeded Liberty defaults ported verbatim from `Liberty Flow.ahk`.
    pub fn default_for_prefix(prefix: &str) -> Self {
        match prefix.trim().to_ascii_lowercase().as_str() {
            "cdn" => Self {
                enabled: true,
                edition_str: "DNMain".into(),
                page_prefix: "CDN-Page-".into(),
                base_path: r"K:\Dailynews\Pages\".into(),
                file_prefix: "cdn-".into(),
                selection_format: SelectionFormat::NumberAndPrefix,
                server_ip: "192.168.11.45".into(),
                server_port: 83,
                publication_param: "DailyNews".into(),
                edition_code: "DNM".into(),
                bw_pages_from: Some(17),
                ..Self::default()
            },
            "din" => Self {
                enabled: true,
                edition_str: "DMMain".into(),
                page_prefix: "DIN-Page-".into(),
                base_path: r"K:\Dinamina\Pages\".into(),
                file_prefix: "din-".into(),
                selection_format: SelectionFormat::NumberAndPrefix,
                server_ip: "192.168.11.45".into(),
                server_port: 81,
                publication_param: "DinaMina".into(),
                edition_code: "DMM".into(),
                ..Self::default()
            },
            "sil" => Self {
                enabled: true,
                edition_str: "SILMain".into(),
                page_prefix: "SIL-Page-".into(),
                base_path: r"K:\Silumina\6-Pages\".into(),
                file_prefix: "sil-".into(),
                selection_format: SelectionFormat::NumberAndPrefix,
                server_ip: "192.168.11.45".into(),
                server_port: 81,
                publication_param: "SiluMina".into(),
                edition_code: "SMM".into(),
                use_section_folders: true,
                ..Self::default()
            },
            "tkn" => Self {
                enabled: true,
                edition_str: "TKNMain".into(),
                page_prefix: "DTKN-Page-".into(),
                base_path: r"K:\Thinakaran\Pages\".into(),
                file_prefix: "tkn-".into(),
                selection_format: SelectionFormat::NumberAndPrefix,
                server_ip: "192.168.11.45".into(),
                server_port: 82,
                publication_param: "Thinakaran".into(),
                edition_code: "CTY".into(),
                ..Self::default()
            },
            "vrm" => Self {
                enabled: true,
                edition_str: "VRMMain".into(),
                page_prefix: "TVRM-Page-".into(),
                base_path: r"K:\Vaaramanjary\Pages\".into(),
                file_prefix: "vrm-".into(),
                selection_format: SelectionFormat::PrefixOnly,
                server_ip: "192.168.11.45".into(),
                server_port: 82,
                publication_param: "Varamanjari".into(),
                edition_code: "CWY".into(),
                chain_senthuram: true,
                ..Self::default()
            },
            "sen" => Self {
                enabled: true,
                edition_str: "Senthooram".into(),
                page_prefix: "~sen-page-".into(),
                base_path: r"K:\Vaaramanjary\Pages\Senthooram Template\".into(),
                file_prefix: "van-".into(),
                selection_format: SelectionFormat::PrefixOnly,
                server_ip: "192.168.11.45".into(),
                server_port: 82,
                publication_param: "Varamanjari".into(),
                edition_code: "SEN".into(),
                senthuram_template_mode: true,
                ..Self::default()
            },
            _ => Self::default(),
        }
    }
}
