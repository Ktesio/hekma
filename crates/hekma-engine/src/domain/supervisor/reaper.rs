//! reaper family — split out of the supervisor monolith by story 13-3
//! (epic-13; boundary ratified 2026-09-19, study: Option B). Pure move:
//! additional `impl Supervisor` block, no signature or behavior change.

use super::*;
use crate::domain::liveness::{self, LivenessSignal, WindowDecision};
use crate::domain::runs::ops::RunFate;
use crate::ports::StoreError;

/// Off-lock liveness probe target stamped with the Run/resume identity so a
/// probe collected before a restart or pause/resume cycle is never applied to
/// a different Run or resumed instance (Phase 3A AI-55 fix).
pub(crate) struct LivenessTarget {
    pub(crate) name: InstanceName,
    pub(crate) check: hekma_adapter_api::LivenessCheck,
    pub(crate) home: std::path::PathBuf,
    pub(crate) run_id: RunId,
    pub(crate) launch_generation: u64,
    pub(crate) running_since: std::time::Instant,
}

/// Completed off-lock liveness probe result carrying the target's Run/resume
/// identity and completion timestamp so sibling HTTP latency can never inflate
/// another instance's `failing_since` elapsed window.
pub(crate) struct PrefetchedLiveness {
    pub(crate) run_id: RunId,
    pub(crate) launch_generation: u64,
    pub(crate) running_since: std::time::Instant,
    pub(crate) signal: LivenessSignal,
    pub(crate) probed_at: std::time::Instant,
}

impl Supervisor {
    /// Story 24-3 (the 18-1 deferral): an adopted live process whose row
    /// says `starting` — its host died during the start. Without a declared
    /// readiness probe it is `running` (it outlived the start's survival
    /// window, the same fact `adapter-ready` records). With one, the probe's
    /// answer died with the host: it is adopted as `running` with that said
    /// (`adopted-unconfirmed`), never as if no gate had been declared.
    pub(super) fn settle_adopted_starting(&mut self, registry: &Registry, name: &InstanceName) {
        let gate = registry
            .adapter_launch_facts(name)
            .ok()
            .and_then(|(kind, manifest, _)| {
                crate::adapter::resolve_readiness_probe(&kind, manifest.as_deref())
                    .ok()
                    .flatten()
            });
        let cause = match &gate {
            Some(gate) => TransitionCause::AdoptedUnconfirmed {
                detail: crate::domain::readiness::describe(&gate.probe),
            },
            None => TransitionCause::AdapterReady,
        };
        match self.transition(
            registry,
            name,
            LifecycleState::Starting,
            LifecycleState::Running,
            cause,
        ) {
            Ok(_) if gate.is_some() => self.emit_diagnostic(&format!(
                "{}: its previous host stopped while waiting for the readiness probe; the \
                 live process is adopted as running, but the probe never answered",
                name.as_str()
            )),
            Ok(_) => {}
            Err(err) => self.emit_diagnostic(&format!(
                "{}: adopted while starting, but could not be marked running ({err})",
                name.as_str()
            )),
        }
    }
}

/// The portable classification domain (story 18-3): only a code in
/// `0..=255` can match a declared class — the `[exit_codes]` lists are
/// validated to exactly that domain (the portable exit-code domain: unix
/// exit status carries the low 8 bits), so a Windows code above 255 simply
/// never matches, exactly as the manifest docs state. `None` (a signal
/// exit, a poll failure, an out-of-domain code) never classifies.
fn portable_code(c: i32) -> Option<u16> {
    u16::try_from(c).ok().filter(|code| *code <= 255)
}

/// The exit-code CLASSIFIER (story 18-3): what class — if any — this crash
/// input belongs to. Pure; the reaper's crash path consumes the verdict.
///
/// A classification needs ALL of:
/// * a CODED exit (`CrashInput::Exited(Some(c))`) — signals (`None`), poll
///   failures, and adopted-code-unavailable exits carry no code to classify;
/// * the code in the portable `0..=255` domain (the lists' validated domain);
/// * the manifest's resolved `[exit_codes]` declaring the code (`None`
///   classes — the no-section case, byte-identical — classify nothing);
/// * the prior state EXACTLY `running` (the state gate): classes classify
///   RUNS, not launches — an exit during `starting` is a launch failure on
///   a different path entirely — and a crash out of `paused` rides today's
///   crash path verbatim (the CleanExit edge is `running → stopped`).
fn classify_exit(
    exit_codes: &Option<ExitCodeClasses>,
    crash: &CrashInput,
    state: LifecycleState,
) -> Option<(ExitClass, u16)> {
    if state != LifecycleState::Running {
        return None;
    }
    let CrashInput::Exited(Some(raw)) = crash else {
        return None;
    };
    let code = portable_code(*raw)?;
    let classes = exit_codes.as_ref()?;
    classes.class_of(code).map(|class| (class, code))
}

impl Supervisor {
    /// Clear one instance's consecutive poll-error streak (AI-12). Called at
    /// EVERY [`Supervisor::poll_once`] `running.remove` site and on every fresh
    /// handle insert (start / adopt), so a removed — or replaced — handle can
    /// never bequeath a stale error streak to the instance's next Run.
    pub(super) fn clear_poll_error_streak(&mut self, name: &InstanceName) {
        self.instances.poll_error_streaks.remove(name);
        self.instances.poll_last_errors.remove(name);
    }

    /// Arm the cfg(test) poll-fault seam for `pid`: every `backend.poll` of
    /// the handle with this pid fails with an injected error until this
    /// supervisor is dropped. Lib-test only.
    #[cfg(test)]
    pub(crate) fn arm_poll_fault(&mut self, pid: u32) {
        assert!(
            self.poll_fault_pids.insert(pid),
            "poll fault already armed for pid {pid}"
        );
    }

    /// The injected poll error for `pid`, when the seam is armed (cfg(test)).
    /// `pub(super)`: the stuck-stop retry branch in `lifecycle.rs` fronts the
    /// SAME seam at its own (second) `backend.poll` site, mirroring this
    /// module's phase-1 probe.
    #[cfg(test)]
    pub(super) fn injected_poll_fault(&self, pid: u32) -> Option<BackendError> {
        self.poll_fault_pids
            .contains(&pid)
            .then(|| BackendError::Control {
                op: "poll",
                detail: "injected cfg(test) poll fault (AI-12 wiring seam)".to_string(),
            })
    }

    /// Arm the cfg(test) signal-fault seam for `name`: every `signal_backend`
    /// for this instance fails with an injected error until this supervisor is
    /// dropped. Lib-test only.
    #[cfg(test)]
    pub(crate) fn arm_signal_fault(&mut self, name: InstanceName) {
        assert!(
            self.signal_fault_names.insert(name),
            "signal fault already armed for this instance"
        );
    }

    /// Arm the cfg(test) stop-fault seam for `pid` (coverage second pass,
    /// epic 20-1): the LIVENESS-EXPIRY teardown's force-kill and the
    /// READINESS-TIMEOUT teardown's final-leg stop behave as `fault` for this
    /// pid until this supervisor is dropped. Lib-test only.
    #[cfg(test)]
    pub(crate) fn arm_stop_fault(&mut self, pid: u32, fault: StopFault) {
        self.stop_fault_pids.insert(pid, fault);
    }

    /// The held handle's pid for `name` (cfg(test)) — the key the stop-fault
    /// seam is armed by; `None` when no live handle is held under the name.
    /// Lib-test only (the engine-level fault arming resolves the pid through
    /// this; the supervisor tests reach into `running` directly instead).
    #[cfg(test)]
    pub(crate) fn held_pid(&self, name: &InstanceName) -> Option<u32> {
        self.instances
            .running
            .get(name)
            .map(|supervised| self.shared.backend.pid(&supervised.handle))
    }

    /// The injected stop result for `pid` at a `backend.stop(Duration::ZERO)`
    /// site: `Some` carries the fault's synthesized `Result` (a failed stop,
    /// or the graceful-not-forced lie); `None` means run the REAL stop. An
    /// ASSOCIATED fn over the fault map (not a `&self` method) so a call site
    /// holding a `&mut` handle borrow of `self.instances.running` stays legal.
    /// Mirrors the `injected_poll_fault` wiring shape (cfg(test) only).
    #[cfg(test)]
    pub(super) fn injected_zero_stop(
        faults: &std::collections::HashMap<u32, StopFault>,
        pid: u32,
    ) -> Option<Result<crate::ports::StopOutcome, BackendError>> {
        match faults.get(&pid).copied() {
            Some(StopFault::Fail) => Some(Err(BackendError::Control {
                op: "stop",
                detail: "injected cfg(test) stop fault (epic 20-1 teardown seam)".to_string(),
            })),
            Some(StopFault::GracefulNotForced) => {
                Some(Ok(crate::ports::StopOutcome { forced: false }))
            }
            None => None,
        }
    }

    /// The crash-detection reaper pass (story 1-6, AC-A / AC3 / AC5).
    ///
    /// Polls every held handle via the EXISTING `backend.poll` and reacts to an
    /// unrequested exit: for each instance the store still shows `running` or
    /// `paused` (a `stopping` in flight means an operator stop is under way — NOT
    /// a crash, so it is skipped), applies the EVENT-driven `running → failed`
    /// edge with a [`TransitionCause::Crashed`] (AC5), removes the handle, and
    /// consults the per-instance [`RestartPolicy`] (AD-15):
    /// * [`RestartPolicy::Never`] — leave `failed`; record the crash cause; NO
    ///   restart plan.
    /// * [`RestartPolicy::OnFailure`] — increment the consecutive restart count;
    ///   if it hit the crash-loop threshold ([`is_crash_loop`]) leave `failed`
    ///   with the crash-loop reason and NO plan; otherwise persist the new count
    ///   and return a [`RestartPlan`] with the backoff delay for that attempt.
    ///
    /// Returns the [`RestartPlan`]s the engine cadence should time. SYNC +
    /// cfg-free (the engine calls it via `spawn_blocking` on an interval); it
    /// performs NO sleeping itself. Idempotent per exit: once an instance is
    /// moved to `failed` and its handle removed, a later pass will not see it in
    /// `self.instances.running` again.
    ///
    /// **Persistent poll errors are crash input (AI-12):** a `backend.poll` error
    /// is tolerated as transient only while its PER-INSTANCE consecutive streak
    /// stays below [`MAX_CONSECUTIVE_POLL_ERRORS`] (the
    /// [`poll_verdict`] pure decision). A clean `Alive` read resets the streak,
    /// and every handle removal clears it; an error streak that reaches the
    /// threshold is treated exactly like an observed exit — the instance lands
    /// `failed` with a cause naming the persistent poll failure plus the LAST
    /// error's text (truncated; loop 1) and the Restart Policy applies — instead
    /// of the old silent `Err(_) => None` that could hide a dead handle FOREVER.
    ///
    /// **Systemic guard (AI-12, loop 1):** every held handle is polled ONCE per
    /// tick, up front. An error on MORE THAN ONE handle in the same tick is
    /// corroborated as environmental (a procfs/sysctl-style outage): no streak
    /// increment, one diagnostic, handles stay alive — a fleet-wide poll outage
    /// must never mass-crash running agents through kill-on-drop. Only a handle
    /// erroring ALONE (its peers read fine) accumulates crash-input credit.
    ///
    /// **Declared liveness (story 18-2, PHASE 4):** after crash handling, every
    /// still-held instance whose persisted state is EXACTLY `running` and whose
    /// adapter declared a `[liveness]` check gets ONE attempt per pass (the
    /// shared evaluators — heartbeat mtime read, or ONE `http-get` whose
    /// deadline is `now + HTTP_ATTEMPT_CAP`). A HUNG check therefore stretches
    /// its own pass by up to ~1s; N hung checks stretch it by up to ~Ns — the
    /// attempts run sequentially under the supervisor lock, and ONLY failing
    /// checks pay the cap (a fresh heartbeat costs one stat; an answering
    /// endpoint costs one fast loopback connect). The unifying semantic — the
    /// signal failing CONTINUOUSLY for the declared `max_age_ms` — is the PURE
    /// [`crate::domain::liveness::window_decision`]; expiry drives the EXACT
    /// crash-path sequence below with a [`TransitionCause::Unresponsive`] (the
    /// handle drop kills the hung process — the sanctioned teardown, the AI-12
    /// PersistentPollFailure precedent), and the Restart Policy applies
    /// verbatim. A paused instance is NEVER probed (a suspended process cannot
    /// heartbeat — the exact-`running` guard, silent by design), and an
    /// instance with no declared check behaves byte-identically to before.
    /// Collect `http-get` liveness probe targets for every running instance so
    /// the engine's reaper loop can evaluate network probes concurrently
    /// OFF-LOCK (Phase 3A / PR 3.1). Fast local `heartbeat-file` checks stay
    /// inline in `poll_once_with_liveness` (one microsecond `stat`) so slow
    /// sibling HTTP probes can never age out fast heartbeat windows.
    pub(crate) fn collect_liveness_targets(&self, registry: &Registry) -> Vec<LivenessTarget> {
        self.instances
            .running
            .iter()
            .filter_map(|(name, supervised)| {
                let check = supervised.liveness_check.as_ref()?;
                if !matches!(check, hekma_adapter_api::LivenessCheck::HttpGet { .. }) {
                    return None;
                }
                let running = registry
                    .lookup(name)
                    .is_ok_and(|inst| inst.state == LifecycleState::Running);
                if !running {
                    return None;
                }
                Some(LivenessTarget {
                    name: name.clone(),
                    check: check.clone(),
                    home: registry.agent_home(name),
                    run_id: supervised.run_id.clone(),
                    launch_generation: supervised.launch_generation,
                    running_since: supervised.running_since,
                })
            })
            .collect()
    }

    pub fn poll_once(&mut self, registry: &Registry) -> Vec<RestartPlan> {
        self.poll_once_with_liveness(registry, None)
    }

    /// Run one reaper poll pass, consuming any `prefetched_liveness` probe
    /// signals evaluated concurrently off-lock so `http-get` liveness timeouts
    /// never hold the global engine locks.
    pub(crate) fn poll_once_with_liveness(
        &mut self,
        registry: &Registry,
        prefetched_liveness: Option<&std::collections::HashMap<InstanceName, PrefetchedLiveness>>,
    ) -> Vec<RestartPlan> {
        // First, INGEST self-reported usage from every running instance's captured
        // output (story 3-1): the reaper is the natural cadence for draining the
        // agent-output log into the Usage Ledger while an instance is `running`.
        // Best-effort per instance; a drain hiccup never blocks crash detection.
        self.drain_usage_all(registry);
        // Then PUBLISH and ACT on the shared proxy's committed closes (story
        // 23-1): each proxied call's usage row and budget evaluation already
        // committed in the store writer; the inbox carries them here in
        // commit order (usage event, breaches, Run events, then pause/stop).
        self.drain_proxy_inbox(registry);
        // Story 23-1 (cross-process freshness): a foreign engine's commits
        // (a revocation, a binding, a Run end) reach the published snapshot
        // here, off the hot path — once per changed tick.
        if let Err(err) = registry.poll_foreign_commits() {
            self.emit_diagnostic(&format!(
                "a foreign engine's changes could not be reloaded into the Run snapshot \
                 ({err}); it stays at its last good state until the next change"
            ));
        }

        // Then DRAIN each running acp instance's surfaced notices (story 14-1,
        // spine AD-19): malformed lines, permission denials, usage updates,
        // unhandled messages, and stream-end facts the reader thread queued
        // WITHOUT ever taking the supervisor lock. Emitted here through
        // `emit_diagnostic` (the choke point — we hold the lock), bounded by
        // the queue cap per instance.
        self.drain_acp_notices_all();

        // Story 22-4: record each Shim's new bypass report on its Run.
        self.record_bypass_reports(registry);

        // Snapshot the currently-held names (we mutate self.instances.running as we react).
        let names: Vec<InstanceName> = self.instances.running.keys().cloned().collect();
        let mut plans = Vec::new();

        // FIRST — drain restart plans QUEUED by the start path (Epic 18): an
        // exit observed during a readiness-probe wait landed its crash
        // transition inline and queued the plan; this pass hands it to the
        // engine cadence, which times the backoff exactly as for
        // reaper-detected crashes. Draining BEFORE phase 1 keeps the restart
        // attempt nearest in time to the failure that scheduled it.
        plans.append(&mut self.drain_pending_restarts());

        // PHASE 1 — poll EVERY held handle in the SAME tick (AI-12, loop 1).
        // Liveness reads happen up front, BEFORE any crash handling, so the pass
        // can CORROBORATE: a poll error that shows up on MULTIPLE handles in one
        // tick is a backend/environment-wide condition (a procfs/sysctl-style
        // outage), never a per-handle fault — and tripping every streak then
        // would mass-crash the fleet on kill-on-drop handles (the
        // graceful-degradation gate forbids it). The chosen guard is same-tick
        // cross-handle corroboration (the error-classification alternative was
        // evaluated: the port carries no environment-vs-handle distinction an
        // OS backend could honestly report, so corroboration is the provable
        // shape). A single handle erroring alone stays on the streak path: an
        // un-pollable HANDLE amid readable peers is exactly the crash signal
        // AI-12 exists to surface.
        let mut outcomes: Vec<(InstanceName, PollOutcome)> = Vec::with_capacity(names.len());
        let mut shims_lost: Vec<InstanceName> = Vec::new();
        for name in &names {
            // AI-12 wiring seam (cfg(test)): the armed pid's poll fails with an
            // injected error — the fault-injection front for the backend's poll
            // (see the `poll_fault_pids` field docs). The pid read + the seam
            // probe run on short immutable borrows BEFORE the mutable handle
            // borrow below.
            #[cfg(test)]
            {
                let pid = self
                    .instances
                    .running
                    .get(name)
                    .map(|supervised| self.shared.backend.pid(&supervised.handle));
                if let Some(err) = pid.and_then(|pid| self.injected_poll_fault(pid)) {
                    outcomes.push((name.clone(), PollOutcome::Errored(err)));
                    continue;
                }
            }
            let Some(supervised) = self.instances.running.get_mut(name) else {
                continue;
            };
            let held_by_shim = self.shared.backend.is_shim(&supervised.handle);
            let outcome = match self.shared.backend.poll(&mut supervised.handle) {
                Ok(ProcessStatus::Alive) => PollOutcome::Alive,
                Ok(ProcessStatus::Exited { code }) => PollOutcome::Exited(code),
                Err(err) => PollOutcome::Errored(err),
            };
            // Story 24-3 (T4): the Shim died and its agent lives on, now held
            // directly.
            if held_by_shim && !self.shared.backend.is_shim(&supervised.handle) {
                shims_lost.push(name.clone());
            }
            outcomes.push((name.clone(), outcome));
        }
        for name in shims_lost {
            self.emit_diagnostic(&format!(
                "{}: its Shim is gone, but the agent is still running; it is supervised directly \
                 from now on (no input over stdin, and it no longer outlives this host)",
                name.as_str()
            ));
        }

        // PHASE 2 — same-tick corroboration (AI-12 amendment a). Count how many
        // DISTINCT handles errored this tick; more than one ⇒ environmental.
        let errored = outcomes
            .iter()
            .filter(|(_, outcome)| matches!(outcome, PollOutcome::Errored(_)))
            .count();
        let mut environmental_tick = errored > 1;
        if environmental_tick {
            // AI-12 (loop 2): blanket environmental immunity is bounded. A pair
            // of handles that errors together EVERY tick (one broken, one flaky
            // — or a real outage that outlives the cap) must not keep crash
            // detection defeated forever, so past the cap the per-handle streak
            // path resumes and trips normally a few ticks later. The escalation
            // diagnostic fires ONCE, on the transition tick.
            self.consecutive_environmental_ticks =
                self.consecutive_environmental_ticks.saturating_add(1);
            if self.consecutive_environmental_ticks > MAX_CONSECUTIVE_ENVIRONMENTAL_TICKS {
                environmental_tick = false;
                if self.consecutive_environmental_ticks == MAX_CONSECUTIVE_ENVIRONMENTAL_TICKS + 1 {
                    let escalation = format!(
                        "environmental poll failure has persisted for \
                         {MAX_CONSECUTIVE_ENVIRONMENTAL_TICKS} consecutive ticks — no longer \
                         treated as a transient environment-wide condition; per-handle \
                         crash-input credit resumes (an un-pollable handle will be \
                         crash-detected again)"
                    );
                    self.emit_diagnostic(&escalation);
                }
            }
        } else {
            self.consecutive_environmental_ticks = 0;
        }
        if environmental_tick {
            // Record each error's text (a later, genuinely per-handle streak may
            // still want it in a crash cause) but grant NO crash-input credit:
            // every streak stays where it is and every handle stays alive.
            for (name, outcome) in &outcomes {
                if let PollOutcome::Errored(err) = outcome {
                    self.instances.poll_last_errors.insert(
                        name.clone(),
                        truncate_for_cause(&err.to_string(), POLL_ERROR_CAUSE_MAX_CHARS),
                    );
                }
            }
            let errors: Vec<String> = outcomes
                .iter()
                .filter_map(|(name, outcome)| match outcome {
                    PollOutcome::Errored(err) => Some(format!(
                        "{}: {}",
                        name.as_str(),
                        truncate_for_cause(&err.to_string(), POLL_ERROR_CAUSE_MAX_CHARS)
                    )),
                    _ => None,
                })
                .collect();
            let environmental = format!(
                "environmental poll failure: {errored} of {} held handles failed backend.poll \
                 in the same tick — a backend/environment-wide condition, not a per-handle \
                 fault; treating every one as transient (no crash-input credit, no streak \
                 increment, handles stay alive). Errors: {}",
                outcomes.len(),
                errors.join("; "),
            );
            self.emit_diagnostic(&environmental);
        }

        // PHASE 3 — per-name handling (unchanged crash semantics, now fed by the
        // corroborated outcomes). `held_handles` feeds the sole-handle caveat:
        // a handle that trips with no peers could never be corroborated.
        let held_handles = names.len();
        for (name, outcome) in outcomes {
            // What the reaper treats as the crash input: a real observed exit
            // (with the code the backend reported, `None` if unknown), or — new
            // under AI-12 — a persistent poll failure (no exit code exists; the
            // recorded cause says so). Everything else keeps polling.
            let crash = match outcome {
                PollOutcome::Alive => {
                    self.clear_poll_error_streak(&name);
                    continue;
                }
                PollOutcome::Exited(code) => {
                    self.clear_poll_error_streak(&name);
                    CrashInput::Exited(code)
                }
                // Environmental tick: this error was already corroborated as
                // environment-wide above (diagnostic emitted, text recorded) —
                // grant no crash-input credit and keep the handle alive.
                PollOutcome::Errored(_) if environmental_tick => continue,
                PollOutcome::Errored(err) => {
                    // Record the error's text FIRST (AI-12b): whatever the
                    // verdict, a later persistent trip must carry this why.
                    self.instances.poll_last_errors.insert(
                        name.clone(),
                        truncate_for_cause(&err.to_string(), POLL_ERROR_CAUSE_MAX_CHARS),
                    );
                    // A clean Alive read clears the handle's consecutive
                    // poll-error streak; an error increments it and, once it
                    // reaches MAX_CONSECUTIVE_POLL_ERRORS, becomes crash input
                    // instead of the old silent `Err(_) => None` that swallowed
                    // every error forever. Reap on exit is done inside `poll`.
                    let (verdict, streak) = poll_verdict(
                        self.instances
                            .poll_error_streaks
                            .get(&name)
                            .copied()
                            .unwrap_or(0),
                        Err(err),
                    );
                    match verdict {
                        PollVerdict::TransientError => {
                            self.instances
                                .poll_error_streaks
                                .insert(name.clone(), streak);
                            continue;
                        }
                        PollVerdict::PersistentError => {
                            self.instances
                                .poll_error_streaks
                                .insert(name.clone(), streak);
                            CrashInput::PersistentPollFailure {
                                sole_handle: held_handles == 1,
                            }
                        }
                        // Unreachable by construction: `poll_verdict` maps an
                        // `Err` input to one of the two error verdicts only.
                        PollVerdict::Alive | PollVerdict::Exited(_) => {
                            unreachable!("an Err poll cannot yield a clean verdict")
                        }
                    }
                }
            };
            // The process exited (or the handle went permanently un-pollable):
            // drain any usage it emitted right before dying, so a final batch is
            // not lost between "agent printed it" and this reap. TERMINAL drain —
            // the process is dead, so consume a final newline-less usage line to
            // end-of-log instead of stranding it (H1). On the poll-failure path
            // the process is not PROVEN dead, but the handle is about to be
            // dropped (which kills the group), so this is the last chance to
            // capture the flushed tail; a truncated mid-write line fails the
            // sentinel parse and is skipped, and the DB dedup key backstops the
            // rest. Story 14-3 (T3): an acp instance's stderr sentinel channel
            // drains here too, under the same terminal rule (its own cursor).
            self.drain_self_reported_for(registry, &name, DrainMode::Terminal);
            // Story 23-1: the proxy's committed closes publish before the
            // crashed Run is torn down.
            self.drain_proxy_inbox(registry);
            // Story 17-4: in metadata mode the raw capture files leave the disk
            // with the Run — the final usage pass above has already parsed them
            // (metadata parses before unlink). Covers the crash, stuck-stopping,
            // and silent-drop branches below uniformly: every one of them ends
            // this Run. Best-effort, surfaced failure.
            self.unlink_raw_logs_if_metadata(registry, &name);

            // Read the store state: only an instance the store still shows
            // running/paused is an UNREQUESTED crash. A `stopping` (operator
            // stop) or any other state is not a crash — drop the (now-dead)
            // handle without a `failed` transition.
            let state = match registry.lookup(&name) {
                Ok(inst) => inst.state,
                // The row is gone (removed concurrently) — just drop the handle.
                Err(_) => {
                    self.clear_poll_error_streak(&name);
                    // 18-3 review: the row's chain is over with the row —
                    // drop its requested-recycle streak too (no leak).
                    self.instances.requested_restart_streaks.remove(&name);
                    self.instances.requested_recycle_timestamps.remove(&name);
                    self.instances.running.remove(&name);
                    continue;
                }
            };
            if !matches!(state, LifecycleState::Running | LifecycleState::Paused) {
                // Requested stop (or already-terminal) — not a crash.
                //
                // Fix pass (review of #80 follow-up — the CRITICAL finding,
                // self-healing requirement): if this handle's PRIOR stop
                // attempt sent SIGKILL but could not confirm death within
                // KILL_CONFIRM_TIMEOUT (`stop_unconfirmed` — set ONLY by
                // that specific path, see `stop_inner`'s docs) and the store
                // still shows `stopping`, THIS poll's own observed `Exited`
                // is the reconciliation event the stuck stop() call itself
                // could not wait for: finalize `stopping -> stopped` here
                // rather than silently dropping the handle, so the row does
                // not stay permanently stuck even if no operator ever
                // retries `stop` manually. This is DELIBERATELY narrower
                // than "any exit while stopping" — an ordinary in-flight
                // (non-stuck) stop() call ALWAYS finalizes this transition
                // itself upon its own return, so only the
                // stuck-then-abandoned case needs the reaper's help; every
                // OTHER "not a crash" exit (mirrored by
                // `poll_once_ignores_an_exit_during_a_requested_stop_not_a_crash`,
                // which never sets `stop_unconfirmed`) keeps its EXISTING,
                // unchanged silent-drop behavior.
                let stuck_stopping = state == LifecycleState::Stopping
                    && self
                        .instances
                        .running
                        .get(&name)
                        .is_some_and(|s| s.stop_unconfirmed);
                if stuck_stopping {
                    let log_capture = self
                        .instances
                        .running
                        .get(&name)
                        .and_then(|s| self.shared.backend.log_capture(&s.handle));
                    // Story 14-1: surface any queued acp notices BEFORE the
                    // connection drops with the handle.
                    self.drain_acp_notices_for(&name);
                    self.clear_poll_error_streak(&name);
                    // 18-3 review: a stop ends any requested-recycle chain —
                    // drop its streak too (no leak; the next start paces
                    // from the base).
                    self.instances.requested_restart_streaks.remove(&name);
                    self.instances.requested_recycle_timestamps.remove(&name);
                    self.instances.running.remove(&name);
                    // Story 14-2: the settle retains an acp session id (see
                    // the ordinary stop path); identical to a clear otherwise.
                    if registry.settle_spawn_record(&name).is_ok() {
                        let _ = self.transition_with_log_capture(
                            registry,
                            &name,
                            LifecycleState::Stopping,
                            LifecycleState::Stopped,
                            TransitionCause::stop_forced(
                                "SIGKILL was sent by an earlier stop attempt; the \
                                 crash-detection reaper confirmed the process's death on a \
                                 later poll (it may have been stuck in an OS-level I/O wait \
                                 that has since cleared)",
                            ),
                            log_capture,
                            RunFate::Terminal,
                        );
                    }
                    continue;
                }
                // Story 14-1: surface any queued acp notices before the
                // requested-stop handle drop (the reader's EOF notice).
                self.drain_acp_notices_for(&name);
                self.clear_poll_error_streak(&name);
                // 18-3 review: a stop ends any requested-recycle chain —
                // drop its streak too (no leak; the next start paces
                // from the base).
                self.instances.requested_restart_streaks.remove(&name);
                self.instances.requested_recycle_timestamps.remove(&name);
                self.instances.running.remove(&name);
                continue;
            }

            // A crash. Consult the Restart Policy FIRST (so a terminal outcome —
            // `never` or crash-loop — can enrich the recorded crash cause), then
            // apply running/paused → failed with that detail (AC5).
            //
            // Story 4-2, Task 4: capture the log_capture BEFORE removing the
            // entry below — same reasoning as `stop_inner`'s terminal
            // transition (the default `self.transition(...)` lookup would
            // otherwise miss it).
            //
            // AI-13: read the `adopted` flag BEFORE the remove below — an adopted
            // handle is not the engine's child, so a `code: None` exit means "the
            // exit code is UNAVAILABLE", and the cause must say so instead of
            // asserting a signal termination it cannot prove.
            let adopted = self.instances.running.get(&name).is_some_and(|s| s.adopted);
            let crash_log_capture = self
                .instances
                .running
                .get(&name)
                .and_then(|s| self.shared.backend.log_capture(&s.handle));
            // AI-12b: capture the last poll error's text BEFORE the bookkeeping
            // clear below (the cause build needs it).
            let last_poll_error = self.instances.poll_last_errors.get(&name).cloned();
            // Story 18-3: read the CLASSIFICATION inputs BEFORE the remove
            // below — the declared classes (the per-Run lens), the prior
            // state, and the stability anchor. The state gate: the classes
            // classify RUNS, so ONLY a coded exit out of EXACTLY `running`
            // classifies (a crash out of `paused` stays today's crash path
            // verbatim — the CleanExit edge is `running → stopped`, and a
            // pause-interval never counts toward stability), and the anchor
            // is measured only on that same gate.
            let (exit_codes, running_for) = match self.instances.running.get(&name) {
                Some(supervised) => {
                    let running_for = (state == LifecycleState::Running)
                        .then(|| supervised.running_since.elapsed());
                    (supervised.exit_codes.clone(), running_for)
                }
                None => (None, None),
            };
            let classified = classify_exit(&exit_codes, &crash, state);
            // Story 14-1: surface any queued acp notices before the crashed
            // instance's connection drops with the handle (the reader's EOF /
            // malformed-line / permission facts must not die silently with it).
            self.drain_acp_notices_for(&name);
            self.clear_poll_error_streak(&name);
            if let Some((ExitClass::Clean, code)) = classified {
                // CLEAN EXIT (story 18-3): the agent finished ON PURPOSE on a
                // declared code — the requested-stop shape. The streak of
                // restart-requested recycles ends here too (the Run ended in
                // a declared-clean place; the next relaunch chain starts at
                // the base). Settle the record like a requested stop (an
                // established acp session id is retained for the next
                // start), transition `running → stopped` with the CleanExit
                // cause, NO plan, NO counter action — the operator's next
                // fresh start is the counter reset, exactly as it has always
                // been.
                self.instances.requested_restart_streaks.remove(&name);
                self.instances.requested_recycle_timestamps.remove(&name);
                self.instances.running.remove(&name);
                // Story 14-2: the settle retains an acp session id (see the
                // ordinary stop path); identical to a clear otherwise. A
                // store hiccup degrades to the pre-18-3 silence — the record
                // fails to settle, and a later open's reconcile finds no live
                // PID (honest).
                let _ = registry.settle_spawn_record(&name);
                // 18-3 review: the log-dir prep is BEST-EFFORT here (the
                // same posture as the crash path below) — the durable
                // state leads, so a failed prep degrades to a missing
                // agent.log dir for THIS stop, never a blocked transition.
                // A swallowed-`is_err()` empty block read as unhandled
                // control flow; this says the `Err` is accepted, on
                // purpose, right where it happens.
                let _ = self.ensure_log_dir(registry, &name);
                let _ = self.transition_with_log_capture(
                    registry,
                    &name,
                    LifecycleState::Running,
                    LifecycleState::Stopped,
                    TransitionCause::clean_exit(code),
                    crash_log_capture,
                    RunFate::Terminal,
                );
                continue;
            }
            self.instances.running.remove(&name);
            let base_detail = match crash {
                // AI-12: the handle went permanently un-pollable — the recorded
                // cause names the persistent poll failure, never a fabricated
                // exit. Loop 1: it also carries the LAST poll error's text
                // (truncated) so the operator gets the actual why.
                CrashInput::PersistentPollFailure { sole_handle } => {
                    let last = last_poll_error
                        .as_deref()
                        .unwrap_or("no error text recorded");
                    // AI-12 (loop 2): a lone held handle's errors could never be
                    // cross-checked against peers, so the cause says the
                    // single-handle caveat out loud instead of asserting a
                    // per-handle fault it cannot prove.
                    let corroboration = if sole_handle {
                        " — this was the ONLY held handle, so the error could not be \
                         corroborated against peers; if it recurs across restarts, check the \
                         platform's process-table source (procfs/sysctl) before blaming the \
                         agent"
                    } else {
                        ""
                    };
                    format!(
                        "persistent poll failure: {MAX_CONSECUTIVE_POLL_ERRORS} consecutive \
                         backend.poll errors — the handle's liveness could no longer be read, \
                         so it is not trusted as alive; last error: {last}{corroboration}"
                    )
                }
                CrashInput::Exited(Some(c)) => {
                    format!("process exited unexpectedly with code {c}")
                }
                // AI-13: an adopted process's exit code is unrecoverable on
                // UNIX (it is not this engine's child — only a parent gets an
                // ExitStatus), so THIS arm is the Unix-shaped case: the cause
                // says the code is unavailable and why, instead of asserting a
                // signal termination it cannot prove. On WINDOWS this arm is
                // reachable only when the code is GENUINELY unreadable: the
                // adopted handle's poll (backends/windows reap_if_exited)
                // reads the real exit code via GetExitCodeProcess, so a
                // Windows adopted exit normally lands in the `Exited(Some)`
                // arm above carrying its true code (the story-11-5 closure of
                // the 11-1 Windows-half defer). The parentheticals are the
                // shared fragments (issue #387) so the release pass's
                // released-exit reconcile words the same two shapes identically.
                CrashInput::Exited(None) if adopted => {
                    format!("process exited unexpectedly ({CODE_LESS_ADOPTED_FRAGMENT})")
                }
                CrashInput::Exited(None) => {
                    format!("process exited unexpectedly ({CODE_LESS_SIGNAL_FRAGMENT})")
                }
            };
            // Story 18-3: the classified branches pick the cause + the policy
            // consult; the unclassified majority takes the verbatim crash path.
            let (transition_cause, plan) = match classified {
                Some((ExitClass::RestartRequested, code)) => {
                    // The agent ASKED for a relaunch on a declared code: the
                    // crash-path dance (terminal transition + plan, backoff
                    // VERBATIM arithmetic) with the `restart-requested` cause
                    // — but the consecutive-failure counter is NOT charged
                    // and `is_crash_loop` is never consulted (a declared
                    // recycle chain can NEVER trip the terminal; docs state
                    // the operator contract honestly). `Never` still
                    // outranks the adapter's ask (terminal `failed`, no
                    // plan). The classification detail names the declared
                    // class — and on a `never` outcome the policy verdict
                    // rides the same detail so the failed landing explains
                    // itself.
                    let plan = self.plan_requested_restart(registry, &name, code);
                    let detail = match &plan {
                        // 18-3 review: the recycle depth rides the cause —
                        // the pacing is surfaced, not silent.
                        Some((_, depth)) => {
                            format!("declared class `restart_requested`; requested-recycle {depth}")
                        }
                        None => {
                            let policy = registry
                                .spawn_record(&name)
                                .ok()
                                .flatten()
                                .map(|r| r.restart_policy)
                                .unwrap_or_default();
                            if policy.restarts_on_crash() {
                                format!(
                                    "declared class `restart_requested`; recycle-rate breaker \
                                     tripped (>{} requested recycles in {}s) — not restarting",
                                    crate::domain::restart::MAX_REQUESTED_RECYCLES_PER_WINDOW,
                                    crate::domain::restart::REQUESTED_RECYCLE_WINDOW.as_secs()
                                )
                            } else {
                                "declared class `restart_requested`; restart policy is \
                                 'never' — not restarting (the operator's policy outranks \
                                 the adapter's ask)"
                                    .to_string()
                            }
                        }
                    };
                    (
                        TransitionCause::restart_requested_with_detail(code, detail),
                        plan.map(|(plan, _)| plan),
                    )
                }
                _ => {
                    // Unclassified: today's charged crash path verbatim —
                    // the stable-window reset (when the just-ended run had
                    // held `running` ≥ the engine's window) joins the plan
                    // inside.
                    let decision = self.plan_restart(registry, &name, &base_detail, running_for);
                    (
                        TransitionCause::crashed(decision.crash_cause.clone()),
                        decision.plan,
                    )
                }
            };
            if self.ensure_log_dir(registry, &name).is_err() {
                // If we cannot even prepare the log dir, still persist the state
                // so the durable state leads; skip the event append best-effort.
            }
            // The recorded crash cause carries the full story: the exit detail,
            // plus (on a terminal outcome) the policy conclusion (crash-loop, or
            // "policy is never — not restarting"). This is what `instance_status`
            // falls back to for the failed cause once the terminal record is
            // cleared (AC9). Story 18-3: a classified exit carries its OWN
            // cause (`restart-requested`) instead of `crashed` — the class is
            // the story.
            if self
                .transition_with_log_capture(
                    registry,
                    &name,
                    state,
                    LifecycleState::Failed,
                    transition_cause,
                    crash_log_capture,
                    if plan.is_some() {
                        RunFate::Relaunching
                    } else {
                        RunFate::Terminal
                    },
                )
                .is_err()
            {
                // Persisting the crash transition failed; leave the record for a
                // later reconcile and move on (do not panic the reaper).
                continue;
            }

            if let Some(plan) = plan {
                plans.push(plan);
            }
        }

        // PHASE 4 — DECLARED LIVENESS (story 18-2). After crash handling: any
        // handle phase 3 reaped is gone from `self.instances.running`, so this snapshot
        // holds only the SURVIVING instances. Each one whose adapter declared
        // a `[liveness]` check and whose persisted state is EXACTLY `running`
        // gets ONE attempt per pass (see the tick-stretch honesty in this
        // fn's docs). The window bookkeeping is the PURE
        // `WindowDecision`; expiry runs the crash-path sequence verbatim.
        let surviving: Vec<InstanceName> = self.instances.running.keys().cloned().collect();
        for name in surviving {
            // Read the declared check + the open window + identity up front, so
            // the mutable borrows below start clean.
            let (check, failing_since_instant, run_id, launch_generation, running_since) = {
                let Some(supervised) = self.instances.running.get(&name) else {
                    continue;
                };
                match &supervised.liveness_check {
                    Some(check) => (
                        check.clone(),
                        supervised.liveness_failing_since,
                        supervised.run_id.clone(),
                        supervised.launch_generation,
                        supervised.running_since,
                    ),
                    // No declared check: process liveness only — the
                    // byte-identical pre-1.1.0 behavior (and the adopted
                    // instance whose resolution failed: ONE diagnostic at
                    // adoption already said so, silent thereafter).
                    None => continue,
                }
            };
            // The paused guard: ONLY an instance the store shows EXACTLY
            // `running` is probed. A paused instance is never probed (a
            // suspended process cannot heartbeat — SIGSTOP, or a Windows
            // pause that was a no-op: neither may fail the agent), and a
            // `stopping`/terminal row is somebody else's transition. SILENT
            // skip by design — a pause is a normal state, not a degradation.
            //
            // Review round 1 (P2): a store-read ERROR is its own arm — the
            // state is UNREADABLE, which is not evidence the instance is not
            // running, so the check is PAUSED for this tick (never fail an
            // instance on an unreadable state) and the degradation is
            // SURFACED once per episode: the first Err for a name emits ONE
            // diagnostic; further Errs stay silent (no per-tick spam while
            // the store is down) until a read recovers — an Ok clears the
            // episode silently and checks resume.
            #[cfg(test)]
            if self.liveness_lookup_fault_names.contains(&name) {
                // cfg(test) seam (P2's driver): behave exactly like a store
                // read failure, deterministically (a real outage cannot be
                // staged in-process). The SAME episode bookkeeping as the
                // real Err arm — the seam exercises the whole arm, not just
                // the diagnostic.
                if self
                    .instances
                    .liveness_lookup_err_names
                    .insert(name.clone())
                {
                    self.emit_liveness_lookup_degraded(
                        &name,
                        "injected cfg(test) liveness-lookup fault (store read failed)",
                    );
                }
                continue;
            }
            match registry.lookup(&name) {
                Ok(instance) => {
                    // A successful read ends the degraded-read episode (if
                    // one was open) — silently; recovery is not news, the
                    // ONE degradation diagnostic already covered it.
                    self.instances.liveness_lookup_err_names.remove(&name);
                    if instance.state != LifecycleState::Running {
                        continue;
                    }
                }
                Err(lookup_err) => {
                    if self
                        .instances
                        .liveness_lookup_err_names
                        .insert(name.clone())
                    {
                        // First Err THIS episode: the ONE diagnostic.
                        self.emit_liveness_lookup_degraded(&name, &lookup_err.to_string());
                    }
                    continue;
                }
            }
            let max_age_ms = check.max_age_ms();
            let matched_prefetched =
                prefetched_liveness
                    .and_then(|map| map.get(&name))
                    .filter(|p| {
                        p.run_id == run_id
                            && p.launch_generation == launch_generation
                            && p.running_since == running_since
                    });
            let (failing_now, failing_since) = match matched_prefetched {
                Some(p) => (
                    p.signal == LivenessSignal::Failing,
                    failing_since_instant.map(|since| p.probed_at.saturating_duration_since(since)),
                ),
                None => (
                    liveness::evaluate(&check, &registry.agent_home(&name))
                        == LivenessSignal::Failing,
                    failing_since_instant.map(|since| since.elapsed()),
                ),
            };
            match liveness::window_decision(failing_since, failing_now, max_age_ms) {
                WindowDecision::Healthy => {}
                WindowDecision::WithinWindow { .. } => {
                    // A transient blip inside the window: silent — it is none
                    // of the operator's business until it persists.
                }
                WindowDecision::StartWindow => {
                    // FIRST failing attempt: open the window, emit the ONE
                    // first-failure diagnostic (surfaced, not silent — the
                    // operator sees the window open while there is still time
                    // to care).
                    //
                    // Review round 1 (P6): the pair is BOUNDED. Once this Run
                    // has flapped through the diagnostic budget (3 full
                    // open→recover cycles), further window-opens open
                    // SILENTLY — the ONE suppression note (emitted at the
                    // third recovery) already said the signal is flapping.
                    // The window itself always opens and always still
                    // expires; only the chatter is bounded.
                    let suppressed = {
                        let Some(supervised) = self.instances.running.get_mut(&name) else {
                            continue;
                        };
                        supervised.liveness_failing_since = Some(std::time::Instant::now());
                        supervised.liveness_reopens >= LIVENESS_REOPEN_DIAGNOSTIC_BUDGET
                    };
                    if !suppressed {
                        self.emit_diagnostic(&format!(
                            "{}: declared liveness check failing ({}) — the window is open; \
                             failing continuously for {}ms fails the instance",
                            name.as_str(),
                            liveness::describe(&check),
                            max_age_ms,
                        ));
                    }
                }
                WindowDecision::Recovered => {
                    // The signal came back inside the window: close the
                    // window, emit the ONE recovery diagnostic (a failing
                    // agent that came back is exactly what an operator wants
                    // to know about).
                    //
                    // Review round 1 (P6): count the completed flap cycle.
                    // Recoveries inside the diagnostic budget (the first 3)
                    // each emit; AT the third, ONE flap note explains that
                    // further reopen diagnostics are suppressed; later
                    // recoveries are silent (the operator has been told).
                    let reopens = {
                        let Some(supervised) = self.instances.running.get_mut(&name) else {
                            continue;
                        };
                        supervised.liveness_failing_since = None;
                        supervised.liveness_reopens = supervised.liveness_reopens.saturating_add(1);
                        supervised.liveness_reopens
                    };
                    if reopens <= LIVENESS_REOPEN_DIAGNOSTIC_BUDGET {
                        self.emit_diagnostic(&format!(
                            "{}: declared liveness check recovered ({}) — the failure window \
                             closed before expiring",
                            name.as_str(),
                            liveness::describe(&check),
                        ));
                    }
                    if reopens == LIVENESS_REOPEN_DIAGNOSTIC_BUDGET {
                        // Exactly once (the count never revisits this value).
                        self.emit_diagnostic(&format!(
                            "{}: further liveness-window reopen diagnostics suppressed \
                             (the signal is flapping; the window still never expires while \
                             it recovers)",
                            name.as_str()
                        ));
                    }
                }
                WindowDecision::Expired { failing_for_ms } => {
                    // UNRESPONSIVE. The crash-path sequence verbatim (phase 3's
                    // terminal drains → capture → notices → remove → policy
                    // consult → transition), with the `unresponsive` cause and
                    // the guaranteed-Running prior state — plus the review
                    // round 1 hardenings: the detached-handle force-kill (P4),
                    // the onset honesty (P7), the detail-carrying cause (P8),
                    // and the GUARDED commit (P3).
                    let check_desc = liveness::describe(&check);
                    self.drain_self_reported_for(registry, &name, DrainMode::Terminal);
                    self.drain_proxy_inbox(registry);
                    self.unlink_raw_logs_if_metadata(registry, &name);
                    // Story 18-3: capture the stability anchor BEFORE the
                    // remove below — the unresponsive expiry is a CHARGED
                    // class, so a run that had held `running` ≥ the engine's
                    // stable window resets the counter first (this failure
                    // charges as #1). The phase-4 gate guarantees the
                    // persisted state is EXACTLY `running`, so the anchor
                    // always measures here.
                    let running_for = self
                        .instances
                        .running
                        .get(&name)
                        .map(|s| s.running_since.elapsed());
                    // Capture BEFORE the remove — the drop of the (possibly
                    // hung) handle is the sanctioned teardown (kill-on-drop,
                    // the AI-12 PersistentPollFailure precedent: a wedged
                    // agent will not stop on request, and a bounded-stop
                    // ladder must not wedge the reaper).
                    let liveness_log_capture = self
                        .instances
                        .running
                        .get(&name)
                        .and_then(|s| self.shared.backend.log_capture(&s.handle));
                    self.drain_acp_notices_for(&name);
                    self.clear_poll_error_streak(&name);
                    // P4 (review round 1): a DETACHED handle has NO
                    // kill-on-drop — dropping it below would release the
                    // handle and leave the wedged process RUNNING (holding
                    // its ports, still unresponsive — the "failure" would be
                    // bookkeeping, not teardown). The disarm flag's single
                    // source is the spawn record (spawn and adopt both pass
                    // it); when it says detached and the process is still
                    // ALIVE, escalate to the stop ladder's final leg (a
                    // zero-window stop is SIGKILL + confirm on unix) BEFORE
                    // the removal — the same escalation shape the
                    // readiness-timeout teardown uses (18-1 review E2). A
                    // non-detached (owned) handle keeps the kill-on-drop
                    // drop, unchanged.
                    let detached = registry
                        .spawn_record(&name)
                        .ok()
                        .flatten()
                        .map(|record| record.detach)
                        .unwrap_or(false);
                    if detached {
                        if let Some(supervised) = self.instances.running.get_mut(&name) {
                            // AI-18 honesty (windows-latest triage 2026-10-24):
                            // every path here that does NOT kill a live wedge
                            // must SAY so — a silent skip leaves the wedged
                            // process running (holding its ports) while the
                            // failure commit says teardown happened. The two
                            // silent shapes below each get a named diagnostic:
                            // a poll that did not answer `Alive`, and a
                            // zero-window stop that reports a GRACEFUL outcome
                            // (the backend reaped an exit on the way in — for
                            // a process that just polled alive, that is the
                            // silent-skip signature).
                            let poll = {
                                // AI-12 wiring seam (cfg(test)) at the P4
                                // teardown poll site (mirrors the stuck-stop
                                // retry branch's second poll site): the armed
                                // pid's poll fails here too, driving the
                                // did-not-poll-alive skip arm below.
                                #[cfg(test)]
                                let poll = {
                                    let pid = self.shared.backend.pid(&supervised.handle);
                                    if self.poll_fault_pids.contains(&pid) {
                                        Err(BackendError::Control {
                                            op: "poll",
                                            detail: "injected cfg(test) poll fault \
                                                     (AI-12 wiring seam)"
                                                .to_string(),
                                        })
                                    } else {
                                        self.shared.backend.poll(&mut supervised.handle)
                                    }
                                };
                                #[cfg(not(test))]
                                let poll = self.shared.backend.poll(&mut supervised.handle);
                                poll
                            };
                            if matches!(poll, Ok(ProcessStatus::Alive)) {
                                // Coverage-second-pass wiring seam (cfg(test)):
                                // an armed pid's zero-window stop fails (or
                                // "succeeds" WITHOUT forcing) at this site,
                                // driving the surfaced diagnostic arms below
                                // without staging a real unstoppable process.
                                #[cfg(test)]
                                let stop = {
                                    let pid = self.shared.backend.pid(&supervised.handle);
                                    match Self::injected_zero_stop(&self.stop_fault_pids, pid) {
                                        Some(injected) => injected,
                                        None => self
                                            .shared
                                            .backend
                                            .stop(&mut supervised.handle, Duration::ZERO),
                                    }
                                };
                                #[cfg(not(test))]
                                let stop = self
                                    .shared
                                    .backend
                                    .stop(&mut supervised.handle, Duration::ZERO);
                                match stop {
                                    Ok(outcome) if !outcome.forced => {
                                        self.emit_diagnostic(&format!(
                                            "{}: liveness-expiry teardown stop returned a \
                                             graceful (not forced) outcome for a detached \
                                             process that just polled alive — the wedge may \
                                             still be running",
                                            name.as_str()
                                        ));
                                    }
                                    Err(kill_err) => {
                                        // Surfaced (AI-18): the kill failed — the
                                        // operator must know the teardown was not
                                        // completed, not silently drop a live
                                        // handle.
                                        self.emit_diagnostic(&format!(
                                            "{}: liveness-expiry teardown could not force-kill \
                                             the detached, unresponsive process: {kill_err}",
                                            name.as_str()
                                        ));
                                    }
                                    Ok(_) => {}
                                }
                            } else {
                                // Informational, not a failure: the wedge may
                                // legitimately have exited on its own between
                                // the window opening and this teardown (then
                                // there is nothing to kill). Any OTHER status
                                // is the silent-skip signature — the outcome
                                // rides the diagnostic for the operator.
                                self.emit_diagnostic(&format!(
                                    "{}: liveness-expiry teardown skipped the force-kill — \
                                     the detached process did not poll alive ({poll:?})",
                                    name.as_str()
                                ));
                            }
                        }
                    }
                    self.instances.running.remove(&name);
                    // P7 (review round 1): the honest onset note.
                    // `failing_for_ms` counts from the FIRST OBSERVED
                    // failure; for a heartbeat file the engine CAN say how
                    // much staler the file already was at that observation
                    // (stat the file now, compare its age to the observed
                    // streak) — the true staleness is at least their sum,
                    // and the observation is the lower bound, not the whole
                    // truth. An http-get has no statable onset (a refused
                    // connection leaves no artifact) — the note is
                    // heartbeat-file-only.
                    let onset_note = liveness_expiry_onset_note(
                        &check,
                        &registry.agent_home(&name),
                        failing_for_ms,
                    );
                    let mut detail = format!(
                        "declared liveness check unresponsive: {check_desc} failing for \
                         {failing_for_ms}ms (window {max_age_ms}ms)"
                    );
                    if let Some(note) = &onset_note {
                        detail.push_str("; ");
                        detail.push_str(note);
                    }
                    // P8 (review round 1): the policy consult happens BEFORE
                    // the commit — the phase-3 order. On a TERMINAL outcome
                    // (policy `never`, or the crash-loop threshold) the
                    // verdict folds into the PERSISTED cause's `detail`
                    // (combined with the onset note when both exist), so the
                    // event log and `show`'s failed-cause fold carry the
                    // "will never restart" conclusion — not only the one
                    // console diagnostic this arm keeps below.
                    let decision = self.plan_restart(registry, &name, &detail, running_for);
                    let terminal_verdict = if decision.plan.is_none() {
                        // `plan_restart` prefixes the verdict with the base
                        // detail it was handed; strip that back off so the
                        // cause's `detail` field carries JUST the verdict —
                        // the cause already renders the check + streak, and
                        // re-duplicating them would garble `show`.
                        Some(
                            decision
                                .crash_cause
                                .strip_prefix(&format!("{detail}; "))
                                .unwrap_or(&decision.crash_cause)
                                .to_string(),
                        )
                    } else {
                        None
                    };
                    let cause = match (&onset_note, terminal_verdict) {
                        (Some(note), Some(verdict)) => TransitionCause::unresponsive_with_detail(
                            check_desc.clone(),
                            failing_for_ms,
                            format!("{note}; {verdict}"),
                        ),
                        (Some(note), None) => TransitionCause::unresponsive_with_detail(
                            check_desc.clone(),
                            failing_for_ms,
                            note.clone(),
                        ),
                        (None, Some(verdict)) => TransitionCause::unresponsive_with_detail(
                            check_desc.clone(),
                            failing_for_ms,
                            verdict,
                        ),
                        (None, None) => {
                            TransitionCause::unresponsive(check_desc.clone(), failing_for_ms)
                        }
                    };
                    if self.ensure_log_dir(registry, &name).is_err() {
                        // Same posture as the crash path: the state persists
                        // even if the log dir cannot be prepared; the event
                        // append below stays best-effort.
                    }
                    // P3 (review round 1): the GUARDED commit. The phase-4
                    // lookup read `running` a moment ago, but a concurrent
                    // command (another CLI engine on the same state root)
                    // may have legitimately moved the row since — the write
                    // commits ONLY when the row is still `running`. A
                    // refusal is the ONE skip-diagnostic with no failure and
                    // NO restart plan: the state moved, so whoever drove
                    // that transition owns this instance's lifecycle now.
                    // HONEST ORDER NOTE (P8): the consult above has ALREADY
                    // charged the counter / settled the record by the time
                    // this commit runs — the same consult-then-persist order
                    // the crash path uses — so a `StateConflict` refusal
                    // leaves that charge in place. The failure was real,
                    // whoever drove the concurrent transition owns the row,
                    // and the charge stands.
                    if let Err(err) = self.transition_if_prior(
                        registry,
                        &name,
                        LifecycleState::Running,
                        LifecycleState::Failed,
                        cause,
                        liveness_log_capture,
                        if decision.plan.is_some() {
                            RunFate::Relaunching
                        } else {
                            RunFate::Terminal
                        },
                    ) {
                        match err {
                            EngineError::Store(StoreError::StateConflict { .. }) => {
                                self.emit_diagnostic(&format!(
                                    "{}: liveness expiry skipped — the instance state \
                                     moved before the failure committed; the instance is \
                                     left to whoever drove that transition",
                                    name.as_str()
                                ));
                            }
                            _ => {
                                // Persisting the transition failed (event
                                // append / compensation); leave the record
                                // for a later reconcile and move on (never
                                // panic the reaper).
                            }
                        }
                        continue;
                    }
                    match decision.plan {
                        Some(plan) => plans.push(plan),
                        None => {
                            // Terminal (policy `never`, or the crash-loop
                            // threshold): keep the ONE immediate-console
                            // diagnostic — the verdict ALSO rides the
                            // persisted cause above (P8), so the event log
                            // and `show` carry it durably; this is the
                            // operator-console surface, emitted exactly once
                            // (surfaced, not silent).
                            self.emit_diagnostic(&format!(
                                "{}: {}",
                                name.as_str(),
                                decision.crash_cause
                            ));
                        }
                    }
                }
            }
        }
        plans
    }

    /// Decide the Restart Policy action for a just-crashed instance (AC4).
    ///
    /// Reads the per-instance record (policy + current consecutive count) and
    /// returns a [`RestartDecision`]: the crash cause to record in the event log
    /// (enriched with the policy conclusion on a terminal outcome) and, when a
    /// restart is scheduled, the [`RestartPlan`]. Side effects (all best-effort —
    /// a store hiccup is never a panic):
    /// * `on-failure`, below the crash-loop threshold → increment the persisted
    ///   restart count; the plan carries the backoff delay for that attempt.
    /// * `on-failure`, at the crash-loop threshold ([`is_crash_loop`]) → TERMINAL:
    ///   CLEAR the write-ahead record (F-Low-2: no needless adopt-attempt against
    ///   a dead/reused PID on a later open) and enrich the crash cause with the
    ///   crash-loop reason; no plan.
    /// * `never` → TERMINAL: clear the write-ahead record and note the policy in
    ///   the crash cause; no plan.
    ///
    /// Story 18-3 — `running_for` (how long the just-ended run had held
    /// `running` continuously, `None` when there is no anchor: a crash out of
    /// `paused`, or an adopted instance whose run began before this engine
    /// watched it) joins the CHARGED path: a run of ≥
    /// [`STABLE_RUN_WINDOW`] (the engine's window, test-scaled on the
    /// supervisor) proves stability, so the counter RESETS to 0 first — its
    /// own store line — and this crash then charges as failure #1, with the
    /// reset NAMED in the crash detail. The arithmetic is the pure
    /// [`next_consecutive_failures`]; a terminal outcome (`never`) never
    /// charges, so it never resets either.
    ///
    /// Also called by the START path (spawn.rs) when the readiness probe
    /// observes the process EXIT mid-wait: the write-ahead record exists by
    /// then (committed before the probe), so the policy consult is identical.
    /// The start path passes `running_for: None` — a launch-phase exit is
    /// never a run (the classes classify runs; so does the reset).
    pub(super) fn plan_restart(
        &mut self,
        registry: &Registry,
        name: &InstanceName,
        crash_detail: &str,
        running_for: Option<Duration>,
    ) -> RestartDecision {
        // 18-3 review: EVERY outcome of this fn ends a requested-recycle
        // chain — a charged crash (reset or plain increment) proves failure,
        // and both terminal arms (`never`, crash-loop) end the Run — so the
        // in-memory streak is dropped WITH the chain, right here. One
        // removal covers the crash path, the liveness-expiry path (both
        // funnel through this fn), and the stable-reset forgiveness: a run
        // that proved stability forgives the pacing history, so the next
        // requested chain paces from the base, not the old depth.
        self.instances.requested_restart_streaks.remove(name);
        self.instances.requested_recycle_timestamps.remove(name);
        let record = registry.spawn_record(name).ok().flatten();
        let policy = record
            .as_ref()
            .map(|r| r.restart_policy)
            .unwrap_or_default();
        let current = record.as_ref().map(|r| r.restart_count).unwrap_or(0);

        if !policy.restarts_on_crash() {
            // `never`: TERMINAL. Settle the record so a later open does not
            // adopt-attempt a dead PID; the crash cause names the policy.
            // Nothing charges, so the stable window never applies here.
            self.settle_terminal_record(registry, name, policy);
            return RestartDecision {
                crash_cause: format!("{crash_detail}; restart policy is 'never' — not restarting"),
                plan: None,
            };
        }

        // Story 18-3: the stable-window reset joins the charged path — the
        // ONE store write below persists the RESET-THEN-CHARGED value (1,
        // never an interim 0) with the reset NAMED in the crash detail
        // (surfaced, not silent). 18-3 review: the previous two-write shape
        // (interim `set_restart_count(name, 0, None)`, then the charge) is
        // GONE — a single write cannot strand a half-reset streak between
        // the two lines if the engine dies in between.
        let (next, reset) =
            next_consecutive_failures(current, running_for, self.shared.stable_run_window);
        let crash_detail = match (reset, running_for) {
            (true, Some(run)) => format!(
                "{crash_detail}; the previous run was stable for {}s — consecutive-failure \
                 count reset",
                run.as_secs()
            ),
            _ => crash_detail.to_string(),
        };
        if is_crash_loop(next) {
            // Crash loop: TERMINAL. Settle the record (F-Low-2), leave `failed`
            // with the reason STATED in the crash cause.
            self.settle_terminal_record(registry, name, policy);
            return RestartDecision {
                crash_cause: format!(
                    "{crash_detail}; crash-loop: {} consecutive failures reached — \
                     not restarting, inspect the agent and start it manually",
                    MAX_CONSECUTIVE_FAILURES,
                ),
                plan: None,
            };
        }

        // Schedule a restart: persist the incremented count + the crash cause,
        // and return the plan with the backoff delay for this attempt.
        let _ = registry.set_restart_count(name, next, Some(&crash_detail));
        let delay = self.backoff_delay_with_production_jitter(next);
        RestartDecision {
            crash_cause: crash_detail,
            plan: Some(RestartPlan {
                name: name.clone(),
                attempt: next,
                delay,
            }),
        }
    }

    /// Decide the restart for a RESTART-REQUESTED exit (story 18-3): the
    /// crash-path dance — a restart plan on the VERBATIM backoff arithmetic —
    /// WITHOUT charging the consecutive-failure counter. The agent asked for a
    /// relaunch on a declared code, which proves neither stability nor
    /// failure; the counter simply holds. Returns `None` on the terminal
    /// outcome (the caller renders the cause's policy verdict).
    ///
    /// The persisted counter is NEVER written on this path — including
    /// transitively: the plan's `attempt` carries the UNCHANGED current
    /// count, because the relaunch executor writes
    /// `restart_count = attempt` into the fresh spawn record (`start_inner`
    /// step (7)); carrying `current + 1` would charge through that write.
    /// The backoff DELAY instead grows with the in-memory
    /// `requested_restart_streaks` streak (delay index =
    /// `current + streak + 1`, clamped to the cap by [`BackoffSchedule`]),
    /// so a restart-requested loop still backs off to its cap — the RATE is
    /// bounded even though the crash-loop terminal can never trip (the
    /// operator asked; the docs state that contract honestly).
    ///
    /// `is_crash_loop` is NEVER consulted here: the persisted count is
    /// unchanged by construction, and while an instance is alive its
    /// persisted count is always below the threshold anyway (a trip would
    /// have terminal-settled the run; a fresh start resets to 0) — a
    /// restart-requested plan can never be the straw that breaks it.
    /// `RestartPolicy::Never` outranks the adapter's ask (the operator's
    /// instrument wins): terminal — settle the record, no plan, no counter
    /// action. The streak clears at every fresh OPERATOR start, adoption,
    /// clean exit, operator stop, and CHARGED crash (`plan_restart` drops it
    /// for every one of its outcomes — a stable-window reset FORGIVES the
    /// pacing history along with the chain); a policy relaunch KEEPS it — it
    /// IS the chain being paced. An engine restart forgets it (the next
    /// relaunch waits the base
    /// again — the DURABLE counter, untouched by this path, stays the
    /// operator's signal).
    fn plan_requested_restart(
        &mut self,
        registry: &Registry,
        name: &InstanceName,
        _code: u16,
    ) -> Option<(RestartPlan, u32)> {
        let record = registry.spawn_record(name).ok().flatten();
        let policy = record
            .as_ref()
            .map(|r| r.restart_policy)
            .unwrap_or_default();
        if !policy.restarts_on_crash() {
            // `never` outranks the adapter's ask: TERMINAL, no plan, no
            // counter action (the transition to `failed` + the cause's
            // policy verdict are the caller's). 18-3 review: terminal ends
            // the chain — drop its streak (no leak).
            self.instances.requested_restart_streaks.remove(name);
            self.instances.requested_recycle_timestamps.remove(name);
            self.instances.requested_recycle_timestamps.remove(name);
            self.settle_terminal_record(registry, name, policy);
            return None;
        }
        // Phase 3B (PR 3.5): sliding-window recycle-rate breaker (>10
        // requested recycles within 60s trips terminal `failed`).
        let timestamps = self
            .instances
            .requested_recycle_timestamps
            .entry(name.clone())
            .or_default();
        if crate::domain::restart::record_requested_recycle(
            timestamps,
            std::time::Instant::now(),
            crate::domain::restart::REQUESTED_RECYCLE_WINDOW,
            crate::domain::restart::MAX_REQUESTED_RECYCLES_PER_WINDOW,
        ) {
            self.instances.requested_restart_streaks.remove(name);
            self.instances.requested_recycle_timestamps.remove(name);
            self.instances.requested_recycle_timestamps.remove(name);
            self.settle_terminal_record(registry, name, policy);
            return None;
        }
        let current = record.as_ref().map(|r| r.restart_count).unwrap_or(0);
        // The uncharged streak grows the delay: the delay index is
        // `current + streak + 1` — NOT the base (a chain riding a charged
        // count starts higher than the base) — and each later relaunch in
        // the chain doubles it, the cap clamping.
        let streak = self
            .instances
            .requested_restart_streaks
            .get(name)
            .copied()
            .unwrap_or(0);
        let delay = self.backoff_delay_with_production_jitter(current + streak + 1);
        // The POST-increment depth rides back to the caller so the cause
        // can surface `requested-recycle N` — the pacing is visible, not
        // silent (18-3 review).
        let depth = streak + 1;
        self.instances
            .requested_restart_streaks
            .insert(name.clone(), depth);
        Some((
            RestartPlan {
                name: name.clone(),
                // The UNCHANGED count: the relaunch's fresh record must read the
                // same number the operator saw before the recycle (see the doc).
                attempt: current,
                delay,
            },
            depth,
        ))
    }

    /// Settle the write-ahead record on a TERMINAL `failed` outcome (F-Low-2).
    ///
    /// Drops the record's LIVE fingerprint (so a later [`Supervisor::adopt_orphans`]
    /// does NOT adopt-attempt the dead/reused PID — the reconcile skips a pid-0
    /// record, exactly like a policy-only config seed), while RE-SEEDING the
    /// per-instance policy so `kt agent show` still reports the active Restart
    /// Policy for the failed instance (AC9). Concretely: settle the record
    /// (clearing it, and — story 14-2 — retaining an established acp session
    /// id on the pid-0 seed row so a later start can offer it via
    /// `session/load`), then re-persist the policy as a pid-0 seed. The failed
    /// CAUSE is not kept in the record — it rides in the event log, which
    /// `instance_status` falls back to. Best-effort (a store hiccup here is
    /// never a panic).
    pub(super) fn settle_terminal_record(
        &self,
        registry: &Registry,
        name: &InstanceName,
        policy: RestartPolicy,
    ) {
        let _ = registry.settle_spawn_record(name);
        let _ = registry.set_restart_policy(name, policy);
    }

    /// Adopt orphaned processes on engine start (story 1-6, AC-B / AC7 / AI-7 /
    /// AI-8) — the HONEST cross-lifetime reconcile.
    ///
    /// Reads EVERY write-ahead [`SpawnRecord`] (AD-5) and, for each, asks the
    /// backend to re-acquire a live process matching the fingerprint
    /// (`backend.adopt`):
    /// * `Some(handle)` — a live process whose start-time matches: ADOPT it
    ///   (re-hold the handle so `stop`/`pause`/`poll` work again); the persisted
    ///   state stays as-is (`running`/`paused` — AI-7: a live paused process is
    ///   re-held so a later `resume` works).
    /// * `None` — no live match (PID gone, or reused by a different process):
    ///   reconcile HONESTLY to `failed` with an "orphan not found" cause + the
    ///   last-known cause (AI-8: never leave a phantom `running`/`paused` row),
    ///   and clear the record.
    ///
    /// Called from [`Engine::open`]. Best-effort per record: a single
    /// adopt/persist failure does not abort the whole reconcile; it leaves that
    /// record for the next open. Returns the number of processes adopted (for
    /// diagnostics/tests).
    pub fn adopt_orphans(&mut self, registry: &Registry) -> usize {
        let records = match registry.list_spawn_records() {
            Ok(records) => records,
            Err(_) => return 0,
        };
        // The LIVE-OWNER adoption boundary: THIS process's own fingerprint,
        // read once — the identity a record's owner is compared against (a
        // record this process itself spawned or adopted is always adoptable
        // by this process; the boundary only guards OTHER live engines).
        let self_owner = self.shared.backend.self_fingerprint();
        let mut adopted = 0;
        // Story 23-1 (Design Notes: Migration): every adopted engine-observed
        // agent is a legacy-root candidate until the decision below sorts them
        // (a pre-proxy agent's Run recorded no upstream, so its origin-form
        // base URL can only be served by the legacy root route).
        let mut observed_adoptions: Vec<(InstanceName, RunId)> = Vec::new();
        for record in records {
            let name = record.name.clone();
            // A pid-0 record is a policy-only config SEED (set via
            // `set_restart_policy` before the instance was ever started), NOT a
            // supervised process — skip it (it names no real process to adopt or
            // fail, and clearing it would wipe the persisted policy).
            if record.fingerprint.pid == 0 {
                continue;
            }
            // The live-owner gate (NON-detached records only — a detached
            // record's adoption is disarmed by its detach flag, so a live
            // owner costs nothing there and the durable-detach promise is
            // untouched): a record whose recorded SUPERVISING OWNER is still
            // ALIVE in another process is supervised elsewhere — re-holding
            // it HERE would arm a second kill-on-drop handle whose teardown
            // at this command's exit stops another engine's agent (the
            // `hekma agent list`-kills-`serve`'s-agent bug). SKIP it: the
            // row and record stay exactly as the live owner left them, and
            // its owner keeps the sole handle (crash detection, budgets,
            // stops all stay ITS). An owner that is DEAD (the story 1-6
            // crashed engine — the exact case adoption exists for), REUSED
            // (start-time mismatch), ABSENT (pre-boundary record), or THIS
            // process adopts exactly as before. `probe_alive == None`
            // (indeterminate) also adopts — the fail-open posture that
            // keeps NFR-1 intact on a flaky read. Surfaced, not silent
            // (AI-18): the skip is named so a confused operator reads WHY
            // `stop` from this command will refuse.
            // The lease this pass stamps, if any (given back if the Shim
            // stays busy).
            let mut won_lease: Option<crate::ports::ProcessFingerprint> = None;
            if !record.detach {
                if let Some(owner) = record.owner {
                    let owner_is_self = self_owner.is_some_and(|me| me.matches(&owner));
                    if !owner_is_self && self.shared.backend.probe_alive(&owner) == Some(true) {
                        self.emit_diagnostic(&format!(
                            "{}: supervised by another live engine (pid {}) — its spawn \
                             record is left untouched and THIS engine holds no handle for \
                             it; an explicit stop re-acquires the process on demand, and \
                             every benign command leaves it alone",
                            name.as_str(),
                            owner.pid,
                        ));
                        self.skipped_live.push(name.clone());
                        continue;
                    }
                }
                // The ADOPTION LEASE (schema v11, issue #328): the owner gate
                // above arbitrates against the ORIGINAL spawning owner, but a
                // dead owner's record could still be ADOPTED by two engines
                // whose opens interleave — both pass the gate, both re-hold
                // ARMED kill-on-drop handles, and whichever engine exits
                // first kills the group out from under the other (its own
                // teardown then hits a no-op ESRCH). The lease compare-and-
                // sets BEFORE any handle is re-held, so the losing engine
                // never touches the process:
                //   * a lease held by a LIVE engine that is not this process
                //     skips the record (that engine supervises it now — the
                //     same posture as a live owner);
                //   * a lease already naming THIS process adopts without
                //     re-acquiring (this process's records are always
                //     adoptable by it, mirroring the owner self-check);
                //   * a dead, reused, or absent lease is compare-and-set
                //     under the value just read; a LOST compare-and-set
                //     (another engine adopted between this engine's list
                //     read and its write) skips the record the same way.
                // `self_owner == None` (degraded start-time read) cannot
                // stamp a lease — the record keeps the pre-v11 adopt posture
                // for this pass, never a silent refusal. An `Err` is a real
                // store failure: surfaced as the write-failure diagnostic
                // and left for the next open (the pass is best-effort per
                // record). `probe_alive == None` (indeterminate) attempts
                // the compare-and-set — the fail-open posture that keeps
                // NFR-1 intact on a flaky read; if the holder was actually
                // alive, this pass degrades to exactly the pre-v11 behavior
                // (the one window the lease cannot close).
                if let Some(me) = self_owner {
                    let lease_is_self = record.lease.is_some_and(|held| me.matches(&held));
                    if !lease_is_self {
                        if let Some(held) = record.lease {
                            if self.shared.backend.probe_alive(&held) == Some(true) {
                                self.emit_diagnostic(&format!(
                                    "{}: adopted by another live engine (pid {}) — its spawn \
                                     record is left untouched and THIS engine holds no handle \
                                     for it; an explicit stop re-acquires the process on \
                                     demand, and every benign command leaves it alone",
                                    name.as_str(),
                                    held.pid,
                                ));
                                self.skipped_live.push(name.clone());
                                continue;
                            }
                        }
                        // Coverage-second-pass wiring seam (cfg(test)): an
                        // armed name's lease CAS reports the fault (the lost
                        // race `Ok(false)`, or the failed persist) instead of
                        // touching the store — a concurrent adoption or a real
                        // store outage cannot be staged in-process.
                        #[cfg(test)]
                        let lease = match self.adoption_lease_faults.get(&name) {
                            Some(AdoptionLeaseFault::Lost) => Ok(false),
                            Some(AdoptionLeaseFault::Persist) => {
                                Err(crate::domain::RegistryError::Store(
                                    crate::ports::StoreError::Backend(
                                        "injected cfg(test) adoption-lease persist fault \
                                         (epic 20-1 seam)"
                                            .to_string(),
                                    ),
                                ))
                            }
                            None => registry.try_acquire_adoption_lease(&name, record.lease, me),
                        };
                        #[cfg(not(test))]
                        let lease = registry.try_acquire_adoption_lease(&name, record.lease, me);
                        match lease {
                            Ok(true) => won_lease = Some(me),
                            Ok(false) => {
                                self.emit_diagnostic(&format!(
                                    "{}: another engine adopted this instance concurrently \
                                     (the adoption lease was lost) — THIS engine holds no \
                                     handle for it; an explicit stop re-acquires the process \
                                     on demand",
                                    name.as_str(),
                                ));
                                self.skipped_live.push(name.clone());
                                continue;
                            }
                            Err(e) => {
                                self.emit_diagnostic(&format!(
                                    "{}: the adoption lease could not be persisted ({e}) — \
                                     the record is left for the next open and THIS engine \
                                     holds no handle for it",
                                    name.as_str(),
                                ));
                                self.skipped_live.push(name.clone());
                                continue;
                            }
                        }
                    }
                }
            }
            // The record's detach flag (story 12-1 AMENDMENT) decides HOW the
            // handle is re-held: a detached spawn's handle comes back DISARMED
            // (its Drop does not kill), so this engine's clean exit leaves the
            // agent alive for the command after it; a supervised spawn's
            // handle keeps the story 1-6 kill-on-drop guarantee.
            // Story 24-1: a process launched through a Shim is re-held by
            // reconnecting to its Shim; a Shim another engine holds is that
            // engine's (skipped, like a live owner); no Shim answering falls
            // back to the child's fingerprint.
            let (mut reacquired, mut note) = self
                .shared
                .backend
                .reacquire_shim(&record, registry.paths.state_base());
            // A Shim answers Busy while its previous controller's connection
            // is still closing — an in-place upgrade's successor opens right
            // after the old host let go. No live engine claims this record
            // (the gates above), so give that close a moment before skipping.
            let busy_until = std::time::Instant::now() + SHIM_BUSY_GRACE;
            while matches!(reacquired, proc::ShimReacquire::Busy)
                && std::time::Instant::now() < busy_until
            {
                std::thread::sleep(std::time::Duration::from_millis(50));
                (reacquired, note) = self
                    .shared
                    .backend
                    .reacquire_shim(&record, registry.paths.state_base());
            }
            if let Some(note) = note {
                self.emit_diagnostic(&format!("{}: {note}", name.as_str()));
            }
            let held = match reacquired {
                proc::ShimReacquire::Held(handle) => Ok(Some(handle)),
                proc::ShimReacquire::Busy => {
                    self.emit_diagnostic(&format!(
                        "{}: its Shim is held by another engine — THIS engine holds no \
                         handle for it",
                        name.as_str(),
                    ));
                    // The lease this pass stamped would name an engine that
                    // holds nothing: give it back.
                    if let Some(me) = won_lease {
                        if let Err(err) = registry.give_back_adoption_lease(&name, me) {
                            self.emit_diagnostic(&format!(
                                "{}: its adoption lease could not be given back ({err}); \
                                 the next open skips it while this engine runs",
                                name.as_str(),
                            ));
                        }
                    }
                    self.skipped_live.push(name.clone());
                    continue;
                }
                proc::ShimReacquire::None => {
                    // Story 24-3: a recorded Shim that no longer answers is
                    // lost, whatever became of its agent.
                    if record.shim.is_some() {
                        self.shims_lost.push(name.clone());
                    }
                    self.shared
                        .backend
                        .adopt(&record.fingerprint, record.detach)
                }
            };
            match held {
                Ok(Some(handle)) => {
                    // Live match: re-hold the handle. State stays as persisted
                    // (running/paused). AI-7: a paused process is now resumable.
                    //
                    // Metering across a crash/adoption (story 3-1, documented
                    // assumption; story 15-2 AMENDED): the Run id now RIDES the
                    // spawn record, so the adopted instance RESUMES the previous
                    // engine's Run instead of opening a new one — per-run totals
                    // keep accumulating under the same id across commands. The
                    // ingestion cursor still anchors at the CURRENT end of the
                    // agent-output log (skipping pre-adoption lines), so nothing
                    // is re-attributed or double-counted: the DB dedup key
                    // includes the run id, and the pre-adoption lines were either
                    // already committed under this same Run or were never
                    // ingested by the dead engine (the park-loss note above
                    // names that window).
                    //
                    // AI-18 (surfaced-not-silent, 2026-09-22 hardening): the cursor
                    // re-derivation skips everything the previous engine had NOT
                    // yet flushed — its in-memory park (the observed pending buffer
                    // and the self-reported parked tail die with the process). An
                    // adoption previously noted only the detach/session facts; the
                    // un-flushed window went unmentioned (the AI-18 comment-only-
                    // caveat shape). This diagnostic names it, once per successful
                    // adoption, through the choke point.
                    self.emit_diagnostic(&format!(
                        "{}: adopted from a previous engine; metering resumes at the \
                         current end of the instance logs, so usage the previous engine \
                         had read but not yet recorded when it exited is not counted",
                        name.as_str(),
                    ));
                    // Story 15-2: RESUME the persisted Run id (the durable Run
                    // identity on the spawn record, schema v9) instead of
                    // minting — a detached instance is ONE Run across the N
                    // commands of its life, so per-run token/dollar totals keep
                    // accumulating under the same id and an already-recorded
                    // breach for this Run is spent (the latch below seeds from
                    // breaches.log). A record with NO id is a pre-v9 record
                    // (pid-0 policy seeds were skipped above): mint, PERSIST the
                    // mint back onto the record, and surface a ONE-TIME note —
                    // the next command resumes the id, so both are genuinely
                    // once-per-upgrade, not once-per-command.
                    let run_id = match record.run_id.clone() {
                        Some(persisted) => persisted,
                        None => {
                            // Review round 1: the mint note comes AFTER the
                            // successful write-back (the Err arm carries the
                            // failure) — a note printed before the write
                            // could claim "persisted" of an id that never
                            // landed.
                            let minted = RunId::mint();
                            match registry.set_spawn_run_id(&name, &minted, &record.fingerprint) {
                                Ok(()) => {
                                    self.emit_diagnostic(&format!(
                                        "{}: the spawn record predates durable Run ids — a fresh \
                                         Run id was minted for it and persisted; per-run totals and \
                                         breach state continue under it from the next command on",
                                        name.as_str(),
                                    ));
                                }
                                // Surfaced-not-silent (AI-18): without the
                                // write-back every later command mints AGAIN
                                // (the pre-v9 behavior) — the operator must
                                // hear that, not infer it from resetting
                                // per-run totals. (The CAS names the rarer
                                // concurrent stop→start loss itself, where
                                // the winner's fresh Run id — not a fresh
                                // mint — is what the next command resumes.)
                                Err(err) => {
                                    self.emit_diagnostic(&format!(
                                        "{}: could not persist the minted Run id onto the \
                                         spawn record ({err}) — each later command mints a \
                                         fresh Run until a write succeeds (or, if a concurrent \
                                         stop→start replaced the record, resumes ITS fresh Run)",
                                        name.as_str(),
                                    ));
                                }
                            }
                            minted
                        }
                    };
                    // Story 15-2 / 21-1: the DURABLE latch lives in state.db
                    // (`run_latches`, keyed by the resumed run id), so a breach
                    // that already fired for this Run is spent here with no
                    // seeding: the adoption-time enforce_budget below still
                    // evaluates, a latched (dimension, scope) under the
                    // CURRENTLY configured action short-circuits (no duplicate
                    // record, no re-fired action — Fibery 205), and a
                    // reconfigured action fires once under the new action (the
                    // 15-2 review-round-1 rule, now the live rule too).
                    //
                    // Story 23-1: the resumed Run's `block` reasons are in the
                    // snapshot from the open (rebuilt from its durable latch
                    // rows, whatever the configured action is now) — no
                    // per-instance fence to rebuild. Adoption no longer bumps
                    // the launch generation: proxied usage keys on call ids,
                    // so an engine-minted sequence never restarts here.
                    let launch_generation = registry.launch_generation(&name).unwrap_or_default();
                    let usage_cursor = self.agent_log_len(registry, &name);
                    // Story 14-3 (T3): the acp kind's stderr sentinel channel
                    // anchors the same way (at the CURRENT end of the captured
                    // stderr log, skipping pre-crash lines — the documented
                    // adoption posture above, per channel).
                    let stderr_usage_cursor = self.agent_stderr_log_len(registry, &name);
                    // Story 14-3 (T2): the acp kind's ACTIVE source resolves
                    // from its effective config (the same resolution the start
                    // seam and the Fleet read use), so an adopted instance that
                    // opted into the observed channel keeps surfacing that
                    // source. A degraded config read falls back to the snapshot
                    // value already resolved above (the AI-46 note stays the
                    // loud path for a snapshot failure).
                    let adopted_is_acp = registry
                        .lookup(&name)
                        .map(|instance| crate::acp::is_acp_kind(&instance.kind))
                        .unwrap_or(false);
                    let adopted_is_claude = registry
                        .lookup(&name)
                        .map(|instance| crate::adapter::claude::is_claude_kind(&instance.kind))
                        .unwrap_or(false);
                    let metering_source = if adopted_is_acp || adopted_is_claude {
                        registry
                            .effective_config(&name, ConfigLayer::empty())
                            .map(|effective| {
                                crate::acp::resolve_acp_metering_source(&effective).to_string()
                            })
                            .unwrap_or_else(|err| {
                                let unclear = format!(
                                    "{}: the adopted acp instance's effective config could \
                                     not be read ({err}); its metering source stays the \
                                     snapshot value until the next start",
                                    name.as_str(),
                                );
                                self.emit_diagnostic(&unclear);
                                registry
                                    .metering_source(&name)
                                    .unwrap_or_else(|_| "self-reported".to_string())
                            })
                    } else {
                        registry.metering_source(&name).unwrap_or_else(|err| {
                            // AI-46 (review loop 1): a registry read hiccup must
                            // not SILENCE the stranded-listener diagnostic —
                            // defaulting to `self-reported` here would skip the
                            // one announcement an actually-observed orphan
                            // needs. Announce the ambiguity loudly, then use
                            // the neutral fallback for bookkeeping.
                            let unclear = format!(
                                "{}: the adopted instance's metering source could not be \
                                     read ({err}); if it is engine-observed, its injected \
                                     'metering.base_url' points at the PREVIOUS engine's dead \
                                     loopback listener — stop the instance and start it again \
                                     to re-anchor the listener",
                                name.as_str(),
                            );
                            self.emit_diagnostic(&unclear);
                            "self-reported".to_string()
                        })
                    };
                    // Story 23-1: an adopted engine-observed agent meters through
                    // the shared proxy when this engine runs one (its base URL is
                    // the proxy's Run route on the sticky port, or — for an agent
                    // started before the shared proxy — the legacy root route
                    // the engine decides at open).
                    let adopted_route =
                        metering_source == "engine-observed" && self.proxy_url.is_some();
                    // Story 18-2: re-resolve the adopted instance's declared
                    // liveness check from ITS adapter manifest (the same
                    // resolution the start seam runs). The window itself does
                    // NOT survive the previous engine — the prior failure
                    // streak lived in the dead engine's `Supervised` — so an
                    // adopted instance starts a FRESH window (the honest
                    // degradation, documented: up to one extra window of
                    // grace). A resolution failure (manifest drifted invalid,
                    // or unreadable since registration) is SURFACED (AI-18)
                    // as ONE diagnostic and the adopted instance is re-held
                    // with NO declared check — process liveness only — never
                    // a failed adoption (graceful degradation: the agent is
                    // running and owned either way).
                    let adopted_liveness_check = match registry.adapter_launch_facts(&name) {
                        Ok((kind, manifest_path, _launch)) => {
                            match crate::adapter::resolve_liveness_check(
                                &kind,
                                manifest_path.as_deref(),
                            ) {
                                Ok(check) => check,
                                Err(err) => {
                                    self.emit_diagnostic(&format!(
                                        "{}: the adopted instance's declared liveness check \
                                         could not be resolved ({err}); supervising PROCESS \
                                         liveness only for this Run — stop and start the \
                                         instance to restore the declared check",
                                        name.as_str(),
                                    ));
                                    None
                                }
                            }
                        }
                        Err(err) => {
                            self.emit_diagnostic(&format!(
                                "{}: the adopted instance's adapter snapshot could not be \
                                 read ({err}); its declared liveness check (if any) is NOT \
                                 supervised this Run — stop and start the instance to \
                                 restore it",
                                name.as_str(),
                            ));
                            None
                        }
                    };
                    // Story 18-3: re-resolve the adopted instance's declared
                    // exit-code classes from ITS adapter manifest — the exact
                    // twin of the liveness re-resolution above, with the same
                    // posture: a resolution failure (manifest drifted invalid,
                    // or unreadable since registration) is SURFACED (AI-18) as
                    // ONE diagnostic and the adopted instance is re-held with
                    // NO declared classes — every unrequested exit is a crash,
                    // the pre-classification behavior — never a failed
                    // adoption. (An adopted instance ALSO never gets the
                    // stable-window reset: its anchor starts at adoption, so a
                    // run must prove stability under THIS engine's watch.)
                    let adopted_exit_codes = match registry.adapter_launch_facts(&name) {
                        Ok((kind, manifest_path, _launch)) => {
                            match crate::adapter::resolve_exit_codes(
                                &kind,
                                manifest_path.as_deref(),
                            ) {
                                Ok(classes) => classes,
                                Err(err) => {
                                    self.emit_diagnostic(&format!(
                                        "{}: the adopted instance's declared exit-code classes \
                                         could not be resolved ({err}); exit codes are NOT \
                                         classified this Run — stop and start the instance to \
                                         restore the declared classes",
                                        name.as_str(),
                                    ));
                                    None
                                }
                            }
                        }
                        Err(_) => {
                            // The snapshot is already known-unreadable (the
                            // liveness resolution above emitted ITS
                            // diagnostic for exactly this read); do not spam
                            // the same degradation twice — the classes are
                            // simply not supervised, same posture.
                            None
                        }
                    };
                    self.clear_poll_error_streak(&name);
                    // Story 18-3: adoption begins a FRESH restart-requested
                    // chain (the previous engine's streak is not observable —
                    // the in-memory map died with it). The durable crash
                    // counter was never touched by that chain and rides
                    // as-is — so the first requested relaunch under THIS
                    // engine waits the delay index `current + 0 + 1`: the
                    // base ONLY when that counter is 0, a higher rung when
                    // a charged count survived (18-3 review: the old
                    // "waits the base backoff again" wording misstated the
                    // formula `plan_requested_restart` actually computes).
                    self.instances.requested_restart_streaks.remove(&name);
                    self.instances.requested_recycle_timestamps.remove(&name);
                    self.instances.running.insert(
                        name.clone(),
                        Supervised {
                            handle,
                            run_id: run_id.clone(),
                            metering_source: metering_source.clone(),
                            usage_cursor,
                            usage_park_attempts: None,
                            // Story 14-3 (T3): the adopted instance's stderr
                            // sentinel channel anchors fresh (no parked state
                            // survives the prior engine).
                            stderr_usage_cursor,
                            stderr_usage_park_attempts: None,
                            // A fresh (adopted) Run has seen no sentinel lines.
                            sentinel_lines_seen: false,
                            // Story 14-3 (T2): gates the stderr sentinel drain.
                            is_acp: adopted_is_acp,
                            is_claude: adopted_is_claude,
                            claude_usage_seq: 0,
                            claude_session_id: record.acp_session_id.clone(),
                            // Story 21-1: this attach's generation (not bumped
                            // since story 23-1); the latch is durable in state.db.
                            launch_generation,
                            // Story 23-1: metered through the shared proxy.
                            observed_route: adopted_route,
                            // An adopted instance's stop attempt has not
                            // happened yet in THIS engine session.
                            stop_unconfirmed: false,
                            // AI-13: this handle was re-acquired, not spawned.
                            // On UNIX its exit code is unrecoverable (the
                            // adopted-exit crash cause says so); on WINDOWS
                            // the adopted handle's poll still reads the real
                            // exit code via GetExitCodeProcess
                            // (backends/windows reap_if_exited), so only a
                            // genuinely unreadable code falls to the
                            // unavailable-code cause there.
                            adopted: true,
                            // Story 17-4 (review finding 11): an adopted
                            // Run's capture posture is the ORIGINATING
                            // engine's, which this engine cannot know —
                            // `None` keeps the host's mode from ever
                            // unlinking another engine's raw logs, and the
                            // capture-read refusal qualifies the unknown
                            // provenance instead of claiming a shape.
                            capture_mode: None,
                            // Story 14-1 (spine AD-19): an ADOPTED acp instance
                            // is re-held as a bare process — its ACP pipe
                            // halves died with the engine that spawned it, so
                            // NO connection is re-established here (the honest
                            // note below says so; `session/load` resume is
                            // story 14-2).
                            acp: None,
                            // Story 18-2: the adopted instance's RE-RESOLVED
                            // liveness check (above) with a FRESH window —
                            // the previous engine's failure streak is not
                            // observable, so adoption grants a whole new
                            // window (the honest ≤-one-extra-window grace,
                            // documented in the manifest docs). The reopen
                            // counter starts fresh too (P6): this engine has
                            // seen zero flaps.
                            liveness_check: adopted_liveness_check,
                            liveness_failing_since: None,
                            liveness_reopens: 0,
                            // Story 18-3: the adopted instance's RE-RESOLVED
                            // exit-code classes (above) — `None` classifies
                            // nothing (byte-identical). The stability anchor
                            // starts at ADOPTION: the pre-adoption run time
                            // is not observable, so a reset requires a FULL
                            // window of running under THIS engine's watch
                            // first (an honest fresh anchor — the review
                            // renamed this from "no-reset", which misread
                            // the shape: a long-watched adopted run resets
                            // exactly like a spawned one).
                            exit_codes: adopted_exit_codes,
                            running_since: std::time::Instant::now(),
                            // Story 18-4: the adopted instance's
                            // cooperative posture is RE-DERIVED from the
                            // durable record (the same classifier the
                            // release pass uses) — a handle adopted while a
                            // command-pause edge is the latest truth keeps
                            // its cooperative pause honestly (the stop
                            // ladder's cooperative skip and the release
                            // pass's Cooperative arm then apply to it,
                            // exactly as if this engine had run the command
                            // itself). Cross-lifetime honesty per the 18-4
                            // spec: never persisted, always re-derived.
                            cooperatively_paused: super::lifecycle::classify_pause_kind(
                                registry, &name,
                            ) == super::lifecycle::PauseKind::Cooperative,
                        },
                    );
                    adopted += 1;
                    // Story 24-3: a detached start survives a crash or kill
                    // of its host by design, so it is never an orphan to
                    // clean up.
                    if record.detach {
                        self.adopted_detached.push(name.clone());
                    } else {
                        self.adopted_names.push(name.clone());
                    }
                    // Story 24-3: a row left `starting` by a host that died
                    // mid-start (its readiness wait among them) is settled
                    // here, never left `starting`.
                    if registry
                        .lookup(&name)
                        .is_ok_and(|instance| instance.state == LifecycleState::Starting)
                    {
                        self.settle_adopted_starting(registry, &name);
                    }
                    // Story 21-2: the adoption KEEPS the Run (created here if
                    // the record predates Runs) and re-syncs its wire path
                    // and bound labels from this engine's view.
                    let adopted_source = self
                        .instances
                        .running
                        .get(&name)
                        .map(|supervised| supervised.metering_source.clone())
                        .unwrap_or_default();
                    self.sync_adopted_run(registry, &name, &run_id, &adopted_source);
                    // NOTE (the live-owner boundary, deliberately NOT done
                    // here): the adopter does NOT re-stamp itself as the
                    // record's owner. A re-stamp would make every LONG-LIVED
                    // bystander that adopted a dead owner's record (a
                    // `logs --follow`, an embedding's read engine) the
                    // record's "owner", blocking explicit stops from other
                    // engines — the boundary's protection is scoped to the
                    // case it exists for: the ORIGINAL spawning owner being
                    // ALIVE (a running `serve`, an embedding). Dead-owner
                    // records keep the pre-boundary OWNER semantics
                    // byte-for-byte; the one column adoption now writes is
                    // the ADOPTION LEASE (schema v11, taken in the gate
                    // above before this match) — a dedicated arbiter for
                    // CONCURRENT opens, never an ownership claim.
                    // Story 14-1 + 14-2: surface the acp adoption honesty —
                    // the instance is alive but this engine holds no live ACP
                    // connection for it (the pipe pair died with the previous
                    // engine; the adopted process is not re-piped), so `send`
                    // refuses until a stop→start re-establishes the transport.
                    // The note ALSO names the persisted session state: the
                    // recorded id (if any) will be offered via `session/load`
                    // at the next start. Surfaced-not-silent (AI-18); the
                    // diagnostic is emitted under the supervisor lock via the
                    // choke point.
                    let kind = registry
                        .lookup(&name)
                        .map(|instance| instance.kind)
                        .unwrap_or_default();
                    if crate::acp::is_acp_kind(&kind) {
                        let note = crate::acp::adopted_acp_note(
                            name.as_str(),
                            record.acp_session_id.as_deref(),
                        );
                        self.emit_diagnostic(&note);
                    }
                    // Story 23-1: an engine-observed agent adopted by an engine
                    // with no running metering proxy has no live base URL (its
                    // Run route or legacy route points at a proxy that is not
                    // listening): announce it with the remediation.
                    if metering_source == "engine-observed" && !adopted_route {
                        let strand = format!(
                            "{}: adopted an engine-observed instance, but this engine runs no \
                             metering proxy, so the agent's model calls fail with connection \
                             errors. Remediation: start the Service Host (or free the metering \
                             proxy port), then stop the instance and start it again.",
                            name.as_str(),
                        );
                        self.emit_diagnostic(&strand);
                    }
                    // Story 23-1: the candidate list for the legacy root route.
                    if metering_source == "engine-observed" {
                        observed_adoptions.push((name.clone(), run_id.clone()));
                    }
                    // Story 15-2: the stranded-paused adoption note (AI-18 +
                    // Fibery 178): an adopted PAUSED row is held paused —
                    // adoption NEVER auto-resumes (the pinned AI-7
                    // stays-paused contract) — and until now that fact went
                    // unsaid: a paused row whose previous engine died mid-pause
                    // looks exactly like a healthy operator pause on every
                    // surface. Name it, and name the way out. For a DETACHED
                    // row the note also states what ends the pause, split by
                    // pause kind (the release pass's classifier, shared here):
                    // a normal host stop drains it either way (unless the host
                    // releases it to its own Shim, still paused); only an
                    // engine dropped without a shutdown runs the release pass,
                    // which wakes an OPERATOR pause, while a BUDGET-BREACH
                    // pause deliberately stays frozen (resuming it would run
                    // the agent unsupervised while the seeded latch suppresses
                    // re-enforcement — un-doing AI-44's spend-stop).
                    if registry
                        .lookup(&name)
                        .map(|inst| inst.state)
                        .is_ok_and(|state| state == LifecycleState::Paused)
                    {
                        let resume_hint = if record.detach {
                            if super::lifecycle::classify_pause_kind(registry, &name)
                                == super::lifecycle::PauseKind::Breach
                            {
                                "it was paused by a BUDGET BREACH and stays suspended until \
                                 it is resumed or stopped — nothing resumes it unasked (with no \
                                 engine holding it there is no budget enforcement, so it would \
                                 run unsupervised past its ceiling); a normal stop of its host \
                                 stops it, unless the host releases it to its own Shim \
                                 (Handoff Mode, or an in-place upgrade), still suspended"
                            } else {
                                "it stays paused until it is resumed or stopped; a normal \
                                 stop of its host stops it, unless the host releases it to \
                                 its own Shim (Handoff Mode, or an in-place upgrade), still \
                                 paused; only an engine dropped without a shutdown (a program \
                                 embedding it) wakes a signal-paused child (SIGCONT) and \
                                 moves the row to running"
                            }
                        } else {
                            "it stays paused until an engine session resumes or \
                             stops it"
                        };
                        self.emit_diagnostic(&format!(
                            "{}: adopted a PAUSED instance (its previous engine died \
                             mid-pause, or it was paused before that engine exited) — \
                             adoption never auto-resumes; {}; `hekma agent resume {}` \
                             (or `stop`) is the explicit path",
                            name.as_str(),
                            resume_hint,
                            name.as_str(),
                        ));
                    }
                    // AI-44: re-evaluate budgets for the JUST-ADOPTED instance
                    // NOW, before returning — the durable ledger survived the
                    // engine crash, so an instance already past its ceiling must
                    // be enforced at startup, not left running unconstrained
                    // until the NEXT usage event happens to arrive (which may be
                    // never for a quiet agent). This is the SAME AD-7
                    // enforcement stage `ingest_usage` runs: a live config read,
                    // the committed per-run + cumulative ledger totals, the pure
                    // evaluators, record-first-then-act. Story 15-2: the call is
                    // deliberately NOT gated — an over-budget adopted Run is
                    // still ACTED UPON here — but the latch seeded above makes a
                    // breach already recorded for the RESUMED Run a no-op, so
                    // the action fires once per RUN, not once per command. The
                    // action (default pause) goes through the normal lifecycle
                    // path with the handle just re-held. Best-effort by
                    // contract: an enforcement error is a diagnostic, never an
                    // adoption failure.
                    self.enforce_budget(registry, &name, &run_id, &metering_source);
                    self.note_parked_while_running(registry, &name);
                }
                Ok(None) => {
                    // No live match — reconcile to `failed` HONESTLY (AI-8).
                    self.reconcile_orphan_failed(registry, &record);
                }
                Err(_) => {
                    // A backend adopt error is treated as "cannot confirm live" —
                    // reconcile to failed rather than leave a phantom row (AI-8).
                    self.reconcile_orphan_failed(registry, &record);
                }
            }
        }
        // Second pass: reconcile any instance left stuck in an active or
        // transitional state (`starting`/`stopping`/`running`/`paused`) with
        // no active spawn record (for example, a host killed before its
        // write-ahead record committed) honestly to `failed` so it is never
        // wedged.
        if let Ok(instances) = registry.list() {
            for inst in instances {
                if !matches!(
                    inst.state,
                    LifecycleState::Starting | LifecycleState::Stopping
                ) {
                    continue;
                }
                if self.instances.running.contains_key(&inst.name)
                    || self.skipped_live.contains(&inst.name)
                {
                    continue;
                }
                let detail = format!(
                    "previous engine exited while instance was '{}' without an active launch \
                     record — reconciled to failed on restart",
                    inst.state.as_str()
                );
                let _ = self.ensure_log_dir(registry, &inst.name);
                let _ = self.transition(
                    registry,
                    &inst.name,
                    inst.state,
                    LifecycleState::Failed,
                    TransitionCause::crashed(detail.clone()),
                );
                self.emit_diagnostic(&format!("{}: {detail}", inst.name.as_str()));
            }
        }
        // Story 21-2: a Run left open by a relaunch that never ran ends now.
        self.end_runs_without_a_process(registry);
        // Story 23-1: decide the legacy root route once per open, after every
        // adoption settled (the decision needs the full candidate list).
        self.decide_legacy_root(registry, &observed_adoptions);
        adopted
    }

    /// An adopted agent that RUNS while a `pause` latched on its Run parks
    /// its calls (the previous host died before pausing it, an engine
    /// released it awake, or it could not be paused): nothing else says so,
    /// and a `resume` is refused on a running agent. Name the way out.
    fn note_parked_while_running(&self, registry: &Registry, name: &InstanceName) {
        let running = registry
            .lookup(name)
            .is_ok_and(|instance| instance.state == LifecycleState::Running);
        let latched = registry
            .run_publisher()
            .current()
            .owner_of(name.as_str())
            .map(|owner| {
                (
                    owner.disposition.breach_pause,
                    owner.disposition.breach_pause_unpaused,
                )
            });
        let Some((parking, unpaused)) = latched else {
            return;
        };
        if !running || parking == 0 {
            return;
        }
        let reach = self.agent_proxy_reach(registry, name);
        let Some(calls) = reach.calls() else {
            return;
        };
        let name = name.as_str();
        // A resume lifts only a pause that is not known to have failed.
        let or_resume = if unpaused == 0 {
            ", or pause it and resume it"
        } else {
            ""
        };
        let what = if reach == crate::ports::ProxyReach::Reaches {
            "adopted a running instance whose calls are parked at the metering proxy by a \
             budget `pause`"
                .to_string()
        } else {
            format!("adopted a running instance under a budget `pause`: {calls} are parked")
        };
        self.emit_diagnostic(&format!(
            "{name}: {what}; raise or clear the ceiling (`hekma budget set {name}`){or_resume}"
        ));
    }

    /// Story 23-1 (Design Notes: Migration): the legacy root route. An
    /// `engine-observed` agent started before the shared Metering Proxy
    /// carries an origin-form base URL (`http://127.0.0.1:<port>`, no Run
    /// route path), and its Run recorded no upstream — only a pre-proxy
    /// launch can leave that column unset. When exactly one such agent is
    /// adopted, the proxy serves calls that match no binding and no Run
    /// route on its Run (through the legacy root), and records the decision
    /// so it survives restarts until the Run ends. With more than one, no
    /// path can tell their calls apart, so NONE gets the route — named
    /// loudly, with the restart-each-agent remediation.
    pub(super) fn decide_legacy_root(
        &mut self,
        registry: &Registry,
        adoptions: &[(InstanceName, RunId)],
    ) {
        let snapshot = registry.run_publisher().current();
        // Only agents whose Run recorded no upstream are pre-proxy ones; a
        // launch under the shared proxy always records it.
        let candidates: Vec<&(InstanceName, RunId)> = adoptions
            .iter()
            .filter(|(_, run)| {
                snapshot
                    .run(run)
                    .is_none_or(|entry| entry.upstream.is_none())
            })
            .collect();
        // A decision recorded by an earlier open stands until its Run ends.
        if let Ok(Some(run)) = registry.reader().legacy_run() {
            let still_open = registry.run_publisher().current().run(&run).is_some();
            if still_open {
                registry.run_publisher().publish_legacy_root(Some(run));
                return;
            }
            let _ = registry
                .writer()
                .call(move |ctx| ctx.store().set_legacy_run(None));
        }
        let names = |candidates: &[&(InstanceName, RunId)]| -> String {
            candidates
                .iter()
                .map(|(name, _)| name.as_str().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        };
        match candidates.as_slice() {
            [] => {}
            [(name, run)] => {
                // Resolve and record the agent's upstream (the route forwards
                // there), then publish the route. An unresolvable config
                // leaves the run with no route honestly (the diagnostic says
                // so); its Run keeps its records either way.
                let upstream = registry
                    .effective_config(name, ConfigLayer::empty())
                    .ok()
                    .and_then(|effective| config::resolve_upstream_base_url(&effective));
                let run = run.clone();
                match upstream {
                    Some(upstream) => {
                        let for_job = run.clone();
                        let publisher = std::sync::Arc::clone(registry.run_publisher());
                        let upstream_clone = upstream.clone();
                        let instance = name.clone();
                        let result = registry.writer().call(move |ctx| {
                            ctx.store()
                                .record_run_upstream(&for_job, Some(&upstream_clone))?;
                            ctx.store().set_legacy_run(Some(&for_job))?;
                            if let Some(entry) =
                                crate::domain::runs::ops::refreshed_entry(ctx.store(), &for_job)?
                            {
                                ctx.after_commit(move || {
                                    publisher.publish_changes(vec![entry], Vec::new())
                                });
                            }
                            Ok(())
                        });
                        match result {
                            Ok(()) => {
                                registry
                                    .run_publisher()
                                    .publish_legacy_root(Some(run.clone()));
                                self.emit_diagnostic(&format!(
                                    "{}: adopted an engine-observed agent started before the \
                                     shared metering proxy; its calls reach its Run through the \
                                     legacy root route (paths that match no binding and no Run \
                                     route) until its Run ends — restart it to move it onto its \
                                     own Run route",
                                    instance.as_str(),
                                ));
                            }
                            Err(err) => {
                                self.emit_diagnostic(&format!(
                                    "{}: the legacy root route for its pre-proxy agent could not \
                                     be recorded ({err}); its model calls will be refused with \
                                     no route until the agent is restarted",
                                    instance.as_str(),
                                ));
                            }
                        }
                    }
                    None => {
                        self.emit_diagnostic(&format!(
                            "{}: adopted a pre-proxy engine-observed agent whose upstream could \
                             not be resolved from its config, so it has no legacy root route; \
                             its model calls will be refused with no route until the agent is \
                             restarted with `metering.upstream_base_url` set",
                            name.as_str(),
                        ));
                    }
                }
            }
            many => {
                self.emit_diagnostic(&format!(
                    "{} engine-observed agents started before the shared metering proxy were \
                     adopted, and a call cannot be told apart by path alone, so none of them \
                     gets the legacy root route; restart each agent to move it onto its own \
                     Run route",
                    names(many),
                ));
            }
        }
    }

    /// Reconcile a non-adopted orphan record to `failed` (AI-8): the process is
    /// gone (or unconfirmable), so a persisted `running`/`paused` row must NOT be
    /// left implying supervision that does not exist. Records a `Crashed` cause
    /// naming the orphan + the last-known cause, then clears the record. If the
    /// current state is already terminal (`failed`/`stopped`) we only clear the
    /// stale record. Best-effort — a persist failure leaves the record for the
    /// next open.
    fn reconcile_orphan_failed(&self, registry: &Registry, record: &SpawnRecord) {
        let name = &record.name;
        let state = match registry.lookup(name) {
            Ok(inst) => inst.state,
            Err(_) => {
                // Row gone — just drop the stale record.
                let _ = registry.clear_spawn_record(name);
                return;
            }
        };
        if matches!(
            state,
            LifecycleState::Starting
                | LifecycleState::Stopping
                | LifecycleState::Running
                | LifecycleState::Paused
        ) {
            let last = record
                .last_known_cause
                .as_deref()
                .unwrap_or("no prior cause recorded");
            let detail = format!(
                "orphan not found on engine restart (process pid {} is gone or was reused); \
                 last known: {last}",
                record.fingerprint.pid,
            );
            let _ = self.ensure_log_dir(registry, name);
            let _ = self.transition(
                registry,
                name,
                state,
                LifecycleState::Failed,
                TransitionCause::crashed(detail),
            );
        }
        // Settle the stale record either way (its process is gone). Story
        // 14-2: the settle retains an established acp session id on a pid-0
        // seed row — the crash the reconcile names is exactly when the NEXT
        // start's `session/load` resume matters — and is byte-identical to a
        // plain clear for records without one.
        let _ = registry.settle_spawn_record(name);
    }

    /// The ONE degraded-read diagnostic of the phase-4 liveness lookup
    /// (review round 1, P2) — shared by the real store-error path and the
    /// cfg(test) seam so both emit byte-identically.
    fn emit_liveness_lookup_degraded(&self, name: &InstanceName, reason: &str) {
        self.emit_diagnostic(&format!(
            "{}: declared liveness check could not consult the instance state \
             (store read failed): {reason} — checks paused until reads recover",
            name.as_str(),
        ));
    }

    // ---- internals ----
}

/// How many complete liveness flap cycles (window open → recovery) emit
/// their first-failure/recovery diagnostic PAIRS within one Run before the
/// pairs go silent (review round 1, P6). A flapping signal that never
/// expires is contract-correct — persistence is the window's job — but an
/// unbounded diagnostic pair per flap is per-tick spam in slow motion: three
/// pairs tell the operator everything, then ONE suppression note says the
/// quiet part, and the window keeps expiring on schedule regardless.
const LIVENESS_REOPEN_DIAGNOSTIC_BUDGET: u32 = 3;

/// How long an adoption waits for a Shim that answers Busy while its
/// previous controller's connection closes (an in-place upgrade's
/// successor reconnects moments after the old host let go).
const SHIM_BUSY_GRACE: std::time::Duration = std::time::Duration::from_secs(2);

/// The expiry-verdict onset note (review round 1, P7): for a HEARTBEAT-FILE
/// check, how much staler the file already was at the first OBSERVED failure
/// than the observed streak itself — the engine can stat the file at expiry
/// and subtract what the window measured, surfacing the pre-existing
/// staleness the observation could not see. `None` for an http-get check (a
/// refused connection leaves no statable artifact), for a file that cannot
/// be stat'ed honestly, and when the file's current age does not exceed the
/// observed streak (nothing pre-existing to name). Best-effort by design:
/// a note is additive honesty, never a gate on the failure itself.
fn liveness_expiry_onset_note(
    check: &LivenessCheck,
    home: &std::path::Path,
    failing_for_ms: u64,
) -> Option<String> {
    let LivenessCheck::HeartbeatFile(h) = check else {
        return None;
    };
    // The SAME home-relative resolution the evaluator uses (evaluate's
    // HeartbeatFile arm), so the note stats the exact file that was judged
    // stale.
    let path = if std::path::Path::new(&h.path).is_absolute() {
        std::path::PathBuf::from(&h.path)
    } else {
        home.join(&h.path)
    };
    let metadata = std::fs::metadata(&path).ok()?;
    if !metadata.is_file() {
        return None;
    }
    let modified = metadata.modified().ok()?;
    let age_now_ms = std::time::SystemTime::now()
        .duration_since(modified)
        .unwrap_or(std::time::Duration::ZERO)
        .as_millis() as u64;
    if age_now_ms > failing_for_ms {
        Some(format!(
            "the heartbeat file was already ~{}ms stale at first observation",
            age_now_ms - failing_for_ms
        ))
    } else {
        None
    }
}

#[cfg(test)]
mod classifier_tests {
    //! Story 18-3's pure classifier (`portable_code` + `classify_exit`) —
    //! unit-tested beside their module (the restart.rs precedent: these are
    //! pure decision fns, no Supervisor needed; the integration matrix lives
    //! in `tests/exit_codes.rs`).

    use super::*;
    use hekma_adapter_api::ExitCodeClasses;

    fn classes(rr: &[u16], clean: &[u16]) -> Option<ExitCodeClasses> {
        Some(ExitCodeClasses {
            restart_requested: rr.to_vec(),
            clean: clean.to_vec(),
        })
    }

    #[test]
    fn portable_code_accepts_only_the_portable_domain() {
        // The validated manifest domain is 0..=255; anything outside (a
        // wide Windows code, a negative) is None — never classified.
        assert_eq!(portable_code(0), Some(0));
        assert_eq!(portable_code(75), Some(75));
        assert_eq!(portable_code(255), Some(255));
        assert_eq!(portable_code(256), None, "above the portable domain");
        assert_eq!(portable_code(-1), None, "negative is out of domain");
        assert_eq!(portable_code(i32::MAX), None);
    }

    #[test]
    fn classify_requires_coded_exit_running_state_and_declared_class() {
        let codes = classes(&[75], &[0]);
        // The happy path: a coded exit out of running on a declared code.
        assert_eq!(
            classify_exit(
                &codes,
                &CrashInput::Exited(Some(75)),
                LifecycleState::Running
            ),
            Some((ExitClass::RestartRequested, 75))
        );
        assert_eq!(
            classify_exit(
                &codes,
                &CrashInput::Exited(Some(0)),
                LifecycleState::Running
            ),
            Some((ExitClass::Clean, 0))
        );
        // Signal termination (no code): never classified.
        assert_eq!(
            classify_exit(&codes, &CrashInput::Exited(None), LifecycleState::Running),
            None
        );
        // A poll-failure "crash" carries no exit: never classified.
        assert_eq!(
            classify_exit(
                &codes,
                &CrashInput::PersistentPollFailure { sole_handle: true },
                LifecycleState::Running
            ),
            None
        );
        // The state gate: the classes classify RUNS — a crash out of
        // `paused` (or any non-running state) rides the plain crash path.
        assert_eq!(
            classify_exit(
                &codes,
                &CrashInput::Exited(Some(75)),
                LifecycleState::Paused
            ),
            None
        );
        assert_eq!(
            classify_exit(
                &codes,
                &CrashInput::Exited(Some(0)),
                LifecycleState::Starting
            ),
            None,
            "a launch-phase exit is a launch failure, never classified"
        );
        // No declared section (the byte-identical majority): nothing classifies.
        assert_eq!(
            classify_exit(
                &None,
                &CrashInput::Exited(Some(75)),
                LifecycleState::Running
            ),
            None
        );
        // Declared section, UNDECLARED code: the plain crash path.
        assert_eq!(
            classify_exit(
                &codes,
                &CrashInput::Exited(Some(99)),
                LifecycleState::Running
            ),
            None
        );
        // Out-of-domain codes never match a declared list (the validated
        // lists are 0..=255, so a wide Windows code simply never matches).
        assert_eq!(
            classify_exit(
                &codes,
                &CrashInput::Exited(Some(331)),
                LifecycleState::Running
            ),
            None
        );
    }
}
