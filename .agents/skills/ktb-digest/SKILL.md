---
name: ktb-digest
description: "Show the one Ktesio Build screen - what was built, assumptions to settle, drift, open questions and cost by tier - and settle assumptions. Use after a build, at the start of a day, or when the user asks what happened."
---

# ktb-digest

1. Call `digest` (CLI: `ktb digest --json`). Show its `text` exactly as given, not in a code block: it is Markdown, a table per section with suggested actions last. Add nothing above it.
2. If `waiting` lists assumptions, put the ones with the highest `used`/`leash` (at most 3) in one message: id, title, commits built on it, and the choice accept or reject. The person replies per id.
3. Settle each answer:
   - accept: `digest {accept: "<asm-id>", note}` (CLI: `ktb accept <id> --note T`). It becomes a decision.
   - reject: ask once whether to revert the commits built on it. Then `digest {reject: "<asm-id>", note, revert}` (CLI: `ktb reject <id> --note T [--revert]`). The note says why it was wrong; it becomes a decision so the mistake is not repeated. Without revert, list the commits it returns.
4. For the other suggested actions, offer to do the first: drift: ktb-check; failed attempts: ktb-learn; open questions: answer them now. Don't repeat the list.

A cost row with an `Estimated` cell holds the tier's default figure for tasks that reported no count; say so if asked. Reply after settling in at most 4 lines.
