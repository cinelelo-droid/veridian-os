# HASH-TABLE.md — Phase 1 closure bundle, directive A (+ D, C rows)

Date: 2026-08-11. All values cross-checked against `git` object store and
`kernel/logs/ws4/MANIFEST.sha256` (directive D row appended in S4). Raw probes
in `gate-chain.out`.

## A. Full hash table (FULL unabbreviated values)

| Item | Expected / recorded | Observed | MATCH |
| --- | --- | --- | --- |
| Worktree HEAD (reviewer gate) | `1a91ceb104c8c0b7506672f744ea8ccfd12910dc` | `1a91ceb104c8c0b7506672f744ea8ccfd12910dc` | ✅ |
| Gate HEAD C6 | `7a5230747049f353358a3bba05cba24b377db30d` | `7a5230747049f353358a3bba05cba24b377db30d` (type=commit) | ✅ |
| Seal commit C7 | `34822ca454b3580b170f0b48ac2f96b642e0e175` | `34822ca454b3580b170f0b48ac2f96b642e0e175` (type=commit) | ✅ |
| REVIEW.md + `.claude/APPROVED` | `1a91ceb104c8c0b7506672f744ea8ccfd12910dc` | `1a91ceb104c8c0b7506672f744ea8ccfd12910dc` (type=commit) | ✅ |
| Seal `refs/seals/r02b-i3b-head` | `4d69764b517be78eac1305c93c4fa8737abf8f5a` | `4d69764b517be78eac1305c93c4fa8737abf8f5a` (rev-parse) | ✅ |
| Seal `refs/seals/r02b-i3ar2-evidence` | `552c5e7dcd6f4e88de99d3313360ad5a4e56df1f` | `552c5e7dcd6f4e88de99d3313360ad5a4e56df1f` (rev-parse) | ✅ |
| ws1-font-asset commit | `8e96d70965fce7d410e2374197d2fafe3a9fec34` | `8e96d70965fce7d410e2374197d2fafe3a9fec34` (type=commit; ancestor of HEAD: WS1-ANCESTOR-OK) | ✅ |
| WS2 triage commit | `4012f127f63cf0aad95e8c4c58bcb26426a676de` | `4012f127f63cf0aad95e8c4c58bcb26426a676de` (type=commit; **NOT an ancestor of HEAD** — see note below) | ✅* |
| Sealed baseline I3B_HEAD (seal target) | `4d69764b517be78eac1305c93c4fa8737abf8f5a` | `4d69764b517be78eac1305c93c4fa8737abf8f5a` | ✅ |
| Generator script `tools/gen-font8x16.py` (SHA-256) | `af52bd24b47554603c3e59e50838ce81fcea67911dea642fb54c6e7b2ed89673` | `af52bd24b47554603c3e59e50838ce81fcea67911dea642fb54c6e7b2ed89673` | ✅ |
| Regenerated font `kernel/src/font8x16.raw` (SHA-256) | `5b28d741221ef28317783e4129834ed0246d0d3a6814128dbf1ee70a232d943f` | `5b28d741221ef28317783e4129834ed0246d0d3a6814128dbf1ee70a232d943f` (size 1520 B) | ✅ |
| SeaBIOS source ref (`vgasrc/vgafonts.c`) | `81ec9ec0bcf45df11fb7f98339ec9036b546fca0` | recorded in `kernel/src/font8x16.PROVENANCE.md` (documentation row — upstream commit, not a local git object) | ✅ |
| MAIN HEAD (master) | `c63927e9c89fafd6459b513454129693ce4eff02` | `c63927e9c89fafd6459b513454129693ce4eff02` | ✅ |
| `kernel/logs/ws4/MANIFEST.sha256` | 105 entries, all verify | **105/105 OK, 0 FAILED** (`manifest-check.out`) | ✅ |

**WS2 note (`*`):** `4012f127f63cf0aad95e8c4c58bcb26426a676de`
("diag: WS2 bounded triage evidence at sealed baseline 552c5e7 …") exists in
the object store (type=commit) and its full hash matches the value recorded in
`kernel/logs/ws4/FINAL-SEAL.md`. It is **not** an ancestor of the sealed I3B
head `4d69764b…` nor of the evidence baseline `552c5e7d…`; it lives on the R2
development line (`branch --contains` → `r02b-i3ar2-linearizable`). FINAL-SEAL
lists it as a hash-chain *identifier* (triage record), not as an ancestor. The
value required by directive A is therefore provided and verified; ancestry is
documented as not-applicable rather than claimed.

## B. Gate chain parentage (recorded, from `git log --format='%H %P'`)

| Commit | Parent |
| --- | --- |
| `32e541feef76bc8be07027dba84db8928cf58b06` (S0 plan commit) | `1a91ceb104c8c0b7506672f744ea8ccfd12910dc` |
| `1a91ceb104c8c0b7506672f744ea8ccfd12910dc` (REVIEW/APPROVED) | `34822ca454b3580b170f0b48ac2f96b642e0e175` |
| `34822ca454b3580b170f0b48ac2f96b642e0e175` (C7 seal) | `7a5230747049f353358a3bba05cba24b377db30d` |
| `7a5230747049f353358a3bba05cba24b377db30d` (C6 gate HEAD) | `92a3f9e…` (C5) |

## C. Frozen-branch row (directive C, appended in S3)

| Item | Value |
| --- | --- |
| `frozen/phase4-inflight` WIP commit | `0956f7229b19813e8000e05fa6ece3698e1814a3` (exact msg: "wip: preserve pre-closure Phase 4 in-flight work (unreviewed, frozen)") |
| MAIN porcelain after freeze | 0 (S3) |
| MAIN HEAD after freeze | `c63927e9c89fafd6459b513454129693ce4eff02` (unchanged) |