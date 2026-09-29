# W3 lane: SharedFrame protect door — demote-only (A-D1-4)

Lane `feat/w3-sharedframe-protect`, base `wave1/integration` @ `759ecd37`.

## What landed

The A-D1-1 named out-of-scope item — "a `SYS_SHAREDFRAME`-protect/
reprotect door (write→read downgrade of an installed page)" — is
armed on reserved ABI row **78** as `SYS_SHAREDFRAME_PROTECT`
(`docs/ring0/decisions/A-D1-4-SHAREDFRAME-PROTECT.md`). The door
tightens the rights of every LIVE install of one window page:

- **Wire shape** — RDI = SharedFrame cptr (WRITE required — the map
  door's writable-authority gate verbatim), RSI = the window page's
  `gpa_base` (4 KiB-aligned, inside `[gpa_base, gpa_end)`), RDX = the
  new `FRAME_MAP_*` rights word in / the installs re-protected count
  out. Refusals ride the family's classes (`CapSpace`/
  `InvalidArgument`/`InvalidGpa`/`InvalidMapping` → `u64::MAX` on the
  wire).
- **Demote-only** — `rights` must be a subset of every live install's
  recorded `map_flags`; a widening bit refuses the whole call before
  any PTE or record is touched (two-pass: classify → subset check →
  execute). `FRAME_MAP_EXEC` and unknown bits refuse outright.
- **Page-granular** — `SharedInstall` records the resolved `gpa` at
  map time, so the door selects exactly the installs of ONE window
  page regardless of later gmem remaps; sibling pages' installs keep
  their rights word.
- **Consult discipline** — the A-D1-1 sweep verbatim per record:
  Destroyed owner → both stale records drop; NeverRegistered → fail
  closed; a shootdown-pending record takes the retry leg (ACK
  discriminates the leaf — still-ours ⇒ keep the pair, mark cleared;
  absent ⇒ drop the pair — corrective re-aim
  (corr-w3-sharedframe-protect)); a live registered vspace takes `reprotect_page_expect`
  — the F-MM-1-8 conditional re-flag (phys-match + flag swap +
  Protect shootdown inside one `PAGE_TABLE_EDIT_LOCK` hold, so the VA
  never presents an unmapped instant). `ShootdownFailed` writes the
  committed demotion into both paired records, marks the frame record
  pending ("invalidation owed on a live leaf"), and refuses
  (idempotent, re-runnable). On success BOTH paired
  records' `map_flags` rewrite in the same pass the PTE does.

No new cap type. The dispatch arm sits beside the SharedFrame family
arms; the reserved alternation is re-aimed `78|79` → `79` (refusal
body byte-identical). `SYS_DEVICE_RESERVED_78` stays a declared
dual-name alias — the rows-71–77 convention. libveridian exposes
`sharedframe_protect(sf_cptr, gpa_base, rights)`.

ABI surface: +1 row on both twin ABI files, `arms = 82` /
`members = 84` (membership drift only — the armed row replaces a
reserved member); the §8 amendment records every drifted surface row
and the manifest was rebaked through the gated `--amend` regen.

## Out of scope (named honestly in the amendment)

- Rights widening — a different authority question (the holder could
  re-arm pages the install owner demoted); needs its own amendment.
- Per-VA/per-install selection — `gpa` names the window page; demoting
  one vspace's install but not another's is deferred.
- Reprotect across shared windows — installs of OTHER windows covering
  the same gmem page are untouched (installs are keyed to their
  window).
- The F-20-4 corner the door inherits from the row-10 `SYS_FRAME_PROTECT`
  shape: a wedged Protect shootdown leaves the leaf re-flagged (demoted)
  with the record pending. Corrective re-aim (corr-w3-sharedframe-protect):
  the retry leg no longer drops the pair under a live leaf — pending on a
  still-present leaf means "invalidation owed"; the ACK clears the mark
  and the pair keeps the committed demoted word (a leaf already gone
  resolves through the F-20-4 drop). Row 10's own leg gained the same
  leaf-state discrimination in `unmap_frame_translations`.

## Evidence shape

host-model only — no hardware claim. The pins run the production
`CapabilitySpace` door body verbatim; the host-model
`PageTableManager` gained a `TRANSLATION_FLAGS` mirror (the A-D1-4
model addition) so tests observe the PTE rights word itself, not just
the records: writable install → RO demote on the leaf AND both records
in one pass; page-exact selection across a 2-page window; every
refusal shape; the wedged-shootdown leg and the Destroyed-owner stale
leg. On metal the same code paths are the ones the door runs.
