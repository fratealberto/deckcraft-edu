//! # diff — what a write-back changes in a file, line by line (P2.5)
//!
//! ## What it does
//! [`unified`] compares two texts line by line and returns the changes in the familiar unified
//! form (`@@ -a,n +b,m @@`, then ` `, `-` and `+` lines), with a few lines of context around each
//! change. It is shown before `edu.writeSource` touches a file.
//!
//! ## Libraries used and why
//! None. The `similar` crate was the plan, but its licence could not be checked against the Craft
//! allowlist (AGENTS.md rule 26) and the need is small: a longest-common-subsequence table over the
//! lines between the common head and tail. Past [`MAX_CELLS`] the middle is shown as removed and
//! added in one piece, which is still a correct diff.
//!
//! ## Rust concepts used here
//! - `iter().rev().zip(...)` walks two slices from their ends to find the common tail.
//!
//! ## Upstream touch points
//! None.

/// The largest table (lines × lines) the comparison builds.
const MAX_CELLS: usize = 4_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Same,
    Removed,
    Added,
}

/// The lines of `old` and `new` as an edit script.
fn script<'a>(old: &[&'a str], new: &[&'a str]) -> Vec<(Op, &'a str)> {
    let head = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let tail = old[head..].iter().rev().zip(new[head..].iter().rev()).take_while(|(a, b)| a == b).count();
    let (a, b) = (&old[head..old.len() - tail], &new[head..new.len() - tail]);
    let mut out: Vec<(Op, &str)> = old[..head].iter().map(|l| (Op::Same, *l)).collect();
    if (a.len() + 1) * (b.len() + 1) > MAX_CELLS {
        out.extend(a.iter().map(|l| (Op::Removed, *l)));
        out.extend(b.iter().map(|l| (Op::Added, *l)));
    } else {
        // lcs[i][j]: the longest common subsequence of a[i..] and b[j..].
        let w = b.len() + 1;
        let mut lcs = vec![0u32; (a.len() + 1) * w];
        for i in (0..a.len()).rev() {
            for j in (0..b.len()).rev() {
                lcs[i * w + j] = if a[i] == b[j] { lcs[(i + 1) * w + j + 1] + 1 } else { lcs[(i + 1) * w + j].max(lcs[i * w + j + 1]) };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < a.len() || j < b.len() {
            if i < a.len() && j < b.len() && a[i] == b[j] {
                out.push((Op::Same, a[i]));
                (i, j) = (i + 1, j + 1);
            } else if i < a.len() && (j == b.len() || lcs[(i + 1) * w + j] >= lcs[i * w + j + 1]) {
                // Removed lines before added ones, as diffs are read.
                out.push((Op::Removed, a[i]));
                i += 1;
            } else {
                out.push((Op::Added, b[j]));
                j += 1;
            }
        }
    }
    out.extend(old[old.len() - tail..].iter().map(|l| (Op::Same, *l)));
    out
}

/// The changes from `old` to `new` in unified form with `context` lines around each; empty when
/// the texts have the same lines.
pub fn unified(old: &str, new: &str, context: usize) -> String {
    let (a, b): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let ops = script(&a, &b);
    let changed: Vec<usize> = ops.iter().enumerate().filter(|(_, (op, _))| *op != Op::Same).map(|(i, _)| i).collect();
    let mut out = String::new();
    let mut k = 0;
    while k < changed.len() {
        // A hunk: changes closer than twice the context share one.
        let start = changed[k].saturating_sub(context);
        let mut last = changed[k];
        while k + 1 < changed.len() && changed[k + 1] <= last + 2 * context + 1 {
            k += 1;
            last = changed[k];
        }
        let end = (last + context + 1).min(ops.len());
        let before = &ops[..start];
        let (old_at, new_at) = (before.iter().filter(|(op, _)| *op != Op::Added).count(), before.iter().filter(|(op, _)| *op != Op::Removed).count());
        let hunk = &ops[start..end];
        let old_n = hunk.iter().filter(|(op, _)| *op != Op::Added).count();
        let new_n = hunk.iter().filter(|(op, _)| *op != Op::Removed).count();
        out.push_str(&format!("@@ -{},{old_n} +{},{new_n} @@\n", old_at + 1, new_at + 1));
        for (op, line) in hunk {
            out.push(match op {
                Op::Same => ' ',
                Op::Removed => '-',
                Op::Added => '+',
            });
            out.push_str(line);
            out.push('\n');
        }
        k += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `new` rebuilt from `old` and the diff's lines, to check the diff says everything.
    fn apply(old: &str, diff: &str) -> String {
        let old: Vec<&str> = old.lines().collect();
        let mut out = Vec::new();
        let mut at = 0;
        for line in diff.lines() {
            if let Some(header) = line.strip_prefix("@@ -") {
                let start: usize = header.split(',').next().unwrap().parse().unwrap();
                out.extend_from_slice(&old[at..start - 1]);
                at = start - 1;
            } else if let Some(l) = line.strip_prefix('+') {
                out.push(l);
            } else if let Some(l) = line.strip_prefix(' ') {
                out.push(l);
                at += 1;
            } else {
                at += 1;
            }
        }
        out.extend_from_slice(&old[at..]);
        out.join("\n")
    }

    #[test]
    fn a_diff_shows_only_the_changes_with_their_context_and_rebuilds_the_new_text() {
        let old: String = (1..=30).map(|i| format!("line {i}\n")).collect();
        let new = old.replace("line 5\n", "line five\n").replace("line 25\n", "").replace("line 30\n", "line 30\nline 31\n");
        let diff = unified(&old, &new, 2);
        assert_eq!(diff.matches("@@").count(), 6, "three hunks, more than twice the context apart: {diff}");
        assert!(diff.contains("-line 5\n+line five\n") && diff.contains("-line 25\n") && diff.contains("+line 31\n"));
        assert!(!diff.contains("line 15"), "unchanged lines far from a change are left out");
        assert_eq!(apply(&old, &diff), new.trim_end());
        assert!(unified(&old, &old, 3).is_empty());
    }

    #[test]
    fn a_huge_change_is_still_a_correct_diff() {
        let old: String = (0..3000).map(|i| format!("a{i}\n")).collect();
        let new: String = (0..3000).map(|i| format!("b{i}\n")).collect();
        let diff = unified(&old, &new, 3);
        assert_eq!(apply(&old, &diff), new.trim_end());
    }
}
