# SANDBOX-DRIFT-1 — C2-VFS Campaign Drift Inspection

Date: 2026-08-29
Worktree: `veridian-c2-vfs-wt`
Branch: `phase5-vfs` (forked from `phase5-reconciled` @ `bfe2b2f`)
Campaign artifacts root: `kernel/docs/phase5/vfs/` + `kernel/logs/phase5/vfs/`

## 1. Sandbox under inspection

| Item | Value |
|---|---|
| Sandbox repo | `/mnt/c/Users/leo1l/veridian-vfs-proto-sandbox` |
| Sealed tag (annotated) | `phase-4h-complete` → tag obj `06b9ff7b60f7b127bd780a0230d57b0d69344baa` |
| Sealed commit | `8babec2548a9662358a0795f1be2ffddafffb9c9` ("phase 4H: add attenuated capability delegation") |
| Drift +1 commit | `c04034e238a4b1acb800988eaacff9fd91543059` ("source(vfs): freeze reconstructed Stage 7G.R1") |
| Drift branch | `vfs-stage7g-r1-source-freeze` |

## 2. Drift classification

**CLASSIFICATION: CODE (not evidence-only)**

The drift commit `c04034e` modifies 11 files in `src/` and docs:

| File | Δ lines (approx) |
|---|---|
| `src/server.rs` | +21.5k / large rewrite |
| `src/client.rs` | +2.0k |
| `src/mock_transport.rs` | +1.153 (new file) |
| `src/inprocess_transport.rs` | +920 (new file) |
| `src/ipc.rs` | +930 |
| `src/fd_table.rs` | +945 |
| `src/security.rs` | +119 |
| `src/lib.rs` | +17 |
| `PORT_MANIFEST.md` | +128 |
| `README.md` | +149 |
| `VFS_PROTO.md` | +350 (new) |

Total: **+22.758 / -5.531** across 11 files.

Additional uncommitted working-tree modifications exist on top of the seal
(detached HEAD at `8babec2`): +15.946 / -15.205 across 8 files. These are
**also CODE** and overlap the drift commit's files. They are NOT adopted by
this campaign — only the committed drift `c04034e` is in scope, via the
canonical import in `vfs-integration` (see §3).

## 3. `#[test]` accounting (per architect decision Q2 = C)

| State | `#[test]` count | Source |
|---|---|---|
| Seal `8babec2` | 825 | `git grep -h '#[test]' 8babec2 -- src/` |
| Drift `c04034e` | 1169 | `git grep -h '#[test]' c04034e -- src/` |
| **Δ (drift over seal)** | **+344** | arithmetic |

**Campaign gate = 1169 `#[test]` mounted host-only**, accounted as
825 (seal baseline) + 344 (drift) = 1169. Per-file provenance table is
in `kernel/docs/phase5/vfs/PROVENANCE-PER-FILE.tsv` (Step-1 artifact).

## 4. Adoption decision (R4 stop-and-ask resolved)

Per architect decision (Q1 = A with condition): the drift `c04034e` is
**pre-approved via canonical import** in the `vfs-integration` branch
(`7d459be6`), which is the designated starting point for this campaign.
The condition — Step-1 must verify `IMPORT-MANIFEST.tsv` confirms
byte-identical import of each drift file — has been satisfied
**independently** in Step-0:

```
verified=17  failures=0
```

All 17 canonical files (Cargo.toml, examples/sizes.rs, 15 src/*.rs)
have `canonical_sha256 == target_sha256` AND `byte_match=true` in the
manifest, AND an independent `sha256sum` re-computation against the
on-disk files in `veridian-os-vfs-integration-worktree` matches the
manifest's `target_sha256` for all 17.

Evidence: `kernel/logs/phase5/vfs/step0/import-manifest-verify.txt`

## 5. Disposition

**SANDBOX-DRIFT-1: CODE drift, pre-approved via canonical import.**

- The drift commit `c04034e` is CODE (not evidence-only).
- It is adopted via the `vfs-integration @ 7d459be6` starting point,
  where it was imported canonically (byte-identical, 17/17 verified).
- The uncommitted working-tree drift in the sandbox is NOT adopted.
- R4 stop-and-ask satisfied; architect authorized use of
  `vfs-integration @ 7d459be6` as base.
- Cargo.lock change authorized (Q3 = A): only the new
  `veridian-vfs-proto 0.1.0` entry, zero external dependencies.
- Crate name kept as `veridian-vfs-proto` (Q4 = A).
