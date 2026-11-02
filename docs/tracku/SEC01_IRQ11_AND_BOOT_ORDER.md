# SEC-01 IRQ-11 and BSP LAPIC registration order

Two implementation steps on Wave 1, based on
`c1c46da607a1bdfb5a3d015860be15412c201089`, executed on 02/11/2026.
The cumulative delivery is `fix/boot02-lapic-registration-order`.
The preceding `fix/sec01-irq11-mask-serialization` branch is a checkpoint,
not an independent patch to apply again on top of the cumulative delivery.
**Status: pending integration; full-suite and native SMP validation remain.**

## 1. IRQ mask decision and effect

The four syscall post-reap loops and the dead-notification drain now call
`mask_unbound_irq_line`. It rejects non-INTx numbers, disables local interrupts
and invokes the production `irq_mask::mask_if_unbound` under BOUND_INTERRUPTS.
The registry guard remains held through the IOAPIC write. BIND already holds
this same registry while publishing and programming a new binding, so it
either precedes the consult and suppresses the mask, or follows its completed
effect. A remaining co-binding on a shared line also suppresses the mask.

The order is registry -> IOAPIC, matching BIND; neither the new helper nor
its backend callback takes CAP_SPACE or CDT. The IOAPIC register-select lock
and the existing claim-unbind exclusion remain in place. MSI routes retain
their separate release path. SYS_IRQ_ACK's existing authority consult and
its own consult/act behavior were not redesigned by this correction.

`kernel/tests/irq11-host` imports the production function by path and uses
the real spin::Mutex. Seven tests passed: guard held during the effect,
rebound incarnation, surviving co-binding, unrelated lines, backend error,
an explicit two-thread BIND/ACK interleaving and delegation by all five sites.
A deliberate `drop(entries)` mutation before the callback failed two tests.
This is mutation evidence, not a replay of an unmodified historical kernel.

The freeze gate initially refused the changed syscall bodies. The scoped
record-class marker A-SEC01-IRQ11-MASK-COMMIT and gated manifest regeneration
cover the four bodies and two internal diagnostic/helper declarations.
No syscall number, capability type, error alphabet or register/wire field
was added. The final freeze and provenance replay passed.

## 2. BSP registration after APIC mapping

The first native IRQ diagnostic could not reach its assertions. In the
default raw-APIC configuration, mm::init called `tlb::current_apic_id` while
registering the BSP immediately after reading CR3. That function reads the
LAPIC ID register at `DIRECT_MAP_OFFSET + 0xFEE00000 + 0x20`; neither the
direct map nor the explicit LAPIC leaf existed yet. The retained TCG log
shows #PF at `0xffff8000fee00020`, immediately after the PML4 announcement.

The registration block now runs after `setup_direct_map` and both APIC
`map_page_no_flush` installs, before kernel-half propagation and the normal
mapping/shootdown users. Both raw APIC identity and logical BSP variants
are preserved. MMIO cache flags, NX/supervisor policy, PMM reservations and
the bootloader handoff are unchanged by this step.

The new `kernel/tests/boot-order-host` check failed before the move and passed
after it. The final native image passes through normal memory initialization,
CAP/scheduler initialization and interrupt setup to the existing diagnostic
call site. The probe was not moved ahead of memory initialization to bypass
the fault. This establishes this specific boot-order correction; it does not
identify or close the intermittent F-E2E-SOAK-2 finding.

## Validation and retained failures

The production build and native source is
`29687e034ca3b8f630be9f732119004ee36ad935`. The source-pin observer update is
`4320a6a523aba3212b713c33238eede19df57b1c` and changes no compiled OS input.

| Check | Result |
|---|---|
| Production IRQ helper | 7 passed |
| Dropped-guard mutation | 2 failures detected, as required |
| BSP bootstrap order | 1 failed before the correction; 1 passed after |
| Original IRQ records/live guards, scoped extraction | 11 passed after reconciliation |
| ABI freeze and regen provenance | passed with the scoped record-class amendment |
| Release builds | default kernel, IRQ diagnostic kernel, logical-topology kernel, matching UEFI |
| Primary build provenance | 4 primary Cargo outputs with fresh=false, private target, owner and snapshots |
| Native before the boot fix | FAIL before the IRQ probe, #PF on LAPIC ID access |
| Native after the boot fix | 3 TCG smp1 cycles passed, with fresh OVMF VARS |
| Full historical r01a harness | compilation failed for lack of space; no full-suite approval |

Each native positive cycle uses q35, qemu64+NX and 256 MiB. The diagnostic
reads the actual IOAPIC RTE mask bit: an unbound line becomes masked, a
temporary rebound registry fixture remains unmasked, and the original RTE
is restored and compared before the final marker. It then halts before the
userland loader. Two seconds of observation follow the marker chain.

The fixture is a boot-only registry entry, not a delegated capability or a
Ring 3 BIND/ACK session. These cycles do not inject IRQs or demonstrate real
interrupt delivery, full userspace boot, remote CPU interleavings, KVM or
hardware behavior. The multithreaded lock test runs on the host; it is not a
kernel SMP campaign.

The old record-only census checked today's source against historical counts
and required old log files to be materialized. Its historical inputs now
come from immutable commit `55b91a5e91bfb6f6303d00eeeb9b8e58838d68c0`, while
the two armed regression checks continue to read the live implementation.
The frozen tree has 176085 Rust source lines; the former 176084 count was
off by one. The eleven tests were executed through a standalone wrapper
mounting the original test module and the real `successor_admits` function.
This does not count as execution of the full r01a test crate.

The archive also preserves the initial missing-amendment refusal, the
diagnostic build's private-module reference failure, the full-harness resource
failure, the first native page fault and the source-pin failures before their
reconciliation. None is relabeled as a successful OS gate.

## Recheck and reproduce

At a clean delivery checkout with the referenced Git objects, recheck the
[manifest](../../kernel/logs/sec01-irq11-boot-order/manifest.json), snapshots,
logs and Cargo provenance without a live target or running QEMU:

```bash
python3 -B kernel/logs/sec01-irq11-boot-order/evidence.py
```

To rerun the two small host harnesses, invoke Cargo from outside the checkout
to avoid inheriting the freestanding build-std configuration:

```bash
. "$HOME/.cargo/env"
irq_repo="$PWD"
irq_work="$(mktemp -d)"
cd "$irq_work"
export RUSTUP_TOOLCHAIN=nightly-2026-09-02 CARGO_INCREMENTAL=0
export CARGO_TARGET_DIR="$irq_work/host-target"
cargo test --locked --manifest-path "$irq_repo/kernel/tests/irq11-host/Cargo.toml"
cargo test --locked --manifest-path "$irq_repo/kernel/tests/boot-order-host/Cargo.toml"
```

The exact build commands, QEMU arguments, tool versions, firmware hashes and
source inventories are in the receipts. The executed scripts are retained
under `recipes/` as provenance for this executor, including their original
absolute paths. Use new output directories and private targets for a replay;
capture each kernel profile before the next build overwrites Cargo's primary
filename. The diagnostic feature is `sec01-irq11-selftest`.

The remaining acceptance work is full relevant-suite review, native IRQ
delivery and SMP interleavings, plus integration into the selected Wave 1
baseline. This delivery does not close the global SEC-01 or RUN-01 checkboxes.
