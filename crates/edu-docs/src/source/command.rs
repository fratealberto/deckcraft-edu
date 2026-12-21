//! # command — a documentation command of `tools.toml` (`man`, `--help`…) (P5.3c, D-061)
//!
//! ## What it does
//! A provider is a `[docs.providers.<name>]` entry of the user's `tools.toml`, shaped like a
//! runner, whose arguments may hold `{symbol}`, e.g. `cmd = "man"`, `args = ["{symbol}"]`.
//! [`lookup`] runs it once for a symbol and returns what it printed; `normalize::man` makes the
//! page. The symbol is checked first (letters, digits and `_ . : + -`, not starting with `-`), so
//! it can't become an option or another argument. Only the user's own file names providers: a
//! deck's embedded tools never carry them (C5).

use std::time::Duration;

use edu_tools::config::Tools;
use edu_tools::plan::{Vars, plan};
use edu_tools::platform;
use edu_tools::run::{self, Stream};

/// The longest a provider may take.
pub const WAIT: Duration = Duration::from_secs(30);

/// A symbol a provider may receive as one argument.
pub fn valid_symbol(symbol: &str) -> bool {
    !symbol.is_empty() && symbol.len() <= 200 && !symbol.starts_with('-') && symbol.chars().all(|c| c.is_alphanumeric() || "_.:+-".contains(c))
}

/// What provider `name` prints for `symbol` (its standard output), and the command line run.
pub fn lookup(tools: &Tools, name: &str, symbol: &str) -> Result<(String, String), String> {
    if !valid_symbol(symbol) {
        return Err(format!("`{symbol}` is not a name a documentation command can take (letters, digits, _ . : + -)"));
    }
    let names = || tools.docs.providers.keys().cloned().collect::<Vec<_>>().join(", ");
    let mut provider =
        tools.docs.providers.get(name).cloned().ok_or_else(|| format!("no documentation command `{name}` in tools.toml (it lists: {})", names()))?;
    // `{symbol}` is ours, not a runner placeholder: put it in before planning.
    provider.args = provider.args.iter().map(|a| a.replace("{symbol}", symbol)).collect();
    if provider.cmd.as_deref().is_some_and(|c| c.contains("{symbol}")) {
        return Err(format!("`{name}`: put {{symbol}} in `args`, not in `cmd`"));
    }
    provider.timeout_s = Some(provider.timeout_s.unwrap_or(WAIT.as_secs()).min(WAIT.as_secs()));
    provider.stdin = false;
    let planned = plan(&provider, None, &Vars::default(), &platform::host(), || std::env::var("HOME").ok()).map_err(|e| e.to_string())?;
    let command = planned.display();
    let id = run::start(&planned, None).map_err(|e| e.to_string())?;
    let snap = run::wait(id, WAIT + Duration::from_secs(2)).ok_or_else(|| format!("{command}: the run is gone"))?;
    if !snap.state.finished() {
        run::stop(id);
        return Err(format!("{command} did not finish in {} s", WAIT.as_secs()));
    }
    let out: Vec<&str> = snap.lines.iter().filter(|(s, _)| *s == Stream::Out).map(|(_, l)| l.as_str()).collect();
    if out.iter().all(|l| l.trim().is_empty()) {
        let err: Vec<&str> = snap.lines.iter().filter(|(s, _)| *s == Stream::Err).map(|(_, l)| l.as_str()).collect();
        return Err(format!("{command} printed nothing{}", if err.is_empty() { String::new() } else { format!(": {}", err.join(" ")) }));
    }
    Ok((out.join("\n"), command))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_symbol_cannot_become_an_option_or_more_arguments() {
        assert!(valid_symbol("ls") && valid_symbol("git-commit") && valid_symbol("std::vector") && valid_symbol("printf.3"));
        for bad in ["", "-rf", "--help", "a b", "x;y", "$(id)", "a/b"] {
            assert!(!valid_symbol(bad), "{bad}");
        }
    }
}
