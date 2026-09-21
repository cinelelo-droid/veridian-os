# r36-k — the parked kick legs (step 36.1): exact invocations for the AMD nested-KVM box's first session

**Class: K-pending (AMD box provisioning — user-owned).** Nothing in
this file is evidence. It is the run-ready record the plan requires:
when the box exists, these legs execute as the `36-k` evidence step
without re-planning (P36-R6 / the P29-R8 posture carried forward).
Serial logs + `.cmd.txt` sidecars land in `kernel/logs/r36-k/`
(force-add — `*.log` is gitignored). This file carries
`kernel/logs/r30-k/NOTES.md` forward: every 30-k leg remains
answerable on the same boot, and the two 36.1 legs (K-36-1, K-36-2)
are added below.

## What 36.1 landed (T-evidenced elsewhere)

`SYS_VCPU_KICK` (A-36-1, ABI row 76): the async vcpu interrupt door.
The door resolves a `Vcpu`+WRITE cap under the `SYS_VCPU_PAUSE`-shaped
owner gate and latches `kick_pending` on the vcpu object — never
spinning on the vcpu latch (`try_lock` only for the dying refusal).
The vcpu's `resident_cpu` mirror (published at `run` entry, cleared
at teardown of the arm) names the IPI target: `Parked` or mirror
`VCPU_RESIDENT_NONE` → flag only; mirror names a cpu →
`send_vcpu_kick_ipi(logical)` posts `VCPU_KICK_IPI_VECTOR` (254 —
250 = preemption, 251 = TLB shootdown, 252 = pull-task, 253 =
`IRTE_ATTACH_VECTOR` host side, 255 = APIC spurious). The IDT stub
`isr_254` EOI's only; the armed INTR intercept (DQ-29-8) forces the
`#VMEXIT`, and the `svm_vcpu_run` fold consumes the flag BEFORE the
exit-code translation — the run reports `VCPU_RUN_EXIT_KICK` (16),
never a host-vector `ExternalInterrupt` (DQ-36-2(a)). A parked kick
consumes at the next run entry, before backend dispatch — the same
chain TCG evidences verbatim.

## Why these legs are K-only (the DQ-29-1 bound) — carried verbatim

QEMU TCG on this box (6.2.0) advertises `svm`+`npt` but not
`nrip-save` on the pinned profile CPU (`qemu64,+svm,+npt`) — the
kernel's standing ruling refuses SVM guests without NRIPS
(`MissingCapability("nrips")`, P29-R5). Every Devin box is Intel
(`vmx` host flag; no `svm` in `/proc/cpuinfo`), so **no resident
`vmrun` exists on this hardware class and the kick-IPI legs cannot
run on Devin boxes.** K requires an AMD host with:

```text
test -e /dev/kvm
grep -m1 '^flags' /proc/cpuinfo | grep -qw svm
grep -m1 '^flags' /proc/cpuinfo | grep -qw npt
grep -m1 '^flags' /proc/cpuinfo | grep -qw nrip_save
cat /sys/module/kvm_amd/parameters/nested   # must print 1 (or Y)
```

(VeridianOS runs as the outer guest; nested SVM is what exposes the
SVM/NPT/NRIPS the run arm probes.)

## The runner shape

The K legs ride the 36.1 runner (`tools/run-r36-1-tcg.sh`) with KVM
substituted for TCG — same disk build, same ESP/OVMF-pflash staging,
initramfs carrying **only `vmm_smoke.elf`**. Accel/CPU take the
`tools/run-qemu-linux-kvm.sh` KVM profile:

```text
accel:  -accel kvm
cpu:    -cpu host,+nx,+xsave,+svm,+npt,+nrip-save
machine: -machine q35 -m 256 -smp 4 -serial stdio -no-reboot -no-shutdown
firmware: OVMF_CODE_4M.fd (readonly pflash) + a per-run OVMF_VARS copy
drive:  -drive format=raw,file=fat:rw:<esp dir>   (BOOTX64.EFI, kernel.bin,
        init.elf, initramfs.tar = { vmm_smoke.elf })
kernel features: r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm
```

Build + launch block (the r30-k recipe verbatim with destination names
swapped — write `tools/run-r36-k-kvm.sh` from `run-r36-1-tcg.sh` with
the accel/cpu/smp swap, or run this directly):

```bash
set -euo pipefail
cd <repo>                       # this tree, lane branch or its merge

cargo build -p veridian-bootloader --target x86_64-unknown-uefi --release
cargo build -p veridian-kernel --target x86_64-unknown-none --release \
    --features r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm

RUSTFLAGS_INIT='-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker'
RUSTFLAGS="$RUSTFLAGS_INIT" cargo build -p init --target x86_64-unknown-none --release

RUSTFLAGS_AGENT='-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker'
RUSTFLAGS="$RUSTFLAGS_AGENT" cargo build -p vmm_smoke --target x86_64-unknown-none --release

esp=target/esp-k
mkdir -p "$esp/EFI/BOOT" "$esp/EFI/veridian" target/r36-k-stage
objcopy="$(find "$(rustc --print sysroot)/lib/rustlib" -type f -name 'llvm-objcopy*' | head -n 1)"
"$objcopy" -O binary \
    target/x86_64-unknown-none/release/veridian-kernel \
    target/x86_64-unknown-none/release/veridian-kernel.bin
cp target/x86_64-unknown-uefi/release/veridian-bootloader.efi "$esp/EFI/BOOT/BOOTX64.EFI"
cp target/x86_64-unknown-none/release/veridian-kernel.bin    "$esp/EFI/veridian/kernel.bin"
cp target/x86_64-unknown-none/release/init                   "$esp/EFI/veridian/init.elf"
cp target/x86_64-unknown-none/release/vmm_smoke              target/r36-k-stage/vmm_smoke.elf
(cd target/r36-k-stage && tar --format=ustar -cf ../esp-k/EFI/veridian/initramfs.tar vmm_smoke.elf)

mkdir -p kernel/logs/r36-k
cp /usr/share/OVMF/OVMF_VARS_4M.fd kernel/logs/r36-k/OVMF_VARS.fd
qemu-system-x86_64 \
    -accel kvm -cpu host,+nx,+xsave,+svm,+npt,+nrip-save \
    -machine q35 -m 256 -smp 4 \
    -serial stdio -no-reboot -no-shutdown -display none \
    -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
    -drive if=pflash,format=raw,file=kernel/logs/r36-k/OVMF_VARS.fd \
    -drive format=raw,file=fat:rw:target/esp-k \
    2>&1 | tee kernel/logs/r36-k/r36-k-kvm.log
```

`-smp 4` is the `run-qemu-linux-kvm.sh` posture — for the resident
legs it matters doubly: a second host core is where the kicker thread
runs while cpu0 sits inside `vmrun`.

## The parked legs

### K-36-1 — resident kick interrupts an in-flight `vmrun` (new at 36.1)

**K-pending (AMD box provisioning — user-owned).** With the vcpu
resident (a `vmrun` in flight — the window that doesn't exist on
Devin hardware), `SYS_VCPU_KICK` must: latch `kick_pending`, read the
resident mirror, and post `VCPU_KICK_IPI_VECTOR` (254) at that cpu.
The armed INTR intercept forces the exit; the fold consumes the flag
and reports `VCPU_RUN_EXIT_KICK` (16) — never a host-vector
`ExternalInterrupt` carrying 254 (DQ-36-2(a)). **Pin:** a kicked
in-flight run returns `exit=KICK` and no `EXTERNAL_INTERRUPT` exit in
the log carries vector 254 (254 as an exit vector is a finding — the
fold consumed nothing). Invocation: the runner block above; the
kick legs in `vmm_smoke` drive it — under KVM the parked-kick legs
stay valid verbatim and the resident window opens once real `vmrun`s
run. If a dedicated resident-kick leg is wanted beyond the natural
ordering, `vmm_smoke` can kick from a second thread while thread A
sits in `vcpu_run` — the door's typed refusals and flag semantics are
already T-evidenced, so the K leg adds only the IPI/fold observation.

### K-36-2 — kick-under-load ordering (new at 36.1)

**K-pending (AMD box provisioning — user-owned).** A kick issued
while the cpu is deep in the guest window must still surface class 16
promptly — the IPI lands on the resident cpu and the fold consumes at
the next `#VMEXIT`, so the contract is "the current or next run
observes the kick" (P36-R2: the door returns on latch+IPI, not on the
exit). Record: kick→exit latency if observable on serial ordering,
any coalesced-kick stream under repeated kicks, and ordering vs the
host-tick `ExternalInterrupt` leg (30-k K-3 — a kick that lands in
the same window as a tick reports KICK, not the tick's vector; the
tick is still observed on a subsequent run or a later window, never
lost — record whichever ordering the box produces and promote neither
way).

### Carried legs — the 30-k set still answers on the same boot

K-1..K-5 from `kernel/logs/r30-k/NOTES.md` ride this boot unchanged
(refusal-gate non-firing, real exit matrix, host-tick
`ExternalInterrupt`, live pause/teardown, bulk-map sanity). The 36.1
kick legs add markers between `vcpu_pause refused on non-vcpu` and
`gmem_unmap GPA 0x0 ok`; under KVM the parked-kick legs stay
identical in text (the flag + entry consume are backend-neutral) and
the resident legs above cover the new mechanism.

## §9.5 currency note (36.1)

An entry-consumed kick writes NO currency records — nothing ran
(`entered_backend` stays false through the consume, so
`last_cpu`/`ever_entered`/`run_cpu_mask` are untouched; host pin
r36_1). A fold-consumed kick follows a real `vmrun` and DOES write
the records — the masks then carry the cpu that actually ran, the
same P29-R5 shape the 30.6 teardown pins assert.

---

## n-32-1 / n-32-2 records landed at 36.5 (A-36-3)

The carried-verbatim convention is 36.7's, but the records land here —
the authored-trigger legs these conventions govern are now model arms.
Both conventions are recorded verbatim from their source notes
(`kernel/logs/r35-k/NOTES.md` — "K-leg conventions (32-rev notes
recorded at 33.5)"; `kernel/logs/r32-7/config-write-histogram.md` —
"Amendments at Phase-33 (33.5 sweep)").

### n-32-1 — IOAPIC `eoi` matches in-flight on the *current* RTE vector; masked asserts don't latch `irr` (verbatim record)

Carried verbatim from `REVIEW-INTERNAL-PHASE32-2026-09-21.md`:
`vmm_smoke/src/pt/ioapic.rs` — `eoi` clears in-flight entries whose
recorded vector equals the vector decoded from the *current* RTE; a
guest that reprograms the RTE (vector, or a masked→unmasked+revector
sequence) between `notify` and `eoi` strands the in-flight entry —
every later `notify` hits the coalesce gate and the pin wedges until
`unbind`. Relatedly, `notify` returns `Masked` *before* latching
`irr`, so an edge-triggered assert arriving while masked is dropped
rather than pended (level-triggered self-heals on re-assert).
**Convention for the K legs:** both are model-semantics gaps on
guest-shaped writers the K legs exercise for the first time — record
the observed verdicts verbatim there before hardening; the flat-file
open item below is the landing place if a literal select/window
surface ever materializes. Applies to 32-K2's EOI leg and to 33-K1 —
the stock driver's IOAPIC programming is the first unauthored writer.

**36.5 binding:** the `notify` masked arm now keys on the authored
trigger mode — a masked level assert latches `pend` and delivers on
the next unmasked notify; a masked edge assert drops outright
(`pend` untouched). n-32-1's masked-edge-drop and level-self-heal are
thus authored-behavior legs on `tools/run-r36-5-tcg.sh` (`pt ioapic
authored masked-level pended pend=0x800` → `authored masked-level
delivered pend=0x0`; `authored masked-edge dropped pend=0x0` →
`authored edge re-assert injected`). The eoi current-vector match is
unchanged — what hardening remains is still the K-leg observation the
convention names.

### n-32-2 — the straddling-write flag convention (verbatim record)

The 32-rev noted that a write *straddling* a region boundary (e.g. a
dword at `0xFE` past the 256 B image, or a write spanning a BAR slot
edge) commits its in-region bytes and drops the rest **uncounted** —
the returned verdict is the acting class (`CommandForwarded`,
`MsixShadowed`, `BarProgram`, …), not a `DropClass`, so the histogram
shows a partially-applied write as fully applied. Convention adopted
(here and in `kernel/logs/r33-k/NOTES.md`): **flag-not-miss** — a
straddling write observed on a K leg is recorded verbatim as a
flagged observation (in-region bytes committed, out-of-region bytes
silently dropped), not scored as a histogram miss and not hardened
this phase; the model is mechanism, the authored writers don't
straddle.

**36.5 binding:** unchanged — n-32-2 rides unchanged because the
IOAPIC RTE legs program whole lo/hi dwords (`program_rte` writes the
full pair); no straddling write exists on the authored-trigger legs.
The convention stays parked as the K-leg rule.
