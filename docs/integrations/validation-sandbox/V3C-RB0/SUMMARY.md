# V3C-RB0 summary

V3C-RB0 independently reproduced the divergence from the exact pinned checkpoints. The fresh output SHA is `6137d06f8ed3728604cab19c606142d61200fb75a567c28850ae63627aa753b8`; committed SHA is `8d060b6cf55a5b3667b54a3beb0b086466e2e76d2941906a31dc96a281e9aaf6`. Independent counts are committed entry_points=27, regenerated entry_points=39; the initial brief direction was reversed by the files. Twelve regenerated-only source-backed helper rows are catalogued separately from the 27 transaction entry points. Twelve live-symbol anchors differ: 6 line drift and 6 wrong-checkpoint signatures. Decision: **REBASELINE-REQUIRED**. No V3C contract or source code was changed; only V3C-RB1 source-bound contract rewrite is authorized next.

## R2 preflight reconciliation

The original `rb0-preflight` tuple is preserved unchanged: `status='?? ./\n'`
and exit `1`. The R1 index had incorrectly declared those five rows as exit
`0`; R2 corrects all five declarations to `1` and records the cause in
`PREFLIGHT-RECONCILIATION.md`/`.tsv`. The original capture is classified as a
valid failed capture, not as a clean-worktree proof.

A fresh detached worktree at `daaf26f0ff964c9b1fd6b979a09123d849dbddf9`
proves the exact base tree `aba2c4ca6aaa9b4dc85e70009e357e4bf46e1215` clean,
without replace refs or grafts. The audit tool now performs all preflight Git
reads before creating phase output directories. RB0.R1 had 45 tracked logs;
R2 adds six five-file tuples, making the final tracked log count 75. The
substantive decision remains **REBASELINE-REQUIRED**; D2 is incomplete and
D3/D4/Plane B remain blocked.
