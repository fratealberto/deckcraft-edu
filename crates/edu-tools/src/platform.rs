//! # platform — where the app runs and where a tool runs (F4b, D-013, D-026)
//!
//! ## What it does
//! [`host`] tells Linux, WSL (with its distribution name), Windows, macOS and the web apart.
//! [`to_windows`] and [`to_wsl`] translate paths between the two sides of WSL the way
//! `wslpath` does, without starting it: `/mnt/c/x` ↔ `C:\x`, any other Linux path ↔
//! `\\wsl.localhost\<distro>\…`.
//!
//! ## Libraries used and why
//! None.
//!
//! ## Rust concepts used here
//! - `#[serde(rename_all = "lowercase")]` reads `"windows"` from TOML into `Platform::Windows`.

use serde::{Deserialize, Serialize};

/// The system a tool runs on (`platform` in `tools.toml`).
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    #[default]
    Linux,
    Windows,
}

/// Where the app runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Host {
    Linux,
    /// Linux inside WSL, which can start Windows programs.
    Wsl {
        distro: String,
    },
    Windows,
    Mac,
    /// The browser: no programs at all.
    Web,
}

impl Host {
    /// Whether a tool for `platform` can start from here: from Windows a Linux tool starts in
    /// WSL through `wsl.exe` (D-095), from WSL a Windows tool through interop.
    pub fn runs(&self, platform: Platform) -> bool {
        matches!(
            (self, platform),
            (Host::Linux | Host::Wsl { .. } | Host::Mac | Host::Windows, Platform::Linux) | (Host::Wsl { .. } | Host::Windows, Platform::Windows)
        )
    }
}

/// The host of this process.
pub fn host() -> Host {
    if cfg!(target_arch = "wasm32") {
        Host::Web
    } else if cfg!(windows) {
        Host::Windows
    } else if cfg!(target_os = "macos") {
        Host::Mac
    } else {
        // WSL sets WSL_DISTRO_NAME in every process it starts.
        match std::env::var("WSL_DISTRO_NAME") {
            Ok(distro) if !distro.is_empty() => Host::Wsl { distro },
            _ => Host::Linux,
        }
    }
}

/// A WSL path as Windows sees it.
pub fn to_windows(path: &str, distro: &str) -> String {
    let bytes = path.as_bytes();
    // /mnt/<drive letter>[/rest]
    if let Some(rest) = path.strip_prefix("/mnt/")
        && let Some(&letter) = bytes.get(5)
        && letter.is_ascii_alphabetic()
        && (rest.len() == 1 || rest.as_bytes().get(1) == Some(&b'/'))
    {
        let tail = rest.get(2..).unwrap_or("").replace('/', "\\");
        return format!("{}:\\{tail}", letter.to_ascii_uppercase() as char);
    }
    if path.starts_with('/') {
        return format!("\\\\wsl.localhost\\{distro}{}", path.replace('/', "\\"));
    }
    // Relative paths only change their separators.
    path.replace('/', "\\")
}

/// A Windows path as WSL sees it; `None` for a path of another distribution or a share.
pub fn to_wsl(path: &str) -> Option<String> {
    let bytes = path.as_bytes();
    if let (Some(letter), Some(b':')) = (bytes.first(), bytes.get(1))
        && letter.is_ascii_alphabetic()
    {
        let tail = path.get(2..).unwrap_or("").replace('\\', "/");
        let tail = tail.trim_start_matches('/');
        return Some(format!("/mnt/{}/{tail}", letter.to_ascii_lowercase() as char).trim_end_matches('/').to_string());
    }
    for prefix in ["\\\\wsl.localhost\\", "\\\\wsl$\\"] {
        if let Some(rest) = path.strip_prefix(prefix) {
            let (_, inner) = rest.split_once('\\').unwrap_or((rest, ""));
            return Some(format!("/{}", inner.replace('\\', "/")));
        }
    }
    if path.starts_with('\\') { None } else { Some(path.replace('\\', "/")) }
}

/// Whether `path` names a Windows file (`C:\…`, `\\server\…`).
pub fn is_windows_path(path: &str) -> bool {
    let b = path.as_bytes();
    (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':') || path.starts_with("\\\\")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_cross_wsl_both_ways() {
        assert_eq!(to_windows("/mnt/c/Users/me/a.py", "Ubuntu"), "C:\\Users\\me\\a.py");
        assert_eq!(to_windows("/mnt/d", "Ubuntu"), "D:\\");
        assert_eq!(to_windows("/home/me/l/a.py", "Ubuntu"), "\\\\wsl.localhost\\Ubuntu\\home\\me\\l\\a.py");
        assert_eq!(to_windows("/mnt/wsl/x", "U"), "\\\\wsl.localhost\\U\\mnt\\wsl\\x", "not a drive letter");
        assert_eq!(to_windows("src/a.py", "U"), "src\\a.py");
        for p in ["/mnt/c/Users/me/a.py", "/home/me/l/a.py"] {
            assert_eq!(to_wsl(&to_windows(p, "Ubuntu")).as_deref(), Some(p));
        }
        assert_eq!(to_wsl("\\\\server\\share"), None);
    }

    #[test]
    fn hosts_know_which_tools_they_start() {
        let wsl = Host::Wsl { distro: "U".into() };
        assert!(wsl.runs(Platform::Windows) && wsl.runs(Platform::Linux));
        assert!(!Host::Linux.runs(Platform::Windows));
        assert!(!Host::Web.runs(Platform::Linux));
    }
}
