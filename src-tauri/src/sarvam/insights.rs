use super::{client, saved_key};
use serde::Deserialize;
use serde_json::{Value, json};
use tauri::AppHandle;

const BAD: &str = "Sarvam returned an incomplete reading analysis. Try again.";
type Result<T> = std::result::Result<T, &'static str>;

#[tauri::command]
pub async fn reading_hint(
    app: AppHandle,
    seconds: u32,
    revisits: u32,
    words: u32,
) -> Result<String> {
    classify(&saved_key(&app).await?, seconds, revisits, words).await
}

async fn classify(key: &str, seconds: u32, revisits: u32, words: u32) -> Result<String> {
    let response:Value=client::post("v2/systemone",key,&json!({
 "model":"sarvam-prism",
 "state":{"seconds_on_page":seconds,"backward_turns":revisits,"visible_word_count":words},
 "questions":{"reading":{"type":"choice","instructions":"Which reading state best fits these rough signals? Prefer FLOW when uncertain.","criteria":{
 "FLOW":"Normal reading, including a pause appropriate for the length",
 "CONFUSED":"Repeated backtracking or a long pause on a dense page",
 "BORED":"Skimming with little engagement",
 "FATIGUED":"Long inactivity on a short page"
 }}}})).await?.json().await.map_err(|_|BAD)?;
    match response["answers"]["reading"]["choice"].as_str() {
        Some(state @ ("FLOW" | "CONFUSED" | "BORED" | "FATIGUED")) => Ok(state.to_owned()),
        _ => Err(BAD),
    }
}

#[derive(Deserialize)]
pub struct Entry {
    book: String,
    text: String,
}
#[derive(Deserialize)]
struct Batch {
    data: Vec<Vector>,
}
#[derive(Deserialize)]
struct Vector {
    index: usize,
    embedding: Vec<f32>,
}

#[tauri::command]
pub async fn memory_links(app: AppHandle, entries: Vec<Entry>) -> Result<Vec<usize>> {
    links(&saved_key(&app).await?, &entries).await
}

async fn links(key: &str, entries: &[Entry]) -> Result<Vec<usize>> {
    if entries.len() > 512 {
        return Err("Comparison currently supports up to 512 saved entries.");
    }
    if entries.is_empty()
        || entries.iter().all(|e| e.book == entries[0].book)
        || entries
            .iter()
            .any(|e| e.text.trim().is_empty() || e.text.chars().count() > 1400)
    {
        return Err("Choose passages from at least two books.");
    }
    let mut vectors = Vec::new();
    for batch in entries.chunks(16) {
        let texts: Vec<_> = batch.iter().map(|e| &e.text).collect();
        let reply: Batch = client::post(
            "v2/embeddings",
            key,
            &json!({"model":"embeddinggemma-2","input":texts}),
        )
        .await?
        .json()
        .await
        .map_err(|_| BAD)?;
        if reply.data.len() != batch.len() {
            return Err(BAD);
        }
        for (i, row) in reply.data.into_iter().enumerate() {
            if row.index != i
                || row.embedding.len() != 768
                || !row.embedding.iter().all(|n| n.is_finite())
            {
                return Err(BAD);
            }
            vectors.push(row.embedding);
        }
    }
    nearest(entries, &vectors)
}

// EmbeddingGemma returns unit vectors, so their dot product is cosine similarity.
fn nearest(entries: &[Entry], vectors: &[Vec<f32>]) -> Result<Vec<usize>> {
    vectors
        .iter()
        .enumerate()
        .map(|(i, a)| {
            vectors
                .iter()
                .enumerate()
                .filter(|(j, _)| entries[i].book != entries[*j].book)
                .map(|(j, b)| (j, a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>()))
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .map(|pair| pair.0)
                .ok_or(BAD)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn never_links_within_one_book() {
        let entries = ["one", "one", "two", "three"].map(|b| Entry {
            book: b.into(),
            text: String::new(),
        });
        let vectors = [vec![1., 0.], vec![1., 0.], vec![0.8, 0.6], vec![0., 1.]];
        assert_eq!(nearest(&entries, &vectors).unwrap()[0], 2);
    }
    #[test]
    #[ignore = "uses the saved connection and live credits on fixed sample text"]
    fn live_insights() {
        tauri::async_runtime::block_on(async {
            let key = super::super::credentials::load("com.graceread.app".into())
                .await
                .unwrap()
                .unwrap();
            let entries = [
                ("one", "Alice saw a rabbit looking at a pocket watch."),
                ("two", "The white rabbit was checking the time."),
                ("three", "The stars are very far from Earth."),
            ]
            .map(|(b, t)| Entry {
                book: b.into(),
                text: t.into(),
            });
            assert_eq!(links(&key, &entries).await.unwrap()[0], 1);
            assert!(!classify(&key, 90, 2, 140).await.unwrap().is_empty());
        });
    }
}
