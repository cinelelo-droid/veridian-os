# A-30-1 merge doc re-bake (§2 census correction)

**Row class.** Record-class — no wire shape changes. Filed at the
`wave1/integration` merge of `feat/w2-vcpu-sregs-72` +
`rev/w2-vcpu-sregs-72`.

**What drifts.** `docs/ring0/ABI-FREEZE-1.0.md` §2 — the census
sentence's dispatch arm-pattern member count is corrected **82 → 81**
(the lane landed §2's "75 implemented rows / 0–66, 70–77" prose but
left the member count at its pre-amendment value; the review's F-2
doc-level finding is closed at merge time per the integrator recipe).
§2's doc-hash row is re-baked to match.

**Authority.** §8 bookkeeping — the A-30-1 amendment
(`docs/ring0/decisions/A-30-1-VCPU-SREGS.md`, §13 row `a-30-1`)
already names the row-72 surface change; this marker only covers the
§2 census-text drift that the gated regen path requires be named.

## Surface touched

`ABI-FREEZE-1.0.md` (docs/ring0/) §2 — the census sentence only
(arm-pattern member count 82 → 81); the §2 doc-hash manifest row is
re-baked. No row, arm, body, or const surface drifts.
