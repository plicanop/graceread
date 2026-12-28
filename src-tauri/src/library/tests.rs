use super::*;
use rusqlite::{Connection, params};
use std::{fmt::Write, fs};

use super::ir::Word;

#[path = "../../../tests/evaluation/probe.rs"]
mod evaluation;

// A real, self-contained two-page PDF. Page two contains only an inline image.
fn pdf() -> Vec<u8> {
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
        "<< /Title (Signals & Noise) >>".to_string(),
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
    assert_eq!(version(), 3);
    db.pragma_update(None, "user_version", 4).unwrap();
    assert!(Store::open(temp.path()).is_err());
    assert_eq!(version(), 4);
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
    // Opening the v1 library migrates it in place through schema 2 to schema 3.
    let db = Store::open(temp.path()).unwrap();
    drop(db);
    let raw = Connection::open(temp.path().join("library.sqlite3")).unwrap();
    assert_eq!(
        raw.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        3
    );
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
fn schema_2_library_migrates_to_3_with_strict_jobs_table() {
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
        3
    );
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
