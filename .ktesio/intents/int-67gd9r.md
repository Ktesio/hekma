+++
id = "int-67gd9r"
kind = "intent"
title = "Deferred: Between-commands gap lines written to the raw agent.log BEFORE a logs --follow command starts rem..."
created = "2026-12-08"
supersedes = ["int-gvf0mg"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Between-commands gap lines written to the... 4df9e390#12427a5a"
+++

source_spec: spec-15-2-detached-continuation.md (review round 1, 2026-10-16) summary: Between-commands gap lines written to the raw agent.log BEFORE a logs --follow command starts remain INVISIBLE on every surface — the follow loop's raw cursor primes at the CURRENT end (so the pre-existing raw backlog never streams), and the one-shot logs reads the attributed capture only. The backlog is reachable today only through the attributed generations a live tailer ever wrote. evidence: Spec 15-2 review round 1 triage (the round's one DEFERRED finding): the priming rule is deliberate (replaying the whole raw file would duplicate lines the attributed view already carries), but a gap with NO attributed copy — output written while no engine session existed, before the follow command started — has no surface at all. Surfacing it is a PRODUCT/SURFACE decision, not a mechanical fix: a bounded raw backlog (e.g. the last N raw lines below the cursor) or a --raw mode changes what logs means and must be ratified as a surface choice (AI-58 draft-then-ratify), not slipped in as a review patch. resolved: story 16-2 (spec-16-2-raw-backlog-follow-prime, RATIFIED by Islam as the bounded-follow-backlog option; PR #298 / 2a028cb, 2026-10-18) — the follow's raw fallback cursor now primes at the last N complete lines (default 200, HEKMA_LOGS_BACKLOG_LINES), gap lines stream at follow start under the once-per-session qualifier, a gap beyond the window names its skipped count, and garbage env falls back to the default with a stderr note.

Deferred from: three-layer review of spec-15-2 (2026-10-16)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
