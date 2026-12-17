//! The CLI's diagnostics: one type per refusal, each with a stable miette
//! code (`hekma::agent::not_found`).
//!
//! Every diagnostic carries its whole `message` (what `Display` prints, and
//! what a `--json` refusal row carries, byte for byte) plus optional
//! [`Parts`] that split it for the error block on stderr (`ui::diag`): the
//! headline, why it happened and the fix. A message built without parts
//! prints as one headline. The codes are a stable public surface, listed in
//! `docs/output.md` (D10): a code is never renamed or reused.

use std::fmt::Display;

use miette::Diagnostic;
use thiserror::Error;

/// How a diagnostic's message splits for the error block. Each part is a
/// piece of the message, so the block says nothing the message does not.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parts {
    /// The message up to its reason or fix; `None` when it does not split,
    /// and the block shows the whole message as the headline.
    pub head: Option<String>,
    /// Why it happened, when the message gives a reason apart from the
    /// headline.
    pub why: Option<String>,
    /// What to do about it (miette's `help`).
    pub help: Option<String>,
    /// The name the refusal is about (an agent that is not registered), so
    /// the block can offer a near name.
    pub subject: Option<String>,
}

/// One diagnostic's view for the error block (`ui::diag`).
pub(crate) struct Structured<'a> {
    /// The stable miette code.
    pub(crate) code: &'static str,
    /// The whole message.
    pub(crate) message: &'a str,
    /// How it splits.
    pub(crate) parts: &'a Parts,
}

macro_rules! diagnostics {
    ($( $(#[$attr:meta])* $name:ident => $code:tt; )*) => {
        $(
            $(#[$attr])*
            #[derive(Error, Debug, Default)]
            #[error("{}", message)]
            pub struct $name {
                /// The whole message.
                pub message: String,
                /// How the message splits for the error block.
                pub parts: Parts,
            }

            impl $name {
                /// The miette code, a stable public surface.
                pub(crate) const CODE: &'static str = $code;

                /// A message that ends in its fix: the message is `head`,
                /// `joiner` and `fix` in that order, and the error block
                /// shows the headline and the fix on lines of their own.
                #[allow(dead_code)]
                pub(crate) fn split(
                    head: impl Into<String>,
                    joiner: &str,
                    fix: impl Into<String>,
                ) -> Self {
                    let (head, fix) = (head.into(), fix.into());
                    Self {
                        message: format!("{head}{joiner}{fix}"),
                        parts: Parts {
                            head: Some(head),
                            help: Some(fix),
                            ..Parts::default()
                        },
                    }
                }

                /// A message with a reason and a fix: `head`, `why` and
                /// `fix` joined by `to_why` and `to_fix`.
                #[allow(dead_code)]
                pub(crate) fn split_why(
                    head: impl Into<String>,
                    to_why: &str,
                    why: impl Into<String>,
                    to_fix: &str,
                    fix: impl Into<String>,
                ) -> Self {
                    let (head, why, fix) = (head.into(), why.into(), fix.into());
                    Self {
                        message: format!("{head}{to_why}{why}{to_fix}{fix}"),
                        parts: Parts {
                            head: Some(head),
                            why: Some(why),
                            help: Some(fix),
                            subject: None,
                        },
                    }
                }

                /// The same diagnostic, naming what it is about.
                #[allow(dead_code)]
                pub(crate) fn about(mut self, subject: impl Into<String>) -> Self {
                    self.parts.subject = Some(subject.into());
                    self
                }
            }

            impl Diagnostic for $name {
                fn code<'a>(&'a self) -> Option<Box<dyn Display + 'a>> {
                    Some(Box::new(Self::CODE))
                }

                fn help<'a>(&'a self) -> Option<Box<dyn Display + 'a>> {
                    self.parts
                        .help
                        .as_ref()
                        .map(|help| Box::new(help) as Box<dyn Display + 'a>)
                }
            }
        )*

        /// `err` as one of the CLI's diagnostics, or `None` for any other
        /// error (an I/O or serialisation failure from below).
        pub(crate) fn structured<'a>(
            err: &'a (dyn std::error::Error + 'static),
        ) -> Option<Structured<'a>> {
            $(
                if let Some(diagnostic) = err.downcast_ref::<$name>() {
                    return Some(Structured {
                        code: $name::CODE,
                        message: &diagnostic.message,
                        parts: &diagnostic.parts,
                    });
                }
            )*
            None
        }

        /// Every code, in declaration order (the `docs/output.md` table is
        /// checked against it).
        #[cfg(test)]
        pub(crate) const ALL_CODES: &[&str] = &[$($code),*];
    };
}

diagnostics! {
    SelfUpdateFailed => "hekma::self_update::failed";
    /// Story 17-2: another host already serves the state directory (the
    /// `host.lock` refusal). The message names the live holder PID + the lock
    /// path + the remediation (from `hekma_host::ServeError::StateDirLocked`'s
    /// Display — carried verbatim, never re-worded here). Classified as exit `2`
    /// (Usage — the invocation cannot proceed on this state root; no new
    /// exit-code number was minted, DC-4).
    ServeStateDirBusy => "hekma::serve::state_dir_busy";
    /// Story 17-2: a serve OPTION value is invalid — today a `--stop-window`
    /// outside the 1..=86400 whole-second bounds (review finding 9; the message
    /// is carried verbatim from `hekma_host::ServeError::InvalidOptions`). The
    /// CLI's own clap range refuses these at parse time; this diagnostic covers
    /// the programmatic/host path. Classified as exit `2` (Usage — the flag
    /// value, not the environment, is at fault).
    ServeOptionsInvalid => "hekma::serve::options_invalid";
    /// Story 17-2: the host could not start (state-dir resolution/creation,
    /// lock I/O, engine open, runtime build, signal registration). The message
    /// is the surfaced reason, carried verbatim from
    /// `hekma_host::ServeError::Startup`'s Display. Classified as exit `1`
    /// (review finding 8: an ENVIRONMENT/system failure — filesystem, OS
    /// resource — per the house exit table's code-1 class, NOT a usage error;
    /// the second-owner refusal and invalid options stay exit `2`).
    ServeStartupFailed => "hekma::serve::startup_failed";
    AgentDuplicateName => "hekma::agent::duplicate_name";
    AgentInvalidName => "hekma::agent::invalid_name";
    /// `agent register`'s flags contradict each other: `--command` with a kind
    /// that reads none, or one config key given twice. Exit `2`.
    AgentRegisterInvalid => "hekma::agent::register_invalid";
    AgentNotFound => "hekma::agent::not_found";
    AgentRunningRequiresForce => "hekma::agent::running_requires_force";
    AgentIo => "hekma::agent::io";
    AgentStore => "hekma::agent::store";
    AgentUnknownKind => "hekma::agent::unknown_kind";
    AgentManifestNotFound => "hekma::agent::manifest_not_found";
    AgentManifestInvalid => "hekma::agent::manifest_invalid";
    /// A manifest targets a different Adapter Contract MAJOR than the engine speaks
    /// (story 6-6, FR-30). The message names BOTH versions and quotes the
    /// compatibility rule; classified as exit `1` (the general/internal catch-all —
    /// the frozen 4-3 exit-code table gained no new number).
    AgentContractIncompatible => "hekma::agent::contract_incompatible";
    AgentManifestUnreadable => "hekma::agent::manifest_unreadable";
    AgentNoMeteringSource => "hekma::agent::no_metering_source";
    AgentNoCapabilities => "hekma::agent::no_capabilities";
    AgentInvalidTransition => "hekma::agent::invalid_transition";
    AgentLaunchFailed => "hekma::agent::launch_failed";
    AgentCapabilityUnsupported => "hekma::agent::capability_unsupported";
    /// AI-7: `resume` targeted a PAUSED instance whose adapter declares PAUSE
    /// unsupported on this OS — the engine cannot confidently signal the suspension
    /// awake. A dedicated diagnostic (not the bare pause-unsupported one) because
    /// the instance is already `paused`: the bare diagnostic would strand the
    /// operator with no way forward. The message names the state + the declaration
    /// and gives the escape hatch (`stop` works without pause support). Classified
    /// as exit `5` (Unsupported capability) — the same class as
    /// [`AgentCapabilityUnsupported`], no new exit-code number (DC-4).
    AgentResumeUnsupported => "hekma::agent::resume_unsupported";
    AgentUnknownConfigKey => "hekma::agent::unknown_config_key";
    AgentConfig => "hekma::agent::config";
    AgentNotRunning => "hekma::agent::not_running";
    AgentInteractionUnavailable => "hekma::agent::interaction_unavailable";
    AgentInteractionTimedOut => "hekma::agent::interaction_timed_out";
    AgentStopUnconfirmed => "hekma::agent::stop_unconfirmed";
    /// Story 14-1 (spine AD-19): a second `send` targeted an `acp` instance while
    /// a turn was already in flight. The acp kind serializes turns per session —
    /// a concurrent prompt is REFUSED, never queued. Classified as exit `4`
    /// (Invalid state) — the instance is fine, the timing is not; no new
    /// exit-code number was minted (DC-4).
    AgentAcpTurnInFlight => "hekma::agent::acp_turn_in_flight";
    /// Story 12-1: a detached start (`hekma agent start --detach`) was requested for
    /// an instance whose configuration cannot be detached — v1's single refusal is
    /// the `engine-observed` metering channel, whose loopback forward listener
    /// lives inside the starting command and would strand the agent's model traffic
    /// on a dead port the moment the command exits. The engine refuses before any
    /// side effect (no transition, no listener, no spawn), and the message carries
    /// the why + the remediation. Classified as exit `5` (Unsupported) — the
    /// operation cannot be done for this instance, the same class as a
    /// capability-unsupported command; no new exit-code number was minted (DC-4).
    AgentDetachRefused => "hekma::agent::detach_refused";
    AgentMemoryHotSwap => "hekma::agent::memory_hot_swap";
    AgentMemoryKindConflict => "hekma::agent::memory_kind_conflict";
    /// Story 18-4: the adapter's declared lifecycle COMMAND (`[lifecycle.pause]` /
    /// `[lifecycle.resume]`) failed — it exited nonzero, could not spawn, or
    /// outlived its bound — so the pause/resume was NOT applied and the instance's
    /// durable state is untouched (never a fake pause). The command line is
    /// rendered (no environment — no-leak); the detail names the failure mode.
    /// Classified as exit `1` (General) through the documented catch-all: the
    /// adapter's own command failed, which is neither a usage error nor a
    /// capability refusal.
    AgentPauseCommandFailed => "hekma::agent::pause_command_failed";
    /// Story 18-4: a drain bound outside `1..=600000` ms was requested
    /// programmatically (the CLI's own clap range refuses it at parse time —
    /// this diagnostic covers the embedding path, the same shape as
    /// [`ServeOptionsInvalid`]). Classified as exit `2` (Usage — the bound
    /// value, not the environment, is at fault); no new exit-code number was
    /// minted (DC-4).
    AgentDrainBoundInvalid => "hekma::agent::drain_bound_invalid";
    /// `hekma agent start --open` needs an interactive terminal on stdin and
    /// stdout, and refuses under `CI` (exit `2`, the usage class).
    AgentOpenNeedsTerminal => "hekma::agent::open_needs_terminal";
    /// `hekma agent start --open` targeted an agent whose interactive app
    /// Hekma does not know how to open yet (exit `5`, unsupported).
    AgentOpenUnsupported => "hekma::agent::open_unsupported";
    /// `hekma agent start --open` started the agent, but launching or running
    /// its own app failed (exit `1`, general).
    AgentOpenFailed => "hekma::agent::open_failed";
    /// Story 21-2: no Run has the id (exit `3`, the not-found class).
    RunNotFound => "hekma::run::not_found";
    /// Story 21-2: the Run request cannot be honored as given — nesting past the
    /// cap, a Breach Action the child's depth cannot execute, a malformed label
    /// or limit (exit `2`, the usage class).
    RunInvalid => "hekma::run::invalid";
    /// `hekma top` needs a terminal on both stdin and stdout, and refuses to
    /// draw under `CI` (exit `2`, the usage class). The message names the
    /// line-mode reads that work anywhere: `hekma ps --json` and
    /// `hekma events`.
    TopNeedsTerminal => "hekma::top::not_a_terminal";
    /// Story 21-2: the Run's (or its parent's) state forbids the request — no
    /// open Run on the instance, an ended parent, a process-owning Run closed
    /// (exit `4`, the invalid-state class).
    RunInvalidState => "hekma::run::invalid_state";
    /// Story 21-4: the local Service Host (AD-20's one data-path owner) could not
    /// be found or started for the state root, or stopped answering after it was
    /// found. The message names the state root and `serve.log` where the host's
    /// own output lands. Classified as exit `1` (General) through the documented
    /// catch-all — an environment/system failure, like `ServeStartupFailed`; no
    /// new exit-code number was minted (DC-4).
    ServiceHostUnavailable => "hekma::host::unavailable";
    /// Story 21-4: the local Service Host refused a CLI write with an error that
    /// is not an engine error this build can decode (a request rejection, or an
    /// engine error from a newer host). The message is the host's own. Exit `1`
    /// (General) through the catch-all, like `ServiceHostUnavailable`.
    ServiceHostRefused => "hekma::host::refused";
}

/// An error whose message the command already printed (a dry run's
/// refusal is its plan line on stdout): it keeps its exit code, and the
/// error block is not printed a second time.
#[derive(Debug)]
pub(crate) struct AlreadyReported(pub(crate) Box<dyn std::error::Error>);

impl Display for AlreadyReported {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl std::error::Error for AlreadyReported {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_split_message_reads_as_it_always_did_and_keeps_its_parts() {
        let err = AgentNotFound::split(
            "No Agent Instance named 'nope' is registered",
            ". ",
            "List the Fleet with: hekma agent list",
        )
        .about("nope");
        assert_eq!(
            err.to_string(),
            "No Agent Instance named 'nope' is registered. List the Fleet with: hekma agent list"
        );
        assert_eq!(
            err.parts.head.as_deref(),
            Some("No Agent Instance named 'nope' is registered")
        );
        assert_eq!(err.parts.subject.as_deref(), Some("nope"));
        assert_eq!(
            err.help().map(|help| help.to_string()).as_deref(),
            Some("List the Fleet with: hekma agent list")
        );
        assert_eq!(
            err.code().map(|code| code.to_string()).as_deref(),
            Some("hekma::agent::not_found")
        );

        let err = RunInvalidState::split_why("refused", ": ", "no wire path", " - ", "open one");
        assert_eq!(err.to_string(), "refused: no wire path - open one");
        assert_eq!(err.parts.why.as_deref(), Some("no wire path"));
    }

    #[test]
    fn a_plain_message_has_no_parts_and_every_type_is_found() {
        let err: Box<dyn std::error::Error> = Box::new(AgentIo {
            message: "disk full".into(),
            ..Default::default()
        });
        let view = structured(err.as_ref()).expect("a CLI diagnostic");
        assert_eq!(view.code, "hekma::agent::io");
        assert_eq!(view.message, "disk full");
        assert_eq!(view.parts, &Parts::default());
        assert!(AgentIo::default().help().is_none());
        let other: Box<dyn std::error::Error> = "plain".into();
        assert!(structured(other.as_ref()).is_none());
    }

    #[test]
    fn codes_are_unique_and_namespaced() {
        let mut seen = std::collections::HashSet::new();
        for code in ALL_CODES {
            assert!(code.starts_with("hekma::"), "{code}");
            assert!(seen.insert(code), "{code} is used twice");
        }
        assert_eq!(ALL_CODES.len(), 43);
    }

    /// D10: the codes are a public, stable surface, listed in
    /// `docs/output.md`. Every code has its row there, with the exit code
    /// the classifier gives it, and the table lists no other.
    // Cites int-zmhadn#ac1
    #[test]
    fn every_code_is_listed_in_the_output_docs_with_its_exit_code() {
        let docs =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/output.md"))
                .expect("read docs/output.md");
        let listed: std::collections::BTreeMap<&str, &str> = docs
            .lines()
            .filter_map(|line| {
                let mut cells = line.strip_prefix("| `hekma::")?.split('|');
                let code = cells.next()?.trim().trim_end_matches('`');
                let exit = cells.next()?.trim().trim_matches('`');
                Some((code, exit))
            })
            .collect();
        assert_eq!(listed.len(), ALL_CODES.len(), "{listed:?}");
        for code in ALL_CODES {
            let short = code.strip_prefix("hekma::").unwrap();
            assert!(
                listed.contains_key(short),
                "{code} is not in docs/output.md"
            );
        }
        // The documented exit codes are the classifier's.
        let exit_of =
            |err: Box<dyn std::error::Error>| crate::exit_code::classify(err.as_ref()) as i32;
        let samples: Vec<(&str, Box<dyn std::error::Error>)> = vec![
            ("agent::not_found", Box::new(AgentNotFound::default())),
            ("agent::invalid_name", Box::new(AgentInvalidName::default())),
            ("agent::not_running", Box::new(AgentNotRunning::default())),
            (
                "agent::capability_unsupported",
                Box::new(AgentCapabilityUnsupported::default()),
            ),
            (
                "agent::interaction_timed_out",
                Box::new(AgentInteractionTimedOut::default()),
            ),
            ("agent::io", Box::new(AgentIo::default())),
            ("host::refused", Box::new(ServiceHostRefused::default())),
            ("run::invalid_state", Box::new(RunInvalidState::default())),
            ("top::not_a_terminal", Box::new(TopNeedsTerminal::default())),
            (
                "agent::open_needs_terminal",
                Box::new(AgentOpenNeedsTerminal::default()),
            ),
            (
                "agent::open_unsupported",
                Box::new(AgentOpenUnsupported::default()),
            ),
            ("agent::open_failed", Box::new(AgentOpenFailed::default())),
        ];
        for (code, err) in samples {
            assert_eq!(
                listed[code],
                exit_of(err).to_string(),
                "the exit code documented for {code}"
            );
        }
    }

    #[test]
    fn an_already_reported_error_reads_as_its_inner_one() {
        let inner: Box<dyn std::error::Error> = Box::new(RunNotFound {
            message: "no such Run".into(),
            ..Default::default()
        });
        let err = AlreadyReported(inner);
        assert_eq!(err.to_string(), "no such Run");
    }
}
