use crate::models::{PageConfig, Setup};
use chrono::Utc;
use rusqlite::{params, Connection, Result};

pub fn list_all_setups(conn: &Connection) -> Result<Vec<Setup>> {
    let mut stmt = conn.prepare(
        "SELECT id, date, paperCode, layoutName, pagesConfig, totalPages, createdAt, updatedAt
         FROM Setup ORDER BY date DESC, paperCode ASC",
    )?;
    let rows = stmt.query_map([], |row| {
        let pages_json: String = row.get(4)?;
        Ok(Setup {
            id: row.get(0)?,
            date: row.get(1)?,
            paper_code: row.get(2)?,
            layout_name: row.get(3)?,
            pages_config: serde_json::from_str::<Vec<PageConfig>>(&pages_json).unwrap_or_default(),
            total_pages: row.get(5)?,
            created_at: row.get(6)?,
            updated_at: row.get(7)?,
        })
    })?;
    rows.collect()
}

pub fn upsert_setup(conn: &Connection, setup: &Setup) -> Result<()> {
    let now = Utc::now().to_rfc3339();
    let created = if setup.created_at.is_empty() {
        now.clone()
    } else {
        setup.created_at.clone()
    };
    let pages_json = serde_json::to_string(&setup.pages_config).unwrap_or_else(|_| "[]".into());
    let total = setup.pages_config.len() as i32;

    conn.execute(
        "INSERT INTO Setup (id, date, paperCode, layoutName, pagesConfig, totalPages, createdAt, updatedAt)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT(date, paperCode) DO UPDATE SET
            layoutName=excluded.layoutName,
            pagesConfig=excluded.pagesConfig,
            totalPages=excluded.totalPages,
            updatedAt=excluded.updatedAt",
        params![
            setup.id,
            setup.date,
            setup.paper_code,
            setup.layout_name,
            pages_json,
            total,
            created,
            now,
        ],
    )?;
    Ok(())
}

pub fn delete_setup(conn: &Connection, id: &str) -> Result<()> {
    conn.execute("DELETE FROM Setup WHERE id = ?1", params![id])?;
    Ok(())
}
