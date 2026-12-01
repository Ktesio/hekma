+++
id = "int-h95mfz"
kind = "intent"
title = "1.4: Start and stop any registered agent identically on all three OSes"
created = "2026-12-01"
supersedes = ["int-8f2031"]
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/1-4-start-and-stop-any-registered-agent-identically-on-all-three-oses.md#fa4514be"
+++

This story is the flagged sizing outlier of Epic 1, and the tokio-adoption + async-refactor decision (Islam-approved, now confirmed INSIDE 1-4) makes it larger than the readiness review assumed. The story-creation analysis judges this too large for one dev session and RECOMMENDS a capability-based split (never an OS split — NFR-2). See Dev Notes → "Splittability assessment & proposed split" for the concrete two-story proposal (1-4a = async foundation + state machine + START on both real OSes; 1-4b = STOP with graceful→forced escalation + the 3-OS CI matrix).

Acceptance checks:
ac5: Given a registered Agent Instance (mock or manifest) and the tokio-based supervision core (AD-13; exact tokio version pinned and recorded at adoption) when I start it then the adapter launches it with the Agent Home's effective config ap... (line 31)
ac6: And a failed launch lands in failed with the adapter's diagnostic preserved and no zombie process.
ac7: When I stop a running instance then graceful shutdown is requested via the adapter and escalates to forced termination after the configurable window (default 30s), the escalation is recorded in the instance log, and no process of the ins... (line 33)
ac8: And invalid transitions (e.g. stop on stopped) return the same error class for every adapter (FR-8).
ac1: tokio adoption + async engine (AD-13, Islam-APPROVED in this story). The engine internals go async on tokio (multi-thread runtime). The Embedding Interface exposes async methods PLUS a thin blocking() facade; kt uses the facade. ZERO beh... (line 38)
ac9: "effective config applied" SCOPE BOUNDARY (FR-5). FR-5 says start applies effective config + Skill Set + Memory Backing + budgets. Skill Set (Epic 8), Memory Backing (Epic 5), and budgets (Epic 3) do not exist yet. So 1-4 applies ONLY wh... (line 39)
ac10: "each transition emits an event" SCOPE BOUNDARY (FR-8). Full host event SUBSCRIPTION is story 7-2. For 1-4 an "event" = a RECORDED/emitted state transition (prior state, new state, cause, timestamp), NOT the host subscription API. Minimu... (line 40)
ac11: state transition registered→starting→running (AD-15). Driven by the DATA transition table (state × command → state | error), not ad-hoc ifs. starting is entered on the Start command; running on adapter-ready. The transition is per... (line 41)
ac2: failed launch → failed, diagnostic preserved, NO zombie. If the adapter's launch fails (exec not found, spawn error, immediate non-zero exit during startup), the instance lands in failed with the adapter's diagnostic preserved verbatim... (line 42)
ac3: stop graceful→forced, window default 30s configurable, recorded, NO survivor (cross-platform). stop on running transitions running→stopping, requests graceful shutdown via the backend, and if the process has not exited within the win... (line 43)
ac4: invalid transitions return the SAME error class for every adapter (FR-8). stop on stopped, start on running, resume on running, etc. return ONE uniform error class (e.g. LifecycleError::InvalidTransition { from, command }) regardless of ... (line 44)
ac12: SCOPE — what this story does NOT do (explicit). NO pause/resume execution (1-5; Paused stays unreachable — the table may name paused as a target but no command reaches it this story). NO crash detection / Restart Policy / orphan adop... (line 45)

Status: done
Full text: _bmad-output/implementation-artifacts/1-4-start-and-stop-any-registered-agent-identically-on-all-three-oses.md
