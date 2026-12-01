+++
id = "int-ykv4k5"
kind = "intent"
title = "Pin the policy clear arms, the delete dry run, the default-delete refusal, the registry's open notes and the..."
created = "2026-11-30"
paths = ["crates/hekma-engine/src/domain/registry_policy_tests.rs", "crates/hekma-engine/src/domain/registry.rs"]
tags = ["coverage"]
+++

...kept-on-pause upgrade refusals

Problem: nine production arms in the Policy registry and the engine's registry had no test that owned them with its own assert. In `registry_policy.rs`, the seven `--clear` arms of a Policy change (six of them un-hit), the delete dry run's fallback count under the set without the Policy, the default-Policy delete guard, and — in `upgrade_write_pause` — a malformed pending config's parse refusal and a held config lock's refusal after the wait window all stayed green when their arm was swapped or dropped. In `registry.rs`, the open note for a defaultless Policy set (on the writer open and on the read-only open), the subject-less `Policy` and `BreachDefaultUpgraded` events, the memory-dir ensure that fails after the row commits, and an unreadable legacy log's note beside its readable sibling's import had the same gap.

Acceptance checks:
ac1: `cargo test -p hekma-engine --lib every_clear_field_clears_its_own_limit_and_leaves_the_others_set` passes — each of the seven `--clear` fields clears its own limit and leaves the other six set; a change clearing all seven at once yields `PolicyLimits::default()`.
ac2: `cargo test -p hekma-engine --lib the_delete_dry_run_counts_the_fallbacks_under_the_set_without_the_policy` passes — creating `kid`, the only Policy pausing the Announced-depth child, resolves it as a fallback, (matched 2, fallbacks 1); the delete dry run resolves against the set WITH `kid` gone and nothing else pausing the child, (2, 0); once a sibling `kid2` pauses it, the dry run counts (2, 1); and the real delete agrees with the dry run.
ac3: `cargo test -p hekma-engine --lib deleting_the_default_policy_is_refused_before_any_write` passes — deleting the default Policy is refused as `PolicyDefault { what: "cannot be deleted — change it instead" }` and the row is untouched.
ac4: `cargo test -p hekma-engine --lib both_opens_surface_a_defaultless_policy_set_as_an_open_note` passes — with the default Policy row removed by direct SQL, both a writer reopen and a read-only open carry the degrade note in `take_open_notes()`.
ac5: `cargo test -p hekma-engine --lib policy_and_breach_default_upgrade_events_name_no_subject_run` passes — `event_subject_run` answers `None` for `EngineEvent::Policy` and `EngineEvent::BreachDefaultUpgraded`.
ac6: `cargo test -p hekma-engine --lib a_file_at_the_managed_memory_dir_path_fails_after_the_row_commits` passes — a FILE at the managed memory dir passes the symlink refusal, the row commits, `MemoryBackingRowCommittedDirFailed` names the instance, the path and a non-empty detail, `memory_status` reports `Filesystem`, and the planted file stays.
ac7: `cargo test -p hekma-engine --lib a_legacy_log_that_cannot_be_read_is_named_in_a_note_and_its_sibling_still_imports` passes — a DIRECTORY at `logs/breaches.log` yields ONE note ("the upgrade could not read … its records were not imported"), `breach_events` is empty, two transitions import from the readable sibling, and the directory stays.
ac8: `cargo test -p hekma-engine --lib an_upgrade_of_a_pending_instance_with_a_malformed_config_closes_unwritten_with_the_parse_failure` passes — a pending instance whose config is malformed closes unwritten: the open note carries the parse failure naming `config.toml` (never a lock failure), the event says `config_written` is false, the instance stays on Pause through its marker, and the malformed file is left as found.
ac9: `cargo test -p hekma-engine --lib an_upgrade_refused_by_a_held_config_lock_closes_unwritten_after_the_wait_window` passes — an upgrade refused by a config lock held through the wait window closes unwritten after waiting at least half the busy-timeout budget, the note names the timed-out lock, the event says `config_written` is false, the instance stays on Pause, and no config is written.

Scope: tests only, `crates/hekma-engine/src/domain/registry_policy_tests.rs` and `crates/hekma-engine/src/domain/registry.rs`. No production change.
