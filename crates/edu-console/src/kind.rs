//! # kind — the `edu.console` payload (FORMATS.md §1, version 1)
//!
//! ## What it does
//! [`ConsoleData`] names the code block it runs (`source`), the runner and environment used, and
//! keeps the last run's output and status, so the deck shows them without running anything
//! (C5). [`fallback`] draws them like a terminal: a window on the output at the shape's size,
//! showing its last lines, stderr in red, typed input in green, the status line last.
//!
//! ## Libraries used and why
//! `serde`; `edu-core` text pictures (the same as code blocks).
//!
//! ## Rust concepts used here
//! `#[serde(rename = "s")]` keeps the stored keys short: the output travels in the shape's tags.

use edu_core::Error;
use edu_core::element::Envelope;
use edu_core::fallback::{self, Fallback, Rgb, Span, TextBlock, TextStyle};
use edu_core::registry::ExtensionKind;
use edu_core::settings::Context;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const KIND: &str = "edu.console";
pub const VERSION: u32 = 1;
/// Output lines kept in the element (the run itself keeps more while it lasts).
pub const MAX_LINES: usize = 300;
/// Output bytes kept in the element.
pub const MAX_BYTES: usize = 64 * 1024;
pub const DEFAULT_SIZE_PT: f64 = 12.0;
pub const DEFAULT_FONT: &str = "Courier New";

/// The console's colours: a terminal look that reads the same on every slide.
pub const BACKGROUND: Rgb = [0x1e, 0x1f, 0x24];
pub const TEXT: Rgb = [0xe6, 0xe6, 0xe6];
pub const ERROR: Rgb = [0xff, 0x8a, 0x80];
pub const INPUT: Rgb = [0x9c, 0xe0, 0x9c];
pub const INFO: Rgb = [0x9a, 0xa4, 0xb4];

/// One stored line.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    /// `out`, `err`, `in` (typed) or `info` (the command, diagnostics).
    #[serde(rename = "s")]
    pub stream: String,
    #[serde(rename = "t")]
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ConsoleData {
    /// Shape id of the `edu.code` block it runs.
    pub source: u32,
    /// The `tools.toml` runner (empty: chosen by the block's language).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub runner: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env: Option<String>,
    /// The last run's output.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub output: Vec<Line>,
    /// The last run's status line (`exit 0 · 0.4 s`…).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_pt: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    /// The line of the code where the last run failed (from its traceback), and the hash of the
    /// code that ran (`edu_code::file::hash`): the line is marked only while the code is the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_line: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code_hash: Option<String>,
    /// The window's size in points (the shape's), so text is never stretched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<[f64; 2]>,
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

impl ConsoleData {
    /// Keep the last [`MAX_LINES`] lines and at most [`MAX_BYTES`].
    pub fn trim(&mut self) {
        let mut bytes = 0;
        let keep = self.output.iter().rev().take(MAX_LINES).take_while(|l| {
            bytes += l.text.len();
            bytes <= MAX_BYTES
        });
        let n = keep.count();
        let cut = self.output.len() - n;
        self.output.drain(..cut);
    }

    pub fn check(&self) -> Result<(), Error> {
        if self.output.len() > MAX_LINES || self.output.iter().map(|l| l.text.len()).sum::<usize>() > MAX_BYTES {
            return Err(Error::Invalid("the console keeps too much output".into()));
        }
        if let Some(s) = self.size_pt
            && !(4.0..=96.0).contains(&s)
        {
            return Err(Error::Invalid("the console's size must be 4–96 pt".into()));
        }
        Ok(())
    }
}

fn color(stream: &str) -> Rgb {
    match stream {
        "err" => ERROR,
        "in" => INPUT,
        "info" => INFO,
        _ => TEXT,
    }
}

/// The pictures of `data`: its last lines in its window (or all of them without one).
pub fn fallback(data: &ConsoleData) -> Result<Fallback, Error> {
    data.check()?;
    let size_pt = data.size_pt.unwrap_or(DEFAULT_SIZE_PT);
    let style = TextStyle {
        family: data.font.clone().unwrap_or_else(|| DEFAULT_FONT.into()),
        size_pt,
        line_height: 1.2,
        padding_pt: size_pt * 0.5,
        background: Some(BACKGROUND),
    };
    let mut lines: Vec<Vec<Span>> = data.output.iter().map(|l| vec![Span { text: l.text.clone(), color: color(&l.stream) }]).collect();
    if !data.status.is_empty() {
        lines.push(vec![Span { text: data.status.clone(), color: INFO }]);
    }
    if lines.is_empty() {
        lines.push(vec![Span { text: "Run the code to see its output here".into(), color: INFO }]);
    }
    // The last lines that fit, as a terminal scrolls.
    let fit = data.view.map_or(lines.len(), |[_, h]| (((h - 2.0 * style.padding_pt) / (size_pt * style.line_height)).floor().max(1.0)) as usize);
    let first = lines.len().saturating_sub(fit);
    let block = TextBlock {
        lines: &lines,
        style: &style,
        size: data.view.map(|[w, h]| (w, h)),
        first_line: first,
        numbers: None,
        bands: &[],
        band: BACKGROUND,
        wrap: true,
    };
    fallback::text_block(&block)
}

pub struct ConsoleKind;

impl ExtensionKind for ConsoleKind {
    fn kind(&self) -> &'static str {
        KIND
    }
    fn version(&self) -> u32 {
        VERSION
    }
    fn fit(&self, mut envelope: Envelope, w: f64, h: f64) -> Result<Envelope, Error> {
        let mut data: ConsoleData = serde_json::from_value(envelope.data)?;
        data.view = Some([w, h]);
        envelope.data = serde_json::to_value(data)?;
        Ok(envelope)
    }
    fn fallback(&self, envelope: &Envelope, _cx: &Context) -> Result<Fallback, Error> {
        fallback(&serde_json::from_value(envelope.data.clone())?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(s: &str, t: &str) -> Line {
        Line { stream: s.into(), text: t.into() }
    }

    #[test]
    fn a_window_shows_the_last_lines_at_its_size() {
        let mut data = ConsoleData {
            output: (0..100).map(|i| line("out", &format!("line {i}"))).collect(),
            view: Some([300.0, 100.0]),
            ..ConsoleData::default()
        };
        data.status = "exit 0".into();
        let f = fallback(&data).unwrap();
        assert_eq!((f.width_pt, f.height_pt), (300.0, 100.0));
        let svg = String::from_utf8(f.svg).unwrap();
        assert!(!svg.is_empty());
        let empty = fallback(&ConsoleData::default()).unwrap();
        assert!(empty.width_pt > 0.0);
    }

    #[test]
    fn trimming_keeps_the_newest_output_within_the_limits() {
        let mut data = ConsoleData { output: (0..1000).map(|i| line("out", &format!("{i}"))).collect(), ..ConsoleData::default() };
        data.trim();
        assert_eq!(data.output.len(), MAX_LINES);
        assert_eq!(data.output.last().map(|l| l.text.as_str()), Some("999"));
        let mut big = ConsoleData { output: (0..10).map(|_| line("err", &"x".repeat(20_000))).collect(), ..ConsoleData::default() };
        big.trim();
        assert!(big.check().is_ok() && !big.output.is_empty());
    }
}
