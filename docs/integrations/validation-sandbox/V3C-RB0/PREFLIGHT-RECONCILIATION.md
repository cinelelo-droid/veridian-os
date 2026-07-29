# V3C-RB0.R2 preflight reconciliation

The original RB0 preflight is preserved unchanged and remains a valid failed
capture. Its `status='?? ./\n'` and exit `1` are caused by `rb0_audit.py`
creating `recovery/` before reading Git status. R2 corrects the index to exit
`1`; it does not rewrite the historical raw tuple or claim that the original
worktree was clean.

Classification: **VALID FAILED CAPTURE - SUPERSEDED FOR BASE-COMMIT CLEANLINESS BY FRESH DETACHED WORKTREE PROOF**.

The exact analytical base `daaf26f0ff964c9b1fd6b979a09123d849dbddf9` was
checked in a fresh detached worktree. Its tree is
`aba2c4ca6aaa9b4dc85e70009e357e4bf46e1215`, status and both diff checks are
empty, and no replace refs or grafts are present. The final R1 worktree was
also independently clean at `0b09e504d29022503e3f382339ce6e92d58ad32a`.

The audit tool now performs all branch/HEAD/status/diff reads and computes the
preflight exit before creating `logs/` or `recovery/`. R2 verifies this order
statically and rejects mutations that move the directory creation earlier.

The substantive `REBASELINE-REQUIRED` decision is unchanged. The historical
manifest output `logs=40` is unchanged; RB0.R1 had 45 tracked command-evidence
files, and RB0.R2 adds six five-file tuples for a final total of 75 tracked
logs.
