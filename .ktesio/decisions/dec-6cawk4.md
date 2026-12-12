+++
id = "dec-6cawk4"
kind = "decision"
title = "Hekma terminal D12: new JSON schemas approved as designed, each schema_version 1"
created = "2026-12-12"
links = ["touches:int-enj9yb", "touches:dec-769521"]
tags = ["hekma-terminal"]
source = "Islam goal 2026-12-12, go with your recommendations"
ref = "_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md"
+++

Ruled by Islam on 2026-12-12 through his goal "Apply the entire plan, go with your recommendations", which adopts the recommendation of the terminal plan (_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md). Goal intent: int-enj9yb.

Each new JSON schema is approved as designed in the plan: `status`, `why`, `events`, `doctor`, and the `--json` of `agent start`, `register`, `remove` and `send`. Each is versioned with `schema_version: 1` and documented in the same PR that adds it, with a test that pins its keys. `events` is NDJSON records `{schema_version, seq, event}`, with `lagged` and `filter-error` as records; 409 cursor errors and "no host" map to the existing exit codes, and the stream exits 0 when the host shuts down. Applies to PRs 3.1 to 3.3, 6.4 and 6.5.
