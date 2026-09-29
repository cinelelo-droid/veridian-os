# A-D1-10 — manifest/doc-hash rebake after corr-leg content correction

Ordering record, not a new ABI decision. The A-D1-10 amendment
(`docs/ring0/decisions/A-D1-10-SHAREDFRAME-DMA-BIND-PERMS.md`, §13 row
`w6-dma-bind-perms`) already names the row-79 `RDX` defined-arg
widening (the `bind_perms` rights-tunable ceiling). Corr leg
`corr/w6-dma-bind-perms` corrected the decision file's content inside
the same amendment's correction window — F-W6DBP-REV-1's overclaim:
the empty-effective-perms refusal lands strictly before the PTE
commits and before the frame-side record is ever written (nothing
exists to unwind on that path); the post-commit `add_install`-failure
unwind is named as a separate clause. This marker only names the
resulting hash drift the gated regen requires be named: the
`[decisions]` sha256 row of `A-D1-10-SHAREDFRAME-DMA-BIND-PERMS.md`.

## Surface touched

- `docs/ring0/decisions/A-D1-10-SHAREDFRAME-DMA-BIND-PERMS.md` —
  content sha256 row in `[decisions]` only (corr-leg reword; the
  amendment's wire surface is unchanged — zero register-map, return,
  error-class, or flag-alphabet drift).
