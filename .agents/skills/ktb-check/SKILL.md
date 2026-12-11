---
name: ktb-check
description: "Find Ktesio Build records that drifted from the code - stale, contradictory, broken or pointing at deleted files - and fix them. Use before a release, after a big merge, or when the user asks to check memory."
---

# ktb-check

1. Call `check` (CLI: `ktb check --json`). Scope `touched` covers records over changed files; use `scope: "all"` before a release or when asked.
2. Fix each finding, errors first. Records are never edited: write a new one with `supersedes`.
   - `invalid`: repair the file's front matter as the message says.
   - `broken-link`: supersede the record without the dead link, or restore the missing record.
   - `contradiction`: two active decisions settle one subject. If the newer one clearly wins, supersede the older. Otherwise ask the person which holds, in one message with lettered options.
   - `forked-chain`: branches each restated one record. Ask the person which live end holds, then write one record over all of them with the message's `ktb record` line, that end's body word for word.
   - `dropped`: an imported record its source marks superseded or rejected is still active. Supersede it with the record that replaced it; if nothing did, with a one-line decision saying it was dropped.
   - `gone`: the paths moved or were deleted. Supersede with the new paths, or with none if the rule now applies everywhere.
   - `stale`: code under the record changed after it was written. Read the record and the diff (`git log -p --since=<created> -- <paths>`). Still true: `ktb check --confirm <id> --note <why>`, then commit `.ktesio/confirmed/`. Not true: supersede it.
   - `stale-citation`: a file cites superseded ids (after a committed import, check with `scope: "all"`). Replace each with the live id the message names; a file that must keep them goes in `[check] keep_citations`.
   - `status-undefined`: run `ktb record intent --map-status` (a dry run) and show the person the table; pass `--write` only on their yes.
   - `status-behind`: move it on with `ktb record intent --supersedes ID --state NEW`.
   - `leash`: an assumption is used up. Run ktb-digest to accept or reject it.
3. Call `check` again until `ok` is true.

Reply in at most 5 lines: findings fixed (ids), any question for the person, final state.
