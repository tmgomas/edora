use crate::liberty::config::{LibertyPaperConfig, SelectionFormat};
use crate::liberty::http_client::fetch_liberty_pages;
use crate::liberty::win32_auto;
use crate::models::PaperConfig;
use chrono::NaiveDate;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    VK_A, VK_CONTROL, VK_DELETE, VK_DOWN, VK_ESCAPE, VK_G, VK_MENU, VK_RETURN, VK_RIGHT, VK_SPACE,
    VK_TAB,
};

#[derive(Debug, Clone)]
pub struct LibertyImportJob {
    pub paper: PaperConfig,
    pub senthuram_paper: Option<PaperConfig>,
    pub date_ymd: String, // YYYY-MM-DD
    pub pages: Vec<u32>,
    pub false_cover: bool,
    pub chain_senthuram: bool,
}

#[derive(Debug, Clone)]
pub enum LibertyEvent {
    Log(String),
    Progress { current: usize, total: usize, page: u32 },
    Done(LibertyReport),
}

#[derive(Debug, Clone, Default)]
pub struct LibertyReport {
    pub imported: Vec<u32>,
    pub failed: Vec<u32>,
    pub aborted: bool,
}

pub fn ymd_to_dd_mm_yyyy(ymd: &str) -> String {
    if let Ok(d) = NaiveDate::parse_from_str(ymd.trim(), "%Y-%m-%d") {
        d.format("%d/%m/%Y").to_string()
    } else {
        ymd.trim().to_string()
    }
}

pub fn ymd_to_mm_dd(ymd: &str) -> String {
    if let Ok(d) = NaiveDate::parse_from_str(ymd.trim(), "%Y-%m-%d") {
        d.format("%m-%d").to_string()
    } else {
        ymd.trim().to_string()
    }
}

/// Computes the exact `.indd` file path for a given Liberty paper config, date, and page number.
pub fn resolve_liberty_indd_path(cfg: &LibertyPaperConfig, date_ymd: &str, page: u32) -> PathBuf {
    let base = PathBuf::from(cfg.base_path.trim());
    if cfg.senthuram_template_mode {
        let fname = match page {
            1 => "van-Cover.indd",
            8 | 9 => "van-Double Spred.indd",
            16 => "van-Back Cover.indd",
            n if n % 2 == 1 => "van-odd.indd",
            _ => "van-even.indd",
        };
        return base.join(fname);
    }

    let mmdd = ymd_to_mm_dd(date_ymd);
    let mut dir = base.join(&mmdd);
    if cfg.use_section_folders {
        let sub = if page <= 16 {
            "Sec i"
        } else if page <= 28 {
            "Sec ii"
        } else {
            "Sec iii"
        };
        dir = dir.join(sub);
    }

    let nn = if page < 10 {
        format!("{:02}", page)
    } else {
        page.to_string()
    };
    let filename = format!("{}{}-pg{}.indd", cfg.file_prefix, mmdd, nn);
    dir.join(filename)
}

/// Auto-detects Daily News False Cover (`111` & `112`) from disk or Liberty HTTP response.
pub fn detect_daily_news_false_cover(cfg: &LibertyPaperConfig, date_ymd: &str) -> bool {
    let p111 = resolve_liberty_indd_path(cfg, date_ymd, 111);
    if p111.exists() {
        return true;
    }
    let ddmm = ymd_to_dd_mm_yyyy(date_ymd);
    if let Ok(entries) = fetch_liberty_pages(cfg, &ddmm) {
        if entries.iter().any(|e| e.page_num == Some(111)) {
            return true;
        }
    }
    false
}

/// Builds the fallback selection text (`GetPageSelectionString`) for a page.
pub fn page_selection_string(cfg: &LibertyPaperConfig, page: u32) -> String {
    let bw_suffix = match cfg.bw_pages_from {
        Some(from) if page >= from && page < 100 => "-BW",
        _ => "",
    };
    match cfg.selection_format {
        SelectionFormat::NumberAndPrefix => {
            format!("{}: {}{}{}", page, cfg.page_prefix, page, bw_suffix)
        }
        SelectionFormat::PrefixOnly => {
            format!("{}{}{}", cfg.page_prefix, page, bw_suffix)
        }
    }
}

/// Matches a ComboBox item against `^(?:\d+:\s*)?{prefix}{page}(?:-BW)?$`.
pub fn matches_liberty_combo_item(item: &str, page_prefix: &str, page: u32) -> bool {
    let trimmed = item.trim();
    let allow_tilde = page_prefix.starts_with('~');
    if !allow_tilde && trimmed.starts_with('~') {
        return false;
    }
    // Optional leading "12: "
    let without_num = if let Some(colon) = trimmed.find(':') {
        if trimmed[..colon].chars().all(|c| c.is_ascii_digit()) {
            trimmed[colon + 1..].trim_start()
        } else {
            trimmed
        }
    } else {
        trimmed
    };

    let expected_base = format!("{}{}", page_prefix, page);
    let expected_bw = format!("{}-BW", expected_base);
    without_num.eq_ignore_ascii_case(&expected_base)
        || without_num.eq_ignore_ascii_case(&expected_bw)
}

fn import_single_paper_batch(
    cfg: &LibertyPaperConfig,
    date_ymd: &str,
    pages: &[u32],
    indesign_hwnd: windows_sys::Win32::Foundation::HWND,
    cancel: &AtomicBool,
    tx: &Sender<LibertyEvent>,
    report: &mut LibertyReport,
) {
    let dd_mm_yyyy = ymd_to_dd_mm_yyyy(date_ymd);
    let total = pages.len();

    for (idx, &page) in pages.iter().enumerate() {
        if win32_auto::check_abort(cancel) {
            report.aborted = true;
            let _ = tx.send(LibertyEvent::Log("ABORTED by user (ESC / Stop).".to_string()));
            return;
        }

        let _ = tx.send(LibertyEvent::Progress {
            current: idx + 1,
            total,
            page,
        });

        let indd_path = resolve_liberty_indd_path(cfg, date_ymd, page);
        if !Path::new(&indd_path).exists() {
            let _ = tx.send(LibertyEvent::Log(format!(
                "Pg {:02} ⚠ File missing: {}",
                page,
                indd_path.display()
            )));
            report.failed.push(page);
            continue;
        }

        // 1. Activate InDesign
        win32_auto::activate_window(indesign_hwnd);
        thread::sleep(Duration::from_millis(180));

        // 2. Open Liberty6.0 -> Get Page via Alt + N*Right + Down + g
        win32_auto::send_key(VK_MENU);
        thread::sleep(Duration::from_millis(120));
        for _ in 0..cfg.menu_right_arrows {
            win32_auto::send_key(VK_RIGHT);
            thread::sleep(Duration::from_millis(35));
        }
        win32_auto::send_key(VK_DOWN);
        thread::sleep(Duration::from_millis(80));
        win32_auto::send_key(VK_G);

        let Some(dlg_hwnd) =
            win32_auto::wait_for_active_window_title("Liberty: Get Page", Duration::from_secs(5), cancel)
        else {
            if win32_auto::check_abort(cancel) {
                report.aborted = true;
                return;
            }
            let _ = tx.send(LibertyEvent::Log(format!(
                "Pg {:02} ❌ Timeout waiting for 'Liberty: Get Page'",
                page
            )));
            report.failed.push(page);
            continue;
        };

        // 3. Date -> Tab -> Edition -> Tab
        win32_auto::send_unicode_text(&dd_mm_yyyy);
        thread::sleep(Duration::from_millis(60));
        win32_auto::send_key(VK_TAB);
        thread::sleep(Duration::from_millis(60));
        win32_auto::send_unicode_text(&cfg.edition_str);
        thread::sleep(Duration::from_millis(60));
        win32_auto::send_key(VK_TAB);
        thread::sleep(Duration::from_millis(120));

        // 4. Select page in ComboBox (with fallback to Unicode typing)
        let selected = win32_auto::select_combobox_item_matching(dlg_hwnd, |item| {
            matches_liberty_combo_item(item, &cfg.page_prefix, page)
        });
        if selected.is_none() {
            win32_auto::send_chord(VK_CONTROL, VK_A);
            thread::sleep(Duration::from_millis(40));
            win32_auto::send_key(VK_DELETE);
            thread::sleep(Duration::from_millis(40));
            win32_auto::send_unicode_text(&page_selection_string(cfg, page));
            thread::sleep(Duration::from_millis(80));
        }

        // 5. Paste .indd path into TLMDFileOpenEdit1
        let path_str = indd_path.to_string_lossy().to_string();
        win32_auto::paste_into_lmd_file_edit(dlg_hwnd, &path_str);
        thread::sleep(Duration::from_millis(80));

        // 6. Submit OK (Tab -> Space)
        win32_auto::send_key(VK_TAB);
        thread::sleep(Duration::from_millis(60));
        win32_auto::send_key(VK_SPACE);

        // 7. Wait up to 5s for "Getpage confirmation" -> Tab -> Enter
        if win32_auto::wait_for_active_window_title(
            "Getpage confirmation",
            Duration::from_secs(5),
            cancel,
        )
        .is_some()
        {
            win32_auto::send_key(VK_TAB);
            thread::sleep(Duration::from_millis(60));
            win32_auto::send_key(VK_RETURN);
        } else {
            if win32_auto::check_abort(cancel) {
                report.aborted = true;
                return;
            }
            win32_auto::send_key(VK_ESCAPE);
            let _ = tx.send(LibertyEvent::Log(format!(
                "Pg {:02} ❌ Timeout on 'Getpage confirmation'",
                page
            )));
            report.failed.push(page);
            continue;
        }

        // 8. Wait up to 15s for "Liberty: Pagination -Information"
        if let Some(info_hwnd) = win32_auto::wait_for_active_window_title(
            "Liberty: Pagination -Information",
            Duration::from_secs(15),
            cancel,
        ) {
            let ok_msg = win32_auto::window_contains_text(info_hwnd, "successfully imported");
            win32_auto::send_key(VK_SPACE);
            if ok_msg {
                report.imported.push(page);
                let _ = tx.send(LibertyEvent::Log(format!("Pg {:02} ✅ Imported", page)));
            } else {
                report.imported.push(page);
                let _ = tx.send(LibertyEvent::Log(format!(
                    "Pg {:02} ✅ Confirmed (Info dialog closed)",
                    page
                )));
            }
        } else {
            if win32_auto::check_abort(cancel) {
                report.aborted = true;
                return;
            }
            let _ = tx.send(LibertyEvent::Log(format!(
                "Pg {:02} ❌ Timeout on Pagination Info dialog",
                page
            )));
            report.failed.push(page);
            continue;
        }

        // Cooldown between pages (checking abort in 100ms chunks)
        let mut waited = 0u64;
        while waited < cfg.cooldown_ms {
            if win32_auto::check_abort(cancel) {
                report.aborted = true;
                let _ = tx.send(LibertyEvent::Log("ABORTED by user (ESC / Stop).".to_string()));
                return;
            }
            thread::sleep(Duration::from_millis(100));
            waited += 100;
        }
    }
}

pub fn run_liberty_import(
    job: LibertyImportJob,
    cancel: Arc<AtomicBool>,
    tx: Sender<LibertyEvent>,
) {
    let mut report = LibertyReport::default();

    let Some(indesign_hwnd) = win32_auto::find_indesign_hwnd() else {
        let _ = tx.send(LibertyEvent::Log(
            "❌ Adobe InDesign is not running! Please open InDesign first.".to_string(),
        ));
        report.failed = job.pages.clone();
        let _ = tx.send(LibertyEvent::Done(report));
        return;
    };

    let mut pages = job.pages.clone();
    if job.false_cover && pages.first().copied() == Some(1) {
        if !pages.contains(&112) {
            pages.insert(0, 112);
        }
        if !pages.contains(&111) {
            pages.insert(0, 111);
        }
    }

    let _ = tx.send(LibertyEvent::Log(format!(
        "Starting Liberty Import for {} ({}) — {} pages (Press ESC anytime to abort)",
        job.paper.name,
        ymd_to_dd_mm_yyyy(&job.date_ymd),
        pages.len()
    )));

    import_single_paper_batch(
        &job.paper.liberty_config,
        &job.date_ymd,
        &pages,
        indesign_hwnd,
        &cancel,
        &tx,
        &mut report,
    );

    // Optional VRMMain -> Senthuram (1..=16) chain
    if !report.aborted && job.chain_senthuram && job.paper.liberty_config.chain_senthuram {
        if let Some(sen) = &job.senthuram_paper {
            let _ = tx.send(LibertyEvent::Log(
                "Chaining Senthuram (Pages 1–16)...".to_string(),
            ));
            let sen_pages: Vec<u32> = (1..=16).collect();
            import_single_paper_batch(
                &sen.liberty_config,
                &job.date_ymd,
                &sen_pages,
                indesign_hwnd,
                &cancel,
                &tx,
                &mut report,
            );
        }
    }

    let _ = tx.send(LibertyEvent::Done(report));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_combo_item_matching() {
        assert!(matches_liberty_combo_item("1: CDN-Page-1", "CDN-Page-", 1));
        assert!(matches_liberty_combo_item("17: CDN-Page-17-BW", "CDN-Page-", 17));
        assert!(!matches_liberty_combo_item("~CDN-Page-1", "CDN-Page-", 1));
        assert!(matches_liberty_combo_item("~sen-page-5", "~sen-page-", 5));
        assert!(!matches_liberty_combo_item("1: CDN-Page-11", "CDN-Page-", 1));
    }

    #[test]
    fn test_paths_silumina_and_senthuram() {
        let sil = LibertyPaperConfig::default_for_prefix("sil");
        assert!(resolve_liberty_indd_path(&sil, "2026-12-20", 12)
            .to_string_lossy()
            .ends_with(r"12-20\Sec i\sil-12-20-pg12.indd"));
        assert!(resolve_liberty_indd_path(&sil, "2026-12-20", 29)
            .to_string_lossy()
            .ends_with(r"12-20\Sec iii\sil-12-20-pg29.indd"));

        let sen = LibertyPaperConfig::default_for_prefix("sen");
        assert!(resolve_liberty_indd_path(&sen, "2026-12-20", 1)
            .to_string_lossy()
            .ends_with("van-Cover.indd"));
        assert!(resolve_liberty_indd_path(&sen, "2026-12-20", 8)
            .to_string_lossy()
            .ends_with("van-Double Spred.indd"));
        assert!(resolve_liberty_indd_path(&sen, "2026-12-20", 16)
            .to_string_lossy()
            .ends_with("van-Back Cover.indd"));
    }
}
