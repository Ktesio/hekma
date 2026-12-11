+++
id = "int-kq4jpv"
kind = "intent"
title = "Item 29 docs: the open-Run caps, a kept Run's return to active, and leftover wording"
created = "2026-12-11"
supersedes = ["int-x00m8s"]
paths = ["docs/announce.md", "docs/runs.md", "docs/metering-proxy.md", "docs/control-api.md"]
tags = ["docs", "docs-port", "status-done"]
+++

Problem: the docs and one error message say the per-root cap counts Runs "that Callers created" though it counts every open descendant; "returns to active at the next sweep tick" leaves out a parked silent Run and the 500-per-pass cap; the CHANGELOG and one conformance comment still describe Runs left open beneath an ended Run. Reported as docs-port item 29, points 2, 4 and 5; confirmed on main 46b1cb31. Point 3 is not a slip (only unreleased builds can hold such a Run; v0.11.0 has no Runs).

Acceptance checks:
ac1: Every page, the CHANGELOG, the `too-many-children` message and the constant's doc say the subtree cap counts every open Run and that only a Caller is refused.
ac2: announce.md, control-api.md and CHANGELOG say a kept silent Run returns at a following tick, at most 500 a pass, and stays silent while its own calls are parked.
ac3: No CHANGELOG entry or code comment says a Run stays open or is freed beneath an ended Run.
ac4: check_docs and fmt pass; no behaviour changes beyond the message text.
