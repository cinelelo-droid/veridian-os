# CORR-W25-SHARED -- corrective leg closing F-SHR-1..5

Lane `corr/w25-shared` branched off `wave1-integration` tip `123a2ebdc`
(the w25-audit-shared merge / PR #887). Zero edits inside the lane
window to any pin file other than the sanctioned `Re-aim
(corr-w25-shared)` surfaces riding the freeze commit above LANE_HEAD.

## Per-finding closure

- **F-SHR-1 (m)** -- inverted client window `client_min > client_max`
  never refused: the F-PMINT-4 `spawn_negotiate_version` gate now leads
  each negotiator's bounds check on assist (`client_min > client_max`),
  door, console, and vb (`peer_min > peer_max`). Live repro
  `assist_negotiate_version(2, 1) == Some(1)` -> `None`.
- **F-SHR-2 (m)** -- `BootInfo::is_valid` now asserts the covered
  entries: every `MemoryRegion` carries `size != 0` and a
  `start.checked_add(size)` non-wrapping span; every
  `reserved_ranges[..reserved_count]` pair is strictly `end > start`.
- **F-SHR-3 (n)** -- `pull_next` advances `pull_off` by
  `8.min(pull_len - pull_off)` (partial tail word, lands on pull_len);
  `arm_pull` clamps `len.min(s.pull_stage)` -- the new per-session
  `pull_stage` field is the session's own stage bound (in-tree
  `D3_BULK_MAX`; a smaller-stage provider lowers it at bind), not the
  wire band.
- **F-SHR-4 (n)** -- `iomem_chunk_size_bits` asserts
  `phys % 4096 == 0`; `window_chunk_count` runs
  `phys.checked_add(cursor)` and `cursor.checked_add(1u64 << bits)`.
- **F-SHR-5 (n)** -- `corroborate` refuses the whole slot run on the
  u16 ceiling: `checked_add` on every step + `slot == DDENV_SLOT_NONE`
  refused before each write; bail leaves EMPTY sentinel fields under
  zeroed counts.

## Discipline kept

- Heal in shared/src ONLY: seven files (assist/door/console/vb
  contract, boot_info, d3_session, ddenv). Zero kernel/src bytes.
- `defect_*` pins flip GREEN via REAL literals -- never weakened.
- `defect_*` fn bodies byte-verbatim vs the LANE_FORK blob.
- Ledger: five `| F-SHR-* |` rows flipped `| corr-w25-shared |
  MERGED |`; TRACK-U +1 END row; lib.rs x3; .gitignore negations;
  sidecar + evidence under `kernel/logs/corr-w25-shared/`.
- Sibling pins whose needles named healed-away literals re-anchored
  under `Re-aim (corr-w25-shared)` tags (8 files), each keeping its
  own assertion semantics against the healed form.

## Gates

- `cargo check -p veridian-shared` clean.
- Host pin gate (verbatim tail in sidecar): `cargo test --lib
  r_corr_w25_shared` + `--lib r_audit_shared`.
