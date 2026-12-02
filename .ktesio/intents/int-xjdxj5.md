+++
id = "int-xjdxj5"
kind = "intent"
title = "The wire fence — a `block` Breach Action"
created = "2026-12-02"
supersedes = ["int-gqqg91"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-19-2-the-wire-fence-block-breach-action.md#0c38b156"
+++

Problem: The first production Host enforces money at its own choke point and wants Hekma's cooperative meter to fence as well: today a breach can only pause, stop or warn the agent process, so a Host-run agent keeps calling the model after its ceiling is reached unless the Host kills it. The Host needs a wire-level refusal it can rely on now, built on today's per-instance metering listener, without waiting for the shared proxy (Epic 23).

Acceptance checks:
ac1: Given an engine-observed instance with budget.breach_action = block and a ceiling, when a committed usage event reaches it, then the breach event records action: "block", the engine diagnostic names the fence, and the next POST through the listener gets HTTP 402 with the contract body and never reaches the upstream.
ac2: Given a fenced listener, when the agent sends GET /v1/models, then it is forwarded (not fenced).
ac3: Given a fenced instance, when the engine restarts and adopts it on the same pinned port, then the fence is up again before any new usage arrives, and no duplicate breach line is written.
ac4: Given cumulative usage already at a block cumulative ceiling, when the instance starts a new Run, then the very first model call is refused, and the breach is recorded under the new run id.
ac5: Given a self-reported instance, when hekma agent config set <name> budget.breach_action block runs, then it fails with a diagnostic naming the source and the config file is byte-unchanged; pause/stop/warn still succeed.
ac6: Given block resolved on an instance with no listener, when it breaches, then the breach is recorded and a diagnostic says the fence could not be raised and the breach acted as warn.
ac7: Given no budget.breach_action anywhere, the resolved action is never block.
ac8: Given the governance vectors, they verify byte-identically at vectors_version 1.1.0, every pre-existing case is unchanged, and the nine tags are covered.
ac9: Given handoff: fmt, clippy -D warnings, the workspace tests and check_docs.py pass; coverage ≥ 95%; AI-55 two-pass review done.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-19-2-the-wire-fence-block-breach-action.md
