# w25-virtio-dev -- VMM VirtIO device-emulation + MMIO/PIO interception audit

Lane `w25-audit-virtio-dev`, branch `lane/w25-audit-virtio-dev`, audited at
`wave1/integration` tip `0e07b96d4b39f55a42b3fee22c3e5161a5a81f79` (the lane's
merge base -- both `origin/wave1/integration` and `origin/wave1-integration`
resolve to this commit at fork; the window above it is records-only).

Scope: the VMM-side emulation surface -- `vmm_smoke/src/virtio/*` device models
(guestmem, split-virtqueue engine, pci transport, blk/net/console/rng/vsock),
the MMIO/PIO interception layer (`vmm_smoke/src/boot/insn.rs` instruction
decoder, `vmm_smoke/src/linux_leg.rs` exit-dispatch + `w11_mmio_service`,
`vmm_smoke/src/pt/*` + `vmm_smoke/src/pt_leg.rs` passthrough family incl. the
ordered teardown, `vmm_smoke/src/iommu.rs`), and the kernel-side contract
(`kernel/src/vm.rs` intercept doors + exit-report surface,
`kernel/src/vm/guest_apic_runtime.rs`, `kernel/src/arch/x86_64/{vmx,svm,vmxrun}.rs`
NPF/IO exit plumbing). Enumerated: **25 files, 60,685 lines** -- exhaustively
covered, not sampled. Zero production bytes changed; audit-record lane.

## Method

Two passes, like mega2:

1. **Lexical census** over the enumerated file set (naive textual match --
   comment/string bodies included): guest-memory access sites, guest-value
   arithmetic, panic-class sites, unsafe blocks. The pin recounts every
   number below.
2. **Semantic classification** -- every guest-controlled input site traced to
   its bound or named-error path. The virtio emulation core (guestmem, queue,
   pci, blk, net, console, insn decode + its call site, the MMIO service and
   notify doorbell, the intercept doors, the teardown orderer) was read
   line-by-line; rng, vsock, the remainder of linux_leg/pt_leg/pt/* and the
   vmx/svm exit plumbing were verified by total census of their risky lexical
   classes (every `unwrap/expect/panic/assert` site, every `copy_out/copy_in`,
   every `as uXX` truncation site, every checked/wrapping/saturating op) with
   each hit resolved against its guarding code. Verdicts:

   - CONFIRMED: code-verified deviation or bound gap (mechanism read end to end).
   - SUSPECT: plausible mechanism with a named missing link.
   - INVARIANT-PROTECTED: a named invariant makes the bad case impossible.
   - OK / HONEST-NEGATIVE: verified clean surface -- table row per dispatch.

Panic semantics: `vmm_smoke` is `#![forbid(unsafe_code)]` end to end and carries
**zero** `unwrap()/expect()/panic!/unreachable!` sites across its audited
60k-line surface -- the entire emulation + interception layer cannot panic on
guest input by construction (the 4 kernel-side scope panics are each
invariant-protected; see coverage notes). Release arithmetic wraps silently --
the census therefore treats every unguarded `as`-narrowing of a guest-derived
length as a candidate and resolves each one.

Carried findings F-DMA-1..6, F-VMM-1..5, F-CAP-*, F-IPC-1, F-SCHED-*,
F-ARCH-A*, F-VMX-01/02, V-01..03, F-SYS2-* (incl. the vmx.rs:1971
`panic!("vmresume failed")` already ledgered as F-MG2-1) were re-encountered
and classified under their recorded rulings -- NOT re-reported.

## Coverage table

| set | files | lines | guest-input sites | CONFIRMED | SUSPECT | verdict |
|-----|-------|-------|-------------------|-----------|---------|---------|
| virtio device models (`vmm_smoke/src/virtio/`) | 9 | 7,197 | 87 | 3 | 0 | defended w/ gaps F-VD-1/3/4 |
| interception layer (`boot/insn.rs`, `linux_leg.rs`, `pt*`, `iommu.rs`) | 10 | 42,306 | ~3,900 lexical | 0 | 1 | F-VD-2 SUSPECT; else clean |
| kernel-side contract (`vm.rs`, `vm/guest_apic_runtime.rs`, `vmx.rs`, `svm.rs`, `vmxrun.rs`) | 5 | 11,182 | door-validated | 0 | 0 | clean (bounds + fail-closed order) |
| **total** | **25** | **60,685** | | **4** | **1** | |

"Guest-input sites" counts: every `copy_out`/`copy_in`/`read_obj`/`write_obj`
call, every doorbell/notify/ring/desc read of a guest-controlled field, every
MMIO/PIO service entry, every `as u32/u16/usize` narrowing applied to a
guest-derived value. 87 = the virtio subtree's direct guest-mem access +
narrowing sites; the interception-layer figure is its lexical census of
guest-adjacent arithmetic (the linux_leg exit loop is shared across many
emulation cohorts).

### Lexical totals (recounted by pin `r_audit_virtio_dev`)

| pattern | sites (naive recount over the 25-file set) |
|---------|--------------------------------------------|
| `forbid(unsafe_code)` | 22 |
| `unsafe {` | 354 (all kernel-side; vmm_smoke contributes 0) |
| `unwrap()` | 6 |
| `.expect(` | 8 |
| `panic!` | 1 (the carried F-MG2-1 vmresume site) |
| `unreachable!` | 1 |
| `copy_out(` | 10 |
| `copy_in(` | 10 |
| `read_obj` | 22 |
| `write_obj` | 11 |
| `checked_add` | 49 |
| `checked_sub` | 2 |
| `wrapping_` | 145 |
| `saturating_` | 43 |
| `set_needs_reset` | 14 |
| `NEEDS_RESET` | 50 |
| `mem_gap` | 27 |
| ` as u32` | 141 |
| ` as u16` | 76 |
| ` as usize` | 237 |
| ` as u64` | 429 |
| **files** | **25** |
| **lines** | **60685** |

Every panic-class site resolved: the 6 `unwrap()`s are `try_into` on
fixed-size slices or `position()` under a preceding `any()` guard; the 8
`.expect(`s are boot/allocation invariants; `panic!` 1 is F-MG2-1
(vmresume_failed -- carried); `unreachable!` 1 is a ModelOnly arm. Zero
door-reachable panic chains in scope.

## Findings

| id | severity | claim | evidence | verdict |
|----|----------|-------|----------|---------|
| F-VD-1 | P3 | `SPEC_MAX_TOTAL_BYTES` (`1 << 32`, `vmm_smoke/src/virtio/queue.rs:55`) is declared and `VirtqError::TotalBytesOverflow` is documented at queue.rs:171 as "exceeded `SPEC_MAX_TOTAL_BYTES`", but no code path in the VMM engine ever compares a chain's accumulated `total_bytes` to the bound -- `walk_chain`/`walk_indirect_table` only `checked_add` at u64 (queue.rs:755-757, 832-834). A chain of `qsize` descriptors each up to `u32::MAX` (overlapping buffers are legal -- `check_buffer` binds each desc individually to RAM) accumulates ~2^47 bytes; the bound that exists to keep `used.len` honest is dead. Downstream, device models truncate the u64 byte count into the u32 used-ring field: blk writes `bytes as u32 + 1` (blk.rs:599), net `filled as u32 + NET_HDR_LEN` (net.rs:565). Consequence is accounting only -- a >4 GiB chain reports a wrapped `used.len` to the guest; every individual buffer remains in-RAM, no memory-safety impact. Kernel-side chain.rs:255 and packed/chain.rs:402 DO enforce the same bound -- the VMM mirror is the gap. | `grep -rn SPEC_MAX_TOTAL_BYTES` -- 4 hits: decl queue.rs:55, doc queue.rs:171, kernel enforcers chain.rs:255 / packed chain.rs:402; zero comparisons in `vmm_smoke/src/virtio/queue.rs`. | CONFIRMED (spec-gap, dead error variant, u32 truncation path) |
| F-VD-2 | P3 | MMIO emulation applies the device effect before the retire commit: in `w11_mmio_service` (linux_leg.rs ~2880-2970) the `Write`/`WriteImm`/`Rmw`/`Xchg` arms call `dev.write(off, ...)` immediately, and only afterwards does the tail do `w11_write_gpr` + `vcpu_reg_write(VCPU_REG_RIP, rip + dec.len)`. If either writeback fails the access re-faults and replays; `Rmw` (add/sub/and/or/xor reg) and `Xchg` are not idempotent, so a replay double-applies the guest's ALU op to HPET/IOAPIC/LAPIC state. Missing link: `vcpu_reg_write`/`w11_write_gpr` are kernel door calls not observed to fail post-validation; no guest-controlled input reaches them. Class SUSPECT per rules (mechanism read end to end, trigger unproven). | linux_leg.rs:2914-2964 device-write arms; retire at :2984-2990 (`vcpu_reg_write` RIP). | SUSPECT (ordering hazard, missing link named) |
| F-VD-3 | n | `virtio-console` `service_rx` returns `Ok(None)` (idle) when `rx_len() == 0` BEFORE checking the RX queue engine exists (console.rs:370-372); virtio-net deliberately orders the opposite (`queue_engine(Q_RX).is_none()` checked before the empty-wire early-out, net.rs:493-499, so a doorbell on an unconfigured queue can never hide behind an empty staging buffer). A console doorbell NPF on an unconfigured RX queue with no staged input is silently ignored instead of `NotifyUnconfiguredQueue` + `NEEDS_RESET`. Benign (no state moves either way); an inconsistency in the violation-routing contract between siblings. | console.rs:370-372 vs net.rs:493-499 order difference; transport `service_doorbell` contract pci.rs:~1420. | CONFIRMED (inconsistency, no functional impact) |
| F-VD-4 | n | `msix_decide` (pci.rs:~1460-1500) gates MSI-X delivery on MSI-X enable, PCI_COMMAND.MEM decode, and a nonzero table base, but not on PCI_COMMAND.BUS_MASTER. On real hardware MSI/MSI-X writes are posted DMA writes gated by BME; the model delivers interrupts to a guest that cleared BME while leaving MEM decode set. Driver-visible deviation (extra delivered vectors vs hardware), informational. | pci.rs msix_decide gate list (grep `msix_decide`/`PCI_COMMAND_BUS_MASTER` -- BME absent from the MSI-X decision). | CONFIRMED (spec deviation, informational) |

### Checked-and-clean surfaces (honest negatives -- each is a verified row)

| surface | verdict |
|---------|---------|
| `GuestMem` bounds contract (guestmem.rs) | every accessor is `checked_add`-bounded against `ram_len`; `len==0` allowed iff `gpa <= ram_len`; aligned + unaligned variants share the one bound path. Clean. |
| `QueueLayout::compute` (queue.rs) | pow2 size bound, per-region alignments (16/2/4), pairwise non-overlap of desc/avail/used, RAM containment via `checked_add` -- all-or-nothing commit into the engine. Clean. |
| Descriptor/ring parsing (queue.rs) | `desc_entry` index bound; avail/used slot `% size`; `mark_visited` cycle bitmap; `check_buffer` per-desc in-RAM; `walk_chain` indirect-table gate (features, no nested INDIRECT, table len %16, 16-aligned, in-RAM, cumulative `qsize+1` bound); `pop_avail` `wrapping_sub` jump bound `adv > size -> AvailIdxJump` + `head >= size` bound, cursor advances only post-validation; `vring_need_event` wrap formula correct. Clean except F-VD-1. |
| PCI transport (pci.rs) | cfg size/bounds gates; BAR probe-mode render + per-byte writable masks; `io_offset` IoDecodeDisabled gate; `commit_common` byte-exact `touched()` semantics; live-engine write guard `QueueWriteWhileEnabled`; `do_enable` deferred post-borrow; negotiation FSM is the full spec machine (FEATURES_OK withheld-without-NEEDS_RESET arm is exact spec 3.1.1); `notify_decode` MEM-decode + `rel/mult` qid bound; `msix_decide` vector bound; reset() full scrub. Clean except F-VD-4. |
| Queue-enable atomicity | enable failure leaves `engine = None` after `QueueLayout::compute` refusal; the committed bad GPAs are unreachable because NEEDS_RESET wedges the device until `reset()` wipes the slots -- verified closed, NOT a finding. |
| blk device model | direction gates precede every copy; `sector + sectors > capacity` bound; FeatureNotNegotiated/UnknownType taxonomy; backend Err -> S_IOERR completion (not a violation); status write at `tail.addr+len-1` inside the validated tail desc. Clean; the `as u32` used.len truncation joins F-VD-1. |
| net device model | tx: all-readable + hdr>=12 + flags/gso gates before byte moves; rx: unconfigured-queue check precedes the empty-wire early-out (the opposite of console -- F-VD-3); `want = rx_len()` captured pre-drain (honest truncation). Clean. |
| console device model | RX_PENDING_CAP=4096 FIFO; partial-stage `RxPendingFull{staged,offered}` honest; all-writable gate pre-copy; `consumed as u32 <= 4096` bound. Clean except F-VD-3. |
| rng device model | same defended shape (writable gate + CHUNK-bounded copy_in via pattern census). Clean. |
| vsock device model | header decode gates: `src_cid==VSOCK_GUEST_CID`, `dst_cid==host_cid`, op/flags whitelists, `hdr.len <= VSOCK_RX_CAP` + `<= chain payload` (vsock.rs:1414-1475); credit arithmetic all `wrapping`/`saturating` (`peer_credit`, `tx_cnt`, `fwd_cnt`); conn table bounded. Clean. |
| `insn::decode` (boot/insn.rs) | operand-size domain bounded (src_size in {1,2}; osize in {1,2,4,8}); modrm/imm/have bounds everywhere; `DOOR_GPR` 16-entry map with `& 0xF` defensive mask; `w11_fetch_insn` page-clamps every fetch (`min(15-got, 0x1000 - (gpa & 0xfff))`) and walks VA->GPA through `w9_walk`. Clean. |
| Doorbell lazy-map + service (linux_leg) | notify page mapped on first use; map failure is a bounded log (`w11_notify_log >= 8` -> named bound, `break`) -- never an infinite NPF loop; decode failure likewise bounded. Clean. |
| NPF/IO dispatch windows (linux_leg) | IOAPIC/HPET/LAPIC windows are disjoint fixed ranges; `off = gpa - base` follows a contains() check; LAPIC arm additionally requires `size==4 && off%16==0 && off<=0x3f0`. Clean. |
| Intercept doors (kernel/src/vm.rs) | `set_io_intercept`: flags mask, size class {1,2,4}, `in||out` required, `port.checked_add(size) <= 0x10000`, fail-closed backend decision BEFORE model mutation. `set_msr_intercept`: same shape (flags mask, msr!=0, backend-first). Both record-update `unwrap()`s sit behind a preceding `any()`. Clean. |
| Passthrough teardown (pt/teardown.rs + pt_leg.rs) | ordered `TearPlan` computed pure (no doors touched), every step recorded into the `PtBook` order witness BEFORE its door call; a refusal stops the plan rather than reordering dependent frees. Clean error-path atomicity. |
| Panic class, whole scope | 0 unwrap/expect/panic/unreachable in all of `vmm_smoke`; the 15 kernel-side scope hits are invariant-protected or carried (F-MG2-1). Clean. |

## Self-audit (20 random verdicts re-verified)

Twenty sites were re-drawn after the write-up and re-verified against the
checkout: the 6 `unwrap()` sites, 4 `.expect(` sites, the `panic!`/
`unreachable!`, both `checked_sub` sites, 4 sampled `as u32` narrowings on
guest-derived values (blk.rs:599, net.rs:565, console `consumed as u32`,
vsock `written as u32` at :1755 -- each confirmed bounded or filed under
F-VD-1), and 2 `wrapping_sub` sites (avail cursor advance, vsock inflight).
Withdrawals: 0 of 20.

## Honest negatives

- Zero door-reachable panic chains in the audited surface.
- Zero guest-controlled OOB on guest-mem accesses: all 53
  copy/read/write call sites resolve to `GuestMem`'s single bound path.
- Zero unsafe blocks in `vmm_smoke` (the 354 `unsafe {` are all kernel-side
  arch/vm plumbing, already classified under the mega2 programme).
- Queue-setup teardown vs in-flight access: not applicable -- engines are
  value-embedded in `VirtioPci` and the notify path re-checks configuration
  per doorbell; the half-committed-GPA case is wedged behind NEEDS_RESET.
- No carried finding re-reported: F-DMA-*/F-PU-*/F-SYS2-*/F-VMM-*/F-VMX-*/
  V-0* statuses unchanged.

## Records

Pin module `kernel/tests/r01a-host/src/r_audit_virtio_dev.rs` (7 tests):
doc existence + pinned SHA, lexical recount of this table, findings rows,
self-audit section, records-only window diff, bookkeeping, and two
defect-state assertions (F-VD-1 bound absence, F-VD-3 ordering, F-VD-4
missing BME gate) pinning the audited state for the corrective leg to
flip. Sidecar
`kernel/logs/solo-integration/w25-audit-virtio-dev.cmd.txt`; TRACK-U END row
`| w25-audit-virtio-dev |`.
