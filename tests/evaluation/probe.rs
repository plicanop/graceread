// Compiled only into the Rust test executable. Each process owns one disposable library.
use crate::library::{
    Error, Result, identity, import,
    ir::{Anchor, IR_VERSION},
    pdf,
    store::Store,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{fs, path::Path, time::Instant};

#[derive(Deserialize)]
struct Fixture {
    kind: String,
    sha256: String,
    anchors: Vec<(u32, String)>,
    words_per_page: Vec<usize>,
}

fn check(out: &mut Value, stage: &str, ok: bool) {
    out["checks"][stage] = json!(if ok { "pass" } else { "fail" });
}

fn resolve(db: &Store, id: &str, page: u32, phrase: &str) -> Result<Option<Anchor>> {
    let data = db.page(id, page)?;
    let matches = db.search(id, phrase)?;
    let mut exact = matches
        .hits
        .iter()
        .map(|hit| hit.anchor)
        .filter(|a| a.page == page && a.quote(&data).as_deref() == Some(phrase));
    let first = exact.next();
    // An ambiguous landmark cannot verify the intended source location.
    Ok(if exact.next().is_none() { first } else { None })
}

fn coverage(db: &Store, spec: &Fixture, out: &mut Value) -> Result<()> {
    let mut counts = Vec::new();
    let mut sparse = Vec::new();
    let mut unlocated = 0;
    let mut replacements = 0;
    let mut transcribed = false;
    for i in 1..=spec.words_per_page.len() as u32 {
        let page = db.page(&spec.sha256, i)?;
        counts.push(page.words.len());
        if page.sparse {
            sparse.push(i);
        }
        transcribed |= page.transcription.is_some();
        for word in &page.words {
            let [x, y, w, h] = word.rect;
            if !word.rect.iter().all(|v| v.is_finite())
                || w <= 0.
                || h <= 0.
                || x + w <= 0.
                || y + h <= 0.
                || x >= 1.
                || y >= 1.
            {
                unlocated += 1;
            }
            replacements += word.text.matches('\u{fffd}').count();
        }
    }
    let scan = spec.kind == "scan";
    let matched = counts
        .iter()
        .zip(&spec.words_per_page)
        .filter(|(a, b)| a == b)
        .count();
    out["metrics"] = json!({
        "ir_version":IR_VERSION, "pages":counts.len(), "words":counts.iter().sum::<usize>(),
        "pages_matching_reference":matched,"text_pages":counts.iter().filter(|&&n|n>0).count(),
        "sparse_pages":sparse, "unlocated_words":unlocated, "replacement_chars":replacements
    });
    check(out, "ir_coverage", counts == spec.words_per_page);
    check(
        out,
        "scan_detection",
        !transcribed
            && if scan {
                sparse == [1]
                    && counts == [0]
                    && db.search(&spec.sha256, "observation")?.hits.is_empty()
            } else {
                sparse.is_empty()
            },
    );
    Ok(())
}

async fn valid(root: &Path, spec: &Fixture, bytes: Vec<u8>, out: &mut Value) -> Result<()> {
    let started = Instant::now();
    check(out, "ingestion", false);
    let result = import(root.to_owned(), "fixture.pdf".into(), bytes.clone()).await;
    let ingest_ms = started.elapsed().as_millis();
    out["metrics"]["ingest_ms"] = json!(ingest_ms);
    let doc = result?;
    let db = Store::open(root)?;
    let id = &doc.id;
    let path = db.source(id, 1)?;
    let ok = *id == spec.sha256
        && fs::read(&path)? == bytes
        && doc.page_count as usize == spec.words_per_page.len();
    check(out, "ingestion", ok);
    if !ok {
        return Ok(());
    }
    check(out, "ir_coverage", false);
    coverage(&db, spec, out)?;
    out["metrics"]["ingest_ms"] = json!(ingest_ms);
    let mut anchors = Vec::new();
    let mut in_order = true;
    let mut previous = None;
    if spec.kind != "scan" {
        check(out, "reading_order", false);
    }
    for (number, text) in &spec.anchors {
        if let Some(anchor) = resolve(&db, id, *number, text)? {
            let [a, b] = anchor.range.ok_or(Error("Missing range"))?;
            let page = db.page(id, *number)?;
            let words = &page.words[a as usize..b as usize];
            if words.iter().any(|w| w.rect[2] <= 0. || w.rect[3] <= 0.) {
                continue;
            }
            in_order &= previous.is_none_or(|end| end <= (*number, a));
            previous = Some((*number, b));
            anchors.push(anchor);
        }
    }
    if spec.kind == "scan" {
        anchors.push(Anchor {
            page: 1,
            range: None,
        });
    } else {
        check(
            out,
            "reading_order",
            in_order && anchors.len() == spec.anchors.len(),
        );
    }
    let expected = spec.anchors.len().max(1);
    out["metrics"]["expected_anchors"] = json!(expected);
    out["metrics"]["resolved_anchors"] = json!(anchors.len());
    let mut last = 0;
    let mut rendered = true;
    check(out, "render", false);
    for anchor in &anchors {
        if last != anchor.page {
            let image = pdf::render(&path, anchor.page).await?;
            rendered &= image.starts_with(b"\x89PNG\r\n\x1a\n");
            last = anchor.page;
        }
        db.save_note(id, None, *anchor, "marker")?;
    }
    check(out, "render", last != 0 && rendered);
    check(out, "anchor_roundtrip", false);
    if anchors.len() != expected {
        return Ok(());
    }
    db.position(id, last, 0.375)?;
    drop(db);

    let copy = import(root.to_owned(), "renamed.pdf".into(), bytes).await?;
    let reopened = Store::open(root)?;
    let notes = reopened.notes(id)?;
    let mut restored = 0;
    for (i, saved) in notes.iter().enumerate() {
        let a = saved.anchor;
        let quote = a.quote(&reopened.page(id, a.page)?);
        if let Some(original) = anchors.get(i)
            && original.page == a.page
            && original.range == a.range
            && saved.body == "marker"
            && quote.as_deref() == Some(&saved.quote)
            && spec.anchors.get(i).map_or("", |(_, text)| text.as_str()) == saved.quote
        {
            restored += 1;
        }
    }
    out["metrics"]["restored_anchors"] = json!(restored);
    check(
        out,
        "anchor_roundtrip",
        restored == expected
            && notes.len() == expected
            && copy.id == *id
            && copy.page == last
            && copy.offset == 0.375
            && reopened.list()?.len() == 1,
    );
    Ok(())
}

async fn damaged(root: &Path, bytes: Vec<u8>, out: &mut Value) -> Result<()> {
    check(out, "damage_safety", false);
    // A rejection is meaningful only when a working library existed beforehand.
    let original = super::pdf();
    let id = import(root.to_owned(), "control.pdf".into(), original.clone())
        .await?
        .id;
    let db = Store::open(root)?;
    let anchor = Anchor {
        page: 1,
        range: Some([2, 4]),
    };
    db.save_note(&id, None, anchor, "marker")?;
    db.position(&id, 2, 0.5)?;
    drop(db);
    let rejected = import(root.to_owned(), "broken.pdf".into(), bytes)
        .await
        .is_err();
    let db = Store::open(root)?;
    let docs = db.list()?;
    let notes = db.notes(&id)?;
    let ok = docs.len() == 1
        && docs[0].id == id
        && docs[0].page == 2
        && docs[0].offset == 0.5
        && notes.len() == 1
        && notes[0].quote == "signal travels"
        && notes[0].body == "marker"
        && anchor.quote(&db.page(&id, 1)?).as_deref() == Some("signal travels")
        && fs::read(db.source(&id, 1)?)? == original
        && fs::read_dir(root.join("sources"))?.count() == 1;
    check(out, "damage_safety", rejected && ok);
    Ok(())
}

#[test]
#[ignore = "isolated PDF evaluation via tests/evaluation/run.py"]
fn local() {
    let job = std::env::var_os("GRACEREAD_LOCAL_JOB").expect("missing local evaluation job");
    let job = Path::new(&job);
    let spec: Fixture = serde_json::from_slice(&fs::read(job.join("job.json")).unwrap()).unwrap();
    let bytes = fs::read(job.join("input.pdf")).unwrap();
    assert_eq!(identity(&bytes), spec.sha256);
    let profile = tempfile::tempdir_in(job).unwrap();
    let mut out = json!({"checks":{},"metrics":{}});
    let result = tauri::async_runtime::block_on(async {
        if spec.kind == "damaged" {
            damaged(profile.path(), bytes, &mut out).await
        } else {
            valid(profile.path(), &spec, bytes, &mut out).await
        }
    });
    if result.is_err() {
        out["error"] = json!("reader_operation_failed");
    }
    fs::write(job.join("result.json"), serde_json::to_vec(&out).unwrap()).unwrap();
}
