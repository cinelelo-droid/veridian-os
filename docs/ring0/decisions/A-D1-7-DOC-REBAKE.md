# A-D1-7 — manifest/doc-hash rebake after corr-leg content correction

Ordering record, not a new ABI decision. The A-D1-7 amendment
(`docs/ring0/decisions/A-D1-7-SHAREDFRAME-UC-IOMEM.md`, §13 row
`w5-sharedframe-uc-iomem`) already names the row-82 semantic widening
(class-blind coverage resolution + the device-memory leaf attribute).
Corr leg `corr/w5-sharedframe-uc-iomem` (§13 errata row
`w5-sharedframe-uc-iomem-corr`) edited the decision file's content
inside the same amendment's correction window — the false
`SHAREDFRAME_MAP_GIANT` symbol corrected to `SHAREDFRAME_MAP_1G`, the
DMA-bound-window UC refusal bound named, the gigantic UC composition
documented, and the stored-granularity protect leaf-size select
recorded. This marker only names the resulting hash drift the gated
regen requires be named: the `[decisions]` sha256 row of
`A-D1-7-SHAREDFRAME-UC-IOMEM.md`.

## Surface touched

- `docs/ring0/decisions/A-D1-7-SHAREDFRAME-UC-IOMEM.md` — content
  sha256 row in `[decisions]` only (corr-leg corrections; the
  amendment's wire surface is unchanged — zero register-map, return,
  error-class, or flag-alphabet drift).
