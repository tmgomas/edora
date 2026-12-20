use super::{mm_dd_from_date, resolve_replacements, ExportEvent, ExportJob, ExportReport};
use crate::core::template_matcher::{
    find_fixed_template, find_smart_template, get_output_subfolder, scan_template_files,
};
use serde_json::json;
use std::fs;
use std::net::{SocketAddr, TcpStream};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
use std::sync::mpsc::Sender;
use std::thread;
use std::time::{Duration, Instant};

fn is_port_open(port: u16) -> bool {
    let addr: SocketAddr = format!("127.0.0.1:{}", port).parse().unwrap();
    TcpStream::connect_timeout(&addr, Duration::from_millis(500)).is_ok()
}

fn locate_designcraft_binaries(configured_dir: &str) -> Option<(PathBuf, PathBuf)> {
    let candidates = [
        configured_dir.trim(),
        r"C:\DesignCraftPortable",
        ".",
    ];
    for c in &candidates {
        if c.is_empty() {
            continue;
        }
        let dir = Path::new(c);
        let gui = dir.join("designcraft.exe");
        let cli = dir.join("designcraft-cli.exe");
        if gui.exists() && cli.exists() {
            return Some((gui, cli));
        }
    }
    None
}

pub fn run_designcraft_export(job: ExportJob, tx: &Sender<ExportEvent>) {
    let mmdd = mm_dd_from_date(&job.setup.date);
    let base_out = PathBuf::from(job.paper.output_folder.trim()).join(&mmdd);
    let mut report = ExportReport {
        created_count: 0,
        output_dir: base_out.clone(),
        missing_templates: Vec::new(),
        errors: Vec::new(),
    };

    let Some((gui_exe, cli_exe)) = locate_designcraft_binaries(&job.designcraft_dir) else {
        report.errors.push(
            "Could not locate designcraft.exe / designcraft-cli.exe. Set the folder in Global Settings."
                .to_string(),
        );
        let _ = tx.send(ExportEvent::Done(report));
        return;
    };

    if !is_port_open(7979) {
        let _ = tx.send(ExportEvent::Progress {
            current: 0,
            total: job.selected_indices.len(),
            message: "Starting DesignCraft Portable on port 7979...".to_string(),
        });
        if let Err(e) = Command::new(&gui_exe).args(["--control", "7979"]).spawn() {
            report.errors.push(format!("Failed to launch DesignCraft: {}", e));
            let _ = tx.send(ExportEvent::Done(report));
            return;
        }
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(25) {
            if is_port_open(7979) {
                break;
            }
            thread::sleep(Duration::from_millis(500));
        }
        if !is_port_open(7979) {
            report.errors.push("DesignCraft did not start listening on 127.0.0.1:7979 within 25s.".to_string());
            let _ = tx.send(ExportEvent::Done(report));
            return;
        }
    }

    let tpl_files = scan_template_files(Path::new(job.paper.templates_root.trim()));
    let total = job.selected_indices.len();
    let script_path = std::env::temp_dir().join("dc_run.script");
    let mut first_output: Option<PathBuf> = None;

    for (step, &idx) in job.selected_indices.iter().enumerate() {
        let Some(page) = job.setup.pages_config.get(idx) else {
            continue;
        };
        let _ = tx.send(ExportEvent::Progress {
            current: step + 1,
            total,
            message: format!("DesignCraft: Pg {} ({} / {})...", page.page, page.section, page.variant),
        });

        let tpl_opt = if matches!(
            job.paper.prefix.trim().to_ascii_lowercase().as_str(),
            "vrm" | "sen"
        ) {
            find_fixed_template(&page.section, &page.variant, &job.paper.template_map, &tpl_files)
        } else {
            find_smart_template(&page.section, &page.variant, &tpl_files)
        };
        let Some(tpl_path) = tpl_opt else {
            report.missing_templates.push(format!(
                "Pg {} — {} / {}",
                page.page, page.section, page.variant
            ));
            continue;
        };

        let out_dir = if let Some(sub) = get_output_subfolder(&job.paper.prefix, &page.page, &page.group) {
            base_out.join(sub)
        } else {
            base_out.clone()
        };
        let _ = fs::create_dir_all(&out_dir);

        let nn = super::format_page_number(&page.page, job.export_config.pad_page_numbers);
        let stem = format!("{}-{}-pg{}", job.paper.prefix.trim().to_ascii_lowercase(), mmdd, nn);
        let out_dc = out_dir.join(format!("{}.designcraft", stem));
        let out_idml = out_dir.join(format!("{}.idml", stem));

        let mut lines = Vec::new();
        lines.push(json!({"cmd": "file.open", "path": tpl_path.to_string_lossy()}).to_string());
        for (tag, val) in resolve_replacements(&job, page) {
            lines.push(json!({"cmd": "find.change", "find": tag, "replace": val}).to_string());
        }
        lines.push(json!({"cmd": "layout.section", "startPage": page.page}).to_string());
        lines.push(json!({"cmd": "file.save", "path": out_dc.to_string_lossy()}).to_string());
        lines.push(json!({"cmd": "file.exportIdml", "path": out_idml.to_string_lossy()}).to_string());
        lines.push(json!({"cmd": "file.close"}).to_string());

        if let Err(e) = fs::write(&script_path, lines.join("\n")) {
            report.errors.push(format!("Pg {}: script write failed ({})", page.page, e));
            continue;
        }

        match Command::new(&cli_exe)
            .args(["script", &script_path.to_string_lossy(), "--connect", "7979"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            Ok(out) if out.status.success() => {
                if first_output.is_none() {
                    first_output = Some(out_dc);
                }
                report.created_count += 1;
            }
            Ok(out) => {
                report.errors.push(format!(
                    "Pg {}: CLI error {}",
                    page.page,
                    String::from_utf8_lossy(&out.stderr).trim()
                ));
            }
            Err(e) => {
                report.errors.push(format!("Pg {}: CLI launch failed ({})", page.page, e));
            }
        }
    }

    if let Some(first) = first_output {
        let _ = Command::new(&gui_exe).arg(first).spawn();
    }

    let _ = tx.send(ExportEvent::Done(report));
}
