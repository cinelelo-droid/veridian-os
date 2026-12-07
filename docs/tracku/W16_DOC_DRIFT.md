# W16-DOC-DRIFT -- closes REVIEW-REVISAO1's **M-1**, **M-3** and **m-4**:
the normative boundary contract understated the syscall surface by
fifteen rows, a gated cell asserted a bound discharged nine days before
the review's HEAD, and the userland-manifest checker's expected roster
outgrew its table. Docs/tooling corrective -- zero `kernel/src` or
`shared/` wire-surface bytes; every fix is prose or the host-side
checker, and the frozen claims it corrects are amended, never silently
rewritten.

## 1. M-1 -- the boundary contract vs the manifest (rows 78-92)

The review (**E9**/**E11**): `docs/ring0/R0_14_BOUNDARY_1.0.md`'s S-6
cell says "the 75-row frozen ABI ... reserved-unknown **78, 79**
(`u64::MAX`)" and G-12 repeats "reserved-unknown **72/78/79**", while
`conformance/abi-freeze-1.0.manifest.txt` -- the machine-derived
authority `tools/check-abi-freeze.sh` regenerates byte-identical --
carries rows to **92**, each with a `kernel/src/syscall/mod.rs`
dispatch arm.

The corrective (REVISAO1's owner is the boundary doc, append-only per
the amendment discipline):

- **§9 -- Normative corrective amendments** appended at the doc's END:
  an `| id | lands on | corrective | authority |` table whose **AMD-1**
  row enumerates all fifteen post-75 rows -- 78 `SYS_SHAREDFRAME_PROTECT`,
  79 `SYS_SHAREDFRAME_DMA_BIND`, 80 `SYS_TCB_EXIT_STATUS`,
  81 `SYS_SHAREDFRAME_DERIVE`, 82 `SYS_SHAREDFRAME_MAP`,
  83 `SYS_SHAREDFRAME_UNMAP`, 84 `SYS_SHAREDFRAME_DMA_PROGRAM`,
  85 `SYS_SHAREDFRAME_DMA_UNBIND`, 86 `SYS_SHAREDFRAME_DMA_WIDEN`,
  87 `SYS_TCB_SET_IPC_BUFFER`, 88 `SYS_IRQ_CONTROL`, 89 `SYS_NBSEND`,
  90 `SYS_NBRECV`, 91 `SYS_REPLY`, 92 `SYS_TCB_BIND_NOTIFICATION` --
  and tells **the alias-pair story**: arming a reserved row never
  renumbers it; `SYS_DEVICE_RESERVED_78: u64 = 78` stays declared
  beside `SYS_SHAREDFRAME_PROTECT: u64 = 78` (same for 79), the
  pairing rows 71-77 already use.
- S-6 and G-12 keep their committed prose verbatim and gain
  `<!-- Amended (w16-doc-drift, REVISAO1 M-1): ... -->` markers
  pointing at §9 -- the same in-cell amendment convention the cell
  already carries (`<!-- Re-aim (merge-w2-vcpu-sregs-72) -->`).
- §4.3's "Reserved rows" verification row notes rows 78/79 armed
  post-freeze with the §9 pointer.

Verified at this lane's head: all fifteen `SYS_` names exist in the
manifest's syscall consts with the alias pairs intact, and all fifteen
dispatch arms exist in `kernel/src/syscall/mod.rs` (78@`:8206`,
79@`:8088`, 80@`:7942`, 81@`:7966`, 82@`:7996`, 83@`:8065`, 84@`:8119`,
85@`:8166`, 86@`:8230`, 87@`:2838`, 88@`:8271`, 89@`:1328`, 90@`:1552`,
91@`:6103`, 92@`:2929`).

## 2. M-3 -- G-13's discharged unmap->reclaim bound

The review (**E20**/**E21**): G-13's cell still claimed "zero in-tree
`virtio_dma_unmap` callers post-39.4", but `28af08bde` (phase41 41-ev)
landed the first in-tree `SYS_VIRTIO_DMA_UNMAP` consumer --
vmm_smoke's `vblk_ev_unmap_reclaim` arc, callers at
`vmm_smoke/src/pt_leg.rs:1195/1216/1224` -- nine days before the
review's HEAD, and w1-dma-unmap-tcg ran the TCG leg.

Updated **in place** -- a live contract cell, not a frozen claim:

- The G-13 cell's carry clause now reads **discharged** with the
  retiring commit + consumer locations named; the bound text stays
  quoted inside the clause so the record keeps what was retired.
- §4.3's row disposition flips `open` -> `**discharged** -- landed
  `28af08bde``, still mapping to G-13.
- `docs/ring0/R0_14_GATE_AUDIT.md` is left **unedited**: r42_6's
  doctrine is that the audit stays a point-in-time snapshot, and the
  committed w1 + rev-w1 pins bind its carry-row text verbatim --
  `PLAN-PHASE42.md`'s "Re-dispositioned at 42.6 ... landed `28af08bd`"
  row already carries the authoritative disposition.

## 3. m-4 -- manifest.py's expected roster

The review (**E35**): `tools/manifest.py check` printed "all **16**
expected members declared" while `members` emitted **21** rows. Cause:
`EXPECTED` was a stale table -- `bulkread`, `fsbind`, `fsprobe`,
`pmprobe`, `echo` were added to `manifest/userland.toml` after the
roster froze, so `check` neither validated their `kind`/`run`/`elf`
pairing nor counted them. Fix the tool, not the count: `EXPECTED`
grows the five missing `"program"` rows, `check` now validates all 21
and prints "all 21 expected members declared" (exit 0, verified).

## 4. What the pins re-derive

`kernel/tests/r01a-host/src/r_w16_doc_drift.rs`:

1. `amendment_names_all_fifteen_rows` -- §9 exists; all fifteen
   `SYS_` names + the `SYS_DEVICE_RESERVED_78/79` alias pairs present;
   the amended-not-rewritten markers present while the historical
   "75-row" / "reserved-unknown" claims stay verbatim.
2. `g13_unmap_carry_discharged` -- the G-13 cell slice carries
   `discharged` + `28af08bde` + the pt_leg.rs cites and no longer
   asserts the bound as open; §4.3's row disposition flipped.
3. `manifest_expected_covers_full_roster` -- `EXPECTED` names all 21
   live members and `python3 tools/manifest.py check` re-derives
   "all 21 expected members declared" (exit 0).
4. `review_addendum_rows_closed` -- the addendum's M-1/M-3/m-4 Closed
   rows + the carried-forward line no longer names them.
5. `doc_drift_bookkeeping` -- TRACK-U END row / lib.rs END decl /
   sorted MODS+ROWS admits / lane doc + sidecar exist / zero lane
   markers inside production trees.

## 5. Discipline kept

- Zero `kernel/src`, `shared/`, `init/src`, `bootloader/src`,
  `vmm_smoke/` bytes -- the only code-path-adjacent file touched is
  `tools/manifest.py` (host-side checker, off every frozen surface).
- Frozen claims amended, never silently rewritten: S-6/G-12 prose
  verbatim under `<!-- Amended -->` markers; the gate audit's §5 row
  untouched under its committed pins; REVIEW-REVISAO1's findings text
  untouched under an append-only addendum.
- US-ASCII on authored text (`--`, `->`); `§` matches the doc's own
  vocabulary; the `→`/`–` forms remain only where committed cells
  carry them verbatim.

## 6. Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo> cargo
  test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml --lib`
  -- the lane-recorded serial suite.
- `python3 tools/manifest.py check` / `members` -- the m-4 gate itself.
- `bash tools/check-abi-freeze.sh` -- zero `shared/` bytes touched.
- `cargo check -p vmm_smoke --target x86_64-unknown-none`.
- `rustfmt +nightly-2026-09-02 --edition 2021` on touched files only.

Verbatim tails + expected-red classification:
`kernel/logs/solo-integration/w16-doc-drift.cmd.txt`.

## 7. Frontier / parked

The other REVIEW-REVISAO1 findings stay carried -- **C-1** (root
causes A and B), **m-1**, **m-2**, **m-3** -- named verbatim in the
review's corrective addendum. Noted, not in scope: the S-2 cell's
"18 members at HEAD" enumeration predates `echo` (the same stale-count
class as m-4, on the doc surface the review did not flag); the ABI
surface's `SYS_DEVICE_RESERVED_*` alias convention is now §9-normative.

## 8. S06 re-verification (static, 2026-12-07)

The S06 runner wave census listed this module as `7 failing tests`. Re-read
statically at the S06 integration tip (`r_w16_doc_drift.rs` is sha-identical to
the recorded copy), the module contains **five** tests and all five pass:

- `amendment_names_all_fifteen_rows` -- every section-9 needle, marker count 2.
- `g13_unmap_carry_discharged` -- G-13 cell discharged, section 4.3 row, audit snapshot verbatim.
- `manifest_expected_covers_full_roster` -- `manifest.py members` = 21 lines; `check` reports `all 21 expected members declared`.
- `review_addendum_rows_closed` -- three Closed addendum rows; carried-forward list clean.
- `doc_drift_bookkeeping` -- TRACK-U END row (`corr-e2e-plt6`) and lib.rs END decl (`r_sec_regress1`) both admitted; `w16-doc-drift` row/mod admitted; lane doc + sidecar present; zero lane markers in production trees.

No pin was changed: there is no failing test to re-derive. The last recorded
failure of this module (`doc_drift_bookkeeping` at `rev-w25-futex-waitv`) was
the END-row admit before `corr-e2e-plt6` landed in `lib.rs` ROWS. A live run
should confirm 5/5 green.
