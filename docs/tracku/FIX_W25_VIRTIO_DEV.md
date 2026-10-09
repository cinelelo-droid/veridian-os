# FIX lane `w25-virtio-dev` -- F-VD-1..4

Branch `fix/w25-virtio-dev`, cut at `wave1/integration` tip
`4e2ff5df8` (integrator merge of the w25-broker-dropbomb fix).
Closes the four confirmed findings of the `w25-audit-virtio-dev`
record lane (`docs/tracku/reviews/w25-virtio-dev.md`, merged PR
#724; ledger rows F-VD-1..4 in `docs/tracku/AUDIT_FINDINGS.md`).

Scoped grant: `vmm_smoke/src/virtio/queue.rs` +
`vmm_smoke/src/virtio/console.rs` + `vmm_smoke/src/virtio/pci.rs`
+ `vmm_smoke/src/linux_leg.rs` only. ZERO `kernel/src` production
bytes. Path disclosure: the dispatch names F-VD-2's file
`kernel/src/boot/linux_leg.rs` -- that path does not exist; the
audit's own scope list carries `vmm_smoke/src/linux_leg.rs`, the
file edited here. The audit pin module
`kernel/tests/r01a-host/src/r_audit_virtio_dev.rs` carries one
re-aimed needle (F-VD-3, tagged in-place) -- records-side, not
production.

## F-VD-1 (P3) -- SPEC_MAX_TOTAL_BYTES declared but never enforced

**Defect.** `SPEC_MAX_TOTAL_BYTES` (`1 << 32`, spec 4GB cap on one
chain's total payload) was declared and
`VirtqError::TotalBytesOverflow` documented at :171, but the two
accumulation sites -- `walk_indirect_table` (:755) and the
direct leg of `walk_chain` (:832) -- only ran `checked_add` at
u64. A chain could accumulate ~2^47 bytes before wrap, and
`used.len` truncates u64->u32 downstream (blk.rs:599
`bytes as u32 + 1`, net.rs:565): a spec-violating chain passed
validation and corrupted guest-visible bookkeeping.

**Fix.** After each `checked_add` accumulate, the walks now
compare the running total against `SPEC_MAX_TOTAL_BYTES` and
return `Err(VirtqError::TotalBytesOverflow)` -- the same
post-accumulate comparison point and error class as the kernel
mirrors (`kernel/src/virtio/queue/chain.rs:1191-1198`
`> max_bytes` -> `ByteLimit` after `checked_add`;
`packed/chain.rs:919-927` same shape on `new_total`). The
comparison is `>` (strict), not `>=`, matching the kernel: a
chain totaling exactly 4GB is still spec-legal.

**Needle.** `*total_bytes > SPEC_MAX_TOTAL_BYTES` +
`total_bytes > SPEC_MAX_TOTAL_BYTES` -- exactly two `>
SPEC_MAX_TOTAL_BYTES` comparisons in queue.rs, each directly
followed by `return Err(VirtqError::TotalBytesOverflow);`.

**Sibling audit.** The audit pin's F-VD-1 defect needle
(`!q.contains("> SPEC_MAX_TOTAL_BYTES")` on the whole file)
flips to healed on both sites at once -- one needle covers both
legs.

## F-VD-2 (P3, SUSPECT) -- w11_mmio_service effect precedes retire

**Defect.** In `w11_mmio_service`
(`vmm_smoke/src/linux_leg.rs` ~2880-2990), the Write/WriteImm/
Rmw/Xchg arms applied `dev.write(off, v, size)` -- the
device-visible effect -- BEFORE the retire commit
(`w11_write_gpr` for Xchg, `vcpu_reg_write` RIP at the tail). If
any writeback faults, the access re-faults and replays; a
replayed Rmw or Xchg double-applies the non-idempotent device
write (read-modify-write on a FIFO/count register is not
idempotent).

**Fix.** The write arms now STAGE the effect
(`staged: Option<(u64, u8)>`) instead of applying it: Write,
WriteImm, Rmw stage unconditionally; the Xchg-compare arm stages
`Some((r, size))` only when `acc == m` (compare-write occurs);
the unconditional Xchg arm stages after its `w11_write_gpr`.
After the match and the bounded log block, the fn returns false
on `!apply_ok`, performs the `vcpu_reg_write` RIP advance, and
only then commits `dev.write(off, v, size)` behind
`if let Some((v, size)) = staged`. An ordering-invariant comment
at the commit point records the contract: retire commits precede
device effects, so a writeback failure re-faults before any
non-idempotent state moves.

Reads are unaffected: every MMIO read model consulted
(hpet.rs `mmio_read`, ioapic_guest.rs `mmio_read`,
consumer.rs `xapic_read`) is a pure `&self` consult, so a
replayed read is idempotent by construction -- only writes
needed staging.

**Needle.** Five `staged = Some(` sites in the fn window; a
single `dev.write(` positioned after `vcpu_reg_write(` and after
the last `w11_write_gpr`, gated by `if let Some((v, size)) =
staged`; zero `dev.write(` inside the `match dec.op` block; the
`Ordering invariant (F-VD-2)` comment present.

**Residual.** The writeback calls are post-validation and were
never observed to fail -- the audit graded this SUSPECT; the fix
removes the double-apply shape rather than patching a repro.
The `apply_ok == false` arm still returns before the RIP write
and the staged commit -- an instruction whose gpr writeback
failed leaves the device untouched.

## F-VD-3 (n) -- console service_rx empty-wire check precedes engine check

**Defect.** `ConsoleDev::service_rx` returned the idle step on
`self.rx_len == 0` BEFORE checking that the RX queue engine
exists. A doorbell/service on a queue the driver never enabled
(notify before FEATURES_OK/queue-enable) was silently swallowed
by the empty-wire early-out instead of surfacing
`NotifyUnconfiguredQueue` + NEEDS_RESET as net.rs does.

**Fix.** The `self.dev.queue_engine(Q_RX).is_none()` gate now
runs first, routed through `self.fail(ConsoleError::Transport(
VirtioPciError::NotifyUnconfiguredQueue { qid: Q_RX }))` -- the
`fail` path sets NEEDS_RESET -- and only then does the
`rx_len == 0` early-out run. This is net.rs:493-499's order
verbatim (engine check, then empty-wire check), at console.rs
:370-385.

**Needle.** `self.dev.queue_engine(Q_RX).is_none()` and
`VirtioPciError::NotifyUnconfiguredQueue { qid: Q_RX }` both
positioned before `self.rx_len == 0` inside the `service_rx`
window.

**Audit-pin re-aim.** The audit pin's F-VD-3 defect needle
measured `self.rx_len == 0` vs `self.pop(` text order -- a
proxy that cannot see the new gate (`pop` still sits after the
early-out in healed code). The needle was re-aimed in-place,
tagged `Re-aim (fix-w25-virtio-dev)`, to name the
`self.dev.queue_engine(Q_RX)` gate directly; absent at base the
re-aimed assert still passes, so defect-state semantics are
preserved: green at base, red once the gate lands.

## F-VD-4 (n) -- MSI-X delivery ignored bus-master-enable

**Defect.** `VirtioPciDevice::msix_decide` gated interrupt
delivery on MSI-X enable + `PCI_COMMAND.MEM` + nonzero table
base, but not `PCI_COMMAND.BUS_MASTER`. MSI/MSI-X messages are
posted DMA writes on real hardware and are gated by
bus-master-enable -- a guest clearing BME while leaving MSI-X
armed could still receive delivered vectors.

**Fix.** `self.command() & PCI_COMMAND_BUS_MASTER == 0` added to
the gate's conjunct list (constant declared at :76; the
`command()` accessor at :828). The `InjectDecision::Disabled`
doc now names MEM/BUS_MASTER. `raise_queue_irq` consumes the
decision unchanged.

**Needle.** `self.command() & PCI_COMMAND_BUS_MASTER == 0`
inside the `msix_decide` window, before the
`InjectDecision::Disabled` return.

## Discipline kept

- Grant: the four vmm_smoke finding sites edited; ZERO
  kernel/src production bytes. One records-side needle re-aimed
  in `r_audit_virtio_dev.rs` (tagged).
- `docs/tracku/AUDIT_FINDINGS.md` F-VD rows stay
  `OPEN -> fix-w25-virtio-dev` -- the integrator flips ledger
  status post-merge; the lane does not.
- US-ASCII on every authored surface (this doc, the pin module,
  the sidecar); em-dashes inside edited vmm_smoke comments match
  those files' own style (queue.rs alone carries 38).
- rustfmt ran on the pin module only; production files keep
  their established formatting (rustfmt on linux_leg.rs/queue.rs
  would reformat sibling code outside the lane window).

## Gates

1. `cargo +nightly-2026-09-02 check -p vmm_smoke --target
   x86_64-unknown-none --features w22-virtio-console` -- PASS,
   3 pre-existing warnings only.
2. `cargo test --manifest-path kernel/tests/r01a-host/
   Cargo.toml --lib r_fix_w25_virtio_dev` -- PASS (10/10).
3. `cargo test --manifest-path kernel/tests/r01a-host/
   Cargo.toml --lib r_audit_virtio_dev` -- defect-state pins
   flip on F-VD-1/3/4 as required (the flip tails are in
   `kernel/logs/fix-w25-virtio-dev/`); the lexical-recount pin
   goes red by construction (the doc's line/lexeme census
   counted pre-fix text -- expected-red, integrator-heal class).
4. `bash tools/check-abi-freeze.sh` -- PASS.
5. US-ASCII gate on the authored surfaces -- PASS.
