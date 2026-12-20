use crate::models::{LayoutTemplate, PageConfig};
use rusqlite::{params, Connection, Result};

pub fn list_layouts_for_paper(conn: &Connection, paper_id: &str) -> Result<Vec<LayoutTemplate>> {
    let mut stmt = conn.prepare(
        "SELECT CAST(id AS TEXT), paperId, layoutName, pagesConfig
         FROM LayoutTemplate WHERE paperId = ?1 ORDER BY layoutName ASC",
    )?;
    let rows = stmt.query_map(params![paper_id], |row| {
        let pages_json: String = row.get(3)?;
        Ok(LayoutTemplate {
            id: row.get(0)?,
            paper_id: row.get(1)?,
            layout_name: row.get(2)?,
            pages_config: serde_json::from_str::<Vec<PageConfig>>(&pages_json).unwrap_or_default(),
        })
    })?;
    rows.collect()
}

pub fn upsert_layout(conn: &Connection, layout: &LayoutTemplate) -> Result<()> {
    conn.execute(
        "INSERT INTO LayoutTemplate (id, paperId, layoutName, pagesConfig)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(id) DO UPDATE SET
            paperId=excluded.paperId,
            layoutName=excluded.layoutName,
            pagesConfig=excluded.pagesConfig",
        params![
            layout.id,
            layout.paper_id,
            layout.layout_name,
            serde_json::to_string(&layout.pages_config).unwrap_or_else(|_| "[]".into()),
        ],
    )?;
    Ok(())
}

pub fn delete_layout(conn: &Connection, id: &str) -> Result<()> {
    conn.execute("DELETE FROM LayoutTemplate WHERE id = ?1", params![id])?;
    Ok(())
}
