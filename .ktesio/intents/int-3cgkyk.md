+++
id = "int-3cgkyk"
kind = "intent"
title = "Deferred: AD-18 Steps 2–4 (named scopes with the debt ratchet, the StoreGate splits, SupervisorShared/Ins..."
created = "2026-12-03"
supersedes = ["int-nfspaf"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@AD-18 Steps 2–4 (named scopes with the ... 7f029b30#0fdf5ee5"
+++

source_spec: spec-24-4-scale-substrate-and-the-run-scale-benchmark.md (Phase 4) summary: AD-18 Steps 2–4 (named scopes with the debt ratchet, the StoreGate splits, SupervisorShared/InstanceState) and Step 1's full 25-instance adversarial fixture are not built yet. Step 0 landed in phase 4a. Step 1's TimedMutex and the tightened 6 s isolation bound landed in phase 4b, where the instrument showed a stuck send holding both engine locks for its whole bound. evidence: crates/hekma-engine/src/engine.rs (bare .lock() sites). Trigger: phase 4 of the story. resolved-in-part by story 24-4 (2026-12-01): #451 built Step 2 (named lock scopes and the check_ad17_debt.py ratchet, debt paid to zero), the store gate as a closure (RegistryCell::gate), the remove split off the registry lock, SupervisorShared, and the first half of Step 4b (InstanceState). Step 3's other single-file splits (set_config, register_with_adapter, effective_config, resolve_secrets, the snapshot write) were not taken by the plan's abort rule: they wait on a per-instance lock (Step 5). Remaining: the Step 4b receiver change ((&SupervisorShared, &RegistryGuard, &mut InstanceState) instead of &mut self), Step 5, and Step 1's full 25-instance adversarial fixture. Trigger: the next AD-18 slice.

Deferred from: From spec-24-4 (scale substrate) — phase 1 build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 5f886e023621
