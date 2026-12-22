//! # news — new console output read out by screen readers (AGENTS rule 21)
//!
//! ## What it does
//! A console's output appears away from the keyboard focus, so a screen reader would not notice
//! it. [`announce`] reads out, through the window's live region, the lines a run printed since the
//! last frame (not the lines the user typed, which are echoed back), summarised when there are
//! many, and the prompt of a program that waits for input, once.
//!
//! ## Rust concepts used here
//! - `static SEEN: Mutex<BTreeMap<…>>`: what was read out per run survives between frames and is
//!   shared by the editor's and the show's consoles, which are separate hooks.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use craft::ui::contract::Politeness;
use deckcraft_ui_egui::tl;
use edu_tools::run::{Snapshot, Stream};

/// Per run: lines already read out (counted from the run's start), and the last prompt read out.
static SEEN: Mutex<BTreeMap<u64, (usize, String)>> = Mutex::new(BTreeMap::new());

/// More new lines than this in one frame are summarised.
const MANY: usize = 3;

/// Read out what run `s` printed since the last call for it.
pub(crate) fn announce(ctx: &egui::Context, s: &Snapshot) {
    let mut seen = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
    if seen.len() > 64 {
        seen.clear();
    }
    let (count, prompt) = seen.entry(s.id).or_insert((s.dropped, String::new()));
    let (text, now) = news(*count, s);
    *count = now;
    let waiting = s.prompt.then(|| s.lines.last().map(|(_, t)| t.clone())).flatten().filter(|t| *t != *prompt);
    let mut said: Vec<String> = text.into_iter().collect();
    if let Some(p) = waiting {
        said.push(format!("{} {p}", tl!("The program asks:")));
        *prompt = p;
    }
    if !said.is_empty() {
        craft::ui::runtime::access::announce(ctx, said.join(" "), Politeness::Polite);
    }
}

/// What to read out of `s` after `seen` lines (counted from the run's start), and the new count.
/// Only finished lines count; typed lines are left out.
fn news(seen: usize, s: &Snapshot) -> (Option<String>, usize) {
    let finished = s.lines.len() - s.partial.min(s.lines.len());
    let total = s.dropped + finished;
    let from = seen.max(s.dropped) - s.dropped;
    let fresh: Vec<&str> =
        s.lines[from.min(finished)..finished].iter().filter(|(k, t)| *k != Stream::In && !t.trim().is_empty()).map(|(_, t)| t.as_str()).collect();
    let text = match fresh.as_slice() {
        [] => None,
        few if few.len() <= MANY => Some(few.join("; ")),
        many => Some(format!("{} {}; {} {}", many.len(), tl!("new lines of output"), tl!("the last:"), many[many.len() - 1])),
    };
    (text, total)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn snap(lines: &[(Stream, &str)], dropped: usize, partial: usize) -> Snapshot {
        Snapshot {
            id: 1,
            command: String::new(),
            lines: lines.iter().map(|(k, t)| (*k, t.to_string())).collect(),
            dropped,
            partial,
            state: edu_tools::run::State::Running,
            elapsed: Duration::ZERO,
            stdin: true,
            prompt: false,
        }
    }

    #[test]
    fn only_new_finished_printed_lines_are_read_and_many_are_summarised() {
        let s = snap(&[(Stream::Out, "a"), (Stream::In, "typed"), (Stream::Err, "b"), (Stream::Out, "unfinish")], 0, 1);
        let (text, seen) = news(0, &s);
        assert_eq!((text.as_deref(), seen), (Some("a; b"), 3), "typed and unfinished lines are not read");
        assert_eq!(news(seen, &s).0, None, "nothing twice");
        let lots: Vec<(Stream, &str)> = ["1", "2", "3", "4", "5"].iter().map(|t| (Stream::Out, *t)).collect();
        let (text, _) = news(0, &snap(&lots, 0, 0));
        assert!(text.is_some_and(|t| t.starts_with('5') && t.ends_with('5')), "a summary with the last line");
        let (text, seen) = news(1, &snap(&lots[2..], 10, 0));
        assert_eq!((text.is_some(), seen), (true, 13), "dropped lines shift the count, not the reading");
    }
}
