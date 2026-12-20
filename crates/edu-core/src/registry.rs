//! # registry — the Edu element kinds known to this process
//!
//! ## What it does
//! Each kind crate (`edu-code`, later `edu-markdown`…) implements [`ExtensionKind`] for its kind
//! and registers it once at start-up ([`register`]). Generic code then finds the kind of any
//! element it meets ([`get`]), brings an old payload up to date ([`ExtensionKind::migrate`]) and
//! rebuilds its fallback picture ([`ExtensionKind::fallback`]) without knowing the kind.
//!
//! ## Libraries used and why
//! Only `std`: a `RwLock` around a `Vec` is enough for a handful of kinds.
//!
//! ## Rust concepts used here
//! - Trait objects: the registry stores `&'static dyn ExtensionKind`, so crates registered later
//!   plug in their own types. `'static` fits because a kind is a unit struct in a `static`.
//! - `Send + Sync` on the trait: the registry is shared by every thread.
//! - `RwLock` in a `static`: many readers, rare writers; a poisoned lock (a panic while held) is
//!   recovered with `into_inner`, as upstream does, instead of panicking again.
//!
//! ## Upstream touch points
//! None.

use std::sync::RwLock;

use crate::Error;
use crate::element::Envelope;
use crate::fallback::Fallback;

/// One kind of Edu element (`edu.code`, `edu.markdown`…).
pub trait ExtensionKind: Send + Sync {
    /// The id stored in `EDU_KIND`, e.g. `edu.code`.
    fn kind(&self) -> &'static str;
    /// The current version of this kind's payload schema.
    fn version(&self) -> u32;
    /// Bring `envelope` to [`Self::version`]. The default accepts only the current version; a kind
    /// whose schema changes overrides it.
    fn migrate(&self, envelope: Envelope) -> Result<Envelope, Error> {
        if envelope.version == self.version() {
            Ok(envelope)
        } else {
            Err(Error::UnsupportedVersion { kind: envelope.kind, found: envelope.version, current: self.version() })
        }
    }
    /// `envelope` adapted to a shape of `w`×`h` points. A kind whose picture is a window on its
    /// content (`edu.code`) stores the size, so the picture is redrawn instead of stretched; the
    /// default keeps the envelope (the picture is scaled with its shape). Must return the envelope
    /// unchanged when it already fits, so [`crate::repair::scan`] can tell a resized shape.
    fn fit(&self, envelope: Envelope, _w: f64, _h: f64) -> Result<Envelope, Error> {
        Ok(envelope)
    }
    /// The static picture of `envelope` (current version), used wherever the element is not live,
    /// drawn with the deck's presets and theme colours (`cx`).
    fn fallback(&self, envelope: &Envelope, cx: &crate::settings::Context) -> Result<Fallback, Error>;
}

static KINDS: RwLock<Vec<&'static dyn ExtensionKind>> = RwLock::new(Vec::new());

/// Make `kind` known. Registering the same kind id again replaces the earlier one.
pub fn register(kind: &'static dyn ExtensionKind) {
    let mut kinds = KINDS.write().unwrap_or_else(std::sync::PoisonError::into_inner);
    kinds.retain(|k| k.kind() != kind.kind());
    kinds.push(kind);
}

/// The registered kind with id `kind`.
pub fn get(kind: &str) -> Result<&'static dyn ExtensionKind, Error> {
    let kinds = KINDS.read().unwrap_or_else(std::sync::PoisonError::into_inner);
    kinds.iter().copied().find(|k| k.kind() == kind).ok_or_else(|| Error::UnknownKind(kind.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Probe(&'static str, u32);

    impl ExtensionKind for Probe {
        fn kind(&self) -> &'static str {
            self.0
        }
        fn version(&self) -> u32 {
            self.1
        }
        fn fallback(&self, _: &Envelope, _: &crate::settings::Context) -> Result<Fallback, Error> {
            Err(Error::Fallback("probe".into()))
        }
    }

    static OLD: Probe = Probe("test.registry", 1);
    static NEW: Probe = Probe("test.registry", 2);

    #[test]
    fn a_registered_kind_is_found_and_re_registering_replaces_it() {
        assert!(matches!(get("test.unknown"), Err(Error::UnknownKind(_))));
        register(&OLD);
        register(&NEW);
        assert_eq!(get("test.registry").map(|k| k.version()).ok(), Some(2));
    }

    #[test]
    fn the_default_migration_accepts_only_the_current_version() {
        let envelope = |version| Envelope { kind: "test.registry".into(), version, data: serde_json::Value::Null };
        assert_eq!(NEW.migrate(envelope(2)).ok(), Some(envelope(2)));
        assert!(matches!(NEW.migrate(envelope(1)), Err(Error::UnsupportedVersion { found: 1, current: 2, .. })));
    }
}
