//! Phase 29 (29.4) -- `vmm_smoke` bare-payload runner.
//!
//! Exercises the full R0.5 Vm-family path from ring 3 against the
//! checked-in 16-bit payload blob (P29-R7 -- the blob is data, no
//! assembler dependency):
//!
//!   authority → `SYS_VM_CREATE` → `SYS_VM_DERIVE_GMEM` →
//!   `SYS_GMEM_MAP` × 2 (GPA 0 = blob page, GPA 0x1000 = scratch;
//!   GPA 0x2000 deliberately unmapped) → `SYS_VCPU_CREATE` →
//!   intercept programming (`SYS_VM_SET_IO_INTERCEPT` port 0xE9,
//!   `SYS_VM_SET_MSR_INTERCEPT` MSR 0xC0010114 read+write) →
//!   bounded `SYS_VCPU_RUN` loop → `SYS_VCPU_REGS` door chain (30.1) →
//!   `SYS_VM_INJECT_INTERRUPT` callable leg + refused lifecycle ops
//!   (30.6 sweep) → `SYS_VCPU_PAUSE` on the never-entered vcpu →
//!   ordered `SYS_GMEM_UNMAP` (incl. re-unmap refusal) → exit; the
//!   `SYS_PROCESS_EXIT` §9 teardown of the never-entered Vm family is
//!   chained on `[TEARDOWN]` markers (freed vCPU/Vm, §9.5 masks,
//!   host-gated gmem flush quarantine).
//!
//! Evidence classes (P29-R8): on this TCG box the profile CPU has SVM
//! and NP but no NRIP-save (DQ-29-1), so the run arm's hard precondition
//! (P29-R5) refuses `SYS_VCPU_RUN` with `MissingCapability("nrips")`
//! → `SYS_ERR_VM_UNSUPPORTED`. That refusal is the pinned PASS marker;
//! the real vmrun exit matrix stays K-pending until the AMD nested-KVM
//! box lands, and the legs below run unmodified there.
//!
//! Per DQ-29-4 the `SYS_VCPU_RUN` wire today is RAX=0, RDX=kind,
//! R8=payload0, R9=payload1 -- R8 is NOT guest NRIP yet (that packing is
//! the A-29-1 `SYS_VCPU_REGS` amendment, drafted in
//! `vmm_smoke/A-29-1-DRAFT.md`). Payloads below are printed as `p0`/`p1`.

#![no_std]
#![no_main]

// Phase 30.3 -- the guest-boot artifact builders (`BOOT-SPEC.md`). Pure
// `no_std` data code, host-pinned by `r30_3`; the door leg above is the
// TCG evidence, these modules are consumed by the K-phase Linux runner.
// Dormant here by design -- evidence-pinned code, not parked text.
#[allow(dead_code)]
mod boot;

// Phase 31.5 -- the VB1 `vbridge` codec harness: the vmm-side session
// machine + connector double over the frozen `vbridge_contract` consts
// (P31-R7; host pins `r31_5` mount the tree). Dormant-compiled like
// `boot/` -- the live wire arrives with the K-phase vsock binding.
#[allow(dead_code)]
mod vb1;

// Lane 5 (linux-bridge) -- the K-phase adapter binding the VB1
// accepter session to the virtio-vsock endpoint surface
// (`vb1_vsock::VbVsockEndpoint`): the guest `vbridge` stream at
// CID 3 -> host port 1024 lands on a live `Session`. Dormant-
// compiled like `vb1/` until the Linux leg instantiates the vsock
// device (Lane 4/boot coordination); host pins `r_lane5_vbvsock`
// mount the file and drive it through the real device model.
#[allow(dead_code)]
mod vb1_vsock;

// Phase 31.1 -- the virtio-pci transport + split-virtqueue engine
// (P31-R2..R5). Same discipline as `boot`: pure `no_std` guest-RAM
// data code, host-pinned by `r31_1`, dormant-compiled here.
#[allow(dead_code)]
mod virtio;

// Phase 32.3 -- the passthrough device model (P32-R3..R7): cfg shadow
// over the row-74/75 doors, BAR mirror into guest NPT, RAM-backed
// IOAPIC chain, INV-PT-1 bookkeeping, teardown orderer. Pure `no_std`
// data code over the `PtDoor` trait; host-pinned by `r32_3`,
// dormant-compiled here -- the K legs wire the real libveridian shim.
#[allow(dead_code)]
mod pt;

// Phase 32.4 -- the TCG leg driver for the pt model: `pt_leg::run`
// self-detects the pt-armed claim in the DDENV (init `pt` feature,
// DQ-32-9) and drives the model's verbs through `RealDoor`, the live
// syscall-door shim. Under non-pt profiles the DDENV has no e1000
// entry and run() returns without emitting a byte -- the non-pt serial
// stream is unchanged. Declared per the 32.4 scope grant (the thin
// runtime shim lives here as `pt_leg`'s `RealDoor`).
mod pt_leg;

// W4 (KI-2) -- the Linux-bzImage consumer leg: `linux_leg::run`
// self-detects the payload info page init's `stage_domain_payload`
// mapped (a null magic on every non-carrier profile -- the zeroed
// marker page -- so run() returns without a byte and the byte stream
// stays identical). On the carrier profile it commits the staged
// bzImage + initramfs plus guest zeros into gmem, authors the
// flat-32 vcpu state, and drives the emulated run loop.
mod linux_leg;

mod cap_rights;

// EXT-IOMMU: host-controlled bounded model; guest discovery remains absent.
#[allow(dead_code)]
mod iommu;

// EXT-INJECTION: typed host model; hardware entry stays behind the frozen door.
#[allow(dead_code)]
mod event_injection;

use core::panic::PanicInfo;
use core::ptr;

use libveridian::syscalls::{
    cnode_move, cnode_revoke, frame_unmap, gmem_map, gmem_map_range, gmem_unmap, print,
    process_exit, retype, thread_id, vcpu_create, vcpu_kick, vcpu_pause, vcpu_read_nrip,
    vcpu_reg_read, vcpu_reg_write, vcpu_regs, vcpu_run, vcpu_set_rip, vcpu_sreg_read,
    vcpu_sreg_write, vcpu_sregs, vm_create, vm_derive_gmem, vm_inject_interrupt,
    vm_set_io_intercept, vm_set_msr_intercept, vspace_map_frame,
};
use libveridian::{
    CAP_TYPE_CNODE, CAP_TYPE_FRAME, FRAME_MAP_WRITE, GMAP_PERM_EXEC, GMAP_PERM_READ, GMAP_PERM_WRITE,
    IO_INTERCEPT_OUT, IO_INTERCEPT_SIZE_1, IO_INTERCEPT_SIZE_SHIFT, MSR_INTERCEPT_READ,
    MSR_INTERCEPT_WRITE, SYS_ERR_RECLAIM_RETAINED, SYS_ERR_VM_DENIED, SYS_ERR_VM_INVALID,
    SYS_ERR_VM_UNSUPPORTED,
    VCPU_REGS_OP_READ, VCPU_REGS_OP_WRITE, VCPU_REG_END, VCPU_REG_NRIP, VCPU_REG_RAX,
    VCPU_REG_RIP, VCPU_RUN_EXIT_CPUID, VCPU_RUN_EXIT_DEBUG, VCPU_RUN_EXIT_EPT_VIOLATION,
    VCPU_RUN_EXIT_EXCEPTION, VCPU_RUN_EXIT_EXTERNAL_INTERRUPT, VCPU_RUN_EXIT_HALT,
    VCPU_RUN_EXIT_INVALID_INSTRUCTION, VCPU_RUN_EXIT_IO, VCPU_RUN_EXIT_KICK,
    VCPU_RUN_EXIT_MSR, VCPU_RUN_EXIT_NESTED_PAGING_FAILURE, VCPU_RUN_EXIT_NPF,
    VCPU_RUN_EXIT_PAUSE, VCPU_RUN_EXIT_SHUTDOWN, VCPU_RUN_EXIT_TIMER, VCPU_RUN_EXIT_UNKNOWN,
    VCPU_SREGS_OP_READ, VCPU_SREGS_OP_WRITE, VCPU_SREG_CR0, VCPU_SREG_CR3, VCPU_SREG_CS_AR,
    VCPU_SREG_DS_BASE, VCPU_SREG_END, VCPU_SREG_ES_AR, VCPU_SREG_GDTR_BASE,
    VCPU_SREG_GDTR_LIMIT, VCPU_SREG_IDTR_BASE, VCPU_SREG_IDTR_LIMIT, VCPU_SREG_LDTR_AR,
    VCPU_SREG_SS_BASE, VM_BACKEND_SVM, VM_BACKEND_VMX,
};

/// Minimal root CSpace layout (ADR-0005 + DDENV authority delivery).
///
/// `VMM_AUTHORITY_SLOT` (cptr 32) is where the DDENV/init path installs
/// this component's `VM_HOSTING` `Authority` cap (R0.8 §6, R0_E1 row
/// 50): init claims the inventory's virtualization record via
/// `SYS_DEVICE_CLAIM` on behalf of the spawned driver domain, and the
/// delivered cap lands at the agreed slot. If the claim/DDENV path is
/// not present at runtime, the slot is empty and `SYS_VM_CREATE` fails
/// honestly with `SYS_ERR_VM_DENIED` -- there is no fallback grant.
// F-22-4 (22.4d): SELF_CNODE removed -- CPtrs in this smoke client are
// bare root-CNode slot indices (radix-0 self root).
const UNTYPED_SLOT: u64 = 1;
/// Backing frame for guest-physical page `GPA_BLOB` (0x0).
const BLOB_FRAME_SLOT: u64 = 2;
/// Backing frame for guest-physical page `GPA_SCRATCH` (0x1000).
const SCRATCH_FRAME_SLOT: u64 = 3;
const VMM_AUTHORITY_SLOT: u64 = 32;
const VM_CAP_SLOT: u64 = 4;
const GMEM_CAP_SLOT: u64 = 5;
const VCPU_CAP_SLOT: u64 = 6;
/// Root slot of the 30.2 bulk-map window CNode -- dropped before exit so
/// its ~1 Ki frame caps stay outside the destroy pass's candidate bound.
const WIN_CN_SLOT: u64 = 7;
/// Never-populated root slot -- the 36.1 dead-cap kick leg (36.1).
const DEAD_SLOT: u64 = 8;

/// Scratch VA used to stage the blob into its backing frame before the
/// frame is mapped as guest memory (same convention as the TCG driver's
/// MMIO window).
const STAGE_VADDR: u64 = 0x0000_4000_0000_0000;

/// Guest-physical addresses: blob page at 0, writable scratch page at
/// 0x1000, and 0x2000 left unmapped on purpose -- the payload's load
/// from [0x2000] is the `VmExit::Npf` leg.
const GPA_BLOB: u64 = 0x0;
const GPA_SCRATCH: u64 = 0x1000;
const GPA_UNMAPPED: u64 = 0x2000;

/// Intercept programming (P29-R6 -- the bitmaps are programmed by the
/// kernel at control-op time so the K legs run unmodified):
/// - `OUT` to debug port `0xE9`, 1 byte.
/// - `MSR_VM_CR` (`0xC0010114`), read + write.
const DEBUG_IO_PORT: u16 = 0x00e9;
const GUEST_MSR: u32 = 0xc001_0114;

/// The checked-in bare payload -- `vmm_smoke/payload/blob.bin`
/// (listing: `blob.asm`). 4 KiB, 16-bit real mode, RIP 0.
const BLOB: &[u8; 4096] = include_bytes!("../payload/blob.bin");

/// Bound on the exit loop -- defense against a non-terminating guest;
/// the blob's `HLT` ends the sequence well inside this limit.
const MAX_EXITS: u32 = 8;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    print("[vmm_smoke] PANIC\n");
    process_exit();
}

fn print_u64(mut n: u64) {
    if n == 0 {
        print("0");
        return;
    }
    let mut buf = [0u8; 32];
    let mut i = 32usize;
    while n > 0 {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    // SAFETY: the slice contains only ASCII digits.
    unsafe {
        let s = core::str::from_utf8_unchecked(&buf[i..]);
        print(s);
    }
}

fn print_hex(mut n: u64) {
    print("0x");
    if n == 0 {
        print("0");
        return;
    }
    let mut buf = [0u8; 16];
    let mut i = 16usize;
    let hex = b"0123456789abcdef";
    while n > 0 {
        i -= 1;
        buf[i] = hex[(n & 0xf) as usize];
        n >>= 4;
    }
    unsafe {
        let s = core::str::from_utf8_unchecked(&buf[i..]);
        print(s);
    }
}

fn describe_err(code: u64) -> &'static str {
    match code {
        SYS_ERR_VM_UNSUPPORTED => "VM_UNSUPPORTED",
        SYS_ERR_VM_DENIED => "VM_DENIED",
        SYS_ERR_VM_INVALID => "VM_INVALID",
        _ => "VM_UNKNOWN",
    }
}

fn describe_exit(kind: u64) -> &'static str {
    match kind {
        VCPU_RUN_EXIT_HALT => "HALT",
        VCPU_RUN_EXIT_PAUSE => "PAUSE",
        VCPU_RUN_EXIT_IO => "IO",
        VCPU_RUN_EXIT_MSR => "MSR",
        VCPU_RUN_EXIT_CPUID => "CPUID",
        VCPU_RUN_EXIT_EXCEPTION => "EXCEPTION",
        VCPU_RUN_EXIT_EPT_VIOLATION => "EPT_VIOLATION",
        VCPU_RUN_EXIT_NPF => "NPF",
        VCPU_RUN_EXIT_SHUTDOWN => "SHUTDOWN",
        VCPU_RUN_EXIT_INVALID_INSTRUCTION => "INVALID_INSTRUCTION",
        VCPU_RUN_EXIT_EXTERNAL_INTERRUPT => "EXTERNAL_INTERRUPT",
        VCPU_RUN_EXIT_TIMER => "TIMER",
        VCPU_RUN_EXIT_NESTED_PAGING_FAILURE => "NESTED_PAGING_FAILURE",
        VCPU_RUN_EXIT_DEBUG => "DEBUG",
        VCPU_RUN_EXIT_UNKNOWN => "UNKNOWN",
        VCPU_RUN_EXIT_KICK => "KICK",
        _ => "UNRECOGNIZED",
    }
}

/// Carve one 4 KiB `Frame` cap out of the bootstrap untyped.
fn retype_frame(dest_slot: u64, tag: &str) -> bool {
    let rc = retype(UNTYPED_SLOT, dest_slot, CAP_TYPE_FRAME, 12, 1);
    if rc != 0 {
        print("[vmm_smoke] retype frame ");
        print(tag);
        print(" FAILED rc=");
        print_u64(rc);
        print("\n");
        return false;
    }
    true
}

/// Stage `BLOB` into the backing frame behind `frame_cptr` by mapping
/// that frame into this process's VSpace at `STAGE_VADDR`.
fn stage_blob(frame_cptr: u64) -> bool {
    let rc = vspace_map_frame(frame_cptr, STAGE_VADDR, FRAME_MAP_WRITE);
    if rc != 0 {
        print("[vmm_smoke] vspace_map_frame(stage) FAILED rc=");
        print_u64(rc);
        print("\n");
        return false;
    }
    // SAFETY: the frame is 4 KiB, mapped writable at STAGE_VADDR, and
    // BLOB is exactly 4 KiB -- ranges are disjoint and in bounds.
    unsafe {
        ptr::copy_nonoverlapping(BLOB.as_ptr(), STAGE_VADDR as *mut u8, BLOB.len());
    }
    let _ = frame_unmap(frame_cptr);
    print("[vmm_smoke] payload staged (4096B at GPA 0)\n");
    true
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    print("[vmm_smoke] alive tid=");
    print_u64(thread_id());
    print("\n");

    // 1. Carve the two 4 KiB backing frames: GPA 0 (blob) and GPA
    //    0x1000 (scratch). GPA 0x2000 is deliberately left unmapped --
    //    the blob's load from it is the NPF leg.
    if !retype_frame(BLOB_FRAME_SLOT, "blob") || !retype_frame(SCRATCH_FRAME_SLOT, "scratch") {
        process_exit();
    }
    if !stage_blob(BLOB_FRAME_SLOT) {
        process_exit();
    }
    print("[vmm_smoke] backing frames retyped (GPA 0 + 0x1000)\n");

    // 2. Create a Vm under the DDENV-delivered `VM_HOSTING` authority
    //    cap at `VMM_AUTHORITY_SLOT` (cptr 32 -- installed by init's
    //    `SYS_DEVICE_CLAIM` on this domain's behalf; R0.8 §6 / row 50).
    //    `vm_create` returns the selected backend on success (VMX=1,
    //    SVM=2).
    match vm_create(VMM_AUTHORITY_SLOT, VM_CAP_SLOT, 0 /* auto */) {
        Ok(backend) => {
            print("[vmm_smoke] vm_create OK backend=");
            match backend {
                VM_BACKEND_VMX => { print("VMX"); },
                VM_BACKEND_SVM => { print("SVM"); },
                _ => print_u64(backend),
            }
            print("\n");

            // 3. Derive the one-per-Vm GuestMemory cap.
            let vm_cptr = VM_CAP_SLOT;
            if let Err(e) = vm_derive_gmem(vm_cptr, GMEM_CAP_SLOT) {
                print("[vmm_smoke] vm_derive_gmem FAILED ");
                print(describe_err(e));
                print("\n");
                process_exit();
            }
            print("[vmm_smoke] gmem derived\n");

            // 4. Map both backing frames as guest memory (R/W/X).
            let gmem_cptr = GMEM_CAP_SLOT;
            let perms = GMAP_PERM_READ | GMAP_PERM_WRITE | GMAP_PERM_EXEC;
            if let Err(e) = gmem_map(gmem_cptr, BLOB_FRAME_SLOT, GPA_BLOB, perms) {
                print("[vmm_smoke] gmem_map GPA 0 FAILED ");
                print(describe_err(e));
                print("\n");
                process_exit();
            }
            if let Err(e) = gmem_map(gmem_cptr, SCRATCH_FRAME_SLOT, GPA_SCRATCH, perms) {
                print("[vmm_smoke] gmem_map GPA 0x1000 FAILED ");
                print(describe_err(e));
                print("\n");
                process_exit();
            }
            print("[vmm_smoke] gmem mapped at GPA 0x0 + 0x1000 (0x2000 unmapped)\n");

            // ── 4b. A-30-2 (row 73): SYS_GMEM_MAP_RANGE bulk map ──────
            // Mint a second-level CNode from the bootstrap untyped and
            // fill it with 4 KiB Frame caps until the grant exhausts --
            // the achieved count IS the DQ-30-6 ceiling evidence on the
            // TCG profile (domain untyped is 4 MiB ⇒ ~1 Ki frames, far
            // below the 32 MiB floor; 128 MiB stays the K-run target).
            // The door walks the window once and pushes ONE tracker
            // interval; per-gpa `SYS_GMEM_UNMAP` then splits it.
            {
                const TMP_FRAME_SLOT: u64 = 8;
                const WIN_RADIX_BITS: u64 = 10;
                const WIN_SLOTS: u64 = 1 << WIN_RADIX_BITS;
                const GPA_BULK_BASE: u64 = 0x4000_0000; // 1 GiB GPA -- above the
                // floored guest-RAM plan: the unmap leg retains its
                // intermediate tables, so a base inside RAM would leave
                // a live PD slot the zero-huge legs must refuse.
                let rc =
                    retype(UNTYPED_SLOT, WIN_CN_SLOT, CAP_TYPE_CNODE, WIN_RADIX_BITS, 1);
                if rc != 0 {
                    print("[vmm_smoke] r30-2 window cnode retype FAILED rc=");
                    print_u64(rc);
                    print("\n");
                    process_exit();
                }
                print("[vmm_smoke] r30-2 window cnode minted (radix 10)\n");
                let mut n: u64 = 0;
                while n < WIN_SLOTS {
                    if retype(UNTYPED_SLOT, TMP_FRAME_SLOT, CAP_TYPE_FRAME, 12, 1) != 0 {
                        break; // grant exhausted -- the real ceiling
                    }
                    if cnode_move(TMP_FRAME_SLOT, WIN_CN_SLOT, n).is_err() {
                        print("[vmm_smoke] r30-2 window cnode_move FAILED\n");
                        process_exit();
                    }
                    n += 1;
                }
                print("[vmm_smoke] r30-2 window frames=");
                print_u64(n);
                print("\n");
                // The bootstrap untyped is MINTED into every driver
                // domain -- one shared object, one shared watermark -- so
                // a sibling's retypes interleave the frame phys run.
                // The door commits the contiguous prefix each call;
                // loop at `slot_base += ret` until the window is covered
                // or the 16-extent tracker fills (whichever comes first
                // is the DQ-30-6 ceiling on this profile).
                let mut mapped: u64 = 0;
                let mut intervals: u64 = 0;
                let mut broke = false;
                while mapped < n {
                    match gmem_map_range(
                        GMEM_CAP_SLOT,
                        WIN_CN_SLOT,
                        GPA_BULK_BASE + mapped * 0x1000,
                        perms,
                        n - mapped,
                        mapped,
                    ) {
                        Ok(k) => {
                            mapped += k;
                            intervals += 1;
                        }
                        Err(e) => {
                            print("[vmm_smoke] r30-2 map_range stop rc=");
                            print_u64(e);
                            print("\n");
                            broke = true;
                            break;
                        }
                    }
                }
                if mapped == 0 {
                    print("[vmm_smoke] r30-2 gmem_map_range FAILED (nothing mapped)\n");
                    process_exit();
                }
                print("[vmm_smoke] r30-2 gmem_map_range mapped=");
                print_u64(mapped);
                print(" intervals=");
                print_u64(intervals);
                if broke {
                    print(" partial");
                }
                print("\n");
                // Overlap refusal: the same window over the same GPA
                // range must fail -- the interval tracker refuses it.
                if gmem_map_range(GMEM_CAP_SLOT, WIN_CN_SLOT, GPA_BULK_BASE, perms, n, 0).is_err()
                {
                    print("[vmm_smoke] r30-2 overlap refused\n");
                } else {
                    print("[vmm_smoke] r30-2 overlap NOT refused\n");
                }
                // Head + tail + interior unmaps must all succeed --
                // interval shrink/split against the bulk-tracked range.
                let ok_unmaps = gmem_unmap(GMEM_CAP_SLOT, GPA_BULK_BASE).is_ok()
                    && gmem_unmap(GMEM_CAP_SLOT, GPA_BULK_BASE + (mapped - 1) * 0x1000)
                        .is_ok()
                    && gmem_unmap(GMEM_CAP_SLOT, GPA_BULK_BASE + (mapped / 2) * 0x1000)
                        .is_ok();
                if ok_unmaps {
                    print("[vmm_smoke] r30-2 unmap head+tail+interior ok\n");
                } else {
                    print("[vmm_smoke] r30-2 unmap FAILED\n");
                    process_exit();
                }
            }

            // 5. Create a Vcpu.
            if let Err(e) = vcpu_create(vm_cptr, VCPU_CAP_SLOT) {
                print("[vmm_smoke] vcpu_create FAILED ");
                print(describe_err(e));
                print("\n");
                process_exit();
            }
            print("[vmm_smoke] vcpu created\n");

            // 6. Program the intercept set the payload provokes
            //    (P29-R6). Bitmaps live on the Vm; the run arm points
            //    each VMCB at them.
            if let Err(e) = vm_set_io_intercept(
                vm_cptr,
                DEBUG_IO_PORT,
                IO_INTERCEPT_OUT | (IO_INTERCEPT_SIZE_1 << IO_INTERCEPT_SIZE_SHIFT),
            ) {
                if e == SYS_ERR_VM_UNSUPPORTED {
                    // VMX (W1): no I/O-bitmap encodings are provisioned --
                    // the run arm's CPU_BASED_UNCOND_IO_EXITING intercepts
                    // every port access unconditionally, so the refused
                    // door is honest over-coverage of the traversal leg.
                    print("[vmm_smoke] set_io_intercept refused (unconditional-exit posture)\n");
                } else {
                    print("[vmm_smoke] set_io_intercept FAILED ");
                    print(describe_err(e));
                    print("\n");
                    process_exit();
                }
            }
            if let Err(e) = vm_set_msr_intercept(
                vm_cptr,
                GUEST_MSR,
                MSR_INTERCEPT_READ | MSR_INTERCEPT_WRITE,
            ) {
                if e == SYS_ERR_VM_UNSUPPORTED {
                    // VMX (W1): with the MSR-bitmap control unprovisioned,
                    // every RDMSR/WRMSR exits unconditionally -- the refused
                    // door is over-covered for the traversal leg.
                    print("[vmm_smoke] set_msr_intercept refused (unconditional-exit posture)\n");
                } else {
                    print("[vmm_smoke] set_msr_intercept FAILED ");
                    print(describe_err(e));
                    print("\n");
                    process_exit();
                }
            }
            print("[vmm_smoke] intercepts armed: io=0xe9/1b-out msr=0xc0010114/rw\n");

            // 7. Bounded `SYS_VCPU_RUN` loop (P29-R6). On TCG the first
            //    entry hits the P29-R5 precondition: the profile CPU has
            //    SVM+NP but no NRIP-save, so the kernel returns
            //    MissingCapability("nrips") -> SYS_ERR_VM_UNSUPPORTED --
            //    the pinned PASS-by-refusal marker below. On the AMD
            //    nested-KVM box these legs run unmodified: each Ok
            //    returns one guest #VMEXIT (kind in RDX, payloads
            //    R8/R9) and the loop resumes the guest until HLT.
            let vcpu_cptr = VCPU_CAP_SLOT;

            // ── 7a. A-30-1 (row 72): SYS_VCPU_SREGS segment door ─────
            //     The protected-mode-entry program a VMM authors before
            //     first entry. DS base 0x4000 shifts the payload's
            //     `mov ax,[0x2000]` fault GPA to 0x6000 -- the K-leg's
            //     guest-observable proof the authored block reached the
            //     real VMCS (untouched fields ride the real-mode create
            //     image). On TCG the writes land on the VMCB save area
            //     and read back verbatim -- the entry itself still
            //     refuses nrips below.
            {
                match vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CS_AR) {
                    Ok(v) => {
                        print("[vmm_smoke] vcpu_sregs cs.ar=");
                        print_hex(v);
                        print("\n");
                    }
                    Err(e) => {
                        print("[vmm_smoke] vcpu_sregs cs.ar read FAILED ");
                        print(describe_err(e));
                        print("\n");
                    }
                }
                for (id, value) in [
                    (VCPU_SREG_DS_BASE, 0x4000u64),
                    (VCPU_SREG_GDTR_BASE, 0x1200u64),
                    (VCPU_SREG_GDTR_LIMIT, 0x17u64),
                    (VCPU_SREG_IDTR_BASE, 0x1400u64),
                    (VCPU_SREG_IDTR_LIMIT, 0x7ffu64),
                    (VCPU_SREG_SS_BASE, 0x8000u64),
                    (VCPU_SREG_CR3, 0x0u64),
                ] {
                    if let Err(e) = vcpu_sreg_write(vcpu_cptr, id, value) {
                        print("[vmm_smoke] vcpu_sregs write FAILED ");
                        print(describe_err(e));
                        print("\n");
                    }
                }
                // Round-trip every authored field plus create-image
                // defaults left untouched (es/ldtr ARs ride the door's
                // VMCS access-rights domain on every backend).
                for (id, name) in [
                    (VCPU_SREG_DS_BASE, "ds.base"),
                    (VCPU_SREG_GDTR_BASE, "gdtr.base"),
                    (VCPU_SREG_GDTR_LIMIT, "gdtr.limit"),
                    (VCPU_SREG_IDTR_BASE, "idtr.base"),
                    (VCPU_SREG_IDTR_LIMIT, "idtr.limit"),
                    (VCPU_SREG_SS_BASE, "ss.base"),
                    (VCPU_SREG_CR3, "cr3"),
                    (VCPU_SREG_ES_AR, "es.ar"),
                    (VCPU_SREG_LDTR_AR, "ldtr.ar"),
                ] {
                    match vcpu_sreg_read(vcpu_cptr, id) {
                        Ok(v) => {
                            print("[vmm_smoke] vcpu_sregs ");
                            print(name);
                            print("=");
                            print_hex(v);
                            print("\n");
                        }
                        Err(e) => {
                            print("[vmm_smoke] vcpu_sregs ");
                            print(name);
                            print(" read FAILED ");
                            print(describe_err(e));
                            print("\n");
                        }
                    }
                }
                let mut sregs_out = 0u64;
                // Refusals: unallocated sreg-id, a row-71 reg-id below
                // the append point, an unallocated op -- all typed
                // SYS_ERR_VM_INVALID.
                match vcpu_sregs(vcpu_cptr, VCPU_SREGS_OP_READ, VCPU_SREG_END, 0, &mut sregs_out)
                {
                    Err(SYS_ERR_VM_INVALID) => {
                        print("[vmm_smoke] vcpu_sregs unallocated sreg refused\n");
                    }
                    _ => {
                        print("[vmm_smoke] vcpu_sregs unalloc sreg NOT refused\n");
                    }
                }
                match vcpu_sregs(vcpu_cptr, VCPU_SREGS_OP_READ, VCPU_REG_END - 1, 0, &mut sregs_out)
                {
                    Err(SYS_ERR_VM_INVALID) => {
                        print("[vmm_smoke] vcpu_sregs row-71 id refused\n");
                    }
                    _ => {
                        print("[vmm_smoke] vcpu_sregs row-71 id NOT refused\n");
                    }
                }
                match vcpu_sregs(vcpu_cptr, VCPU_SREGS_OP_WRITE + 1, VCPU_SREG_CS_AR, 0, &mut sregs_out)
                {
                    Err(SYS_ERR_VM_INVALID) => {
                        print("[vmm_smoke] vcpu_sregs unallocated op refused\n");
                    }
                    _ => {
                        print("[vmm_smoke] vcpu_sregs unalloc op NOT refused\n");
                    }
                }
            }

            let mut ran_exits = false;
            let mut vcpu_entered = false;
            let mut named_exit = false;
            let mut door_ept_gpa = 0u64;
            for i in 0..MAX_EXITS {
                let mut exit = 0u64;
                let mut p0 = 0u64;
                let mut p1 = 0u64;
                match vcpu_run(vcpu_cptr, &mut exit, &mut p0, &mut p1) {
                    Ok(()) => {
                        ran_exits = true;
                        // An entry-consumed kick returns Ok(KICK)
                        // having dispatched no backend -- mirroring the
                        // kernel's `entered_backend` predicate, only a
                        // non-KICK exit marks the vCPU entered.
                        vcpu_entered |= exit != VCPU_RUN_EXIT_KICK;
                        named_exit |= exit != VCPU_RUN_EXIT_UNKNOWN;
                        // A-30-1: capture the first paging-violation GPA
                        // -- with the door-authored DS base it must read
                        // 0x6000, not the flat map's 0x2000.
                        if door_ept_gpa == 0
                            && (exit == VCPU_RUN_EXIT_EPT_VIOLATION
                                || exit == VCPU_RUN_EXIT_NESTED_PAGING_FAILURE)
                        {
                            door_ept_gpa = p0;
                        }
                        print("[vmm_smoke] vcpu_run[");
                        print_u64(i as u64);
                        print("] exit=");
                        print(describe_exit(exit));
                        print(" p0=");
                        print_hex(p0);
                        print(" p1=");
                        print_hex(p1);
                        print("\n");
                        // Halt/Shutdown end the payload program; any
                        // other exit resumes the guest.
                        if exit == VCPU_RUN_EXIT_HALT || exit == VCPU_RUN_EXIT_SHUTDOWN {
                            break;
                        }
                    }
                    Err(SYS_ERR_VM_UNSUPPORTED) => {
                        // TCG profile refusal -- pinned marker for the
                        // T-class evidence leg (P29-R5/P29-R8).
                        print("[VMM] VCPU_RUN refused: nrips\n");
                        break;
                    }
                    Err(e) => {
                        print("[vmm_smoke] vcpu_run FAILED ");
                        print(describe_err(e));
                        print(" rc=");
                        print_hex(e);
                        print("\n");
                        break;
                    }
                }
            }
            // F-29-06: the matrix marker requires at least one NAMED
            // exit -- a stream of UNKNOWN (e.g. a VMEXIT_INVALID
            // consistency-check refusal on real hardware) is not the
            // recorded matrix and gets its own marker.
            if ran_exits && named_exit {
                print("[vmm_smoke] guest exit matrix observed (K-class)\n");
            } else if ran_exits {
                print("[vmm_smoke] guest exits all-UNKNOWN -- consistency check?\n");
            }

            // A-30-1 (row 72): the door-authored DS base steered the
            // blob's `mov ax,[0x2000]` fault GPA -- 0x6000 is the
            // guest-observable proof the authored block reached the
            // real VMCS (K-class). No exits under TCG → no marker.
            if door_ept_gpa == 0x6000 {
                print("[vmm_smoke] door-authored ds.base shifted paging-violation gpa to 0x6000\n");
            }
            // Post-run reads surface the synced image on VMX (the
            // effective entered state -- the apply clamps), the VMCB
            // twin on SVM.
            for (id, name) in [
                (VCPU_SREG_DS_BASE, "post ds.base"),
                (VCPU_SREG_CS_AR, "post cs.ar"),
                (VCPU_SREG_CR0, "post cr0"),
                (VCPU_SREG_LDTR_AR, "post ldtr.ar"),
            ] {
                match vcpu_sreg_read(vcpu_cptr, id) {
                    Ok(v) => {
                        print("[vmm_smoke] vcpu_sregs ");
                        print(name);
                        print("=");
                        print_hex(v);
                        print("\n");
                    }
                    Err(e) => {
                        print("[vmm_smoke] vcpu_sregs ");
                        print(name);
                        print(" read FAILED ");
                        print(describe_err(e));
                        print("\n");
                    }
                }
            }

            // ── W4 (vcpu-sregs-live-write): mid-run door write ─────
            //     The live-write leg, exercised after real entries: the
            //     vCPU is parked mid-program (post-HALT, RIP advanced
            //     into the blob's zero tail). A door write now -- not at
            //     create time -- lands on the staged image and marks the
            //     field dirty; the next REAL entry's resume arm applies
            //     only the dirty set (a KICK-consume run enters nothing,
            //     so the field rides through both kick runs untouched).
            //     Re-authoring DS base 0x4000 -> 0xc000 here shifts the
            //     zeros-tail `add [bx+si],al` write fault at the
            //     post-kick entry from gpa 0x4000 to gpa 0xc000 --
            //     guest-observable proof the mid-run write reached the
            //     VMCS, not just the staged image.
            if let Err(e) = vcpu_sreg_write(vcpu_cptr, VCPU_SREG_DS_BASE, 0xc000) {
                print("[vmm_smoke] vcpu_sregs mid-run ds.base write FAILED ");
                print(describe_err(e));
                print("\n");
            } else {
                print("[vmm_smoke] vcpu_sregs mid-run ds.base write 0x4000->0xc000\n");
            }

            // ── 7b. A-29-1 (row 71): SYS_VCPU_REGS register door ─────
            //     The vcpu was created but refused at run -- it is parked
            //     and the door serves it.  Under DQ-30-1(b) the create
            //     arm already authored the real-mode defaults, so writes
            //     land in the VMCB/frame image and would stick across a
            //     real entry (K-parked on TCG -- never claimed).
            {
                let mut out = 0u64;
                match vcpu_reg_write(vcpu_cptr, VCPU_REG_RAX, 0xa1a1) {
                    Ok(()) => match vcpu_reg_read(vcpu_cptr, VCPU_REG_RAX) {
                        Ok(v) if v == 0xa1a1 => {
                            print("[vmm_smoke] vcpu_regs rax write+read-back 0xa1a1\n");
                        }
                        Ok(v) => {
                            print("[vmm_smoke] vcpu_regs rax MISMATCH ");
                            print_hex(v);
                            print("\n");
                        }
                        Err(e) => {
                            print("[vmm_smoke] vcpu_regs rax read FAILED ");
                            print(describe_err(e));
                            print("\n");
                        }
                    },
                    Err(e) => {
                        print("[vmm_smoke] vcpu_regs rax write FAILED ");
                        print(describe_err(e));
                        print("\n");
                    }
                }
                match vcpu_set_rip(vcpu_cptr, 0x1000) {
                    Ok(()) => match vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP) {
                        Ok(v) if v == 0x1000 => {
                            print("[vmm_smoke] vcpu_regs rip write+read-back 0x1000\n");
                        }
                        Ok(v) => {
                            print("[vmm_smoke] vcpu_regs rip MISMATCH ");
                            print_hex(v);
                            print("\n");
                        }
                        Err(e) => {
                            print("[vmm_smoke] vcpu_regs rip read FAILED ");
                            print(describe_err(e));
                            print("\n");
                        }
                    },
                    Err(e) => {
                        print("[vmm_smoke] vcpu_regs set_rip FAILED ");
                        print(describe_err(e));
                        print("\n");
                    }
                }
                match vcpu_read_nrip(vcpu_cptr) {
                    Ok(v) => {
                        print("[vmm_smoke] vcpu_regs nrip read ");
                        print_hex(v);
                        print("\n");
                    }
                    Err(e) => {
                        print("[vmm_smoke] vcpu_regs nrip read FAILED ");
                        print(describe_err(e));
                        print("\n");
                    }
                }
                // Refusals: unknown reg-id, NRIP write, unallocated op --
                // all typed SYS_ERR_VM_INVALID.
                match vcpu_regs(vcpu_cptr, VCPU_REGS_OP_READ, VCPU_REG_END, 0, &mut out) {
                    Err(SYS_ERR_VM_INVALID) => {
                        print("[vmm_smoke] vcpu_regs unallocated reg refused\n");
                    }
                    other => {
                        print("[vmm_smoke] vcpu_regs unalloc reg NOT refused\n");
                        let _ = other;
                    }
                }
                match vcpu_regs(vcpu_cptr, VCPU_REGS_OP_WRITE, VCPU_REG_NRIP, 0xdead, &mut out)
                {
                    Err(SYS_ERR_VM_INVALID) => {
                        print("[vmm_smoke] vcpu_regs nrip write refused\n");
                    }
                    _ => { print("[vmm_smoke] vcpu_regs nrip write NOT refused\n"); },
                }
                match vcpu_regs(vcpu_cptr, 4, VCPU_REG_RAX, 0, &mut out) {
                    Err(SYS_ERR_VM_INVALID) => {
                        print("[vmm_smoke] vcpu_regs unallocated op refused\n");
                    }
                    _ => { print("[vmm_smoke] vcpu_regs unalloc op NOT refused\n"); },
                }
            }

            // ── 7c. `SYS_VM_INJECT_INTERRUPT` callable leg (30.6) ──
            //     Acceptance/ordering evidence only: the door lands the
            //     pending vector on `irq_injection` and the SVM half
            //     writes VMCB int_vector/V_IRQ (host memory -- runs fine
            //     under TCG), but its runtime effect is K-parked: a real
            //     vmrun is needed to observe injection.  Discharges the
            //     F-22-9 "not on this leg" wrapper-coverage gap.  The
            //     wrong-typed call is the refused lifecycle op for §9.5.
            //     corr-w17-clean-reboot (F-W17CR-REV-3): the accepted
            //     arm is unconditional again on every profile -- the
            //     starvation wedge that motivated the skip gate is
            //     closed kernel-side (an exception-class commit
            //     demotes a parked ext-int head to the tail instead
            //     of starving behind it), and the gate's only effect
            //     left was dropping this probe's contract coverage
            //     on the densest inject profile.
            match vm_inject_interrupt(vm_cptr, 0x40) {
                Ok(()) => { print("[vmm_smoke] vm_inject_interrupt accepted vector=0x40\n"); },
                Err(e) => {
                    print("[vmm_smoke] vm_inject_interrupt FAILED ");
                    print(describe_err(e));
                    print("\n");
                }
            }
            match vm_inject_interrupt(vcpu_cptr, 0x40) {
                Err(e) => {
                    print("[vmm_smoke] vm_inject_interrupt refused on non-vm ");
                    print(describe_err(e));
                    print("\n");
                }
                Ok(()) => { print("[vmm_smoke] vm_inject_interrupt on non-vm NOT refused\n"); },
            }

            // 8. `SYS_VCPU_PAUSE` on the parked vcpu -- the marker
            //    reports the leg's real entered posture (the 30.6 leg
            //    authored it never-entered; legs that ran exits print
            //    `ever_entered=true`) -- plus a refused lifecycle op on
            //    the wrong cap type, then ordered unmaps and exit --
            //    process exit runs the §9 teardown pass and destroys
            //    this CSpace.
            if let Err(e) = vcpu_pause(vcpu_cptr) {
                print("[vmm_smoke] vcpu_pause FAILED ");
                print(describe_err(e));
                print("\n");
            } else {
                print("[vmm_smoke] vcpu paused (ever_entered=");
                print(if vcpu_entered { "true" } else { "false" });
                print(")\n");
            }
            match vcpu_pause(vm_cptr) {
                Err(e) => {
                    print("[vmm_smoke] vcpu_pause refused on non-vcpu ");
                    print(describe_err(e));
                    print("\n");
                }
                Ok(()) => { print("[vmm_smoke] vcpu_pause on non-vcpu NOT refused\n"); },
            }

            // 8a. `SYS_VCPU_KICK` legs (A-36-1, row 76, Phase 36.1):
            //     (a) kick the parked vcpu → the next `SYS_VCPU_RUN`
            //         entry consumes the flag and reports exit class 16
            //         (KICK) -- on TCG the entry consume precedes the SVM
            //         nrips refusal, so the class is observable here
            //         verbatim;
            //     (b) a repeat kick on a latched flag coalesces to Ok
            //         (P36-R2) and the single flag consumes once;
            //     (c) kick on a `Vm` cap → refused (`Vcpu`+WRITE gate);
            //     (d) kick on an empty slot → refused (dead cap).
            //     The resident-IPI leg is K-parked (`kernel/logs/r36-k`).
            match vcpu_kick(vcpu_cptr) {
                Ok(()) => { print("[vmm_smoke] vcpu_kick accepted\n"); },
                Err(e) => {
                    print("[vmm_smoke] vcpu_kick FAILED ");
                    print(describe_err(e));
                    print("\n");
                }
            }
            let mut exit = 0u64;
            let mut p0 = 0u64;
            let mut p1 = 0u64;
            match vcpu_run(vcpu_cptr, &mut exit, &mut p0, &mut p1) {
                Ok(()) if exit == VCPU_RUN_EXIT_KICK => {
                    print("[vmm_smoke] kicked run reports KICK (class 16)\n");
                }
                Ok(()) => {
                    print("[vmm_smoke] kicked run exit NOT KICK ");
                    print(describe_exit(exit));
                    print("\n");
                }
                Err(e) => {
                    print("[vmm_smoke] kicked run FAILED ");
                    print(describe_err(e));
                    print("\n");
                }
            }
            match (vcpu_kick(vcpu_cptr), vcpu_kick(vcpu_cptr)) {
                (Ok(()), Ok(())) => { print("[vmm_smoke] double vcpu_kick coalesced\n"); },
                _ => { print("[vmm_smoke] double vcpu_kick NOT coalesced\n"); },
            }
            match vcpu_run(vcpu_cptr, &mut exit, &mut p0, &mut p1) {
                Ok(()) if exit == VCPU_RUN_EXIT_KICK => {
                    print("[vmm_smoke] latched kick reports KICK once\n");
                }
                _ => { print("[vmm_smoke] latched kick did NOT report KICK\n"); },
            }
            match vcpu_run(vcpu_cptr, &mut exit, &mut p0, &mut p1) {
                Err(SYS_ERR_VM_UNSUPPORTED) => {
                    print("[vmm_smoke] kick consumed once: nrips refusal back\n");
                }
                Ok(()) => {
                    print("[vmm_smoke] post-kick run exit ");
                    print(describe_exit(exit));
                    print(" p0=");
                    print_hex(p0);
                    print("\n");
                    // W4: this entry's resume arm applied the mid-run
                    // DS base write (0x4000 -> 0xc000) -- the zeros-tail
                    // `add [bx+si],al` fault reads gpa 0xc000, not the
                    // first-entry image's 0x4000.
                    if exit == VCPU_RUN_EXIT_EPT_VIOLATION && p0 == 0xc000 {
                        print("[vmm_smoke] mid-run ds.base write shifted next-entry fault gpa to 0xc000\n");
                    }
                }
                Err(e) => {
                    print("[vmm_smoke] post-kick run FAILED ");
                    print(describe_err(e));
                    print("\n");
                }
            }
            match vcpu_kick(vm_cptr) {
                Err(e) => {
                    print("[vmm_smoke] vcpu_kick refused on non-vcpu ");
                    print(describe_err(e));
                    print("\n");
                }
                Ok(()) => { print("[vmm_smoke] vcpu_kick on non-vcpu NOT refused\n"); },
            }
            match vcpu_kick(DEAD_SLOT) {
                Err(e) => {
                    print("[vmm_smoke] vcpu_kick refused on dead cap ");
                    print(describe_err(e));
                    print("\n");
                }
                Ok(()) => { print("[vmm_smoke] vcpu_kick on dead cap NOT refused\n"); },
            }

            // 8b. `SYS_GMEM_UNMAP` ordering leg (30.6): the two
            //     individually-mapped GPAs unmap in order, and the
            //     re-unmap of an already-unmapped GPA must refuse -- the
            //     interval tracker rejects a GPA with no mapping.
            match gmem_unmap(gmem_cptr, GPA_BLOB) {
                Ok(()) => { print("[vmm_smoke] gmem_unmap GPA 0x0 ok\n"); },
                Err(e) => {
                    print("[vmm_smoke] gmem_unmap GPA 0x0 FAILED ");
                    print(describe_err(e));
                    print("\n");
                }
            }
            match gmem_unmap(gmem_cptr, GPA_SCRATCH) {
                Ok(()) => { print("[vmm_smoke] gmem_unmap GPA 0x1000 ok\n"); },
                Err(e) => {
                    print("[vmm_smoke] gmem_unmap GPA 0x1000 FAILED ");
                    print(describe_err(e));
                    print("\n");
                }
            }
            match gmem_unmap(gmem_cptr, GPA_BLOB) {
                Err(e) => {
                    print("[vmm_smoke] gmem_unmap re-unmap refused ");
                    print(describe_err(e));
                    print("\n");
                }
                Ok(()) => { print("[vmm_smoke] gmem_unmap re-unmap NOT refused\n"); },
            }
            let _ = GPA_UNMAPPED; // documentation constant -- never mapped

            // 8c. Drop the 30.2 window CNode from the root tree before
            //     exit (30.6): its ~1 Ki live frame caps overflow the
            //     destroy pass's 256-candidate preflight ("cspace
            //     object overflow") -- observed on the first sweep run.
            //     Revoking the cap is Phase-A unconditional; the orphan
            //     cnode + its frames drain under the R-19-3 sweeps, and
            //     the Vm family then tears down inside the bound.
            match cnode_revoke(WIN_CN_SLOT) {
                0 => { print("[vmm_smoke] window cnode revoked\n"); },
                rc if rc == SYS_ERR_RECLAIM_RETAINED => {
                    print("[vmm_smoke] window cnode revoked (reclaim retained)\n");
                }
                rc => {
                    print("[vmm_smoke] window cnode revoke FAILED rc=");
                    print_u64(rc);
                    print("\n");
                }
            }

            // 8d. W4 (KI-2) Linux-guest consumer leg -- self-detects
            //     the init-staged payload window (bzImage + initramfs
            //     tar members on the linux-guest-carrier profile; a
            //     zeroed info page everywhere else → silent return).
            //     Runs after 8b/8c so the low-GPA space the blob legs
            //     vacated is free for the guest's real-mode window
            //     artifacts; the leg's own windows revoke themselves
            //     at its end for the destroy-pass bound.
            linux_leg::run(vm_cptr, gmem_cptr, vcpu_cptr);

            // 8e. Phase 32.4 pt leg -- fires only when the initramfs
            //     profile armed the vmm spec's e1000 request (init
            //     feature `pt`): drives the pt model's verbs against
            //     the live claim caps, then the GCP-6 revoke/re-claim
            //     handshake with init's choreo. Absent DDENV entry →
            //     silent return, other profiles byte-identical.
            pt_leg::run(vm_cptr, gmem_cptr);
        }
        Err(e) => {
            print("[vmm_smoke] vm_create FAILED ");
            print(describe_err(e));
            print(" (no VM_HOSTING authority at cptr 32 -- DDENV claim path absent)\n");
        }
    }

    print("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT\n");
    process_exit();
}
