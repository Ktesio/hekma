# Done work carried over from BMAD

Each line is an intent the BMAD tracker (`_bmad-output/implementation-artifacts/sprint-status.yaml`) or its own spec marked done before
the move to Ktesio Build. Its chore commit cites the intent's checks, and the commit's check
re-reads that status line, so the claim rests on the record BMAD kept, not on a new test run.

- int-96ws20 Story 6.5: Validate the contract against opencode on paper — done per the BMAD tracker: `grep -Eq '^ +6-5-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-eykrdm Skip-note visibility: uncaptured stderr notes for the real-agent smokes (fd-2 direct write) — done per its spec's status: `grep -Eiq "^status: *['\"]?done" _bmad-output/implementation-artifacts/spec-16-1-skip-note-visibility.md`
- int-ph8v22 Story 7.2: Subscribe to engine events with stable schemas — done per the BMAD tracker: `grep -Eq '^ +7-2-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-da4cy1 Story 18.2: Liveness and the unresponsive failure — done per the BMAD tracker: `grep -Eq '^ +18-2-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-7djgrk Story 6.4: Prove any adapter with the conformance test-kit — done per the BMAD tracker: `grep -Eq '^ +6-4-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-acs3tf `hekma serve` — the long-running host — done per its spec's status: `grep -Eiq "^status: *['\"]?done" _bmad-output/implementation-artifacts/spec-17-2-hekma-serve-the-long-running-host.md`
- int-ypnykq One data-path owner: the CLI routes through a local Service Host — done per its spec's status: `grep -Eiq "^status: *['\"]?done" _bmad-output/implementation-artifacts/spec-21-4-one-data-path-owner.md`
- int-hbpgd1 Story 3.5: Read usage and cost honestly, per instance and Fleet-wide — done per the BMAD tracker: `grep -Eq '^ +3-5-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-gctn9q Story 10.3: Event-bus resync helper + ratified subscriber-active budget — done per the BMAD tracker: `grep -Eq '^ +10-3-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-2xe0mp Story 13.2: Renegotiate the contract on the legacy start fallback (epic-6 retro B1) — done per the BMAD tracker: `grep -Eq '^ +13-2-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-ejn4wm Story 5.2: Delegate to native memory with an explicit boundary — done per the BMAD tracker: `grep -Eq '^ +5-2-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-kb7rxd Story 21.1: The store writer and Run-scale storage (AD-27, NFR-4) — done per the BMAD tracker: `grep -Eq '^ +21-1-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-b7tvn6 Story 13.3: Supervisor module boundary — the split study (epic-11 F-agg2, AD-18 carried debt) — done per the BMAD tracker: `grep -Eq '^ +13-3-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-gd0qm6 Story 2.2: Map unified config to each agent's native mechanism — done per the BMAD tracker: `grep -Eq '^ +2-2-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-qcfq8d 5.1: Attach a managed filesystem Memory Backing — done per its spec's status: `grep -Eiq "^status: *['\"]?done" _bmad-output/implementation-artifacts/5-1-attach-a-managed-filesystem-memory-backing.md`
- int-j9kddp Story 12.2: Streaming usage parse (AI-47b) — done per the BMAD tracker: `grep -Eq '^ +12-2-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-ey16j9 Runs as first-class entities — done per its spec's status: `grep -Eiq "^status: *['\"]?done" _bmad-output/implementation-artifacts/spec-21-2-runs-as-first-class-entities.md`
- int-pq20x3 Story 14.3: ACP usage acquisition — tiered, honest (D2, AMENDED: metering is critical) — done per the BMAD tracker: `grep -Eq '^ +14-3-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-k7tmz5 ACP 100%: real-agent verification for OpenCode + Hermes under the acp kind — done per its spec's status: `grep -Eiq "^status: *['\"]?done" _bmad-output/implementation-artifacts/spec-15-1-acp-real-agent-verification-opencode-hermes.md`
- int-yvtvcm Story 7.3: Embed clean — no TTY, no prompts, blocking facade — done per the BMAD tracker: `grep -Eq '^ +7-3-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-v9zzpe 1.3: Bring any simple agent via a manifest adapter — done per its spec's status: `grep -Eiq "^status: *['\"]?done" _bmad-output/implementation-artifacts/1-3-bring-any-simple-agent-via-a-manifest-adapter.md`
- int-3gc8tx Story 21.9: Bound labels — `hekma label` (FR-49, FR-60, AD-20, AD-25) — done per the BMAD tracker: `grep -Eq '^ +21-9-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-1p8pj8 Detached continuation: run persistence, honest logs between commands, paused-stray handling, supervision in... — done per its spec's status: `grep -Eiq "^status: *['\"]?done" _bmad-output/implementation-artifacts/spec-15-2-detached-continuation.md`
- int-d9basy Story 14.2: Sessions across lifetimes (D4) — done per the BMAD tracker: `grep -Eq '^ +14-2-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-cjqf2t 5.2: Delegate to native memory with an explicit boundary — done per its spec's status: `grep -Eiq "^status: *['\"]?done" _bmad-output/implementation-artifacts/5-2-delegate-to-native-memory-with-an-explicit-boundary.md`
- int-nmbtgv Memory attach/detach × start atomicity: durable-store transactions closing the cross-process windows — done per the BMAD tracker: `grep -Eq '^ +15-6-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-8wfw72 11-4 Docs & process batch — engineering patterns, contributor notes, CLI diagnostic/list polish — done per its spec's status: `grep -Eiq "^status: *['\"]?done" _bmad-output/implementation-artifacts/spec-11-4-docs-and-process-batch.md`
- int-tf93j9 record_transition-after-commit: compensate the starting state on event-append failure — done per its spec's status: `grep -Eiq "^status: *['\"]?done" _bmad-output/implementation-artifacts/spec-16-3-transition-append-compensation.md`
- int-fvq9g4 Story 17.1: Host-mode spec — the shim crate and the lock model (D1, D2; spec stage, AI-58) — done per the BMAD tracker: `grep -Eq '^ +17-1-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-m4fhfn Story 11.1: Engine robustness batch — done per the BMAD tracker: `grep -Eq '^ +11-1-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-9gj2h6 Story 6.3: Govern and interact with Hermes end-to-end (UJ-1 for real) — done per the BMAD tracker: `grep -Eq '^ +6-3-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-w6te1w Export for ephemeral hosts — the outbox and log capture modes — done per its spec's status: `grep -Eiq "^status: *['\"]?done" _bmad-output/implementation-artifacts/spec-17-4-export-for-ephemeral-hosts-outbox-and-log-capture-modes.md`
- int-f7k161 Story 18.4: Cooperative pause commands and the drain verb — done per the BMAD tracker: `grep -Eq '^ +18-4-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-zyeem9 Perf-budgets baseline trend tracking (committed baseline, ratchet deltas, documented updates) — done per the BMAD tracker: `grep -Eq '^ +15-5-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-4jr7r8 Prove any adapter with the conformance test-kit — done per its spec's status: `grep -Eiq "^status: *['\"]?done" _bmad-output/implementation-artifacts/spec-6-4-prove-any-adapter-with-the-conformance-test-kit.md`
- int-tyfadf Story 21.4: One data-path owner — the CLI routes through a local Service Host (FR-41, AD-20) — done per the BMAD tracker: `grep -Eq '^ +21-4-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-tgzx00 Story 1.4: Start and stop any registered agent identically on all three OSes — done per the BMAD tracker: `grep -Eq '^ +1-4-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-d9s8ak Story 3.4: Observe usage when the agent can't report it — done per the BMAD tracker: `grep -Eq '^ +3-4-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-1ymd6f Story 9.3: Reconcile the stale architecture and skill-manager docs (architect-owned) — done per the BMAD tracker: `grep -Eq '^ +9-3-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-7pys50 Story 4.2: Attach to live output and read retained logs — done per the BMAD tracker: `grep -Eq '^ +4-2-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-7tnecp Story 19.2: The wire fence — a `block` Breach Action (D4, AD-7 amendment) — done per the BMAD tracker: `grep -Eq '^ +19-2-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-h6nfkw Control API v0 — the host's local HTTP/JSON surface — done per its spec's status: `grep -Eiq "^status: *['\"]?done" _bmad-output/implementation-artifacts/spec-17-3-control-api-v0.md`
- int-eq1004 Story 21.3: Policies, the default Policy and the `warn` default (FR-60, FR-21, AD-7, AD-25) — done per the BMAD tracker: `grep -Eq '^ +21-3-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-2rjhc2 Story 20.1: OTLP telemetry export (FR-46, AD-21) — done per the BMAD tracker: `grep -Eq '^ +20-1-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-beqt2d Story 2.4: Keep secrets out of everything — done per the BMAD tracker: `grep -Eq '^ +2-4-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-t40rkd Story 1.3: Bring any simple agent via a manifest adapter — done per the BMAD tracker: `grep -Eq '^ +1-3-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-7bn461 Story 4.3: Script against stable JSON and exit codes — done per the BMAD tracker: `grep -Eq '^ +4-3-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-fx596z Story 3.1: Meter self-reported usage into one durable ledger — done per the BMAD tracker: `grep -Eq '^ +3-1-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-xvcmdb Story 3.3: Turn a $/1M rate into an enforced dollar cap — done per the BMAD tracker: `grep -Eq '^ +3-3-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-mn1je3 Story 21.5: `hekma ps` and Run listing (FR-50) — done per the BMAD tracker: `grep -Eq '^ +21-5-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-09071y Story 14.6: Cached tokens across the metering pipeline (D8, ACP-independent — FOUNDATION) — done per the BMAD tracker: `grep -Eq '^ +14-6-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-7qtxeq 11-1 Engine robustness batch — 11 honest-diagnostic and correctness fixes — done per its spec's status: `grep -Eiq "^status: *['\"]?done" _bmad-output/implementation-artifacts/spec-11-1-engine-robustness-batch.md`
- int-pjbkam Story 1.1: Restructure into the five-crate workspace without breaking the shipping CLI — done per the BMAD tracker: `grep -Eq '^ +1-1-[a-z0-9-]+: +done' _bmad-output/implementation-artifacts/sprint-status.yaml`
- int-7dryf2 Host-mode spec — the shim crate and the lock model (serve-shape measurement + bounded-options proposal) — done per its spec's status: `grep -Eiq "^status: *['\"]?done" _bmad-output/implementation-artifacts/spec-17-1-host-mode-spec-the-shim-crate-and-the-lock-model.md`
