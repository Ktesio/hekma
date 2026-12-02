+++
id = "dec-aq75z7"
kind = "decision"
title = "usage_update and budget_breach carry depth, Policy names and labels on /v0/events and the outbox: documented; Caller..."
created = "2026-12-01"
paths = ["crates/hekma-engine/src/domain/usage.rs", "crates/hekma-engine/src/domain/event.rs", "docs/control-api.md"]
tags = ["docs-port-findings"]
+++

...labels on events left as an open question

Finding: the `control_depth`, `policy`/`policies` and `labels` fields on `usage_update` and `budget_breach` reach `/v0/events` and the export outbox, Caller labels included, while the docs described them only as exporter inputs. Was exposing them there ruled?

What the records say:
- Depth and Policy names: ruled. The 2026-10-30 AD-14 amendment says events that carry Run data also carry the Run's Control Depth, the Policy names that supplied its limits and its bound labels, so the exporter derives every attribute from events. Events are one schema for every consumer, so the fields are on `/v0/events` and in the outbox by that ruling. Documented now (docs/control-api.md, "Run context on usage_update and budget_breach"; docs/telemetry.md).
- Labels: the AD-14 ruling names BOUND labels. Spec 24-5 built `labels` as the Run's labels, bound AND Caller, on the orchestrator's recommendation (its item 3, "both sources", so allow-listed Caller-labelled Runs stay visible); its item 1, the event-schema change, is marked as going to Islam, and no ruling by him is recorded in the spec or the decisions. The `run` event's `labels` stay bound-only (`bound_only` in `domain/runs/ops.rs`), so the two event families disagree.

Not decided here. Documented as it is: both label kinds are on usage and breach events, on `/v0/events` and in the outbox, and the `run` event carries bound labels only. Open question for Islam: should Caller labels (client-supplied strings) ride usage and breach events on the stream and outbox, or only bound ones? "Bound only" would mean dropping Caller labels from `labels` on both events and either losing Caller values as metric attributes or adding a registry join in the exporter.
