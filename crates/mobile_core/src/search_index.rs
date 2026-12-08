use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SearchDoc {
    pub id: String,
    pub title: String,
    pub body: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct SearchHit {
    pub id: String,
    pub title: String,
    pub score: f64,
    pub matched_terms: u32,
}

#[derive(Default)]
pub struct SearchIndex {
    docs: HashMap<String, SearchDoc>,
    order: Vec<String>,
    max_docs: usize,
}

impl SearchIndex {
    pub fn with_capacity(max_docs: usize) -> Self {
        Self {
            docs: HashMap::new(),
            order: Vec::new(),
            max_docs: max_docs.max(16),
        }
    }

    pub fn upsert_many(&mut self, docs: Vec<SearchDoc>) -> u32 {
        let mut count = 0u32;
        for doc in docs {
            if doc.id.trim().is_empty() {
                continue;
            }
            if !self.docs.contains_key(&doc.id) && self.docs.len() >= self.max_docs {
                if let Some(evicted) = self.order.first().cloned() {
                    self.order.remove(0);
                    self.docs.remove(&evicted);
                }
            }
            if let Some(pos) = self.order.iter().position(|x| x == &doc.id) {
                self.order.remove(pos);
            }
            self.order.push(doc.id.clone());
            self.docs.insert(doc.id.clone(), doc);
            count += 1;
        }
        count
    }

    pub fn len(&self) -> u32 {
        self.docs.len() as u32
    }

    pub fn query(&self, raw_query: &str, limit: u32) -> Vec<SearchHit> {
        let terms: Vec<String> = raw_query
            .split(|c: char| !c.is_alphanumeric())
            .map(|t| t.trim().to_ascii_lowercase())
            .filter(|t| !t.is_empty())
            .collect();
        if terms.is_empty() || limit == 0 {
            return Vec::new();
        }

        let mut hits: Vec<SearchHit> = Vec::new();
        for doc in self.docs.values() {
            let title_l = doc.title.to_ascii_lowercase();
            let body_l = doc.body.to_ascii_lowercase();
            let tags_l: Vec<String> = doc.tags.iter().map(|t| t.to_ascii_lowercase()).collect();

            let mut score = 0.0f64;
            let mut matched = 0u32;
            for term in &terms {
                let mut hit = false;
                if title_l == *term {
                    score += 12.0;
                    hit = true;
                } else if title_l.contains(term) {
                    score += 6.0;
                    hit = true;
                }
                if tags_l.iter().any(|tg| tg == term || tg.contains(term)) {
                    score += 4.5;
                    hit = true;
                }
                if body_l.contains(term) {
                    score += 2.0;
                    hit = true;
                }
                if hit {
                    matched += 1;
                }
            }
            if matched > 0 {
                if matched == terms.len() as u32 {
                    score *= 1.5;
                }
                hits.push(SearchHit {
                    id: doc.id.clone(),
                    title: doc.title.clone(),
                    score: (score * 100.0).round() / 100.0,
                    matched_terms: matched,
                });
            }
        }

        hits.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.id.cmp(&b.id))
        });
        hits.truncate(limit as usize);
        hits
    }
}
