+++
id = "dec-k7pb8m"
kind = "decision"
title = "Untested upgrade cases documented as untested"
created = "2026-12-01"
paths = ["docs/hosting.md"]
tags = ["docs-port-findings", "unattended"]
+++

Item 23. Untested cases stay untested: a binary replaced at the same path (Linux /proc/self/exe "(deleted)", Homebrew's Cellar), an upgrade under systemd Type=simple, and an upgrade of a host that is a container's PID 1. Docs say so plainly (hosting.md) and recommend a plain restart there; no code built for them. Follow-ups listed in the hand-over note.
