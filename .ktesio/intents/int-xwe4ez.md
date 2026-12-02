+++
id = "int-xwe4ez"
kind = "intent"
title = "One data-path owner: the CLI routes through a local Service Host"
created = "2026-12-02"
supersedes = ["int-ypnykq"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-21-4-one-data-path-owner.md#4b1f9ed0"
+++

Problem: Every hekma agent command opens its own engine, runs its own store writer and supervises the agents it starts only for its own lifetime. A running hekma serve and each CLI command are separate writers on one state.db (AD-27 holds per process only), an agent started without --detach dies with the terminal, a detached one runs unsupervised between commands, send cannot reach an agent another command started, and an engine-observed agent cannot be detached because its metering listener dies with the command. The Control API authenticates with one constant-time bearer compare and serve...

Acceptance checks:
ac1: Given no Service Host for a state root, when hekma agent register runs, then a background hekma serve holds host.lock, control.json names a loopback address, the registration is committed by that host, and the command's stdout, stderr and exit code match today's.
ac2: Given a host is running, when two CLI writes run concurrently, then both are served by that host and no second host starts.
ac3: Given an agent started with hekma agent start <name> (no --detach), when the command and its terminal exit, then the agent keeps running supervised by the host, and a later hekma agent send <name> <text> reaches its stdin.
ac4: Given any read-only command, then it never starts a host and never writes state.db; on a fresh machine hekma agent list prints the empty-fleet hint and creates nothing.
ac5: Given every engine error a routed write can raise, then the CLI prints the same diagnostic and exits with the same code as before (wire round-trip per variant + the CLI suite).
ac6: Given hekma serve --listen 0.0.0.0:8477 --bearer-secret X without --tls-cert/--tls-key, then the host refuses with exit 2 before binding or opening anything; with both, the listener answers HTTPS and refuses plain HTTP.
ac7: Given a request with no credential, a wrong one, or several, then the answer is 401 exactly as today; given the local token or the --bearer-secret value, then every route is served.
ac8: Given an auto-started host with no live agent and no request for the idle window, then it drains and exits and removes control.json; given an explicit hekma serve, then it never idle-exits.
ac9: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (and --self-test), test_automation.py pass; changed-line coverage ≥ 95%; one independent review pass done.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-21-4-one-data-path-owner.md
