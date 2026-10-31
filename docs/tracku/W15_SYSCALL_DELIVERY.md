# W15-SYSCALL-DELIVERY -- guest syscall delivery (SYSCALL/MSR path): kernel-owned MSR swap armed end-to-end

Status: **BOUNDED-DONE** on `feat/w15-syscall-delivery` (base
`origin/wave1/integration` @`8ae09eb31`). Owner ruling implemented: the
guest's syscall MSRs (SYSENTER_CS/ESP/EIP, STAR, LSTAR, CSTAR, SFMASK,
KERNEL_GS_BASE) are kernel-owned -- saved/restored by hardware on each VM
exit/entry through a per-VMCS MSR bitmap + load/store areas, the standard
KVM approach. Zero new `VCPU_SREG_*` rows. Evidence: fresh canonical
carrier log `kernel/logs/w15-syscall-delivery/carrier-release.host-smp1-m768.log`
(182,445 lines, sha256 `87df45e2493dd13f104d553cd6bc79b6ab57df726b4a135e5021cdbe3c9d5156`).

## 1. What the lane had to deliver

init's `write()` to /dev/console goes through a guest->kernel syscall.
The guest `syscall` needs `EFER.SCE` (door-managed already, verify-only)
plus authored `STAR`/`LSTAR`/`CSTAR`/`SFMASK`/`KERNEL_GS_BASE`. At base,
wrmsr to those indexes exited and hit `msr_write_kind`'s `Unsupported`
arm -- swallowed (`unsupported_msrs=3`).

## 2. What landed

- `kernel/src/arch/x86_64/vmx.rs`: `Vmcs` gains `msr_bitmap` +
  `msr_area` (two 4 KiB `VmxRegion`s); `w15_msr_bitmap_pass` clears the
  8 indexes' read+write bits; `configure_vmcs_msr_swap` authors both
  images' index fields, re-reads host values live, vmwrites the bitmap
  address + 3 area addresses + 3 counts; proc-ctl bit 28 folds in.
- `kernel/src/arch/x86_64/vmxrun.rs`: `vmx::configure_vmcs_msr_swap(vmcs)`
  inside `VMX_RUN_GATE` after the signature-frozen controls call; first
  entry prints `[HYP] VMCS msr swap ok: n=8 armed`.
- `vmm_smoke/src/linux_leg.rs`: ring census -- per-exit `VCPU_REG_RIP`,
  low->high = entry, high->low = return (site = first user RIP after the
  kernel span = the kernel->user landing), committed injects debit the
  next landing, `w15 efer sce armed` flag, `w15 sys done:` close line
  (`site_ovf` counts site-table drops past the 8-slot caps).
- `vmm_smoke/src/boot/consumer.rs`: `MsrWrite::Unsupported` doc records
  the pass-through (arm unchanged -- fallback disposition on a platform
  whose capability fold drops the bitmap bit).
- `.gitignore` + `!kernel/logs/w15-syscall-delivery/**/*.log`.

Nested-KVM fix-in-flight: the guest image's index fields must be authored
-- a zeroed guest list failed `vmlaunch` with reason `0x80000022` qual `1`
(KVM `nested_vmx_load_msr` refuses index 0, returns `i+1`).

## 3. Fresh-run evidence (verbatim)

```text
[HYP] VMCS msr swap ok: n=8 armed
[vmm_smoke] w15 sys entry rip=0xffffffff812a051a exits=19
[vmm_smoke] w8 msr w0xc0000080=0x901
[vmm_smoke] w15 efer sce armed exits=22
[guest] [  363.785497] Freeing initrd memory: 1840K
[guest] [  363.785497] Serial: 8250/16550 driver, 4 ports, IRQ sharing enabled
[vmm_smoke] w9 halt: rip=0xffffffff822b56cf rsp=0xffffffff82c03e80 rflags=0x206 if=1
[vmm_smoke] w10 pit2 ch0_armed=0 ch0_count=0 irq0=0 ch2_armed=0 ch2_count=0 gate=0 out2=0
[vmm_smoke] w15 wake vec=0x20 src=4 entry=1 polls=1
[HYP] VM-exit reason=0x80000021 qual=0x0 rip=0xffffffff822b56cf -> stop
[HYP] entry-fail image: efer=0xd01 entry=0x13fb intst=0x1 act=0x0 dbgctl=0x0 sysenter=0x10/0xfffffe0000003000/0xffffffff81001db0 bnd=0x0
[HYP] VM-exit reason=0xc qual=0x0 rip=0xffffffff822b56ce -> stop   (re-halt: retry entered and immediately hit HLT)
[vmm_smoke] w15 park bound: 2048 polls without a deliverable vector if=1
[vmm_smoke] w4 run done: exits=33951 guest_bytes=16307 unsupported_msrs=0
[vmm_smoke] w15 done: halt_entries=2 wake_deliveries=1 resumed_exits=1 park_polls=2049
[vmm_smoke] w15 sys done: entries=1 returns=0 injected=0 efer_sce=1 esites=1 rsites=0
```

Door change proven: zero `w8 msr` lines for the 8 swap indexes all run
(grep-verified); EFER/GS/FS and misc MSRs still exit through the door.

## 4. Parked verbatim -- the NEXT bound

The guest reached `kernel_init_freeable` -> initramfs unpack -> initcalls
through `Serial: 8250/16550 driver`, then halted with IF=1 and no armed
tick source (`pit2 ch0_armed=0 lvtt=0` at the halt dump). One wake
delivered (`vec=0x20`); the injected entry bounced once on
`0x80000021` (invalid guest state; image shows `intst=0x1`
blocked-by-STI -- a nested-compose edge on the wake injection), the retry
entered and the guest re-halted; 2048 polls with no further vector.
Userspace never ran -- no userspace `syscall` dispatched this run. The
bound is interrupt-source depth (LAPIC/HPET/oneshot tick delivery the
model does not generate), not the MSR path -- which is armed and proven.

## 5. Pins + gates

`kernel/tests/r01a-host/src/r_w15_syscall_delivery.rs` (8 tests):
swap surface + both-image index authoring, arm wiring inside the run
gate, no-new-door-rows sweep, census surface + inject-debit sites,
fresh-log census + swap-index exit absence + order chain, parked items
verbatim, docs, bookkeeping.

Suite: `cd /tmp && RUST_MIN_STACK=16777216
R01A_HOST_REPO_ROOT=<repo> cargo test --manifest-path
<repo>/kernel/tests/r01a-host/Cargo.toml --lib -- --test-threads=1`.
abi-freeze: `bash tools/check-abi-freeze.sh` (PASS -- zero
shared/SYS_* surface). Expected-red: 7 sibling pins on this lane's
footprint, classified in the sidecar (vmx.rs census literals by design;
`r_rev_w15_halt_wake::zero_production_bytes` red by owner ruling --
kernel/src legitimately carries W15 bytes now).
