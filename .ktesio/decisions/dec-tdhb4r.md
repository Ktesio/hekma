+++
id = "dec-tdhb4r"
kind = "decision"
title = "serve --help and telemetry.md no longer describe the OTLP export as v1/http-only or as present in 0.11.0"
created = "2026-12-01"
paths = ["crates/hekma/src/lib.rs", "docs/telemetry.md"]
tags = ["docs-port-findings"]
+++

Finding (docs): docs/telemetry.md said Hekma 0.11.0 emits v1 and accepts http:// collectors only, but the v0.11.0 tag has no exporter at all (checked: no otlp path in the tag's tree; the CHANGELOG already files the exporter, v2, https and inbound OTLP under Unreleased). Fixed: the two notices now say 0.11.0 has no OTLP export and the next release ships the exporter with v2 as the default, v1 beside it deprecated, and both http:// and https://.

Finding (code): `hekma serve --help` still called --otlp-endpoint v1/http-only ("https is a documented deferral"). Fixed to match hekma-host's usage text: otlp-metrics v2 unless --otlp-exposition says v1, http:// or https://. A stale code comment in hekma-host's main.rs said the same and is corrected. Pinned by `serve_help_describes_the_otlp_endpoint_as_it_is_today` (whitespace-normalised help text must name both schemes and v2 and carry none of the stale phrases).
