//! # link — a folder or file of a course seen from inside a deck's folder (D-105)
//!
//! ## What it does
//! [`make`] puts a link at `to` that shows `from`, so a lesson's demos find their media and
//! example files without copying them: a symbolic link on Linux, macOS and WSL; on Windows a
//! symbolic link when the system allows it (Developer Mode or an administrator), else, for a
//! folder, a directory junction (`mklink /J`, which needs no rights). Nothing is made when
//! something is at `to` already. The caller copies instead when no link can be made.
//!
//! Windows programs cannot follow a Linux link: a Windows Python started from WSL does not see
//! through it, so a lesson for Windows Python keeps copies (FORMATS §9).
//!
//! ## Rust concepts used here
//! - `#[cfg(unix)]` / `#[cfg(windows)]` pick the system call at compile time; the web build gets
//!   an answer that says links are not available.
//!
//! ## Upstream touch points
//! None.

use std::io;
use std::path::Path;

/// What [`make`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Made {
    /// A link was made.
    Linked,
    /// Something is at `to` already; it is kept.
    Kept,
}

/// Make `to` show `from` (a folder or a file), creating `to`'s folder first.
pub fn make(from: &Path, to: &Path) -> io::Result<Made> {
    // `symlink_metadata` sees a link itself, even a broken one.
    if to.symlink_metadata().is_ok() {
        return Ok(Made::Kept);
    }
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    system(from, to).map(|()| Made::Linked)
}

#[cfg(unix)]
fn system(from: &Path, to: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(from, to)
}

#[cfg(windows)]
fn system(from: &Path, to: &Path) -> io::Result<()> {
    let link = if from.is_dir() { std::os::windows::fs::symlink_dir(from, to) } else { std::os::windows::fs::symlink_file(from, to) };
    match link {
        Ok(()) => Ok(()),
        Err(_) if from.is_dir() => junction(from, to),
        Err(e) => Err(e),
    }
}

/// A directory junction through `cmd`'s `mklink /J`, the one way without rights or extra code.
#[cfg(windows)]
fn junction(from: &Path, to: &Path) -> io::Result<()> {
    let out = std::process::Command::new("cmd").arg("/C").arg("mklink").arg("/J").arg(to).arg(from).output()?;
    if out.status.success() { Ok(()) } else { Err(io::Error::other(String::from_utf8_lossy(&out.stderr).trim().to_string())) }
}

#[cfg(not(any(unix, windows)))]
fn system(_from: &Path, _to: &Path) -> io::Result<()> {
    Err(io::Error::other("links are not available here"))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_link_shows_the_folder_and_what_is_there_already_is_kept() {
        let dir = std::env::temp_dir().join(format!("edu-link-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let from = dir.join("course/media");
        std::fs::create_dir_all(&from).unwrap();
        std::fs::write(from.join("clip.txt"), "frame").unwrap();
        let to = dir.join("library/lesson/media");
        assert_eq!(make(&from, &to).unwrap(), Made::Linked);
        assert_eq!(std::fs::read_to_string(to.join("clip.txt")).unwrap(), "frame");
        assert_eq!(make(&from, &to).unwrap(), Made::Kept);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
