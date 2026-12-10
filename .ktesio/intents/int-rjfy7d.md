+++
id = "int-rjfy7d"
kind = "intent"
title = "Deferred: unlike hekma budget set --dry-run (which left such a Run's breach out), hekma policy create|chang..."
created = "2026-12-10"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The Policy dry run plans a Run with no ag... 2bcf86e1#e29c4788"
+++

The Policy dry run plans a Run with no agent as breaching without asking whether the host serves the proxy. source_spec: intent int-p4x0zk (checked while fixing the budget set --dry-run plan; the findings had not verified it) summary: unlike hekma budget set --dry-run (which left such a Run's breach out), hekma policy create|change|delete --dry-run lists a no-agent Run it would breach whenever its usage reaches the new ceiling, on the read-only engine, whether or not the Service Host's proxy bound. It can therefore over-warn (never omit) when the host's proxy failed to bind; the write then breaches nothing at once. No stderr note says so. docs/commands.md (hekma policy) says "each Run it would breach at once". evidence: crates/hekma-engine/src/domain/policy_breach_plan.rs (module doc, third bullet: "What it cannot see it plans as a breach"), crates/hekma/src/cli/policy.rs (open_read_only_engine). Trigger: a report of a Policy dry run warning where the write fired nothing.

Deferred from: From the docs-port findings, item 28 (Websites & Content, ktesio.dev TODO, checked at 86b9cdd and cc2c7748) — 2026-12-09
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 46b1cb314225
