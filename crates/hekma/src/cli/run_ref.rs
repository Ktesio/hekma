//! Short Run ids (plan 7.3, Appendix C #14): every command that takes a Run
//! id also takes the END of one, the random part of its ULID, as long as it
//! names exactly one Run. A ULID's first ten characters are its creation
//! time, so a prefix collides for Runs opened in a burst; the suffix does
//! not (6 characters keep a given suffix's collision chance under 0.01% at
//! 100,000 Runs, the engine's [`hekma_engine::RUN_SUFFIX_MIN_LEN`]).
//!
//! The lookup is the engine's [`hekma_engine::Engine::resolve_run_suffix`],
//! through a read-only open; when the state database needs a migration only
//! a running host can read it, so the host's `GET /v0/runs/resolve` answers
//! instead. A host is never started for a lookup. A suffix that names several
//! Runs is a usage error (exit `2`) listing them; one that names none is the
//! not-found class (exit `3`) for a command that takes only a Run, and for a
//! command that also takes an agent the argument stays an agent name, so the
//! agent's own "no such agent" answer applies. A registered agent's name
//! always wins over a suffix: give the whole Run id to mean the Run.
//!
//! The TUI and the narrow tables print an id's end after `…`; the `…` (or
//! `...`) and a leading `run_` are dropped before the lookup, so a copied
//! cell works as typed.

use hekma_engine::{RunError, RunSuffixMatches};

use super::agent::state_root;
use super::host_client::HostClient;
use crate::cli::run::{looks_like_run_id, run_error_class};
use crate::error::{RunInvalid, RunNotFound};

/// What a suffix lookup found.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Suffix {
    /// Exactly one Run: its whole id.
    Run(String),
    /// The argument cannot be the end of a Run id (wrong length or a
    /// character a Run id never holds).
    Unshaped,
    /// A well-formed suffix that no Run's id ends in.
    NoMatch,
}

/// The suffix `raw` spells once a copied `…`/`...` and a `run_` are dropped,
/// or `None` when it cannot be one: a suffix is 6 to 26 letters and digits
/// (the engine checks the exact Crockford alphabet).
pub(crate) fn suffix_shape(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    let trimmed = trimmed
        .strip_prefix('…')
        .or_else(|| trimmed.strip_prefix("..."))
        .unwrap_or(trimmed);
    let trimmed = trimmed.strip_prefix("run_").unwrap_or(trimmed);
    let len = trimmed.chars().count();
    let shaped = (hekma_engine::RUN_SUFFIX_MIN_LEN..=hekma_engine::RUN_SUFFIX_MAX_LEN)
        .contains(&len)
        && trimmed.bytes().all(|b| b.is_ascii_alphanumeric());
    shaped.then_some(trimmed)
}

/// Look `raw` up as the end of a Run id. Several matches are a usage error
/// listing them.
pub(crate) fn by_suffix(raw: &str) -> Result<Suffix, Box<dyn std::error::Error>> {
    let Some(suffix) = suffix_shape(raw) else {
        return Ok(Suffix::Unshaped);
    };
    let matches = match lookup(suffix)? {
        Some(matches) => matches,
        None => return Ok(Suffix::Unshaped),
    };
    decide(raw, &matches)
}

/// The decision over a lookup's answer.
fn decide(raw: &str, matches: &RunSuffixMatches) -> Result<Suffix, Box<dyn std::error::Error>> {
    match matches.matches.as_slice() {
        [] => Ok(Suffix::NoMatch),
        [only] if matches.unique => Ok(Suffix::Run(only.clone())),
        many => Err(RunInvalid {
            message: ambiguous_message(raw, many, matches.truncated),
            ..Default::default()
        }
        .into()),
    }
}

/// The ambiguity refusal: the suffix, every candidate, and what to type.
fn ambiguous_message(raw: &str, candidates: &[String], truncated: bool) -> String {
    let count = if truncated {
        format!("more than {}", candidates.len())
    } else {
        candidates.len().to_string()
    };
    let mut message =
        format!("`{raw}` is the end of {count} Run ids; give more of the id, or all of it:");
    for candidate in candidates {
        message.push_str("\n  ");
        message.push_str(candidate);
    }
    if truncated {
        message.push_str("\n  …");
    }
    message
}

/// The engine's answer for `suffix`, read-only; through a running host when
/// the database needs a migration; `None` when the engine refuses the
/// suffix as malformed (it is then not a suffix) or nothing can read the
/// state.
fn lookup(suffix: &str) -> Result<Option<RunSuffixMatches>, Box<dyn std::error::Error>> {
    match hekma_engine::Engine::open_read_only(None) {
        Ok(engine) => match engine.blocking().resolve_run_suffix(suffix) {
            Ok(matches) => Ok(Some(matches)),
            Err(RunError::Invalid { .. }) => Ok(None),
            Err(err) => Err(run_error_class(&err, err.to_string())),
        },
        Err(hekma_engine::RegistryError::Store(
            hekma_engine::ports::StoreError::NeedsMigration { .. },
        )) => Ok(lookup_through_host(suffix)),
        // No readable state: no Run can match, and the command's own path
        // says why the state cannot be read.
        Err(_) => Ok(None),
    }
}

/// `GET /v0/runs/resolve` on the running host, never starting one.
fn lookup_through_host(suffix: &str) -> Option<RunSuffixMatches> {
    let root = state_root().ok()?;
    let host = HostClient::find(&root)?;
    let document = host
        .call(
            "GET",
            &format!(
                "/v0/runs/resolve?suffix={}",
                super::host_client::segment(suffix)
            ),
            None,
        )
        .ok()
        .flatten()?;
    serde_json::from_value(document).ok()
}

/// A command argument that takes only a Run: the id as given when it has a
/// Run id's shape, else the one Run its suffix names. A well-formed suffix
/// that names none is not-found (exit `3`); anything else is passed on for
/// the command's own refusal.
pub(crate) fn run_id_arg(raw: &str) -> Result<String, Box<dyn std::error::Error>> {
    if looks_like_run_id(raw) {
        return Ok(raw.to_string());
    }
    match by_suffix(raw)? {
        Suffix::Run(id) => Ok(id),
        Suffix::Unshaped => Ok(raw.to_string()),
        Suffix::NoMatch => Err(RunNotFound {
            message: format!("no Run id ends in `{raw}`; list the Runs with: hekma ps --all"),
            ..Default::default()
        }
        .into()),
    }
}

/// A command argument that takes an agent or a Run, already known not to
/// have a Run id's shape: `Some(run id)` when it is not a registered agent's
/// name and names exactly one Run by its suffix, else `None` (it stays an
/// agent name).
pub(crate) fn agent_or_run(raw: &str) -> Result<Option<String>, Box<dyn std::error::Error>> {
    if suffix_shape(raw).is_none() || super::fanout::is_registered_agent(raw) {
        return Ok(None);
    }
    match by_suffix(raw)? {
        Suffix::Run(id) => Ok(Some(id)),
        Suffix::Unshaped | Suffix::NoMatch => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matches(ids: &[&str], truncated: bool) -> RunSuffixMatches {
        serde_json::from_value(serde_json::json!({
            "suffix": "S3HSJ3",
            "matches": ids,
            "unique": ids.len() == 1,
            "truncated": truncated,
        }))
        .unwrap()
    }

    #[test]
    fn a_suffix_is_six_to_twenty_six_letters_and_digits_after_a_copied_ellipsis() {
        assert_eq!(suffix_shape("s3hsj3"), Some("s3hsj3"));
        assert_eq!(suffix_shape("…R710NP5MW"), Some("R710NP5MW"));
        assert_eq!(suffix_shape("...R710NP5MW"), Some("R710NP5MW"));
        assert_eq!(
            suffix_shape("run_01M9P8EDAA73KFNF7ZSTS3HSJ3"),
            Some("01M9P8EDAA73KFNF7ZSTS3HSJ3")
        );
        assert_eq!(suffix_shape("abc12"), None, "five is too short");
        assert_eq!(suffix_shape("my-agent"), None, "a hyphen is never in an id");
        assert_eq!(suffix_shape("worker_1"), None);
        assert_eq!(suffix_shape(&"A".repeat(27)), None, "longer than an id");
        assert_eq!(suffix_shape(""), None);
    }

    #[test]
    fn one_match_resolves_none_is_no_match_and_several_list_every_candidate() {
        assert_eq!(
            decide(
                "s3hsj3",
                &matches(&["run_01M9P8EDAA73KFNF7ZSTS3HSJ3"], false)
            )
            .unwrap(),
            Suffix::Run("run_01M9P8EDAA73KFNF7ZSTS3HSJ3".into())
        );
        assert_eq!(
            decide("s3hsj3", &matches(&[], false)).unwrap(),
            Suffix::NoMatch
        );
        let err = decide(
            "hsj3x0",
            &matches(
                &[
                    "run_01M9P8EDAA73KFNF7ZSTSHSJ3X0",
                    "run_01M9P8EDAB00000000000HSJ3X0",
                ],
                false,
            ),
        )
        .unwrap_err();
        assert_eq!(
            crate::exit_code::classify(err.as_ref()),
            crate::exit_code::ExitCode::Usage
        );
        let text = err.to_string();
        assert!(
            text.starts_with("`hsj3x0` is the end of 2 Run ids"),
            "{text}"
        );
        assert!(
            text.contains("\n  run_01M9P8EDAA73KFNF7ZSTSHSJ3X0"),
            "{text}"
        );
        assert!(
            text.contains("\n  run_01M9P8EDAB00000000000HSJ3X0"),
            "{text}"
        );
    }

    #[test]
    fn a_truncated_list_says_there_are_more() {
        let err = decide("hsj3x0", &matches(&["run_a", "run_b"], true)).unwrap_err();
        let text = err.to_string();
        assert!(text.contains("the end of more than 2 Run ids"), "{text}");
        assert!(text.ends_with("\n  …"), "{text}");
    }

    #[test]
    fn a_run_id_shape_passes_through_without_a_lookup() {
        assert_eq!(
            run_id_arg("run_01M9P8EDAA73KFNF7ZSTS3HSJ3").unwrap(),
            "run_01M9P8EDAA73KFNF7ZSTS3HSJ3"
        );
        assert_eq!(run_id_arg("run-12-34").unwrap(), "run-12-34");
        // Not a suffix: passed on for the command's own refusal.
        assert_eq!(run_id_arg("bad id").unwrap(), "bad id");
        assert_eq!(agent_or_run("my-agent").unwrap(), None);
    }
}
