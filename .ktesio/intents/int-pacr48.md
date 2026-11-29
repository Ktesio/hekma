+++
id = "int-pacr48"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-49: Runs as first-class entities"
created = "2026-11-29"
supersedes = ["int-q8bqc4"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: Starting a supervised Agent Instance creates a Run at depth `supervised`; one process may host many Runs. A child Run opened inside a supervised process (FR-43) is at most `announced`: its verbs act on its own calls, never on the shared process; where that process has no wire path, a child-level `pause`, `stop` or `block` and the matching Breach Actions fail fast or are refused, naming the Metering Source. (line 546)
ac2: A supervised Agent Instance whose model traffic does not pass through the Metering Proxy (Metering Source `self-reported`, e.g. Hermes, FR-28) shows as `supervised (no wire)`: its usage comes from its Adapter's reports, every wire-only cell below fails fast naming the Metering Source, and `block` set directly on it is refused at configuration (one inherited from a Policy follows FR-60's fallback). Turning on key custody (FR-53) routes its traffic through the Metering Proxy and makes it fully `supervised`. *(Ruled by Islam 2026-10-30.)* (line 547)
ac3: Each verb behaves per Control Depth as the table below states; a cell marked *fails fast* returns an error naming the depth, and a *qualified* cell succeeds with a visible qualifier (the FR-7 honesty rule). Every cell is covered by a conformance test. (line 548)
ac4: A supervised Run's Run Status follows its Lifecycle State: `starting`, `running` and `stopping` show `active`; `paused` shows `held`; `stopped` shows `ended`; `failed` shows `ended` with an Anomaly unless the Restart Policy relaunches it. A relaunch continues the same Run, so per-run budgets do not reset; only an Operator or Host `start` opens a new Run. (line 561)
ac5: Ended Runs are kept for a configurable retention window, then compacted into rollups that keep usage totals and labels. `[ASSUMPTION: retention default.]` (line 562)
ac6: A Run's Control Depth can change during its life (e.g. discovered on the wire, then announced under the same identity, or key custody turned on); it keeps its run id, and each change is an event. Verbs and Breach Actions then follow the cell for the new depth: a configured Breach Action the new depth cannot execute raises an Anomaly and acts as `warn` until the Run regains a depth that supports it, and a latched Breach Action stays latched across the change. (line 564)
ac7: Labels are `key=value` pairs, each recording its source: bound (by the Operator or Host — through Agent Instance configuration, which supervised Runs inherit, a Run Key, a Metering Proxy endpoint, or an Operator-only label verb and Control API call) or Caller (set at announcement or in identity headers). A Caller cannot set a key that is already bound. Only bound labels select Policies (FR-60); any label groups, filters and dimensions telemetry, and `--selector` on listings and verbs matches both. `hekma ps --json` shows each label's source. (line 565)
ac8: A flow moved to a different runtime keeps its bound labels (the same Run Key, endpoint or instance configuration), and with them its Policies, dashboards and alerts. (line 566)
ac9: Runs are flat by default. A Run may name a parent Run on the same Node: its usage counts on itself and rolls up to every ancestor, every ancestor's ceilings apply, and a breach executes the Breach Action of the level whose ceiling broke over the Runs beneath it. A verb on a child never acts on its parent; a verb on a parent reaches its children only through an explicit Selector or flag — except that `stop` or `pause` on the Run that owns a supervised process stops or pauses the child Runs inside that process with it, each recording the cause (`parent-stopped`, `parent-paused`). A parent that ends does not end its children, except those inside its own supervised process; other children keep rolling up to it, and its ceilings keep binding them until its last child ends. Naming a parent that does not exist, is on another Node, or would form a cycle is refused with a typed error naming the cause. Nesting is capped at 8 levels. `[ASSUMPTION: same-Node parents only; 8-level cap.]` (line 567)
ac10: No Run is stopped, expired or deprioritized for running long; only a Policy or a verb acts on a Run. (line 568)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
