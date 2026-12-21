use super::{mm_dd_from_date, resolve_replacements, ExportEvent, ExportJob, ExportReport, ExportTarget};
use crate::core::template_matcher::{
    find_fixed_template, find_smart_template, get_output_subfolder, scan_template_files,
};
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn js_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\r', "\\r")
        .replace('\n', "\\n")
        .replace('\u{200B}', "\\u200B")
        .replace('\u{200C}', "\\u200C")
        .replace('\u{200D}', "\\u200D")
        .replace('\u{FEFF}', "\\uFEFF")
}

/// Converts a tag like `<Date_line_tkn_EN>` into a normalized TextFrame label (`date_line_tkn_en`).
fn tag_to_label(tag: &str) -> String {
    tag.chars()
        .filter(|&c| c != '<' && c != '>' && !c.is_whitespace())
        .collect::<String>()
        .to_ascii_lowercase()
}

/// Writes UTF-16LE with BOM so ExtendScript preserves Sinhala Unicode strings cleanly.
fn write_utf16le_bom(path: &Path, content: &str) -> Result<(), String> {
    let mut bytes = Vec::with_capacity(2 + content.len() * 2);
    bytes.push(0xFF);
    bytes.push(0xFE);
    for code_unit in content.encode_utf16() {
        bytes.extend_from_slice(&code_unit.to_le_bytes());
    }
    fs::write(path, bytes).map_err(|e| format!("Failed to write JSX file: {}", e))
}

fn find_template(job: &ExportJob, section: &str, variant: &str, files: &[PathBuf]) -> Option<PathBuf> {
    let p = job.paper.prefix.trim().to_ascii_lowercase();
    if p == "vrm" || p == "sen" {
        find_fixed_template(section, variant, &job.paper.template_map, files)
    } else {
        find_smart_template(section, variant, files)
    }
}

fn build_vbs_bridge(target: ExportTarget, jsx_path: &Path) -> String {
    let jsx_escaped = jsx_path.to_string_lossy().replace('"', "\"\"");
    if target == ExportTarget::InDesignCS6 {
        format!(
            r#"Option Explicit
Dim app, progIDs, i, ok
progIDs = Array("InDesign.Application.CS6", "InDesign.Application.8.0", "InDesign.Application.CS5", "InDesign.Application")
ok = False
For i = 0 To UBound(progIDs)
    On Error Resume Next
    Set app = GetObject(, progIDs(i))
    If Err.Number <> 0 Or app Is Nothing Then
        Err.Clear
        Set app = CreateObject(progIDs(i))
    End If
    If Err.Number = 0 And Not (app Is Nothing) Then
        ok = True
        Exit For
    End If
    Err.Clear
    On Error GoTo 0
Next
If Not ok Then
    WScript.Echo "ERROR: Could not connect to Adobe InDesign CS6 COM."
    WScript.Quit 1
End If
app.DoScript "{jsx}", 1246973031
"#,
            jsx = jsx_escaped
        )
    } else {
        format!(
            r#"Option Explicit
Dim app
Set app = CreateObject("InDesign.Application")
app.DoScript "{jsx}", 1246973031
"#,
            jsx = jsx_escaped
        )
    }
}

struct PreparedPage {
    page_label: String,
    section: String,
    variant: String,
    tpl_path: PathBuf,
    out_path: PathBuf,
    replacements: Vec<(String, String)>,
    display_pg: String,
}

fn build_batch_jsx(
    pages: &[PreparedPage],
    vol: i32,
    issue: i32,
    progress_file: &Path,
) -> String {
    let mut jsx = String::new();
    jsx.push_str("#target indesign\n");
    jsx.push_str(&format!(
        "var __pf = new File(\"{}\");\n",
        js_escape(&progress_file.to_string_lossy())
    ));
    jsx.push_str(
        r#"__pf.encoding = "UTF-8";
function __log(line) {
    try {
        __pf.open("a");
        __pf.writeln(line);
        __pf.close();
    } catch (e) {}
}
app.scriptPreferences.userInteractionLevel = UserInteractionLevels.NEVER_INTERACT;
app.findChangeTextOptions.includeMasterPages = true;
app.findChangeTextOptions.includeHiddenLayers = true;
app.findChangeTextOptions.includeLockedLayersForFind = true;
app.findChangeTextOptions.includeLockedStoriesForFind = true;
app.findChangeTextOptions.includeFootnotes = true;
app.findChangeTextOptions.wholeWord = false;
app.findChangeTextOptions.caseSensitive = false;
function __applyLabels(items, labelMap) {
    for (var i = 0; i < items.length; i++) {
        try {
            var it = items[i];
            if (!it.label) continue;
            var lbl = String(it.label).toLowerCase().replace(/\s+/g, "");
            if (labelMap.hasOwnProperty(lbl)) {
                it.contents = labelMap[lbl];
            }
        } catch (e) {}
    }
}
"#,
    );

    let total = pages.len();
    for (i, p) in pages.iter().enumerate() {
        let step = i + 1;
        jsx.push_str(&format!(
            "__log(\"STEP|{}|{}|Creating Pg {} ({} / {})...\");\n",
            step,
            total,
            js_escape(&p.page_label),
            js_escape(&p.section),
            js_escape(&p.variant)
        ));
        jsx.push_str("try {\n");
        jsx.push_str(&format!(
            "    var doc = app.open(new File(\"{}\"));\n",
            js_escape(&p.tpl_path.to_string_lossy())
        ));
        jsx.push_str("    app.findTextPreferences = NothingEnum.nothing;\n");
        jsx.push_str("    app.changeTextPreferences = NothingEnum.nothing;\n");

        for (tag, val) in &p.replacements {
            jsx.push_str(&format!(
                "    app.findTextPreferences.findWhat = \"{}\"; app.changeTextPreferences.changeTo = \"{}\"; try {{ doc.changeText(); }} catch (e) {{}}\n",
                js_escape(tag),
                js_escape(val)
            ));
        }

        jsx.push_str("    var __labelMap = {};\n");
        for (tag, val) in &p.replacements {
            let lbl = tag_to_label(tag);
            if !lbl.is_empty() {
                jsx.push_str(&format!(
                    "    __labelMap[\"{}\"] = \"{}\";\n",
                    js_escape(&lbl),
                    js_escape(val)
                ));
            }
        }
        jsx.push_str(&format!(
            "    __labelMap[\"pageno\"] = \"{pg}\";\n\
                 __labelMap[\"volumeno\"] = \"VOL. {vol}\";\n\
                 __labelMap[\"issueno\"] = \"NO. {iss}\";\n\
                 try {{ __applyLabels(doc.allPageItems, __labelMap); }} catch (e) {{}}\n\
                 try {{\n\
                     for (var ms_i = 0; ms_i < doc.masterSpreads.length; ms_i++) {{\n\
                         __applyLabels(doc.masterSpreads[ms_i].allPageItems, __labelMap);\n\
                     }}\n\
                 }} catch (e) {{}}\n",
            pg = js_escape(&p.display_pg),
            vol = vol,
            iss = issue
        ));

        jsx.push_str(&format!(
            "    doc.save(new File(\"{}\"));\n",
            js_escape(&p.out_path.to_string_lossy())
        ));
        jsx.push_str("    doc.close(SaveOptions.NO);\n");
        jsx.push_str(&format!(
            "    __log(\"OK|{}|Pg {} created\");\n",
            step,
            js_escape(&p.page_label)
        ));
        jsx.push_str(&format!(
            "}} catch (err) {{\n    try {{ if (app.documents.length > 0) app.activeDocument.close(SaveOptions.NO); }} catch (e2) {{}}\n    __log(\"ERR|Pg {}: \" + err.message);\n}}\n",
            js_escape(&p.page_label)
        ));
    }

    jsx.push_str("app.scriptPreferences.userInteractionLevel = UserInteractionLevels.INTERACT_WITH_ALL;\n");
    jsx.push_str("__log(\"DONE\");\n");
    jsx
}

pub fn run_indesign_export(job: ExportJob, tx: &Sender<ExportEvent>) {
    let mmdd = mm_dd_from_date(&job.setup.date);
    let base_out = PathBuf::from(job.paper.output_folder.trim()).join(&mmdd);
    let mut report = ExportReport {
        created_count: 0,
        output_dir: base_out.clone(),
        missing_templates: Vec::new(),
        errors: Vec::new(),
    };

    if job.paper.output_folder.trim().is_empty() {
        report
            .errors
            .push("Output folder is not configured for this paper.".to_string());
        let _ = tx.send(ExportEvent::Done(report));
        return;
    }

    let _ = tx.send(ExportEvent::Progress {
        current: 0,
        total: job.selected_indices.len(),
        message: "Scanning templates & preparing batch job...".to_string(),
    });

    let tpl_files = scan_template_files(Path::new(job.paper.templates_root.trim()));
    let mut prepared = Vec::new();

    for &idx in &job.selected_indices {
        let Some(page) = job.setup.pages_config.get(idx) else {
            continue;
        };
        let Some(tpl_path) = find_template(&job, &page.section, &page.variant, &tpl_files) else {
            report.missing_templates.push(format!(
                "Pg {} — {} / {}",
                page.page, page.section, page.variant
            ));
            continue;
        };

        let out_dir =
            if let Some(sub) = get_output_subfolder(&job.paper.prefix, &page.page, &page.group) {
                base_out.join(sub)
            } else {
                base_out.clone()
            };
        if let Err(e) = fs::create_dir_all(&out_dir) {
            report
                .errors
                .push(format!("Pg {}: cannot create folder ({})", page.page, e));
            continue;
        }

        let nn = super::format_page_number(&page.page, job.export_config.pad_page_numbers);
        let filename = format!(
            "{}-{}-pg{}.indd",
            job.paper.prefix.trim().to_ascii_lowercase(),
            mmdd,
            nn
        );
        let out_path = out_dir.join(filename);
        let replacements = resolve_replacements(&job, page);
        let display_pg = replacements
            .iter()
            .find(|(k, _)| k == "<page_no>")
            .map(|(_, v)| v.clone())
            .unwrap_or_else(|| page.page.clone());

        prepared.push(PreparedPage {
            page_label: page.page.clone(),
            section: page.section.clone(),
            variant: page.variant.clone(),
            tpl_path,
            out_path,
            replacements,
            display_pg,
        });
    }

    if prepared.is_empty() {
        let _ = tx.send(ExportEvent::Done(report));
        return;
    }

    let cscript = if job.target == ExportTarget::InDesignCS6
        && Path::new(r"C:\Windows\SysWOW64\cscript.exe").exists()
    {
        r"C:\Windows\SysWOW64\cscript.exe"
    } else {
        "cscript.exe"
    };

    let temp_dir = std::env::temp_dir();
    let jsx_path = temp_dir.join("edora_id_batch.jsx");
    let vbs_path = temp_dir.join("edora_id_batch.vbs");
    let progress_path = temp_dir.join("edora_id_progress.txt");
    let _ = fs::remove_file(&progress_path);

    let jsx = build_batch_jsx(&prepared, job.volume, job.issue, &progress_path);
    if let Err(e) = write_utf16le_bom(&jsx_path, &jsx) {
        report.errors.push(e);
        let _ = tx.send(ExportEvent::Done(report));
        return;
    }

    let vbs = build_vbs_bridge(job.target, &jsx_path);
    if let Err(e) = fs::write(&vbs_path, vbs) {
        report
            .errors
            .push(format!("Failed to write VBS bridge ({})", e));
        let _ = tx.send(ExportEvent::Done(report));
        return;
    }

    let _ = tx.send(ExportEvent::Progress {
        current: 0,
        total: prepared.len(),
        message: "Connecting to Adobe InDesign in background...".to_string(),
    });

    // Launch cscript COMPLETELY SILENTLY (CREATE_NO_WINDOW) as a single batch!
    let mut child = match Command::new(cscript)
        .arg("//nologo")
        .arg(&vbs_path)
        .creation_flags(CREATE_NO_WINDOW)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            report
                .errors
                .push(format!("Failed to launch background InDesign bridge: {}", e));
            let _ = tx.send(ExportEvent::Done(report));
            return;
        }
    };

    let mut lines_read = 0usize;
    let total_pages = prepared.len();

    loop {
        if let Ok(content) = fs::read_to_string(&progress_path) {
            let lines: Vec<&str> = content.lines().collect();
            while lines_read < lines.len() {
                let line = lines[lines_read].trim();
                lines_read += 1;
                if let Some(rest) = line.strip_prefix("STEP|") {
                    let parts: Vec<&str> = rest.splitn(3, '|').collect();
                    if parts.len() == 3 {
                        let cur = parts[0].parse::<usize>().unwrap_or(0);
                        let tot = parts[1].parse::<usize>().unwrap_or(total_pages);
                        let _ = tx.send(ExportEvent::Progress {
                            current: cur,
                            total: tot,
                            message: parts[2].to_string(),
                        });
                    }
                } else if line.starts_with("OK|") {
                    report.created_count += 1;
                } else if let Some(err_msg) = line.strip_prefix("ERR|") {
                    report.errors.push(err_msg.to_string());
                }
            }
        }

        match child.try_wait() {
            Ok(Some(_status)) => break,
            Ok(None) => thread::sleep(Duration::from_millis(120)),
            Err(_) => break,
        }
    }

    // Drain any final lines written right before process exit
    if let Ok(content) = fs::read_to_string(&progress_path) {
        let lines: Vec<&str> = content.lines().collect();
        while lines_read < lines.len() {
            let line = lines[lines_read].trim();
            lines_read += 1;
            if line.starts_with("OK|") {
                report.created_count += 1;
            } else if let Some(err_msg) = line.strip_prefix("ERR|") {
                report.errors.push(err_msg.to_string());
            }
        }
    }

    if let Ok(out) = child.wait_with_output() {
        if !out.status.success() {
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            if !stdout.is_empty() || !stderr.is_empty() {
                report
                    .errors
                    .push(format!("InDesign COM error: {} {}", stdout, stderr));
            }
        }
    }

    let _ = tx.send(ExportEvent::Done(report));
}
