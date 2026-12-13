# Lane 5 wave47 census audit (integrator flips)

Static audit at `orch47/lane5` HEAD `c76f70640` (base `b7e0cbf0c`),
updated through the thirteenth lane5 task (BYE/close epoch composition).
Counts below are grep-measured and suite-verified (standalone
shared copy, pinned nightly: vb_decide 168, shared 224). Pin files were NOT edited (Lane 8 / integrator scope);
this doc lists every flip the integrator must make when merging lane5.

## Ground truth after lane5 wave47 commits

`#[test]` counts measured by grep in `shared/src/`:

| file | tests |
|---|---|
| vb_decide.rs | 168 (was 155, +5 forged-Ready, +2 version-code, +2 route-code, +2 correlation, +1 lifecycle composition, +1 BYE/close epoch composition) |
| vb_frame_bounds.rs | 17 (was 6, +4 composition, +2 tail-fit, +3 composed entry, +2 §6 mapping) |
| boot_file.rs | 6 |
| boot_info.rs | 3 |
| g3_contract.rs | 2 |
| kernel_window.rs | 4 |
| ldd_app_contract.rs | 10 |
| pte_audit.rs | 5 |
| run_exit_duty.rs | 5 |
| vbridge_contract.rs | 4 |
| **shared total** | **224** |

## Required flips (vb_decide census 155 -> 168)

Exactly three census pins, all `count(&vb, "#[test]") == 155`:

1. `kernel/tests/r01a-host/src/lane8_wave35_pins.rs:704`
   `155 -> 168`; extend the message with wave47 +13.
2. `kernel/tests/r01a-host/src/lane8_wave38_pins.rs:149`
   `155 -> 168`; extend the message with wave47 +13.
3. `kernel/tests/r01a-host/src/lane8_wave39_pins.rs:136`
   `155 -> 168`; extend the message with wave47 +13.

Derivation pins (pre-wave35 baseline stays 124; subtrahend grows by 13):

4. `kernel/tests/r01a-host/src/lane8_wave35_pins.rs:712`
   `155 - 31 == 124` -> `168 - 44 == 124`
   (message: append `+13` wave47 to the lane5 waves35-46 list).
5. `kernel/tests/r01a-host/src/lane8_wave39_pins.rs:137`
   `155 - 31 == 124` -> `168 - 44 == 124` (same message update).

No other derivation references 155 (grep `155 -`, `- 155` over
`kernel/tests/r01a-host/src/` returns only the two lines above).
Historical comments above the pins (wave35:694 "census is 127",
wave38:140 "holds 132", wave39:127 "holds 135") describe their own
wave's measurement and need no flip.

## vb_frame_bounds (6 -> 17): no pin exists

- No census pin references vb_frame_bounds test counts anywhere in
  `kernel/tests/` or `docs/` (grep `vb_frame_bounds` in pins returns
  only the module include and r_l5_bridge usage below).
- `kernel/tests/r01a-host/src/lib.rs:43-44` includes
  `shared/src/vb_frame_bounds.rs` via `#[path]`, and `:50-51` does the
  same for vb_decide.rs, so both modules' tests also run inside the
  r01a suite. Integrator expectation: r01a total rises by **+24 from
  lane5 alone** (+13 vb_decide, +11 vb_frame_bounds), before other
  lanes' contributions. Any r01a-total census pin must absorb this.

## Shared total (224): no pin exists

No pin references shared-suite totals 205/209/211/214/216/218/220/222/223/224 (grep over
`kernel/tests/r01a-host/src/` filtered to shared/vb: no hits; the
only `209` hits are FuncReq request_id literals in
lane8_wave34_pins.rs:1066/1140/1142). Dashboard text may record
`shared 224` fresh; nothing to flip.

## VbBoundErr::TailExceedsPayload (new variant, 5 -> 6 variants)

- Outside `shared/src/vb_frame_bounds.rs`, `VbBoundErr` is referenced
  only in `kernel/tests/r01a-host/src/r_l5_bridge.rs:200` (import)
  and `:211/:216/:221/:226/:231` (assertions on the five original
  variants). All remain valid; none is an exhaustive match.
- No variant-count census pin exists (grep variant count/census in
  lane8 pins filtered to vb/bound: no hits).
- No exhaustive `match` on VbBoundErr exists tree-wide, so the new
  variant breaks no compilation. `TailExceedsPayload` is referenced
  only inside vb_frame_bounds.rs itself.

## Docs

`docs/orchestration-2026-12-09.md:1901,1903` record wave46 state
(vb 150->155, shared vb_decide 155) — historical, no flip; the
wave47 dashboard entry should record vb_decide 168,
vb_frame_bounds 17, shared 224.
