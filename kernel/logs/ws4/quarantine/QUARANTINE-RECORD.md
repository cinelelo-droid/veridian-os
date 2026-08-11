# WS4 — Opaque font asset quarantine record

Date: 2026-08-11 (UTC)
Worktree: `/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-phase1-integration`

## Asset

| Field | Value |
| --- | --- |
| Original path | `/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os/kernel/src/font8x16.raw` (MAIN working tree, untracked + ignored by `*.raw`) |
| Original SHA-256 | `cef4087334a3af69cd8c435d87a08cc565356af1e9bc0318d72739eb3f393e50` |
| Quarantine destination | `/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-quarantine/font8x16.raw.cef40873` |
| Destination SHA-256 | `cef4087334a3af69cd8c435d87a08cc565356af1e9bc0318d72739eb3f393e50` (unchanged by move, verified) |
| Reason | Directive Step 1.3 — opaque, provenance-unverifiable asset; superseded by the committed deterministic generator output `5b28d741221ef28317783e4129834ed0246d0d3a6814128dbf1ee70a232d943f` |
| Traceability | `kernel/logs/font-asset/MANIFEST.sha256` (traceability line: `cef4087334a3af69cd8c435d87a08cc565356af1e9bc0318d72739eb3f393e50  kernel/src/font8x16.raw (original untracked bytes, provenance unverifiable)`) and `kernel/src/font8x16.PROVENANCE.md` (WS1 Option B resolution record) |

## Procedure

1. Pre-move MAIN working tree `git status --porcelain` count = 22 (unchanged by this action; the file was untracked + ignored, so it never appeared in porcelain).
2. `sha256sum` of the source file confirmed `cef40873…` before the move.
3. `mv` performed as the ONLY modification to the MAIN working tree.
4. Post-move `sha256sum` confirmed the destination bytes are identical.
5. Post-move MAIN porcelain count = 22 (asserted invariant preserved).

## Disposition

The quarantined binary lives OUTSIDE the repository at the destination path above and is never committed. The kernel's hard build dependency (`include_bytes!("font8x16.raw")` at `kernel/src/framebuffer.rs:35`) is satisfied on this branch by the committed, provenance-resolved asset `5b28d741…` (ws1 merge `8e96d70`).