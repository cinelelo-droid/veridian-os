# Lane 8 Wave-8 verification — integrated tip `d605ef963`

Fresh verification (this lane changed no L1/L3/L4/L5 production
code): test-only additions plus this report, on branch
`orch2/lane8-verify8` from `d605ef963` in worktree
`/home/leonardo/wt/lane8w3`. Worktree was clean at start
(`orch2/lane8-verify7` at `517c2a478`, checked out to the new
branch from `d605ef963`). No QEMU run (QEMU absent); no BOOTED or
INTERACTIVELY-VALIDATED claim anywhere in this report. All host
gate commands ran from `/tmp` with `CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target` (shared target)
unless quoted otherwise.

Scope: the four Wave-8 changes named in the lane task over base
`560f9bec9` (dashboard `d605ef963` and integration pin-fix
`1393f8dd3` excluded) — Lane 3 CONFIGURE funnel re-walk (commit
`688529317`, merge `3516c52a6`), Lane 1 host-side
`WireLoopbackTransport` (commit `3896bae6c`, merge `cc8da99fa`),
Lane 4 bzImage payload range + entry alignment (commit
`0f8ca00a9`, merge `093218414`), and Lane 5 pure VB1 HELLO session
(commit `e35f06b69`, merge `0436d69e0`). New machine pins live in
`kernel/tests/r01a-host/src/lane8_wave8_pins.rs` (13 tests),
registered in `kernel/tests/r01a-host/src/lib.rs`.

## Verdicts

| Item | Verdict |
|---|---|
| (1) CONFIGURE funnel re-walk (proc7) | **APPROVE** (funnel-internal owner-edit residual stands, as documented) |
| (2) `WireLoopbackTransport` (shell6) | **APPROVE** |
| (3) B3 payload range + alignment (linuxboot7) | **APPROVE** |
| (4) `VbSession` pure transitions (bridge7) | **APPROVE** |

No production defect found in any target; no production edits made.

## (1) Funnel re-walk — APPROVE

Wave-8 change: `configure_user_thread_identity_inner`
(`kernel/src/sched/scheduler.rs:3203-3310`) now re-walks the entry
page itself — under its own admission guard and the target THREAD
lock, immediately before the first identity assignment
(`entry_slot.switch_ctx =`, line 3293) — and refuses before any
identity field is touched when the fresh walk fails spawn
admission or, for the checked entry, diverges from the door's
baseline (`walk_levels_unchanged`, accessed/dirty masked via the
shared `spawn::WALK_AD_MASK`, `kernel/src/sched/spawn.rs:299-319`).

Guard balance inside the inner function (pinned by
`wave8_funnel_inner_guard_balanced_commit_after_rewalk_pin`): one
`vspace_thread_admission_begin` (line 3212), no `end` on the
begin-failure exit (which holds no count), and exactly one `end`
on each of the five post-begin exits — stale identity, thread
not found, active/dying, the new funnel refusal (lines
3283-3291: `drop(thread)` + `admission_end` + `return Err(reason)`),
and success (lines 3306-3307). No leaked admission count on the
refusal path; the refusal segment contains no identity mutation.

Checked/plain threading: the plain wrapper passes `None`
(scheduler.rs:3154-3171), the checked wrapper passes
`Some(expected_levels)` (3183-3201), and the inner match computes
`validate_entry_mapped` on the fresh walk unconditionally before
the baseline comparison — so the plain entry cannot skip window
re-validation. The CONFIGURE arm calls only the checked entry,
threading its first walk's levels as the baseline
(`kernel/src/syscall/mod.rs:2060-2068`,
`&walk_levels[..walk_level_count]`), after its own proc6 re-walk
(1987-2052, now sharing `walk_levels_unchanged`). Pinned by
`wave8_funnel_checked_entry_threaded_from_arm_pin` and, with the
real spawn helpers,
`wave8_funnel_divergence_and_plain_standalone_validation_pin`
(remapped-but-validating walk refuses checked; AD-only drift
admits; NX/absent fresh walks refuse the plain entry on
validation alone; malformed entry keeps `InvalidEntryPoint`).

Residual (documented in `spawn.rs` module docs, unchanged posture
from Wave-7): neither the admission guard nor the THREAD lock
serialises against a concurrent owner map/unmap/remap between the
funnel `inspect_page` and the first commit assignment; closing
that needs `PAGE_TABLE_EDIT_LOCK` held across inspect+commit.
Recorded, not a Wave-8 regression.

## (2) WireLoopbackTransport — APPROVE

Wave-8 change: new `crates/veridian-vfs-core/src/wire_transport.rs`
(host-side loopback composing `wire_codec` word frames around
typed `InProcessVfsTransport` dispatch, reply framing defined in
the module) plus `lib.rs` module/re-export lines only.

Identity claims scoped honestly: the module docs limit the
identical-to-direct claim to requests passing the typed
`validate()`s and name the v1 limitations (buffer contents never
cross the wire; Rename extension trailer). The `DIRECTORY` bit
(`OpenFlags::DIRECTORY = 0x0400`, `types.rs:279`) is dropped by
`OpenFlags::from` (`v & 0x03FF`, `types.rs:350-354` — pinned
behaviorally in
`wave8_wire_identity_scope_directory_and_error_skip_pin`), so the
transport decodes flags by explicit known-bit accumulation
including `DIRECTORY`, unknown bits refusing `InvalidFlags`
(`wire_transport.rs:1210-1238`), mirroring the client's
`decode_open_flags` (`client.rs:1038-1092`). `OpenRequest::validate`
checks header/path only, so a DIRECTORY open is inside the scoped
claim and is exercised identical-to-direct in-crate. Error-reply
validate-skip parity: all 18 `finish_*` helpers skip typed
`validate()` exactly when `out.header.result.is_err()` (counted
18/18 by pin), matching direct dispatch returning inner error
replies untouched (module comment, `wire_transport.rs:707-718`).

Hostile replies typed: `decode_reply` bounds-checks before
slicing (`wire_transport.rs:202-252`); every truncation prefix,
trailing garbage, and hostile length/frame fields refuse typed
(`wave8_wire_reply_decode_truncation_and_hostile_typed_pin`, plus
in-crate `wire_reply_decode_rejects_truncation_and_hostile_fields`
and transport-level truncation tests). Request-id/pid mismatch in
`reply_round_trip` refuses `InvalidInput` and opcode mismatch
`InvalidOpcode` (lines 660-665, pinned structurally; in-crate
`wire_transport_reply_request_id_mismatch_is_typed_error` covers
both transport and client surfaces).

Encode-failure writes nothing: `encode_reply` validates payload
size and output space before any byte is written
(`wire_transport.rs:173-179`); pinned with sentinel buffers for
both failure classes
(`wave8_wire_encode_reply_failure_writes_nothing_pin`).

Branch-diff spot-check: commit `3896bae6c` touches only
`crates/veridian-vfs-core/src/lib.rs` and
`crates/veridian-vfs-core/src/wire_transport.rs` — no `ipc.rs` or
`client.rs` production edits. (The one Wave-8 `client.rs` change,
Lane 2 `6185f8c02`, is tests-only: 900 insertions, every hunk
inside `mod tests`.) Guest flags stay false:
`GUEST_TRANSPORT_PRESENT = false` (`init/src/vfs_boot.rs:109`),
pinned.

## (3) B3 payload range + alignment — APPROVE

Wave-8 change (`kernel/src/arch/x86_64/linux_boot.rs`): gated
fields parsed and range-checked in `BzImageHeader::parse`, plus a
fail-closed entry-alignment gate in `validate_linux_payload`.

Offsets and protocol gates match the bootparam.h layout —
`kernel_alignment` at 0x0230 from protocol 0x0205,
`payload_offset` 0x0248 / `payload_length` 0x024c from 0x0208,
`pref_address` 0x0258 / `init_size` 0x0260 from 0x020a (constants
at the top of `linux_boot.rs`; no `bootparam.h` exists in this
repo to diff against, so the values are pinned as constants and
exercised behaviorally). Below each gate the bytes report absent
(0) even when nonzero in the image; at each gate they parse
(`wave8_b3_protocol_gated_offsets_match_bootparam_pin`, mutating
the mock header protocol 0x0207/0x0208/0x020a/0x020f).

Checked arithmetic: gated fields are bounds-checked before
reading (`image.len() < BZ_PAYLOAD_LENGTH_OFF + 4`, resp.
`BZ_INIT_SIZE_OFF + 4`); the payload end uses
`payload_offset.checked_add(payload_length)`
(`linux_boot.rs:351-356`) and the runtime span uses
`pref_address.checked_add(u64::from(init_size))` (303-307). Zero
offset/length, a wrapping end, and an out-of-image end refuse
typed; the exact-boundary end admits; a nonzero `init_size`
wrapping `pref_address` refuses while zero (unspecified) admits
(`wave8_b3_payload_range_checked_arithmetic_pin`,
`wave8_b3_pref_init_span_checked_pin`).

Alignment gate reachable from both paths:
`validate_linux_guest_entry_alignment` (391-407) passes an absent
alignment (0, protocol < 0x0205), refuses a non-power-of-two with
the parse error class, and refuses a power-of-two the fixed
`LINUX_GUEST_KERNEL_GPA` (0x0100_0000) cannot honor.
`validate_linux_payload` (425-439) runs it on the parsed header
before the initramfs check. VMX preparation reaches it via
`validate_linux_payload(payload)?` in
`build_prepared_linux_guest` (`vmx.rs:1543`) before any payload
load; SVM reuses the same preparation via
`prepare_real_linux_guest_for_backend` mapped through
`SvmError::LinuxPrep` (`svm.rs:2072`). Pinned behaviorally and
structurally by `wave8_b3_alignment_gate_reachable_both_backends_pin`
(dishonoring alignment refuses through full validation;
honoring alignment proceeds to the initramfs stage).

## (4) VbSession — APPROVE

Wave-8 change (`shared/src/vb_decide.rs:254-445`): pure HELLO
session transitions over `negotiate_hello`, state only.

Version-refusal terminal-dominates: `negotiate_hello_in`
(170-186) decides version first and returns on refusal without
consulting features. In `AwaitingHello` a refused HELLO moves to
terminal `Closed` with `HelloRefused { VB_ERR_UNSUPPORTED_VERSION }`
(2, `vbridge_contract.rs:195`), no grant escapes
(`negotiated() == None`), and neither a later valid HELLO nor
non-HELLO traffic nor `close()` reopens it
(`wave8_vb_session_version_refusal_terminal_dominates_pin`, incl.
the decision-layer `PeerAboveMax` dominance check).

Bad-state non-terminal, consistent: pre-HELLO non-HELLO traffic
and a second HELLO in `Ready` both answer
`RefusedBadState { VB_ERR_BAD_STATE }` (5,
`vbridge_contract.rs:203`) with the state unchanged — the first
still admits a later valid HELLO, the second leaves the
negotiated `Ready` intact with negotiation not re-run (state is
matched before any negotiation in `on_hello`, 388-413).
Non-HELLO in `Ready` is `NonHelloAccepted`, staying `Ready`.
`close()` is terminal from any state
(`wave8_vb_session_bad_state_non_terminal_pin`).

Banned names: the five deferred codec names (`VbHeader`,
`encode_header`, `decode_header`, `VB_OPS_V1`, `validate_frame`)
stay absent from the non-test `vb_decide` surface (split at
`#[cfg(test)]`), with the session surface pinned present by
anchor (`wave8_vb_decide_banned_codec_names_absent_pin`, mirroring
`r_l5_bridge::vb1_hello_and_session_land_without_the_codec`).

## Gates run (filtered only; full matrix is Lane 9's)

All from `/tmp` with `RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target` unless noted:

- `cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml lane8_wave8`
  — **13 passed** (new pins), 1520 filtered out.
- `… lane8_` — **59 passed** (46 pre-existing + 13 new), 0 failed.
- `… tcb_configure_funnel` — 5 passed (existing proc7 pins).
- `… linux_boot_payload_tests` — 55 passed.
- `… vb1_session` — 3 passed.
- `cargo test --manifest-path …/crates/veridian-vfs-core/Cargo.toml wire_`
  — **29 passed** after one prescribed
  `cargo clean -p veridian-vfs-proto --manifest-path …` reconcile
  (first run showed 35 passed / 1291 discovered: +6 foreign
  wire-named tests from the shared target; after clean, 1285
  discovered, exactly the `d605ef963` baseline).

Count delta vs baseline: r01a-host baseline on `d605ef963` is
1501 passed / 19 ignored (1520 discovered, per the Lane 9 matrix);
this branch adds 13 pins (1533 discovered; expected 1514 passed /
19 ignored — the full suite was not run here, filtered gates only
per lane instructions, consistent with the 1520 filtered-out
count observed above). veridian-vfs-core: 1285 before and after
(this lane made no vfs-core test additions); wire_ subset 29
passed.

Files changed: `kernel/tests/r01a-host/src/lane8_wave8_pins.rs`
(new), `kernel/tests/r01a-host/src/lib.rs` (registration only),
this report. One pin-authoring fix during development (window
end-anchor corrected to the first function after
`build_prepared_linux_guest`); no production code touched.
