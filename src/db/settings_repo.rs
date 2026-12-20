use crate::models::{ExportConfig, SystemSettings};
use rusqlite::{params, Connection, OptionalExtension, Result};
use std::collections::HashMap;

pub fn load_system_settings(conn: &Connection) -> Result<SystemSettings> {
    let res = conn
        .query_row(
            "SELECT id, exportConfig, templateMap, availableMachines
             FROM SystemSettings WHERE id = 'default'",
            [],
            |row| {
                let exp_json: String = row.get(1)?;
                let tpl_json: String = row.get(2)?;
                let mach_json: String = row.get(3)?;
                Ok(SystemSettings {
                    id: row.get(0)?,
                    export_config: serde_json::from_str::<ExportConfig>(&exp_json)
                        .unwrap_or_default(),
                    template_map: serde_json::from_str::<HashMap<String, String>>(&tpl_json)
                        .unwrap_or_default(),
                    available_machines: serde_json::from_str::<Vec<String>>(&mach_json)
                        .unwrap_or_default(),
                })
            },
        )
        .optional()?;
    Ok(res.unwrap_or_default())
}

pub fn save_system_settings(conn: &Connection, settings: &SystemSettings) -> Result<()> {
    conn.execute(
        "INSERT INTO SystemSettings (id, exportConfig, templateMap, availableMachines)
         VALUES ('default', ?1, ?2, ?3)
         ON CONFLICT(id) DO UPDATE SET
            exportConfig=excluded.exportConfig,
            templateMap=excluded.templateMap,
            availableMachines=excluded.availableMachines",
        params![
            serde_json::to_string(&settings.export_config).unwrap_or_else(|_| "{}".into()),
            serde_json::to_string(&settings.template_map).unwrap_or_else(|_| "{}".into()),
            serde_json::to_string(&settings.available_machines).unwrap_or_else(|_| "[]".into()),
        ],
    )?;
    Ok(())
}
