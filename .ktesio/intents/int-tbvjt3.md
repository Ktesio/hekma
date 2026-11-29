+++
id = "int-tbvjt3"
kind = "intent"
title = "Between-commands raw-log backlog: bounded follow prime (ratified surface)"
created = "2026-11-29"
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-16-2-raw-backlog-follow-prime.md#3f2a6925"
+++

Problem: Output an agent writes to its raw agent.log while NO engine session exists — between commands, before a logs --follow command starts — is invisible on every surface: the follow loop's raw cursor primes at the CURRENT end (the pre-existing backlog never streams), and one-shot logs reads the attributed capture only (spec-15-2 review's deferred finding; the gap is reachable today only through attributed generations a live tailer ever wrote).

Acceptance checks:
ac1: Given raw lines written with no engine session, when a later logs --follow starts, then those lines (up to N) stream immediately with the qualifier.
ac2: Given more than N gap lines, then exactly the last N stream and the qualifier names the skipped count.
ac3: Given a fresh attributed capture, then behavior and output are byte-identical to today.
ac4: Given a garbage env value, then the default applies with a stderr note (pinned).
ac5: Gates: fmt / clippy / workspace tests / check_docs green.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-16-2-raw-backlog-follow-prime.md
