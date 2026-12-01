+++
id = "int-a7d8p2"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-49: Runs as first-class entities"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-49: Runs as first-class entities/#bc4ba7eb"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac161: FR-49: Runs as first-class entities — The Engine records every Run with a stable run id, a Control Depth, labels, budgets and a Run Status, whether or not Hekma started its process.
ac162: FR-49: Starting a supervised Agent Instance creates a Run at depth supervised; one process may host many Runs. A child Run opened inside a supervised process (FR-43) is at most announced: its verbs act on its own calls, never on the shar... (line 546)
ac163: FR-49: A supervised Agent Instance whose model traffic does not pass through the Metering Proxy (Metering Source self-reported, e.g. Hermes, FR-28) shows as supervised (no wire): its usage comes from its Adapter's reports, every wire-onl... (line 547)
ac164: FR-49: Each verb behaves per Control Depth as the table below states; a cell marked *fails fast* returns an error naming the depth, and a *qualified* cell succeeds with a visible qualifier (the FR-7 honesty rule). Every cell is covered b... (line 548)
ac165: FR-49: A supervised Run's Run Status follows its Lifecycle State: starting, running and stopping show active; paused shows held; stopped shows ended; failed shows ended with an Anomaly unless the Restart Policy relaunches it. A relaunch ... (line 561)
ac166: FR-49: Ended Runs are kept for a configurable retention window, then compacted into rollups that keep usage totals and labels. [ASSUMPTION: retention default.] (line 562)
ac167: FR-49: A Run's Control Depth can change during its life (e.g. discovered on the wire, then announced under the same identity, or key custody turned on); it keeps its run id, and each change is an event. Verbs and Breach Actions then foll... (line 564)
ac168: FR-49: Labels are key=value pairs, each recording its source: bound (by the Operator or Host — through Agent Instance configuration, which supervised Runs inherit, a Run Key, a Metering Proxy endpoint, or an Operator-only label verb an... (line 565)
ac169: FR-49: A flow moved to a different runtime keeps its bound labels (the same Run Key, endpoint or instance configuration), and with them its Policies, dashboards and alerts. (line 566)
ac170: FR-49: Runs are flat by default. A Run may name a parent Run on the same Node: its usage counts on itself and rolls up to every ancestor, every ancestor's ceilings apply, and a breach executes the Breach Action of the level whose ceiling... (line 567)
ac171: FR-49: No Run is stopped, expired or deprioritized for running long; only a Policy or a verb acts on a Run. (line 568)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 543)
