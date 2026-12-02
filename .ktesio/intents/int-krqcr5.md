+++
id = "int-krqcr5"
kind = "intent"
title = "Bound labels — hekma label"
created = "2026-12-01"
supersedes = ["int-4j0eyd"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-21-9-bound-labels.md#db911df2"
+++

Problem: Policies (21.3) select Runs by bound labels only (FR-60), but the only bound-label source today is an instance's labels config key, which reaches only supervised Runs and only every Run of that instance. The Operator has no way to bind a label to one Run, to a child Run, or to a set of Runs, and nothing stops a Caller label write from taking over a bound key (21-2's replace_labels upsert flips a bound row to caller on conflict).

Acceptance checks:
ac1: Given an open Run R, when the Operator runs hekma label set R team=core, then R carries team=core bound with origin label-verb, one labels-changed event (cause label-verb, prior_labels = the bound set before) is on the bus and in the out... (line 36)
ac2: Given a supervised Run whose instance config binds team=payments, when the Operator sets team=core on it, then team=core wins; a later labels.* config write, relaunch or adoption keeps team=core; hekma label remove R team restores team=p... (line 37)
ac3: Given a Run with Caller label task=x, when the Operator sets task=y, then the label is bound task=y and prior_labels/the per-Run result name the replaced Caller value; removing a Caller-only key with the label verb is refused (label-not-... (line 38)
ac4: Given any Caller-label write (child open today), when it names a key already bound on the Run, then it is refused with label-bound and nothing is written; the store's caller upsert never turns a bound row into a caller row.
ac5: Given an ended Run, then label set|remove is refused (run-ended, exit 4 / 409); given no Run with the id, run-not-found (exit 3 / 404).
ac6: Given --selector team=core,env=prod, then the matched set is every non-ended Run carrying both labels (bound or Caller); with more than one match the CLI lists the set and asks to confirm (a non-terminal stdin without --yes is refused wi... (line 41)
ac7: Given PATCH /v0/runs/{id}/labels with {"set":{…},"remove":[…],"dry_run":bool}, then it answers 200 with the labels after (or as planned), changed and prior_labels; a malformed key or value, a key both set and removed, or an empty cha... (line 42)
ac8: Given a bound-label change from any path (verb, config write, relaunch, adoption), then the Policy hook runs in the same writer job with the Run's id (pinned by a test).
ac9: Given a v13 state dir with config-bound labels, when the engine opens, then user_version is 14 and every bound row has origin config, and Caller rows have none.
ac10: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass; changed-line coverage ≥ 95%; one independent review pass done.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-21-9-bound-labels.md
