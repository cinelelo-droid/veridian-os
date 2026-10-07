# W25-INJ-FIXES: the ext-event-injection-proven defects, implemented in kernel/src

Base: `a742a967d` (`origin/wave1/integration` tip at branch, carries the
ext-event-injection merge `aea9d4fba` and the w25-bpf needle heal).
Branch: `devin/w25-inj-fixes`.

The ext-event-injection formal lane
(`docs/tracku/EXT_EVENT_INJECTION_CORRECTNESS.md`, products
`docs/verification/interrupt_projection.py --injection` over
`event_injection_products.rs`) proved three production defects with
executed witnesses and retained them expected-red at the kernel/src
boundary. This lane implements exactly those defects -- the dispatch's
kernel-src grant, per the ext-smp / w25-ept-fixes / w25-tmr6-fixes /
w25-iommu2-fixes precedent: a defect proven with a production-executed
witness grants the fix. Nothing else under `kernel/src` is touched.

## F-INJ-2 -- legacy IDT-vectoring event loss (fixed)

At `kernel/src/arch/x86_64/vmxrun.rs` the post-exit complete block read
the IDT-vectoring word (VMCS 0x4408) and passed its bit-31 validity
flag straight to `apic_claim.complete(...)`. A valid vectoring word
means the delivery this entry armed was still in flight when the exit
fired -- the event never landed in the guest. `Claim::complete(true)`
restores a *claimed* bus event's IRR, but a consumed legacy event --
one the staged/tail channel had already popped and armed -- has no
Claim at all, so its vectoring-interrupted delivery silently vanished.

The witness (`F-INJ-2 legacy vectoring loss`, 2/2/1 at base): stage a
legacy event, enter with a vectoring outcome, observe the event is
gone -- not pending anywhere.

Fix: when the vectoring word is valid AND no Claim holds the event
(`apic_claim.encoding() == 0`), relatch the interrupted vector through
the same deferred channel the refused-entry arms already use -- the
head park slot first (the consume take just vacated it), else the
tail's end, dup-absorbed, `W17_VECTORING_RELATCH` counted and printed
(`w17 vectoring relatch`). The `encoding() == 0` gate is the exact
partition: an occupied Claim means the vectoring names the claimed bus
delivery, which `Claim::complete` restores -- a legacy copy would
double-book the same event (this kept `INJ native refusal Claim
retry` byte-identical at 43/42/0 after an earlier ungated relatch
regressed it to 40/40/1).

## F-INJ-3 -- accepted-queue capacity loss (fixed)

A blocked retry (IRQ window still closed after the entry armed) puts
its vector back into `staged_inject_tail` at index 0 -- the slot a
tail-origin head just vacated. When the 4-slot tail was already full,
the code evicted `tail[len-1]` -- the youngest accepted element -- to
make room (`W17_TAIL_DROP` counted). That is not a bounded drop: the
door already reported `Ok` for that element, so the drop is accepted
work silently lost (witness `F-INJ-3 accepted capacity loss`, 10/10/1
at base).

Fix: the retried vector was this pass's selected oldest, and the head
park slot it just vacated is provably free (the consume take above
guarantees `staged_inject.is_none()` at that point) -- its true
ordinal. On a full tail the vector now re-parks there with age 0 --
the same defer channel the nohz park uses -- so the next consume takes
it first and the rotate still cycles the queue fairly while the block
persists (`W17_TAIL_KEEP` counted). No drop path remains; re-derived
product: 11/10/0.

## F-INJ-4 -- designation consumed before commit (fixed)

`vm_vcpu_kick`'s designation door stores `irq_injection.inject_dest =
table_slot`; the contract (the F-IRQ-7 designate literal) is that the
designation names the NEXT `vm_inject_interrupt` commit's destination.
Four kick-pending consume sites also *cleared* `inject_dest` to
`INJECT_DEST_NONE` on wake -- the generic entry consume and the
ModelOnly racing consume in `kernel/src/vm.rs`, the SVM exit-fold
consume in `kernel/src/vm.rs`, and the VMX exit-fold consume in
`kernel/src/arch/x86_64/vmxrun.rs`. A designate -> wake -> commit
interleave therefore latched `pending_dest: None` at the commit, and
the directed vector broadcast to a sibling (witness `F-INJ-4
designation consumed before commit`, 4/4/1 at base).

Fix: `inject_dest` is commit-consumed, never wake-consumed. All four
wake-time clears are removed; the designation's lifetime is now
exactly the commit's `take_inject_dest` (still feeding
`pending_dest`), a newer kick's overwrite in `vcpu_kick`, or the
epoch reset in the run preamble (the sole remaining
`INJECT_DEST_NONE` store). Re-derived product: 5/4/0.

## Harness change (records domain)

`docs/verification/event_projection.py` feeds the scripted vectoring
word and `entry_failed` into the extracted `if !entry_failed` complete
block (`fn complete(vcpu, claim, failed, vectoring)` binds
`entry_failed`/`apic_claim`/`VECTORING`), so the production body sees
the same signal silicon reports. The extraction contract
(`assert body in code`, verbatim body inclusion) is unchanged.

## Re-anchors

`kernel/tests/r01a-host/src/r_ext_event_injection.rs`, in place with
`Re-aim (w25-inj-fixes)` tags: the three EXPECTED-RED corrected-state
pins `defect_m_inj_2/3/4` go live (their `#[ignore]` removed), and the
former `native_kernel_findings_and_shortest_bounded_witnesses_retained`
pin is re-anchored as `m_inj_2_3_4_fixed_corrected_products_no_witness`
-- it asserts the corrected counts (3/2/0, 11/10/0, 5/4/0) and that no
`WITNESS F-INJ-*` line remains.

## Pins

`kernel/tests/r01a-host/src/r_w25_inj_fixes.rs` -- fixed-state flat
needles on all three defect sites, product re-derivation, ext-pin
re-anchor assertions, the `diff_names(merge_base..HEAD -- kernel/src)`
scope guard, and lane bookkeeping. lib.rs x3 admits (sorted MODS +
sorted ROWS + END decl with lane comment). TRACK-U END row
`| w25-inj-fixes |`. Sidecar
`kernel/logs/solo-integration/w25-inj-fixes.cmd.txt`; gate logs
`kernel/logs/w25-inj-fixes/`; `.gitignore` +2 negations.

## Gates

- Paired `r01a-host --lib` suite, base worktree at `a742a967d` vs head
  (isolated `CARGO_TARGET_DIR`s): the three defect pins flip green;
  head-only reds are the sanctioned successor-scope classes (frozen
  census/pin-window surfaces that admit the next lane via
  `successor_admits`). Verbatim tails in
  `kernel/logs/w25-inj-fixes/{base,head}-suite.log` and the failed-name
  comm in `{base,head}-failed.txt`.
- `docs/verification/interrupt_projection.py --injection` at head: all
  products green except the two retained open-direction findings
  (`REGRESSION historical kick wedge`, `SPEC priority direction`);
  `kernel/logs/w25-inj-fixes/products.log`.
- `cargo +nightly-2026-09-02 check -p veridian-kernel
  --features guest-apic-bus` and `-p vmm_smoke --target
  x86_64-unknown-none`: `kernel/logs/w25-inj-fixes/vmm-check.log`.
- `bash tools/check-abi-freeze.sh`:
  `kernel/logs/w25-inj-fixes/abi-freeze.log`.
- US-ASCII on all authored surfaces; rustfmt not run (the workspace is
  not `cargo fmt`-clean at base -- only `rustfmt --edition 2021` on the
  pin file).
