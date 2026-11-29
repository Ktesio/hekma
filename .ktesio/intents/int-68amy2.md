+++
id = "int-68amy2"
kind = "intent"
title = "4.1: Send input to any running agent with one command"
created = "2026-11-29"
tags = ["bmad", "story", "status-in-progress"]
source = "_bmad-output/implementation-artifacts/4-1-send-input-to-any-running-agent-with-one-command.md#3f96e630"
+++

As an Operator, I want to send text input uniformly, with honest failure when an agent can't receive it, so that interacting doesn't require per-agent knowledge. (FR-24)

Acceptance checks:
ac1: AC-A (verbatim — the same send command works on both the mock adapter and a manifest adapter). Given a running instance on the mock adapter and on a manifest adapter (stdin channel per AD-12) When I send a text input Then the adapter r... (line 34)
ac2: AC-B (verbatim — unsupported interaction fails fast quoting the declaration). Given an adapter declaring interaction: unsupported When I send input Then the command fails fast quoting the Capability Declaration. This is the existing, a... (line 36)
ac3: AC-C (derived — sending requires the instance to actually be running). Unlike a lifecycle verb, send is not itself a state transition, so it is not in the LifecycleCommand/transition-table (AD-15). A dedicated pre-flight check is neede... (line 38)
ac4: AC-D (derived, NOT in epics.md but essential for honesty — an adopted (not self-spawned) live instance fails distinctly from "unsupported"). Given an instance that is genuinely running (adopted from a prior engine session per AD-5/stor... (line 40)
ac5: AC-E (derived — the manifest's [interaction] channel is validated, not merely carried). Interaction.channel is today a free-form String (crates/ktesio-adapter-api/src/manifest.rs:114-121), explicitly commented *"Free-form this story; t... (line 42)
ac6: AC-F (derived — a trailing newline is appended so line-oriented agents receive a complete line). send's given text has exactly one \n appended if it does not already end with one, before being written to the child's stdin. Recorded as ... (line 44)

Status: review
Full text: _bmad-output/implementation-artifacts/4-1-send-input-to-any-running-agent-with-one-command.md
