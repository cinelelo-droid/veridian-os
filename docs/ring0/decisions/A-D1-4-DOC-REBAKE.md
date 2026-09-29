# A-D1-4 — manifest/doc-hash rebake after intra-amendment doc polish

Ordering record, not a new ABI decision. The A-D1-4 amendment
(`docs/ring0/decisions/A-D1-4-SHAREDFRAME-PROTECT.md`, §13 row
`w3-sharedframe-protect`) already names the row-78 surface
(`SYS_SHAREDFRAME_PROTECT` adjoined beside the kept
`SYS_DEVICE_RESERVED_78` alias, dispatch arm + re-aimed reserved
alternation). Two document edits landed *after* that amendment's
first gated bake and inside the same amendment's polish window —
the decision file gained its `## Referenced rows` index (the
row ↔ file cross-walk the scope check cites) and the freeze doc's
§2 gained the lineage sentence restoring the recorded twin-census
cells the merged §2 rewrite had compressed away. This marker only
names the resulting hash drift the gated regen requires be named:
the `[decisions]` sha256 row of `A-D1-4-SHAREDFRAME-PROTECT.md` and
the §2 doc-hash row of `docs/ring0/ABI-FREEZE-1.0.md`.

## Surface touched

- `docs/ring0/decisions/A-D1-4-SHAREDFRAME-PROTECT.md` — content
  sha256 row in `[decisions]` only (the `## Referenced rows`
  section adjoined; the amendment's wire surface is unchanged).
- `ABI-FREEZE-1.0.md` (docs/ring0/) §2 — census lineage prose and
  its doc-hash manifest row (the recorded `87 names / 80 rows` and
  `89 names / 83 rows` boundary cells restored beside the current
  `92 names / 84 rows` set; the current census itself unchanged).
  No const, arm, body, or reserved-row surface drifts beyond the
  A-D1-4-recorded row 78.
