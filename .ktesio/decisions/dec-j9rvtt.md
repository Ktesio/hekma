+++
id = "dec-j9rvtt"
kind = "decision"
title = "Change proposal: Reconcile the Sprint Record Against Shipped Reality"
created = "2026-11-29"
tags = ["bmad", "change-proposal", "status-approved"]
source = "_bmad-output/planning-artifacts/sprint-change-proposal-2026-08-26.md#051908ec"
+++

Status: approved

## Section 1 — Issue Summary
**Problem.** Not a failing story and not a plan defect: **drift between the tracking record and the shipped work**, surfaced mechanically during the 2026-08-12/13 dependency-backlog cleanup. `sprint-status.yaml` is the project's single tracking authority (`tracking_system: file-system`), and its priority signal had stopped discriminating — an item marked HIGH was as likely to describe a solved problem as a live one.

**Evidence (verified against the file, git history, and CI — not memory):**

- **AI-32 was stale by an order of magnitude.** It recorded "1 LOW Dependabot vulnerability"; the push warning on 2026-08-12 reported **15 (8 high, 6 moderate, 1 low)**. (Corrected separately in PR #132, before this proposal; it demonstrated the decay class.)
- **AI-31 and AI-36 — half of all open HIGH items — described a problem already closed.** `AI-53` is `done` and its own status note says verbatim *"Supersedes AI-31/AI-36."* Both were resolved 2026-07-14 by PR #108 (the per-crate tarpaulin split fit the free 7 GB runner; the larger-RAM runner they escalated to Islam was never needed). The `last_updated` narrative itself records *"AI-53 (#101/#31/#36) → done"*. Only the two `status:` fields were never flipped. Empirical confirmation: coverage passed on six consecutive PRs (#122, #129, #48, #131, #132, #133).
- **AI-63 was quoted for the wrong gate.** Its entry framed part (b) — the lock-architecture decision — as an Epic-5 concern. Two records had drifted apart: AI-63 recommends part **(a), the sweep**, before Epic 5 (and (a) is done, `ai-63-lock-sweep-2026-07-21.md`); **AD-17**, written later and authoritative, adopts the coarse-lock model for v1 under a bounded-work rule and scopes part **(b)** to *"before Epic...

Full text: _bmad-output/planning-artifacts/sprint-change-proposal-2026-08-26.md
