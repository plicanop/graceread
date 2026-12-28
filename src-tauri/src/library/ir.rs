use serde::{Deserialize, Serialize};

pub const IR_VERSION: u32 = 1;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub id: String,
    pub title: String,
    pub page_count: u32,
    pub page: u32,
    pub offset: f64,
    pub format: String,
    pub origin: Option<String>,
    pub revision: Option<String>,
    pub eligibility: Option<super::adapters::Eligibility>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Word {
    pub text: String,
    // Left, top, width and height as fractions of the visible source page.
    pub rect: [f32; 4],
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Page {
    pub words: Vec<Word>,
    pub sparse: bool,
    // Optional transcription has separate provenance and no invented word positions.
    pub transcription: Option<String>,
}

impl Page {
    pub fn text(&self) -> String {
        join(&self.words)
    }
}

fn join(words: &[Word]) -> String {
    words
        .iter()
        .map(|w| w.text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct Anchor {
    pub page: u32,
    // Zero-based, half-open range in the immutable baseline. None anchors a page.
    pub range: Option<[u32; 2]>,
}

impl Anchor {
    pub fn quote(&self, page: &Page) -> Option<String> {
        match self.range {
            None => Some(String::new()),
            Some([a, b]) if a < b => Some(join(page.words.get(a as usize..b as usize)?)),
            _ => None,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Note {
    pub id: i64,
    pub anchor: Anchor,
    pub quote: String,
    pub body: String,
}

#[derive(Debug, Serialize)]
pub struct Hit {
    pub anchor: Anchor,
    pub snippet: String,
}

#[derive(Default, Debug, Serialize)]
pub struct Matches {
    pub hits: Vec<Hit>,
    pub truncated: bool,
}

impl Matches {
    // The index uses single spaces and the same token order as the stored page.
    // Offsets in the lowercase copy can differ from the original UTF-8 offsets.
    pub fn collect(&mut self, page: u32, text: &str, query: &str, located: bool) {
        let words: Vec<_> = text.split_whitespace().collect();
        let folded = words.join(" ").to_lowercase();
        let mut indices = folded.match_indices(query).peekable();
        if indices.peek().is_none() {
            return;
        }
        let mut starts = vec![0];
        starts.extend(folded.match_indices(' ').map(|(i, _)| i + 1));
        for (i, _) in indices {
            if self.hits.len() == 250 {
                self.truncated = true;
                return;
            }
            let start = starts.partition_point(|&p| p <= i) - 1;
            let end = starts.partition_point(|&p| p < i + query.len());
            self.hits.push(Hit {
                anchor: Anchor {
                    page,
                    range: located.then_some([start as u32, end as u32]),
                },
                snippet: words[start.saturating_sub(4)..(end + 6).min(words.len())]
                    .join(" ")
                    .chars()
                    .take(300)
                    .collect(),
            });
        }
    }
}
