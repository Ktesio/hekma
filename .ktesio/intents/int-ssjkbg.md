+++
id = "int-ssjkbg"
kind = "intent"
title = "4.2: Attach to live output and read retained logs"
created = "2026-11-29"
tags = ["bmad", "story", "status-in-progress"]
source = "_bmad-output/implementation-artifacts/4-2-attach-to-live-output-and-read-retained-logs.md#63269a9c"
+++

As an Operator, I want to stream a running agent's output and read what it said while I was detached, so that observation is uniform and nothing is lost. (FR-25, NFR-5)

Acceptance checks:
ac1: AC-A (verbatim-derived — read retained logs, ordered + timestamped + attributed). Given an instance whose output was captured to the Agent Home (while running, whether or not anyone was attached) When I read retained logs (kt agent log... (line 37)
ac2: AC-B (verbatim — live attach streams both agent streams with the same attribution). Given a running instance actively emitting output on both stdout and stderr When I attach (kt agent logs <name> --follow) Then newly emitted lines from... (line 39)
ac3: AC-C (derived — follow terminates honestly, no hang). Given a --follow session against an instance that transitions out of running (stop, crash, pause) When the transition is observed (via a periodic instance_status poll, not a log-con... (line 41)
ac4: AC-D (derived — rotation bound, fixed, honestly partial). The new attributed capture is bounded: each generation caps at 10MB, at most 3 generations retained (current + 2 rotated predecessors) — a new, fixed, non-configurable engine ... (line 43)
ac5: AC-E (derived — capability-independent, unlike send). Given an adapter declaring interaction: unsupported When it runs and produces output Then that output is still captured, attributed, and readable via kt agent logs — log capture (... (line 45)
ac6: AC-F (derived — no adapter/manifest/contract surface change). This story adds no new manifest section, no new Capability variant, and no CONTRACT_VERSION bump (stays "0.4.0", set by 4.1) — capture, attribution, and rotation are entir... (line 47)
ac7: AC-G (derived — order is append order, never a timestamp re-sort). crate::time::now_rfc3339 has whole-second resolution (time.rs:32-39 — no sub-second field). Multiple lines emitted within the same wall-clock second carry identical t... (line 49)
ac8: AC-H (derived — attach works from a fresh engine session; no daemon, no subscription bus). Given an instance that is genuinely running but was adopted from a prior, non-cleanly-exited engine session (AD-5, per 4.1 AC-D's scenario) When... (line 51)

Status: review
Full text: _bmad-output/implementation-artifacts/4-2-attach-to-live-output-and-read-retained-logs.md
