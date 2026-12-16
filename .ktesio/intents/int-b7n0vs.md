+++
id = "int-b7n0vs"
kind = "intent"
title = "A failed registration write deletes an Agent Home an earlier removal kept"
created = "2026-12-16"
tags = ["status-open", "registry"]
+++

Found by the review of the one-step register (int-p4w43p); older than it. `hekma agent remove <name>` keeps the Agent Home by default. Registering the same name again writes `config.toml` and `adapter.json` into that home, and if a write fails (no disk space, no permission) the rollback removes the whole directory, the operator's own files included, and does not say so. Reproduced by replacing the kept home's `adapter.json` with a directory.

A refused name, adapter or config entry never gets that far: those are checked before anything is written (int-p4w43p ac2).

Suggested: remove the directory on rollback only when this registration created it. Two tests pin today's behaviour with a home they create themselves (`register_rolls_back_when_config_file_cannot_be_written`, `register_rolls_back_when_adapter_snapshot_cannot_be_written`) and would change with it.

Status: open
