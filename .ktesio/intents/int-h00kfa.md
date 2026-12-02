+++
id = "int-h00kfa"
kind = "intent"
title = "Reconciliation ingestion — the `reconciled` label's first producer"
created = "2026-12-02"
supersedes = ["int-zrbpg4"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-19-5-reconciliation-ingestion.md#5e7c8fee"
+++

Problem: Every figure Hekma shows is estimated: tokens counted at the proxy or reported by the agent, dollars derived from a configured Rate. A Host often holds the provider's own invoice or a gateway's confirmed count for a Run, and has no way to put it beside Hekma's figure. EstimateLabel::Reconciled exists as a forward seam with no producer, and FR-45 asks for one.

Acceptance checks:
ac1: Given a Run with estimated usage, when a Host submits confirmed figures, then run_reconciliations holds the submission, the estimated rollup and ledger are byte-identical, and hekma run show shows both figures, each labelled, with the drift (reconciled − estimated) per dimension.
ac2: Given the same (run, reference) resubmitted with identical figures, then nothing new is stored and the answer is the stored submission; with different figures, 409 reconciliation-conflict.
ac3: Given a child Run, then a submission for it is accepted and shown on it; its parent's figures are unchanged.
ac4: Given an unknown Run 404 run-not-found; a negative or non-numeric figure 400/422; a Run Key on the POST 403.
ac5: Given a budget, then breaches still evaluate estimated usage only.
ac6: Given the Run event stream, then each accepted submission is one reconciled event; a replay emits none.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-19-5-reconciliation-ingestion.md
