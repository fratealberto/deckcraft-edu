//! # web — plain HTTP(S) requests for the desktop app (D-086)
//!
//! ## What it does
//! [`agent`] builds the one kind of HTTP client Edu uses (the OS's certificate checks, a global
//! timeout, HTTP errors as answers); [`get`] downloads a file up to a size limit. Kroki requests
//! (`render`) and pictures on the web named by an imported lesson use them.
//!
//! ## Libraries used and why
//! `ureq` (already used for Kroki): small, blocking, no async runtime.
//!
//! ## Rust concepts used here
//! - The desktop half and the web half share one signature; the web build answers "unavailable"
//!   (a browser page can't make these requests on its own).

/// An `http://` or `https://` address.
pub fn is_url(text: &str) -> bool {
    text.starts_with("http://") || text.starts_with("https://")
}

#[cfg(not(target_arch = "wasm32"))]
pub use imp::{agent, get};

#[cfg(target_arch = "wasm32")]
/// Downloads need the desktop app.
pub fn get(_: &str, _: u64, _: std::time::Duration) -> Result<Vec<u8>, String> {
    Err("downloads need the desktop app".into())
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use std::time::Duration;

    /// A client that waits at most `timeout` for a whole request and returns HTTP errors as answers.
    pub fn agent(timeout: Duration) -> ureq::Agent {
        let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
        ureq::Agent::config_builder()
            .tls_config(tls)
            .timeout_global(Some(timeout))
            .http_status_as_error(false)
            .user_agent("DeckCraft-Edu")
            .build()
            .new_agent()
    }

    /// The body of `url` when it answers 200 within `timeout` with at most `limit` bytes.
    pub fn get(url: &str, limit: u64, timeout: Duration) -> Result<Vec<u8>, String> {
        if !super::is_url(url) {
            return Err("not an http(s) URL".into());
        }
        let mut response = agent(timeout).get(url).call().map_err(|e| e.to_string())?;
        match response.status().as_u16() {
            200 => response.body_mut().with_config().limit(limit).read_to_vec().map_err(|e| e.to_string()),
            s => Err(format!("HTTP {s}")),
        }
    }
}
