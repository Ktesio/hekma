+++
id = "dec-136p4m"
kind = "decision"
title = "Retire the hand-written PRD split for ktb 0.0.16's per-FR import"
created = "2026-12-01"
supersedes = ["int-4svmjc", "int-bvmryh", "int-h9yqy0", "int-0h429p", "int-n3yzx1", "int-5dtcz7", "int-bwzw9y", "int-0fthtp", "int-s3b3sb", "int-2htbn8", "int-ftqgvc", "int-q89e1c", "int-spw900", "int-10na2v", "int-2f3w15", "int-m1771a", "int-26xgmh", "int-4d4nnz", "int-961b4c", "int-9ve2rc", "int-g7dt9p", "int-q1r1n8", "int-g0vg72", "int-yr7280", "int-9zq9a4", "int-b9atm4", "int-pq2v5k", "int-pz2c5z", "int-rqnphd", "int-17nak7", "int-5220jw", "int-2ash8x", "int-b466c6", "int-wg8mw9", "int-wvv3mg", "int-rjt403", "int-v5ckzk", "int-zc3m1d", "int-4e55ss", "int-hfe1ew", "int-2tjt54", "int-v5a1kh", "int-vzjvqy", "int-8bh4nc", "int-svwhg0", "int-xk8j9p", "int-j30nck", "int-5fsfe2", "int-pacr48", "int-vegdzf", "int-818mak", "int-1gf0sj", "int-d1ertx", "int-sgkvx3", "int-54fnkj", "int-k4wes9", "int-ad80nd", "int-08wzwk", "int-t8ytbp", "int-y570fw", "int-z4mz54", "int-g0sf4r"]
tags = ["history"]
+++

The 62 hand-written PRD child intents (tagged prd-split, 2026-11-29) are retired. ktb 0.0.16 imports the PRD per FR itself, as part intents that keep their PRD section as source.

Why: the hand split pointed at the PRD only by ref, so nothing flagged it when the PRD changed. FR-56's release check was rewritten in the PRD after the split (commit b9db57a3, hold-queue order) and the hand copy still held the old wording. The imported parts also carry each FR's own statement as a check and a status tag.

Trade-off accepted: the importer cuts checks longer than about 230 characters, with the PRD line number; the PRD holds the full text.

The PRD parent intent is restated to depend on the imported parts.
