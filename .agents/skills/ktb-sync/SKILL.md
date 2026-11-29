---
name: ktb-sync
description: "Update the Ktesio Build index after edits, a pull or a branch switch. Use when the user asks to sync, or context packs look stale."
---

# ktb-sync

1. Call the ktesio `sync` tool, or run `ktb sync --json` if the tool is missing. It costs no model tokens: only changed files are parsed.
2. Read the reply:
   - `affected`: records whose `paths` cover code that just changed. List their ids in one line and offer `ktb recall <ids> --full` to review them. If one no longer matches the code, supersede it with `record` (never edit the old file).
   - `embeddings` starting with `off`: search falls back to full text plus graph walks. `ktb doctor` says why; `ktb sync` fetches the model once when online.
3. Use `full: true` (`ktb sync --full`) only when the index looks wrong; a normal sync is incremental.

Reply in at most 3 lines: files changed, affected ids, embeddings state. No preamble.
