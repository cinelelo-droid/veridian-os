# A-D1-11 — manifest/doc-hash rebake after merge-wave doc union

Ordering record, not a new ABI decision. The A-D1-11 amendment
(`docs/ring0/decisions/A-D1-11-SHAREDFRAME-DMA-MULTI-DEVICE.md`,
§13 row `w7-iommu-multi-device`) already names the row-84 defined-
coverage widening (bound device-set programming). The merge into
`wave1/integration` unioned the SharedFrame doc blocks and the §13
record rows from both parent chains (A-D1-10 `bind_perms` and A-D1-11
device-set), so the committed manifest's §13 row ORDER and the
doc-hash cells drifted without any wire-surface change. This marker
only names the resulting manifest drift the gated regen requires be
named: the §13 amendment-row ordering and the `[decisions]` sha256
rows of `A-D1-10-SHAREDFRAME-DMA-BIND-PERMS.md` and
`A-D1-11-SHAREDFRAME-DMA-MULTI-DEVICE.md`.

## Surface touched

- `conformance/abi-freeze-1.0.manifest.txt` — §13 amendment-row
  ordering + doc-hash cells only (merge union; the amendment's wire
  surface is unchanged — zero register-map, return, error-class, or
  flag-alphabet drift).
- `docs/ring0/decisions/A-D1-10-SHAREDFRAME-DMA-BIND-PERMS.md`,
  `docs/ring0/decisions/A-D1-11-SHAREDFRAME-DMA-MULTI-DEVICE.md` —
  `[decisions]` content sha256 rows carried forward (doc text union
  at merged tip).
