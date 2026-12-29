use super::job_store::SqliteJobStore;
use super::*;
use crate::jobs::{
    DocumentCatalog, JobErrorCode, JobState, JobStore, JobTransition, NewJob, PageRenderer, Scope,
    Triage,
};
use rusqlite::{Connection, params};
use std::{fmt::Write, fs};

use super::ir::Word;

#[path = "../../../tests/evaluation/probe.rs"]
mod evaluation;

// A real, self-contained two-page PDF. Page two contains only an inline image.
fn pdf() -> Vec<u8> {
    pdf_with_info("<< /Title (Signals & Noise) >>")
}

fn pdf_with_info(info: &str) -> Vec<u8> {
    let mut pdf = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    let stream = |s: &str| format!("<< /Length {} >>\nstream\n{}\nendstream", s.len(), s);
    for object in [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] /MediaBox [0 0 400 500] >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /Resources << /Font << /F 5 0 R >> >> /Contents 6 0 R >>"
            .to_string(),
        "<< /Type /Page /Parent 2 0 R /Resources << >> /Contents 7 0 R >>".to_string(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
        stream("BT /F 15 Tf 25 450 Td (How a signal travels & returns.) Tj ET"),
        stream(
            "q 200 0 0 200 60 60 cm BI /W 2 /H 2 /BPC 8 /CS /DeviceGray /F /ASCIIHexDecode ID 00ffff00> EI Q",
        ),
        info.to_string(),
    ] {
        offsets.push(pdf.len());
        writeln!(pdf, "{} 0 obj\n{object}\nendobj", offsets.len()).unwrap();
    }
    let start = pdf.len();
    pdf.push_str("xref\n0 9\n0000000000 65535 f \n");
    for n in offsets {
        writeln!(pdf, "{n:010} 00000 n ").unwrap();
    }
    writeln!(
        pdf,
        "trailer\n<< /Size 9 /Root 1 0 R /Info 8 0 R >>\nstartxref\n{start}\n%%EOF"
    )
    .unwrap();
    pdf.into_bytes()
}

#[test]
fn import_sanitizes_pdf_info_junk_and_falls_back_to_humanized_filename() {
    tauri::async_runtime::block_on(async {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().to_owned();
        let eps = import(
            path.clone(),
            "Period_vs_V_mu.eps".into(),
            pdf_with_info("<< /Title (Period_vs_V_mu.eps) >>"),
            None,
        )
        .await
        .unwrap();
        assert_eq!(eps.title, "Period vs V mu");
        assert_eq!(
            eps.id,
            identity(&pdf_with_info("<< /Title (Period_vs_V_mu.eps) >>"))
        );

        let untitled = import(
            path.clone(),
            "untitled.pdf".into(),
            pdf_with_info("<< /Title (untitled) >>"),
            None,
        )
        .await
        .unwrap();
        assert_eq!(untitled.title, "Untitled document");

        let named = import(
            path.clone(),
            "Deep_Learning_Notes.pdf".into(),
            pdf_with_info("<< /Title (Document) >>"),
            None,
        )
        .await
        .unwrap();
        assert_eq!(named.title, "Deep Learning Notes");

        let valid = import(
            path.clone(),
            "paper.pdf".into(),
            pdf_with_info("<< /Title (Signals & Noise) >>"),
            None,
        )
        .await
        .unwrap();
        assert_eq!(valid.title, "Signals & Noise");
    });
}

#[test]
fn plate_thumbnail_renders_page_one_pdf_and_returns_none_cleanly_otherwise() {
    tauri::async_runtime::block_on(async {
        clear_thumbnail_cache();
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().to_owned();
        let doc = import(path.clone(), "signals.pdf".into(), pdf(), None)
            .await
            .unwrap();
        let thumbnail = plate_thumbnail_at(path.clone(), doc.id.clone())
            .await
            .expect("a valid PDF should produce a Page-1 specimen");
        assert!(thumbnail.data_url.starts_with("data:image/png;base64,"));
        assert!(thumbnail.width > 0 && thumbnail.width <= 420);
        assert!(thumbnail.height > 0);
        // Cached second lookup returns the same specimen without re-rendering.
        assert_eq!(
            plate_thumbnail_at(path.clone(), doc.id.clone()).await,
            Some(thumbnail)
        );

        let markdown = import(
            path.clone(),
            "notes.md".into(),
            b"# Study\nSignal, phase! Next.".to_vec(),
            None,
        )
        .await
        .unwrap();
        assert!(
            plate_thumbnail_at(path.clone(), markdown.id)
                .await
                .is_none()
        );
        assert!(
            plate_thumbnail_at(path.clone(), "0".repeat(64))
                .await
                .is_none()
        );

        let broken_root = tempfile::tempdir().unwrap();
        let broken_path = broken_root.path().to_owned();
        let broken = import(broken_path.clone(), "signals.pdf".into(), pdf(), None)
            .await
            .unwrap();
        let source = Store::open(&broken_path)
            .unwrap()
            .source(&broken.id, 1)
            .unwrap();
        fs::write(&source, b"%PDF-1.4\ntruncated").unwrap();
        assert!(plate_thumbnail_at(broken_path, broken.id).await.is_none());

        // No library database exists yet: read-only lookup creates nothing.
        let empty = tempfile::tempdir().unwrap();
        assert!(
            plate_thumbnail_at(empty.path().to_owned(), "0".repeat(64))
                .await
                .is_none()
        );
        assert!(!empty.path().join("library.sqlite3").exists());
    });
}

#[test]
fn text_formats_keep_their_index_but_report_no_page_rendering() {
    tauri::async_runtime::block_on(async {
        let temp = tempfile::tempdir().unwrap();
        let bytes = fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../tests/fixtures/t04/epub/technical-sample.epub"),
        )
        .unwrap();
        assert_eq!(
            identity(&bytes),
            "3e6e3e0936e3bd222e480476503deffd9039e95d628d00f1bb8f72017729190c"
        );
        let doc = import(temp.path().into(), "notes.epub".into(), bytes, None)
            .await
            .unwrap();
        assert_eq!(doc.page_count, 2);
        assert_eq!(doc.format, "epub");
        let db = Store::open(temp.path()).unwrap();
        // The word index, search and notes work exactly like a PDF's.
        let hits = db.search(&doc.id, "conditioning number").unwrap();
        assert_eq!((hits.hits.len(), hits.hits[0].anchor.page), (1, 2));
        assert_eq!(db.page(&doc.id, 2).unwrap().words.len(), 118);
        // Only the bitmap renderer is honestly absent.
        assert!(renderable(db.format(&doc.id).unwrap()).is_err());
        assert!(renderable(Format::Pdf).is_ok());
        // The stored source is the untouched original container.
        assert_eq!(
            fs::read(db.source(&doc.id, 1).unwrap()).unwrap(),
            fs::read(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../tests/fixtures/t04/epub/technical-sample.epub")
            )
            .unwrap()
        );
    });
}

#[test]
fn source_search_annotations_and_position_survive_restart_and_duplicate_import() {
    tauri::async_runtime::block_on(async {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().to_owned();
        let doc = import(path.clone(), "signals.pdf".into(), pdf(), None)
            .await
            .unwrap();
        assert_eq!(doc.id, identity(&pdf()));
        assert_eq!(doc.title, "Signals & Noise");
        assert_eq!(doc.page_count, 2);
        let id = &doc.id;
        let db = Store::open(&path).unwrap();
        let source = db.source(id, 2).unwrap();
        assert_eq!(fs::read(&source).unwrap(), pdf());
        assert!(pdf::render(&source, 2).await.unwrap().len() > 100);
        let page = db.page(id, 1).unwrap();
        assert!(!page.sparse);
        assert_eq!(page.text(), "How a signal travels & returns.");
        assert!(
            page.words
                .iter()
                .all(|word| word.rect.iter().all(|v| (0.0..=1.).contains(v)))
        );
        let search = db.search(id, " SiGNAL   TRAVELs ").unwrap();
        assert_eq!(search.hits.len(), 1);
        let selected = search.hits[0].anchor;
        assert_eq!(selected.range, Some([2, 4]));
        db.save_note(id, None, selected, "First pass").unwrap();
        db.position(id, 2, 0.75).unwrap();
        let scan = db.page(id, 2).unwrap();
        assert!(scan.words.is_empty() && scan.sparse && scan.transcription.is_none());
        assert!(db.search(id, "checkerboard").unwrap().hits.is_empty());
        drop(db);
        let copy = import(path.clone(), "renamed.pdf".into(), pdf(), None)
            .await
            .unwrap();
        assert_eq!((copy.page, copy.offset), (2, 0.75));
        let db = Store::open(&path).unwrap();
        assert_eq!(db.list().unwrap().len(), 1);
        let note = db.notes(id).unwrap().pop().unwrap();
        assert_eq!(note.quote, "signal travels");
        assert_eq!(note.body, "First pass");
        assert_eq!(
            note.anchor.quote(&db.page(id, 1).unwrap()).unwrap(),
            note.quote
        );
        db.save_note(id, Some(note.id), selected, "Updated")
            .unwrap();
        assert_eq!(db.notes(id).unwrap()[0].body, "Updated");
        db.delete_note(id, note.id).unwrap();
        assert!(db.notes(id).unwrap().is_empty());
        db.transcribe(id, 2, "A small checkerboard.").unwrap();
        assert!(db.transcribe(id, 2, "replacement").is_err());
        assert_eq!(
            db.search(id, "checkerboard").unwrap().hits[0].anchor.range,
            None
        );
        assert!(db.page(id, 2).unwrap().words.is_empty());
        assert_eq!(fs::read(source).unwrap(), pdf());
    });
}

#[test]
fn rejects_corrupt_input_and_out_of_bounds_writes_without_losing_data() {
    tauri::async_runtime::block_on(async {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().to_owned();
        let doc = import(path.clone(), "book.pdf".into(), pdf(), None)
            .await
            .unwrap();
        let db = Store::open(&path).unwrap();
        let id = &doc.id;
        db.save_note(
            id,
            None,
            Anchor {
                page: 2,
                range: None,
            },
            "Image note",
        )
        .unwrap();
        for invalid in [b"not a PDF".as_slice(), b"%PDF-1.4\ntruncated"] {
            assert!(
                import(path.clone(), "broken.pdf".into(), invalid.to_vec(), None)
                    .await
                    .is_err()
            );
        }
        assert!(db.source("../other", 1).is_err());
        assert!(db.source(id, 0).is_err());
        assert!(db.position(id, 3, 0.).is_err());
        assert!(db.position(id, 1, f64::NAN).is_err());
        assert!(
            db.save_note(
                id,
                None,
                Anchor {
                    page: 1,
                    range: Some([1, 500])
                },
                "Bad"
            )
            .is_err()
        );
        assert!(
            db.save_note(
                id,
                None,
                Anchor {
                    page: 2,
                    range: None
                },
                " "
            )
            .is_err()
        );
        assert!(db.delete_note("wrong", 1).is_err());
        assert_eq!(db.notes(id).unwrap()[0].body, "Image note");
        assert_eq!(db.list().unwrap().len(), 1);
        assert_eq!(fs::read_dir(path.join("sources")).unwrap().count(), 1);
    });
}

#[test]
fn versioned_store_refuses_downgrade() {
    let temp = tempfile::tempdir().unwrap();
    Store::open(temp.path()).unwrap();
    let db = Connection::open(temp.path().join("library.sqlite3")).unwrap();
    let version = || {
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
            .unwrap()
    };
    assert_eq!(version(), 5);
    db.pragma_update(None, "user_version", 6).unwrap();
    assert!(Store::open(temp.path()).is_err());
    assert_eq!(version(), 6);
}

#[test]
fn schema_1_library_migrates_forward_without_losing_sources_or_anchors() {
    let temp = tempfile::tempdir().unwrap();
    let old_schema = "CREATE TABLE documents (
            id TEXT PRIMARY KEY CHECK(length(id) = 64),
            title TEXT NOT NULL,
            ir_version INTEGER NOT NULL,
            page_count INTEGER NOT NULL CHECK(page_count > 0),
            page INTEGER NOT NULL DEFAULT 1 CHECK(page BETWEEN 1 AND page_count),
            offset REAL NOT NULL DEFAULT 0 CHECK(offset BETWEEN 0 AND 1),
            opened INTEGER NOT NULL
        ) STRICT;
        CREATE TABLE pages (
            document TEXT NOT NULL REFERENCES documents(id),
            page INTEGER NOT NULL CHECK(page > 0),
            baseline TEXT NOT NULL,
            text TEXT NOT NULL,
            transcription TEXT,
            PRIMARY KEY (document, page)
        ) STRICT;
        CREATE TABLE notes (
            id INTEGER PRIMARY KEY,
            document TEXT NOT NULL,
            page INTEGER NOT NULL,
            start INTEGER,
            end INTEGER,
            quote TEXT NOT NULL,
            body TEXT NOT NULL,
            FOREIGN KEY (document, page) REFERENCES pages(document, page)
        ) STRICT;
        CREATE INDEX notes_by_page ON notes(document, page, start);
        PRAGMA user_version = 1;";
    let bytes = pdf();
    let id = identity(&bytes);
    let sources = temp.path().join("sources");
    fs::create_dir(&sources).unwrap();
    fs::write(sources.join(format!("{id}.pdf")), &bytes).unwrap();
    {
        let db = Connection::open(temp.path().join("library.sqlite3")).unwrap();
        db.execute_batch(old_schema).unwrap();
        db.execute(
            "INSERT INTO documents(id,title,ir_version,page_count,page,offset,opened)
             VALUES(?,?,?,?,?,0.5,1)",
            params![id, "Old library", 1, 2, 2],
        )
        .unwrap();
        db.execute(
            "INSERT INTO pages(document,page,baseline,text) VALUES(?,1,?,?)",
            params![
                id,
                serde_json::to_string(&Page {
                    words: vec![Word {
                        text: "signal".into(),
                        rect: [0.1, 0.1, 0.2, 0.2],
                    }],
                    sparse: false,
                    transcription: None,
                })
                .unwrap(),
                "signal"
            ],
        )
        .unwrap();
        db.execute(
            "INSERT INTO notes(document,page,start,end,quote,body) VALUES(?,1,0,1,'signal','kept')",
            [id.clone()],
        )
        .unwrap();
    }
    // Opening the v1 library migrates it in place through schemas 2 and 3 to schema 5.
    let db = Store::open(temp.path()).unwrap();
    drop(db);
    let raw = Connection::open(temp.path().join("library.sqlite3")).unwrap();
    assert_eq!(
        raw.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        5
    );
    assert_state_schema(&raw);
    let jobs_table: String = raw
        .query_row(
            "SELECT name FROM sqlite_master WHERE type='table' AND name='jobs'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(jobs_table, "jobs");
    let db = Store::open(temp.path()).unwrap();
    let doc = db.list().unwrap().remove(0);
    assert_eq!(
        (
            doc.title.as_str(),
            doc.page,
            doc.offset,
            doc.format.as_str()
        ),
        ("Old library", 2, 0.5, "pdf")
    );
    assert_eq!(fs::read(db.source(&id, 1).unwrap()).unwrap(), bytes);
    let note = db.notes(&id).unwrap().remove(0);
    assert_eq!(
        (note.quote.as_str(), note.body.as_str()),
        ("signal", "kept")
    );
    assert_eq!(db.search(&id, "signal").unwrap().hits.len(), 1);
}

#[test]
fn schema_2_library_migrates_to_5_with_strict_jobs_table() {
    let schema_2 = "CREATE TABLE documents (
            id TEXT PRIMARY KEY CHECK(length(id) = 64),
            title TEXT NOT NULL,
            ir_version INTEGER NOT NULL,
            page_count INTEGER NOT NULL CHECK(page_count > 0),
            page INTEGER NOT NULL DEFAULT 1 CHECK(page BETWEEN 1 AND page_count),
            offset REAL NOT NULL DEFAULT 0 CHECK(offset BETWEEN 0 AND 1),
            opened INTEGER NOT NULL,
            format TEXT NOT NULL DEFAULT 'pdf' CHECK(format IN ('pdf','epub','markdown','html')),
            origin TEXT,
            revision TEXT,
            eligibility TEXT
        ) STRICT;
        CREATE TABLE pages (
            document TEXT NOT NULL REFERENCES documents(id),
            page INTEGER NOT NULL CHECK(page > 0),
            baseline TEXT NOT NULL,
            text TEXT NOT NULL,
            transcription TEXT,
            PRIMARY KEY (document, page)
        ) STRICT;
        CREATE TABLE notes (
            id INTEGER PRIMARY KEY,
            document TEXT NOT NULL,
            page INTEGER NOT NULL,
            start INTEGER,
            end INTEGER,
            quote TEXT NOT NULL,
            body TEXT NOT NULL,
            FOREIGN KEY (document, page) REFERENCES pages(document, page)
        ) STRICT;
        CREATE INDEX notes_by_page ON notes(document, page, start);
        PRAGMA user_version = 2;";
    let temp = tempfile::tempdir().unwrap();
    let bytes = pdf();
    let id = identity(&bytes);
    let sources = temp.path().join("sources");
    fs::create_dir(&sources).unwrap();
    fs::write(sources.join(format!("{id}.pdf")), &bytes).unwrap();
    {
        let db = Connection::open(temp.path().join("library.sqlite3")).unwrap();
        db.execute_batch(schema_2).unwrap();
        db.execute(
            "INSERT INTO documents(id,title,ir_version,page_count,page,offset,opened,format,origin,revision,eligibility)
             VALUES(?,?,?,?,?,0.25,1,'pdf',NULL,NULL,NULL)",
            params![id, "Schema two library", 1, 2, 2],
        )
        .unwrap();
        db.execute(
            "INSERT INTO pages(document,page,baseline,text) VALUES(?,1,?,?)",
            params![
                id,
                serde_json::to_string(&Page {
                    words: vec![Word {
                        text: "signal".into(),
                        rect: [0.1, 0.1, 0.2, 0.2],
                    }],
                    sparse: false,
                    transcription: None,
                })
                .unwrap(),
                "signal"
            ],
        )
        .unwrap();
        db.execute(
            "INSERT INTO notes(document,page,start,end,quote,body) VALUES(?,1,0,1,'signal','kept')",
            [id.clone()],
        )
        .unwrap();
    }
    let db = Store::open(temp.path()).unwrap();
    drop(db);
    let raw = Connection::open(temp.path().join("library.sqlite3")).unwrap();
    assert_eq!(
        raw.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        5
    );
    assert_state_schema(&raw);
    let jobs_sql: String = raw
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type='table' AND name='jobs'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(jobs_sql.to_ascii_uppercase().contains("STRICT"));
    let db = Store::open(temp.path()).unwrap();
    let doc = db.list().unwrap().remove(0);
    assert_eq!(
        (doc.title.as_str(), doc.page, doc.offset),
        ("Schema two library", 2, 0.25)
    );
    assert_eq!(fs::read(db.source(&id, 1).unwrap()).unwrap(), bytes);
    let note = db.notes(&id).unwrap().remove(0);
    assert_eq!(
        (note.quote.as_str(), note.body.as_str()),
        ("signal", "kept")
    );
    assert_eq!(db.search(&id, "signal").unwrap().hits.len(), 1);
}

#[test]
fn search_preserves_word_offsets_across_unicode_case_changes_and_caps_results() {
    let mut results = Matches::default();
    results.collect(1, "İstanbul Αθήνα data data", "data", true);
    assert_eq!(results.hits[0].anchor.range, Some([2, 3]));
    assert_eq!(results.hits[1].anchor.range, Some([3, 4]));
    results.collect(2, &"x ".repeat(300), "x", true);
    assert_eq!(results.hits.len(), 250);
    assert!(results.truncated);
}

#[test]
fn page_numbers_do_not_restart_at_a_parser_batch_boundary() {
    tauri::async_runtime::block_on(async {
        let temp = tempfile::tempdir().unwrap();
        let part = temp.path().join("part.pdf");
        let whole = temp.path().join("whole.pdf");
        fs::write(&part, pdf()).unwrap();
        let status = std::process::Command::new("/usr/bin/pdfunite")
            .args([&part; 17])
            .arg(&whole)
            .status()
            .unwrap();
        assert!(status.success());
        let doc = import(
            temp.path().into(),
            "whole.pdf".into(),
            fs::read(whole).unwrap(),
            None,
        )
        .await
        .unwrap();
        assert_eq!(doc.page_count, 34);
        let db = Store::open(temp.path()).unwrap();
        let matches = db.search(&doc.id, "travels").unwrap();
        assert_eq!(matches.hits.len(), 17);
        let last = matches.hits[16].anchor;
        assert_eq!(last.page, 33);
        assert_eq!(
            last.quote(&db.page(&doc.id, 33).unwrap()).unwrap(),
            "travels"
        );
        assert!(db.page(&doc.id, 34).unwrap().sparse);
    });
}

#[test]
fn conflicting_source_rolls_back_the_entire_import() {
    tauri::async_runtime::block_on(async {
        let temp = tempfile::tempdir().unwrap();
        let db = Store::open(temp.path()).unwrap();
        let target = temp
            .path()
            .join("sources")
            .join(format!("{}.pdf", identity(&pdf())));
        fs::write(&target, b"unexpected data").unwrap();
        assert!(
            import(temp.path().into(), "book.pdf".into(), pdf(), None)
                .await
                .is_err()
        );
        assert_eq!(fs::read(&target).unwrap(), b"unexpected data");
        assert!(db.list().unwrap().is_empty());
        // Simulate a process that published the original bytes but did not commit.
        fs::write(&target, pdf()).unwrap();
        import(temp.path().into(), "book.pdf".into(), pdf(), None)
            .await
            .unwrap();
        assert_eq!(db.list().unwrap().len(), 1);
    });
}

#[test]
fn headquarters_metadata_round_trips_without_local_origins() {
    tauri::async_runtime::block_on(async {
        let temp = tempfile::tempdir().unwrap();
        let doc = import(
            temp.path().into(),
            "paper.pdf".into(),
            pdf(),
            Some("2605.27365v2".into()),
        )
        .await
        .unwrap();
        assert_eq!(
            doc.origin.as_deref(),
            Some("https://arxiv.org/abs/2605.27365")
        );
        assert_eq!(doc.revision.as_deref(), Some("v2"));
        let db = Store::open(temp.path()).unwrap();
        let wire = serde_json::to_value(&doc).unwrap();
        assert!(wire["eligibility"]["observations"].is_array());
        assert_eq!(serde_json::to_value(&db.list().unwrap()[0]).unwrap(), wire);
        Connection::open(temp.path().join("library.sqlite3"))
            .unwrap()
            .execute(
                "UPDATE documents SET origin='file:///home/example/private.pdf', eligibility=NULL",
                [],
            )
            .unwrap();
        let restored = db.list().unwrap().pop().unwrap();
        assert!(restored.origin.is_none() && restored.eligibility.is_none());
    });
}

#[test]
fn headquarters_detects_html_without_decoding_a_split_unicode_character() {
    let html = format!("\u{feff}<!DOCTYPE html><html>{}", "λπ€".repeat(512));
    for name in ["essay.htm", "essay.HTML"] {
        assert_eq!(adapters::detect(name, html.as_bytes()), Some(Format::Html));
    }
}

#[test]
fn headquarters_linear_sources_restore_exact_ranges_without_bitmaps() {
    tauri::async_runtime::block_on(async {
        for (name, bytes, format) in [
            (
                "study.epub",
                include_bytes!("../../../tests/fixtures/t04/epub/technical-sample.epub").to_vec(),
                Format::Epub,
            ),
            (
                "paper.md",
                b"# Study\nSignal, phase! Next.".to_vec(),
                Format::Markdown,
            ),
            (
                "paper.markdown",
                b"Signal, phase! Next.".to_vec(),
                Format::Markdown,
            ),
            (
                "page.html",
                b"<html><body><p>Signal, phase! Next.</p></body></html>".to_vec(),
                Format::Html,
            ),
            (
                "page.htm",
                b"<!doctype html><p>Signal, phase! Next.</p>".to_vec(),
                Format::Html,
            ),
        ] {
            let temp = tempfile::tempdir().unwrap();
            let doc = import(temp.path().into(), name.into(), bytes, None)
                .await
                .unwrap();
            assert_eq!(doc.format, format.as_str());
            let db = Store::open(temp.path()).unwrap();
            assert!(renderable(db.format(&doc.id).unwrap()).is_err());
            let page = db.page(&doc.id, 1).unwrap();
            assert!(page.words.iter().all(|w| w.rect == adapters::UNLOCATED));
            let start = page
                .words
                .iter()
                .position(|w| w.text.ends_with([',', '.']))
                .unwrap();
            let expected = format!("{} {}", page.words[start].text, page.words[start + 1].text);
            let hit = db.search(&doc.id, &expected).unwrap().hits[0].anchor;
            assert_eq!(hit.range, Some([start as u32, start as u32 + 2]));
            db.save_note(&doc.id, None, hit, "exact").unwrap();
            db.position(&doc.id, 1, 0.625).unwrap();
            drop(db);
            let reopened = Store::open(temp.path()).unwrap();
            assert_eq!(reopened.list().unwrap()[0].offset, 0.625);
            let note = reopened.notes(&doc.id).unwrap().pop().unwrap();
            assert_eq!(note.anchor.range, hit.range);
            assert_eq!(note.quote, expected);
            assert!(doc.eligibility.is_some());
        }
    });
}

#[test]
fn only_sparse_untranscribed_pdf_pages_can_request_extraction() {
    let mut page = Page {
        words: vec![],
        sparse: true,
        transcription: None,
    };
    for format in [Format::Epub, Format::Markdown, Format::Html] {
        assert!(require_scan(format, &page).is_err());
    }
    assert!(require_scan(Format::Pdf, &page).is_ok());
    page.sparse = false;
    assert!(require_scan(Format::Pdf, &page).is_err());
    page.sparse = true;
    page.transcription = Some("Existing".into());
    assert!(require_scan(Format::Pdf, &page).is_err());
}

fn job_store(root: &std::path::Path) -> SqliteJobStore {
    SqliteJobStore::open(root).unwrap()
}

fn assert_error<T>(result: std::result::Result<T, crate::jobs::JobError>, code: JobErrorCode) {
    match result {
        Err(error) => assert_eq!(error.code, code, "unexpected error: {error:?}"),
        Ok(_) => panic!("expected {code:?}"),
    }
}

fn insert_synthetic_document(path: &std::path::Path, id: &str, pages: &[&str]) {
    let db = Connection::open(path.join("library.sqlite3")).unwrap();
    db.execute(
        "INSERT INTO documents(id,title,ir_version,page_count,page,offset,opened,format,origin,revision,eligibility)
         VALUES(?,?,?,?,1,0,1,'pdf',NULL,NULL,NULL)",
        params![id, "Synthetic", 1, pages.len() as u32],
    )
    .unwrap();
    for (index, text) in pages.iter().enumerate() {
        let page = Page {
            words: adapters::linear_words(text),
            sparse: false,
            transcription: None,
        };
        db.execute(
            "INSERT INTO pages(document,page,baseline,text) VALUES(?,?,?,?)",
            params![
                id,
                (index + 1) as u32,
                serde_json::to_string(&page).unwrap(),
                text
            ],
        )
        .unwrap();
    }
}

#[test]
fn fresh_schema_5_creates_strict_jobs_table_with_constraints() {
    let temp = tempfile::tempdir().unwrap();
    drop(Store::open(temp.path()).unwrap());
    let raw = Connection::open(temp.path().join("library.sqlite3")).unwrap();
    assert_eq!(
        raw.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        5
    );
    assert_state_schema(&raw);
    let jobs_sql: String = raw
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type='table' AND name='jobs'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let upper = jobs_sql.to_ascii_uppercase();
    assert!(upper.contains("STRICT"));
    assert!(upper.contains("CHECK"));
    for forbidden in ["GRANT", "SECRET", "IMAGE", "PROMPT", "RESPONSE"] {
        assert!(
            !upper.contains(forbidden),
            "journal must not store {forbidden}"
        );
    }
    let index_sql: String = raw
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type='index' AND name='jobs_one_active_ocr'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(index_sql.to_ascii_uppercase().contains("WHERE"));
    let insert = |id: &str, kind: &str, document: Option<&str>, page: Option<i64>, state: &str| {
        raw.execute(
            "INSERT INTO jobs(id,kind,document,page,state,version,created_at,updated_at)
             VALUES(?,?,?,?,?,1,1,1)",
            params![id, kind, document, page, state],
        )
    };
    assert!(insert("test-ok", "test", None, None, "queued").is_ok());
    assert!(insert("test-doc", "test", Some("doc"), Some(1), "queued").is_err());
    assert!(insert("ocr-missing", "ocr", None, None, "queued").is_err());
    assert!(insert("bad-kind", "compose", None, None, "queued").is_err());
    assert!(insert("bad-state", "test", None, None, "running").is_err());
    assert!(
        raw.execute(
            "INSERT INTO jobs(id,kind,document,page,state,version,created_at,updated_at)
             VALUES('zero-version','test',NULL,NULL,'queued',0,1,1)",
            [],
        )
        .is_err()
    );
    assert!(
        raw.execute(
            "INSERT INTO jobs(id,kind,document,page,state,version,error_code,created_at,updated_at)
             VALUES('bad-error','test',NULL,NULL,'queued',1,'secret',1,1)",
            [],
        )
        .is_err()
    );
}

#[test]
fn interrupted_migration_rolls_back_without_losing_existing_data() {
    let temp = tempfile::tempdir().unwrap();
    let bytes = pdf();
    let id = identity(&bytes);
    let sources = temp.path().join("sources");
    fs::create_dir(&sources).unwrap();
    fs::write(sources.join(format!("{id}.pdf")), &bytes).unwrap();
    let old_schema = "CREATE TABLE documents (
            id TEXT PRIMARY KEY CHECK(length(id) = 64),
            title TEXT NOT NULL,
            ir_version INTEGER NOT NULL,
            page_count INTEGER NOT NULL CHECK(page_count > 0),
            page INTEGER NOT NULL DEFAULT 1 CHECK(page BETWEEN 1 AND page_count),
            offset REAL NOT NULL DEFAULT 0 CHECK(offset BETWEEN 0 AND 1),
            opened INTEGER NOT NULL
        ) STRICT;
        CREATE TABLE pages (
            document TEXT NOT NULL REFERENCES documents(id),
            page INTEGER NOT NULL CHECK(page > 0),
            baseline TEXT NOT NULL,
            text TEXT NOT NULL,
            transcription TEXT,
            PRIMARY KEY (document, page)
        ) STRICT;
        CREATE TABLE notes (
            id INTEGER PRIMARY KEY,
            document TEXT NOT NULL,
            page INTEGER NOT NULL,
            start INTEGER,
            end INTEGER,
            quote TEXT NOT NULL,
            body TEXT NOT NULL,
            FOREIGN KEY (document, page) REFERENCES pages(document, page)
        ) STRICT;
        CREATE INDEX notes_by_page ON notes(document, page, start);
        PRAGMA user_version = 1;";
    {
        let db = Connection::open(temp.path().join("library.sqlite3")).unwrap();
        db.execute_batch(old_schema).unwrap();
        db.execute(
            "INSERT INTO documents(id,title,ir_version,page_count,page,offset,opened)
             VALUES(?,?,?,?,?,0.5,1)",
            params![id, "Rollback library", 1, 2, 2],
        )
        .unwrap();
        db.execute(
            "INSERT INTO pages(document,page,baseline,text) VALUES(?,1,?,?)",
            params![
                id,
                serde_json::to_string(&Page {
                    words: vec![Word {
                        text: "signal".into(),
                        rect: [0.1, 0.1, 0.2, 0.2],
                    }],
                    sparse: false,
                    transcription: None,
                })
                .unwrap(),
                "signal"
            ],
        )
        .unwrap();
        db.execute(
            "INSERT INTO notes(document,page,start,end,quote,body) VALUES(?,1,0,1,'signal','kept')",
            [id.clone()],
        )
        .unwrap();
        // Force the 2→3 step to fail after 1→2 has run in the same transaction.
        db.execute_batch("CREATE TABLE jobs (unexpected INTEGER);")
            .unwrap();
    }
    assert!(Store::open(temp.path()).is_err());
    {
        let raw = Connection::open(temp.path().join("library.sqlite3")).unwrap();
        assert_eq!(
            raw.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
                .unwrap(),
            1
        );
        let has_format: bool = raw
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info('documents') WHERE name='format')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(!has_format, "1→2 must roll back with the failed 2→3 step");
        assert_eq!(
            raw.query_row("SELECT title FROM documents WHERE id=?", [&id], |r| {
                r.get::<_, String>(0)
            })
            .unwrap(),
            "Rollback library"
        );
        assert_eq!(
            raw.query_row("SELECT body FROM notes WHERE document=?", [&id], |r| {
                r.get::<_, String>(0)
            })
            .unwrap(),
            "kept"
        );
        raw.execute_batch("DROP TABLE jobs;").unwrap();
    }
    let db = Store::open(temp.path()).unwrap();
    assert_eq!(db.list().unwrap().len(), 1);
    assert_eq!(db.notes(&id).unwrap()[0].body, "kept");
    assert_eq!(fs::read(db.source(&id, 1).unwrap()).unwrap(), bytes);
    drop(db);
    let raw = Connection::open(temp.path().join("library.sqlite3")).unwrap();
    assert_eq!(
        raw.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        5
    );
    assert_state_schema(&raw);
}

#[test]
fn duplicate_active_ocr_is_rejected_and_terminal_state_frees_target() {
    tauri::async_runtime::block_on(async {
        let temp = tempfile::tempdir().unwrap();
        let doc = import(temp.path().into(), "signals.pdf".into(), pdf(), None)
            .await
            .unwrap();
        let store = job_store(temp.path());
        let first = store
            .create(NewJob {
                id: "ocr-1".into(),
                scope: Scope::Ocr {
                    document_id: doc.id.clone(),
                    page: 2,
                },
            })
            .unwrap();
        assert_eq!(
            (first.state, first.version, first.external_active),
            (JobState::Queued, 1, false)
        );
        assert_error(
            store.create(NewJob {
                id: "ocr-2".into(),
                scope: Scope::Ocr {
                    document_id: doc.id.clone(),
                    page: 2,
                },
            }),
            JobErrorCode::Busy,
        );
        assert_error(
            store.create(NewJob {
                id: "ocr-1".into(),
                scope: Scope::Test,
            }),
            JobErrorCode::Busy,
        );
        assert_error(
            store.create(NewJob {
                id: "ocr-missing".into(),
                scope: Scope::Ocr {
                    document_id: doc.id.clone(),
                    page: 9,
                },
            }),
            JobErrorCode::InvalidScope,
        );
        assert_error(
            store.create(NewJob {
                id: "unsupported".into(),
                scope: Scope::Question {
                    document_id: doc.id.clone(),
                    page: 1,
                    range: None,
                },
            }),
            JobErrorCode::InvalidScope,
        );
        // Another page is a different target.
        store
            .create(NewJob {
                id: "ocr-page-1".into(),
                scope: Scope::Ocr {
                    document_id: doc.id.clone(),
                    page: 1,
                },
            })
            .unwrap();
        let cancelled = store
            .transition(
                &first.id,
                first.version,
                JobTransition {
                    state: JobState::Cancelled,
                    provider_job_id: None,
                    error_code: None,
                },
            )
            .unwrap();
        assert_eq!(cancelled.state, JobState::Cancelled);
        store
            .create(NewJob {
                id: "ocr-3".into(),
                scope: Scope::Ocr {
                    document_id: doc.id.clone(),
                    page: 2,
                },
            })
            .unwrap();
    });
}

#[test]
fn transitions_enforce_version_and_allowed_state_machine() {
    let temp = tempfile::tempdir().unwrap();
    let store = job_store(temp.path());
    let job = store
        .create(NewJob {
            id: "job-1".into(),
            scope: Scope::Test,
        })
        .unwrap();
    assert_error(
        store.transition(
            "job-1",
            0,
            JobTransition {
                state: JobState::Sending,
                provider_job_id: None,
                error_code: None,
            },
        ),
        JobErrorCode::Busy,
    );
    assert_error(
        store.transition(
            "job-1",
            job.version,
            JobTransition {
                state: JobState::Submitted,
                provider_job_id: Some("p".into()),
                error_code: None,
            },
        ),
        JobErrorCode::Busy,
    );
    let sending = store
        .transition(
            "job-1",
            job.version,
            JobTransition {
                state: JobState::Sending,
                provider_job_id: None,
                error_code: None,
            },
        )
        .unwrap();
    assert_eq!(
        (sending.state, sending.version, sending.external_active),
        (JobState::Sending, 2, true)
    );
    assert_error(
        store.transition(
            "job-1",
            sending.version,
            JobTransition {
                state: JobState::Submitted,
                provider_job_id: None,
                error_code: None,
            },
        ),
        JobErrorCode::Incomplete,
    );
    let submitted = store
        .transition(
            "job-1",
            sending.version,
            JobTransition {
                state: JobState::Submitted,
                provider_job_id: Some("provider-1".into()),
                error_code: None,
            },
        )
        .unwrap();
    assert_eq!(
        (
            submitted.state,
            submitted.version,
            submitted.external_active
        ),
        (JobState::Submitted, 3, true)
    );
    assert_eq!(
        store.provider_job_id("job-1").unwrap().as_deref(),
        Some("provider-1")
    );
    let fetching = store
        .transition(
            "job-1",
            submitted.version,
            JobTransition {
                state: JobState::Fetching,
                provider_job_id: None,
                error_code: None,
            },
        )
        .unwrap();
    assert_eq!(fetching.state, JobState::Fetching);
    assert_eq!(
        store.provider_job_id("job-1").unwrap().as_deref(),
        Some("provider-1")
    );
    let failed = store
        .transition(
            "job-1",
            fetching.version,
            JobTransition {
                state: JobState::Failed,
                provider_job_id: None,
                error_code: Some(JobErrorCode::Timeout),
            },
        )
        .unwrap();
    assert_eq!(
        (
            failed.state,
            failed.version,
            failed.external_active,
            failed.error_code
        ),
        (JobState::Failed, 5, false, Some(JobErrorCode::Timeout))
    );
    assert_error(
        store.transition(
            "job-1",
            failed.version,
            JobTransition {
                state: JobState::Fetching,
                provider_job_id: None,
                error_code: None,
            },
        ),
        JobErrorCode::Busy,
    );
    assert_error(
        store.transition(
            "missing",
            1,
            JobTransition {
                state: JobState::Sending,
                provider_job_id: None,
                error_code: None,
            },
        ),
        JobErrorCode::Storage,
    );
    // Uncertain can be explicitly resumed to fetching and clears the error code.
    let second = store
        .create(NewJob {
            id: "job-2".into(),
            scope: Scope::Test,
        })
        .unwrap();
    let sending = store
        .transition(
            "job-2",
            second.version,
            JobTransition {
                state: JobState::Sending,
                provider_job_id: None,
                error_code: None,
            },
        )
        .unwrap();
    let uncertain = store
        .transition(
            "job-2",
            sending.version,
            JobTransition {
                state: JobState::Uncertain,
                provider_job_id: None,
                error_code: Some(JobErrorCode::UnknownOutcome),
            },
        )
        .unwrap();
    assert_eq!(
        (
            uncertain.state,
            uncertain.external_active,
            uncertain.error_code
        ),
        (
            JobState::Uncertain,
            false,
            Some(JobErrorCode::UnknownOutcome)
        )
    );
    let resumed = store
        .transition(
            "job-2",
            uncertain.version,
            JobTransition {
                state: JobState::Fetching,
                provider_job_id: None,
                error_code: None,
            },
        )
        .unwrap();
    assert_eq!(
        (resumed.state, resumed.error_code),
        (JobState::Fetching, None)
    );
}

#[test]
fn commit_transcription_is_atomic_and_preserves_prior_checkpoint() {
    tauri::async_runtime::block_on(async {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().to_owned();
        let doc = import(path.clone(), "signals.pdf".into(), pdf(), None)
            .await
            .unwrap();
        let store = job_store(&path);
        let baseline = Store::open(&path).unwrap();
        baseline
            .save_note(
                &doc.id,
                None,
                Anchor {
                    page: 1,
                    range: Some([0, 1]),
                },
                "keep note",
            )
            .unwrap();
        baseline.position(&doc.id, 2, 0.5).unwrap();
        let original_words = baseline.page(&doc.id, 1).unwrap().words.len();
        drop(baseline);

        let job = store
            .create(NewJob {
                id: "ocr-1".into(),
                scope: Scope::Ocr {
                    document_id: doc.id.clone(),
                    page: 2,
                },
            })
            .unwrap();
        let sending = store
            .transition(
                &job.id,
                job.version,
                JobTransition {
                    state: JobState::Sending,
                    provider_job_id: None,
                    error_code: None,
                },
            )
            .unwrap();
        let submitted = store
            .transition(
                &job.id,
                sending.version,
                JobTransition {
                    state: JobState::Submitted,
                    provider_job_id: Some("provider-1".into()),
                    error_code: None,
                },
            )
            .unwrap();
        let fetching = store
            .transition(
                &job.id,
                submitted.version,
                JobTransition {
                    state: JobState::Fetching,
                    provider_job_id: None,
                    error_code: None,
                },
            )
            .unwrap();

        assert_error(
            store.commit_transcription(&job.id, fetching.version - 1, &doc.id, 2, "text"),
            JobErrorCode::Busy,
        );
        assert_error(
            store.commit_transcription(&job.id, fetching.version, &doc.id, 1, "text"),
            JobErrorCode::InvalidScope,
        );
        assert_error(
            store.commit_transcription(&job.id, fetching.version, "wrong", 2, "text"),
            JobErrorCode::InvalidScope,
        );
        assert_error(
            store.commit_transcription(&job.id, fetching.version, &doc.id, 2, "   "),
            JobErrorCode::Incomplete,
        );
        assert_eq!(
            store.get(&job.id).unwrap().unwrap().state,
            JobState::Fetching
        );

        let completed = store
            .commit_transcription(
                &job.id,
                fetching.version,
                &doc.id,
                2,
                "A small checkerboard.",
            )
            .unwrap();
        assert_eq!(
            (
                completed.state,
                completed.version,
                completed.external_active,
                completed.error_code
            ),
            (JobState::Completed, fetching.version + 1, false, None)
        );

        let check = Store::open(&path).unwrap();
        let page = check.page(&doc.id, 2).unwrap();
        assert_eq!(page.transcription.as_deref(), Some("A small checkerboard."));
        assert!(page.words.is_empty() && page.sparse);
        assert_eq!(check.page(&doc.id, 1).unwrap().words.len(), original_words);
        let note = check.notes(&doc.id).unwrap().pop().unwrap();
        assert_eq!(
            (note.quote.as_str(), note.body.as_str()),
            ("How", "keep note")
        );
        let saved = check.list().unwrap().remove(0);
        assert_eq!((saved.page, saved.offset), (2, 0.5));
        drop(check);

        // A later job for the same page cannot overwrite the committed transcription.
        let second = store
            .create(NewJob {
                id: "ocr-2".into(),
                scope: Scope::Ocr {
                    document_id: doc.id.clone(),
                    page: 2,
                },
            })
            .unwrap();
        let sending = store
            .transition(
                &second.id,
                second.version,
                JobTransition {
                    state: JobState::Sending,
                    provider_job_id: None,
                    error_code: None,
                },
            )
            .unwrap();
        let submitted = store
            .transition(
                &second.id,
                sending.version,
                JobTransition {
                    state: JobState::Submitted,
                    provider_job_id: Some("provider-2".into()),
                    error_code: None,
                },
            )
            .unwrap();
        let fetching = store
            .transition(
                &second.id,
                submitted.version,
                JobTransition {
                    state: JobState::Fetching,
                    provider_job_id: None,
                    error_code: None,
                },
            )
            .unwrap();
        assert_error(
            store.commit_transcription(&second.id, fetching.version, &doc.id, 2, "replacement"),
            JobErrorCode::Busy,
        );
        let after = store.get(&second.id).unwrap().unwrap();
        assert_eq!(
            (after.state, after.version),
            (JobState::Fetching, fetching.version)
        );
        let check = Store::open(&path).unwrap();
        assert_eq!(
            check.page(&doc.id, 2).unwrap().transcription.as_deref(),
            Some("A small checkerboard.")
        );
    });
}

#[test]
fn recovery_cancels_queued_and_marks_sending_uncertain_without_replay() {
    let temp = tempfile::tempdir().unwrap();
    let store = job_store(temp.path());
    let queued = store
        .create(NewJob {
            id: "a-queued".into(),
            scope: Scope::Test,
        })
        .unwrap();
    let sending_job = store
        .create(NewJob {
            id: "b-sending".into(),
            scope: Scope::Test,
        })
        .unwrap();
    let sending = store
        .transition(
            &sending_job.id,
            sending_job.version,
            JobTransition {
                state: JobState::Sending,
                provider_job_id: None,
                error_code: None,
            },
        )
        .unwrap();
    let submitted_job = store
        .create(NewJob {
            id: "c-submitted".into(),
            scope: Scope::Test,
        })
        .unwrap();
    let sending2 = store
        .transition(
            &submitted_job.id,
            submitted_job.version,
            JobTransition {
                state: JobState::Sending,
                provider_job_id: None,
                error_code: None,
            },
        )
        .unwrap();
    let submitted = store
        .transition(
            &submitted_job.id,
            sending2.version,
            JobTransition {
                state: JobState::Submitted,
                provider_job_id: Some("provider-c".into()),
                error_code: None,
            },
        )
        .unwrap();
    let fetching_job = store
        .create(NewJob {
            id: "d-fetching".into(),
            scope: Scope::Test,
        })
        .unwrap();
    let sending3 = store
        .transition(
            &fetching_job.id,
            fetching_job.version,
            JobTransition {
                state: JobState::Sending,
                provider_job_id: None,
                error_code: None,
            },
        )
        .unwrap();
    let submitted3 = store
        .transition(
            &fetching_job.id,
            sending3.version,
            JobTransition {
                state: JobState::Submitted,
                provider_job_id: Some("provider-d".into()),
                error_code: None,
            },
        )
        .unwrap();
    let fetching = store
        .transition(
            &fetching_job.id,
            submitted3.version,
            JobTransition {
                state: JobState::Fetching,
                provider_job_id: None,
                error_code: None,
            },
        )
        .unwrap();

    let recovered = store.recover().unwrap();
    assert_eq!(
        recovered
            .iter()
            .map(|job| job.id.as_str())
            .collect::<Vec<_>>(),
        vec!["a-queued", "b-sending", "c-submitted", "d-fetching"]
    );
    let a = store.get(&queued.id).unwrap().unwrap();
    assert_eq!(
        (a.state, a.version, a.external_active, a.error_code),
        (JobState::Cancelled, 2, false, None)
    );
    let b = store.get(&sending.id).unwrap().unwrap();
    assert_eq!(
        (b.state, b.version, b.external_active, b.error_code),
        (
            JobState::Uncertain,
            sending.version + 1,
            false,
            Some(JobErrorCode::UnknownOutcome)
        )
    );
    let c = store.get(&submitted.id).unwrap().unwrap();
    assert_eq!(
        (c.state, c.version, c.external_active),
        (JobState::Submitted, submitted.version, true)
    );
    assert_eq!(
        store.provider_job_id(&c.id).unwrap().as_deref(),
        Some("provider-c")
    );
    let d = store.get(&fetching.id).unwrap().unwrap();
    assert_eq!(
        (d.state, d.version, d.external_active),
        (JobState::Fetching, fetching.version, true)
    );
    assert_eq!(
        store.provider_job_id(&d.id).unwrap().as_deref(),
        Some("provider-d")
    );

    // Recovery is idempotent and never bumps terminal or dormant jobs again.
    let again = store.recover().unwrap();
    assert_eq!(again.len(), 4);
    assert_eq!(store.get(&queued.id).unwrap().unwrap().version, 2);
    assert_eq!(
        store.get(&sending.id).unwrap().unwrap().version,
        sending.version + 1
    );
}

#[test]
fn catalog_resolves_document_page_and_chapter_range() {
    tauri::async_runtime::block_on(async {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().to_owned();
        let doc = import(path.clone(), "signals.pdf".into(), pdf(), None)
            .await
            .unwrap();
        let store = job_store(&path);
        let info = store.document(&doc.id).unwrap();
        assert_eq!(
            (info.id.as_str(), info.format.as_str(), info.page_count),
            (doc.id.as_str(), "pdf", 2)
        );
        let eligibility = info.eligibility.expect("imported PDF has eligibility");
        assert_eq!(eligibility.triage, Triage::Full);
        assert_error(store.document("missing"), JobErrorCode::InvalidScope);
        let first = store.page(&doc.id, 1).unwrap();
        assert!(!first.sparse && first.transcription.is_none() && first.word_count > 0);
        let second = store.page(&doc.id, 2).unwrap();
        assert!(second.sparse && second.transcription.is_none() && second.word_count == 0);
        assert_error(store.page(&doc.id, 3), JobErrorCode::InvalidScope);

        let synthetic = "a".repeat(64);
        insert_synthetic_document(
            &path,
            &synthetic,
            &["SENTINEL-BEFORE", "chapter body", "SENTINEL-AFTER"],
        );
        let chapter = store.chapter_text(&synthetic, 2, 1).unwrap();
        assert_eq!(chapter, "chapter body");
        assert!(!chapter.contains("SENTINEL"));
        let whole = store.chapter_text(&synthetic, 1, 3).unwrap();
        assert!(
            whole.contains("SENTINEL-BEFORE")
                && whole.contains("chapter body")
                && whole.contains("SENTINEL-AFTER")
        );
        assert_error(
            store.chapter_text(&synthetic, 0, 1),
            JobErrorCode::InvalidScope,
        );
        assert_error(
            store.chapter_text(&synthetic, 3, 2),
            JobErrorCode::InvalidScope,
        );
        assert_error(
            store.chapter_text(&synthetic, 1, 0),
            JobErrorCode::InvalidScope,
        );
        assert_error(
            store.chapter_text("missing", 1, 1),
            JobErrorCode::InvalidScope,
        );

        // A committed transcription is the readable text for that page.
        let db = Connection::open(path.join("library.sqlite3")).unwrap();
        db.execute(
            "UPDATE pages SET transcription='transcribed chapter' WHERE document=? AND page=2",
            [&synthetic],
        )
        .unwrap();
        assert_eq!(
            store.chapter_text(&synthetic, 2, 1).unwrap(),
            "transcribed chapter"
        );
    });
}

#[test]
fn renderer_renders_local_pdf_page_and_rejects_other_targets() {
    tauri::async_runtime::block_on(async {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().to_owned();
        let doc = import(path.clone(), "signals.pdf".into(), pdf(), None)
            .await
            .unwrap();
        let store = job_store(&path);
        let image = store.render_png(&doc.id, 1).await.unwrap();
        assert!(image.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(image.len() > 100);
        assert_error(
            store.render_png(&doc.id, 3).await,
            JobErrorCode::InvalidScope,
        );
        assert_error(
            store.render_png("missing", 1).await,
            JobErrorCode::InvalidScope,
        );
        let markdown = import(
            path.clone(),
            "notes.md".into(),
            b"# Study\nSignal, phase! Next.".to_vec(),
            None,
        )
        .await
        .unwrap();
        assert_error(
            store.render_png(&markdown.id, 1).await,
            JobErrorCode::InvalidScope,
        );
    });
}

#[test]
fn job_store_reopens_persisted_jobs_and_refuses_newer_schema() {
    let temp = tempfile::tempdir().unwrap();
    {
        let store = job_store(temp.path());
        let job = store
            .create(NewJob {
                id: "persisted".into(),
                scope: Scope::Test,
            })
            .unwrap();
        store
            .transition(
                &job.id,
                job.version,
                JobTransition {
                    state: JobState::Sending,
                    provider_job_id: None,
                    error_code: None,
                },
            )
            .unwrap();
    }
    let reopened = job_store(temp.path());
    let job = reopened.get("persisted").unwrap().unwrap();
    assert_eq!(
        (job.state, job.version, job.external_active),
        (JobState::Sending, 2, true)
    );
    assert_eq!(reopened.list().unwrap().len(), 1);
    let recovered = reopened.recover().unwrap();
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].state, JobState::Uncertain);
    drop(reopened);
    let raw = Connection::open(temp.path().join("library.sqlite3")).unwrap();
    raw.pragma_update(None, "user_version", 6).unwrap();
    drop(raw);
    assert_error(SqliteJobStore::open(temp.path()), JobErrorCode::Storage);
}

#[test]
fn schema_3_migrates_to_5_preserving_journal_on_restart() {
    let temp = tempfile::tempdir().unwrap();
    let db = Connection::open(temp.path().join("library.sqlite3")).unwrap();
    db.execute_batch(include_str!("schema_v3_fixture.sql"))
        .unwrap();
    db.execute_batch("INSERT INTO jobs(id,kind,state,version,created_at,updated_at) VALUES('existing','test','completed',3,1,2)").unwrap();
    for _ in 0..2 {
        let store = job_store(temp.path());
        assert_eq!(
            db.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
                .unwrap(),
            5
        );
        assert_state_schema(&db);
        let job = store.get("existing").unwrap().unwrap();
        assert_eq!((job.state, job.version), (JobState::Completed, 3));
    }
}

#[test]
fn publication_is_atomic_immutable_and_reopenable() {
    use crate::composition::{
        Checkpoint, CompositionProgress, Edition, EditionStore, EditionSummary, Pass,
        test_support::sample,
    };
    let temp = tempfile::tempdir().unwrap();
    let store = job_store(temp.path());
    let id = identity(b"Heat expands metal");
    insert_synthetic_document(temp.path(), &id, &["Heat expands metal"]);
    let db = Connection::open(temp.path().join("library.sqlite3")).unwrap();
    db.execute(
        "UPDATE documents SET eligibility=? WHERE id=?",
        params![r#"{"triage":"full","chapters":[],"observations":[]}"#, id],
    )
    .unwrap();
    let scope = Scope::ComposeFull {
        document_id: id.clone(),
        intention: None,
    };
    let job = store
        .create(NewJob {
            id: "compose".into(),
            scope: scope.clone(),
        })
        .expect("composition must be journalled");
    let sending = store
        .transition(
            &job.id,
            job.version,
            JobTransition {
                state: JobState::Sending,
                provider_job_id: None,
                error_code: None,
            },
        )
        .unwrap();
    let draft = sample();
    let checkpoint = Checkpoint {
        progress: CompositionProgress {
            job_id: job.id.clone(),
            version: 1,
            pass: Pass::Verification,
            nodes: draft.nodes.clone(),
            edges: draft.edges.clone(),
            verified: true,
        },
        draft: draft.clone(),
    };
    let ready = store.save_checkpoint(sending.version, &checkpoint).unwrap();
    drop(store);
    let store = job_store(temp.path());
    assert_eq!(store.checkpoint(&job.id).unwrap(), Some(checkpoint));
    let mut edition = Edition {
        summary: EditionSummary {
            id: "edition-1".into(),
            version: 1,
            scope,
            title: draft.title.clone(),
        },
        blueprint: draft,
        topology_svg: "<svg xmlns=\"http://www.w3.org/2000/svg\"/>".into(),
    };
    assert!(store.publish(&job.id, sending.version, &edition).is_err());
    assert!(store.list_editions(&id).unwrap().is_empty());
    db.execute_batch("CREATE TRIGGER fail_completion BEFORE UPDATE OF state ON jobs WHEN NEW.state='completed' BEGIN SELECT RAISE(ABORT,'injected'); END;").unwrap();
    assert!(store.publish(&job.id, ready.version, &edition).is_err());
    assert_eq!(store.get(&job.id).unwrap(), Some(ready.clone()));
    assert!(store.get_edition("edition-1").unwrap().is_none());
    db.execute_batch("DROP TRIGGER fail_completion").unwrap();
    let done = store.publish(&job.id, ready.version, &edition).unwrap();
    assert_eq!(done.state, JobState::Completed);
    let original = edition.clone();
    edition.blueprint.title = "Replacement".into();
    assert!(store.publish(&job.id, done.version, &edition).is_err());
    drop(store);
    let reopened = job_store(temp.path());
    assert_eq!(
        reopened.list_editions(&id).unwrap(),
        vec![original.summary.clone()]
    );
    assert_eq!(reopened.get_edition("edition-1").unwrap(), Some(original));
    assert_eq!(reopened.get(&job.id).unwrap(), Some(done));
}

#[test]
fn direct_reading_and_reopening_enqueue_no_ai_jobs() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path();
    let doc =
        tauri::async_runtime::block_on(import(path.to_owned(), "direct.pdf".into(), pdf(), None))
            .unwrap();
    let db = Store::open(path).unwrap();
    let anchor = db.search(&doc.id, "signal").unwrap().hits[0].anchor;
    db.save_note(&doc.id, None, anchor, "Local").unwrap();
    db.position(&doc.id, 2, 0.25).unwrap();
    drop(db);
    let db = Store::open(path).unwrap();
    assert_eq!(db.list().unwrap()[0].page, 2);
    assert_eq!(db.notes(&doc.id).unwrap().len(), 1);
    assert!(job_store(path).list().unwrap().is_empty());
}

fn assert_state_schema(db: &Connection) {
    let actual: String = db
        .query_row(
            "SELECT sql FROM sqlite_schema WHERE name='edition_reading_state'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let expected = include_str!("edition_reading_state.sql")
        .split_once("CREATE TABLE ")
        .unwrap()
        .1;
    assert_eq!(
        actual,
        format!("CREATE TABLE {}", expected.trim().trim_end_matches(';'))
    );
}

fn populated_v4(root: &std::path::Path) -> Connection {
    let db = Connection::open(root.join("library.sqlite3")).unwrap();
    db.execute_batch(include_str!("schema_v4_fixture.sql"))
        .unwrap();
    db.execute_batch(
        "INSERT INTO documents(id,title,ir_version,page_count,page,offset,opened)
        VALUES(hex(zeroblob(32)),'source',1,2,2,0.625,1);
        INSERT INTO jobs(id,kind,document,state,version,created_at,updated_at)
        SELECT 'j','composeFull',id,'completed',3,1,2 FROM documents;
        INSERT INTO editions SELECT 'e',id,1,'{}','saved','{}','<svg/>','j',2 FROM documents;
        INSERT INTO primary_editions SELECT id,'e',2 FROM documents;
        INSERT INTO edition_beats VALUES('e','b',0,'saved prose','[]',NULL,'[]');",
    )
    .unwrap();
    db
}

fn assert_v4_content(db: &Connection) {
    let count: i64 = db
        .query_row(
            "SELECT count(*) FROM documents d JOIN primary_editions p ON p.document=d.id
        JOIN editions e ON p.edition=e.id JOIN edition_beats b ON b.edition=e.id
        WHERE d.page=2 AND d.offset=0.625 AND e.title='saved' AND b.prose='saved prose'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 1);
}

#[test]
fn schema_4_to_5_preserves_edition_and_direct_position() {
    let temp = tempfile::tempdir().unwrap();
    let db = populated_v4(temp.path());
    for _ in 0..2 {
        drop(Store::open(temp.path()).unwrap());
        assert_v4_content(&db);
        assert_eq!(
            db.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
                .unwrap(),
            5
        );
        assert_state_schema(&db);
    }
}

#[test]
fn schema_4_to_5_rolls_back_on_ddl_collision() {
    let temp = tempfile::tempdir().unwrap();
    let db = populated_v4(temp.path());
    db.execute_batch("CREATE TABLE edition_reading_state(marker TEXT); INSERT INTO edition_reading_state VALUES('keep');").unwrap();
    assert!(Store::open(temp.path()).is_err());
    assert_eq!(
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        4
    );
    assert_eq!(
        db.query_row("SELECT marker FROM edition_reading_state", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "keep"
    );
    assert_v4_content(&db);
}

#[test]
fn schema_4_to_5_preserves_transcriptions_notes_jobs_evidence_and_assets() {
    let temp = tempfile::tempdir().unwrap();
    let db = populated_v4(temp.path());
    db.execute_batch(
        "INSERT INTO pages(document,page,baseline,text,transcription)
         SELECT id,1,'{}','scanned','recognised text' FROM documents;
         INSERT INTO notes(document,page,start,end,quote,body)
         SELECT id,1,0,1,'scanned','kept note' FROM documents;
         INSERT INTO edition_evidence(edition,owner_kind,owner_id,ordinal,page,range_start,range_end,quote)
         VALUES('e','node','n',0,1,0,1,'scanned');
         INSERT INTO edition_assets(edition,id,ordinal,kind,caption,node_ids)
         VALUES('e','a',0,'sourceFigure','figure','[]');",
    )
    .unwrap();
    drop(Store::open(temp.path()).unwrap());
    assert_eq!(
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        5
    );
    assert_state_schema(&db);
    assert_v4_content(&db);
    let preserved: i64 = db
        .query_row(
            "SELECT count(*) FROM documents d
             JOIN pages p ON p.document=d.id AND p.transcription='recognised text'
             JOIN notes n ON n.document=d.id AND n.body='kept note'
             JOIN jobs j ON j.document=d.id AND j.id='j' AND j.state='completed'
             JOIN editions e ON e.document=d.id AND e.id='e'
             JOIN edition_evidence ev ON ev.edition=e.id AND ev.quote='scanned'
             JOIN edition_assets a ON a.edition=e.id AND a.caption='figure'
             JOIN edition_beats b ON b.edition=e.id AND b.prose='saved prose'
             JOIN primary_editions pe ON pe.document=d.id AND pe.edition=e.id
             WHERE d.page=2 AND d.offset=0.625",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(preserved, 1);
}
