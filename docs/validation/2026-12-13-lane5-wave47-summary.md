# Lane 5 (Bridge) — wave47 final summary

Branch `orch47/lane5`, base `b7e0cbf0c`, frozen at `373d38988` before this
doc. Thirteen commits, host-TESTED only: nothing BOOTED, no Linux app
executed, dispatch semantics unchanged. No production defect was found in
dispatch/session behaviour during the wave; the production work is additive
pure validators and §6 error mappings for the future codec.

## Commits (13)

### Production (additive, pure, `const fn` where applicable)

| Commit | Change |
|---|---|
| `13d918d62` | Cross-field tail-fit validator: `check_tail_fit`, `check_export_name_fit`, `check_err_detail_fit`, typed `VbBoundErr::TailExceedsPayload`, prefix constants pinned to §5 minima. Closes the gap where a declared variable tail could exceed the payload while every individual validator passed. |
| `09074f44c` | Composed single entry `check_op_frame_lengths(class, op, payload_len, tail_len)` with documented precedence (§5 op-space → §2 payload oversize → EXPORT/ERR tail cap → cross-field fit, slack allowed) and `VbFrameLenErr::{Op,Bound}` layer distinction. |
| `5d7270fd7` | §6 ERR mapping for length refusals as pure exhaustive functions (`vb_op_error_code`, `vb_bound_err_code`, `vb_frame_len_err_code`); no wildcard arms, so a new refusal variant breaks compilation until its code is decided. |
| `699940645` | HELLO version-refusal §6 mapping `vb_version_error_code` (all 4 variants → `VB_ERR_UNSUPPORTED_VERSION`); `on_hello` now uses it as single source, behaviour identical. |
| `00ac2c547` | Route-error §6 mapping `vb_route_error_code` (`UnknownClass` → 3, `UnknownFamily`/`FamilyNotInClass` → 4); census audit updated in the same commit. |

### Test-only (pins; no production change)

| Commit | Family pinned |
|---|---|
| `b30dcadef` | Inconsistent-flag forged `Ready` sub-states (+5): which single flag each dispatch gate actually reads. |
| `679ad3148` | Length-validator composition §2×§5 (+4), including the explicit cross-field gap pin later closed by `13d918d62`. |
| `c082dafec` | FUNC correlation no-expiry (no timeout in dispatch; abandonment is epoch end only) and cross-pair tag independence (same tag in Ping and FuncReq). |
| `e7317f8d7` | Export/attach lifecycle composition in one epoch with inflight preserved then forgotten on detach; one mint per epoch. |
| `373d38988` | BYE/close epoch composition: phase-1 refusals all `BadState`, phase-2 all `TerminalClosed`, re-entry is a fresh session minting 1 again. |

### Doc-only

| Commit | Change |
|---|---|
| `c76f70640` | Codec-implementer guide for `check_op_frame_lengths` in the `vb_frame_bounds` module header. |
| `68a5a3a58` | Wave47 census audit — integrator flip list (`2026-12-13-lane5-wave47-census-audit.md`). |
| `1054f1333` | Align `vbridge_contract`, `vb_frame_bounds` and `vb_decide` documentation on the composed validator, precedence and §6 mapping; constants verified single-sourced by grep, no contradiction found. |

## Final census

Measured on a standalone copy of `shared/src` with pinned
nightly-2026-09-02 (in-tree host tests hit the E0152 build-std trap):

- `vb_decide`: **168** passed (was 155, +13)
- `vb_frame_bounds`: **17** passed (was 6, +11)
- shared suite total: **224** passed / 0 failed
- r01a delta from Lane 5 alone: **+24** (+13 vb_decide, +11
  vb_frame_bounds, both included via `#[path]` in
  `kernel/tests/r01a-host/src/lib.rs`), before other lanes' deltas.

## Integrator flips (exact)

vb_decide census 155 → 168, exactly three pins:

1. `kernel/tests/r01a-host/src/lane8_wave35_pins.rs:704` — `155 -> 168`,
   message wave47 +13.
2. `kernel/tests/r01a-host/src/lane8_wave38_pins.rs:149` — `155 -> 168`,
   message wave47 +13.
3. `kernel/tests/r01a-host/src/lane8_wave39_pins.rs:136` — `155 -> 168`,
   message wave47 +13.

Derivations (pre-wave35 baseline stays 124):

4. `kernel/tests/r01a-host/src/lane8_wave35_pins.rs:712` —
   `155 - 31 == 124` → `168 - 44 == 124`.
5. `kernel/tests/r01a-host/src/lane8_wave39_pins.rs:137` —
   `155 - 31 == 124` → `168 - 44 == 124`.

No census pin exists for `vb_frame_bounds` (6 → 17) or for the shared
total (224); nothing to flip there. The wave47 dashboard entry should
record vb_decide 168, vb_frame_bounds 17, shared 224. Full audit:
`docs/validation/2026-12-13-lane5-wave47-census-audit.md`.

## Deferred / not done

- **Codec (ADR-0016) still deferred.** Nothing reads `name_len`, ERR
  detail length, or any field from wire bytes; framing and the session
  machine on the wire do not exist yet.
- **No call site yet.** `vb_decide::dispatch` carries no lengths
  (EXPORT/ERR variants hold no `name_len`/detail), so
  `check_op_frame_lengths` and the §6 mapping functions have no existing
  caller to wire into. When the codec lands, it should call
  `check_op_frame_lengths` once before dispatch and map refusals through
  the `vb_*_code` functions — see the module-header guide in
  `shared/src/vb_frame_bounds.rs`.
- The composed validator does not impose exact fixed-layout lengths,
  reserved-field or echo checks; those remain codec responsibilities.
- Runtime legs are unobserved: no guest, no Linux application, no bridge
  traffic has executed. Status remains host-TESTED only.
