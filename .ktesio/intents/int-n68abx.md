+++
id = "int-n68abx"
kind = "intent"
title = "Pin the kept-on-pause upgrade's fail-closed refusals and the Selector's snapshot-first reads"
created = "2026-12-01"
paths = ["crates/hekma-engine/src/store/runs_sqlite/tests.rs", "crates/hekma-engine/src/domain/registry_policy_tests.rs", "crates/hekma-engine/src/domain/runs/keys_tests.rs"]
tags = ["coverage"]
+++

Problem: three production behaviours under crates/hekma-engine had no test
of their own. (1) The v15 migration step (store/runs_sqlite.rs, migrate_v15)
builds the kept-on-pause upgrade's pending list through the REAL instance
layer: a config.toml that cannot be read or parsed contributes no key and the
instance is listed exactly like one whose config is missing, while a MALFORMED
value is PRESENT (not pending). (2) The upgrade's finish
(domain/registry_policy.rs, finish_breach_default_upgrade through
upgrade_write_pause) meets a second refusal before any write when the config
parses but a scalar sits where the key's parent table must go: set_dotted
refuses, the row is closed unwritten with the conflict named in the open
note, and the event carries config_written = false. (3) The SSE Selector
filter's two snapshot-first reads (domain/registry.rs, event_subject_run and
run_current_labels): a Transition's subject is the snapshot's live owner and a
snapshotted Run's labels come from the published snapshot; neither read falls
through to the store for a Run the snapshot already lists.

Acceptance checks:
ac1: `cargo test -p hekma-engine --lib the_v15_step_lists_an_instance_whose_config_cannot_be_read_or_parsed_as_pending` passes — five registered instances (missing, explicit, unreadable, unparseable and malformed config) migrate through the v15 step and exactly missing, unparseable and unreadable are pending; a malformed VALUE is present.
ac2: `cargo test -p hekma-engine --lib a_pending_instance_whose_config_cannot_host_the_key_is_closed_unwritten_and_its_file_is_left_alone` passes — a pending instance whose config is `budget = 1` keeps its file byte-identical through the upgrade, the open note names the requested key and the conflicting ancestor and says the instance stays on pause, and the BreachDefaultUpgraded event says nothing was written.
ac3: `cargo test -p hekma-engine --lib the_selector_reads_answer_from_the_published_snapshot_before_the_store` passes — with the store's copy of the owner Run removed out of band and a label published ahead of the store, a Transition's subject answers from the snapshot's owners map and the Run's labels from the snapshot.

Scope: tests only — crates/hekma-engine/src/store/runs_sqlite/tests.rs,
crates/hekma-engine/src/domain/registry_policy_tests.rs and
crates/hekma-engine/src/domain/runs/keys_tests.rs (mod tests). No production
change.
