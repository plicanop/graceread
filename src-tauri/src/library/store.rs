use super::{
    Error, Result,
    adapters::{Format, Parsed},
    ir::*,
};
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

const MISSING: Error = Error("This document or page is unavailable. Reopen it from the desk.");
const BAD_INDEX: Error =
    Error("The saved document index could not be read. Your original PDF is unchanged.");
const BAD_NOTE: Error = Error("Select a passage or enter a note of up to 8,000 characters.");
const NEWER: Error = Error("This library needs a newer GraceRead. Update the app to open it.");

const SCHEMA: &str = include_str!("schema.sql");
const EDITION_READING_STATE: &str = include_str!("edition_reading_state.sql");
const SCHEMA_VERSION: u32 = 5;
const JOBS_BEGIN: &str = "-- BEGIN jobs schema";
const JOBS_END: &str = "-- END jobs schema";
const COMPOSITION_BEGIN: &str = "-- BEGIN composition schema";
const COMPOSITION_END: &str = "-- END composition schema";

fn section(begin: &str, end: &str) -> &'static str {
    let start = SCHEMA
        .find(begin)
        .unwrap_or_else(|| panic!("schema.sql must contain the {begin} marker"))
        + begin.len();
    let end = SCHEMA
        .find(end)
        .unwrap_or_else(|| panic!("schema.sql must contain the {end} marker"));
    &SCHEMA[start..end]
}

/// The jobs DDL is shared verbatim between fresh schema-4 installs, the
/// transactional 2→3 upgrade and the 3→4 table rebuild so the paths can never
/// drift.
fn jobs_schema() -> &'static str {
    section(JOBS_BEGIN, JOBS_END)
}

fn composition_schema() -> &'static str {
    section(COMPOSITION_BEGIN, COMPOSITION_END)
}

fn jobs_table_ddl(name: &str) -> String {
    let schema = jobs_schema();
    let start = schema
        .find("CREATE TABLE jobs")
        .expect("jobs schema must define the jobs table");
    let end = schema[start..]
        .find("STRICT;")
        .expect("jobs table must be STRICT")
        + start
        + "STRICT;".len();
    schema[start..end].replacen("CREATE TABLE jobs", &format!("CREATE TABLE {name}"), 1)
}

fn jobs_indexes() -> &'static str {
    let schema = jobs_schema();
    let start = schema
        .find("CREATE UNIQUE INDEX")
        .expect("jobs schema must define its unique indexes");
    &schema[start..]
}

/// Rebuild the schema-3 jobs table into schema 4, preserving every journal
/// row. SQLite cannot alter CHECK constraints in place, so the table is copied
/// inside the caller's migration transaction.
fn migrate_jobs_to_v4(tx: &Connection) -> Result<()> {
    let has_intention: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('jobs') WHERE name='intention')",
        [],
        |row| row.get(0),
    )?;
    if !has_intention {
        tx.execute_batch(&jobs_table_ddl("jobs_v4"))?;
        tx.execute_batch(
            "INSERT INTO jobs_v4(id,kind,document,page,state,version,provider_job_id,error_code,created_at,updated_at)
             SELECT id,kind,document,page,state,version,provider_job_id,error_code,created_at,updated_at FROM jobs;
             DROP TABLE jobs;
             ALTER TABLE jobs_v4 RENAME TO jobs;",
        )?;
        tx.execute_batch(jobs_indexes())?;
    }
    Ok(())
}

pub struct Store {
    db: Connection,
    sources: PathBuf,
}

fn document(row: &Row<'_>) -> rusqlite::Result<Document> {
    let title: String = row.get(1)?;
    Ok(Document {
        id: row.get(0)?,
        // Legacy rows can still carry raw Info-dictionary junk; sanitize on
        // read as well as on import without touching the stored source or id.
        title: super::title::sanitize(Some(&title), None),
        page_count: row.get(2)?,
        page: row.get(3)?,
        offset: row.get(4)?,
        format: row.get(5)?,
        // Only adapter-verified public identities may cross into the webview.
        origin: row
            .get::<_, Option<String>>(6)?
            .and_then(|value| super::adapters::arxiv::parse_id(&value))
            .map(|identity| identity.canonical),
        revision: row.get(7)?,
        eligibility: row
            .get::<_, Option<String>>(8)?
            .and_then(|json| serde_json::from_str(&json).ok()),
    })
}

impl Store {
    pub fn open(root: &Path) -> Result<Self> {
        let sources = root.join("sources");
        let mut directories = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            directories.mode(0o700);
        }
        directories.recursive(true).create(&sources)?;
        let mut db = Connection::open(root.join("library.sqlite3"))?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        db.pragma_update(None, "foreign_keys", true)?;
        let version =
            |db: &Connection| db.query_row("PRAGMA user_version", [], |row| row.get::<_, u32>(0));
        if version(&db)? < SCHEMA_VERSION {
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let mut current = version(&tx)?;
            if current == 0 {
                tx.execute_batch(SCHEMA)?;
                current = SCHEMA_VERSION;
            } else {
                if current > SCHEMA_VERSION {
                    return Err(NEWER);
                }
                // Forward migration 1→2 adds the per-format source columns.
                // The stored PDFs and every anchor stay byte-identical.
                if current == 1 {
                    tx.execute_batch(
                        "ALTER TABLE documents ADD COLUMN format TEXT NOT NULL DEFAULT 'pdf';
                         ALTER TABLE documents ADD COLUMN origin TEXT;
                         ALTER TABLE documents ADD COLUMN revision TEXT;
                         ALTER TABLE documents ADD COLUMN eligibility TEXT;
                         PRAGMA user_version = 2;",
                    )?;
                    current = 2;
                }
                // Forward migration 2→3 adds the durable job journal.
                if current == 2 {
                    tx.execute_batch(jobs_schema())?;
                    tx.pragma_update(None, "user_version", 3)?;
                    current = 3;
                }
                // Forward migration 3→4 extends the journal for composition
                // and adds immutable editions, evidence, assets and checkpoints.
                if current == 3 {
                    migrate_jobs_to_v4(&tx)?;
                    tx.execute_batch(composition_schema())?;
                    tx.pragma_update(None, "user_version", 4)?;
                    current = 4;
                }
                // Forward migration 4→5 adds mutable per-edition reading state
                // using the shared frozen DDL verbatim.
                if current == 4 {
                    tx.execute_batch(EDITION_READING_STATE)?;
                    tx.pragma_update(None, "user_version", 5)?;
                    current = 5;
                }
            }
            if current != SCHEMA_VERSION {
                return Err(NEWER);
            }
            tx.commit()?;
        }
        if version(&db)? != SCHEMA_VERSION {
            return Err(NEWER);
        }
        Ok(Self { db, sources })
    }

    pub(crate) fn connection(&self) -> &Connection {
        &self.db
    }

    pub(crate) fn connection_mut(&mut self) -> &mut Connection {
        &mut self.db
    }

    fn path(&self, id: &str, format: Format) -> Result<PathBuf> {
        if id.len() != 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(MISSING);
        }
        Ok(self.sources.join(format!("{id}.{}", format.extension())))
    }

    /// The stored per-document source format.
    pub fn format(&self, id: &str) -> Result<Format> {
        let name: Option<String> = self
            .db
            .query_row("SELECT format FROM documents WHERE id=?", [id], |row| {
                row.get(0)
            })
            .optional()?;
        match name.as_deref() {
            Some("epub") => Ok(Format::Epub),
            Some("markdown") => Ok(Format::Markdown),
            Some("html") => Ok(Format::Html),
            Some("pdf") => Ok(Format::Pdf),
            _ => Err(MISSING),
        }
    }

    pub fn source(&self, id: &str, page: u32) -> Result<PathBuf> {
        let available: bool = self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM documents WHERE id=? AND ? BETWEEN 1 AND page_count)",
            (id, page),
            |row| row.get(0),
        )?;
        if !available {
            return Err(MISSING);
        }
        self.path(id, self.format(id)?)
    }

    pub fn list(&self) -> Result<Vec<Document>> {
        let mut stmt = self.db.prepare(
            "SELECT id,title,page_count,page,offset,format,origin,revision,eligibility FROM documents ORDER BY opened DESC",
        )?;
        Ok(stmt
            .query_map([], document)?
            .collect::<rusqlite::Result<_>>()?)
    }

    fn find(&self, id: &str) -> Result<Option<Document>> {
        Ok(self
            .db
            .query_row(
                "SELECT id,title,page_count,page,offset,format,origin,revision,eligibility FROM documents WHERE id=?",
                [id],
                document,
            )
            .optional()?)
    }

    pub fn stage(&self, bytes: &[u8]) -> Result<NamedTempFile> {
        use std::io::Write;
        let mut temp = NamedTempFile::new_in(&self.sources)?;
        temp.write_all(bytes)?;
        temp.as_file().sync_all()?;
        Ok(temp)
    }

    pub fn insert(
        &mut self,
        id: &str,
        filename: &str,
        temp: NamedTempFile,
        format: Format,
        parsed: Parsed,
    ) -> Result<Document> {
        let target = self.path(id, format)?;
        let title = super::title::sanitize(parsed.title.as_deref(), Some(filename));
        let eligibility = serde_json::to_string(&parsed.eligibility).map_err(|_| BAD_INDEX)?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let added = tx.execute(
            "INSERT INTO documents(id,title,ir_version,page_count,opened,format,origin,revision,eligibility)
             VALUES(?,?,?,?,(SELECT coalesce(max(opened),0)+1 FROM documents),?,?,?,?)
             ON CONFLICT(id) DO NOTHING",
            params![
                id,
                title,
                IR_VERSION,
                parsed.pages.len() as u32,
                format.as_str(),
                parsed.provenance.origin,
                parsed.provenance.revision,
                eligibility
            ],
        )?;
        if added == 1 {
            let mut insert =
                tx.prepare("INSERT INTO pages(document,page,baseline,text) VALUES(?,?,?,?)")?;
            for (i, page) in parsed.pages.iter().enumerate() {
                let json = serde_json::to_string(page).map_err(|_| BAD_INDEX)?;
                insert.execute(params![id, (i + 1) as u32, json, page.text()])?;
            }
        }
        // Publish only complete, synced bytes before committing the reference.
        // An orphan after a crash is safe to reuse on an identical import.
        if target.exists() {
            let metadata = target.symlink_metadata()?;
            if !metadata.is_file()
                || metadata.len() > super::pdf::MAX_BYTES as u64
                || super::identity(&fs::read(&target)?) != id
            {
                return Err(Error(
                    "The stored source has changed. Restore the original source file before continuing.",
                ));
            }
        } else {
            temp.persist_noclobber(&target).map_err(|e| e.error)?;
            #[cfg(unix)]
            fs::File::open(&self.sources)?.sync_all()?;
        }
        tx.commit()?;
        self.find(id)?.ok_or(MISSING)
    }

    pub fn position(&self, id: &str, page: u32, offset: f64) -> Result<()> {
        if !(0.0..=1.0).contains(&offset) {
            return Err(MISSING);
        }
        if self.db.execute(
            "UPDATE documents SET page=?1,offset=?2,opened=(SELECT max(opened)+1 FROM documents)
            WHERE id=?3 AND ?1 BETWEEN 1 AND page_count",
            (page, offset, id),
        )? != 1
        {
            return Err(MISSING);
        }
        Ok(())
    }

    pub fn page(&self, id: &str, page: u32) -> Result<Page> {
        let (json, transcript): (String, Option<String>) = self
            .db
            .query_row(
                "SELECT baseline,transcription FROM pages JOIN documents ON document=id
             WHERE id=? AND pages.page=? AND ir_version=?",
                (id, page, IR_VERSION),
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .ok_or(MISSING)?;
        let mut data: Page = serde_json::from_str(&json).map_err(|_| BAD_INDEX)?;
        data.transcription = transcript;
        Ok(data)
    }

    #[allow(dead_code)]
    pub fn transcribe(&self, id: &str, page: u32, text: &str) -> Result<()> {
        if text.trim().is_empty() || text.len() > 1024 * 1024 {
            return Err(Error("No usable transcription was returned."));
        }
        if self.db.execute(
            "UPDATE pages SET transcription=? WHERE document=? AND page=? AND transcription IS NULL",
            (text, id, page),
        )? != 1 {
            return Err(MISSING);
        }
        Ok(())
    }

    pub fn search(&self, id: &str, query: &str) -> Result<Matches> {
        let query = query
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        if query.is_empty() || query.len() > 1024 {
            return Err(Error("Enter a shorter search phrase."));
        }
        let mut stmt = self
            .db
            .prepare("SELECT page,text,transcription FROM pages WHERE document=? ORDER BY page")?;
        let mut rows = stmt.query([id])?;
        let mut result = Matches::default();
        while let Some(row) = rows.next()? {
            let page = row.get(0)?;
            result.collect(page, &row.get::<_, String>(1)?, &query, true);
            if let Some(text) = row.get::<_, Option<String>>(2)? {
                result.collect(page, &text, &query, false);
            }
            if result.truncated {
                break;
            }
        }
        Ok(result)
    }

    pub fn notes(&self, id: &str) -> Result<Vec<Note>> {
        let mut stmt = self.db.prepare("SELECT id,page,start,end,quote,body FROM notes WHERE document=? ORDER BY page,start,id")?;
        let records = stmt.query_map([id], |row| {
            let start: Option<u32> = row.get(2)?;
            let end: Option<u32> = row.get(3)?;
            Ok(Note {
                id: row.get(0)?,
                anchor: Anchor {
                    page: row.get(1)?,
                    range: start.zip(end).map(|(a, b)| [a, b]),
                },
                quote: row.get(4)?,
                body: row.get(5)?,
            })
        })?;
        Ok(records.collect::<rusqlite::Result<_>>()?)
    }

    pub fn save_note(
        &self,
        id: &str,
        note_id: Option<i64>,
        anchor: Anchor,
        body: &str,
    ) -> Result<()> {
        let body = body.trim();
        if (anchor.range.is_none() && body.is_empty()) || body.chars().count() > 8000 {
            return Err(BAD_NOTE);
        }
        let quote = anchor.quote(&self.page(id, anchor.page)?).ok_or(BAD_NOTE)?;
        let start = anchor.range.map(|r| r[0]);
        let end = anchor.range.map(|r| r[1]);
        if let Some(note_id) = note_id {
            if self.db.execute(
                "UPDATE notes SET body=? WHERE document=? AND id=? AND page=? AND start IS ? AND end IS ?",
                params![body,id,note_id,anchor.page,start,end],
            )? != 1 {return Err(BAD_NOTE);}
        } else {
            self.db.execute(
                "INSERT INTO notes(document,page,start,end,quote,body) VALUES(?,?,?,?,?,?)",
                params![id, anchor.page, start, end, quote, body],
            )?;
        }
        Ok(())
    }

    pub fn delete_note(&self, id: &str, note_id: i64) -> Result<()> {
        if self
            .db
            .execute("DELETE FROM notes WHERE document=? AND id=?", (id, note_id))?
            != 1
        {
            return Err(Error(
                "Could not find this note. Reopen the document to refresh.",
            ));
        }
        Ok(())
    }
}
