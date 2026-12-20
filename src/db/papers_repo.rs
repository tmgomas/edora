use crate::liberty::config::LibertyPaperConfig;
use crate::models::{ExportConfig, PaperConfig, SkipDate, VolumeConfig};
use rusqlite::{params, Connection, Result};
use std::collections::HashMap;

pub fn list_papers(conn: &Connection) -> Result<Vec<PaperConfig>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, prefix, edition, initials, logoColor, logoTextColor,
                templatesRoot, outputFolder, finalPagesFolder, finalPdfFolder,
                transitionFolder, inddBackupFolder, ftpPath, adFtpPath,
                paperAiRules, customFinalPaths,
                volumeConfig, skipDates, sections, variantMap, templateMap, exportConfig,
                libertyConfig, logoPath
         FROM PaperConfig ORDER BY name ASC",
    )?;

    let rows = stmt.query_map([], |row| {
        let prefix: String = row.get(2)?;
        let vol_json: String = row.get::<_, Option<String>>(17)?.unwrap_or_default();
        let skip_json: String = row.get::<_, Option<String>>(18)?.unwrap_or_default();
        let sec_json: String = row.get::<_, Option<String>>(19)?.unwrap_or_default();
        let var_json: String = row.get::<_, Option<String>>(20)?.unwrap_or_default();
        let tpl_json: String = row.get::<_, Option<String>>(21)?.unwrap_or_default();
        let exp_json: String = row.get::<_, Option<String>>(22)?.unwrap_or_default();
        let lib_json: String = row.get::<_, Option<String>>(23)?.unwrap_or_default();
        let logo_path: String = row.get::<_, Option<String>>(24)?.unwrap_or_default();

        let liberty_config = if lib_json.trim().is_empty() || lib_json.trim() == "{}" {
            LibertyPaperConfig::default_for_prefix(&prefix)
        } else {
            serde_json::from_str::<LibertyPaperConfig>(&lib_json)
                .unwrap_or_else(|_| LibertyPaperConfig::default_for_prefix(&prefix))
        };

        let skip_dates: Vec<SkipDate> = serde_json::from_str::<Vec<SkipDate>>(&skip_json)
            .or_else(|_| {
                serde_json::from_str::<HashMap<String, String>>(&skip_json).map(|map| {
                    let mut v: Vec<SkipDate> = map
                        .into_iter()
                        .map(|(date, reason)| SkipDate { date, reason })
                        .collect();
                    v.sort_by(|a, b| a.date.cmp(&b.date));
                    v
                })
            })
            .unwrap_or_default();

        Ok(PaperConfig {
            id: row.get(0)?,
            name: row.get(1)?,
            prefix,
            edition: row.get::<_, Option<String>>(3)?.unwrap_or_default(),
            initials: row.get::<_, Option<String>>(4)?.unwrap_or_default(),
            logo_color: row
                .get::<_, Option<String>>(5)?
                .unwrap_or_else(|| "#38BDF8".to_string()),
            logo_text_color: row
                .get::<_, Option<String>>(6)?
                .unwrap_or_else(|| "#090B10".to_string()),
            logo_path,
            templates_root: row.get::<_, Option<String>>(7)?.unwrap_or_default(),
            output_folder: row.get::<_, Option<String>>(8)?.unwrap_or_default(),
            final_pages_folder: row.get(9)?,
            final_pdf_folder: row.get(10)?,
            transition_folder: row.get(11)?,
            indd_backup_folder: row.get(12)?,
            ftp_path: row.get(13)?,
            ad_ftp_path: row.get(14)?,
            paper_ai_rules: row.get(15)?,
            custom_final_paths: row.get(16)?,
            volume_config: serde_json::from_str::<VolumeConfig>(&vol_json).unwrap_or_default(),
            skip_dates,
            sections: serde_json::from_str::<Vec<String>>(&sec_json).unwrap_or_default(),
            variant_map: serde_json::from_str::<HashMap<String, Vec<String>>>(&var_json)
                .unwrap_or_default(),
            template_map: serde_json::from_str::<HashMap<String, String>>(&tpl_json)
                .unwrap_or_default(),
            export_config: serde_json::from_str::<ExportConfig>(&exp_json).unwrap_or_default(),
            liberty_config,
        })
    })?;

    rows.collect()
}

pub fn upsert_paper(conn: &Connection, p: &PaperConfig) -> Result<()> {
    conn.execute(
        "INSERT INTO PaperConfig (
            id, name, prefix, edition, initials, logoColor, logoTextColor,
            templatesRoot, outputFolder, finalPagesFolder, finalPdfFolder,
            transitionFolder, inddBackupFolder, ftpPath, adFtpPath,
            paperAiRules, customFinalPaths,
            volumeConfig, skipDates, sections, variantMap, templateMap, exportConfig,
            libertyConfig, logoPath
        ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24,?25)
        ON CONFLICT(id) DO UPDATE SET
            name=excluded.name,
            prefix=excluded.prefix,
            edition=excluded.edition,
            initials=excluded.initials,
            logoColor=excluded.logoColor,
            logoTextColor=excluded.logoTextColor,
            templatesRoot=excluded.templatesRoot,
            outputFolder=excluded.outputFolder,
            finalPagesFolder=excluded.finalPagesFolder,
            finalPdfFolder=excluded.finalPdfFolder,
            transitionFolder=excluded.transitionFolder,
            inddBackupFolder=excluded.inddBackupFolder,
            ftpPath=excluded.ftpPath,
            adFtpPath=excluded.adFtpPath,
            paperAiRules=excluded.paperAiRules,
            customFinalPaths=excluded.customFinalPaths,
            volumeConfig=excluded.volumeConfig,
            skipDates=excluded.skipDates,
            sections=excluded.sections,
            variantMap=excluded.variantMap,
            templateMap=excluded.templateMap,
            exportConfig=excluded.exportConfig,
            libertyConfig=excluded.libertyConfig,
            logoPath=excluded.logoPath",
        params![
            p.id,
            p.name,
            p.prefix,
            p.edition,
            p.initials,
            p.logo_color,
            p.logo_text_color,
            p.templates_root,
            p.output_folder,
            p.final_pages_folder,
            p.final_pdf_folder,
            p.transition_folder,
            p.indd_backup_folder,
            p.ftp_path,
            p.ad_ftp_path,
            p.paper_ai_rules,
            p.custom_final_paths,
            serde_json::to_string(&p.volume_config).unwrap_or_else(|_| "{}".into()),
            serde_json::to_string(&p.skip_dates).unwrap_or_else(|_| "[]".into()),
            serde_json::to_string(&p.sections).unwrap_or_else(|_| "[]".into()),
            serde_json::to_string(&p.variant_map).unwrap_or_else(|_| "{}".into()),
            serde_json::to_string(&p.template_map).unwrap_or_else(|_| "{}".into()),
            serde_json::to_string(&p.export_config).unwrap_or_else(|_| "{}".into()),
            serde_json::to_string(&p.liberty_config).unwrap_or_else(|_| "{}".into()),
            p.logo_path,
        ],
    )?;
    Ok(())
}

pub fn delete_paper(conn: &Connection, id: &str) -> Result<()> {
    conn.execute("DELETE FROM PaperConfig WHERE id = ?1", params![id])?;
    Ok(())
}
