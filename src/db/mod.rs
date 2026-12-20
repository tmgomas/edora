pub mod layouts_repo;
pub mod papers_repo;
pub mod settings_repo;
pub mod setups_repo;

use rusqlite::{Connection, Result};
use std::path::Path;

pub struct Database {
    pub conn: Connection,
}

impl Database {
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<()> {
        self.conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS PaperConfig (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                prefix TEXT NOT NULL,
                edition TEXT NOT NULL DEFAULT '',
                initials TEXT NOT NULL DEFAULT '',
                logoColor TEXT NOT NULL DEFAULT '#3BB7D9',
                logoTextColor TEXT NOT NULL DEFAULT '#0E0F13',
                templatesRoot TEXT NOT NULL DEFAULT '',
                outputFolder TEXT NOT NULL DEFAULT '',
                finalPagesFolder TEXT,
                finalPdfFolder TEXT,
                transitionFolder TEXT,
                inddBackupFolder TEXT,
                ftpPath TEXT,
                adFtpPath TEXT,
                paperAiRules TEXT,
                customFinalPaths TEXT,
                volumeConfig TEXT NOT NULL DEFAULT '{}',
                skipDates TEXT NOT NULL DEFAULT '[]',
                sections TEXT NOT NULL DEFAULT '[]',
                variantMap TEXT NOT NULL DEFAULT '{}',
                templateMap TEXT NOT NULL DEFAULT '{}',
                exportConfig TEXT NOT NULL DEFAULT '{}'
            );

            CREATE TABLE IF NOT EXISTS LayoutTemplate (
                id TEXT PRIMARY KEY,
                paperId TEXT NOT NULL,
                layoutName TEXT NOT NULL,
                pagesConfig TEXT NOT NULL DEFAULT '[]',
                FOREIGN KEY (paperId) REFERENCES PaperConfig(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS Setup (
                id TEXT PRIMARY KEY,
                date TEXT NOT NULL,
                paperCode TEXT NOT NULL,
                layoutName TEXT NOT NULL DEFAULT '',
                pagesConfig TEXT NOT NULL DEFAULT '[]',
                totalPages INTEGER NOT NULL DEFAULT 0,
                createdAt TEXT NOT NULL,
                updatedAt TEXT NOT NULL,
                UNIQUE(date, paperCode)
            );

            CREATE TABLE IF NOT EXISTS SystemSettings (
                id TEXT PRIMARY KEY,
                exportConfig TEXT NOT NULL DEFAULT '{}',
                templateMap TEXT NOT NULL DEFAULT '{}',
                availableMachines TEXT NOT NULL DEFAULT '[]'
            );
            "#,
        )?;
        // Safe migrations for existing DBs
        let _ = self
            .conn
            .execute("ALTER TABLE PaperConfig ADD COLUMN libertyConfig TEXT NOT NULL DEFAULT ''", []);
        let _ = self
            .conn
            .execute("ALTER TABLE PaperConfig ADD COLUMN logoPath TEXT NOT NULL DEFAULT ''", []);
        Ok(())
    }
}
