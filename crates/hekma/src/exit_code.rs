//! The `hekma` numeric exit-code contract (story 4-3, FR-26 / PRD §7).
//!
//! `hekma` returns a documented, stable set of numeric exit codes so it is
//! scriptable without the Embedding Interface. This is a **v1 compatibility
//! surface** governed by PRD §7 (announce → one-minor notice → remove-at-major):
//! the numbers below are FROZEN, and the compatibility tests
//! (`crates/hekma/tests/agent_cli.rs` + this module's own unit tests) pin them so an
//! unannounced change fails CI on all three OSes.
//!
//! **How each code is actually gated** (fix pass, 2026-07-21 — the chain has three
//! links and all three are now pinned; previously the middle one was not):
//! 1. *which code a diagnostic classifies as* — this module's unit tests, cross-OS;
//! 2. *which diagnostic each engine/registry condition PRODUCES* —
//!    `cli::agent::tests::every_engine_error_mapper_arm_preserves_its_documented_exit_code`
//!    and its `map_error` sibling, cross-OS. Without link 2 an adversarial pass
//!    could (and did) retarget `map_engine_error`'s `InteractionTimedOut` arm at
//!    `AgentIo`, silently demoting the documented `6` to `1`, with every test green;
//! 3. *that `main` exits with the classified code* — the end-to-end tests in
//!    `agent_cli.rs`, cross-OS for `0`/`1`/`2`/`3`/`4`, plus Unix-only end-to-end
//!    proofs for `5`. Codes `5` and `6` have no cross-OS end-to-end path (both need
//!    a genuinely running child); links 1+2 gate them everywhere instead.
//!
//! ## The table (ratified 2026-07-20)
//!
//! | Code | Meaning | Mapped from (`crate::error` diagnostics) |
//! |------|---------|------------------------------------------|
//! | `0` | Success | `Ok(())` |
//! | `1` | General/internal error (catch-all) | `AgentIo`, `AgentStore`, `AgentConfig`, `AgentLaunchFailed`, `AgentManifestInvalid`, `AgentContractIncompatible`, `AgentManifestUnreadable`, `AgentNoMeteringSource`, `AgentNoCapabilities`, `SelfUpdateFailed`, `ServeStartupFailed` (story 17-2, review finding 8: a host that cannot START is an environment/system failure — state-dir creation, lock I/O, engine open, runtime build, signal registration), `AgentPauseCommandFailed` (story 18-4: the adapter's own lifecycle command failed — the change was not applied), `AgentOpenFailed` (launching or running the agent's app under `--open` failed), + any unmapped error |
//! | `2` | Usage error (invalid invocation) | clap parse/usage (unchanged — clap exits `2` itself), `AgentInvalidName`, `AgentRegisterInvalid`, `AgentOpenNeedsTerminal`, `TopNeedsTerminal`, `AgentUnknownKind`, `AgentUnknownConfigKey`, `AgentDuplicateName`, `ServeStateDirBusy` (story 17-2: the state root is already served — the invocation cannot proceed here), `ServeOptionsInvalid` (story 17-2, review finding 9: a serve option value outside its documented bounds), `AgentDrainBoundInvalid` (story 18-4: a programmatic drain bound outside `1..=600000` ms — the CLI's clap range refuses it at parse time) |
//! | `3` | Not found | `AgentNotFound`, `AgentManifestNotFound` |
//! | `4` | Invalid state | `AgentNotRunning`, `AgentRunningRequiresForce`, `AgentInvalidTransition`, `AgentStopUnconfirmed`, `AgentMemoryHotSwap`, `AgentMemoryKindConflict`, `AgentAcpTurnInFlight` (story 14-1: a second prompt while an acp turn is in flight) |
//! | `5` | Unsupported capability | `AgentCapabilityUnsupported`, `AgentResumeUnsupported`, `AgentInteractionUnavailable`, `AgentDetachRefused` (story 12-1: a detached start of an engine-observed instance — the operation cannot be done for this instance), `AgentOpenUnsupported` (`--open` on an agent whose app is not supported) |
//! | `6` | Timed out | `AgentInteractionTimedOut` |
//!
//! ## Why a downcast classifier (not a `CliError` enum)
//!
//! The 22 diagnostics are independent `thiserror` + `miette` structs boxed as
//! `Box<dyn std::error::Error>` (miette lives in `hekma` only — conventions). Rather
//! than wrap all of them in one enum (which would touch every `map_*` mapper and
//! all 22 structs), `main` classifies the boxed error here by DOWNCAST — the
//! low-churn approach the story recommends. A `CliError` enum is the cleaner
//! long-term shape but was deliberately deferred to keep this change localized
//! (recorded decision; propose to the reviewer if preferred).
//!
//! **Catch-all behavior (the one design risk worth flagging):** any error type not
//! explicitly matched below — including a NEW diagnostic added later without a
//! classifier arm — falls to [`ExitCode::General`] (`1`). This preserves the
//! pre-4-3 "every runtime error → 1" behavior and is the documented default. A new
//! diagnostic that ought to carry a different code must be added to both the match
//! below AND its unit test (which is exactly the "announce" gate).

// Only the diagnostics the classifier matches by downcast are imported here; the
// code-1 diagnostics all fall through the catch-all arm (so they are NOT named in
// `classify`), and are imported inside the test module where they are constructed.
use crate::error::{
    AgentAcpTurnInFlight, AgentCapabilityUnsupported, AgentDetachRefused, AgentDuplicateName,
    AgentInteractionTimedOut, AgentInteractionUnavailable, AgentInvalidName,
    AgentInvalidTransition, AgentManifestNotFound, AgentMemoryHotSwap, AgentMemoryKindConflict,
    AgentNotFound, AgentNotRunning, AgentResumeUnsupported, AgentRunningRequiresForce,
    AgentStopUnconfirmed, AgentUnknownConfigKey, AgentUnknownKind,
};

/// The documented, stable `hekma` process exit codes (story 4-3). A FROZEN v1
/// compatibility surface — see the module docs for the governing table.
///
/// The discriminants ARE the wire contract; changing a number is a breaking
/// change under PRD §7.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ExitCode {
    /// `0` — the command succeeded.
    ///
    /// Never CONSTRUCTED: a successful run simply returns from `main`, and the OS
    /// exit status is then `0` — `classify` is only ever called on an `Err`. The
    /// variant exists because `0` is part of the documented, frozen table (and the
    /// compatibility test pins its number), so the contract lives in ONE place
    /// rather than being half-implicit.
    #[allow(dead_code)]
    Success = 0,
    /// `1` — a general/internal error, or any error not otherwise classified.
    General = 1,
    /// `2` — an invalid CLI invocation (shared with clap's own usage exit).
    Usage = 2,
    /// `3` — a named instance or manifest does not exist.
    NotFound = 3,
    /// `4` — the instance is not in a state that permits the operation.
    InvalidState = 4,
    /// `5` — the agent's Capability Declaration forbids the operation.
    Unsupported = 5,
    /// `6` — a bounded operation exceeded its deadline.
    TimedOut = 6,
}

impl ExitCode {
    /// The numeric code as the `i32` [`std::process::exit`] takes.
    pub fn code(self) -> i32 {
        self as i32
    }
}

/// Classify a runtime diagnostic into its documented [`ExitCode`] (story 4-3).
///
/// `main` calls this on the boxed error returned by `run_cli` (clap's own
/// parse/usage errors already exited `2`, and `--help`/`--version` exited `0`,
/// from inside `Cli::parse()`, so they never reach here). Every `crate::error`
/// diagnostic is matched by downcast; anything unmatched — including a future
/// diagnostic without an arm here — falls to [`ExitCode::General`] (`1`), the
/// documented catch-all that preserves the pre-4-3 behavior.
pub fn classify(err: &(dyn std::error::Error + 'static)) -> ExitCode {
    // A refusal the command already printed keeps its own class.
    if let Some(reported) = err.downcast_ref::<crate::error::AlreadyReported>() {
        return classify(reported.0.as_ref());
    }
    // 3 — not found.
    if err.is::<AgentNotFound>()
        || err.is::<AgentManifestNotFound>()
        || err.is::<crate::error::RunNotFound>()
    {
        ExitCode::NotFound
    // 2 — usage error (invalid invocation): a bad name, an unknown kind/config
    // key, or a duplicate name. (clap's parse/usage errors are already `2`.)
    // Story 17-2: the serve refusals of the same class — the invocation
    // cannot proceed (the state root is already served) or the option value
    // is invalid. Review finding 8: the STARTUP failure class moved to `1`
    // (an environment/system failure), only the true usage refusals stay.
    } else if err.is::<AgentInvalidName>()
        || err.is::<AgentUnknownKind>()
        || err.is::<AgentUnknownConfigKey>()
        || err.is::<AgentDuplicateName>()
        || err.is::<crate::error::ServeStateDirBusy>()
        || err.is::<crate::error::ServeOptionsInvalid>()
        // Story 18-4: a drain bound outside 1..=600000 requested
        // programmatically — the flag value, not the environment, is at
        // fault (the same class as ServeOptionsInvalid; the CLI's clap
        // range refuses it at parse time).
        || err.is::<crate::error::AgentDrainBoundInvalid>()
        // Story 21-2: a Run request that cannot be honored as given.
        || err.is::<crate::error::RunInvalid>()
        // `agent register` flags that contradict each other.
        || err.is::<crate::error::AgentRegisterInvalid>()
        // `hekma agent start --open` without a terminal, or under CI.
        || err.is::<crate::error::AgentOpenNeedsTerminal>()
        // `hekma top` without a terminal, or under CI.
        || err.is::<crate::error::TopNeedsTerminal>()
    {
        ExitCode::Usage
    // 4 — invalid state: the instance is not in a state that permits the op.
    } else if err.is::<AgentNotRunning>()
        || err.is::<AgentRunningRequiresForce>()
        || err.is::<AgentInvalidTransition>()
        || err.is::<AgentStopUnconfirmed>()
        // Story 14-1 (spine AD-19): the acp in-flight turn refusal — an
        // invalid-STATE refusal (the timing is wrong, not the capability).
        || err.is::<AgentAcpTurnInFlight>()
        // Story 5-1: a Memory Backing cannot be hot-swapped (attach/detach need
        // a terminal state; no force escape) and kinds never conflict-overwrite.
        || err.is::<AgentMemoryHotSwap>()
        || err.is::<AgentMemoryKindConflict>()
        // Story 21-2: the Run's (or its parent's) state forbids the request.
        || err.is::<crate::error::RunInvalidState>()
    {
        ExitCode::InvalidState
    // 5 — unsupported capability: the Capability Declaration forbids it.
    } else if err.is::<AgentCapabilityUnsupported>()
        || err.is::<AgentResumeUnsupported>()
        || err.is::<AgentInteractionUnavailable>()
        // Story 12-1: a detached start of an engine-observed instance is
        // refused before any side effect — the operation cannot be done for
        // this instance (its loopback listener dies with the command), the
        // same "unsupported for this instance" class as the capability arms.
        || err.is::<AgentDetachRefused>()
        // `hekma agent start --open` on an agent whose app is not supported.
        || err.is::<crate::error::AgentOpenUnsupported>()
    {
        ExitCode::Unsupported
    // 6 — timed out: a bounded operation exceeded its deadline.
    } else if err.is::<AgentInteractionTimedOut>() {
        ExitCode::TimedOut
    // 1 — general/internal error AND the documented catch-all. This arm covers
    // the modeled code-1 diagnostics (`AgentIo`, `AgentStore`, `AgentConfig`,
    // `AgentLaunchFailed`, `AgentManifestInvalid`, `AgentContractIncompatible`,
    // `AgentManifestUnreadable`, `AgentNoMeteringSource`, `AgentNoCapabilities`,
    // `SelfUpdateFailed`) AND any
    // OTHER `dyn Error` not matched above — including a future diagnostic added
    // without a classifier arm — so an unclassified error preserves the pre-4-3
    // "every runtime error → 1" behavior rather than panicking. Its mapping to
    // `1` is pinned by `general_and_internal_diagnostics_map_to_one` +
    // `an_unmapped_error_falls_through_to_the_general_catch_all`.
    } else {
        ExitCode::General
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // The code-1 diagnostics are only constructed in these tests (the classifier
    // reaches them through the catch-all, so they are not named in `classify`).
    use crate::error::{
        AgentConfig, AgentContractIncompatible, AgentIo, AgentLaunchFailed, AgentManifestInvalid,
        AgentManifestUnreadable, AgentNoCapabilities, AgentNoMeteringSource, AgentStore,
        SelfUpdateFailed,
    };

    /// Box a diagnostic exactly as the `map_*` mappers do (`.into()`), so the
    /// classifier sees the same `Box<dyn Error>` shape `main` receives.
    fn boxed(err: impl std::error::Error + 'static) -> Box<dyn std::error::Error> {
        Box::new(err)
    }

    #[test]
    fn exit_code_numbers_are_the_frozen_v1_contract() {
        // The DISCRIMINANTS are the compatibility surface (PRD §7). Pinning them
        // here makes an unannounced renumber fail CI (the "announce" gate).
        assert_eq!(ExitCode::Success.code(), 0);
        assert_eq!(ExitCode::General.code(), 1);
        assert_eq!(ExitCode::Usage.code(), 2);
        assert_eq!(ExitCode::NotFound.code(), 3);
        assert_eq!(ExitCode::InvalidState.code(), 4);
        assert_eq!(ExitCode::Unsupported.code(), 5);
        assert_eq!(ExitCode::TimedOut.code(), 6);
    }

    #[test]
    fn general_and_internal_diagnostics_map_to_one() {
        // Every code-1 diagnostic from the ratified table.
        for err in [
            boxed(AgentIo {
                message: "io".into(),
                ..Default::default()
            }),
            boxed(AgentStore {
                message: "store".into(),
                ..Default::default()
            }),
            boxed(AgentConfig {
                message: "config".into(),
                ..Default::default()
            }),
            boxed(AgentLaunchFailed {
                message: "launch".into(),
                ..Default::default()
            }),
            boxed(AgentManifestInvalid {
                message: "invalid".into(),
                ..Default::default()
            }),
            boxed(AgentContractIncompatible {
                message: "incompatible contract".into(),
                ..Default::default()
            }),
            boxed(AgentManifestUnreadable {
                message: "unreadable".into(),
                ..Default::default()
            }),
            boxed(AgentNoMeteringSource {
                message: "no-metering".into(),
                ..Default::default()
            }),
            boxed(AgentNoCapabilities {
                message: "no-caps".into(),
                ..Default::default()
            }),
            boxed(SelfUpdateFailed {
                message: "self-update".into(),
                ..Default::default()
            }),
            // Story 18-4: the adapter's own lifecycle command failed (nonzero
            // exit / spawn failure / bound overrun) — neither a usage error
            // nor a capability refusal, so it rides the documented catch-all.
            boxed(crate::error::AgentPauseCommandFailed {
                message: "pause command failed".into(),
                ..Default::default()
            }),
            boxed(crate::error::AgentOpenFailed {
                message: "open failed".into(),
                ..Default::default()
            }),
        ] {
            assert_eq!(
                classify(err.as_ref()),
                ExitCode::General,
                "{err} should be General (1)",
            );
        }
    }

    #[test]
    fn usage_diagnostics_map_to_two() {
        for err in [
            boxed(AgentInvalidName {
                message: "bad".into(),
                ..Default::default()
            }),
            boxed(crate::error::AgentRegisterInvalid {
                message: "flags".into(),
                ..Default::default()
            }),
            boxed(crate::error::AgentOpenNeedsTerminal {
                message: "needs terminal".into(),
                ..Default::default()
            }),
            boxed(AgentUnknownKind {
                message: "kind".into(),
                ..Default::default()
            }),
            boxed(AgentUnknownConfigKey {
                message: "key".into(),
                ..Default::default()
            }),
            boxed(AgentDuplicateName {
                message: "dup".into(),
                ..Default::default()
            }),
            // Story 17-2: the serve refusals join the frozen `2` class —
            // no new exit-code number was minted (DC-4). Review finding 8:
            // ONLY the usage refusals stay — the held-lock refusal and an
            // invalid option value; the startup failure moved to `1`.
            boxed(crate::error::ServeStateDirBusy {
                message: "already served".into(),
                ..Default::default()
            }),
            boxed(crate::error::ServeOptionsInvalid {
                message: "invalid stop window".into(),
                ..Default::default()
            }),
            // Story 18-4: the programmatic drain-bound refusal joins the
            // frozen `2` class (the CLI's clap range refuses it at parse
            // time; this covers the embedding path).
            boxed(crate::error::AgentDrainBoundInvalid {
                message: "invalid drain bound".into(),
                ..Default::default()
            }),
        ] {
            assert_eq!(
                classify(err.as_ref()),
                ExitCode::Usage,
                "{err} should be Usage (2)",
            );
        }
    }

    #[test]
    fn serve_startup_failure_maps_to_one_not_two() {
        // Review finding 8's pin: a host that cannot START is an
        // environment/system failure (state-dir creation, lock I/O, engine
        // open, runtime build, signal registration) — the house table's
        // code-1 class, NOT usage.
        let err = boxed(crate::error::ServeStartupFailed {
            message: "could not create the state directory".into(),
            ..Default::default()
        });
        assert_eq!(
            classify(err.as_ref()),
            ExitCode::General,
            "ServeStartupFailed should be General (1)"
        );
    }

    #[test]
    fn not_found_diagnostics_map_to_three() {
        for err in [
            boxed(AgentNotFound {
                message: "gone".into(),
                ..Default::default()
            }),
            boxed(AgentManifestNotFound {
                message: "no-manifest".into(),
                ..Default::default()
            }),
        ] {
            assert_eq!(
                classify(err.as_ref()),
                ExitCode::NotFound,
                "{err} should be NotFound (3)",
            );
        }
    }

    #[test]
    fn invalid_state_diagnostics_map_to_four() {
        for err in [
            boxed(AgentNotRunning {
                message: "not-running".into(),
                ..Default::default()
            }),
            boxed(AgentRunningRequiresForce {
                message: "force".into(),
                ..Default::default()
            }),
            boxed(AgentInvalidTransition {
                message: "transition".into(),
                ..Default::default()
            }),
            boxed(AgentStopUnconfirmed {
                message: "stop".into(),
                ..Default::default()
            }),
            // Story 5-1: the two memory-guard diagnostics join code 4 — no new
            // exit-code number was minted (DC-4).
            boxed(crate::error::AgentMemoryHotSwap {
                message: "hot-swap".into(),
                ..Default::default()
            }),
            boxed(crate::error::AgentMemoryKindConflict {
                message: "kind-conflict".into(),
                ..Default::default()
            }),
        ] {
            assert_eq!(
                classify(err.as_ref()),
                ExitCode::InvalidState,
                "{err} should be InvalidState (4)",
            );
        }
    }

    #[test]
    fn unsupported_capability_diagnostics_map_to_five() {
        for err in [
            boxed(AgentCapabilityUnsupported {
                message: "unsupported".into(),
                ..Default::default()
            }),
            // AI-7: the dedicated resume-under-unsupported-pause diagnostic joins
            // code 5 — the same capability-unsupported class, no new number (DC-4).
            boxed(crate::error::AgentResumeUnsupported {
                message: "resume-unsupported".into(),
                ..Default::default()
            }),
            boxed(crate::error::AgentOpenUnsupported {
                message: "open-unsupported".into(),
                ..Default::default()
            }),
            boxed(AgentInteractionUnavailable {
                message: "unavailable".into(),
                ..Default::default()
            }),
            // Story 12-1: the detached-start refusal joins code 5 — "cannot be
            // done for this instance" (its engine-observed listener dies with
            // the command), the same unsupported class, no new number (DC-4).
            boxed(AgentDetachRefused {
                message: "detach-refused".into(),
                ..Default::default()
            }),
        ] {
            assert_eq!(
                classify(err.as_ref()),
                ExitCode::Unsupported,
                "{err} should be Unsupported (5)",
            );
        }
    }

    #[test]
    fn timed_out_diagnostic_maps_to_six() {
        let err = boxed(AgentInteractionTimedOut {
            message: "timed out".into(),
            ..Default::default()
        });
        assert_eq!(classify(err.as_ref()), ExitCode::TimedOut);
    }

    #[test]
    fn an_unmapped_error_falls_through_to_the_general_catch_all() {
        // A plain std error that is NONE of the modeled diagnostics must still
        // classify (never panic) — the documented catch-all → General (1), which
        // preserves the pre-4-3 "every runtime error → 1" behavior.
        let err: Box<dyn std::error::Error> = "some other failure".into();
        assert_eq!(classify(err.as_ref()), ExitCode::General);
    }
}
