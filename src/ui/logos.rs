use crate::models::PaperConfig;
use eframe::egui;
use std::collections::HashMap;
use std::path::Path;

pub struct LogoCache {
    textures: HashMap<String, egui::TextureHandle>,
}

impl LogoCache {
    pub fn new(ctx: &egui::Context) -> Self {
        let mut textures = HashMap::new();
        let builtins: &[(&str, &[u8])] = &[
            ("din", include_bytes!("../../assets/logos/din.png")),
            ("sil", include_bytes!("../../assets/logos/sil.png")),
            ("suo", include_bytes!("../../assets/logos/suo.png")),
            ("tkn", include_bytes!("../../assets/logos/tkn.png")),
            ("vrm", include_bytes!("../../assets/logos/vrm.png")),
        ];

        for &(code, bytes) in builtins {
            if let Ok(img) = image::load_from_memory(bytes) {
                let rgba = img.into_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let color_img = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                let tex = ctx.load_texture(
                    format!("paper_logo_{}", code),
                    color_img,
                    egui::TextureOptions::LINEAR,
                );
                textures.insert(code.to_string(), tex);
            }
        }

        Self { textures }
    }

    pub fn get_for_paper(
        &mut self,
        ctx: &egui::Context,
        paper: &PaperConfig,
    ) -> Option<&egui::TextureHandle> {
        let custom = paper.logo_path.trim();
        if !custom.is_empty() && Path::new(custom).exists() {
            let key = format!("custom:{}", custom);
            if !self.textures.contains_key(&key) {
                if let Ok(bytes) = std::fs::read(custom) {
                    if let Ok(img) = image::load_from_memory(&bytes) {
                        let rgba = img.into_rgba8();
                        let size = [rgba.width() as usize, rgba.height() as usize];
                        let color_img =
                            egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                        let tex =
                            ctx.load_texture(&key, color_img, egui::TextureOptions::LINEAR);
                        self.textures.insert(key.clone(), tex);
                    }
                }
            }
            if let Some(t) = self.textures.get(&key) {
                return Some(t);
            }
        }

        let code = paper.prefix.trim().to_ascii_lowercase();
        self.textures.get(&code)
    }
}
