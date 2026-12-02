+++
id = "int-s4npkq"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-50: Listing and verbs at scale"
created = "2026-12-02"
supersedes = ["int-65ym26"]
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-50: Listing and verbs at scale/#989c1df9"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac172: FR-50: Listing and verbs at scale — The Operator can list Runs with hekma ps and act on many at once through Selectors, from the CLI and the Control API alike.
ac173: FR-50: hekma ps shows each Run's name or id, CONTROL column (its Control Depth), Run Status, Anomalies, labels, usage and headroom, human-readable and --json. (line 573)
ac174: FR-50: The default view is exception-first: Runs with an Anomaly or a held, silent or stale status are listed, healthy Runs are counted, and ended Runs are left out unless they carry an Anomaly (e.g. a supervised Run that failed without relaunch), which stay listed until the ended-Run retention window compacts them (FR-49); --all lists every Run. (line 574)
ac175: FR-50: Every lifecycle, hold and budget verb accepts --selector. A verb that matches more than one Run first resolves the matched set: the CLI shows it and asks for confirmation (or --yes), and the Control API returns it with a token; acting with the token acts on exactly that set, and the result reports success or failure per Run. --dry-run resolves the set without acting. (line 575)
ac176: FR-50: Listings page with --limit and a cursor; no read path loads the whole Run set. (line 576)
ac177: FR-50: hekma budget reads, sets and raises Token Budgets and Cost Caps on the Runs a Selector matches now; standing rules for later Runs are Policies (FR-60). Raising a ceiling re-arms its latch. Only the Operator or Host can raise a ceiling; a Caller cannot. (line 577)
ac178: FR-50: Every listing filter, Selector and page parameter has a Control API equivalent with the same semantics. (line 578)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 570)
