//! Phase 14.5 / B1 — minimal Ring-3 VMM consumer skeleton.
//!
//! This component exercises the full R0.5 Vm-family lifecycle from user
//! mode: authority acquisition, Vm creation, GuestMemory derivation and
//! mapping, Vcpu creation, run/pause, and clean process exit (which
//! triggers the §9 teardown pass).
//!
//! Real VMX/SVM execution is host-gated.  The skeleton logs the backend
//! kind and any typed error so the evidence honestly distinguishes:
//!
//! - `VM_BACKEND_VMX` / `VM_BACKEND_SVM` from `vm_create`  
//!   → real hardware (or QEMU/TCG emulated hardware) evidence.
//! - `SYS_ERR_VM_UNSUPPORTED` / `SYS_ERR_VM_DENIED` / `SYS_ERR_VM_INVALID`  
//!   → host-gated / missing authority / malformed argument.
//! - Success up to but not including a real `vmlaunch`/`vmrun`  
//!   → ModelOnly is a host-test backend and is not reachable from ring 3.

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::syscalls::{
    gmem_map, gmem_unmap, print, process_exit, retype, thread_id, vcpu_create, vcpu_pause,
    vcpu_run, vm_create, vm_derive_gmem, vm_inject_interrupt, vm_set_io_intercept,
    vm_set_msr_intercept,
};
use libveridian::{
    CAP_TYPE_FRAME, GMAP_PERM_EXEC, GMAP_PERM_READ, GMAP_PERM_WRITE, SYS_ERR_VM_DENIED,
    SYS_ERR_VM_INVALID, SYS_ERR_VM_UNSUPPORTED, VM_BACKEND_SVM, VM_BACKEND_VMX,
    VCPU_RUN_EXIT_CPUID, VCPU_RUN_EXIT_HALT,
};

/// Minimal root CSpace layout (ADR-0005 + DDENV authority delivery).
///
/// `VMM_AUTHORITY_SLOT` (cptr 32) is where the DDENV/init path installs
/// this component's `VM_HOSTING` `Authority` cap (R0.8 §6, R0_E1 row
/// 50): init claims the inventory's virtualization record via
/// `SYS_DEVICE_CLAIM` on behalf of the spawned driver domain, and the
/// delivered cap lands at the agreed slot. If the claim/DDENV path is
/// not present at runtime, the slot is empty and `SYS_VM_CREATE` fails
/// honestly with `SYS_ERR_VM_DENIED` — there is no fallback grant.
// F-22-4 (22.4d): SELF_CNODE removed — CPtrs in this smoke client are
// bare root-CNode slot indices (radix-0 self root).
const UNTYPED_SLOT: u64 = 1;
const BACKING_FRAME_SLOT: u64 = 2;
const VMM_AUTHORITY_SLOT: u64 = 32;
const VM_CAP_SLOT: u64 = 4;
const GMEM_CAP_SLOT: u64 = 5;
const VCPU_CAP_SLOT: u64 = 6;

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
        VCPU_RUN_EXIT_CPUID => "CPUID",
        _ => "OTHER",
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    print("[vmm_smoke] alive tid=");
    print_u64(thread_id());
    print("\n");

    // 1. Carve a 4 KiB backing frame from the bootstrap untyped.
    let rc = retype(
        UNTYPED_SLOT,
        BACKING_FRAME_SLOT,
        CAP_TYPE_FRAME,
        12, // 4 KiB
        1,
    );
    if rc != 0 {
        print("[vmm_smoke] retype frame FAILED rc=");
        print_u64(rc);
        print("\n");
        process_exit();
    }
    print("[vmm_smoke] backing frame retyped\n");

    // 2. Create a Vm under the DDENV-delivered `VM_HOSTING` authority
    //    cap at `VMM_AUTHORITY_SLOT` (cptr 32 — installed by init's
    //    `SYS_DEVICE_CLAIM` on this domain's behalf; R0.8 §6 / row 50).
    //    `vm_create` returns the selected backend on success (VMX=1, SVM=2).
    match vm_create(VMM_AUTHORITY_SLOT, VM_CAP_SLOT, 0 /* auto */) {
        Ok(backend) => {
            print("[vmm_smoke] vm_create OK backend=");
            match backend {
                VM_BACKEND_VMX => print("VMX"),
                VM_BACKEND_SVM => print("SVM"),
                _ => {
                    print_u64(backend);
                }
            }
            print("\n");

            // 3. Derive the one-per-Vm GuestMemory cap.
            // F-22-4 (22.4d): SELF_CNODE == 0, so `SELF_CNODE << 6` was a
            // vestigial no-op — the CPtr is just the root slot index.
            let cptr = VM_CAP_SLOT; // root cnode slot VM_CAP_SLOT
            if let Err(e) = vm_derive_gmem(cptr, GMEM_CAP_SLOT) {
                print("[vmm_smoke] vm_derive_gmem FAILED ");
                print(describe_err(e));
                print("\n");
                process_exit();
            }
            print("[vmm_smoke] gmem derived\n");

            // 4. Map the backing frame at GPA 0x0 with R/W/X.
            let gmem_cptr = GMEM_CAP_SLOT;
            let frame_cptr = BACKING_FRAME_SLOT;
            let perms = GMAP_PERM_READ | GMAP_PERM_WRITE | GMAP_PERM_EXEC;
            if let Err(e) = gmem_map(gmem_cptr, frame_cptr, 0, perms) {
                print("[vmm_smoke] gmem_map FAILED ");
                print(describe_err(e));
                print("\n");
                process_exit();
            }
            print("[vmm_smoke] gmem mapped at GPA 0x0\n");

            // 5. Create a Vcpu.
            if let Err(e) = vcpu_create(cptr, VCPU_CAP_SLOT) {
                print("[vmm_smoke] vcpu_create FAILED ");
                print(describe_err(e));
                print("\n");
                process_exit();
            }
            print("[vmm_smoke] vcpu created\n");

            // 6. Program intercepts (best-effort; real application logic lives
            //    in a full VMM, not this skeleton).
            let _ = vm_set_msr_intercept(cptr, 0xc000_0080, 0);
            let _ = vm_set_io_intercept(cptr, 0x80, 0);
            let _ = vm_inject_interrupt(cptr, 0x20);

            // 7. Run the vCPU.  Real VMX/SVM vmlaunch/vmrun is host-gated in
            //    this phase: the kernel returns VM_UNSUPPORTED rather than
            //    executing it.  The skeleton still observes the §9.4 entry
            //    contract and any ModelOnly path is not reachable here.
            let vcpu_cptr = VCPU_CAP_SLOT;
            let mut exit = 0u64;
            let mut payload0 = 0u64;
            let mut payload1 = 0u64;
            match vcpu_run(vcpu_cptr, &mut exit, &mut payload0, &mut payload1) {
                Ok(()) => {
                    print("[vmm_smoke] vcpu_run exit=");
                    print(describe_exit(exit));
                    print(" p0=");
                    print_hex(payload0);
                    print(" p1=");
                    print_hex(payload1);
                    print("\n");
                }
                Err(e) => {
                    print("[vmm_smoke] vcpu_run FAILED ");
                    print(describe_err(e));
                    print(" (real VMX/SVM is host-gated in B1)\n");
                }
            }

            // 8. Pause the vCPU, then cleanly exit.  `SYS_PROCESS_EXIT` will
            //    invoke the kernel teardown path and destroy this CSpace.
            if let Err(e) = vcpu_pause(vcpu_cptr) {
                print("[vmm_smoke] vcpu_pause FAILED ");
                print(describe_err(e));
                print("\n");
            } else {
                print("[vmm_smoke] vcpu paused\n");
            }

            // Demonstrate unmap before exit (optional lifecycle step).
            let _ = gmem_unmap(gmem_cptr, 0);
        }
        Err(e) => {
            print("[vmm_smoke] vm_create FAILED ");
            print(describe_err(e));
            print(" (no VM_HOSTING authority at cptr 32 — DDENV claim path absent)\n");
        }
    }

    print("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT\n");
    process_exit();
}
