+++
id = "int-vegdzf"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-50: Listing and verbs at scale"
created = "2026-11-29"
supersedes = ["int-mx3yzj"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: `hekma ps` shows each Run's name or id, CONTROL column (its Control Depth), Run Status, Anomalies, labels, usage and headroom, human-readable and `--json`. (line 573)
ac2: The default view is exception-first: Runs with an Anomaly or a `held`, `silent` or `stale` status are listed, healthy Runs are counted, and `ended` Runs are left out unless they carry an Anomaly (e.g. a supervised Run that `failed` without relaunch), which stay listed until the ended-Run retention window compacts them (FR-49); `--all` lists every Run. (line 574)
ac3: Every lifecycle, hold and budget verb accepts `--selector`. A verb that matches more than one Run first resolves the matched set: the CLI shows it and asks for confirmation (or `--yes`), and the Control API returns it with a token; acting with the token acts on exactly that set, and the result reports success or failure per Run. `--dry-run` resolves the set without acting. (line 575)
ac4: Listings page with `--limit` and a cursor; no read path loads the whole Run set. (line 576)
ac5: `hekma budget` reads, sets and raises Token Budgets and Cost Caps on the Runs a Selector matches now; standing rules for later Runs are Policies (FR-60). Raising a ceiling re-arms its latch. Only the Operator or Host can raise a ceiling; a Caller cannot. (line 577)
ac6: Every listing filter, Selector and page parameter has a Control API equivalent with the same semantics. (line 578)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
