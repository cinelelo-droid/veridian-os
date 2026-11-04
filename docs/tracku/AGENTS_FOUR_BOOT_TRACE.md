# Four boot and IPC trace corrections — 04/11/2026

Delivery branch: `fix/agents-four-boot-trace`, targeting `wave1/integration`.
Base: `3fbbfe4d3348b01b87402e298b22f7a97f9bb776`, the preceding cumulative
IRQ/LAPIC correction on Wave 1 `c1c46da607`. Both integration names still
pointed to `c1c46da607` after the 04/11 fetch. This branch includes the earlier
delivery; do not apply that ancestor again as a separate patch.

Compiled and native-tested source:
`c41c89250c757ded4369b979ceaeccc45cd96ed0`.
**Status: implemented on the topic branch, pending integration.**

## The four changes

1. **SEC-01 / F-BH2-7 — initialize BootInfo before borrowing.** Firmware
   pages are borrowed as `MaybeUninit<BootInfo>`. `BootInfo::initialize_in`
   writes a complete typed value before returning a typed reference. The
   producer helpers and six host tests adapt the existing solo correction;
   enum/Option validity is established without interpreting arbitrary bytes.
   The x86_64 layout remains 6712 bytes, alignment 8, with the same field
   offsets. This does not introduce a foreign-writer-safe boot ABI or promise
   initialized padding/inactive payload bytes.
2. **BOOT-02 / F-BH2-6 — bounded, complete image reads.** Reuse the existing
   solo `file_load` helper: admit kernel/initrd up to 32 MiB each and initramfs
   up to 64 MiB; reject zero, unrepresentable and excessive sizes before I/O
   or allocation. Reservation is fallible. Successful short reads make
   progress until the advertised length; premature EOF and errors never
   return partial success. Only genuine NotFound permits an optional image
   to be absent. The Wave adapter preserves searching every SFS volume;
   present invalid images stop boot rather than falling through to another
   copy. Volume access failures cannot silently turn into optional absence.
3. **BOOT-02 / F-BH2-4 — release failed deposit candidates.** On an address
   allocation refusal, release exactly that attempt's successfully acquired
   prefix, one page at a time in reverse order. Stop before the untouched
   suffix and preserve the refusing/foreign page. A release error halts boot
   before retry; successful candidates retain ownership. The failure census
   now records the first refusing page per candidate and labels that count
   accordingly. This does not claim the mapped/BSS tail (F-BH2-1) or reclaim
   boot-services memory (F-BH2-5).
4. **TRACE-01 / F-GC-1 — one pending-set event per delivered send.** Remove
   the adjacent duplicate PENDING_AFTER_SET event; retain its location after
   transfer commit and before generation-checked wakeup. The first build
   with tracing enabled exposed 19 existing by-value calls to an event API
   accepting &Capability. Those sites now borrow their resolved local handle
   in SEND/RECV, allowing the r01b-runtime-ipc profile to compile. IPC delivery
   and authority checks retain their contracts. The original live regression
   now passes; the historical defective-site capture reads its immutable
   audit base, so it no longer demands recreating the duplicate in live code.

Before selecting these tasks, the VCPU designation correction for F-VL2-2
was found already present in `Vm::inject_interrupt`; it was not reimplemented
or counted as a fifth task. Its global disposition still requires review.

## Evidence

The [manifest](../../kernel/logs/agents-four-boot-trace/manifest.json) retains
commands, tool versions, source hashes, Cargo metadata, binary snapshots,
native image contents and logs, including unsuccessful attempts.

| Gate | Result and scope |
|---|---|
| Four structural witnesses | fail on the base; pass on the corrected source |
| New focused host harness | 23 passed: 6 BootInfo, 10 bounded read, 6 rollback/integration guards, 1 trace-order guard |
| Rollback-disabled mutation | 3 tests fail as required; production source restored |
| Original guestctl tests, scoped wrapper | 2 passed: live event count and historical defective-site capture |
| Prior IRQ/boot regressions | 7 IRQ tests and 1 BSP ordering test passed |
| ABI freeze/provenance | passed with two scoped record-class companions |
| Release outputs | default, IRQ+IPC-trace and logical-topology kernels; normal and rollback-diagnostic UEFI |
| Primary Cargo provenance | 5 fresh=false outputs, exclusive target, source/owner bindings and immediate snapshots |
| Normal native cycles | 3 TCG smp1, valid BootInfo through normal initialization to real IOAPIC diagnostic |
| Native rollback cycles | 3 TCG smp1, actual UEFI allocator fixture, then normal handoff and IOAPIC diagnostic |
| Multi-SFS lookup | 1 TCG smp1, boot UEFI on first volume, kernel only on second volume |
| Excessive image admission | kernel 32 MiB+1, initrd 32 MiB+1 and initramfs 64 MiB+1 refused by real UEFI loader, before kernel entry |

The rollback diagnostic allocates three real firmware pages, leaves the middle
one owned, and frees its neighbors. The production candidate helper acquires
the first page, is refused the middle one, then rolls back. Address allocations
confirm the first page is reusable, the middle remains owned and the suffix is
untouched. All three fixture pages are released before normal loading resumes.
This is a controlled contention fixture, not a naturally occurring map race.
The diagnostic is opt-in (`boot-regression-selftest`); the default is empty.

Every native case uses q35, qemu64+NX, 256 MiB, TCG and one CPU, with fresh
OVMF VARS and read-only VirtIO-backed virtual FAT volumes. Positive cases reach
the existing IRQ diagnostic after memory/CAP/scheduler/interrupt initialization,
restore the original IOAPIC RTE and halt before userland loading. Two seconds
of observation follow the expected marker/refusal chain. QEMU's intentional
termination is distinct from each case's marker-based verdict.

The first host attempt retained an inherited fixture whose stride 128 with
32x32 pixels exceeded its 4096-byte framebuffer. Wave's existing validator
correctly refused it. The fixture now uses stride 32; production validation
was not relaxed. The first traced-kernel compile failure and amendment-gate
refusal are also retained; the final campaign was rerun from a clean commit
in a new private target. No failed attempt is relabeled as a successful gate.

## Recheck and limits

At a clean delivery checkout, with its referenced Git history:

```bash
python3 -B kernel/logs/agents-four-boot-trace/evidence.py
```

To rerun the focused harness, invoke Cargo outside the checkout, avoiding its
freestanding build-std configuration:

```bash
. "$HOME/.cargo/env"
four_repo="$PWD"
four_work="$(mktemp -d)"
cd "$four_work"
RUSTUP_TOOLCHAIN=nightly-2026-09-02 CARGO_INCREMENTAL=0 \
  CARGO_TARGET_DIR="$four_work/target" cargo test --locked \
  --manifest-path "$four_repo/kernel/tests/agents-four-host/Cargo.toml"
```

Executed recipes retain their original executor paths; allocate new output
directories and targets for a replay. The verifier checks archived provenance
and snapshots without the original Cargo caches or a running QEMU instance.
The preceding IRQ/LAPIC archive remains tied to its own delivery SHA.

This campaign does **not** execute the monolithic historical r01a suite,
deliver an IRQ, exercise an actual Ring 3 IPC rendezvous or demonstrate a full
shell/userland boot. In particular the trace change has source-order coverage
and an enabled release build, not a native IPC event-stream campaign. SMP,
KVM and hardware validation remain pending. No global SEC-01, BOOT-02,
RUN-01 or VAL-01 checkbox is closed; integration must validate the combination.
