//! # search — find entries by name or summary
//!
//! Every word of the query must appear in the entry's id or summary (case-insensitive). Results
//! come best first: the whole id, then the last part of the id (`GaussianBlur` in
//! `cv2.GaussianBlur`), then a last part that starts with the word, then a word inside the id,
//! and last a word only in the summary; ties keep the manifest's order.
//!
//! Rust note: `sort_by_key` with a tuple key sorts by its first field, then the next; `sort_by_key`
//! is stable, so equal keys keep their order.

use crate::bundle::Entry;

/// Up to `limit` entries matching `query`, best first.
pub fn search<'a>(entries: &'a [Entry], query: &str, limit: usize) -> Vec<&'a Entry> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let Some(first) = words.first() else { return vec![] };
    let mut hits: Vec<(u8, &Entry)> = entries
        .iter()
        .filter_map(|e| {
            let id = e.id.to_lowercase();
            let summary = e.summary.to_lowercase();
            if !words.iter().all(|w| id.contains(w.as_str()) || summary.contains(w.as_str())) {
                return None;
            }
            let last = id.rsplit(['.', ':']).next().unwrap_or(&id).to_string();
            let rank = if words.len() == 1 && id == *first {
                0
            } else if last == *first {
                1
            } else if last.starts_with(first.as_str()) {
                2
            } else if id.contains(first.as_str()) {
                3
            } else {
                4
            };
            Some((rank, e))
        })
        .collect();
    hits.sort_by_key(|(rank, _)| *rank);
    hits.into_iter().take(limit).map(|(_, e)| e).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, summary: &str) -> Entry {
        Entry { id: id.into(), summary: summary.into(), ..Entry::default() }
    }

    #[test]
    fn exact_names_come_before_prefixes_and_summary_matches() {
        let entries = [entry("m.blurry", ""), entry("m.helper", "uses a blur"), entry("m.blur", "Blurs."), entry("m.Box", "box blur filter")];
        let ids: Vec<&str> = search(&entries, "blur", 10).iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["m.blur", "m.blurry", "m.helper", "m.Box"]);
        let ids: Vec<&str> = search(&entries, "box filter", 10).iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["m.Box"], "every word must match");
        assert!(search(&entries, "  ", 10).is_empty());
    }
}
