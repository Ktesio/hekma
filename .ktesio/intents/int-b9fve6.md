+++
id = "int-b9fve6"
kind = "intent"
title = "Pin the credential refusal arms, the pre-lock policy refusal and the Caller's gate"
created = "2026-11-30"
paths = ["crates/hekma-engine/src/engine.rs", "crates/hekma-engine/src/domain/runs/keys_tests.rs"]
tags = ["coverage"]
+++

Problem: nine refusal and gate arms across the engine's credential routes and the key jobs had no test that owned them with its own assert. In the engine, a presentation that is not token-shaped, a refresh credential revoked since issuance, an active Run Key on the refresh route, a Policy change naming no Policy (the dry run and the real one, while the supervisor mutex is held elsewhere), a traded refresh credential presented again, and the blocking facade's `select_run_summaries` all stayed green when their arm was swapped or dropped. At the job level, a Caller closing a Run that does not exist, a credential revoked between the exposure pre-filter and its job, and `caller_check` called as a non-Caller had the same gap.

Acceptance checks:
ac1: `cargo test -p hekma-engine --lib a_presentation_that_is_not_token_shaped_is_unknown` passes — five presentations that miss the token shape (empty, one short, lower-cased, bearer-prefixed, leading-space) each read `Unknown` through the blocking facade's `credential_state`.
ac2: `cargo test -p hekma-engine --lib a_revoked_refresh_credential_is_refused_as_revoked_before_any_job` passes — a refresh credential revoked since issuance reads `Revoked` on the credential reader, the refresh route refuses it as `CredentialRevoked`, and the writer's job counter does not move.
ac3: `cargo test -p hekma-engine --lib an_active_run_key_on_the_refresh_route_is_unknown_and_costs_no_job` passes — an active Run Key on the refresh route is refused as `CredentialUnknown` with no writer job, stays honoured, and its Run's refresh credential still rotates once afterwards.
ac4: `cargo test -p hekma-engine --lib a_policy_change_naming_no_policy_is_refused_before_the_supervisor_lock` passes — a change naming no Policy answers `PolicyNotFound` by name for the dry run and the real one with no writer job, and is answered while another thread holds the supervisor mutex.
ac5: `cargo test -p hekma-engine --lib a_traded_refresh_credential_presented_again_is_reuse_and_disarms_its_run` passes — a traded refresh credential reads `Used` (Refresh), is refused as `CredentialRevoked` — never unknown — when presented again, and the reuse response revokes the Run's live pair.
ac6: `cargo test -p hekma-engine --lib the_blocking_select_run_summaries_is_the_async_selectors_twin` passes — the blocking facade answers the matched Run as its listing row with its labels, beside `select_runs`' bare rows.
ac7: `cargo test -p hekma-engine --lib a_caller_closing_a_run_that_does_not_exist_is_answered_not_found_by_name` passes — a Caller closing a Run that is not there is `NotFound` by name, and the job writes no credential event.
ac8: `cargo test -p hekma-engine --lib a_credential_revoked_before_the_exposure_job_changes_nothing_in_the_job` passes — a credential already revoked when the exposure job reads it changes nothing and notes no event, and the SAME Run's live pair — the one a refresh issued after rotating the revoked Run Key away — stays Active.
ac9: `cargo test -p hekma-engine --lib caller_check_answers_none_for_the_operator_and_a_host` passes — `caller_check` answers `None` for the Operator and a Host, and the Caller's own row for a Caller.

Scope: tests only, `crates/hekma-engine/src/engine.rs` and `crates/hekma-engine/src/domain/runs/keys_tests.rs`. No production change.
