+++
id = "dec-q1gnwa"
kind = "decision"
title = "run show prints a dash for an unpriced Run's dollars; the labels finding is the wire header"
created = "2026-12-01"
paths = ["crates/hekma/src/cli/run.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Docs-port brief item 9 and 10 (run show). USAGE prints the dollar figure only when the Run's cost is above zero or its resolved Policy carries a Rate; otherwise it prints the repo's absence token. This matches `hekma ps`'s usage cell, which never fabricates $0.00. A zero beside a resolved Rate stays `$0.00 (estimated)`, a true zero. The "labels header missing" finding is not a defect of `run show` or `ps`: both always print a LABELS row (`—` when none), pinned by a new test. It describes the wire x-hekma-labels header, which `labels_header_value` adds only when the Run has a label; that is a docs finding for the docs group (docs/gateways.md says every call carries two headers).
