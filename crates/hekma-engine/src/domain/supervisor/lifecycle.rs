//! lifecycle family — split out of the supervisor monolith by story 13-3
//! (epic-13; boundary ratified 2026-09-19, study: Option B). Pure move:
//! additional `impl Supervisor` block, no signature or behavior change.

use super::drain::{render_command, run_bounded_command, BoundedCommandOutcome};
use super::*;
use crate::domain::runs::ops::RunFate;

/// Off-lock payload extracted by [`Supervisor::prepare_stop`] so the blocking
/// `backend.stop` ladder executes with NO global `registry` or `supervisor`
/// locks held (Phase 3A / PR 3.1).
pub(crate) struct StopWork {
    name: InstanceName,
    stopping: LifecycleState,
    window: Duration,
    terminal_drain: Option<(bool, u64)>,
    supervised: Option<Supervised>,
    log_capture: Option<crate::ports::LogCapture>,
    #[cfg(test)]
    injected_fault: Option<Result<crate::ports::StopOutcome, BackendError>>,
    #[cfg(test)]
    test_delay: Option<Duration>,
}

/// Result of [`Supervisor::prepare_stop`].
pub(crate) enum StopPrep {
    /// Already settled synchronously (the `stop_unconfirmed` retry fast path).
    Settled(AgentInstance),
    /// Ready to run [`execute_stop_off_lock`] without any engine locks held.
    RunOffLock(Box<StopWork>),
}

/// Execute the potentially multi-second `backend.stop` ladder OFF-LOCK
/// (neither `registry` nor `supervisor` mutex is held). Wrapped in
/// `catch_unwind` so a backend panic still returns `work` to `finish_stop`
/// and never leaks `stopping_in_flight`.
pub(crate) fn execute_stop_off_lock(
    mut work: StopWork,
) -> (StopWork, Result<crate::ports::StopOutcome, BackendError>) {
    #[cfg(test)]
    if let Some(delay) = work.test_delay.take() {
        std::thread::sleep(delay);
    }
    let raw_stop = match work.supervised.as_mut() {
        Some(supervised) => {
            #[cfg(test)]
            if let Some(faulted) = work.injected_fault.take() {
                faulted
            } else {
                match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    proc::ProcBackend::new().stop(&mut supervised.handle, work.window)
                })) {
                    Ok(res) => res,
                    Err(_) => Err(BackendError::Control {
                        op: "stop",
                        detail: "backend stop panicked while running off-lock".to_string(),
                    }),
                }
            }
            #[cfg(not(test))]
            {
                match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    proc::ProcBackend::new().stop(&mut supervised.handle, work.window)
                })) {
                    Ok(res) => res,
                    Err(_) => Err(BackendError::Control {
                        op: "stop",
                        detail: "backend stop panicked while running off-lock".to_string(),
                    }),
                }
            }
        }
        None => Ok(crate::ports::StopOutcome { forced: false }),
    };
    (work, raw_stop)
}

impl Supervisor {
    /// Whether an off-lock `stop` is currently running for `name`.
    pub(crate) fn is_stopping_in_flight(&self, name: &InstanceName) -> bool {
        self.instances.stopping_in_flight.contains_key(name)
    }

    /// Completion notifiers for all currently in-flight off-lock stops so
    /// `Engine::shutdown` can wait for concurrent operator stops to finish.
    pub(crate) fn stopping_in_flight_waiters(&self) -> Vec<std::sync::Arc<tokio::sync::Notify>> {
        self.instances
            .stopping_in_flight
            .values()
            .map(|entry| std::sync::Arc::clone(&entry.done))
            .collect()
    }

    /// Cancel a pending backoff restart for a `failed` instance and settle it
    /// to `stopped` (Phase 3B / PR 3.5).
    pub(crate) fn cancel_pending_restart_to_stopped(
        &mut self,
        registry: &Registry,
        name: &str,
    ) -> Result<AgentInstance, EngineError> {
        let name = InstanceName::new(name).map_err(|reason| EngineError::InvalidName {
            name: name.to_string(),
            reason,
        })?;
        let instance = registry.lookup(&name).map_err(registry_to_engine)?;
        if instance.state != LifecycleState::Failed {
            return Err(EngineError::InvalidTransition(
                crate::domain::LifecycleError::InvalidTransition {
                    from: instance.state,
                    command: LifecycleCommand::Stop,
                },
            ));
        }
        self.instances.requested_restart_streaks.remove(&name);
        self.instances.requested_recycle_timestamps.remove(&name);
        self.instances.requested_recycle_timestamps.remove(&name);
        let _ = registry.settle_spawn_record(&name);
        self.transition(
            registry,
            &name,
            LifecycleState::Failed,
            LifecycleState::Stopped,
            TransitionCause::StopGraceful,
        )?;
        registry.lookup(&name).map_err(registry_to_engine)
    }

    /// Apply +0..25% positive jitter for production backoff schedules
    /// (`base >= 1s`) while keeping fast scaled test schedules deterministic.
    pub(super) fn backoff_delay_with_production_jitter(&self, attempt: u32) -> Duration {
        if self.shared.backoff.base() >= Duration::from_secs(1) {
            let seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0)
                ^ (u64::from(attempt).wrapping_mul(0x9E37_79B9_7F4A_7C15));
            self.shared.backoff.delay_for_jittered(attempt, seed)
        } else {
            self.shared.backoff.delay_for(attempt)
        }
    }
    /// Perform ONE Restart Policy restart of a crashed instance (story 1-6, AC4).
    ///
    /// Called by the engine cadence AFTER it has waited the backoff
    /// [`RestartPlan::delay`]. Re-runs the start path (`failed → starting →
    /// running`) recording a [`TransitionCause::Restarted`] with the consecutive
    /// `attempt` + the `waited` backoff, and keeps the persisted restart count at
    /// `attempt`.
    ///
    /// Interaction with a concurrent `stop`: `restart` re-runs the start path, so
    /// its transition gate is `next_state(state, Start)`. That gate only accepts
    /// `failed` (or registered/stopped); if the instance was already restarted to
    /// `running` by an EARLIER plan, or an operator stopped it back to `stopped`,
    /// the gate rejects and this restart is a harmless no-op. NOTE: during the
    /// backoff WINDOW the instance is `failed`, and `next_state(Failed, Stop)` is
    /// an `InvalidTransition` — so an operator cannot `stop` a mid-backoff
    /// instance to pre-empt this restart (there is no `failed → stopping` edge
    /// this story; adding one is out of scope). The restart therefore proceeds; a
    /// stop is only effective once the instance is `running` again.
    pub fn restart(
        &mut self,
        registry: &Registry,
        name: &str,
        attempt: u32,
        waited: Duration,
    ) -> Result<AgentInstance, EngineError> {
        // Review round 2: a RESTART of a DETACHED agent must stay detached.
        // The write-ahead record survives the crash (only a clean stop clears
        // it), so it is the durable source of the spawn's detached-ness — read
        // it BEFORE `start_inner` rewrites the record. Dropping the flag here
        // (the pre-patch hardcoded `false`) would silently restart the agent
        // ATTACHED and downgrade the record, killing the agent at this
        // engine's clean exit — the exact surprise `--detach` promises away.
        // A missing/unreadable record falls back to the supervised (attached)
        // default, matching how the pre-12-1 records read.
        let instance_name = InstanceName::new(name).map_err(|reason| EngineError::InvalidName {
            name: name.to_string(),
            reason,
        })?;
        let detach = registry
            .spawn_record(&instance_name)
            .ok()
            .flatten()
            .map(|record| record.detach)
            .unwrap_or(false);
        self.start_inner(registry, name, Some((attempt, waited)), detach)
    }

    /// Stop a running Agent Instance (AC3/AC4).
    ///
    /// Transitions `running → stopping`, requests graceful shutdown via the
    /// backend and escalates to a forced kill after `window` (default
    /// [`DEFAULT_STOP_WINDOW`]) if needed, records the escalation in the instance
    /// log, then `stopping → stopped`. No process of the instance survives (the
    /// backend kills the whole group/job) — in the NORMAL case.
    ///
    /// **Bounded death confirmation (fix pass, review of #80 follow-up — the
    /// CRITICAL finding):** after escalating to a forced kill, the backend
    /// CONFIRMS death bounded to [`crate::ports::KILL_CONFIRM_TIMEOUT`] (see
    /// its docs for the mechanism: a fast writer can exhaust disk and enter
    /// an OS-level uninterruptible I/O wait immune to every signal, including
    /// the one just sent). If confirmation is not reached within that bound,
    /// this returns [`EngineError::StopUnconfirmed`] instead of continuing to
    /// block — the instance stays `stopping` (never a false `stopped`), and
    /// the handle is RETAINED (not dropped) so the situation can be
    /// reconciled later.
    ///
    /// **No compounding on retry:** a SUBSEQUENT `stop` call against an
    /// instance still `stopping` with a retained (unconfirmed) handle does
    /// NOT re-run the whole SIGTERM/graceful-window/SIGKILL/confirm sequence
    /// — it performs a single cheap, NON-BLOCKING liveness poll instead
    /// (`ProcessBackend::poll`, never `ProcessBackend::stop`). If the process
    /// has since actually exited (the OS condition cleared), this
    /// SELF-HEALS: it completes the stuck `stopping → stopped` transition
    /// right here. If it is still alive, this fails fast with the SAME
    /// honest [`EngineError::StopUnconfirmed`], with no new signal and no new
    /// wait. (The crash-detection reaper's own poll, `poll_once`, performs
    /// the identical reconciliation if it observes the exit first — whichever
    /// happens first, the row does not stay permanently stuck.)
    pub fn stop(
        &mut self,
        registry: &Registry,
        name: &str,
        window: Option<Duration>,
    ) -> Result<AgentInstance, EngineError> {
        self.stop_inner(registry, name, window, None, None)
    }

    /// Stop driven by a budget BREACH (story 3-2). Identical to [`Supervisor::stop`]
    /// (graceful → forced escalation, story 1-4) except the `running → stopping`
    /// edge carries the [`TransitionCause::BudgetExceeded`] cause instead of a plain
    /// `stop` command, so the lifecycle log explains WHY. The terminal
    /// `stopping → stopped` edge keeps its graceful/forced cause (the escalation
    /// detail). Takes `&InstanceName` (the caller already validated it).
    pub(super) fn stop_with_cause(
        &mut self,
        registry: &Registry,
        name: &InstanceName,
        cause: TransitionCause,
    ) -> Result<AgentInstance, EngineError> {
        self.stop_inner(registry, name.as_str(), None, Some(cause), None)
    }

    /// The shared stop driver (story 1-4 + story 3-2 cause override).
    ///
    /// `cause_override`: when `Some`, replaces the `running → stopping` cause
    /// (a budget stop records `BudgetExceeded`); `None` uses the plain `stop`
    /// command cause (an operator `kt agent stop` is unchanged). The terminal edge
    /// always records the graceful/forced escalation cause regardless.
    ///
    /// `terminal_drain` (story 18-4): `Some((completed, waited_ms))` ONLY from
    /// the drain composite — the DURABLE drain outcome the terminal edge
    /// records. A graceful finish (no escalation) carries the
    /// [`TransitionCause::DrainStopped`] cause verbatim; a FORCED finish keeps
    /// [`TransitionCause::StopForced`] (forced honesty outranks) with the
    /// drain outcome folded into its detail string, so the outcome stays
    /// durable either way. Every non-drain caller passes `None` — the
    /// terminal causes are byte-identical to the pre-18-4 behavior.
    pub(super) fn stop_inner(
        &mut self,
        registry: &Registry,
        name: &str,
        window: Option<Duration>,
        cause_override: Option<TransitionCause>,
        terminal_drain: Option<(bool, u64)>,
    ) -> Result<AgentInstance, EngineError> {
        match self.prepare_stop(registry, name, window, cause_override, terminal_drain)? {
            StopPrep::Settled(instance) => Ok(instance),
            StopPrep::RunOffLock(work) => {
                let (work, raw_stop) = execute_stop_off_lock(*work);
                self.finish_stop(registry, work, raw_stop)
            }
        }
    }

    /// Phase 1 of an off-lock stop (under lock): validate state, transition
    /// `running|paused -> stopping`, pre-stop resume/cancel/drain, extract the
    /// handle out of `running`, and mark `stopping_in_flight`.
    pub(crate) fn prepare_stop(
        &mut self,
        registry: &Registry,
        name: &str,
        window: Option<Duration>,
        cause_override: Option<TransitionCause>,
        terminal_drain: Option<(bool, u64)>,
    ) -> Result<StopPrep, EngineError> {
        let name = InstanceName::new(name).map_err(|reason| EngineError::InvalidName {
            name: name.to_string(),
            reason,
        })?;
        if self.instances.stopping_in_flight.contains_key(&name) {
            return Err(EngineError::InvalidTransition(
                crate::domain::LifecycleError::InvalidTransition {
                    from: LifecycleState::Stopping,
                    command: LifecycleCommand::Stop,
                },
            ));
        }
        let instance = registry.lookup(&name).map_err(registry_to_engine)?;

        // Fix pass (review of #80 follow-up — the CRITICAL finding): a RETRY
        // `stop` against an instance already `stopping` whose handle is
        // marked `stop_unconfirmed` means a PRIOR pass through THIS function
        // already sent SIGKILL but could not confirm death within
        // KILL_CONFIRM_TIMEOUT (`EngineError::StopUnconfirmed`) — most likely
        // because the process is stuck in an OS-level uninterruptible I/O
        // wait. The transition gate below (`next_state`) has no
        // `(Stopping, Stop)` row, so an unmodified retry would either reject
        // with a generic, non-self-healing `InvalidTransition`, or (if that
        // gate were bypassed) re-run the WHOLE SIGTERM/graceful-window/
        // SIGKILL/confirm sequence for an outcome we can already suspect is
        // unchanged — exactly the compounding wait this fix pass closes.
        // Instead: a single cheap, NON-BLOCKING poll (`ProcessBackend::poll`,
        // never `ProcessBackend::stop`) decides the outcome — self-heals if
        // the process has since actually died (the OS condition cleared), or
        // fails fast with the SAME honest error if it is still alive, with NO
        // new signal and NO new wait. Gated specifically on `stop_unconfirmed`
        // (not merely "state is `stopping`") so this new branch changes
        // behavior ONLY for the scenario it targets — an externally-forced
        // `stopping` row with no real stop attempt behind it (as
        // `poll_once_ignores_an_exit_during_a_requested_stop_not_a_crash`
        // exercises) takes the ORIGINAL, unchanged path below.
        if instance.state == LifecycleState::Stopping {
            // AI-12 wiring seam (cfg(test)), the second poll site: the armed
            // pid's poll fails with an injected error HERE too, driving the
            // retry branch's error map (EngineError::Backend) without staging
            // a real procfs outage — same probe shape as `poll_once`'s phase
            // 1 (short immutable borrows BEFORE the mutable handle borrow).
            #[cfg(test)]
            let injected = {
                let pid = self
                    .instances
                    .running
                    .get(&name)
                    .map(|supervised| self.shared.backend.pid(&supervised.handle));
                pid.and_then(|pid| self.injected_poll_fault(pid))
            };
            #[cfg(not(test))]
            let injected = None;
            let stuck = match self.instances.running.get_mut(&name) {
                Some(supervised) if supervised.stop_unconfirmed => {
                    let status = match injected {
                        Some(source) => Err(source),
                        None => self.shared.backend.poll(&mut supervised.handle),
                    }
                    .map_err(|source| EngineError::Backend {
                        name: name.as_str().to_string(),
                        source,
                    })?;
                    let log_capture = self.shared.backend.log_capture(&supervised.handle);
                    Some((status, log_capture))
                }
                _ => None,
            };
            if let Some((status, log_capture)) = stuck {
                if !status.is_exited() {
                    // Still stuck: fail fast, honestly, with no new blocking.
                    return Err(EngineError::StopUnconfirmed {
                        name: name.as_str().to_string(),
                        timeout_secs: KILL_CONFIRM_TIMEOUT.as_secs(),
                    });
                }
                // Self-healing: the process has now actually exited (the OS
                // condition that made confirmation time out has cleared).
                // Complete the stuck `stopping -> stopped` transition exactly
                // as the ordinary path below would have on confirmed death.
                self.clear_poll_error_streak(&name);
                // 18-3 review: a stop ends any requested-recycle chain —
                // drop its streak too (no leak; the next start paces
                // from the base).
                self.instances.requested_restart_streaks.remove(&name);
                self.instances.requested_recycle_timestamps.remove(&name);
                self.instances.running.remove(&name);
                // Story 14-2: the settle retains an acp session id (see the
                // ordinary stop path); identical to a clear otherwise.
                registry
                    .settle_spawn_record(&name)
                    .map_err(registry_to_engine)?;
                self.transition_with_log_capture(
                    registry,
                    &name,
                    LifecycleState::Stopping,
                    LifecycleState::Stopped,
                    TransitionCause::stop_forced(
                        "SIGKILL was sent by an earlier stop attempt; the process's death was \
                         confirmed on a later reconciliation (it may have been stuck in an \
                         OS-level I/O wait that has since cleared)",
                    ),
                    log_capture,
                    RunFate::Terminal,
                )?;
                return registry
                    .lookup(&name)
                    .map(StopPrep::Settled)
                    .map_err(registry_to_engine);
            }
        }

        // Transition gate (AC4): stop on stopped / registered / … rejects here
        // with the uniform InvalidTransition, before touching any process.
        let stopping = next_state(instance.state, LifecycleCommand::Stop)?;

        // The live-owner boundary's STOP-side counterpart: an explicit stop
        // against a record THIS engine holds no handle for (adoption skipped
        // a LIVE owner's record — or the handle was never re-held for any
        // other reason) RE-ACQUIRES the process on demand by its durable
        // fingerprint, so `stop` semantics are EXACTLY what they were before
        // the boundary: the ladder below really runs against the real
        // process and the terminal state is true — never a phantom
        // `stopped` row settled over a live process, and never a silent
        // no-op where an operator asked for a stop. The re-acquired handle
        // rides the record's detach flag (a detached record's handle comes
        // back disarmed — nothing its drop could kill, and the ladder has
        // confirmed death before then anyway). Benign commands never reach
        // here: only the explicit stop path does. A record whose process is
        // GONE adopts nothing — the honest no-process stop below stands.
        if !self.instances.running.contains_key(&name) {
            let record = registry
                .spawn_record(&name)
                .ok()
                .flatten()
                .filter(|record| record.fingerprint.pid != 0);
            if let Some(record) = record {
                // Story 24-1: through the process's Shim when one answers;
                // otherwise by the child's fingerprint (an explicit stop
                // acts even when another engine holds the Shim).
                let adopted = match self
                    .shared
                    .backend
                    .reacquire_shim(&record, registry.paths.state_base())
                    .0
                {
                    proc::ShimReacquire::Held(handle) => Ok(Some(handle)),
                    proc::ShimReacquire::Busy | proc::ShimReacquire::None => self
                        .shared
                        .backend
                        .adopt(&record.fingerprint, record.detach),
                };
                match adopted {
                    Ok(Some(handle)) => {
                        self.emit_diagnostic(&format!(
                            "{}: re-acquired the supervised process for this stop by its \
                             spawn-record fingerprint (this engine held no handle for it) — \
                             the stop ladder runs on the re-held handle",
                            name.as_str(),
                        ));
                        // A STOP-ONLY view: no capture pipeline, no listener,
                        // no acp connection (the adopted process is not
                        // re-piped); cursors at the CURRENT end of the logs
                        // (the terminal drains below read to EOF from there,
                        // exactly the adoption cursor discipline); the Run id
                        // resumes from the record so any final usage the
                        // agent flushes before it dies lands under the Run
                        // it belongs to (a pre-v9 record with no id mints —
                        // this stop is terminal, so no write-back is needed).
                        let run_id = record.run_id.clone().unwrap_or_else(RunId::mint);
                        let is_acp = registry
                            .lookup(&name)
                            .map(|instance| crate::acp::is_acp_kind(&instance.kind))
                            .unwrap_or(false);
                        let is_claude = registry
                            .lookup(&name)
                            .map(|instance| crate::adapter::claude::is_claude_kind(&instance.kind))
                            .unwrap_or(false);
                        self.instances.running.insert(
                            name.clone(),
                            Supervised {
                                handle,
                                run_id,
                                metering_source: registry
                                    .metering_source(&name)
                                    .unwrap_or_else(|_| "self-reported".to_string()),
                                usage_cursor: self.agent_log_len(registry, &name),
                                usage_park_attempts: None,
                                stderr_usage_cursor: self.agent_stderr_log_len(registry, &name),
                                stderr_usage_park_attempts: None,
                                sentinel_lines_seen: false,
                                is_acp,
                                is_claude,
                                claude_usage_seq: 0,
                                claude_session_id: record.acp_session_id.clone(),
                                capture_mode: None,
                                launch_generation: registry
                                    .launch_generation(&name)
                                    .unwrap_or_default(),
                                observed_route: false,
                                stop_unconfirmed: false,
                                adopted: true,
                                acp: None,
                                // Story 18-2: a STOP-ONLY re-acquire declares no
                                // liveness check — this Supervised exists to drive
                                // the record to a terminal state, so there is no
                                // window to open and nothing to probe.
                                liveness_check: None,
                                liveness_failing_since: None,
                                liveness_reopens: 0,
                                // Story 18-3: a STOP-ONLY re-acquire classifies
                                // nothing (the stop is the operator's act) and
                                // anchors at the re-acquire instant — this
                                // Supervised never reaches a crash
                                // classification anyway (the stop ladder
                                // terminalizes it).
                                exit_codes: None,
                                running_since: std::time::Instant::now(),
                                // Story 18-4: the cooperative posture is
                                // RE-DERIVED from the durable record — a
                                // handle re-acquired while a command-pause
                                // edge is the latest truth keeps its
                                // cooperative pause honestly (the stop
                                // ladder's cooperative skip then applies to
                                // it, exactly as if this engine had run the
                                // command itself). Cross-lifetime honesty
                                // per the 18-4 spec: never persisted, always
                                // re-derived.
                                cooperatively_paused: classify_pause_kind(registry, &name)
                                    == PauseKind::Cooperative,
                            },
                        );
                    }
                    // The process is gone: the honest no-process stop below.
                    Ok(None) => {}
                    Err(detail) => {
                        // Surfaced (AI-18): the stop proceeds to the old
                        // no-handle arm, which names the unreachable
                        // process honestly rather than pretending.
                        self.emit_diagnostic(&format!(
                            "{}: could not re-acquire the supervised process for this stop \
                             ({detail}); if it is still alive the stop settles the record \
                             without reaching the process",
                            name.as_str(),
                        ));
                    }
                }
            }
        }

        let window = window.unwrap_or(DEFAULT_STOP_WINDOW);
        self.ensure_log_dir(registry, &name)?;

        // running → stopping (a story-3-2 budget stop overrides the cause).
        self.transition(
            registry,
            &name,
            instance.state,
            stopping,
            cause_override
                .unwrap_or_else(|| TransitionCause::command(LifecycleCommand::Stop.as_str())),
        )?;

        // A stop that starts from a REAL suspension must RESUME the process
        // first: POSIX holds a signal to a SIGSTOPped process PENDING until
        // SIGCONT, so the ladder's graceful SIGTERM could never be delivered
        // to a suspended agent — the window always burned and the escalation
        // force-killed it ("paused agents killed without a graceful stop",
        // the reported serve-shutdown bug; a direct `kt agent stop` of a
        // paused instance hit the same wall). Resuming lets the graceful
        // signal reach the agent, so a cooperative agent exits within the
        // window and the terminal cause is `StopGraceful`. The gate is the
        // PRIOR row state (`paused`) — the suspension is a fact about the
        // process this engine holds a handle for — and the resume runs
        // BEFORE the acp turn-cancel write below (a frozen agent cannot read
        // a cancel). Best-effort + surfaced (AI-18): a resume failure
        // proceeds into the ladder anyway — the window may elapse and
        // escalate, exactly the pre-fix outcome, never a blocked stop. On
        // Windows the best-effort pause never suspends (a paused row's
        // process keeps running), and `resume` there is the documented
        // no-op — the ladder is unchanged on that platform.
        //
        // Story 18-4 — the COOPERATIVE exception: when the pause was
        // delivered by the adapter's declared `[lifecycle.pause]` COMMAND
        // (the in-memory cooperative flag), there is NO OS suspension to
        // undo — the suspension lives inside the agent, and the OS resume
        // signal is at best a harmless no-op and at worst a lie the ledger
        // would inherit. The ladder SKIPS the signal entirely (the stop
        // ladder's cooperative skip — the agent remains free to honor its
        // own graceful exit within the window) and says so: one honest
        // diagnostic naming the skip, never a silent divergence from the
        // signal path. No handle held → nothing to read and nothing to
        // signal — the pre-18-4 silence stands.
        if instance.state == LifecycleState::Paused {
            let cooperatively_paused = self
                .instances
                .running
                .get(&name)
                .map(|supervised| supervised.cooperatively_paused)
                .unwrap_or(false);
            if cooperatively_paused {
                self.emit_diagnostic(&format!(
                    "{}: paused COOPERATIVELY (its declared pause command) — no OS resume \
                     signal is sent before the stop ladder (the suspension lives in the \
                     agent, not the process); the ladder proceeds directly",
                    name.as_str(),
                ));
            } else {
                let resume_outcome = self.instances.running.get_mut(&name).map(|supervised| {
                    // Story 20-1 review — the cfg(test) fault-injection
                    // seam extended to THIS direct backend.resume (the
                    // stop ladder's own pre-flight resume, NOT the
                    // `signal_backend` path a `pause`/`resume` command
                    // takes): a real un-signalable paused process cannot
                    // be staged hermetically, so the armed name fails
                    // here with an injected error — the seam truly fronts
                    // EVERY backend pause/resume now (see the
                    // `signal_fault_names` field docs).
                    #[cfg(test)]
                    if self.signal_fault_names.contains(&name) {
                        return Err(BackendError::Control {
                            op: "resume",
                            detail: "injected cfg(test) signal fault \
                                         (stop-ladder resume seam)"
                                .to_string(),
                        });
                    }
                    self.shared.backend.resume(&mut supervised.handle)
                });
                match resume_outcome {
                    Some(Ok(())) => {
                        self.emit_diagnostic(&format!(
                            "{}: resumed the paused process before the stop ladder — a \
                             suspended process cannot receive the graceful stop signal (it \
                             stays pending until the process continues)",
                            name.as_str(),
                        ));
                    }
                    Some(Err(detail)) => {
                        self.emit_diagnostic(&format!(
                            "{}: could not resume the paused process before the stop ladder \
                             ({detail}); the ladder proceeds regardless — the graceful window \
                             may elapse and escalate to a forced kill",
                            name.as_str(),
                        ));
                    }
                    None => {}
                }
            }
        }

        // Story 14-1 (spine AD-19): for an `acp` instance with a turn in
        // flight, write `session/cancel` FIRST (the bounded write; the agent
        // aborts its turn), then proceed through the EXISTING stop ladder
        // unchanged. Best-effort + surfaced: a cancellation that could not be
        // delivered emits one diagnostic, and the ladder runs regardless.
        // Pause/resume are untouched (process semantics for every kind).
        self.cancel_in_flight_acp_turn(&name);

        // Drain any final self-reported usage the agent emitted before the stop, so
        // the last batch of a Run is not lost to the race between "agent printed it"
        // and "we killed the process" (story 3-1). TERMINAL drain: the process is
        // about to be gone, so a final newline-less usage line is consumed to
        // end-of-log rather than stranded (H1). Best-effort — a drain hiccup never
        // blocks the stop. Story 14-3 (T3): an acp instance's stderr sentinel
        // channel drains here too, under the same terminal rule (its own cursor).
        self.drain_self_reported_for(registry, &name, DrainMode::Terminal);
        // Story 23-1: engine-observed usage commits in the store writer's
        // proxied close job (no queue to drain); the committed evaluations
        // already in the inbox publish before the stop tears the Run down.
        self.drain_proxy_inbox(registry);
        // Story 14-1: surface any queued acp notices before the transport
        // tears down with the handle (malformed lines, permission denials,
        // usage updates — surfaced, never lost silently to the stop).
        self.drain_acp_notices_for(&name);

        // Ask the backend to stop the process (group/job). If we have no handle
        // for it (the row says running but this engine holds no handle AND orphan
        // adoption found no live process), the desired end state "no process of
        // the instance survives" already holds, so we treat it as a graceful
        // stop. With story 1-6 adoption, a handle for a still-live process
        // started by a PRIOR engine IS re-held (via `adopt_orphans`), so a
        // cross-restart stop now really terminates it.
        // Story 4-2, Task 4 (fix pass, review of #80): capture the
        // log_capture HERE, before `running.remove` drops the handle below
        // — the default `self.transition(...)` lookup (via `self.instances.running`)
        // would find NOTHING by the time the terminal transition below
        // runs. By the time `backend.stop` (below) returns, the process is
        // provably dead (its raw capture files can never grow again), and
        // `send_engine_line`'s inline catch-up folds in every remaining
        // byte of agent output BEFORE the "-> stopped" line, so the engine
        // line still lands correctly ordered after it, regardless of
        // whether the process handle's `Drop` (which also signals the
        // background tailer thread to stop) has run yet.
        // Extract the handle out of `self.instances.running` and record
        // `stopping_in_flight` so `backend.stop` runs completely off-lock
        // without blocking concurrent fleet reads, starts, or other stops.
        let supervised = self.instances.running.remove(&name);
        let log_capture = supervised
            .as_ref()
            .and_then(|s| self.shared.backend.log_capture(&s.handle));
        #[cfg(test)]
        let injected_fault = supervised.as_ref().and_then(|s| {
            let pid = self.shared.backend.pid(&s.handle);
            Self::injected_zero_stop(&self.stop_fault_pids, pid)
        });
        #[cfg(test)]
        let test_delay = {
            let ms = self
                .stop_delay_ms
                .load(std::sync::atomic::Ordering::Relaxed);
            (ms > 0).then(|| Duration::from_millis(ms))
        };
        self.instances.stopping_in_flight.insert(
            name.clone(),
            StoppingInFlight {
                run_id: supervised.as_ref().map(|s| s.run_id.clone()),
                done: std::sync::Arc::new(tokio::sync::Notify::new()),
            },
        );
        Ok(StopPrep::RunOffLock(Box::new(StopWork {
            name,
            stopping,
            window,
            terminal_drain,
            supervised,
            log_capture,
            #[cfg(test)]
            injected_fault,
            #[cfg(test)]
            test_delay,
        })))
    }

    /// Phase 3 of an off-lock stop (re-acquires lock): reconcile the off-lock
    /// `backend.stop` outcome, run the AI-63 terminal rescue drain, settle the
    /// spawn record, and commit `stopping -> stopped`.
    pub(crate) fn finish_stop(
        &mut self,
        registry: &Registry,
        work: StopWork,
        raw_stop: Result<crate::ports::StopOutcome, BackendError>,
    ) -> Result<AgentInstance, EngineError> {
        let StopWork {
            name,
            stopping,
            window,
            terminal_drain,
            supervised,
            log_capture,
            ..
        } = work;
        let in_flight = self.instances.stopping_in_flight.remove(&name);
        if let Some(sup) = supervised {
            self.instances.running.insert(name.clone(), sup);
        }
        let result = self.finish_stop_inner(
            registry,
            name,
            stopping,
            window,
            terminal_drain,
            log_capture,
            raw_stop,
        );
        if let Some(entry) = in_flight {
            entry.done.notify_waiters();
        }
        result
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_stop_inner(
        &mut self,
        registry: &Registry,
        name: InstanceName,
        stopping: LifecycleState,
        window: Duration,
        terminal_drain: Option<(bool, u64)>,
        log_capture: Option<crate::ports::LogCapture>,
        raw_stop: Result<crate::ports::StopOutcome, BackendError>,
    ) -> Result<AgentInstance, EngineError> {
        let outcome = raw_stop.map_err(|source| match source {
            BackendError::StopUnconfirmed { timeout_secs } => {
                if let Some(sup) = self.instances.running.get_mut(&name) {
                    sup.stop_unconfirmed = true;
                }
                EngineError::StopUnconfirmed {
                    name: name.as_str().to_string(),
                    timeout_secs,
                }
            }
            other => EngineError::Backend {
                name: name.as_str().to_string(),
                source: other,
            },
        })?;
        // AI-63 follow-on (billing under-count at STOP, owner-approved): a FINAL
        // TERMINAL rescue drain AFTER `backend.stop` has CONFIRMED the process
        // dead and BEFORE `self.instances.running.remove` below drops the handle + cursor.
        //
        // The pre-kill drain (above, before `backend.stop`) runs while the agent is
        // still ALIVE, so a usage line the agent flushes in the window between that
        // drain and the kill would otherwise be stranded: the cursor never advances
        // past it and the handle is removed right after with no further drain (a
        // permanent UNDER-count). Reaching HERE means death is CONFIRMED — the
        // `BackendError::StopUnconfirmed` case `?`-returned ABOVE without removing
        // the handle (it is retained for later reconciliation), so this rescue drain
        // NEVER runs on a still-live process. With the process provably dead,
        // `agent.log` is STABLE (it can never grow again), so this Terminal drain
        // reads it to its now-final EOF, capturing exactly the tail the pre-kill
        // drain missed — with NO unbounded-growth / under-lock-stall concern (the
        // file is finite and final).
        //
        // No double-count: `drain_usage_for` is cursor-based — the pre-kill drain
        // advanced `usage_cursor` to what it consumed, so this pass ingests ONLY
        // bytes that arrived AFTER it (the two drains are disjoint by cursor; the DB
        // dedup is a backstop, not the primary guard). The `Supervised` entry MUST
        // still be in `self.instances.running` for its cursor/run_id/metering_source to be
        // read — hence strictly BEFORE `self.instances.running.remove`. This mirrors the crash
        // reaper's proven drain-AFTER-observed-exit (see `poll_once`). Best-effort,
        // like the pre-kill drain — a drain hiccup never blocks the stop. The acp
        // stderr sentinel channel (story 14-3, T3) rides the same rescue: its
        // stderr cursor advanced in the pre-kill drain, so this pass ingests
        // only the stderr bytes that arrived after it.
        self.drain_self_reported_for(registry, &name, DrainMode::Terminal);
        // Story 14-1: one FINAL acp notice drain after the process is
        // provably dead — the reader's EOF/stream-end notice is queued only
        // once the kill closes the pipe, so this is the last chance to
        // surface it before the connection drops with the handle below.
        self.drain_acp_notices_for(&name);
        // Story 17-4: in metadata mode the raw capture files leave the disk
        // WITH the Run — the final usage pass above has already parsed them
        // (metadata parses before unlink), so no agent content stays at rest.
        // Best-effort, surfaced failure.
        self.unlink_raw_logs_if_metadata(registry, &name);
        // Drop the handle (also closes the Job / releases the child on Windows) and
        // the Run's metering context — the Run ends at this terminal transition.
        self.clear_poll_error_streak(&name);
        // 18-3 review: a stop ends any requested-recycle chain — drop its
        // streak too (no leak; the next start paces from the base).
        self.instances.requested_restart_streaks.remove(&name);
        self.instances.requested_recycle_timestamps.remove(&name);
        self.instances.running.remove(&name);

        // Settle the write-ahead spawn record (AD-5): a cleanly-stopped instance
        // must NOT be later adopted or reconciled-to-failed as an orphan. Settled
        // BEFORE the terminal transition so the durable record leads the state.
        // Story 14-2: the settle RETAINS an established acp session id on a
        // pid-0 seed row (so the next start can offer it via `session/load`);
        // for every record without one this is byte-identical to the plain
        // clear.
        registry
            .settle_spawn_record(&name)
            .map_err(registry_to_engine)?;

        // stopping → stopped, recording whether escalation happened (AC3).
        // Story 18-4: a DRAIN's stop folds its durable outcome into the
        // terminal cause — `DrainStopped { completed, waited_ms }` when the
        // ladder finished gracefully; a FORCED escalation keeps `StopForced`
        // (forced honesty outranks the drain bookkeeping) with the outcome
        // folded into the detail string, so the composite's result is
        // durable either way. Non-drain callers pass `None` — the causes are
        // byte-identical to the pre-18-4 behavior.
        let cause = if outcome.forced {
            let mut detail = format!(
                "graceful window ({}s) elapsed; escalated to a forced kill of the process group/job",
                window.as_secs()
            );
            if let Some((completed, waited_ms)) = terminal_drain {
                detail.push_str(&format!(
                    "; the drain's bounded wait {} after {waited_ms}ms (recorded here \
                     because the stop escalated)",
                    if completed { "COMPLETED" } else { "timed out" },
                ));
            }
            if self.crash_cleanup {
                detail.push_str("; cleanup after the previous host crashed");
            }
            TransitionCause::stop_forced(detail)
        } else {
            match terminal_drain {
                Some((completed, waited_ms)) => {
                    TransitionCause::drain_stopped(completed, waited_ms)
                }
                None if self.crash_cleanup => TransitionCause::EngineCrash,
                None => TransitionCause::StopGraceful,
            }
        };
        self.transition_with_log_capture(
            registry,
            &name,
            stopping,
            LifecycleState::Stopped,
            cause,
            log_capture,
            RunFate::Terminal,
        )?;

        registry.lookup(&name).map_err(registry_to_engine)
    }

    /// Pause a running Agent Instance with honest, per-OS semantics (story 1-5,
    /// AC1/AC2/AC3/AC5 — the "surfaced not silent" HONESTY command).
    ///
    /// Order mirrors [`Supervisor::stop`] — including the persist-FIRST ordering
    /// (AI-9: the transition commits before the signal, so a persist failure can
    /// never leave the process suspended while the ledger says otherwise) —
    /// except the middle step DISPATCHES on the effective (current-OS) pause
    /// `SupportLevel` read from the persisted snapshot (AC5), rather than always
    /// calling the backend:
    /// 1. name → [`InstanceName`]; look up the instance,
    /// 2. transition gate `next_state(state, Pause)?` — an invalid transition
    ///    (e.g. pause on `stopped`/`paused`) rejects HERE with the uniform
    ///    [`LifecycleError::InvalidTransition`] (AC4), before any side effect or
    ///    level read,
    /// 3. read the effective pause level (AC5) and dispatch:
    ///    * **Guaranteed** → persist `running→paused` + a plain
    ///      [`TransitionCause::Command`] (`"pause"`) — no qualifier — THEN
    ///      `backend.pause(handle)` (real SIGSTOP suspension on Unix). AI-8: when
    ///      NO in-memory handle is held (nothing can be signalled), the recorded
    ///      cause is the honest [`TransitionCause::PauseBestEffort`] qualifier
    ///      naming the missing handle instead of a plain command that would read
    ///      as a real suspension,
    ///    * **BestEffort** → persist `running→paused` + a
    ///      [`TransitionCause::PauseBestEffort`] qualifier (the machine-readable
    ///      half of "surfaced not silent"); the process may keep running,
    ///    * **Unsupported** → FAIL FAST with
    ///      [`EngineError::CapabilityUnsupported`], NO transition, NO backend
    ///      call, NOTHING persisted (AC3).
    pub fn pause(&mut self, registry: &Registry, name: &str) -> Result<AgentInstance, EngineError> {
        self.suspend_or_resume(registry, name, LifecycleCommand::Pause, None)
    }

    /// Pause driven by a budget BREACH (story 3-2 AC6). Identical to
    /// [`Supervisor::pause`] — honoring the adapter pause Capability Declaration
    /// EXACTLY (guaranteed suspends; best-effort transitions with the honest
    /// posture; UNSUPPORTED fails fast, NO fake pause, NO silent escalation) —
    /// except the resulting `running → paused` transition carries the
    /// [`TransitionCause::BudgetExceeded`] cause instead of a plain `pause` command,
    /// so the lifecycle log itself explains WHY (the standalone breach event is the
    /// AD-14 subscription payload). Takes `&InstanceName` (the caller already has
    /// the validated name inside the ingestion path).
    pub(super) fn pause_with_cause(
        &mut self,
        registry: &Registry,
        name: &InstanceName,
        cause: TransitionCause,
    ) -> Result<AgentInstance, EngineError> {
        self.suspend_or_resume(
            registry,
            name.as_str(),
            LifecycleCommand::Pause,
            Some(cause),
        )
    }

    /// Resume a paused Agent Instance (story 1-5, AC1/AC2).
    ///
    /// The symmetric counterpart of [`Supervisor::pause`]: the transition gate is
    /// `next_state(state, Resume)?` (`paused → running`; anything else rejects
    /// with the uniform invalid-transition, AC4), and the dispatch is on the same
    /// effective pause level:
    /// * **Guaranteed** → `backend.resume(handle)` (SIGCONT), then `paused→running`
    ///   + a plain `resume` command cause,
    /// * **BestEffort** → `paused→running` + a [`TransitionCause::ResumeBestEffort`]
    ///   qualifier,
    /// * **Unsupported** → fail fast with the DEDICATED
    ///   [`EngineError::ResumeUnsupported`] (AI-7 — NOT the bare pause-unsupported
    ///   error): the instance is already `paused` (the gate above guarantees it),
    ///   so a diagnostic that merely says "pause is unsupported" would strand the
    ///   operator with no way forward. The dedicated variant names the state + the
    ///   adapter's pause declaration and gives the escape hatch — `stop` works
    ///   without pause support (it never consults the pause level), so
    ///   `stop` + `start` is a real recovery, and a `resume` on an OS where the
    ///   declaration supports pause works too. NO state change, NO signal, NO
    ///   fake success. Not normally reachable within one declaration (a `paused`
    ///   row implies pause was allowed at some point), but real via
    ///   declaration/OS drift between the pause and the resume.
    pub fn resume(
        &mut self,
        registry: &Registry,
        name: &str,
    ) -> Result<AgentInstance, EngineError> {
        self.suspend_or_resume(registry, name, LifecycleCommand::Resume, None)
    }

    /// Shared pause/resume driver (the three-level dispatch), keyed on `command`
    /// (`Pause` or `Resume`). Kept as one method so the pause and resume paths
    /// cannot drift: the transition gate, the level read, and the three-way
    /// dispatch are identical; only the target state and the cause differ.
    ///
    /// `cause_override` (story 3-2): when `Some`, it REPLACES the default cause on
    /// the resulting transition for the GUARANTEED + BEST-EFFORT paths — a
    /// budget-driven pause records [`TransitionCause::BudgetExceeded`] instead of a
    /// plain `pause` command / a best-effort qualifier, so the lifecycle log
    /// explains WHY. `None` preserves the story-1-5 causes exactly (an operator
    /// `kt agent pause` is unchanged). The UNSUPPORTED fail-fast is identical
    /// regardless (no transition, nothing persisted — the override is moot).
    fn suspend_or_resume(
        &mut self,
        registry: &Registry,
        name: &str,
        command: LifecycleCommand,
        cause_override: Option<TransitionCause>,
    ) -> Result<AgentInstance, EngineError> {
        debug_assert!(
            matches!(command, LifecycleCommand::Pause | LifecycleCommand::Resume),
            "suspend_or_resume only handles Pause/Resume"
        );
        let name = InstanceName::new(name).map_err(|reason| EngineError::InvalidName {
            name: name.to_string(),
            reason,
        })?;
        let instance = registry.lookup(&name).map_err(registry_to_engine)?;

        // (1) Transition gate (AC4): pause on stopped/paused, resume on running,
        // etc. reject HERE with the uniform InvalidTransition, before any level
        // read or side effect.
        let new_state = next_state(instance.state, command)?;

        // (1b) Story 18-4: the COOPERATIVE-FIRST dispatch. When the adapter
        // declares a lifecycle command for THIS direction, the COMMAND path
        // owns the transition — it outranks the signal dispatch below and is
        // OS-independent by construction (the manifest's own command does
        // the suspending). A budget override (`cause_override`) deliberately
        // BYPASSES the cooperative path: a breach-driven pause must keep the
        // REAL signal suspension (enforcement pauses to stop spend — a
        // command the agent merely interprets cannot guarantee a real
        // suspension, and the freeze semantics below depend on one), so the
        // pre-18-4 dispatch runs verbatim for it. A manifest without a
        // declared command falls through too — byte-identical to the
        // pre-18-4 behavior.
        //
        // Review round 1 (A1): the RESUME direction is PAUSE-KIND-GATED. The
        // cooperative arm here is verb-scoped, not pause-kind-blind — a
        // BREACH-paused (or operator signal-paused) instance whose manifest
        // declares the pair has a FROZEN process: running the declared
        // resume command instead of SIGCONT would commit `paused → running`
        // while the process stays suspended (a lying edge AND a frozen
        // agent). So the Resume direction takes the cooperative arm ONLY
        // when the pause WAS cooperative — the same `classify_pause_kind`
        // re-derivation from the durable record the stop ladder's
        // cooperative skip, the release pass, and the stop-only re-acquire
        // already consult (cross-lifetime: an adopted row classifies from
        // its committed pause edge, not from memory). The PAUSE direction is
        // unaffected — any running row may pause cooperatively.
        let cooperative_direction = match command {
            LifecycleCommand::Pause => true,
            LifecycleCommand::Resume => {
                classify_pause_kind(registry, &name) == PauseKind::Cooperative
            }
            _ => false,
        };
        if cause_override.is_none() && cooperative_direction {
            if let Some(handled) = self.run_cooperative_lifecycle_command(
                registry,
                &name,
                command,
                instance.state,
                new_state,
            )? {
                return Ok(handled);
            }
        }

        // (2) Read the effective (current-OS) pause level from the persisted
        // snapshot (AC5). Projected at read time onto OsId::current(); NOT
        // re-derived from the manifest, NOT frozen at register time.
        let level = registry
            .effective_support(&name, Capability::Pause)
            .map_err(registry_to_engine)?;
        let os = OsId::current();

        // (3) Dispatch on the level.
        match level {
            // FAIL FAST (AC3): no transition, no backend call, nothing persisted.
            // AI-7: a RESUME under an Unsupported PAUSE declaration gets its OWN
            // diagnostic (not the bare pause-unsupported error): the instance is
            // already `paused` (the transition gate above guarantees it), so
            // telling the operator "cannot pause" strands them. The error names
            // the state + the declaration and gives the path forward (stop works
            // without pause support). The PAUSE arm keeps the original
            // CapabilityUnsupported fail-fast verbatim (AC3).
            SupportLevel::Unsupported if command == LifecycleCommand::Resume => {
                Err(EngineError::ResumeUnsupported {
                    name: name.as_str().to_string(),
                    os: os.as_str().to_string(),
                    level: level.as_str().to_string(),
                })
            }
            SupportLevel::Unsupported => Err(EngineError::CapabilityUnsupported {
                name: name.as_str().to_string(),
                capability: Capability::Pause.as_str().to_string(),
                os: os.as_str().to_string(),
                level: level.as_str().to_string(),
            }),
            // GUARANTEED (AC1): a real suspension via the backend, then a plain
            // command-cause transition (no qualifier — it is a true suspension). A
            // story-3-2 budget pause overrides the cause with BudgetExceeded.
            //
            // AI-8 + AI-9 (order mirrors `stop_inner`): the HONEST cause is
            // decided BEFORE anything is signalled or persisted — a guaranteed
            // command with no in-memory handle signals nothing, so its cause is
            // the best-effort qualifier naming the missing handle, never a plain
            // command that would read as a real suspension — and the transition
            // (persist + log) lands FIRST, then the signal, so a failed persist
            // can never leave the process suspended while the ledger says
            // otherwise (the durable state leads, exactly like stop).
            SupportLevel::Guaranteed => {
                self.ensure_log_dir(registry, &name)?;
                let has_handle = self.instances.running.contains_key(&name);
                let cause = match (cause_override.clone(), has_handle) {
                    // The handle is held: a story-3-2 budget pause overrides the
                    // cause with BudgetExceeded; a plain command keeps its plain
                    // command cause (a true suspension).
                    (Some(cause), true) => cause,
                    (None, true) => TransitionCause::command(command.as_str()),
                    // AI-8 (loop 1): NOTHING is held to signal — record the
                    // honest best-effort posture with the reason (the missing
                    // handle), never a plain command that would read as a real
                    // suspension. A `Some(cause_override)` (e.g. BudgetExceeded)
                    // does NOT win here either: a budget pause that suspended
                    // nothing must not read as a performed suspension, so the
                    // override is WRAPPED as the qualifier's detail (the breach
                    // event itself already carries the budget record).
                    (override_cause, false) => {
                        let detail = match override_cause {
                            Some(cause) => format!(
                                "no live process handle is held in this engine session for \
                                 '{name}', so the guaranteed {} signalled nothing; the transition \
                                 is recorded best-effort — the requested override was:{}",
                                command.as_str(),
                                cause_suffix(&cause),
                            ),
                            None => format!(
                                "no live process handle is held in this engine session for \
                                 '{name}', so the guaranteed {} signalled nothing; the transition \
                                 is recorded best-effort",
                                command.as_str(),
                            ),
                        };
                        match command {
                            LifecycleCommand::Pause => TransitionCause::pause_best_effort(detail),
                            _ => TransitionCause::resume_best_effort(detail),
                        }
                    }
                };
                // AI-9: persist FIRST (the durable state leads; a transition
                // failure aborts BEFORE any signal, so the ledger can never claim
                // `paused` around a suspension that did not happen — nor the
                // reverse), THEN signal the held process.
                self.transition(registry, &name, instance.state, new_state, cause)?;
                // Review round 1 (P1): the paused→running edge just COMMITTED —
                // the open liveness window's pre-pause elapsed time is no longer
                // evidence (see `note_committed_resume_edge`); clear it
                // so the failure cannot land on stale pre-pause milliseconds.
                if matches!(command, LifecycleCommand::Resume) {
                    self.note_committed_resume_edge(&name);
                }
                // AI-9 (loop 1): the transition COMMITTED — if the signal now
                // fails, the ledger and the live process DIVERGE (the row says
                // paused/running while the process did not transition). The
                // divergence must never be silent (mirrors `stop_inner`'s
                // honesty): emit the breadcrumb naming instance + committed
                // state + signal error + the real recovery, then surface the
                // error as before.
                if let Err(err) = self.signal_backend(&name, command) {
                    // AI-9 (loop 2): the remediation must be budget-safe. When
                    // the failed pause was breach-driven, the per-Run breach
                    // latch is ALREADY spent — advising `resume` would leave an
                    // over-budget agent running for the rest of the Run with no
                    // re-enforcement — so that case recommends `stop` only.
                    let breach_driven =
                        matches!(cause_override, Some(TransitionCause::BudgetExceeded { .. }));
                    let remediation = match (command, breach_driven) {
                        // Row says `paused`, process still running: `resume`
                        // realigns the ledger (the SIGCONT is a harmless no-op
                        // on a running process); `stop` ends it — but for a
                        // breach-driven pause, `stop` is the ONLY safe advice.
                        (LifecycleCommand::Pause, true) => format!(
                            "hekma agent stop {name} (the pause was budget-driven and the \
                             per-Run breach latch is spent — resuming would leave the \
                             over-budget run unenforced)"
                        ),
                        (LifecycleCommand::Pause, false) => {
                            format!(
                                "hekma agent resume {name} to realign the ledger, or \
                                 hekma agent stop {name} to end the instance"
                            )
                        }
                        // Row says `running`, process still suspended: only
                        // `stop` applies (a resume is now the invalid
                        // transition; stop's escalation reaches a stopped
                        // process where SIGTERM cannot).
                        (LifecycleCommand::Resume, _) => {
                            format!(
                                "hekma agent stop {name} (its escalation reaches a suspended process)"
                            )
                        }
                        (_, _) => format!("hekma agent stop {name}"),
                    };
                    let signal_failure = format!(
                        "{}: the committed {} transition says '{}', but the signal failed: {} — \
                         the ledger and the live process may diverge; recovery: {remediation}",
                        name.as_str(),
                        command.as_str(),
                        new_state.as_str(),
                        err,
                    );
                    self.emit_diagnostic(&signal_failure);
                    return Err(err);
                }
                registry.lookup(&name).map_err(registry_to_engine)
            }
            // BEST-EFFORT (AC2): transition + a VISIBLE qualifier cause, never a
            // silent success. No backend suspension is guaranteed here (on Unix a
            // best-effort declaration is unusual, but we still do NOT SIGSTOP — the
            // declared level is the contract; the qualifier is the honesty). A
            // story-3-2 budget pause overrides the cause with BudgetExceeded (the
            // best-effort posture is captured in the standalone breach event + a
            // diagnostic, so the lifecycle cause stays the honest WHY).
            SupportLevel::BestEffort => {
                self.ensure_log_dir(registry, &name)?;
                let cause = cause_override.clone().unwrap_or_else(|| {
                    let detail = format!(
                        "{} is best-effort for '{}' on {} (adapter-cooperative); the process may keep running",
                        Capability::Pause.as_str(),
                        name.as_str(),
                        os.as_str(),
                    );
                    match command {
                        LifecycleCommand::Pause => TransitionCause::pause_best_effort(detail),
                        _ => TransitionCause::resume_best_effort(detail),
                    }
                });
                self.transition(registry, &name, instance.state, new_state, cause)?;
                // Review round 1 (P1): same committed paused→running edge as the
                // Guaranteed arm — the stale pre-pause window is cleared here too
                // (the best-effort qualifier is the honesty about the SIGNAL, not
                // a license to keep stale evidence on the clock).
                if matches!(command, LifecycleCommand::Resume) {
                    self.note_committed_resume_edge(&name);
                }
                registry.lookup(&name).map_err(registry_to_engine)
            }
        }
    }

    /// The cooperative command path (story 18-4): resolve the adapter's
    /// declared lifecycle pair (ONE manifest read — the 18-3 D1 defer
    /// stands) and, when THIS direction's command is declared, run it and
    /// commit the transition with the cooperative cause. Returns
    /// `Ok(Some(instance))` when the cooperative path handled the verb;
    /// `Ok(None)` when the manifest declares no command for this direction —
    /// the caller falls through to the pre-18-4 signal dispatch,
    /// byte-identical.
    ///
    /// Ordering (every fallible step precedes any state change): the plan
    /// resolution and the command run are PRE-transition; a command that
    /// exits nonzero, cannot spawn, or outlives the standalone
    /// pause-command cap REJECTS the verb with the durable state untouched
    /// ([`EngineError::PauseCommandFailed`] — never a fake pause the stop
    /// ladder would inherit). The transition persists FIRST (AI-9) with the
    /// [`TransitionCause::PauseCooperative`]/[`TransitionCause::
    /// ResumeCooperative`] cause recording the rendered command; the
    /// in-memory flag flips only AFTER the commit (pause sets
    /// `cooperatively_paused`, resume goes through
    /// `note_committed_resume_edge` — the shared paused → running edge
    /// bookkeeping). A commit failure AFTER the command ran is a surfaced
    /// divergence (AI-18): one diagnostic + the error, never a silent
    /// skip.
    fn run_cooperative_lifecycle_command(
        &mut self,
        registry: &Registry,
        name: &InstanceName,
        command: LifecycleCommand,
        prior_state: LifecycleState,
        new_state: LifecycleState,
    ) -> Result<Option<AgentInstance>, EngineError> {
        debug_assert!(
            matches!(command, LifecycleCommand::Pause | LifecycleCommand::Resume),
            "the cooperative path only handles Pause/Resume"
        );
        let (kind, manifest_path, _) = registry
            .adapter_launch_facts(name)
            .map_err(registry_to_engine)?;
        let plan = crate::adapter::resolve_drain_plan(&kind, manifest_path.as_deref())
            .map_err(|e| launch_to_engine(name, e))?;
        let launch = match command {
            LifecycleCommand::Pause => plan.pause_command,
            LifecycleCommand::Resume => plan.resume_command,
            _ => None,
        };
        // No declared command for this direction: the signal path owns it.
        let Some(launch) = launch else {
            return Ok(None);
        };
        let rendered = render_command(&launch);
        let direction = command.as_str().to_string();

        // Ruling of 2026-12-07: the resume command may need a model call, so
        // the proxy stops parking before it runs. The agent is not recorded
        // running until it succeeds; on failure the parking is back as this
        // returns.
        let _unparked = (command == LifecycleCommand::Resume).then(|| {
            registry.run_publisher().unpark(
                name.as_str(),
                crate::domain::runs::snapshot::UnparkFor::Resume,
            )
        });
        // A budget `pause` that never paused the agent is not the resume's
        // to override: say so, or the command's model call just times out.
        if command == LifecycleCommand::Resume
            && registry
                .run_publisher()
                .current()
                .owner_of(name.as_str())
                .is_some_and(|owner| owner.disposition.breach_pause_unpaused != 0)
        {
            let reach = self.agent_proxy_reach(registry, name);
            if let Some(calls) = reach.calls() {
                let parks = if reach == crate::ports::ProxyReach::Reaches {
                    "its model calls, the resume command's included,".to_string()
                } else {
                    format!("{calls} the resume command's too,")
                };
                self.emit_diagnostic(&format!(
                    "{name}: a budget `pause` that could not pause this agent still parks \
                     {parks} until the ceiling is raised or cleared (`hekma budget set {name}`)",
                    name = name.as_str(),
                ));
            }
        }

        // Run the command bounded by the STANDALONE cap (inside a drain the
        // command shares the drain's bound instead — see `drain`). A failed
        // or overran command rejects the verb: the lifecycle change NEVER
        // lands around a command that did not perform it.
        let outcome = run_bounded_command(
            &registry.agent_home(name),
            &launch,
            self.shared.pause_command_cap,
            BOUNDED_COMMAND_POLL,
        );
        match outcome {
            BoundedCommandOutcome::Exited0 => {}
            BoundedCommandOutcome::Failed { detail } => {
                return Err(EngineError::PauseCommandFailed {
                    name: name.as_str().to_string(),
                    direction,
                    command: rendered,
                    detail,
                });
            }
            BoundedCommandOutcome::Overran { unreaped_note } => {
                // A5 (review round 1): the kill's reap is bounded — surface
                // the unkillable-corpse note if the reap never confirmed,
                // then reject the verb as before.
                if let Some(note) = unreaped_note {
                    self.emit_diagnostic(&note);
                }
                return Err(EngineError::PauseCommandFailed {
                    name: name.as_str().to_string(),
                    direction,
                    command: rendered,
                    detail: format!(
                        "the command outlived its {}s standalone bound and was killed; \
                         the lifecycle change was not applied",
                        self.shared.pause_command_cap.as_secs(),
                    ),
                });
            }
        }

        // The command RAN — persist the transition (AI-9: the durable state
        // leads), then the post-commit bookkeeping.
        self.ensure_log_dir(registry, name)?;
        let cause = match command {
            LifecycleCommand::Pause => TransitionCause::pause_cooperative(rendered.clone()),
            _ => TransitionCause::resume_cooperative(rendered.clone()),
        };
        if let Err(err) = self.transition(registry, name, prior_state, new_state, cause) {
            // Post-commit divergence honesty (AI-18): the command already
            // ran; the ledger refused. Name both sides + the recovery — a
            // failed PAUSE commit realigns via `stop` (a `resume` is the
            // invalid transition from `running`), a failed RESUME commit
            // realigns by re-running `resume` (the gate accepts
            // paused → running, and a well-formed command re-runs
            // harmlessly).
            let remediation = match command {
                LifecycleCommand::Pause => format!("hekma agent stop {}", name.as_str()),
                _ => format!("hekma agent resume {}", name.as_str()),
            };
            self.emit_diagnostic(&format!(
                "{}: the {} command already ran, but recording the {}→{} transition failed \
                 ({err}) — the ledger and the agent may diverge; recovery: {remediation}",
                name.as_str(),
                command.as_str(),
                prior_state.as_str(),
                new_state.as_str(),
            ));
            return Err(err);
        }
        match command {
            LifecycleCommand::Pause => {
                if let Some(supervised) = self.instances.running.get_mut(name) {
                    supervised.cooperatively_paused = true;
                }
            }
            _ => self.note_committed_resume_edge(name),
        }
        registry.lookup(name).map_err(registry_to_engine).map(Some)
    }

    /// Bookkeeping for a COMMITTED `paused → running` edge, shared by every
    /// arm that produces one (guaranteed resume, best-effort resume, the
    /// detached-release resume). Two elapsed measures the pause invalidated:
    ///
    /// * Review round 1 (P1): CLEARS the instance's open liveness failure
    ///   window. The elapsed time the window measured BEFORE the pause is
    ///   not evidence about a different process instance — the pre-pause
    ///   milliseconds say nothing about how long the (possibly re-delivered)
    ///   process has been failing SINCE the resume, and a stop→start would
    ///   grant a whole fresh window; leaving the stale window armed let a
    ///   resumed instance fail the instant it resumed (the insta-fail
    ///   defect the review demonstrated).
    /// * Story 18-3: RESTAMPS the stability anchor (`running_since`) — the
    ///   pause-interval never counts toward run stability (the process
    ///   served nothing while paused), so the resumed run re-proves the
    ///   whole window from the resume instant. A crash out of `paused`
    ///   passes `None` anyway (the state gate), but the restamp is what
    ///   makes the POST-resume measurement honest.
    /// * Story 18-4: CLEARS the cooperative-pause flag. Every committed
    ///   paused → running edge means the pause (whatever kind) is over; a
    ///   stale flag would make a LATER stop skip the OS resume for an
    ///   instance whose suspension is now a real OS one (or would let the
    ///   release pass misreport). Clearing here — the ONE choke point every
    ///   committed paused → running edge flows through (operator resume,
    ///   the detached-release resume) — keeps the flag exactly as long as
    ///   its pause. (A drain's stop never RESUMES, so it never flows
    ///   through here: its flag is consumed by the stop ladder's
    ///   cooperative skip and dies with the handle at the terminal
    ///   transition.)
    ///
    /// Best-effort: no handle held → nothing to do (an adopted/no-handle
    /// resume has no in-memory state at all).
    fn note_committed_resume_edge(&mut self, name: &InstanceName) {
        if let Some(supervised) = self.instances.running.get_mut(name) {
            supervised.liveness_failing_since = None;
            supervised.running_since = std::time::Instant::now();
            supervised.cooperatively_paused = false;
        }
    }

    /// Signal the running process for a GUARANTEED pause/resume, via the in-memory
    /// handle map (same `self.instances.running.get_mut(&name)` pattern as `stop`).
    ///
    /// Cross-lifetime honesty (AD-5, story 1-6: adoption re-holds handles): with
    /// orphan adoption, a still-live process started by a PRIOR engine is
    /// re-acquired at [`Engine::open`] (via [`Supervisor::adopt_orphans`]), so its
    /// handle IS in the map and this path really signals it. The no-handle branch
    /// now only occurs when the row says `running`/`paused` but adoption found NO
    /// live process — a state adoption would already have reconciled to `failed`;
    /// so a lingering no-handle case is a best-effort no-op (nothing to signal).
    /// AI-8: the CALLER records that honesty in the transition cause (the
    /// best-effort qualifier naming the missing handle — decided in
    /// [`Supervisor::suspend_or_resume`] BEFORE the persist, via the
    /// `contains_key` probe) — this method still returns `Ok` (the desired end
    /// state trivially holds; nothing to signal), never a fake plain-command
    /// success in the ledger. A real held (spawned or adopted) process IS
    /// signalled.
    fn signal_backend(
        &mut self,
        name: &InstanceName,
        command: LifecycleCommand,
    ) -> Result<(), EngineError> {
        let Some(supervised) = self.instances.running.get_mut(name) else {
            return Ok(());
        };
        // AI-9 (loop 2) wiring seam (cfg(test)): the armed instance's signal
        // fails with an injected error even though its transition has already
        // committed — the fault-injection front for the backend's pause/resume
        // (see the `signal_fault_names` field docs). Consulted AFTER the
        // no-handle probe so an armed name with nothing held keeps the honest
        // "no handle = harmless no-op" semantics above.
        #[cfg(test)]
        if self.signal_fault_names.contains(name) {
            return Err(EngineError::Backend {
                name: name.as_str().to_string(),
                source: BackendError::Control {
                    op: match command {
                        LifecycleCommand::Pause => "pause",
                        _ => "resume",
                    },
                    detail: "injected cfg(test) signal fault (AI-9 post-commit seam)".to_string(),
                },
            });
        }
        let result = match command {
            LifecycleCommand::Pause => self.shared.backend.pause(&mut supervised.handle),
            _ => self.shared.backend.resume(&mut supervised.handle),
        };
        result.map_err(|source| EngineError::Backend {
            name: name.as_str().to_string(),
            source,
        })
    }

    /// Story 15-2 (Fibery 178): release DETACHED paused handles at engine
    /// close — the never-stranded-frozen guarantee.
    ///
    /// A detached child paused by an operator is frozen for exactly as long
    /// as SOME engine holds its handle. When the holding command's engine
    /// exits, the handle drops DISARMED (story 12-1) — nothing kills the
    /// child, but equally nothing ever SIGCONTs it: it stayed SIGSTOPped and
    /// unsupervised between commands, forever, unless the operator happened
    /// to run `resume`. This pass closes that: for every held handle whose
    /// spawn record is DETACHED and whose row reads `paused` for an
    /// OPERATOR pause, RESUME the child BEFORE the handle is released (the
    /// caller runs this at engine close, while `self.instances.running` still holds
    /// the handles) and record the honest `paused → running` edge with the
    /// [`TransitionCause::DetachedResumed`] cause — never a plain `resume`
    /// command, which would claim an operator action that never happened.
    ///
    /// REVIEW ROUND 1 — the OPERATOR/BREACH distinction (the round's
    /// headline): a BUDGET-BREACH pause is NOT resumed. The breach pause's
    /// transition carries the [`TransitionCause::BudgetExceeded`] cause (the
    /// classifier below reads it from the transition record), and resuming
    /// such a child here would run the agent in the ratified
    /// ENFORCEMENT-FREE between-commands window (story 12-1: no budget
    /// enforcement exists between commands) while the seeded latch
    /// suppresses re-enforcement at the next adoption — un-doing AI-44's
    /// spend-stop exactly where nobody is watching. Leaving it SIGSTOPped is
    /// the only reading consistent with both ratified principles; the freeze
    /// is SURFACED with a note naming why, and the next command's adoption
    /// names the stranded-paused state again (the stranded-paused note).
    ///
    /// Semantics contract (deliberate, documented in `docs/commands.md`): an
    /// operator `pause` of a detached instance holds only while an engine
    /// session holds the instance; at that session's exit the child is
    /// resumed and the row moves to `running`, both surfaced through the
    /// note. A breach pause instead holds INTO the between-commands window
    /// until a later command explicitly resumes or stops the instance. The
    /// Service Host's normal stop drains (stops) every paused instance before
    /// its engine drops, and its Handoff or upgrade release hands a Shim-held
    /// one over still paused, so for the host this pass only meets a
    /// straggler the drain could not stop; it is the whole story only for a
    /// program that drops an embedded engine without a shutdown. A
    /// NON-detached paused handle is untouched here — its drop already kills
    /// the group (the story 1-6 no-survivor guarantee), so there is nothing
    /// to strand. Best-effort per instance: a resume-signal failure is
    /// SURFACED (the note names it) and the child is still released — the
    /// pass never blocks engine teardown on one instance.
    pub(crate) fn release_detached_paused(&mut self, registry: &Registry) {
        // Pass 1 (immutable): collect the candidates. The spawn record is the
        // durable detach truth (the same source adoption and the Fleet
        // indicator read); the row's `paused` state is the pause truth. Both
        // reads degrade to "not a candidate" (an unreadable record/state never
        // blocks teardown — the handle then simply drops as before).
        let candidates: Vec<InstanceName> = self
            .instances
            .running
            .keys()
            .filter(|name| {
                let detached = registry
                    .spawn_record(name)
                    .ok()
                    .flatten()
                    .is_some_and(|record| record.detach);
                let paused = registry
                    .lookup(name)
                    .map(|inst| inst.state)
                    .is_ok_and(|state| state == LifecycleState::Paused);
                detached && paused
            })
            .cloned()
            .collect();
        // Pass 2: classify, probe, then resume-or-freeze-or-reconcile, one
        // instance at a time.
        for name in candidates {
            let Some(supervised) = self.instances.running.get_mut(&name) else {
                continue;
            };
            // REVIEW ROUND 1, the ALREADY-DEAD probe: the row may read
            // `paused` for a child that has SINCE EXITED (a suspended
            // process can die by signal; an adopted row can outlive its
            // process). Probing BEFORE the resume means the pass never
            // records a fake `paused → running` for a corpse — the exited
            // child is RECONCILED on the crashed path instead. A poll ERROR
            // degrades to the resume attempt below (a single un-pollable
            // read is not crash evidence — that is poll_once's corroboration
            // discipline, AI-12 — and teardown must not invent a crash).
            if let Ok(ProcessStatus::Exited { code }) =
                self.shared.backend.poll(&mut supervised.handle)
            {
                // AI-13: read the adopted flag BEFORE the reconcile — a
                // code-less `None` has the same TWO shapes the reaper draws
                // (an adopted handle's code is unrecoverable by structure;
                // this engine's own child's code-less exit is a signal), and
                // the cause must name the honest one (issue #387).
                let adopted = supervised.adopted;
                self.reconcile_released_exit(registry, &name, code, adopted);
                continue;
            }
            if classify_pause_kind(registry, &name) == PauseKind::Breach {
                // The enforcement freeze holds into the enforcement-free
                // window (see the method docs): NO SIGCONT, NO transition —
                // the row honestly keeps reading `paused` — and the note
                // names why (AI-18: the pass did SOMETHING surprising, so it
                // says so). The handle still drops disarmed below exactly as
                // before; the NEXT command's adoption surfaces the
                // stranded-paused note again.
                self.emit_diagnostic(&format!(
                    "{}: the paused detached child was NOT resumed at engine release — it was \
                     paused by a BUDGET BREACH, and resuming it here would run it unsupervised \
                     in the enforcement-free between-commands window; it stays suspended until \
                     a later command resumes or stops it",
                    name.as_str(),
                ));
                continue;
            }
            if classify_pause_kind(registry, &name) == PauseKind::Cooperative {
                // Story 18-4 (a logged spec deviation — the release pass's
                // Cooperative arm): a cooperative pause has NO OS suspension
                // to undo, so there is no signal to send; and running the
                // adapter's RESUME command here would commit a `paused →
                // running` resumption during TEARDOWN that the operator never
                // asked for (the signal path's release auto-resume is
                // exactly what the cooperative model replaces). NO signal,
                // NO transition — the row honestly keeps reading `paused` —
                // and the note names why + the recovery. The handle still
                // drops disarmed below exactly as before.
                self.emit_diagnostic(&format!(
                    "{}: the paused detached child was paused COOPERATIVELY (its declared \
                     pause command) — no OS resume exists to send at engine release, so no \
                     resume was attempted and the row stays 'paused'; a later command's \
                     `hekma agent resume {}` runs the declared resume command",
                    name.as_str(),
                    name.as_str(),
                ));
                continue;
            }
            // Coverage-second-pass wiring seam (cfg(test)): an armed name's
            // RELEASE resume FAILS here too (the signal_fault_names seam
            // fronts every backend pause/resume for the instance, the release
            // pass included), driving the surfaced could-not-resume arm below.
            #[cfg(test)]
            let resume = if self.signal_fault_names.contains(&name) {
                Err(EngineError::Backend {
                    name: name.as_str().to_string(),
                    source: BackendError::Control {
                        op: "resume",
                        detail: "injected cfg(test) signal fault (AI-9 post-commit seam)"
                            .to_string(),
                    },
                })
            } else {
                self.shared
                    .backend
                    .resume(&mut supervised.handle)
                    .map_err(|source| EngineError::Backend {
                        name: name.as_str().to_string(),
                        source,
                    })
            };
            #[cfg(not(test))]
            let resume = self
                .shared
                .backend
                .resume(&mut supervised.handle)
                .map_err(|source| EngineError::Backend {
                    name: name.as_str().to_string(),
                    source,
                });
            match resume {
                Ok(()) => {
                    let detail = "resumed at engine release: a detached child is never \
                                  left SIGSTOPped and unsupervised between commands";
                    let cause = TransitionCause::detached_resumed(detail);
                    // REVIEW ROUND 1: exactly ONE note per outcome, keyed on
                    // the transition write — a success note and a failure
                    // note can no longer both fire (or the unconditional
                    // "row is now running" contradict the failed write).
                    match self.transition(
                        registry,
                        &name,
                        LifecycleState::Paused,
                        LifecycleState::Running,
                        cause,
                    ) {
                        Ok(_) => {
                            // Review round 1 (P1): the committed paused→running
                            // edge clears the stale pre-pause liveness window,
                            // same as an operator `resume` (the instance is now
                            // running with a fresh clock). Story 18-3: the same
                            // edge restamps the stability anchor.
                            self.note_committed_resume_edge(&name);
                            self.emit_diagnostic(&format!(
                                "{}: paused detached child resumed at engine release (SIGCONT before \
                                 the handle was released) — a detached instance is only paused while \
                                 an engine session holds it; the row is now 'running'",
                                name.as_str(),
                            ));
                        }
                        Err(err) => {
                            // The child IS resumed but the row still says
                            // paused — surfaced, never silent (AI-18);
                            // teardown continues.
                            self.emit_diagnostic(&format!(
                                "{}: the detached paused child was resumed at engine release, \
                                 but recording the paused→running transition failed ({err}) — \
                                 the row may read 'paused' until the next command adopts it",
                                name.as_str(),
                            ));
                        }
                    }
                }
                Err(err) => {
                    // The matrix's error arm: the note names the failure; the
                    // child is still released (the map drops the disarmed
                    // handle below exactly as before — no kill, no hold).
                    self.emit_diagnostic(&format!(
                        "{}: the paused detached child could NOT be resumed at engine \
                         release ({err}) — it stays suspended after this command exits; \
                         `hekma agent resume {}` from a later command is the recovery",
                        name.as_str(),
                        name.as_str(),
                    ));
                }
            }
        }
    }

    /// Reconcile a paused DETACHED child that has ALREADY EXITED by the time
    /// the release pass probes it (review round 1): record the honest
    /// `paused → failed` crash edge — never a fake `paused → running` resume
    /// — and settle the stale record so the next open does not
    /// adopt-attempt a dead pid (mirroring [`Supervisor::reconcile_orphan_failed`]'s
    /// settle). No restart plan: the engine is tearing down; the Restart
    /// Policy is the NEXT open's decision (its adoption already reconciles a
    /// dead pid identically).
    ///
    /// AI-13 (issue #387): a code-less exit splits the same way the reaper's
    /// crash path splits it, on the caller-read `Supervised.adopted` flag —
    /// an ADOPTED handle's code is unrecoverable by structure (this engine is
    /// not the parent), so the cause says the code is unavailable and why;
    /// this engine's OWN child's code-less exit is a signal termination
    /// (on Unix `ExitStatus::code() == None` ⟺ `WIFSIGNALED`) and says so.
    /// The wording rides the shared cause fragments so the two surfaces
    /// cannot drift. On WINDOWS the adopted poll reads the real code via
    /// `GetExitCodeProcess`, so a code-less exit there is
    /// genuinely-unreadable, not signal-shaped.
    fn reconcile_released_exit(
        &self,
        registry: &Registry,
        name: &InstanceName,
        code: Option<i32>,
        adopted: bool,
    ) {
        let detail = match code {
            Some(code) => {
                format!(
                    "paused detached child exited before engine release (exited with code {code})"
                )
            }
            None if adopted => format!(
                "paused detached child exited before engine release ({CODE_LESS_ADOPTED_FRAGMENT})"
            ),
            None => format!(
                "paused detached child exited before engine release ({CODE_LESS_SIGNAL_FRAGMENT})"
            ),
        };
        if self
            .transition(
                registry,
                name,
                LifecycleState::Paused,
                LifecycleState::Failed,
                TransitionCause::crashed(detail.clone()),
            )
            .is_err()
        {
            // Persisting the crash transition failed; leave the record for
            // the next open's reconcile (best-effort — teardown continues).
        }
        let _ = registry.settle_spawn_record(name);
        self.emit_diagnostic(&format!(
            "{}: the paused detached child had already exited when this engine released it — \
             reconciled to 'failed' ({detail}); no resume was attempted for a dead process",
            name.as_str(),
        ));
    }
}

/// Why a `paused` row is paused (story 15-2 review round 1) — the release
/// pass's OPERATOR/BREACH classifier, shared with adoption's
/// stranded-paused note.
///
/// Reads the instance's transition record (`instance.log`) BACKWARDS for the
/// most recent `→ paused` edge: a [`TransitionCause::BudgetExceeded`] edge is
/// a [`PauseKind::Breach`] pause (the enforcement freeze must hold into the
/// enforcement-free between-commands window); a
/// [`TransitionCause::PauseCooperative`] edge is a [`PauseKind::Cooperative`]
/// pause (story 18-4 — no OS suspension exists to undo); any other cause — an
/// operator `Command`("pause") or a best-effort qualifier — is
/// [`PauseKind::Operator`]. The MOST RECENT edge wins, so an operator pause
/// AFTER a breach pause is an operator pause (and vice versa).
///
/// Degradation is deliberate: a missing/unreadable log or no `→ paused` edge
/// classifies as OPERATOR — the freeze applies only on POSITIVE budget
/// evidence, so an unreadable record can never strand a child frozen forever
/// (the pass's original guarantee keeps holding exactly when its evidence is
/// weakest).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PauseKind {
    /// An operator `pause` (or an unreadable/absent record — the fail-safe
    /// default): the release pass resumes the child.
    Operator,
    /// A budget-breach pause (the last `→ paused` edge carries
    /// [`TransitionCause::BudgetExceeded`]): the release pass leaves the
    /// child SIGSTOPped with a surfaced note.
    Breach,
    /// A COOPERATIVE pause (story 18-4 — the last `→ paused` edge carries
    /// [`TransitionCause::PauseCooperative`]): the suspension was delivered
    /// by the adapter's own declared command, so there is NO OS resume to
    /// send — the release pass leaves the child untouched (no signal, NO
    /// transition: a `paused → running` edge would claim a resumption the
    /// adapter's resume command never performed) with a surfaced note.
    Cooperative,
}

/// Classify why `name`'s row reads `paused` (see [`PauseKind`]).
pub(super) fn classify_pause_kind(registry: &Registry, name: &InstanceName) -> PauseKind {
    let events = registry.transition_events(name).unwrap_or_default();
    let last_pause = events
        .iter()
        .rev()
        .find(|event| event.new_state == LifecycleState::Paused);
    match last_pause {
        Some(event) => match &event.cause {
            TransitionCause::BudgetExceeded { .. } => PauseKind::Breach,
            TransitionCause::PauseCooperative { .. } => PauseKind::Cooperative,
            _ => PauseKind::Operator,
        },
        None => PauseKind::Operator,
    }
}
