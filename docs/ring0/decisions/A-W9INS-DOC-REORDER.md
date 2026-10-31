# A-W9INS-DOC-REORDER — §13 record-row reposition (rev lane ordering)

Ordering record, not a new ABI decision. The
`rev-w9-iommu-nested-shadow` leg landed its review artifacts
(`docs/reviews/REVIEW_W9_IOMMU_NESTED_SHADOW.md`, defect pins,
TRACK-U row, sidecar) and, in the same commit, repositioned the §13
record row `w9-iommu-nested-shadow` into lane order inside the §13
amendment record — a pure reorder: identical row set, zero cell or
text change, zero wire-surface change. The reorder shifts the
`w8-dma-bind-widen` and `corr-w8-dma-bind-widen` record rows one
position in the shared ordering (R-CONFC-5 positional drift).

This marker names that positional drift so the gated regen/replay
sees it covered: the reordered rows are `w9-iommu-nested-shadow`,
`w8-dma-bind-widen`, and `corr-w8-dma-bind-widen` (§13 amendment
record, mirrored by `docs/ring0/ABI-FREEZE-1.0.md` §13).

## Surface touched

- `conformance/abi-freeze-1.0.manifest.txt` — `amendments §13`
  section: positions of the `w9-iommu-nested-shadow`,
  `w8-dma-bind-widen`, and `corr-w8-dma-bind-widen` record rows only.
  Every row's cells and every other row are byte-identical — no
  register-map, return, error-class, flag-alphabet, or doc-hash
  drift.
- `docs/ring0/decisions/A-W9INS-DOC-REORDER.md` — this file's own
  `sha256:` row under `[decisions]` in the same manifest (marker
  landed in-tree at the drift commit; the row records its content
  hash only).
