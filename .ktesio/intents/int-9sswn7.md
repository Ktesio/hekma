+++
id = "int-9sswn7"
kind = "intent"
title = "Deferred: hekma budget set and hekma policy create|change apply a ceiling lowered to or below a Run's usage..."
created = "2026-12-08"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A limit change that breaches at once gave... 8fe2e018#0f66fbb0"
+++

A limit change that breaches at once gave the operator no warning first. source_spec: docs-port findings item 27 (ruling dec-svksnr, intent int-9er2nz) summary: hekma budget set and hekma policy create|change apply a ceiling lowered to or below a Run's usage in the same write, so the Breach Action hits the Run's next call at once (block refuses it with 402). An operator lowering a running agent's cap below its spend learned it only from the result line, after the fact. The Policy write's dry run counted matched Runs but never said which would breach. evidence: crates/hekma/src/cli/budget.rs (set wrote straight after reading the target), crates/hekma/src/cli/policy.rs (create/change); crates/hekma/tests/budget_cli.rs a_lowering_below_the_usage_is_shown_first_and_a_script_proceeds_unix failed on main 6dd5d1f0 (stderr empty where the warning belongs). resolved: the CLI plans the write first and, when anything would fire, shows each Run, the limit, the usage against the new ceiling and the Breach Action's effect on the next call, then asks Continue? [y/N] on a terminal; --yes skips the question (new on policy create|change); with no terminal the warning goes to stderr and the change proceeds; --dry-run and the Control API never ask. Engine::plan_policy_breaches plans a Policy write's breaches read-only with the budget set dry run's re-arm rule. Tests a_lowering_below_the_usage_is_shown_first_and_a_script_proceeds_unix, a_policy_that_breaches_at_once_is_shown_first_and_a_script_proceeds_unix, the breach_confirm unit tests and the policy_breach_plan unit tests 2026-12-05

Deferred from: From the docs-port findings, item 27 (Websites & Content, ktesio.dev#110, checked at 6b29bddd) — 2026-12-05
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
