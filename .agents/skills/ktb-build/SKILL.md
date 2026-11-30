---
name: ktb-build
description: "The default for every code change in a Ktesio Build repo: features, fixes, refactors or an intent id. Plans the work into tasks, runs each on the cheapest reliable tier, verifies and commits each task. Use it instead of editing code directly."
---

# ktb-build

Rust decides tiers, models, asks and parallel groups; you describe the work. Without MCP, every tool below is `ktb <tool> --json` (plan reads its JSON on stdin; pass it from a file so the shell leaves each check as written).

1. **Context.** `pack` with the goal (or intent id) and `tier: "balanced"`. Read what it points to, not the whole repo.
2. **Describe.** Split into small tasks, a walking skeleton first: `{id, goal, files, check, depends, kind, acs}`, e.g. `{"id":"api","goal":"Add the API","files":["src/api.rs"],"check":"cargo test api","depends":["model"]}`. `id` is a name you pick; `depends` lists earlier tasks by that name or 0-based position. `check` is a command that proves the task done; `acs` are the intent's acceptance ids it satisfies (`ac1`); a task with nothing to test (changelog, version bump) gets `kind` `docs` or `chore`, and its commit claims them. A sweep over many files: give `files` the folders and `match` the literal text the files to change hold, so only those are sized; comments or docs only is `kind` `docs`. List every choice you would make without asking as a call: `{text, confidence, depends, direction, tags, recommend, options}`; `depends` lists the tasks that build on it (empty means all, which raises its cost). Be honest about confidence.
3. **Plan.** Call `plan` with `{intent, tasks, calls}`.
   - `card` not empty: show it exactly as given and stop until the person answers. Record each answer as a decision with that call's `subject` from `calls`, then call `plan` again with the same `slice`.
     Unattended (print mode, or told nobody will answer): do not stop; take each recommended option, record it as a decision tagged `unattended`, and re-plan.
   - `warn` not empty: those checks look broken. Fix them with `amend` before running.
   - A task with `needs_triage`: dispatch the `ktb-triage` agent with the task and its `why`; pass its verdicts back as `plan` `triage` with the same `slice`.
   - Calls marked `settled` cite a decision: follow it. `assume` calls were recorded with a leash.
   - To change a task later: `plan` with `{slice, amend: true, tasks: [{id: "tsk-…", check: "…"}]}`. Ids stay; done tasks stay done.
4. **Run** tasks by `group`, groups in order; tasks in one group may run in parallel. Unattended: `ktb run <slice> --json` does steps 4 and 5 headless; its tasks are verified and committed; do not verify them again. Otherwise, for each task follow `run`:
   - `subagent`: dispatch the agent named in `with` (ktb-fast, ktb-balanced, ktb-deep) with the task id, goal and files.
   - `exec`: run the command in `with`, task prompt on stdin.
   - `inline`: do it yourself, after `pack` with the task id and its `tier`.
5. **Verify** each task: `verify {task, commit: true, tokens}` (the host's count; 0 for bookkeeping). Act on `next`:
   - `done`: next task. `retry`: same tier, give it `failure`. `escalate`: rerun at `tier`. `stop`: stop only this branch and report it; others continue.
   - `left_out`: `git add` the task's own, verify again.
   - `review.when` is `task`: review before moving on: one `ktb-review` agent per lens in `review.lenses`, in parallel, each given the diff and its lens. Fix blockers, then verify again. At most 2 review rounds.
6. **Finish.** Review the slice diff the same way with the lenses from the last verify, if any (Codex: review inline, one lens at a time); commit fixes with `verify` on the slice's last task (not counted as attempts); records with the slice's intent or files go in the same way. Then run ktb-learn if anything retried or stopped, and show `digest` `text` with `peek: true`.

Never skip verify, never commit by hand, never edit an existing record (supersede it). To merge, `git merge --no-commit BRANCH` between tasks, resolve conflicts, then `verify {task: "merge", commit: true}`. Reply in at most 8 lines: tasks done, commits, anything paused and why.
