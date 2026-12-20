//! # render — diagram source to SVG through the user's renderers (F7b, D-017)
//!
//! ## What it does
//! [`render`] sends diagram source to a renderer from `tools.toml`: each Kroki URL in turn
//! (`POST <url>/<language>/svg`, the first that answers wins), or a local program that reads the
//! source on stdin and writes SVG to stdout (`{language}` in its arguments is replaced). Every
//! wait has a timeout and every answer a size limit. Mermaid is asked for plain SVG labels
//! (`html-labels: false`), because HTML labels (`foreignObject`) can't be drawn on a slide.
//!
//! ## Libraries used and why
//! `ureq` for HTTP; `std::process` for programs (an argument list, never a shell).
//!
//! ## Rust concepts used here
//! - A program's stdin and stdout are written and read on their own threads, so a renderer that
//!   fills its output pipe before reading all of its input cannot deadlock us; the main thread
//!   polls `try_wait` and kills the program at the deadline.

use crate::Error;
use crate::config::Renderer;

/// The largest SVG accepted, in bytes.
pub const MAX_SVG: usize = 8 << 20;
/// Seconds a renderer gets when `timeout_s` is not set.
#[cfg(not(target_arch = "wasm32"))]
const DEFAULT_TIMEOUT_S: u64 = 20;

/// An SVG and where it came from (a URL or a program name).
#[derive(Clone, Debug, PartialEq)]
pub struct Rendered {
    pub svg: String,
    pub by: String,
}

/// A diagram language name: lower-case letters, digits, `-` and `_` (it goes into a URL path).
pub fn valid_language(language: &str) -> bool {
    (1..=32).contains(&language.len()) && language.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// `text` in `language` as SVG, drawn by `renderer`.
pub fn render(renderer: &Renderer, language: &str, text: &str) -> Result<Rendered, Error> {
    if !valid_language(language) {
        return Err(Error::Render(format!("`{language}` is not a diagram language name (letters, digits, - and _)")));
    }
    imp::render(renderer, language, text)
}

/// `body` from its `<svg` element on, when it is an SVG document: the XML declaration, comments
/// and document type before it are dropped (a picture needs none of them, and an external DTD
/// is refused by the SVG reader).
#[cfg(not(target_arch = "wasm32"))]
fn svg_part(body: &str) -> Option<&str> {
    if body.len() > MAX_SVG {
        return None;
    }
    let at = body.get(..body.len().min(8192))?.find("<svg")?;
    body.get(at..)
}

#[cfg(target_arch = "wasm32")]
mod imp {
    use super::{Error, Rendered, Renderer};

    pub(super) fn render(_: &Renderer, _: &str, _: &str) -> Result<Rendered, Error> {
        Err(Error::Unavailable)
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use std::io::{Read as _, Write as _};
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    use super::{DEFAULT_TIMEOUT_S, Error, MAX_SVG, Rendered, Renderer, svg_part};

    pub(super) fn render(renderer: &Renderer, language: &str, text: &str) -> Result<Rendered, Error> {
        let timeout = Duration::from_secs(renderer.timeout_s.unwrap_or(DEFAULT_TIMEOUT_S).clamp(1, 600));
        if !renderer.urls.is_empty() {
            let mut failures = Vec::new();
            for url in &renderer.urls {
                match kroki(url, renderer, language, text, timeout) {
                    Ok(svg) => return Ok(Rendered { svg, by: url.clone() }),
                    Err(why) => failures.push(format!("{url}: {why}")),
                }
            }
            return Err(Error::Render(format!("no Kroki server rendered the diagram ({})", failures.join("; "))));
        }
        let Some(cmd) = &renderer.cmd else {
            return Err(Error::Config("a renderer needs `urls` or `cmd`".into()));
        };
        let args: Vec<String> = renderer.args.iter().map(|a| a.replace("{language}", language)).collect();
        let svg = program(cmd, &args, text, timeout).map_err(|why| Error::Render(format!("{cmd}: {why}")))?;
        Ok(Rendered { svg, by: cmd.clone() })
    }

    fn kroki(url: &str, renderer: &Renderer, language: &str, text: &str, timeout: Duration) -> Result<String, String> {
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err("not an http(s) URL".into());
        }
        let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
        let agent = ureq::Agent::config_builder()
            .tls_config(tls)
            .timeout_global(Some(timeout))
            .http_status_as_error(false)
            .user_agent("DeckCraft-Edu")
            .build()
            .new_agent();
        let mut request = agent.post(format!("{}/{language}/svg", url.trim_end_matches('/'))).header("Content-Type", "text/plain");
        let mut options = renderer.options.clone();
        if language == "mermaid" {
            options.entry("html-labels".into()).or_insert_with(|| "false".into());
        }
        for (name, value) in &options {
            request = request.header(format!("Kroki-Diagram-Options-{name}"), value);
        }
        let mut response = request.send(text).map_err(|e| e.to_string())?;
        let status = response.status().as_u16();
        let body = response.body_mut().with_config().limit(MAX_SVG as u64).read_to_string().map_err(|e| e.to_string())?;
        match status {
            200 => svg_part(&body).map(str::to_string).ok_or_else(|| "the answer is not an SVG".into()),
            s => Err(format!("HTTP {s}: {}", first_line(&body))),
        }
    }

    fn first_line(text: &str) -> String {
        text.lines().find(|l| !l.trim().is_empty()).unwrap_or("").chars().take(200).collect()
    }

    /// Run `cmd args`, feed it `text`, and return its stdout when it exits successfully in time.
    fn program(cmd: &str, args: &[String], text: &str, timeout: Duration) -> Result<String, String> {
        let mut child = Command::new(cmd)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("can't start it ({e})"))?;
        let (Some(mut stdin), Some(stdout), Some(stderr)) = (child.stdin.take(), child.stdout.take(), child.stderr.take()) else {
            let _ = child.kill();
            return Err("no pipes to the program".into());
        };
        let input = text.to_string();
        // A program that stops reading early closes the pipe: that is its business, not an error.
        let writer = std::thread::spawn(move || {
            let _ = stdin.write_all(input.as_bytes());
        });
        let read = |pipe: Box<dyn std::io::Read + Send>, limit: usize| {
            std::thread::spawn(move || {
                let mut out = Vec::new();
                let _ = pipe.take(limit as u64 + 1).read_to_end(&mut out);
                out
            })
        };
        let out = read(Box::new(stdout), MAX_SVG);
        let err = read(Box::new(stderr), 64 * 1024);
        let start = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if start.elapsed() >= timeout => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("no answer in {} s", timeout.as_secs()));
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(15)),
                Err(e) => return Err(e.to_string()),
            }
        };
        let _ = writer.join();
        let out = out.join().unwrap_or_default();
        let err = String::from_utf8_lossy(&err.join().unwrap_or_default()).into_owned();
        if !status.success() {
            return Err(format!("it failed ({status}): {}", first_line(&err)));
        }
        if out.len() > MAX_SVG {
            return Err("its SVG is larger than 8 MiB".into());
        }
        let svg = String::from_utf8(out).map_err(|_| "its output is not UTF-8 text".to_string())?;
        svg_part(&svg).map(str::to_string).ok_or_else(|| "its output is not an SVG".into())
    }

    #[cfg(all(test, unix))]
    mod tests {
        use super::*;

        fn cli(cmd: &str, args: &[&str]) -> Renderer {
            Renderer { cmd: Some(cmd.into()), args: args.iter().map(|a| a.to_string()).collect(), timeout_s: Some(2), ..Default::default() }
        }

        #[test]
        fn a_program_turns_stdin_into_svg() {
            let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\"/>";
            let r = super::super::render(&cli("cat", &[]), "graphviz", svg).unwrap();
            assert_eq!((r.svg.as_str(), r.by.as_str()), (svg, "cat"));
        }

        #[test]
        fn the_prolog_before_the_svg_element_is_dropped() {
            let doc = "<?xml version=\"1.0\"?>\n<!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.1//EN\" \"x.dtd\">\n<!-- c -->\n<svg/>";
            assert_eq!(super::super::render(&cli("cat", &[]), "graphviz", doc).unwrap().svg, "<svg/>");
        }

        #[test]
        fn failures_timeouts_and_non_svg_output_are_errors() {
            let svg = "<svg/>";
            assert!(super::super::render(&cli("false", &[]), "dot", svg).is_err());
            assert!(super::super::render(&cli("sleep", &["10"]), "dot", svg).unwrap_err().to_string().contains("no answer"));
            assert!(super::super::render(&cli("echo", &["hello"]), "dot", svg).unwrap_err().to_string().contains("not an SVG"));
            assert!(super::super::render(&cli("/nonexistent/renderer", &[]), "dot", svg).unwrap_err().to_string().contains("can't start"));
            assert!(super::super::render(&cli("cat", &[]), "../x", svg).is_err(), "a language goes into a URL path");
        }

        #[test]
        fn kroki_urls_that_are_not_http_are_refused_without_a_request() {
            let r = Renderer { urls: vec!["file:///etc/passwd".into()], ..Default::default() };
            assert!(super::super::render(&r, "graphviz", "digraph{}").unwrap_err().to_string().contains("not an http"));
        }
    }
}
