# Lane 8 Wave-7 verification — integrated tip `560f9bec9`

Fresh verification (this lane changed no L1/L3/L4/L7 production
code): test-only additions plus this report, on branch
`orch2/lane8-verify7` from `560f9bec9` in worktree
`/home/leonardo/wt/lane8w3`. Worktree was clean at start
(`orch2/lane8-verify6` at `7dafb3355`, checked out to the new
branch from `560f9bec9`). No QEMU run (QEMU absent); no BOOTED or
INTERACTIVELY-VALIDATED claim anywhere in this report. All host
gate commands ran from `/tmp` with `CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target` (shared target)
unless quoted otherwise.

Scope: the four Wave-7 changes named in the lane task over base
`7635120f6` — Lane 3 CONFIGURE pre-commit re-walk (merge
`c571ed2c6`, commit `8a45e5016`), Lane 1 `wire_codec` hostile
decode (merge `f6776ebd7`, commit `0ca2724df`), Lane 7
`PlanOverflow` split (merge `fe139222a`, commit `d1772d7b3`), and
Lane 4 `build.rs` shared-parse parity (merge `fae06e5a6`, commit
`c228c04a3`). New machine pins live in
`kernel/tests/r01a-host/src/lane8_wave7_pins.rs` (8 tests),
registered in `kernel/tests/r01a-host/src/lib.rs`; two gap tests
were added inside the `wire_codec.rs` tests module (tests-only).

## Verdicts

| Item | Verdict |
|---|---|
| (1) CONFIGURE re-walk pair-2 balance + masked equality | **APPROVE** (narrowed walk-to-commit residual stands, as documented) |
| (2) `wire_codec` hostile decode | **APPROVE** (one non-blocking checked-arithmetic nit) |
| (3) `PlanOverflow` exhaustiveness + lock doc | **APPROVE** |
| (4) `build.rs` shared-parse parity | **APPROVE** (negative gate spot-checked live) |

## (1) CONFIGURE re-walk — APPROVE

Wave-7 change: after the first admission walk
(`kernel/src/syscall/mod.rs:1845-1851`) and stack provisioning,
the arm re-walks `inspect_page(entry)` under a fresh admission
guard immediately before `configure_user_thread_identity`
(`mod.rs:1986-2052`), requires the fresh levels to match the
first walk with accessed/dirty masked and the fresh window to
re-pass `validate_entry_mapped`, and on any divergence releases
a provisioned stack and returns `u64::MAX` with no identity
change.

### Pair-2 guard balance on every exit

Between the second `vspace_thread_admission_begin` and its
`end` there is exactly the walk and the `end` call — no
`return`, no `?` — so no exit inside the guarded segment can
leak a `thread_admissions` count. The destroying-VSpace path
is the `else { None }` arm, which never held a count:
`vspace_thread_admission_begin` (`kernel/src/mm/vmm.rs:963-975`)
increments only on the registered non-destroying arm
(`saturating_add` once); `..._end` (`vmm.rs:977-982`) releases
once (`saturating_sub`). The unregistered-root path takes no
count on either side (kernel/active PML4, never torn down).
Every post-guard refusal (divergence `mod.rs:2037-2052`,
commit failure `mod.rs:2092-2096`) runs with the guard already
released. Pinned by
`wave7_configure_pair2_guard_balanced_no_leak_pin` (two pairs,
return-free pair-2 segment, `Some(walked)` on the guarded
branch, guard semantics at source).

Provisioned-stack release on divergence is unconditional
block entry, so the destroying case (`reinspection == None`,
which makes `walk_unchanged` false at `mod.rs:2020`) releases
exactly like divergence and like the pre-existing
commit-failure cleanup: `release_provisioned_user_stack`
unmaps and frees (`kernel/src/syscall/helpers.rs:251-279`;
`NotMapped` logs, shootdown failure retains the frame). It
runs without an admission guard held, which is the same shape
the commit-failure release has always had — a destroying root
can therefore race the unmap as it could before this wave. Not
a new hazard introduced by proc6; recorded here as the shared
pre-existing residual of the cleanup pattern. A panic inside
`inspect_page` would likewise skip the `end` on both pairs
(kernel panic path, as in Wave-6).

### Masked equality cannot admit supervisor/NX/remap

Production mask is accessed/dirty only
(`AD_MASK = (1 << 5) | (1 << 6)`, `mod.rs:2019`), disjoint from
present (bit 0), user (bit 2), and NX (bit 63) by construction.
Behaviorally over the production helpers
(`exec_window_for_pte_walk` / `validate_entry_mapped`,
`kernel/src/sched/spawn.rs:254-291`):

- supervisor leaf (USER cleared) and NX intermediate level:
  window derivation refuses (`None`) and masked words diverge;
- same-flags remap to a different frame: the premise holds —
  fresh window identical, re-validation passes alone — and the
  masked divergence check is the only refusal, as production
  requires (frame/table address bits are identity);
- accessed/dirty-only drift: windows equal, masked words
  equal — admitted, matching the CPU-sets-these-bits rationale.

Pinned by `wave7_configure_masked_equality_cannot_admit_supervisor_nx_pin`,
plus Lane 3's proc6 mirror tests (NX, unmapped, remap refused
with nothing claimed; AD-only admitted) re-run below.

### Refusal leaves identity untouched

The refusal block (`mod.rs:2037-2052`) sits before the commit
call; the stored-stack identity write
(`tcb.provisioned_user_stack = Some(phys)`, `mod.rs:2076-2078`)
is in the `Ok` arm after the commit. `previous_provisioned`
is a read-only snapshot taken before the re-walk, so a refusal
leaves the previously recorded stack recorded. Residual
unchanged and precisely documented in `sched/spawn.rs` module
docs: the window between the final re-walk's `end` and the
commit inside the funnel is serialised only against teardown,
never owner unmap/remap.

## (2) `wire_codec` hostile decode — APPROVE

Scope read in full: `crates/veridian-vfs-core/src/wire_codec.rs`
(487 lines at the tip; decode at `:199-243`, length helpers at
`:109-124`, the 9 pre-existing tests at `:311-486`) plus its
dependencies (`validate_message_flags` rejects any nonzero
flags; `VFS_MAX_PATH_LEN = 4096`).

### Checked arithmetic before slicing, exact length

`decode_request` order, pinned structurally by
`wave7_wire_codec_checked_arithmetic_before_slicing_pin`:
input-length/frame-multiple guard (so the fixed-offset header
reads at 0..64 can never slice out of bounds), wire
`path_len` cap (`> WIRE_MAX_PATH_LEN` → `PathTooLong`, before
any arithmetic on the value, so `u32::MAX` and `usize::MAX`
shapes cannot overflow), checked frame derivation
(`frame_count_for_path_len` over `encoded_len`'s two
`checked_add`s → `None` becomes `PathTooLong`), wire
`frame_count` must equal the derived count, input length must
equal the derived byte length exactly, then the zero-padding
scan and the borrowed path slice. `get_u16/u32/u64` index only
offsets the guards above have already bounded; `frame_to_words`
requires exactly 64 bytes and `words_to_frame` at least 64
before any indexing.

Behaviorally (`wave7_wire_codec_hostile_lengths_exact_length_pin`
through the public API, plus the 9 in-crate tests re-run):
every one of the 4160 prefixes of a maximal message is
`InvalidMessageSize`; a trailing whole frame and a trailing
partial byte are refused; a mutually consistent hostile pair
(`path_len` 4096 / `frame_count` 65) on a 128-byte buffer is
refused by the exact-length check (a gap the original 9 tests
did not cover — mismatched pairs only); cap+1 (4097) with a
consistent count is `PathTooLong`; wire `u32::MAX` is
refused; nonzero padding (early byte, shrunk-`path_len`
residue, and final padding byte — the last added as an
in-crate gap test) is `InvalidInput`; the per-byte
0xFF/0x00 mutation sweep never panics. Gap tests added in the
crate tests module (tests-only diff, production lines
byte-identical): `hostile_consistent_length_pair_short_input_rejected`,
`padding_last_byte_and_length_helper_boundaries` (final
padding byte, `encoded_len`/`frame_count_for_path_len` at 0
and at `usize::MAX - 63/-64` → `None` never wrap,
empty/oversize `frame_to_words`).

Nit (non-blocking): `expected_frames * WIRE_FRAME_BYTES`
(`wire_codec.rs:226`) is an unchecked multiply. It is provably
bounded today — the `path_len ≤ 4096` cap precedes it, so
frames ≤ 65 and the product ≤ 4160 on any `usize` width — but
a `checked_mul` would make the guarantee local instead of
derived. Noted for the owner; no production edit in lane scope.

Not connected: `wire_codec` is a pure core (`pub mod` +
re-exports only, no transport impl), `init/src/vfs_boot.rs`
documents it as landed groundwork with `GUEST_TRANSPORT_PRESENT`
still `false` (the Wave-6 conditional-route pin still passes
in the `lane8_` run below).

## (3) `PlanOverflow` — APPROVE

Wave-7 change: `UserCopyError::PlanOverflow` split from
`BufferOverrun` (`kernel/src/mm/usercopy.rs:21-26`), returned
only when the stored plan fills (`usercopy.rs:330-332`,
checked before the over-capacity chunk is translated),
`Display` arm naming the plan bound (`usercopy.rs:41-44`).

Exhaustiveness, whole-tree: apart from the enum, its
`Display`, and construction in `usercopy.rs`, the only
production match on `UserCopyError` is the `resolve_send_caps`
mapping in `kernel/src/syscall/helpers.rs:418-425`, which now
carries all six variants with distinct messages and no
wildcard. Every other production consumer propagates with
`?` or formats via `Display` (the two `write_recv_output_to_vspace`
call sites log the error), so the new variant needs no further
arm. Independently corroborated by compilation:
`cargo check -p veridian-kernel --target x86_64-unknown-none`
is green on this tip (below), which type-checks both matches.
Pinned at source by
`wave7_plan_overflow_exhaustive_arms_and_exact_lock_doc_pin`
(single construction site, cap-before-translate order, no
wildcard arm in either match). The `helpers.rs` arm is
unreachable today — `resolve_send_caps` copies via the
active-space `copy_from_user`, which never yields
`PlanOverflow` — harmless exhaustiveness, as Lane 7 intended.

Positional faults unchanged, behaviorally
(`wave7_plan_overflow_positional_faults_unchanged_pin`):
first-chunk faults stay `Unmapped` and later-chunk faults
stay `BufferOverrun` in both `build_vspace_plan` and
`validate_vspace_plan` (incl. remaps found at re-validation);
an exactly-8-chunk plan fits; 9 chunks with every page mapped
is `PlanOverflow`, distinct from both positional variants and
with distinct `Display` text. Window-overrun `BufferOverrun`
sites (`next_vspace_chunk`, `validate_vspace_plan`,
`validate_user_window`) are untouched by the split. The sole
production caller still copies a fixed 128-byte `RecvOutput`
(≤2 chunks; Wave-6 capacity pin passes below), so
`PlanOverflow` remains unreachable from production callers.

Lock doc exact: the `copy_to_user_in_vspace` doc
(`usercopy.rs:425-437`) now states that the peer THREADS lock
excludes peer mutation, destruction, and reuse mid-copy, and
that an independent unmap by a capability holder
(`SYS_FRAME_UNMAP`, which does not take that lock) remains
residual in the active-space `copy_to_user` class. The scoped
doc pin asserts all four statements and the absence of the
old overstated "which production excludes" sentence.

## (4) `build.rs` parity — APPROVE

Wave-7 change: `kernel/build.rs` deleted its header subset
checks and now calls the shared `BzImageHeader::parse`
(`kernel/build.rs:213`), forwarding the typed reason
unchanged (`InvalidBzImage`/`InvalidLinuxPayload` →
`cargo:error=bzImage <path>: <reason>` + panic,
`build.rs:229-232`).

Duplicated subset actually gone: `0xaa55`, `HdrS`,
`is_power_of_two`, and the `BZ_*_OFF` constants are all absent
from `build.rs` (direct count 0 for each, plus the pin
`wave7_build_rs_delegates_header_validation_to_shared_parse_pin`:
exactly one parse call in `validate_bzimage`, both error
variants forwarded, `cargo:error` + panic retained in `fail`).

Parity is a superset, not a weakening: `BzImageHeader::parse`
(`kernel/src/arch/x86_64/linux_boot.rs:157-224`) checks
everything the subset did (minimum header size, boot flag,
`HdrS`, protected-mode offset inside the image — so the
`bz_size - protected_offset` subtraction at `build.rs:69`
cannot underflow) plus protocol ≥ 0x0200, `code32_start`
nonzero and inside the image, and `kernel_alignment` a
nonzero power of two when the protocol carries it. The four
old-subset refusals with their exact forwarded reasons are
pinned behaviorally over mock-image mutations in
`wave7_shared_parse_covers_every_old_build_rs_subset_check_pin`;
the new-only refusals are pinned by the pre-existing payload
tests (`linux_boot_payload_tests`, 49 passed below).

Negative-gate exit-code spot-check, live this session: a
copy of the default bzImage with boot protocol mutated to
0x01ff (offset 0x206) under
`VERIDIAN_LINUX_BZIMAGE` made
`cargo check -p veridian-kernel --target x86_64-unknown-none --features hypervisor-linux-smoke,linux-guest-embedded-payload`
exit **101** with
`cargo:error=bzImage /tmp/mut-bzImage-lane8: unsupported boot protocol` — exactly the Lane 4 claim and the same
`fail()` panic path its other mutations (code32_start,
kernel_alignment) take. The unmutated control under the same
features finished green with the documented payload sizes
(10342208 / 817664 bytes). Mutated temp file deleted.

## Gates run (exact commands, all from `/tmp` unless noted)

Environment for all cargo runs:
`CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`
(`RUST_MIN_STACK=67108864` added for r01a-host runs).

```text
# baseline at 560f9bec9, before any lane8 edit:
cargo test --manifest-path /home/leonardo/wt/lane8w3/kernel/tests/r01a-host/Cargo.toml --lib lane8_
  -> 38 passed
cargo test --manifest-path ... --lib lane8_wave7
  -> 8 passed (new)
cargo test --manifest-path ... --lib lane8_
  -> 46 passed (all Lane 8 pin modules)
cargo test --manifest-path /home/leonardo/wt/lane8w3/crates/veridian-vfs-core/Cargo.toml --lib wire_codec
  -> 11 passed (9 pre-existing + 2 new gap tests)
cargo test --manifest-path ... --lib tcb_configure_door
  -> 11 passed
cargo test --manifest-path ... --lib usercopy_plan
  -> 16 passed
cargo test --manifest-path ... --lib linux_boot_payload_tests
  -> 49 passed
cargo test --manifest-path ... --lib payload_selection
  -> 1 passed
cargo check --manifest-path /home/leonardo/wt/lane8w3/kernel/Cargo.toml -p veridian-kernel --target x86_64-unknown-none
  -> exit 0, Finished (target-cache fresh; 475 pre-existing warnings)
cargo check ... --features hypervisor-linux-smoke,linux-guest-embedded-payload (default payload)
  -> exit 0, Finished; embedded payload warning 10342208 / 817664 bytes
cargo check ... --features hypervisor-linux-smoke,linux-guest-embedded-payload VERIDIAN_LINUX_BZIMAGE=<mutated protocol 0x01ff>
  -> exit 101, "unsupported boot protocol" (spot-check; temp file deleted)
rustfmt --edition 2024 --check kernel/tests/r01a-host/src/lane8_wave7_pins.rs
  -> clean (the one import line rustfmt reorders in the
     pre-existing wire_codec.rs production header was restored
     byte-identical; the codec diff is tests-only, +50 lines)
```

Full `r01a` suite not run (Lane 9 matrix owns it; filtered
runs per lane instructions). Totals vs baseline: the test
binary listed 1490 tests at the base (38 lane8 passed + 1452
filtered out in the baseline run) = baseline **1471 passed**
+ 19 ignored (ignored count per the Lane 9 wave-6 matrix;
Wave-7 added 20 passed tests over its 1451). With the 8 new
pins the binary lists 1498 (8 passed + 1490 filtered out
observed), i.e. 1479 passed expected at the same 19 ignored —
derived from filtered arithmetic, not a full run. No
foreign-count drift observed, so no `cargo clean -p
r01a-host-invariants` rerun was triggered. vfs-core: the
`wire_codec` filter is 11 passed (binary lists 1248).

## Bottom line

**APPROVE x4.** All four Wave-7 production changes hold under
fresh inspection: the CONFIGURE re-walk is guard-balanced on
pair 2 (no leaked count on divergence, destroying, or
refusal exits, provisioned stack released, identity written
only after commit) and its accessed/dirty-masked equality
cannot admit a supervisor/NX/remap edit; `wire_codec` decode
caps and checked-derives every wire length before slicing,
requires the exact encoded length, and rejects truncation,
trailing garbage, and nonzero padding without panicking; the
`PlanOverflow` split is exhaustive in both production matches
(Display, helpers — corroborated by a green kernel target
check) with positional faults unchanged and the exact
peer-lock guarantee documented; and `build.rs` now delegates
to the shared parse with the duplicated subset verifiably
gone and the exit-101 negative gate reproduced live.
Residuals: the documented walk-to-commit window and the
pre-existing unguarded stack-release pattern (target 1), one
checked-multiply nit (target 2). New pins: `lane8_wave7_pins`
(8 tests) + 2 in-crate `wire_codec` gap tests.

