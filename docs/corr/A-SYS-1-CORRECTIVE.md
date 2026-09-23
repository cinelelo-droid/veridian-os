# A-SYS-1 Corrective — AUDIT-REPORT-SYSCALL-1 findings

Lane: `a-sys-corr` · branch `corr/sys-1` · cut from `hoplite/parion-f1e092d0`
tip `7cdee2f0` (the merge that landed the audit). Anchors re-derived at that
merge; the audit's own anchors were re-derived at `274ca13c` — post-merge line
numbers differ (ulib-r1-corr +66 in `syscall/mod.rs`), so every anchor below
was re-derived by shape, not by line.

Convention: one commit `corr sys-1: ×1`; semantic fixes only —
`shared/src/syscall_abi.rs` byte-identical (`tools/check-abi-freeze.sh` PASS);
host pins re-aimed at equal-or-greater strength in `r_sys_audit1.rs` plus +8
new post-fix pins in `r_sys_corr1.rs` (wired at the END of lib.rs). TCG-only
evidence; nothing here claims hardware.

## Dispositions

| finding | verdict | pre anchor (audit tree) | post anchor (this lane) | what landed |
| --- | --- | --- | --- | --- |
| F-SYS-1-1 | **DUPLICATE-OF-LANDED** | `mod.rs` consume legs :4065/:4165/:4323/:4381/:4531/:4588 | `mod.rs` :4146/:4236/:4399/:4462/:4625/:4687 | Verified at this cut: all six `let rx_out_ptr = frame.r14;` consume legs propagate `SYS_ERR_IPC_COPYOUT` on `write_recv_output` Err (ulib-r1-corr, merge `4c599ebb`). No re-fix; verification pin asserts the landed shape (6 legs, 6 `return SYS_ERR_IPC_COPYOUT;` in the REPLY_RECV region, 8 file-wide incl. the 2 SYS_RECV sites). |
| F-SYS-1-2 | **FIXED** | `rx_frame.r14 = frame.r14` ~:3513; `tx_frame.r14 = frame.r14` ~:3895/:3947 | `mod.rs` :3536/:3948/:4004 | Each of the three delivery legs writes `0` beside the F-22-2 `r13 = 0` line ("pass 0, do not echo the caller's stale register"). Zero `rx_frame.r14 =`/`tx_frame.r14 = frame.r14` writes remain; slowpath now matches the fastpath (rax/rsi/rdi/rdx only). |
| F-SYS-1-3 | **FIXED** | seven bare-`as` door casts (census below) | `mod.rs` :777, :5133-:5148, :5343, :5530, :5961, :5983/:5987, :6009/:6013, :6135 | Every listed door arg decodes via `try_from` (or `gmap_perms_from_bits` for MAP_RANGE perms) → the arm's own refusal vocabulary. RETYPE's `object_size_bits` joined the census (truncation ran before `validate_retype_request`'s range check). |
| F-SYS-1-4 | **FIXED** | `_ => return 0` ~:5335 | `mod.rs` :5398 | `isr_cfg = None` returns `u64::MAX`, joining the F-VIRT-REV-1-4 typed-refusal sweep; comment extended in place. |
| F-SYS-1-5 | **FIXED** | `(0,0)` sentinel ~:2955-:2965; rebuild `end > 0` scheduler ~:2056 | `tcb.rs` :333/:515; `mod.rs` :2964-:2981; `scheduler.rs` :2054-:2064; `cap/space.rs` `ioport_ranges_for_root` | `allowed_io_ranges` is `[Option<(u16,u16)>; 4]` — `None` = vacant, so a `(0,0)` port-0-only grant is a real value. Record loop keys `Some`/`is_none`; rebuild iterates `.flatten()` with `start <= end` (no `end > 0`); the cap-space reader yields `Option` rows. Host pin proves `Some((0,0))` records and survives. |
| A-SYS-1-1 | **NOTE** | dead non-CALL reply arm ~:3849 | `mod.rs` :3887 | Marked `// unreachable:` with the audit's evidence (pairing binds only CALL-framed deposits — `pair_pending_call` early-returns on `!pending.is_call`; `commit_reply_link`; every consume flag clears `reply_thread`). Leg already CALL-twin-aligned by ulib-r1-corr, so the stale-shape hazard is gone too. |
| A-SYS-1-2 | **NOTE** | CALL never entry-validates r14 vs RECV :464 | report-only | Contract-honest asymmetry: CALL's r14 out-ptr is consumed inside `write_recv_output`'s armed-window copy_to_user which validates internally; entry validation would just move the same check earlier. Documented; no code change. |
| A-SYS-1-3 | **NOTE** | reserved-arg zero-check asymmetry | report-only | Posture enumerated by the audit; CLAIM/FAULT_* strict vs others lax is a documented per-door choice, not a defect. No change. |
| A-SYS-1-4 | **NOTE** | feature-gated arm set undocumented | report-only | The obvious comment site is `shared/src/syscall_abi.rs`'s door table — but that file is freeze-bound (byte-identical under `check-abi-freeze.sh`), so no comment is legal there. Disposition: report-only; the frozen manifest stays the numbering contract and the ungated-arm lands on the `_ => u64::MAX` default regardless. |
| A-SYS-1-5 | **NOTE** | `SYS_VSPACE_CREATE` returns raw phys | report-only | Deliberate PML4-phys handle by design (phys-as-handle predates typed handles); no change. |

## F-SYS-1-3 narrowing census — whole-file `frame.rN as u*` dispositions

| site | shape | verdict |
| --- | --- | --- |
| `mod.rs` :195 `ipc_test::arm(frame.rsi as u8)` | test-cfg only (`#[cfg]`-gated debug arm) | **covered** — untouched per architect's disposition |
| `mod.rs` ~:777 `frame.r10 as u8` (RETYPE `object_size_bits`) | truncates before `validate_retype_request` range-checks | **fixed** — `u8::try_from(frame.r10)` → `u64::MAX` |
| `mod.rs` :2174 `CapRights::from_bits(frame.r10 as u32)` | `from_bits` = `bits & ALL` mask decoder, not narrowing semantics | **covered** |
| `mod.rs` `frame.* as usize` (:220, :247, :760, :2112, :3244, :3270, :3723, :3734, :4883) | u64→usize is width-preserving on x86_64 | **covered** — not narrowing |
| GMEM_MAP_RANGE `frame.r10 as u8` | skipped reserved-bit rejection | **fixed** — `gmap_perms_from_bits(frame.r10)` → typed error |
| VIRTIO_SET_STATUS `frame.rsi as u8` | 0x200 truncated into a device-reset write | **fixed** — `u8::try_from` → `u64::MAX` |
| VIRTIO_SETUP_QUEUE `frame.rsi as u16`/`frame.rdx as u16` | queue_idx/queue_size aliasing; dual-width read (u64 proof vs u16 hardware) | **fixed** — `u16::try_from` ×2 → `u64::MAX`; `queue_size` is the single canonical u16 (`u64::from(queue_size)` in the IOVA leaf proof) |
| VIRTIO_NOTIFY `frame.rsi as u16` | queue_idx aliasing an armed queue's doorbell | **fixed** — `u16::try_from` → `u64::MAX` |
| VM_INJECT_INTERRUPT `frame.rsi as u8` | vector aliasing | **fixed** — `u8::try_from` → `VmmError::InvalidVector.as_return_code()` |
| VM_SET_MSR_INTERCEPT `frame.rsi as u32`/`frame.rdx as u8` | msr/flags aliasing | **fixed** — `u32::try_from`/`u8::try_from` → `VmmError::InvalidMsr.as_return_code()` |
| VM_SET_IO_INTERCEPT `frame.rsi as u16`/`frame.rdx as u8` | port/flags aliasing | **fixed** — `u16::try_from`/`u8::try_from` → `VmmError::InvalidPort.as_return_code()` |

Post-fix survivors on `frame.rN as u*` in `mod.rs`: exactly the two
noted-covered sites (`ipc_test::arm(frame.rsi as u8)` test cfg;
`CapRights::from_bits(frame.r10 as u32)` mask decoder) plus the
width-preserving `as usize` reads. Pin `f_sys_1_3_door_args_decode_checked`
asserts the survivor census (1× `rsiasu8` = ipc_test only).

## Mechanical recount — `kernel/src` at this lane's tree

| measure | before | after |
| --- | ---: | ---: |
| `.rs` files | 248 | 248 |
| LoC | 144,215 | **144,330** (+115) |
| lexical unsafe | 558 | 558 |
| `asm!` | 133 | 133 |

Delta: `syscall/mod.rs` +108 (seven-door decode sweep + RETYPE join,
three r14=0 writes, READ_ISR typed refusal, Option record loop, bound
comments); `sched/` +5 (`scheduler.rs` +3 flattened rebuild, `tcb.rs` +2
Option field); `cap/space.rs` +2 (Option return + doc).

Recount commands (verbatim): `find kernel/src -name '*.rs' -exec cat {} + |
wc -l` → 144,330; `grep -rho 'unsafe fn\|unsafe {\|unsafe impl' kernel/src |
wc -l` → 558; `grep -rhc 'asm!' kernel/src --include='*.rs' | paste -sd+ |
bc` → 133.

## Gates (recorded verbatim in `kernel/logs/solo-integration/a-sys-corr.cmd.txt`)

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — `3679 passed; 0 failed; 19 ignored` (3671 base + 8 `r_sys_corr1` pins); see sidecar for the verbatim tail.
- `tools/check-abi-freeze.sh` — PASS (semantic fixes only; `shared/src/syscall_abi.rs` byte-identical).

## Pre-existing observations (not lane findings)

- `cargo check --features pci-program,iommu-program-confirm` fails on the
  CLEAN base (`7cdee2f0`) with `E0433: cannot find wiring in platform` —
  `virtio/boot_selftest.rs::register_claim_facing_virtio` is gated
  `all(pci-program, iommu-program)` but uses `platform::wiring`, which lives
  behind `r02b-i1-logical-topology`. Pre-existing feature-gate gap; the
  wider set `pci-program,iommu-program-confirm,r02b-i1-logical-topology,
  hypervisor,vspace-map-anon,bringup-self-tests` compiles clean with this
  lane applied. Flagging for the architect; not fixed here (out of scope).
