//! spawn family — split out of the supervisor monolith by story 13-3
//! (epic-13; boundary ratified 2026-09-19, study: Option B). Pure move:
//! additional `impl Supervisor` block, no signature or behavior change.

use super::*;
use crate::domain::runs::ops::RunFate;

/// The custody resolution of one start (story 22-2, the (2b-custody)
/// block): the honest OFF reason, or the ON pinning — the held key's name
/// and reference, the origin frozen on the Run for its life, and the
/// home-isolation opt-in.
#[derive(Clone, Debug)]
pub(super) enum CustodyStart {
    /// Custody is off: `no-held-key` or `opted-out` (an opted-out
    /// instance's key is still HELD — recorded as a reference, never
    /// delivered under custody).
    Off {
        reason: &'static str,
        key_ref: Option<String>,
    },
    /// Custody is on: the real key never reaches the adapter mapping; the
    /// per-launch secrets map carries the Run Key at `provider.api_key`.
    On {
        key_ref: String,
        origin: String,
        isolate_home: bool,
        insecure_http: bool,
    },
}

impl Supervisor {
    /// Start a registered / previously stopped / FAILED Agent Instance
    /// (AC1/AC2; AC3 restart-from-failed via the 1-6 transition row).
    ///
    /// Thin wrapper over [`Supervisor::start_inner`] with no restart context (a
    /// fresh operator `start`): the `starting → running` transition records a
    /// plain [`TransitionCause::AdapterReady`], and the write-ahead spawn record's
    /// restart count is RESET to 0 (a clean run resets the count, AC4).
    pub fn start(&mut self, registry: &Registry, name: &str) -> Result<AgentInstance, EngineError> {
        self.start_inner(registry, name, None, false)
    }

    /// Start a registered Agent Instance DETACHED (story 12-1): the spawned
    /// child's handle is DISARMED at spawn so the child survives THIS engine
    /// session's exit, and the next engine open re-adopts it through the
    /// EXISTING write-ahead fingerprint path (AD-5 — nothing about the record,
    /// the fingerprint, or the adoption machinery changes).
    ///
    /// Ratified v1 REFUSALS + HONEST WINDOW (AI-20 option b; the epic's
    /// enforcement-window honesty is a hard AC, not a nicety):
    /// * An `engine-observed` instance is refused BEFORE any side effect (no
    ///   transition, no listener, no spawn): the loopback forward listener
    ///   would die with this engine (for the CLI, the host), stranding the
    ///   agent's model traffic on a dead port — the same loud strand adoption
    ///   already surfaces. The error
    ///   names why + the remediation (start without `--detach`).
    /// * A detached self-reported instance is supervised while an engine
    ///   holds it (for the CLI, the local Service Host, after the command that
    ///   started it exits). Whenever no engine holds it (after a crash or
    ///   kill, a release to its Shim, or an embedded engine dropped without a
    ///   shutdown), until the next one adopts it, there is NO crash detection,
    ///   NO budget enforcement, and NO event delivery. The caller (the CLI) must state
    ///   that window on `--help` and in its stderr notice.
    /// * The child is spawned with stdin NULL regardless of the declared
    ///   interaction level (a pipe's write end would die with this engine — an
    ///   EPIPE strand); after re-adoption `send` fails with the ordinary
    ///   adopted-instance interaction error.
    pub fn start_detached(
        &mut self,
        registry: &Registry,
        name: &str,
    ) -> Result<AgentInstance, EngineError> {
        self.start_inner(registry, name, None, true)
    }

    /// The shared start path (AC1/AC2 + the 1-6 write-ahead record commit).
    ///
    /// `restart`:
    /// * `None` — a fresh `start` (operator or first launch). The
    ///   `starting → running` cause is [`TransitionCause::AdapterReady`]; the
    ///   spawn record's restart count is RESET to 0.
    /// * `Some((attempt, waited))` — a Restart Policy restart (from
    ///   [`Supervisor::restart`]). The `starting → running` cause is
    ///   [`TransitionCause::Restarted`] recording the consecutive `attempt` +
    ///   the backoff `waited`; the record keeps that count.
    ///
    /// Order (so a rejection leaves NO spurious state change):
    /// 1. look up + validate `Start` against the transition table (AC4),
    /// 2. resolve the launch spec (a bad/native-only adapter rejects here),
    /// 3. persist `registered/stopped/failed → starting` + emit,
    /// 4. spawn; a spawn failure → `starting → failed` (diagnostic preserved),
    /// 5. readiness watch: an immediate death → `failed` (AC2),
    /// 6. **commit the write-ahead spawn record** (AD-5: `{pid, fingerprint}` +
    ///    policy + count) BEFORE the instance is treated as supervised — "no
    ///    spawn without its record committed first",
    /// 7. persist `starting → running` + emit, store the handle, return.
    pub(super) fn start_inner(
        &mut self,
        registry: &Registry,
        name: &str,
        restart: Option<(u32, Duration)>,
        detach: bool,
    ) -> Result<AgentInstance, EngineError> {
        let name = InstanceName::new(name).map_err(|reason| EngineError::InvalidName {
            name: name.to_string(),
            reason,
        })?;
        let instance = registry.lookup(&name).map_err(registry_to_engine)?;

        // (1) Transition gate (AC4). Rejects (e.g. start on running) before any
        // side effect and BEFORE we touch the backend.
        let starting = next_state(instance.state, LifecycleCommand::Start)?;

        // (2) Resolve the launch spec (may reject: native-only / bad manifest),
        // still before any persisted state change.
        let (kind, manifest_path, persisted_launch) = registry
            .adapter_launch_facts(&name)
            .map_err(registry_to_engine)?;
        // Story 14-1 (spine AD-19): the acp kind's start behavior keys off the
        // kind ONCE — its launch resolves from the instance's unified config
        // keys (`acp.command`/`acp.args`, the resolver refuses honestly naming
        // both keys when the command is unset), its spawn pipes BOTH stdio
        // directions (the transport IS the pipe pair), and its stdout is the
        // protocol stream the connection's reader consumes.
        let is_acp = crate::acp::is_acp_kind(&kind);
        // Story 14-2 (D4, spine AD-19): the session id PERSISTED by a previous
        // Run — the resume offer for this start's handshake. Read BEFORE any
        // side effect (a pure record read; the write-ahead commit at (6)
        // clears it, and the established id is re-persisted post-handshake).
        // A read failure is surfaced honestly and start proceeds without a
        // resume offer (a fresh session) — surfaced-not-silent (AI-18).
        let resume_session: Option<String> = if is_acp {
            match registry.spawn_record(&name) {
                Ok(record) => record.and_then(|r| r.acp_session_id),
                Err(err) => {
                    // A distinct local name (not `notice`): the embed-clean
                    // audit pins the `emit_diagnostic(&notice)` shape to the
                    // ONE memory-delivery route (DC-10).
                    let resume_read_notice = format!(
                        "{}: the previous ACP session id could not be read from the spawn \
                         record ({err}); a fresh session will open",
                        name.as_str(),
                    );
                    self.emit_diagnostic(&resume_read_notice);
                    None
                }
            }
        } else {
            None
        };
        // The Agent Home + effective config are resolved EARLIER than the
        // (2b) block below because the acp launch needs the resolved config.
        // Both are pure reads (no state change), so an early failure still
        // rejects the start with no spurious transition — the same atomicity
        // the later resolution had.
        let home = registry.agent_home(&name);
        let mut effective = registry
            .effective_config(&name, crate::domain::ConfigLayer::empty())
            .map_err(|e| config_to_engine(&name, e))?;
        // Prefer the launch SNAPSHOTTED at registration — this removes the fragile
        // start-time manifest re-read that dropped `args` on hosted CI runners
        // (the agent spawned with the right binary but ZERO args). Fall back to
        // re-reading the manifest ONLY when the snapshot carries no launch: a
        // native adapter (→ NativeHasNoLaunch, preserved) or an instance
        // registered before the launch was persisted (legacy snapshot). The
        // fallback RE-NEGOTIATES the contract version (retro #161): the file on
        // disk may have drifted since registration, and a manifest edited to a
        // foreign major must fail the start, not bypass the 6-6 load gate.
        // THE acp EXCEPTION (story 14-1): the builtin declares NO launch by
        // design (the launch is per-instance operator configuration), so the
        // fallback resolves from the config keys instead of erroring
        // NativeHasNoLaunch.
        let mut launch = match persisted_launch {
            Some(launch) => launch,
            None if is_acp => crate::acp::resolve_acp_launch(&name, &effective)?,
            None => adapter::resolve_start_launch(&kind, manifest_path.as_deref())
                .map_err(|e| launch_to_engine(&name, e))?,
        };

        // Read the declared Metering Source (story 3-1) from the persisted adapter
        // snapshot — stamped on every UsageEvent ingested during this Run. Read here
        // (a pure snapshot read) before any side effect; a corrupt snapshot surfaces
        // the same way the launch-facts read above would.
        //
        // Story 14-3 (T2, spine AD-19): the acp kind's ACTIVE source is resolved
        // from its effective config instead of the (always self-reported) snapshot
        // — the operator's `metering.upstream_base_url` key opts the instance into
        // the engine-observed loopback channel, exactly the key an observed
        // MANIFEST agent honors. The snapshot stays untouched (a registration
        // record); the Fleet read resolves the same way, so the surfaced source
        // matches what this start does.
        let metering_source = if is_acp {
            crate::acp::resolve_acp_metering_source(&effective).to_string()
        } else {
            registry
                .metering_source(&name)
                .map_err(registry_to_engine)?
        };

        // Story 12-1 — the DETACHED REFUSAL for engine-observed instances,
        // BEFORE ANY SIDE EFFECT (no `starting` transition, no spawn — every
        // fallible step below still lies ahead, so the instance keeps its
        // prior state). The agent's injected `base_url` is this engine's
        // shared Metering Proxy (story 23-1), which dies with this engine.
        // Under a Service Host the proxy port is sticky, so a later host
        // would serve it again; whether to lift the refusal there is an
        // owner decision (it changes a frozen exit-5 contract), so it stays.
        // A self-reported instance detaches fine (no proxy to depend on).
        if detach && metering_source == "engine-observed" {
            return Err(EngineError::DetachRefused {
                name: name.as_str().to_string(),
                detail: "the instance meters via the engine-observed channel: its base URL points \
                         at the metering proxy's listener inside the engine that starts it (for \
                         the hekma CLI, the local Service Host), so detaching would leave the \
                         agent pointed at a listener that dies with the command or host that \
                         started it. Start it without --detach (the supervising engine keeps the \
                         proxy alive), or switch the adapter's metering source to self-reported."
                    .to_string(),
            });
        }

        // Read the effective (current-OS) Capability::Interaction level (story
        // 4.1 fix pass, HIGH finding — review of #79) to decide whether THIS
        // spawn should pipe stdin at all. The story's original implementation
        // piped UNCONDITIONALLY for every process; an adversarial audit showed
        // this can hang an adapter that declares no interaction support: a
        // process that blocks reading stdin at startup (a common "sniff for
        // piped input" real-CLI idiom) never sees EOF, because the engine
        // holds the pipe's write end open for the process's whole supervised
        // lifetime and nothing ever writes to it unless `send` is called — the
        // child hangs forever yet is reported `running` (readiness here is
        // just "the process didn't exit immediately"), a silent deadlock with
        // no error signal anywhere. Mirrors how the rest of this codebase
        // gates BEHAVIOR (not just callability) on declared capabilities
        // (e.g. pause's SIGSTOP-vs-noop branching). Read here (a pure
        // snapshot read, mirroring `metering_source` above) before any side
        // effect, so a corrupt snapshot rejects the start cleanly like every
        // other pre-transition read.
        let interaction_level = registry
            .effective_support(&name, Capability::Interaction)
            .map_err(registry_to_engine)?;
        let pipe_stdin = matches!(
            interaction_level,
            SupportLevel::Guaranteed | SupportLevel::BestEffort
        );

        // (2b) Map the resolved unified config into the adapter's NATIVE mechanism
        // (story 2-2, FR-12) — still before any persisted state change, so a
        // config/mapping failure rejects the start cleanly (no spurious state
        // change, no half-launched process). The effective config + Agent Home
        // were resolved EARLIER (above) because the acp kind's launch resolves
        // from the config; this block maps them. Resolve the adapter's declared
        // mapping (manifest `[config]` or the native code-declared table), then
        // apply: known keys land in their declared native target (env →
        // launch.env; flag → launch.args; file → a rendered file in the Agent
        // Home), and `agent.*` pass-through leaves are delivered VERBATIM (AC6).
        // The Agent Home already exists (created at registration); file targets
        // render into it here.
        // (2b-memory-spoof) The reserved `memory.dir` key is a DELIVERY
        // MECHANISM, never operator configuration (story 5-1's CORRECTION; docs:
        // "the operator never set this key"). Strip any hand-set value from the
        // operator layers — mirroring the reserved-identity `name` drop — so it
        // can reach neither the mapping application nor the snapshot. Without
        // this, an operator-supplied value would flow through whenever NO
        // backing is attached (the engine override layer is absent then) and
        // masquerade as engine-delivered memory. Only the invocation-override
        // layer built further below may supply this key.
        let _ = effective.remove(super::config::MEMORY_DIR_KEY);
        // Story 22-1: the reserved credential leaves are delivery mechanisms
        // too — a hand-set value never reaches the mapping or the snapshot.
        let _ = effective.remove(super::config::RUN_KEY_KEY);
        let _ = effective.remove(super::config::RUN_REFRESH_KEY_KEY);
        let mapping = adapter::resolve_config_mapping(&kind, manifest_path.as_deref())
            .map_err(|e| launch_to_engine(&name, e))?;

        // (2b-run-key) Story 22-1 (P1): THIS launch's Run Key, minted from
        // the OS random source BEFORE any state change — an RNG failure
        // refuses the start with nothing spawned and nothing written (no
        // fallback). A refresh credential is minted only when the Adapter
        // maps `run.refresh_key` to an `env` target (none does today: a
        // CLI cannot swap its own key mid-process, so its rotation is the
        // relaunch). The cleartext lives in `SecretString`s until the
        // mapping places it in the spawn environment; only the hashes are
        // committed, with the launch record (step 6).
        let launch_key =
            crate::domain::credential::mint(crate::domain::credential::TokenClass::RunKey)
                .map_err(|e| credential_to_engine(&name, e))?;
        let launch_refresh = match mapping.target(super::config::RUN_REFRESH_KEY_KEY) {
            Some(hekma_adapter_api::ConfigTarget::Env { .. }) => Some(
                crate::domain::credential::mint(crate::domain::credential::TokenClass::Refresh)
                    .map_err(|e| credential_to_engine(&name, e))?,
            ),
            _ => None,
        };
        let mut run_key_markers = vec![(
            super::config::RUN_KEY_KEY,
            format!(
                "{}{}",
                super::config::RUN_KEY_MARKER_PREFIX,
                launch_key.token_id()
            ),
        )];
        if let Some(refresh) = &launch_refresh {
            run_key_markers.push((
                super::config::RUN_REFRESH_KEY_KEY,
                format!(
                    "{}{}",
                    super::config::RUN_KEY_MARKER_PREFIX,
                    refresh.token_id()
                ),
            ));
        }

        // (2b-readiness) Resolve the adapter's optional declared readiness gate
        // (contract `1.1.0`): the `[readiness]` section's ONE probe + its
        // timeout budget. Pre-transition like every fallible resolution above —
        // an invalid (or drifted-since-registration) section rejects the start
        // with NO state change. A manifest without the section (or a native
        // adapter) resolves `None` — the pre-1.1.0 behavior, byte-identical.
        // The gate is consumed AFTER the ACP handshake below (ordering:
        // survival window → handshake → probe).
        let readiness_gate = adapter::resolve_readiness_probe(&kind, manifest_path.as_deref())
            .map_err(|e| launch_to_engine(&name, e))?;

        // (2b-liveness) Resolve the adapter's optional declared liveness check
        // (contract `1.1.0`, story 18-2): the `[liveness]` section's ONE
        // check + its `max_age_ms` window. Pre-transition like every fallible
        // resolution above — an invalid (or drifted-since-registration)
        // section rejects the start with NO state change. A manifest without
        // the section (or a native adapter) resolves `None` — the pre-1.1.0
        // behavior, byte-identical. The check is carried on the `Supervised`
        // record below, where the reaper evaluates it per tick while the
        // instance is EXACTLY `running`.
        let liveness_check = adapter::resolve_liveness_check(&kind, manifest_path.as_deref())
            .map_err(|e| launch_to_engine(&name, e))?;

        // (2b-exit-codes) Resolve the adapter's optional declared exit-code
        // classes (contract `1.1.0`, story 18-3): the `[exit_codes]` section's
        // two validated lists. Pre-transition like every fallible resolution
        // above — an invalid (or drifted-since-registration) section rejects
        // the start with NO state change. A manifest without the section (or
        // a native adapter) resolves `None` — the pre-classification behavior,
        // byte-identical. The classes are carried on the `Supervised` record
        // below, where the reaper's crash classifier consults them for a
        // coded exit out of `running`.
        let exit_codes = adapter::resolve_exit_codes(&kind, manifest_path.as_deref())
            .map_err(|e| launch_to_engine(&name, e))?;

        // (2b-memory) MANAGED MEMORY BACKING (story 5-1, spine AD-11). Read the
        // attached backing (one DB read) and — for a `filesystem` kind — ensure
        // the managed directory exists: ONE idempotent `create_dir_all`, no
        // recursion, no copy/seed/restore of CONTENTS ever (DC-7 — byte-identical
        // survival comes from non-interference; this is also the AD-17 bounded-work
        // rule: identical cost to `ensure_log_dir` below). Both happen HERE, in
        // the pre-transition block: every fallible step precedes any state change,
        // so a failure rejects the start with no spurious transition. This is the
        // defensive SELF-HEAL — attach already created it; a manual delete must
        // not wedge future starts.
        //
        // STORY 15-6: this early read is the PRE-CHECK, no longer the
        // authoritative read. Its refusal inputs (the UTF-8 + symlink refusals
        // and the self-heal below) must run BEFORE any state transition, so it
        // stays; the AUTHORITATIVE read is the snapshot inside the `→ starting`
        // transition transaction (step (3) below), which refuses typed +
        // retryably when a second process attached/detached between here and
        // there. A matching snapshot confirms everything this pre-check
        // derived (the injected memory dir, the mapping application); a
        // mismatching one rejects the start with nothing launched.
        let memory_backing = registry.memory_backing(&name).map_err(registry_to_engine)?;
        let memory_dir = memory_backing
            .as_ref()
            .filter(|backing| backing.kind == MemoryBackingKind::Filesystem)
            .map(|_| registry.agent_memory_dir(&name));
        if let Some(dir) = &memory_dir {
            // Strict UTF-8 BEFORE anything else: this path is DELIVERED to the
            // agent at the reserved key (`invocation_overrides` stringifies it),
            // and a lossy coercion there would hand the agent a mangled path
            // while every local check still passed. A non-UTF-8 state-dir path
            // is effectively impossible for a sane install; if one shows up, it
            // fails LOUD here, pre-transition, with no side effect.
            if dir.to_str().is_none() {
                return Err(EngineError::Log {
                    name: name.as_str().to_string(),
                    path: dir.to_string_lossy().into_owned(),
                    detail: "the managed memory directory path is not valid UTF-8, so it \
                             cannot be delivered safely at the reserved 'memory.dir' key"
                        .to_string(),
                });
            }
            // Symlink refusal mirrors the attach-side guard (registry's
            // ensure_managed_memory_dir): never follow a link out of the Agent
            // Home — e.g. one planted between attach and start.
            if std::fs::symlink_metadata(dir)
                .map(|m| m.is_symlink())
                .unwrap_or(false)
            {
                return Err(EngineError::Log {
                    name: name.as_str().to_string(),
                    path: dir.to_string_lossy().into_owned(),
                    detail: "the managed memory directory path is a symlink; refusing to \
                             follow it"
                        .to_string(),
                });
            }
            std::fs::create_dir_all(dir).map_err(|e| EngineError::Log {
                name: name.as_str().to_string(),
                path: dir.to_string_lossy().into_owned(),
                detail: format!("could not ensure the managed memory directory: {e}"),
            })?;
        }

        // (2b-observed) ENGINE-OBSERVED metering (story 3-4, AC-A/AC6): for an
        // `engine-observed` instance, START the loopback forward listener HERE
        // (before the mapping application + the `starting` transition, so a listener
        // failure rejects the start cleanly with NO state change — mirroring the
        // secret/snapshot failures), then INJECT its loopback `http://127.0.0.1:<port>`
        // address as a `metering.base_url` INVOCATION-OVERRIDE so the adapter's
        // EXISTING config-mapping (2-2) delivers it into the agent's native mechanism
        // (e.g. env `OPENAI_BASE_URL`). The address is ENGINE-computed (the engine is
        // the sole authority — AC-B); the adapter merely receives it. A `self-reported`
        // instance leaves `observed_listener` None and its start path UNCHANGED. The
        // held listener is moved into `Supervised` on success; on any later start
        // failure its `Drop` aborts the accept-loop task (RAII teardown, no leak).
        // Story 19-2 — the RUN-START fence: before the listener serves and
        // before the process spawns (it may call the model during startup or
        // readiness), raise the new Run's wire fence for every `block` ceiling
        // it already starts at or over (a cumulative ceiling, or a zero per-run
        // one). The listener is born with this fence. Recorded + latched after
        // the `Supervised` insert below.
        //
        // Story 21-2: a Restart Policy relaunch KEEPS its Run (read off the
        // spawn record the relaunch replaces), so the fence evaluates that
        // Run's per-run totals — a per-run `block` carries across the crash.
        let kept_run_id = restart
            .and_then(|_| registry.spawn_record(&name).ok().flatten())
            .and_then(|record| record.run_id);
        // Story 23-1: the Run id is minted before the mapping, because the
        // injected base URL names it (`<proxy url>/_hekma/runs/<run id>`).
        let run_id = kept_run_id.clone().unwrap_or_else(RunId::mint);

        // (2b-custody) KEY CUSTODY (story 22-2): resolve whether THIS start
        // custodies the instance's provider key — still pre-transition, so
        // every custody refusal (an `engine-observed` instance with no held
        // key, a second delivery of the same secret, a provider variable in
        // a pass-through key or the launch environment, an origin that
        // cannot be pinned) rejects the start with NO state change, no
        // spawn, nothing seeded. The one side effect on the SUCCESS path is
        // the custody-cache seed below (in-memory only).
        let custody = self.custody_start(
            registry,
            &name,
            &effective,
            &metering_source,
            &launch,
            &run_id,
        )?;
        let start_fence = if metering_source == "engine-observed" {
            self.run_start_fence(registry, &name, kept_run_id.as_ref())
        } else {
            0
        };
        let run_start_fenced = start_fence != 0;
        let observed_route = self.observed_route(&name, &metering_source, &effective, &run_id)?;
        // The Run route answers from the moment the agent can call: its
        // upstream and any Run-start `block` reasons ride the snapshot as a
        // pending route until the launch job's entry (and the latch the
        // Run-start enforcement records below) carry them.
        let upstream = observed_route
            .as_ref()
            .map(|(_, upstream)| upstream.clone());
        // The guard retires the route on every return below, so a start that
        // fails after this point never leaves its route answering.
        let pending_route = upstream.as_ref().map(|upstream| {
            PendingRouteGuard::publish(
                registry.run_publisher(),
                run_id.clone(),
                std::sync::Arc::from(upstream.as_str()),
                start_fence,
            )
        });
        // The effective config the MAPPING applies: for an observed instance it
        // carries the engine-injected loopback base_url (story 3-4), and for a
        // filesystem-backed instance the engine-computed managed memory dir at the
        // reserved `memory.dir` key (story 5-1) — both INVOCATION overrides (the
        // strongest layer, AD-9), so a hand-set lower-layer value cannot win. The
        // SNAPSHOT (2c) below stays on the plain `effective` (the operator config),
        // so NEITHER injected value is persisted as "what applied" — honest
        // provenance (3-4's rule; 5-1's CORRECTION extends it: `memory.dir` is a
        // delivery mechanism, not operator configuration).
        let mut mapping_effective = match invocation_overrides_with_keys(
            observed_route
                .as_ref()
                .map(|(base_url, _)| base_url.as_str()),
            memory_dir.as_deref(),
            &run_key_markers,
        ) {
            Some(layer) => registry
                .effective_config(&name, layer)
                .map_err(|e| config_to_engine(&name, e))?,
            None => effective.clone(),
        };
        // (2b-memory-spoof, the override branch — story 11-3, A1) The re-fold
        // above re-derives the config from EVERY layer, so a hand-set reserved
        // key RESURRECTS here: the base strip above removed it from
        // `effective`, but this fresh fold never saw that strip. A hand-set
        // `memory.dir` must not ride the re-fold into the mapping application.
        // When the engine injected NO managed dir (no filesystem backing), any
        // `memory.dir` in the fold is exactly such a hand-set resurrection —
        // strip it, exactly like the base path. When the engine DID inject the
        // dir, its own override leaf is the fold's winner (the invocation layer
        // is the strongest, AD-9) and MUST survive the strip — a hand-set
        // lower-layer value cannot beat it, so stripping there would only
        // break the engine's own delivery.
        if memory_dir.is_none() {
            let _ = mapping_effective.remove(super::config::MEMORY_DIR_KEY);
        }

        // (2b-memory-delivery) DC-10 honesty (AD-11 Delivery clause): when a
        // `filesystem` backing is attached but the resolved mapping declares NO
        // target for the reserved key, say so ONCE through the diagnostic
        // emission (AD-12: stderr by default, the host's story-10-2 sink when
        // installed) — naming the instance, the managed path, and the fact
        // that the agent will not receive it. The start still SUCCEEDS: the
        // directory guarantee holds regardless, and refusing an
        // otherwise-healthy agent because its adapter maps no memory key would
        // be a regression. Deliberately NOT generalized to other unmapped
        // keys (story 2-2 Decision 6 stands; memory is special only because
        // the operator took an explicit attach action and is owed the truth
        // about its effect). Pure decision fn (unit-tested); this is the only
        // emission site, routed through `emit_diagnostic` (story 10-2).
        //
        // STORY 15-6: the emission moved BELOW the `→ starting` transition
        // transaction and now derives from the TRANSACTIONAL SNAPSHOT (the
        // authoritative read), not this pre-check — a start whose snapshot
        // disagrees with the pre-check rejects and emits NOTHING (a notice
        // for a launch that never happened would be a lie). When the
        // snapshot matches (the only way the start proceeds), the
        // snapshot-derived notice is byte-identical to this pre-check
        // derivation. The `mapping` needed by the notice is already resolved
        // (above) and unchanged by the transition.

        // (2b-secret) Resolve every `secret:NAME` leaf into a SecretString BEFORE
        // the mapping application (story 2-4, spine AD-10, AC-A/AC9). This is where
        // display and delivery DIVERGE: `effective`'s `display()`-based surfaces
        // (the snapshot at (2c), `config get`) stay MASKED, but the resolved
        // cleartext flows into `apply_config_mapping` so the ADAPTER gets a usable
        // key. Resolution (env → the 0600 secrets file) runs here, still before any
        // persisted state change, so an unresolved/ill-permissioned secret REJECTS
        // the start cleanly (no half-launch, mirroring the config-apply + snapshot
        // failures) — a typed `EngineError::Secret` that NEVER echoes a value.
        let mut secrets = registry
            .resolve_secrets(&mapping_effective)
            .map_err(|e| secret_to_engine(&name, e))?;
        // Story 22-1: the launch's credentials join the per-launch secrets
        // map — the ONLY way their cleartext reaches the mapping.
        secrets.insert(
            super::config::RUN_KEY_KEY.to_string(),
            crate::domain::SecretString::new(launch_key.secret().expose_secret()),
        );
        if let Some(refresh) = &launch_refresh {
            secrets.insert(
                super::config::RUN_REFRESH_KEY_KEY.to_string(),
                crate::domain::SecretString::new(refresh.secret().expose_secret()),
            );
        }
        // Story 22-2: under custody the provider key's per-launch entry —
        // which `resolve_secrets` just resolved to the REAL cleartext — is
        // REPLACED with this launch's Run Key. The adapter's `env` target
        // for `provider.api_key` can therefore only ever receive the Run
        // Key; the real value's one home outside this line's reach is the
        // custody cache `custody_start` seeded (never the mapping, the
        // environment, argv or the Agent Home).
        if let CustodyStart::On { .. } = &custody {
            secrets.insert(
                super::config::PROVIDER_API_KEY_KEY.to_string(),
                crate::domain::SecretString::new(launch_key.secret().expose_secret()),
            );
        }
        // (AI-27 shadow capture) The pre-apply launch env, snapshotted BEFORE
        // the mapping application mutates `launch.env` (whatever the persisted
        // registration snapshot carried): an env-targeted mapping whose name
        // already exists here OVERWRITES that variable (documented precedence —
        // config wins, last-write-wins, untouched), and the value diff below
        // makes that shadow VISIBLE instead of silent (story 11-2).
        let base_env: std::collections::BTreeMap<String, String> = launch.env.clone();
        let mapping_report = adapter::apply_config_mapping(
            &mut launch,
            &mapping,
            &mapping_effective,
            &secrets,
            &home,
        )
        .map_err(|e| config_apply_to_engine(&name, e))?;

        // (AI-27 shadow visibility) ONE diagnostic naming every launch env var
        // the config mapping overwrote — deliberately NOT worded "base-launch":
        // the pre-apply `launch.env` is whatever the persisted registration
        // snapshot carried (the manifest `[lifecycle.start]` env or the
        // code-declared launch), a set this diagnostic must not over-claim. The
        // start still SUCCEEDS — the precedence is unchanged (the config value
        // won in `launch.env`) and has always been the documented behavior; only
        // the silence was the bug. Routed through `emit_diagnostic` (story 10-2:
        // stderr by default, the host's sink when installed), like the
        // memory-delivery notice above. The message is formatted into a local
        // first, exactly like that notice (the embed-clean audit pins the inline
        // `emit_diagnostic(&format!(` shape to the ONE breadcrumb route).
        let shadowed = shadowed_env_keys(&base_env, &launch.env);
        if !shadowed.is_empty() {
            let shadow_notice = format!(
                "{}: the config mapping overwrote launch environment variable(s) {} — \
                 the config value wins for this start (documented precedence). Rename the \
                 env target or unset the config key if the original value was intended.",
                name.as_str(),
                shadowed.join(", "),
            );
            self.emit_diagnostic(&shadow_notice);
        }

        // (AI-39 runtime) ONE warn-only diagnostic naming the config keys whose
        // resolved SECRET cleartext was delivered into FLAG targets — i.e. the
        // keys now on the process argv, world-readable cross-user. This is the
        // runtime half of the steering the set-time warning starts (story 11-2):
        // the argv boundary itself stays ACCEPTED (documented; no rejection
        // semantics were ever ratified) — the diagnostic rides the same
        // `emit_diagnostic` channel as the notices above, so operators (and the
        // existing audit trail) see it on every start that delivers one. The
        // message is formatted into a local first (see the shadow notice above).
        if !mapping_report.secret_flag_keys.is_empty() {
            let flag_notice = format!(
                "{}: secret-carrying config key(s) [{}] resolve into FLAG targets — their \
                 cleartext is passed on the agent's command line, where argv is readable \
                 by other local users (ps, /proc/<pid>/cmdline). Prefer an env or file \
                 target for these keys.",
                name.as_str(),
                mapping_report.secret_flag_keys.join(", "),
            );
            self.emit_diagnostic(&flag_notice);
        }

        // (2b-custody-home) Story 22-2 (`provider.isolate_home = "on"`,
        // opt-in): point the home variables at a directory INSIDE the Agent
        // Home, keeping the agent from FINDING the user's other stored
        // logins by default. The directory is created before the spawn; the
        // spawn environment applies these ON TOP of the OS floor (which
        // would otherwise re-apply the inherited `HOME`), so the rewrite
        // wins. This does not hide anything from a shell that names a full
        // path — the docs say so, and bypass detection stays the backstop.
        if let CustodyStart::On {
            isolate_home: true, ..
        } = &custody
        {
            let isolated = home.join("isolated-home");
            std::fs::create_dir_all(&isolated).map_err(|e| EngineError::Log {
                name: name.as_str().to_string(),
                path: isolated.to_string_lossy().into_owned(),
                detail: format!("could not create the isolated home directory: {e}"),
            })?;
            for var in backends::isolated_home_env_vars() {
                launch
                    .env
                    .insert(var.to_string(), isolated.to_string_lossy().into_owned());
            }
        }

        // (2c) Persist the effective-config snapshot into the Agent Home (story
        // 2-3, spine AD-9 "start resolves to an EffectiveConfig snapshot persisted
        // in the Agent Home, every value tagged with its source layer" + AD-6
        // "effective-config snapshots are files inside the Agent Home"). The
        // resolved `effective` is already in hand from (2b); write it HERE, right
        // after the mapping application and BEFORE the `starting` transition below,
        // so a snapshot-write failure rejects the start cleanly (NO state change —
        // exactly mirroring how the config-apply failure at (2b) rejects before the
        // transition). The snapshot is a PROMISED AD-9 artifact (a Host/debugging
        // record of "what will apply on next start"), not a best-effort nicety, so
        // its failure is a typed start error. Because RESTART also flows through
        // this path (story 1-6), the snapshot is refreshed on restart too (AC7:
        // OVERWRITTEN every successful start/restart, never a stale resolution). It
        // is NOT written at registration (there is no "effective at start" until a
        // start happens) and NOT deleted at stop.
        registry
            .write_effective_config_snapshot(&name, &effective)
            .map_err(snapshot_to_engine)?;

        // Read the per-instance Restart Policy so the write-ahead record carries
        // it (AD-15 per-instance configurable). Read once, before any side effect.
        let policy = registry
            .effective_restart_policy(&name)
            .map_err(registry_to_engine)?;

        // The spawned agent's stdout/stderr go to a SEPARATE agent.log, never the
        // engine's JSON-Lines transition-event log (instance.log) — otherwise the
        // agent's plain-text output would corrupt the structured event log.
        let agent_log_path = registry.agent_output_log_path(&name);
        // Ensure the log directory exists (AD-12 seed) so spawn can redirect
        // stdout/stderr into it and we can append transition events.
        self.ensure_log_dir(registry, &name)?;

        // Anchor the usage-ingestion cursor at the agent-output log length BEFORE
        // the spawn (story 3-1). This Run's own output is appended AFTER this point,
        // so ingestion reads ALL of it — while a PRIOR Run's already-captured lines
        // (a stop→start reuses the same append-only agent.log) stay BEHIND the cursor
        // and are never re-ingested under this fresh Run id. Capturing it HERE (not
        // after the readiness watch below) is essential: a fast agent emits its first
        // usage lines within the ~300ms readiness window, so a cursor set post-
        // readiness would skip them — the ingestion bug this prevents. For an `acp`
        // spawn (story 14-1) the READER appends the raw lines to this same file (the
        // stdout is a pipe, not a redirect), so the cursor semantics are unchanged.
        // Story 14-3 (T3): the acp kind's STDERR sentinel channel anchors the same
        // way, at the captured stderr log's pre-spawn length — a prior Run's
        // captured stderr lines stay behind the cursor, never re-ingested under
        // this fresh Run id.
        let usage_cursor = self.agent_log_len(registry, &name);
        let stderr_usage_cursor = self.agent_stderr_log_len(registry, &name);

        // Pre-transition working-directory check: validate `cwd` before
        // committing `→ starting` so a missing or non-directory path refuses
        // cleanly without flipping the instance into `failed`.
        let working_dir = match effective
            .value(crate::domain::config::CWD_KEY)
            .and_then(toml::Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(configured) => {
                let dir = std::path::PathBuf::from(configured);
                if !dir.is_absolute() {
                    return Err(EngineError::LaunchFailed {
                        name: name.as_str().to_string(),
                        detail: format!(
                            "configured cwd '{}' must be an absolute directory path",
                            dir.display()
                        ),
                    });
                }
                match std::fs::metadata(&dir) {
                    Ok(meta) if meta.is_dir() => dir,
                    Ok(_) => {
                        return Err(EngineError::LaunchFailed {
                            name: name.as_str().to_string(),
                            detail: format!(
                                "configured cwd '{}' is not a directory; set cwd to an existing \
                                 directory",
                                dir.display()
                            ),
                        });
                    }
                    Err(err) => {
                        return Err(EngineError::LaunchFailed {
                            name: name.as_str().to_string(),
                            detail: format!(
                                "configured cwd '{}' could not be accessed ({err}); create the \
                                 directory or update cwd",
                                dir.display()
                            ),
                        });
                    }
                }
            }
            None => home.clone(),
        };

        // (3) registered/stopped/failed → starting — TRANSACTIONALLY (story
        // 15-6). The state persist and the AUTHORITATIVE backing read share
        // ONE `BEGIN IMMEDIATE` transaction, conditional on the state and
        // backing this start's pre-check reads observed. A second process's
        // attach/detach (or lifecycle transition) landing anywhere inside
        // start's read→transition window refuses here, typed and retryable,
        // with the transaction rolled back — no `starting` row, no launch
        // against a stale view. On success the returned snapshot is the
        // authoritative backing this launch reflects.
        let backing_snapshot = self.transition_with_backing_snapshot(
            registry,
            &name,
            instance.state,
            starting,
            TransitionCause::command(LifecycleCommand::Start.as_str()),
            memory_backing,
        )?;

        // (3b) The DC-10 delivery notice, derived from the TRANSACTIONAL
        // SNAPSHOT (story 15-6 — see the (2b-memory-delivery) block above):
        // reaching this line proves snapshot == pre-check, so the derived
        // dir is byte-identical to the pre-check's; deriving it from the
        // snapshot keeps the notice's semantics tied to what the launch
        // actually delivers, surviving the reorder.
        let snapshot_memory_dir = backing_snapshot
            .as_ref()
            .filter(|backing| backing.kind == MemoryBackingKind::Filesystem)
            .map(|_| registry.agent_memory_dir(&name));
        if let Some(notice) =
            memory_delivery_notice(snapshot_memory_dir.as_deref(), &mapping, &name)
        {
            self.emit_diagnostic(&notice);
        }

        // Story 17-4: resolve the engine's capture posture into THIS spawn's
        // wiring — the supervisor owns the decision, the backends stay dumb
        // executors. `full` (the default) is the byte-identical pre-17-4
        // triple. `metadata` keeps the SAME three-path redirect (the
        // crash-immune raw files exist while running; the capture's tailer
        // writes metadata-only records and stop unlinks the raw files).
        // `off` resolves all three paths to `None` — the backends' existing
        // `Stdio::null()` arm — so nothing is ever written, no tailer runs,
        // and no `output.log` exists; the honest-absence surfaces (typed
        // read errors, the fleet gap notice's `capture-off` sentinel) key off
        // the mode, never off fabricated data.
        let capture_mode = self.log_capture_mode();
        let (stdout_capture, attributed_capture, stderr_capture) = match capture_mode {
            LogCaptureMode::Off => {
                // Surfaced, not silent (AI-18): an off-mode start DEGRADES
                // log-sentinel metering (the sentinel drain has no log to
                // drain) — say so once per start, on the engine diagnostic
                // surface, never a fabricated size downstream.
                self.emit_diagnostic(
                    "log capture is off: agent output is not captured; usage sentinels \
                     parsed from agent logs are unavailable for this instance (fleet shows \
                     a `capture-off` gap)",
                );
                (None, None, None)
            }
            LogCaptureMode::Full | LogCaptureMode::Metadata => (
                Some(agent_log_path.clone()),
                Some(registry.attributed_output_log_path(&name)),
                Some(registry.agent_stderr_log_path(&name)),
            ),
        };

        let spec = SpawnSpec {
            exec: launch.exec.clone(),
            args: launch.args,
            env: launch.env,
            working_dir: working_dir.clone(),
            log_file: stdout_capture,
            // Story 4-2 (AC-E): capture is unconditional, computed from the
            // SAME Registry path authority as `log_file` (never gated on
            // `pipe_stdin`/`Capability::Interaction` — that gate governs only
            // the stdin *write* direction). For an `acp` spawn (story 14-1)
            // the stdout capture file is fed by the connection's READER (the
            // stdout itself is the protocol pipe) — the raw record stays
            // byte-honest, and the tailer attribution machinery is unchanged.
            // Story 17-4: "unconditional" now scopes to Full/Metadata; `off`
            // resolves all three paths `None` above (the null-stream arm).
            attributed_log_path: attributed_capture,
            // Fix pass (review of #80): the crash-immune raw STDERR capture,
            // computed from the SAME path authority, paired 1:1:1 with
            // `log_file`/`attributed_log_path` (all three Some together in
            // Full/Metadata; all three None in Off).
            stderr_log_file: stderr_capture,
            instance_name: name.as_str().to_string(),
            // Story 12-1: a DETACHED spawn is never given a stdin pipe — the
            // pipe's write end would be held by this soon-to-exit CLI, and a
            // child writing to (or a later engine sending into) a dead peer's
            // pipe is an EPIPE strand. `Stdio::null()` gives the child an
            // immediate, honest EOF instead; after re-adoption `send` fails
            // with the ordinary adopted-instance interaction error (an adopted
            // handle has no recoverable pipe either), which is exactly the
            // behavior the spec's I/O matrix pins.
            pipe_stdin: pipe_stdin && !detach,
            // Story 14-1: the acp transport ALSO pipes stdout (the protocol
            // stream) — but a DETACHED acp spawn gets no transport at all
            // (the pipe halves would die with the spawning CLI), mirroring
            // the stdin force-clear above; the connection build below then
            // refuses honestly. Every other kind keeps the crash-immune
            // direct file redirect, byte-unchanged.
            pipe_stdout: crate::acp::spawn_pipe_stdout(is_acp, detach),
            // The spawn-time disarm flag (see the port's `SpawnSpec::detach`
            // docs): the Unix handle skips its Drop killpg; the Windows spawn
            // never creates/assigns the kill-on-close Job Object.
            detach,
            // Story 17-2: the Host's `child_env_allowlist` flips this to
            // `false` so the child's environment is CLEARED first and only the
            // manifest-declared mappings are applied (the supervisor owns the
            // decision, the backends stay dumb executors). Every pre-17-2
            // caller (and the default) keeps full inheritance.
            // Story 22-2: a CUSTODIED start forces the clear-then-apply path
            // for THIS spawn regardless of the Host option — inherited
            // provider variables die in the clear, not by enumeration.
            inherit_env: !self.child_env_allowlist && !matches!(custody, CustodyStart::On { .. }),
            // Story 17-4: THIS spawn's capture posture, resolved above.
            capture_mode,
        };

        // (4) Spawn. A spawn failure lands the instance in `failed` with the
        // diagnostic preserved and no zombie (the backend spawned nothing / reaps).
        let mut handle = match self.shared.backend.spawn(&spec) {
            Ok(handle) => handle,
            Err(err) => return Err(self.fail_launch(registry, &name, &err)),
        };

        // (5) Readiness watch: a process that dies immediately (especially
        // non-zero) during startup is a launch failure (AC2). Watch briefly;
        // `watch_startup` returns the exit code (if it died) or `None` (ready).
        if let Some(exit_code) = self.watch_startup(&mut handle) {
            let detail = match exit_code {
                Some(c) => format!("exited immediately during startup with code {c}"),
                None => "exited immediately during startup".to_string(),
            };
            // Reap already done by poll; nothing survives.
            return Err(self.fail_launch_detail(registry, &name, detail));
        }

        // (6) Commit the write-ahead spawn record (AD-5) BEFORE the instance is
        // treated as supervised — "no spawn without its record committed first".
        // A fresh start resets the restart count to 0; a restart keeps its
        // attempt count. The fingerprint is the PID-reuse guard for later
        // orphan adoption. A record-commit failure fails the start (leaving the
        // instance `failed`) — we must not run an unrecorded supervised process.
        //
        // Story 15-2: the Run id is minted HERE, BEFORE the record commit, and
        // rides the record — the durable Run identity. A later engine (any
        // intervening command, or a crash restart) ADOPTS this process and
        // RESUMES this Run instead of minting its own, so per-run budgets /
        // usage and the breach latch survive across commands. Every genuine
        // (re)spawn — operator start, stop→start, or a Restart Policy restart —
        // flows through here, so each rewrites the record with a FRESH id: the
        // Run resets exactly when a new process is spawned, never on adoption.
        // Story 21-2: only an operator start mints; a Restart Policy relaunch
        // keeps the Run it relaunches (per-run budgets, latches and the
        // `block` fence carry — PRD FR-49). A relaunch whose record carries
        // no id (a pre-v9 record) mints.
        let restart_count = restart.map(|(attempt, _)| attempt).unwrap_or(0);
        let record = SpawnRecord {
            name: name.clone(),
            fingerprint: self.shared.backend.fingerprint(&handle),
            restart_policy: policy,
            restart_count,
            last_known_cause: None,
            // Story 12-1 AMENDMENT (review loop 1): detached-ness RIDES THE
            // RECORD — it is a cross-lifetime property, so every later
            // `adopt_orphans` reads it and re-holds the handle DISARMED. This
            // is the durable-detach promise across N commands, not just the
            // first.
            detach,
            // Story 14-2: the fresh record commits WITHOUT a session id — the
            // resume offer was read above (pre-commit), and the id THIS Run
            // establishes lands right after the handshake via
            // `set_acp_session_id`. Committing `None` here is what clears any
            // settle-retained id: a Run whose handshake has not completed has,
            // honestly, no session yet.
            acp_session_id: None,
            // Story 15-2: the durable Run identity (minted just above, so the
            // id is durable from the first moment the process is supervised).
            run_id: Some(run_id.clone()),
            // The live-owner adoption boundary: THIS engine process is the
            // supervising owner from the moment the record commits — a
            // concurrent engine reading the record can tell a LIVE owner
            // (skip: the agent is supervised here) from a crashed one (adopt
            // armed, story 1-6). `None` on a degraded start-time read keeps
            // the pre-boundary adopt-armed posture, never a spawn failure.
            owner: self.shared.backend.self_fingerprint(),
            // The ADOPTION LEASE (schema v11, issue #328) is adoption-only:
            // a fresh spawn takes NO lease. The spawning engine's ownership
            // is the `owner` fact above, and the registry already refuses a
            // duplicate spawn of a live record — the lease exists to pick
            // exactly ONE winner among engines concurrently ADOPTING a dead
            // owner's record, which cannot include this one (it holds the
            // process from the start). `None` here also RESETS any stale
            // lease on a genuine (re)spawn through the upsert's excluded
            // columns: a lease must never outlive the process lifetime it
            // arbitrated.
            lease: None,
            // Story 24-1: the Shim the process was launched through, so a
            // later engine reconnects to it.
            shim: self.shared.backend.shim_endpoint(&handle).map(|endpoint| {
                crate::ports::ShimRecord {
                    socket: endpoint.socket,
                    launch_id: endpoint.launch_id,
                }
            }),
        };
        // Story 21-1: the record and the instance's NEW launch generation
        // commit in one writer job — every usage row of this launch carries
        // it, so a sequence a relaunch restarts never collides with the
        // previous launch's rows.
        let supervised_run = crate::domain::runs::ops::SupervisedRun {
            instance: name.clone(),
            run_id: run_id.clone(),
            wire_path: metering_source == "engine-observed",
            labels: self.bound_labels(registry, &name),
            fresh: kept_run_id.is_none(),
            // Story 21-3: the Run resolves at creation (the 21-9 deferral),
            // with fresh caller-side inputs; an unreadable configuration
            // fail-closes the action to `pause`, never to nothing-set.
            inputs: Some(registry.resolve_inputs_fail_closed(&name)),
            // Story 23-1: the instance's resolved upstream, recorded on its
            // Run in the launch job (the Run route forwards there).
            upstream: upstream.clone(),
            // Story 22-2: the custody row this launch freezes on the Run —
            // the state and honest reason, the held-key reference (never a
            // value) and, when custody is on, the origin frozen for the
            // Run's life.
            custody: Some(match &custody {
                CustodyStart::On {
                    key_ref,
                    origin,
                    insecure_http,
                    ..
                } => crate::ports::RunCustodyRow {
                    state: "on".to_string(),
                    reason: if *insecure_http {
                        "insecure-http-custody".to_string()
                    } else {
                        "held".to_string()
                    },
                    origin: Some(origin.clone()),
                    key_ref: Some(key_ref.clone()),
                },
                CustodyStart::Off { reason, key_ref } => crate::ports::RunCustodyRow {
                    state: "off".to_string(),
                    reason: reason.to_string(),
                    origin: None,
                    key_ref: key_ref.clone(),
                },
            }),
        };
        let launch_generation = match registry.write_spawn_record_new_launch(
            &record,
            supervised_run,
            Some(crate::domain::runs::ops::LaunchCredentials {
                key: launch_key.stub(),
                refresh: launch_refresh.as_ref().map(|refresh| refresh.stub()),
            }),
        ) {
            Ok((generation, run_events)) => {
                // The Run's `created` (or a kept Run's re-sync) precedes the
                // `running` transition on the bus.
                self.publish_run_events(run_events);
                generation
            }
            Err(e) => {
                // Persisting the record failed: kill the just-spawned process and
                // land the instance in `failed` so we never leave an unrecorded
                // process behind (AD-5 safety).
                //
                // Review round 2: `drop(handle)` alone only tears the process down
                // when the handle is ATTACHED (drop = group/job kill). A DETACHED
                // handle is DISARMED — its Drop deliberately kills nothing — so a
                // detached start whose record commit fails would LEAK a live,
                // unrecorded process. The teardown is therefore explicit on the
                // detach path: a short graceful window through the backend stop
                // (which still works on a detached handle — the pgid/job is
                // unchanged), then the drop releases whatever remains.
                //
                // AUDIT of the other post-spawn error paths in this function (why
                // this is the ONLY fix site): between `spawn` and this commit the
                // sole fallible step is `watch_startup`, whose failure branch runs
                // only when the process ALREADY exited (reaped by the poll —
                // nothing survives, detached or not); every `?` after the commit
                // happens once the record is DURABLE, so a dropped detached
                // handle there leaves a recorded (adoptable) process, not an
                // unrecorded one.
                if detach {
                    let _ = self
                        .shared
                        .backend
                        .stop(&mut handle, Duration::from_millis(500));
                }
                drop(handle);
                return Err(self.fail_launch_detail(
                    registry,
                    &name,
                    format!("could not commit the write-ahead spawn record: {e}"),
                ));
            }
        };

        // (6b) ACP HANDSHAKE (story 14-1, spine AD-19) — for an `acp` instance,
        // take ownership of the child's pipe halves, start the connection
        // (the reader thread owns the stdout stream and re-records every raw
        // line into `agent.log`), and drive the BOUNDED handshake (protocol
        // version 1, DEFAULT client capabilities — advertise-nothing, D3; the
        // Agent Home as cwd; `mcpServers: []`). Story 14-2 (D4): the
        // handshake is RESUME-AWARE — the session id persisted by a previous
        // Run (`resume_session`, read pre-commit above) is offered via
        // `session/load` when the fresh agent advertises `loadSession`, with
        // a `session/new` fallback + surfaced note otherwise; the id THIS Run
        // establishes is persisted to the record post-handshake.
        //
        // Order: AFTER the write-ahead record commit (AD-5 — the spawn is a
        // recorded, adoptable process from this point on; a handshake failure
        // tears the process down explicitly and the stale record honestly
        // reconciles, exactly like the record-commit-failure path above) and
        // BEFORE the `starting → running` transition (the instance reaches
        // `running` only once a session EXISTS). Bounded by
        // [`crate::acp::HANDSHAKE_TIMEOUT`] across both round trips — the
        // accepted AI-59/AD-17 bounded-wait shape (a hung agent refuses the
        // start instead of wedging supervision); the engine locks are held
        // for the wait exactly like `stop`'s KILL_CONFIRM window.
        //
        // Version tolerance: an agent countering a version outside the
        // tolerated set {1} closes the transport + refuses the start
        // (traffic-free — the error names both integers, never any payload).
        let acp = if is_acp {
            let stdin_state = self.shared.backend.take_stdin(&mut handle);
            let stdout = self.shared.backend.take_stdout(&mut handle);
            let capture = self.shared.backend.log_capture(&handle);
            match crate::acp::AcpConnection::start(
                name.as_str(),
                stdin_state,
                stdout,
                agent_log_path.clone(),
                capture,
            ) {
                Ok(connection) => {
                    match crate::acp::handshake(
                        &connection,
                        &working_dir,
                        resume_session.as_deref(),
                    ) {
                        Ok(outcome) => {
                            // Story 14-2 (D4): persist the established session id
                            // at the point the connection establishes it — the
                            // durable input for the NEXT start's `session/load`
                            // resume offer. A persist failure is surfaced (the
                            // resume would be silently lost otherwise, AI-18) and
                            // never fatal: the instance is running with a live
                            // session regardless.
                            if let Err(err) =
                                registry.set_acp_session_id(&name, Some(&outcome.session_id))
                            {
                                // A distinct local name (not `notice`): the
                                // embed-clean audit pins the
                                // `emit_diagnostic(&notice)` shape to the ONE
                                // memory-delivery route (DC-10).
                                let persist_notice = format!(
                                    "{}: the established ACP session id could not be persisted to \
                                 the spawn record ({err}); the next start will open a fresh \
                                 session instead of resuming",
                                    name.as_str(),
                                );
                                self.emit_diagnostic(&persist_notice);
                            }
                            // The ONE resume-outcome note (AI-18): surfaced when
                            // the session was resumed or a persisted id could not
                            // be; silent on a first start's fresh session.
                            if let Some(note) =
                                crate::acp::resume_outcome_note(name.as_str(), &outcome)
                            {
                                self.emit_diagnostic(&note);
                            }
                            Some(connection)
                        }
                        Err(handshake_err) => {
                            // Close + refuse: tear the transport down (closing
                            // stdin), kill the just-spawned process through the
                            // backend's bounded stop, and land the instance
                            // `failed` with the traffic-free refusal detail.
                            drop(connection);
                            let _ = self
                                .shared
                                .backend
                                .stop(&mut handle, Duration::from_millis(500));
                            drop(handle);
                            return Err(self.fail_launch_detail(
                                registry,
                                &name,
                                format!("ACP handshake failed: {handshake_err}"),
                            ));
                        }
                    }
                }
                Err(connection_err) => {
                    // No transport (e.g. a detached acp spawn has no stdin
                    // pipe): the same close + refuse shape.
                    let _ = self
                        .shared
                        .backend
                        .stop(&mut handle, Duration::from_millis(500));
                    drop(handle);
                    return Err(self.fail_launch_detail(registry, &name, connection_err));
                }
            }
        } else {
            None
        };

        // (6c) READINESS PROBE (contract `1.1.0`) — the adapter's declared
        // probe gates `starting → running`: the instance reaches `running`
        // only once the probe passes within its own `timeout_ms`, on the
        // ENGINE-owned poll cadence. Ordering: the startup survival watch (5)
        // ran first, then the ACP handshake (6b) — the probe is the LAST gate.
        //
        // The wait runs synchronously under the supervisor lock (the same
        // accepted bounded-wait posture as the handshake: the probe budget is
        // declared in the manifest, so supervision cannot wedge unboundedly),
        // and DETACHED starts share it — `--detach` returns ready-or-failed,
        // bounded, exactly like a handshake-bearing start.
        //
        // Three outcomes, each landed honestly:
        // * Ready → fall through to (7) unchanged.
        // * TimedOut → TERMINAL: stop + drop the handle (the handshake-failure
        //   teardown shape), land `starting → failed` with the
        //   `readiness-timeout` cause naming the probe + the honest wait, and
        //   refuse the start. NO Restart Policy consult — an adapter that
        //   survived startup but never declared ready is a broken deployment;
        //   a restart would replay the same failure.
        // * ProcessExited → the EXISTING crash path, verbatim: consult the
        //   Restart Policy (`plan_restart` — the write-ahead record exists
        //   from (6)), land the `Crashed` transition, and QUEUE the restart
        //   plan so the very next engine-cadence pass executes it with normal
        //   backoff timing (the start path must return, so it cannot sleep the
        //   backoff itself).
        if let Some(gate) = &readiness_gate {
            // Surfaced, not silent (AI-18): the probe wait is a NEW, operator-
            // visible phase of the start — say the engine is waiting, and on
            // WHAT (the rendered probe), so a start that later times out was
            // already explained live on stderr.
            let probe_note = format!(
                "{}: waiting up to {}ms for the declared readiness probe: {}",
                name.as_str(),
                gate.timeout_ms,
                super::super::readiness::describe(&gate.probe),
            );
            self.emit_diagnostic(&probe_note);
            // The log-contains probe reads the ENGINE-owned agent output log
            // from the pre-spawn cursor — the same file + cursor the usage
            // ingestion uses. Under `capture = "off"` there IS no log: the
            // probe is unsatisfiable there and runs out its budget honestly
            // (the timeout names the probe; the capture-off note above already
            // said output is not captured).
            let probe_log_path: Option<&std::path::Path> = match capture_mode {
                LogCaptureMode::Off => None,
                LogCaptureMode::Full | LogCaptureMode::Metadata => Some(agent_log_path.as_path()),
            };
            let outcome = match super::super::readiness::run_probe(
                gate,
                &self.shared.backend,
                &mut handle,
                probe_log_path,
                usage_cursor,
                &home,
            ) {
                super::super::readiness::ProbeOutcome::TimedOut {
                    description,
                    waited_ms,
                    poll_errors,
                } => {
                    // Review round 1 (E1): the budget expired on the runner's
                    // LAST poll — the process may have died in the window
                    // since that snapshot. ONE re-poll before condemning: an
                    // exit remaps to the crash path below (the same
                    // Restart-Policy consult a wait-caught exit gets), so a
                    // start that failed because the process DIED is never
                    // mislabeled a readiness timeout.
                    // Coverage-second-pass wiring seam (cfg(test)): an armed
                    // pid's (or instance's) death re-check FAILS with the
                    // injected error, driving the surfaced degraded-recheck
                    // arm below without staging a real procfs outage (the
                    // injected_poll_fault shape; AI-12). The name-keyed set
                    // exists because the re-check runs DURING `start`, before
                    // a pid exists to arm.
                    #[cfg(test)]
                    let recheck = if self.spawn_recheck_fault_names.contains(&name) {
                        Err(BackendError::Control {
                            op: "poll",
                            detail: "injected cfg(test) spawn-recheck poll fault \
                                     (epic 20-1 seam)"
                                .to_string(),
                        })
                    } else {
                        match self.injected_poll_fault(self.shared.backend.pid(&handle)) {
                            Some(source) => Err(source),
                            None => self.shared.backend.poll(&mut handle),
                        }
                    };
                    #[cfg(not(test))]
                    let recheck = self.shared.backend.poll(&mut handle);
                    match recheck {
                        Ok(ProcessStatus::Exited { code }) => {
                            super::super::readiness::ProbeOutcome::ProcessExited(code)
                        }
                        Ok(ProcessStatus::Alive) => {
                            super::super::readiness::ProbeOutcome::TimedOut {
                                description,
                                waited_ms,
                                poll_errors,
                            }
                        }
                        Err(poll_err) => {
                            // Surfaced, not silent (AI-18): the death re-check
                            // could not run, so the timeout conclusion carries
                            // that caveat visibly.
                            self.emit_diagnostic(&format!(
                                "{}: the pre-timeout liveness re-check failed ({poll_err}); \
                                 treating the outcome as a readiness timeout",
                                name.as_str()
                            ));
                            super::super::readiness::ProbeOutcome::TimedOut {
                                description,
                                waited_ms,
                                poll_errors,
                            }
                        }
                    }
                }
                other => other,
            };
            match outcome {
                super::super::readiness::ProbeOutcome::Ready { waited_ms } => {
                    // Review round 1: the pass is SURFACED beside the
                    // wait-begins note above — the operator sees both halves
                    // of the wait (began / passed after how long), and the
                    // ordering (pass strictly BEFORE the `starting →
                    // running` transition below) becomes observable evidence.
                    self.emit_diagnostic(&format!(
                        "{}: readiness probe passed after {}ms: {}",
                        name.as_str(),
                        waited_ms,
                        super::super::readiness::describe(&gate.probe),
                    ));
                }
                super::super::readiness::ProbeOutcome::TimedOut {
                    description,
                    waited_ms,
                    poll_errors,
                } => {
                    // Teardown first (the handshake-failure shape: a short
                    // graceful stop — which also works on a DETACHED handle —
                    // then the drop releases whatever remains).
                    let _ = self
                        .shared
                        .backend
                        .stop(&mut handle, Duration::from_millis(500));
                    // Review round 1 (E2): a graceful window is an offer, not
                    // a guarantee — if the process is STILL alive after it,
                    // escalate to the stop ladder's final leg (a zero-window
                    // stop is SIGKILL + confirm on unix) instead of dropping a
                    // possibly-live handle onto the OS.
                    if matches!(
                        self.shared.backend.poll(&mut handle),
                        Ok(ProcessStatus::Alive)
                    ) {
                        // Coverage-second-pass wiring seam (cfg(test)): an
                        // armed pid's final-leg stop FAILS here, driving the
                        // surfaced could-not-force-kill arm below (the same
                        // injected_zero_stop shape the liveness-expiry teardown
                        // fronts).
                        #[cfg(test)]
                        let kill = {
                            let pid = self.shared.backend.pid(&handle);
                            match Self::injected_zero_stop(&self.stop_fault_pids, pid) {
                                Some(injected) => injected,
                                None => self.shared.backend.stop(&mut handle, Duration::ZERO),
                            }
                        };
                        #[cfg(not(test))]
                        let kill = self.shared.backend.stop(&mut handle, Duration::ZERO);
                        if let Err(kill_err) = kill {
                            self.emit_diagnostic(&format!(
                                "{}: readiness-timeout teardown could not force-kill the \
                                 surviving process: {kill_err}",
                                name.as_str()
                            ));
                        }
                    }
                    drop(handle);
                    // The message names the DECLARED budget (deterministic
                    // for the operator and the tests that pin it); the
                    // MEASURED wait — which can overshoot the budget by up to
                    // one poll interval on a slow machine (the macOS leg
                    // observed 411/512/549ms against a 400ms budget) — rides
                    // the durable `readiness-timeout` cause below instead, so
                    // neither number misreads as the other.
                    let mut detail = format!(
                        "{description} did not pass within its {}ms budget — the \
                         instance is failed and will NOT be restarted; check the agent's \
                         readiness mechanism (the probe targets the instance's own home, \
                         logs, or listener)",
                        gate.timeout_ms
                    );
                    // Review round 1 (E5): the runner tolerates a liveness
                    // poll ERROR as alive, so a timeout that watched a
                    // degraded death-check says so.
                    if poll_errors > 0 {
                        detail.push_str(&format!(
                            " (process poll errored {poll_errors} times during the wait)"
                        ));
                    }
                    return Err(self.fail_launch_with_cause(
                        registry,
                        &name,
                        TransitionCause::readiness_timeout(description, waited_ms),
                        detail,
                    ));
                }
                super::super::readiness::ProbeOutcome::ProcessExited(code) => {
                    // The process died while the probe watched — caught by a
                    // wait poll, or by the pre-timeout re-check above: either
                    // way the crash path, verbatim. The poll already reaped
                    // it (the same "reap done by poll" fact the survival
                    // watch relies on), so no stop is needed — drop the
                    // handle.
                    let base_detail = match code {
                        Some(c) => {
                            format!("process exited during the readiness probe with code {c}")
                        }
                        None => "process exited during the readiness probe (terminated by \
                                 signal)"
                            .to_string(),
                    };
                    // Story 18-3: `running_for: None` — a LAUNCH-phase exit is
                    // never a run (the classes classify runs, and so does the
                    // stable-window reset); the charged crash path applies
                    // verbatim with no anchor to measure.
                    let decision = self.plan_restart(registry, &name, &base_detail, None);
                    let crash_log_capture = self.shared.backend.log_capture(&handle);
                    if self
                        .transition_with_log_capture(
                            registry,
                            &name,
                            starting,
                            LifecycleState::Failed,
                            TransitionCause::crashed(decision.crash_cause.clone()),
                            crash_log_capture,
                            if decision.plan.is_some() {
                                RunFate::Relaunching
                            } else {
                                RunFate::Terminal
                            },
                        )
                        .is_err()
                    {
                        // The transition persist failed: the write-ahead
                        // record survives for a later reconcile (the reaper's
                        // posture) — but the start is still refused, because
                        // an exited process is never `running`.
                    }
                    // The plan is queued whether or not the row write landed:
                    // the crash is the durable world's truth (the reaper
                    // reconciles toward it), and a restart attempt against a
                    // reconciled row is honest — skipping it on a store hiccup
                    // would strand the policy's promise.
                    if let Some(plan) = decision.plan {
                        // Review round 1 (E3): surfaced, not silent — QUEUED
                        // is not EXECUTED. The next engine-cadence pass runs
                        // this plan with normal backoff; a host that exits
                        // before the next tick (a short-lived `kt agent
                        // start` that returns here) drops it. Say both facts.
                        self.emit_diagnostic(&format!(
                            "{}: restart queued (attempt {}, backoff {}ms) — it runs on the \
                             next engine-cadence pass; a host that exits before that pass \
                             does not restart it",
                            name.as_str(),
                            plan.attempt,
                            plan.delay.as_millis(),
                        ));
                        self.queue_pending_restart(plan);
                    }
                    drop(handle);
                    return Err(EngineError::LaunchFailed {
                        name: name.as_str().to_string(),
                        detail: decision.crash_cause,
                    });
                }
            }
        }

        // (7) starting → running (adapter ready, or a Restart Policy restart).
        let ready_cause = match restart {
            Some((attempt, waited)) => {
                TransitionCause::restarted(attempt, waited.as_millis() as u64)
            }
            None => TransitionCause::AdapterReady,
        };
        // Story 4-2, Task 4: `handle` already exists (spawned above) and
        // carries a live `log_capture` (capture is unconditional, AC-E), but
        // it is not YET in `self.instances.running` (inserted below) — so the default
        // `self.transition(...)`'s `self.instances.running`-based lookup would miss
        // it. Pass the capture explicitly so the `starting → running` line
        // lands in the attributed capture too.
        self.transition_with_log_capture(
            registry,
            &name,
            starting,
            LifecycleState::Running,
            ready_cause,
            self.shared.backend.log_capture(&handle),
            RunFate::Terminal,
        )?;
        // The Run id was minted BEFORE the record commit (story 15-2 — the
        // durable Run identity; see step (6)): each `starting` — operator start
        // OR restart (story 1-6) — still gets a DISTINCT id (AC-B), so a
        // restarted instance opens a NEW Run whose per-run totals never bleed
        // in the previous Run's usage. The ingestion cursor was anchored at the
        // pre-spawn log length (above), so this Run ingests all of its own
        // output.
        // Story 3-4: an `engine-observed` instance holds its listener + a fresh
        // per-Run observed `sequence` minter (built here with the just-minted
        // run_id, so the ordinal resets per Run — the AD-7 Run boundary + the dedup
        // invariant). A `self-reported` instance leaves both `None` (its log-tail
        // drain is unchanged).
        // A fresh Run starts from a ZERO poll-error streak (AI-12): a stale entry
        // from this name's PRIOR handle must never pre-load the new one.
        self.clear_poll_error_streak(&name);
        // Story 18-3: a FRESH OPERATOR start clears the restart-requested
        // streak — the operator's new Run has no recycle chain to pace, and
        // the fresh record's counter is 0, so the first restart-requested
        // relaunch of the new Run computes the delay index
        // `current + streak + 1` = 0 + 0 + 1: the BASE backoff (the durable
        // counter was untouched by the PRIOR chain and is re-seeded at 0 by
        // this fresh record anyway). A POLICY RELAUNCH
        // (`restart: Some(..)`) deliberately KEEPS the streak: the recycle
        // chain continues across its own relaunches, and the growing delay
        // index (`current + streak + 1`, clamped by `BackoffSchedule`) is
        // what bounds the loop's RATE — the cap still arrives, exactly as
        // the reaper's `plan_requested_restart` documents. Clearing here
        // unconditionally would reset the pace every relaunch and strand
        // that contract (the growth machinery could never engage).
        if restart.is_none() {
            self.instances.requested_restart_streaks.remove(&name);
        }
        // Story 19-2: kept for the post-insert `block` evaluation (both move
        // into the `Supervised` below).
        let fence_run_id = run_id.clone();
        let fence_metering_source = metering_source.clone();
        self.instances.running.insert(
            name.clone(),
            Supervised {
                handle,
                run_id,
                metering_source,
                usage_cursor,
                usage_park_attempts: None,
                // Story 14-3 (T3): the stderr sentinel channel's fresh
                // cursor + park (acp-only in practice; zero for the rest).
                stderr_usage_cursor,
                stderr_usage_park_attempts: None,
                // A fresh Run has seen no sentinel lines yet (the gap
                // notice's honest "no lines seen" until one arrives).
                sentinel_lines_seen: false,
                // Story 14-3 (T2): carried beside the handle so the drain
                // cadence gates the stderr channel without a re-read.
                is_acp,
                // Story 12-4: a fresh Run starts with no parked observed events.
                // Story 21-1: this launch's generation (committed with the
                // record above). The breach latch is durable (`run_latches`),
                // keyed by the freshly minted run id, so it resets per Run by
                // construction.
                launch_generation,
                observed_route: observed_route.is_some(),
                // A fresh start's stop attempt has not happened yet.
                stop_unconfirmed: false,
                // A fresh start (operator or restart) spawned this process itself.
                adopted: false,
                // Story 17-4 (review finding 11): the capture posture THIS
                // spawn ran under (resolved above, threaded into the
                // SpawnSpec) — the per-Run fact the metadata-mode unlink
                // consults, so a host's CURRENT mode never deletes another
                // engine's files.
                capture_mode: Some(capture_mode),
                // Story 14-1: the acp transport lives with the handle (a fresh
                // session for this Run; teardown drops with the Supervised).
                acp,
                // Story 18-2: the declared liveness check (resolved in the
                // (2b-liveness) block above) + its FRESH failure window — a
                // new Run grants the agent a whole new window, the restart
                // resets the streak by construction. The reopen counter is
                // fresh per Run too (P6).
                liveness_check,
                liveness_failing_since: None,
                liveness_reopens: 0,
                // Story 18-3: the declared exit-code classes (resolved in
                // the (2b-exit-codes) block above) — the crash classifier's
                // per-Run lens. `None` classifies nothing (byte-identical).
                exit_codes,
                // Story 18-3: the stability anchor — stamped at THIS
                // `starting → running` transition (and at every later
                // `paused → running` resume). The just-committed transition
                // is the anchor; the crash classifier reads it through the
                // state gate (only a crash out of EXACTLY `running`).
                running_since: std::time::Instant::now(),
                // Story 18-4: a fresh Run starts UNPAUSED — the cooperative
                // flag flips only when THIS engine commits a
                // cooperative-pause edge (and re-derives from the record at
                // adoption/re-acquire).
                cooperatively_paused: false,
            },
        );

        // Story 19-2: with `block` configured (or a fence raised above, even if
        // the action changed since — a raised fence must never go unrecorded),
        // run the AD-7 enforcement stage once at Run start, so the breaches the
        // Run-start fence raised above are RECORDED and LATCHED under the new
        // run id (and an instance with
        // no listener surfaces its acts-as-warn diagnostic now, not after the
        // first call). Other actions keep their first-usage-event semantics.
        if run_start_fenced || self.block_configured(registry, &name) {
            self.enforce_budget(registry, &name, &fence_run_id, &fence_metering_source);
        }
        // Story 23-1: the latch (and the launch job's upstream) now ride the
        // Run's own entry; the pending route retires.
        drop(pending_route);
        // Story 21-2: a relaunch keeps the Run and its spent latch, so a
        // `pause` or `stop` the Run had already fired is re-applied here.
        if restart.is_some() && kept_run_id.is_some() {
            self.reapply_latched_actions(registry, &name, &fence_run_id);
        }

        registry.lookup(&name).map_err(registry_to_engine)
    }

    /// The (2b-custody) resolution (story 22-2): read the `provider.*`
    /// leaves, refuse every custody-breaking configuration, resolve and
    /// freeze the origin, validate the real key fail-closed, and seed the
    /// custody cache. Registry reads and the cache seed are its only
    /// effects — every refusal precedes any state change.
    fn custody_start(
        &self,
        registry: &Registry,
        name: &InstanceName,
        effective: &crate::domain::EffectiveConfig,
        metering_source: &str,
        launch: &adapter::StartLaunch,
        run_id: &RunId,
    ) -> Result<CustodyStart, EngineError> {
        use crate::domain::config::{
            PROVIDER_API_KEY_KEY, PROVIDER_CUSTODY_KEY, PROVIDER_ISOLATE_HOME_KEY,
        };
        let refuse = |detail: String| EngineError::Custody {
            name: name.as_str().to_string(),
            detail,
        };
        // The held key, when the operator named one. The write path already
        // refused a non-`secret:NAME` value, so an effective leaf that is
        // not a reference means a hand-edited layer: treated as no held key
        // (the honest reason surfaces at the listing).
        let provider_ref = effective
            .value(PROVIDER_API_KEY_KEY)
            .and_then(toml::Value::as_str)
            .and_then(crate::domain::config::secret_name)
            .map(str::to_string);
        if provider_ref.is_none() && metering_source == "engine-observed" {
            return Err(refuse(
                "this agent meters through Hekma's proxy, so Hekma must hold its provider \
                 key: set 'provider.api_key' to a secret:NAME reference, or switch the \
                 adapter's metering source to self-reported"
                    .to_string(),
            ));
        }
        let custody_on = provider_ref.is_some()
            && effective
                .value(PROVIDER_CUSTODY_KEY)
                .and_then(toml::Value::as_str)
                != Some("off");
        let Some(key_name) = provider_ref else {
            return Ok(CustodyStart::Off {
                reason: "no-held-key",
                key_ref: None,
            });
        };
        let key_ref = format!("secret:{key_name}");
        if !custody_on {
            return Ok(CustodyStart::Off {
                reason: "opted-out",
                key_ref: Some(key_ref),
            });
        }

        // The second-delivery refusals: the custodied key is delivered
        // ONCE, by Hekma, or not at all. Values are inspected, not just
        // references — a pass-through naming a listed provider variable is
        // caught by its NAME whatever its value carries.
        for (leaf, value) in effective.iter() {
            if leaf == PROVIDER_API_KEY_KEY {
                continue;
            }
            if let toml::Value::String(text) = &value.value {
                if crate::domain::config::secret_name(text) == Some(key_name.as_str()) {
                    return Err(refuse(format!(
                        "this agent would receive the provider key twice: 'provider.api_key' \
                         and '{leaf}'. Remove the other delivery — under key custody Hekma \
                         holds the key and the agent receives a Run Key"
                    )));
                }
            }
            if let Some(var) = crate::domain::config::pass_through_tail(leaf) {
                if crate::domain::config::is_provider_env_var(var) {
                    return Err(refuse(format!(
                        "'agent.{var}' names a provider credential variable. Remove it and \
                         set 'provider.api_key' to the secret reference instead"
                    )));
                }
            }
        }
        for var in launch.env.keys() {
            if crate::domain::config::is_provider_env_var(var) {
                return Err(refuse(format!(
                    "this agent would receive the provider key twice: 'provider.api_key' and \
                     the launch environment's {var}. Remove the other delivery — under key \
                     custody Hekma holds the key and the agent receives a Run Key"
                )));
            }
        }

        // The origin: declared beside the key, else the built-in provider
        // entry matching the configured upstream, else a typed refusal. A
        // KEPT Run's frozen origin survives verbatim (an edited
        // configuration changes nothing).
        let declared = registry
            .custody_pin(&key_name)
            .map_err(|e| secret_to_engine(name, e))?;
        let frozen = registry
            .run_custody(run_id)
            .map_err(registry_to_engine)?
            .filter(|row| row.state == "on")
            .and_then(|row| row.origin);
        let upstream = effective
            .value(crate::domain::METERING_UPSTREAM_BASE_URL_KEY)
            .and_then(toml::Value::as_str)
            .map(str::to_string);
        let resolved = crate::domain::custody::resolve_origin(
            &key_name,
            &key_ref,
            declared.as_ref(),
            upstream.as_deref(),
            frozen.as_deref(),
        )
        .map_err(|e| refuse(e.to_string()))?;

        // The real key resolves fail-closed — an unresolvable reference
        // refuses the start — and lands ONLY in the in-memory custody
        // cache; the per-launch secrets map gets the Run Key instead
        // (the replacement below the resolve_secrets call).
        let held = registry
            .require_secret(&key_name)
            .map_err(|e| secret_to_engine(name, e))?;
        if let Some(cache) = &self.custody_cache {
            cache.seed(&key_name, held, declared.clone());
        }

        let isolate_home = effective
            .value(PROVIDER_ISOLATE_HOME_KEY)
            .and_then(toml::Value::as_str)
            == Some("on");
        if resolved.insecure_http {
            let http_notice = format!(
                "{}: key custody is using explicit allow_insecure_http = true for private-network \
                 HTTP origin '{}' (secret '{}')",
                name.as_str(),
                resolved.origin,
                resolved.name,
            );
            self.emit_diagnostic(&http_notice);
        }
        Ok(CustodyStart::On {
            key_ref: resolved.key_ref,
            origin: resolved.origin,
            isolate_home,
            insecure_http: resolved.insecure_http,
        })
    }

    /// The shared Metering Proxy route for an `engine-observed` instance
    /// (story 23-1), or `Ok(None)` for a `self-reported` instance (whose start
    /// path is unchanged): `(<proxy url>/_hekma/runs/<run id>, <upstream>)`.
    /// Runs at `starting`, BEFORE any persisted state change, so a failure
    /// rejects the start cleanly. Refused (typed, traffic-free) when the
    /// upstream is not configured or this engine runs no metering proxy.
    pub(super) fn observed_route(
        &self,
        name: &InstanceName,
        metering_source: &str,
        effective: &crate::domain::EffectiveConfig,
        run_id: &RunId,
    ) -> Result<Option<(String, String)>, EngineError> {
        if metering_source != "engine-observed" {
            return Ok(None);
        }
        let upstream = config::resolve_upstream_base_url(effective).ok_or_else(|| {
            EngineError::ObservedMetering {
                name: name.as_str().to_string(),
                detail: format!(
                    "no upstream provider URL configured; set `{}` to the agent's real \
                     OpenAI-compatible endpoint",
                    crate::domain::METERING_UPSTREAM_BASE_URL_KEY
                ),
            }
        })?;
        crate::domain::runs::bindings::validate_upstream("metering.upstream_base_url", &upstream)
            .map_err(|err| EngineError::ObservedMetering {
            name: name.as_str().to_string(),
            detail: err.to_string(),
        })?;
        let proxy = self
            .proxy_url
            .as_deref()
            .ok_or_else(|| EngineError::ObservedMetering {
                name: name.as_str().to_string(),
                detail: "the metering proxy is not running, so an engine-observed agent \
                     cannot start: start the Service Host (`hekma serve`), or free the metering \
                     proxy port and restart it"
                    .to_string(),
            })?;
        Ok(Some((
            format!("{proxy}/_hekma/runs/{}", run_id.as_str()),
            upstream.to_string(),
        )))
    }

    /// Watch a freshly spawned process for [`READINESS_WINDOW`]. Returns
    /// `Some(exit_code)` if the process died within the window (a launch failure,
    /// AC2 — the inner `Option<i32>` is the OS exit code, `None` if killed by a
    /// signal with no code), or `None` if it stayed alive the whole window
    /// (ready). Reaps on exit (no zombie).
    fn watch_startup(&self, handle: &mut proc::ProcHandle) -> Option<Option<i32>> {
        let deadline = std::time::Instant::now() + STARTUP_SURVIVAL_WINDOW;
        loop {
            match self.shared.backend.poll(handle) {
                Ok(ProcessStatus::Exited { code }) => return Some(code),
                Ok(ProcessStatus::Alive) => {}
                // A poll error during startup is treated as still-alive; the next
                // stop/poll will surface a real problem. Don't fail the start on a
                // transient poll hiccup.
                Err(_) => {}
            }
            if std::time::Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(READINESS_POLL);
        }
    }
}

/// A published pending Run route (story 23-1), retired when dropped: on the
/// success path once the Run's own entry carries the route, and on every
/// failure return between publishing it and that point.
struct PendingRouteGuard {
    publisher: std::sync::Arc<crate::domain::runs::snapshot::SnapshotPublisher>,
    run: RunId,
}

impl PendingRouteGuard {
    fn publish(
        publisher: &std::sync::Arc<crate::domain::runs::snapshot::SnapshotPublisher>,
        run: RunId,
        upstream: std::sync::Arc<str>,
        start_fence: u8,
    ) -> Self {
        publisher.publish_pending_route(run.clone(), Some((upstream, start_fence)));
        Self {
            publisher: std::sync::Arc::clone(publisher),
            run,
        }
    }
}

impl Drop for PendingRouteGuard {
    fn drop(&mut self) {
        self.publisher.publish_pending_route(self.run.clone(), None);
    }
}
