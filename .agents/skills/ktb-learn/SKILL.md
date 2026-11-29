---
name: ktb-learn
description: "Turn what went wrong, and what keeps repeating, into Ktesio Build lessons, controls or new skills. Use at the end of a slice, after a stopped or escalated task, or when the user asks to learn from recent work."
---

# ktb-learn

Routing already learns from outcomes on its own. This skill captures what routing cannot: why work failed and how to avoid it next time.

1. Call `digest` with `peek: true` (CLI: `ktb digest --peek --json`). Read `learn`: failures grouped by task kind, tier and the first failing line, with task ids.
2. For each group seen 2 or more times, or any task that stopped:
   - Find the cause: `ktb recall <task-intent> --full`, the failing command's output, and `git log -p` for the task's commits.
   - Fix-once mistakes (a convention, a trap in this codebase): `record` a **lesson**. Title: the rule in one line. Body: what went wrong, what to do instead, one example. Give `paths` and `tags` so packs include it only where it applies.
   - Mechanically checkable (a grep, a lint rule, a script): `record` a **control** with `check` (the command, exit 0 = ok), `paths`, and `severity: "warn"`. Raise it to `error` once it has held for a while. Verify runs controls on every task in scope.
   - A finding that repeated in reviews this session is a control too.
3. Repeated procedures: if the same multi-step procedure was done by hand twice or more (a release, a data fix, a deploy check), draft a skill in `.agents/skills/<name>/SKILL.md`: front matter `name` and `description` (when to use it), then numbered steps that call ktesio or repo commands. Keep it under 1,200 tokens. Show the draft and ask before adding it; then `ktb init` links it for each host.
4. Never edit a record; supersede a lesson that turned out wrong.

Reply in at most 5 lines: lessons and controls written (ids), skills proposed, and anything that needs the person.
