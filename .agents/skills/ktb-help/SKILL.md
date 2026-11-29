---
name: ktb-help
description: "Ktesio Build guide. Use when the user asks what to run next, which ktb skill fits, or is stuck."
---

# ktb-help

**No question:** run `ktb help` and show its output as is. Nothing else.

**With a question** ("what next?", "what's left?", "I'm stuck on the export task"):

1. Call the ktesio `status` tool (no MCP: `ktb status --json`). Its `next` is the one action, worked out from records, commits and run state: give its `action`, `cmd` and `why`.
2. "What's left?": call `status` with `left: true` (`ktb status --left --json`). List the unfinished intents with their missing checks, then the open slice and tree signals, in that order.
3. Ktesio Build itself looks broken (tool missing, errors): `ktb doctor`. If the skill in `cmd` is not installed, say to run `ktb init`.

Reply in at most 6 lines: the action, the exact command, and one line of why. No preamble.
