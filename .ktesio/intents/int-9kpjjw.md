+++
id = "int-9kpjjw"
kind = "intent"
title = "Cooperative pause commands and the drain verb — declared pause/resume templates execute; drain composites..."
created = "2026-12-02"
supersedes = ["int-3c1fhn"]
tags = ["bmad", "type-feature", "status-in-progress"]
source = "_bmad-output/implementation-artifacts/spec-18-4-cooperative-pause-drain.md#ca650904"
+++

Problem: Pause today is an OS signal or nothing: [capabilities.pause] dispatches SIGSTOP (guaranteed), a transition with a qualifier (best-effort), or fails fast (unsupported). A service agent that could pause COOPERATIVELY — stop accepting new work, finish what is in flight, stay alive to answer probes — cannot express it: a SIGSTOP'd process can finish nothing, answer no ACP, heartbeat no liveness signal. And stop has no in-flight-work wait at all: kt agent stop interrupts whatever is running (epics.md Epic 18 preamble; AD-15's reserved drain composite).

Acceptance checks:
ac1: Given a manifest declaring the pause/resume template pair, kt agent pause runs the declared command (bounded), the instance reads paused with cause PauseCooperative, the process was NEVER OS-suspended, and new work observably stops; kt agent resume runs the resume command and restores running with ResumeCooperative.
ac2: Given a pause or resume command that fails (nonzero, unspawnable, or overrunning the 30 s cap), the transition REJECTS with the failure surfaced and the instance's state is untouched.
ac3: Given a declared [drain], kt agent drain on a running instance stops new work, waits (bounded) for the pause command's completion AND the idle file's freshness, then stops — with DrainStopped { completed: true } when both held, and when the bound expires it STILL stops with completed: false and an honest waited_ms. Both outcomes exit 0 and are durable in the event log.
ac4: Given no [lifecycle.pause] and no [drain], drain degrades to a direct stop with the outcome and the no-declared-wait note surfaced (never a refusal); pause/resume without templates behave exactly as today (pinned).
ac5: Given a stop of a cooperatively-paused instance, the ladder skips the OS resume and never emits the "resumed the paused process" note; the graceful signal is still delivered.
ac6: Given handoff: the four house gates pass; coverage ≥ 95%; docs state the naming split, the dispatch precedence, and both drain outcomes.

Status: review
Full text: _bmad-output/implementation-artifacts/spec-18-4-cooperative-pause-drain.md
