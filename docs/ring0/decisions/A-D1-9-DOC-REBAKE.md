# A-D1-9 — manifest/doc-hash rebake after merge-wave doc union

Ordering record, not a new ABI decision. The A-D1-9 amendment
(`docs/ring0/decisions/A-D1-9-SHAREDFRAME-DMA-UNBIND.md`, §13 row
`w7-sf-dma-unbind`) already names the row-85 lifecycle counterpart
(drain-by-record + recorded-device clear). The merge into
`wave1/integration` unioned the freeze doc's §2 census-lineage
paragraph (the A-D1-9 boundary clause adjoined beside A-D1-10 and
A-D1-11) and the §13 record rows from both parent chains (A-D1-11
device-set and A-D1-9 unbind + corrective), so the committed
manifest's §2 doc-hash and §13 row ORDER drifted without any
wire-surface change. This marker only names the resulting manifest
drift the gated regen requires be named: the §2 doc-hash cell, the
§13 amendment-row ordering, and the `[decisions]` sha256 rows of
`A-D1-9-SHAREDFRAME-DMA-UNBIND.md`,
`A-D1-11-SHAREDFRAME-DMA-MULTI-DEVICE.md`, and
`A-D1-11-DOC-REBAKE.md`.

## Surface touched

- `conformance/abi-freeze-1.0.manifest.txt` — the freeze doc
  (`ABI-FREEZE-1.0.md`) `[doc-hashes docs/ring0/ABI-FREEZE-1.0.md]`
  section: `§2 sha256` cell +
  §13 amendment-row ordering only (merge union; the amendments'
  wire surface is unchanged — zero register-map, return,
  error-class, or flag-alphabet drift).
- `docs/ring0/decisions/A-D1-9-SHAREDFRAME-DMA-UNBIND.md`,
  `docs/ring0/decisions/A-D1-11-SHAREDFRAME-DMA-MULTI-DEVICE.md`,
  `docs/ring0/decisions/A-D1-11-DOC-REBAKE.md` — `[decisions]`
  content sha256 rows carried forward (doc text union at merged
  tip).
