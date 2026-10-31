//! Lane 04 round-2 — host tests for the R0.5 §2.1 intercept-bitmap
//! programming layer (`kernel/src/arch/x86_64/intercept_bitmaps.rs`,
//! mounted verbatim) and its wiring through `kernel/src/vm.rs`'s
//! `VmObject::set_msr_intercept`/`set_io_intercept`.
//!
//! What this proves without hardware:
//!
//! * The bitmap INDEXING is the production math — VMX MSR-bitmap
//!   natural-width halves, I/O bitmap A/B split at `0x8000`, SVM MSRPM
//!   three-range two-bit pairs, IOPM `port>>3`/`port&7` — boundary
//!   ports `0`/`0x7FFF`/`0x8000`/`0xFFFF` and boundary MSRs
//!   `0x1FFF`/`0xC000_1FFF`/`0xC001_1FFF` pinned exactly.
//! * `set`/`clear`/idempotence and update-shrink semantics via the
//!   [`VmBackendState::HostBitmaps`] seam: the SAME code path a
//!   hardware-bound `Vm` runs (validate → program → record), over
//!   real-shaped 4/8 KiB bitmap buffers.
//! * Coverage faults return typed errors (`InvalidMsr`/`InvalidPort`)
//!   and leave the tracker untouched (fail-closed ordering).
//! * Precedence: the recorded tracker is the policy source of truth;
//!   the programmed bitmap is an exact function of it — rebuild, not
//!   incremental patching.
//!
//! The piece host tests cannot execute — `vmwrite`/`vmptrld` of the
//! bitmap-pointer VMCS fields and a real `vmrun` consulting IOPM/MSRPM —
//! stays host-gated; the SVM half's VMCB memory writes
//! (`set_iopm_base`/`set_msrpm_base`/misc1 consult bits) ARE wired at
//! `provision_vcpu_state` and pinned by source assertions below.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::intercept_bitmaps::{self as ib, InterceptBitmapError};
    use crate::vm::{
        self, GmemBackendState, HostBitmapLayout, VmBackendState, VmmBackend, VmmError,
    };

    use crate::test_sync::SHARED_STATE as TEST_LOCK;

    // ── CapabilitySpace fixture (mirrors r05_vm_a2) ────────────────────

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        vm::reset_vm_authorities();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let destination = space.test_create_cnode(5).expect("destination CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self capability");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::WRITE, destination),
            )
            .expect("destination CNode capability");
        (space, root, destination)
    }

    const fn dest_cptr(slot: u64) -> u64 {
        2 | (slot << 6)
    }

    fn install_authority(space: &mut CapabilitySpace, root: u64, auth_slot: usize) -> u64 {
        let authority_ref = vm::register_vm_authority().expect("authority registration");
        space
            .bind_vm_authority_to_cnode_slot(root, 2, auth_slot, authority_ref)
            .expect("authority mint");
        authority_ref
    }

    /// Create a `Vm` whose backend state is the bitmap-carrying host seam:
    /// real map buffers, real production indexing math.
    fn bitmap_vm_create(
        space: &mut CapabilitySpace,
        root: u64,
        auth_cptr: u64,
        dest_slot: usize,
        kind: VmmBackend,
        layout: HostBitmapLayout,
    ) -> Result<u64, VmmError> {
        space.vm_create(
            root,
            auth_cptr,
            2,
            dest_slot,
            kind,
            VmBackendState::HostBitmaps {
                layout,
                msr_map: [0; 8192],
                io_map: [0; 8192],
            },
            GmemBackendState::ModelOnly,
        )
    }

    fn bitmap_vm(space: &mut CapabilitySpace, root: u64, kind: VmmBackend) -> (u64, u64) {
        install_authority(space, root, 4);
        let layout = match kind {
            VmmBackend::Vmx => HostBitmapLayout::Vmx,
            VmmBackend::Svm => HostBitmapLayout::Svm,
        };
        bitmap_vm_create(space, root, dest_cptr(4), 5, kind, layout).expect("bitmap vm create");
        let vm_cap = space.test_slot_cap(2, 5).unwrap();
        (vm_cap.object_ref, dest_cptr(5))
    }

    fn host_maps<'a>(
        space: &'a CapabilitySpace,
        vm_id: u64,
    ) -> (&'a [u8; 8192], &'a [u8; 8192]) {
        let vm = space.vm_object(vm_id).expect("vm object");
        match &vm.backend_state {
            VmBackendState::HostBitmaps {
                msr_map, io_map, ..
            } => (msr_map, io_map),
            _ => panic!("expected HostBitmaps backend"),
        }
    }

    // ABI flag helpers — production consts via the mounted syscall ABI.
    const MSR_R: u8 = crate::syscall::MSR_INTERCEPT_READ as u8;
    const MSR_W: u8 = crate::syscall::MSR_INTERCEPT_WRITE as u8;
    const IO_IN: u8 = crate::syscall::IO_INTERCEPT_IN as u8;
    const IO_OUT: u8 = crate::syscall::IO_INTERCEPT_OUT as u8;
    const SIZE_1: u8 = (crate::syscall::IO_INTERCEPT_SIZE_1 as u8)
        << (crate::syscall::IO_INTERCEPT_SIZE_SHIFT as u8);
    const SIZE_2: u8 = (crate::syscall::IO_INTERCEPT_SIZE_2 as u8)
        << (crate::syscall::IO_INTERCEPT_SIZE_SHIFT as u8);
    const SIZE_4: u8 = (crate::syscall::IO_INTERCEPT_SIZE_4 as u8)
        << (crate::syscall::IO_INTERCEPT_SIZE_SHIFT as u8);

    // ── Pure math: VMX MSR bitmap (natural-width halves) ───────────────

    #[test]
    fn vmx_msr_bit_natural_width_low_window() {
        // Bit n of a sub-map names MSR n directly (natural width).
        assert_eq!(ib::vmx_msr_bit(0x0000, false), Some((0x000, 0x01)));
        assert_eq!(ib::vmx_msr_bit(0x0001, false), Some((0x000, 0x02)));
        assert_eq!(ib::vmx_msr_bit(0x0008, false), Some((0x001, 0x01)));
        // Last covered low MSR — last byte, top bit.
        assert_eq!(ib::vmx_msr_bit(0x1fff, false), Some((0x3ff, 0x80)));
        // Write half is offset +0x800.
        assert_eq!(ib::vmx_msr_bit(0x0000, true), Some((0x800, 0x01)));
        assert_eq!(ib::vmx_msr_bit(0x1fff, true), Some((0xbff, 0x80)));
    }

    #[test]
    fn vmx_msr_bit_high_window() {
        // High window 0xC000_0000..=0xC000_1FFF at +0x400 each half.
        assert_eq!(ib::vmx_msr_bit(0xc000_0000, false), Some((0x400, 0x01)));
        assert_eq!(ib::vmx_msr_bit(0xc000_1fff, false), Some((0x7ff, 0x80)));
        assert_eq!(ib::vmx_msr_bit(0xc000_0000, true), Some((0xc00, 0x01)));
        assert_eq!(ib::vmx_msr_bit(0xc000_1fff, true), Some((0xfff, 0x80)));
        // Natural width within the window: low 13 bits index the sub-map.
        assert_eq!(ib::vmx_msr_bit(0xc000_0010, false), Some((0x402, 0x01)));
    }

    #[test]
    fn vmx_msr_bit_out_of_coverage() {
        // Between the windows and above the high window: not
        // bitmap-addressable (hardware raises #GP, never a VM-exit).
        assert_eq!(ib::vmx_msr_bit(0x2000, false), None);
        assert_eq!(ib::vmx_msr_bit(0x2000, true), None);
        assert_eq!(ib::vmx_msr_bit(0xbfff_ffff, false), None);
        assert_eq!(ib::vmx_msr_bit(0xc000_2000, false), None);
        assert_eq!(ib::vmx_msr_bit(0xffff_ffff, true), None);
        // The SVM-only window has no VMX representation.
        assert_eq!(ib::vmx_msr_bit(0xc001_0000, false), None);
    }

    // ── Pure math: SVM MSRPM (two bits per MSR, three windows) ─────────

    #[test]
    fn svm_msrpm_bit_pairs_low_window() {
        // MSR 0 → byte 0, pair bits 0/1 (read=low, write=high).
        assert_eq!(ib::svm_msrpm_bit(0x0000, false), Some((0x000, 0x01)));
        assert_eq!(ib::svm_msrpm_bit(0x0000, true), Some((0x000, 0x02)));
        // MSR 3 → pair bits 6/7 of byte 0.
        assert_eq!(ib::svm_msrpm_bit(0x0003, false), Some((0x000, 0x40)));
        assert_eq!(ib::svm_msrpm_bit(0x0003, true), Some((0x000, 0x80)));
        // MSR 4 → byte 1 pair bits 0/1.
        assert_eq!(ib::svm_msrpm_bit(0x0004, false), Some((0x001, 0x01)));
        assert_eq!(ib::svm_msrpm_bit(0x0004, true), Some((0x001, 0x02)));
        // Last low-window MSR → last byte of the 2 KiB sub-map.
        assert_eq!(ib::svm_msrpm_bit(0x1fff, false), Some((0x7ff, 0x40)));
        assert_eq!(ib::svm_msrpm_bit(0x1fff, true), Some((0x7ff, 0x80)));
    }

    #[test]
    fn svm_msrpm_bit_high_and_ext_windows() {
        assert_eq!(ib::svm_msrpm_bit(0xc000_0000, false), Some((0x800, 0x01)));
        assert_eq!(ib::svm_msrpm_bit(0xc000_1fff, true), Some((0xfff, 0x80)));
        // SVM-only window — VMX cannot express this range at all.
        assert_eq!(ib::svm_msrpm_bit(0xc001_0000, false), Some((0x1000, 0x01)));
        assert_eq!(ib::svm_msrpm_bit(0xc001_1fff, true), Some((0x17ff, 0x80)));
    }

    #[test]
    fn svm_msrpm_bit_out_of_coverage() {
        assert_eq!(ib::svm_msrpm_bit(0x2000, false), None);
        assert_eq!(ib::svm_msrpm_bit(0xc000_2000, false), None);
        assert_eq!(ib::svm_msrpm_bit(0xc002_0000, false), None);
        assert_eq!(ib::svm_msrpm_bit(0xffff_ffff, true), None);
    }

    // ── Pure math: I/O ports (VMX A/B split, SVM IOPM linear) ──────────

    #[test]
    fn vmx_io_bit_ab_split_boundaries() {
        // Bitmap A: ports 0x0000..=0x7FFF.
        assert_eq!(ib::vmx_io_bit(0x0000), (false, 0x000, 0x01));
        assert_eq!(ib::vmx_io_bit(0x7fff), (false, 0xfff, 0x80));
        // Bitmap B: ports 0x8000..=0xFFFF, indexed from 0.
        assert_eq!(ib::vmx_io_bit(0x8000), (true, 0x000, 0x01));
        assert_eq!(ib::vmx_io_bit(0xffff), (true, 0xfff, 0x80));
        // Real ports the lane04 path cares about.
        assert_eq!(ib::vmx_io_bit(0x3f8), (false, 0x7f, 0x01)); // COM1
        assert_eq!(ib::vmx_io_bit(0x80), (false, 0x10, 0x01)); // POST delay
    }

    #[test]
    fn svm_iopm_bit_linear() {
        assert_eq!(ib::svm_iopm_bit(0x0000), (0x000, 0x01));
        assert_eq!(ib::svm_iopm_bit(0x2f8), (0x5f, 0x01)); // COM2
        assert_eq!(ib::svm_iopm_bit(0x7fff), (0xfff, 0x80));
        assert_eq!(ib::svm_iopm_bit(0x8000), (0x1000, 0x01)); // no A/B split
        assert_eq!(ib::svm_iopm_bit(0xffff), (0x1fff, 0x80));
    }

    // ── Program fns: set/clear/idempotence/typed errors ────────────────

    #[test]
    fn vmx_msr_program_set_clear_idempotent() {
        let mut page = [0u8; ib::VMX_MSR_BITMAP_LEN];
        ib::vmx_msr_program(&mut page, 0x1a0, true, true).expect("program rw");
        let (rb, rm) = ib::vmx_msr_bit(0x1a0, false).unwrap();
        let (wb, wm) = ib::vmx_msr_bit(0x1a0, true).unwrap();
        assert!(ib::bit_is_set(&page, rb, rm));
        assert!(ib::bit_is_set(&page, wb, wm));

        // Update to read-only: write bit clears — the bitmap is an
        // exact function of the record.
        ib::vmx_msr_program(&mut page, 0x1a0, true, false).expect("reprogram r");
        assert!(ib::bit_is_set(&page, rb, rm));
        assert!(!ib::bit_is_set(&page, wb, wm));

        // Idempotent: re-programming the same record changes nothing.
        let before = page;
        ib::vmx_msr_program(&mut page, 0x1a0, true, false).expect("reprogram again");
        assert_eq!(page, before);

        // Neighbouring MSR untouched.
        let (nb, nm) = ib::vmx_msr_bit(0x1a1, false).unwrap();
        assert!(!ib::bit_is_set(&page, nb, nm));
    }

    #[test]
    fn svm_msrpm_program_set_clear_idempotent() {
        let mut page = [0u8; ib::SVM_MSRPM_LEN];
        ib::svm_msrpm_program(&mut page, 0x1a0, true, true).expect("program rw");
        let (rb, rm) = ib::svm_msrpm_bit(0x1a0, false).unwrap();
        let (wb, wm) = ib::svm_msrpm_bit(0x1a0, true).unwrap();
        assert!(ib::bit_is_set(&page, rb, rm));
        assert!(ib::bit_is_set(&page, wb, wm));

        // Write-only update clears the read bit of the same pair.
        ib::svm_msrpm_program(&mut page, 0x1a0, false, true).expect("reprogram w");
        assert!(!ib::bit_is_set(&page, rb, rm));
        assert!(ib::bit_is_set(&page, wb, wm));

        let before = page;
        ib::svm_msrpm_program(&mut page, 0x1a0, false, true).expect("idempotent");
        assert_eq!(page, before);
    }

    #[test]
    fn msr_program_out_of_coverage_and_short_window() {
        let mut page = [0u8; ib::VMX_MSR_BITMAP_LEN];
        assert_eq!(
            ib::vmx_msr_program(&mut page, 0x2000, true, false),
            Err(InterceptBitmapError::MsrOutOfCoverage)
        );
        assert!(page.iter().all(|b| *b == 0));

        let mut short = [0u8; 16];
        assert_eq!(
            ib::vmx_msr_program(&mut short, 0x1a0, true, false),
            Err(InterceptBitmapError::BitmapTooShort)
        );
    }

    #[test]
    fn vmx_io_rebuild_covers_spans_and_boundaries() {
        let mut a = [0u8; ib::VMX_IO_BITMAP_LEN];
        let mut b = [0u8; ib::VMX_IO_BITMAP_LEN];

        // A size-4 record covers four consecutive port bits.
        ib::vmx_io_rebuild(&mut a, &mut b, &[(0x80, 4)]).expect("rebuild");
        for p in 0x80u16..0x84 {
            let (is_b, byte, mask) = ib::vmx_io_bit(p);
            assert!(!is_b);
            assert!(ib::bit_is_set(&a, byte, mask), "port {p:#x} covered");
        }
        let (_, byte, mask) = ib::vmx_io_bit(0x84);
        assert!(!ib::bit_is_set(&a, byte, mask));

        // Boundary records land in the right page: 0x7FFF in A, 0x8000
        // in B; a size-4 span at 0x7FFF crosses A→B.
        ib::vmx_io_rebuild(&mut a, &mut b, &[(0x7fff, 4)]).expect("rebuild cross");
        let (in_b_a, ba, ma) = ib::vmx_io_bit(0x7fff);
        let (in_b_b, bb, mb) = ib::vmx_io_bit(0x8000);
        assert!(!in_b_a && in_b_b);
        assert!(ib::bit_is_set(&a, ba, ma));
        assert!(ib::bit_is_set(&b, bb, mb));
        // Shrunk record cleared 0x80..0x83 from the previous rebuild.
        let (_, byte, mask) = ib::vmx_io_bit(0x80);
        assert!(!ib::bit_is_set(&a, byte, mask));

        // Last port lands at B's top bit; overflow beyond the 16-bit
        // space is a typed error.
        ib::vmx_io_rebuild(&mut a, &mut b, &[(0xffff, 1)]).expect("rebuild last port");
        let (is_b, byte, mask) = ib::vmx_io_bit(0xffff);
        assert!(is_b && ib::bit_is_set(&b, byte, mask));
        assert_eq!(
            ib::vmx_io_rebuild(&mut a, &mut b, &[(0xffff, 4)]),
            Err(InterceptBitmapError::PortSpanOverflow)
        );
        // Empty record set → all clear.
        ib::vmx_io_rebuild(&mut a, &mut b, &[]).expect("rebuild empty");
        assert!(a.iter().chain(b.iter()).all(|x| *x == 0));
    }

    #[test]
    fn svm_iopm_rebuild_covers_spans_and_boundaries() {
        let mut iopm = [0u8; ib::SVM_IOPM_LEN];
        ib::svm_iopm_rebuild(&mut iopm, &[(0x3f8, 1), (0x2f8, 1)]).expect("rebuild");
        let (b1, m1) = ib::svm_iopm_bit(0x3f8);
        let (b2, m2) = ib::svm_iopm_bit(0x2f8);
        assert!(ib::bit_is_set(&iopm, b1, m1) && ib::bit_is_set(&iopm, b2, m2));

        // Overlapping records union exactly.
        ib::svm_iopm_rebuild(&mut iopm, &[(0x80, 4), (0x81, 1)]).expect("union");
        for p in 0x80u16..0x84 {
            let (byte, mask) = ib::svm_iopm_bit(p);
            assert!(ib::bit_is_set(&iopm, byte, mask));
        }
        // Update-shrink: rebuilding from [(0x80,1)] clears 0x81..0x83.
        ib::svm_iopm_rebuild(&mut iopm, &[(0x80, 1)]).expect("shrink");
        let (byte, mask) = ib::svm_iopm_bit(0x81);
        assert!(!ib::bit_is_set(&iopm, byte, mask));
        assert_eq!(
            ib::svm_iopm_rebuild(&mut iopm, &[(0xffff, 2)]),
            Err(InterceptBitmapError::PortSpanOverflow)
        );
    }

    // ── End-to-end through VmObject::set_*_intercept (HostBitmaps) ────

    #[test]
    fn e2e_vmx_msr_intercept_programs_bitmap_and_records() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();
        let (vm_id, vm_cptr) = bitmap_vm(&mut space, root, VmmBackend::Vmx);

        // Read+write on IA32_EFER (0xC000_0080) → high window.
        space
            .vm_set_msr_intercept(root, vm_cptr, 0xc000_0080, MSR_R | MSR_W)
            .expect("set msr intercept");
        {
            let (msr_map, _) = host_maps(&space, vm_id);
            let (rb, rm) = ib::vmx_msr_bit(0xc000_0080, false).unwrap();
            let (wb, wm) = ib::vmx_msr_bit(0xc000_0080, true).unwrap();
            assert!(ib::bit_is_set(msr_map, rb, rm));
            assert!(ib::bit_is_set(msr_map, wb, wm));
        }
        let vm = space.vm_object(vm_id).unwrap();
        assert_eq!(vm.msr_intercepts, [(0xc000_0080, MSR_R | MSR_W)]);

        // Update to write-only → read half bit clears (exact function).
        space
            .vm_set_msr_intercept(root, vm_cptr, 0xc000_0080, MSR_W)
            .expect("update msr intercept");
        {
            let (msr_map, _) = host_maps(&space, vm_id);
            let (rb, rm) = ib::vmx_msr_bit(0xc000_0080, false).unwrap();
            let (wb, wm) = ib::vmx_msr_bit(0xc000_0080, true).unwrap();
            assert!(!ib::bit_is_set(msr_map, rb, rm));
            assert!(ib::bit_is_set(msr_map, wb, wm));
        }
    }

    #[test]
    fn e2e_svm_msr_intercept_programs_msrpm() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();
        let (vm_id, vm_cptr) = bitmap_vm(&mut space, root, VmmBackend::Svm);

        space
            .vm_set_msr_intercept(root, vm_cptr, 0x1a0, MSR_R)
            .expect("set msr intercept");
        let (msr_map, _) = host_maps(&space, vm_id);
        let (rb, rm) = ib::svm_msrpm_bit(0x1a0, false).unwrap();
        let (wb, wm) = ib::svm_msrpm_bit(0x1a0, true).unwrap();
        assert!(ib::bit_is_set(msr_map, rb, rm));
        assert!(!ib::bit_is_set(msr_map, wb, wm));
        let vm = space.vm_object(vm_id).unwrap();
        assert_eq!(vm.msr_intercepts, [(0x1a0, MSR_R)]);
    }

    #[test]
    fn e2e_msr_coverage_is_backend_dependent() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();
        let (vmx_id, vmx_cptr) = bitmap_vm(&mut space, root, VmmBackend::Vmx);

        // 0xC001_xxxx is SVM-only coverage: VMX refuses with the typed
        // error and — fail-closed — leaves no record behind.
        assert!(matches!(
            space.vm_set_msr_intercept(root, vmx_cptr, 0xc001_0000, MSR_R),
            Err(VmmError::InvalidMsr)
        ));
        assert_eq!(
            space.vm_object(vmx_id).unwrap().msr_intercepts.len(),
            0,
            "refused MSR must not leave a record"
        );
        let (msr_map, _) = host_maps(&space, vmx_id);
        assert!(msr_map.iter().all(|b| *b == 0));

        // Same MSR on the SVM layout programs fine (byte 0x1000, bit 0).
        let (mut space, root, _dest) = fresh_space();
        let (_svm_id, svm_cptr) = bitmap_vm(&mut space, root, VmmBackend::Svm);
        space
            .vm_set_msr_intercept(root, svm_cptr, 0xc001_0000, MSR_R)
            .expect("svm covers ext msrs");
    }

    #[test]
    fn e2e_vmx_io_intercept_ab_pages() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();
        let (vm_id, vm_cptr) = bitmap_vm(&mut space, root, VmmBackend::Vmx);

        // COM1 range (bitmap A) and a high port (bitmap B).
        space
            .vm_set_io_intercept(root, vm_cptr, 0x3f8, IO_IN | IO_OUT | SIZE_1)
            .expect("com1 intercept");
        space
            .vm_set_io_intercept(root, vm_cptr, 0x8000, IO_IN | SIZE_2)
            .expect("high port intercept");
        {
            let (_, io_map) = host_maps(&space, vm_id);
            let (a, b) = io_map.split_at(4096);
            assert!(ib::bit_is_set(a, 0x7f, 0x01));
            assert!(ib::bit_is_set(b, 0x00, 0x01));
            assert!(ib::bit_is_set(b, 0x00, 0x02)); // size-2 span
        }

        // Update COM1 to size 2 → covers 0x3f8+0x3f9; the 0x8000 record
        // persists through the rebuild.
        space
            .vm_set_io_intercept(root, vm_cptr, 0x3f8, IO_OUT | SIZE_2)
            .expect("update com1 intercept");
        {
            let (_, io_map) = host_maps(&space, vm_id);
            let (a, b) = io_map.split_at(4096);
            assert!(ib::bit_is_set(a, 0x7f, 0x01) && ib::bit_is_set(a, 0x7f, 0x02));
            assert!(ib::bit_is_set(b, 0x00, 0x01));
        }
        let vm = space.vm_object(vm_id).unwrap();
        assert_eq!(
            vm.io_intercepts.as_slice(),
            [(0x3f8, IO_OUT | SIZE_2), (0x8000, IO_IN | SIZE_2)]
        );
    }

    #[test]
    fn e2e_svm_io_intercept_iopm_window() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();
        let (vm_id, vm_cptr) = bitmap_vm(&mut space, root, VmmBackend::Svm);

        space
            .vm_set_io_intercept(root, vm_cptr, 0x2f8, IO_IN | SIZE_4)
            .expect("com2 intercept");
        let (_, io_map) = host_maps(&space, vm_id);
        for p in 0x2f8u16..0x2fc {
            let (byte, mask) = ib::svm_iopm_bit(p);
            assert!(ib::bit_is_set(io_map, byte, mask), "port {p:#x} covered");
        }
        let vm = space.vm_object(vm_id).unwrap();
        assert_eq!(vm.io_intercepts.as_slice(), [(0x2f8, IO_IN | SIZE_4)]);
    }

    #[test]
    fn e2e_tracker_is_source_of_truth_precedence() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();
        let (vm_id, vm_cptr) = bitmap_vm(&mut space, root, VmmBackend::Vmx);

        // Two overlapping records union in the programmed map.
        space
            .vm_set_io_intercept(root, vm_cptr, 0x80, IO_IN | SIZE_4)
            .expect("record a");
        space
            .vm_set_io_intercept(root, vm_cptr, 0x82, IO_OUT | SIZE_1)
            .expect("record b");
        {
            let (_, io_map) = host_maps(&space, vm_id);
            for p in 0x80u16..0x84 {
                let (_, byte, mask) = ib::vmx_io_bit(p);
                assert!(ib::bit_is_set(&io_map[..4096], byte, mask));
            }
        }

        // Removing coverage via an update shrinks the bitmap to exactly
        // the surviving records — the tracker, not the prior bitmap,
        // is authoritative.
        space
            .vm_set_io_intercept(root, vm_cptr, 0x80, IO_IN | SIZE_1)
            .expect("shrink record a");
        {
            let (_, io_map) = host_maps(&space, vm_id);
            let a = &io_map[..4096];
            assert!(ib::bit_is_set(a, 0x10, 0x01)); // 0x80
            assert!(!ib::bit_is_set(a, 0x10, 0x02)); // 0x81 now clear
            assert!(ib::bit_is_set(a, 0x10, 0x04)); // 0x82 stays
            assert!(!ib::bit_is_set(a, 0x10, 0x08)); // 0x83 clear
        }
        let vm = space.vm_object(vm_id).unwrap();
        assert_eq!(
            vm.io_intercepts.as_slice(),
            [(0x80, IO_IN | SIZE_1), (0x82, IO_OUT | SIZE_1)]
        );
    }

    #[test]
    fn e2e_validation_still_fail_closed() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();
        let (vm_id, vm_cptr) = bitmap_vm(&mut space, root, VmmBackend::Vmx);

        // No direction bits / reserved bits — same validation as before.
        assert!(matches!(
            space.vm_set_msr_intercept(root, vm_cptr, 0x1a0, 0),
            Err(VmmError::InvalidMsr)
        ));
        assert!(matches!(
            space.vm_set_msr_intercept(root, vm_cptr, 0x1a0, 0xf0),
            Err(VmmError::InvalidMsr)
        ));
        assert!(matches!(
            space.vm_set_io_intercept(root, vm_cptr, 0x80, SIZE_1), // no IN/OUT
            Err(VmmError::InvalidPort)
        ));
        assert!(matches!(
            space.vm_set_io_intercept(root, vm_cptr, 0xfffe, IO_IN | SIZE_4),
            Err(VmmError::InvalidPort)
        ));
        let vm = space.vm_object(vm_id).unwrap();
        assert!(vm.msr_intercepts.is_empty() && vm.io_intercepts.is_empty());
    }

    // ── Source pins: the wiring host tests cannot execute ──────────────
    //
    // The bitmap-*page* program path is fully exercised above; the
    // remaining feature-gated glue compiles only under `hypervisor-*`
    // (real PMM pages, VMCB/VMCS plumbing). Same pin discipline as
    // lane12/sec15: assert the production source names the call.

    #[test]
    fn pin_vm_state_provisions_backend_bitmaps() {
        let src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/vm.rs"
        ))
        .expect("vm.rs");
        // provision_vm_state allocates the Vm-owned bitmap blocks.
        assert!(src.contains("VmxInterceptBitmaps::new()"), "vmx bitmap provision");
        assert!(src.contains("SvmInterceptBitmaps::new()"), "svm bitmap provision");
        // The §2.1 setters program, not refuse.
        assert!(src.contains(".program_msr(msr, read, write)"), "msr program call");
        assert!(src.contains(".rebuild_io(&spans)"), "io rebuild call");
        // The A2 gap errors are gone.
        assert!(
            !src.contains("per-MSR bitmap indexing not implemented"),
            "A2 gap arm removed"
        );
        assert!(
            !src.contains("per-port I/O bitmap indexing not implemented"),
            "A2 gap arm removed"
        );
        // The VMCB half is wired at vCPU provision (real memory writes —
        // not host-gated).
        assert!(src.contains("set_iopm_base(intercepts.iopm_phys())"), "iopm base wired");
        assert!(src.contains("set_msrpm_base(intercepts.msrpm_phys())"), "msrpm base wired");
        assert!(src.contains("set_io_msr_bitmap_intercepts(true)"), "misc1 consult armed");
    }

    #[test]
    fn pin_backend_bitmap_blocks_exist() {
        let vmx = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/arch/x86_64/vmx.rs"
        ))
        .expect("vmx.rs");
        assert!(vmx.contains("pub struct VmxInterceptBitmaps"));
        assert!(vmx.contains("vmx-io-bitmap-a"));
        assert!(vmx.contains("vmx-io-bitmap-b"));
        assert!(vmx.contains("vmx-msr-bitmap"));

        let svm = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/arch/x86_64/svm.rs"
        ))
        .expect("svm.rs");
        assert!(svm.contains("pub struct SvmInterceptBitmaps"));
        assert!(svm.contains("svm-vm-iopm"));
        assert!(svm.contains("svm-vm-msrpm"));
        assert!(svm.contains("fn set_io_msr_bitmap_intercepts"));
    }

    // ── Round-3: launch-prep VMCS bitmap wiring (pure policy + pins) ──
    //
    // `vmwrite`/`vmptrld` stay host-gated, but the launch-prep DECISION
    // — which mode bits the proc word carries for a given armed pointer
    // set — is the pure `vmx_bitmap_proc_bits` and is pinned exhaustively
    // here, alongside the source-ordering contract (fields before the
    // control swap) host tests cannot execute.

    const IO_A_PA: u64 = 0x0040_0000;
    const IO_B_PA: u64 = 0x0041_0000;
    const MSR_PA: u64 = 0x0042_0000;

    #[test]
    fn vmx_proc_bits_legacy_mode_when_unarmed() {
        // No pointer armed → the exact legacy word: unconditional I/O
        // exits and no bitmap consults (architectural MSR always-exit).
        let bits = ib::vmx_bitmap_proc_bits(0, 0, 0);
        assert_eq!(bits & ib::CPU_BASED_UNCOND_IO_EXITING, ib::CPU_BASED_UNCOND_IO_EXITING);
        assert_eq!(bits & ib::CPU_BASED_USE_IO_BITMAPS, 0);
        assert_eq!(bits & ib::CPU_BASED_USE_MSR_BITMAPS, 0);
    }

    #[test]
    fn vmx_proc_bits_uncond_cleared_only_when_both_io_armed() {
        // Partial pairs keep unconditional exiting — the VM-entry
        // checks would reject `use bitmaps` on an unnamed half anyway,
        // and unconditional coverage never silently drops.
        for (a, b) in [(IO_A_PA, 0), (0, IO_B_PA), (0, 0)] {
            let bits = ib::vmx_bitmap_proc_bits(a, b, 0);
            assert_eq!(
                bits & ib::CPU_BASED_UNCOND_IO_EXITING,
                ib::CPU_BASED_UNCOND_IO_EXITING,
                "io_a={a:#x} io_b={b:#x} must keep unconditional exiting"
            );
            assert_eq!(bits & ib::CPU_BASED_USE_IO_BITMAPS, 0);
        }
        // Both halves armed → the swap: unconditional OFF, consult ON.
        let bits = ib::vmx_bitmap_proc_bits(IO_A_PA, IO_B_PA, 0);
        assert_eq!(bits & ib::CPU_BASED_UNCOND_IO_EXITING, 0);
        assert_eq!(bits & ib::CPU_BASED_USE_IO_BITMAPS, ib::CPU_BASED_USE_IO_BITMAPS);
        assert_eq!(bits & ib::CPU_BASED_USE_MSR_BITMAPS, 0);
    }

    #[test]
    fn vmx_proc_bits_msr_bitmap_independent() {
        // MSR page armed → consult bit, independent of the I/O mode.
        let bits = ib::vmx_bitmap_proc_bits(0, 0, MSR_PA);
        assert_eq!(bits & ib::CPU_BASED_USE_MSR_BITMAPS, ib::CPU_BASED_USE_MSR_BITMAPS);
        assert_eq!(bits & ib::CPU_BASED_UNCOND_IO_EXITING, ib::CPU_BASED_UNCOND_IO_EXITING);

        let bits = ib::vmx_bitmap_proc_bits(IO_A_PA, IO_B_PA, MSR_PA);
        assert_eq!(bits & ib::CPU_BASED_UNCOND_IO_EXITING, 0);
        assert_eq!(bits & ib::CPU_BASED_USE_IO_BITMAPS, ib::CPU_BASED_USE_IO_BITMAPS);
        assert_eq!(bits & ib::CPU_BASED_USE_MSR_BITMAPS, ib::CPU_BASED_USE_MSR_BITMAPS);
    }

    #[test]
    fn vmx_proc_bits_never_silent_drop_never_dual() {
        // Entry-check invariant over the whole input space the launch
        // prep can produce: exactly one of {UNCOND, USE_IO} always —
        // never both (VM-entry would reject) and never neither (every
        // port would run uncovered).
        for a in [0u64, IO_A_PA] {
            for b in [0u64, IO_B_PA] {
                for m in [0u64, MSR_PA] {
                    let bits = ib::vmx_bitmap_proc_bits(a, b, m);
                    let uncond = bits & ib::CPU_BASED_UNCOND_IO_EXITING != 0;
                    let use_io = bits & ib::CPU_BASED_USE_IO_BITMAPS != 0;
                    assert!(uncond != use_io, "a={a:#x} b={b:#x}: exactly one mode bit");
                }
            }
        }
    }

    #[test]
    fn vmx_proc_bit_constants_match_sdm() {
        assert_eq!(ib::CPU_BASED_UNCOND_IO_EXITING, 1 << 24);
        assert_eq!(ib::CPU_BASED_USE_IO_BITMAPS, 1 << 25);
        assert_eq!(ib::CPU_BASED_USE_MSR_BITMAPS, 1 << 28);
    }

    #[test]
    fn pin_vmx_launch_prep_writes_bitmap_fields_before_proc_swap() {
        let vmx = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/arch/x86_64/vmx.rs"
        ))
        .expect("vmx.rs");

        // Field encodings exist (SDM §24.6.4 / §24.6.9).
        assert!(vmx.contains("const VMCS_CTRL_IO_BITMAP_A: u64 = 0x2000"));
        assert!(vmx.contains("const VMCS_CTRL_IO_BITMAP_B: u64 = 0x2002"));
        assert!(vmx.contains("const VMCS_CTRL_MSR_BITMAP: u64 = 0x2004"));

        // The writer takes the armed set and the pure policy drives the
        // proc word.
        let fn_at = vmx
            .find("fn configure_vmcs_execution_controls")
            .expect("writer exists");
        let body = &vmx[fn_at..];
        assert!(body.contains("intercepts: Option<&VmxInterceptBitmaps>"));
        assert!(body.contains("vmx_bitmap_proc_bits("));

        // ORDERING: every pointer-field vmwrite lands before the
        // VMCS_CTRL_CPU_BASED write that makes the maps authoritative.
        let io_a_at = body.find("vmwrite_checked(VMCS_CTRL_IO_BITMAP_A").expect("io_a write");
        let io_b_at = body.find("vmwrite_checked(VMCS_CTRL_IO_BITMAP_B").expect("io_b write");
        let msr_at = body.find("vmwrite_checked(VMCS_CTRL_MSR_BITMAP").expect("msr write");
        let proc_at = body.find("vmwrite_checked(VMCS_CTRL_CPU_BASED").expect("proc write");
        assert!(io_a_at < proc_at && io_b_at < proc_at && msr_at < proc_at,
            "pointer fields must be written before the control swap");

        // Each pointer write is individually armed-guarded — no field is
        // ever named 0 while bitmap mode could stand.
        assert!(body.contains("if io_a != 0"));
        assert!(body.contains("if io_b != 0"));
        assert!(body.contains("if msr != 0"));
    }

    #[test]
    fn pin_vmx_launch_paths_arm_and_pass_intercepts() {
        let vmx = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/arch/x86_64/vmx.rs"
        ))
        .expect("vmx.rs");

        // Both BSP launch paths (smoke + linux) arm the intercept-all
        // policy — coverage identical to the legacy unconditional word —
        // and hand the armed set to the writer.
        assert_eq!(vmx.matches("VmxInterceptBitmaps::intercept_all()?").count(), 2,
            "smoke + linux paths both arm");
        assert_eq!(
            vmx.matches("configure_vmcs_execution_controls(caps, &ept, state.intercepts.as_ref())")
                .count()
                + vmx.matches(
                    "configure_vmcs_execution_controls(caps, &guest.ept, state.intercepts.as_ref())"
                )
                .count(),
            2,
            "both callsites pass the armed set"
        );

        // Programmed BEFORE the swap: the first `intercept_all` arm
        // precedes the first `configure_vmcs_execution_controls` call.
        let arm_at = vmx.find("VmxInterceptBitmaps::intercept_all()?").unwrap();
        let cfg_call_at = vmx
            .find("configure_vmcs_execution_controls(caps, &ept, state.intercepts.as_ref())")
            .unwrap();
        assert!(arm_at < cfg_call_at);

        // Lifetime: BSP_HOST owns the pages; vmxoff_bsp frees them only
        // after the session can no longer consult them.
        assert!(vmx.contains("intercepts: Option<VmxInterceptBitmaps>"));
        let off_at = vmx.find("fn vmxoff_bsp()").expect("vmxoff_bsp");
        let off_body = &vmx[off_at..off_at + 2500];
        assert!(off_body.contains("state.intercepts = None;"));
        // and the drop happens after vmxoff_instruction inside it.
        let vmxoff_insn = off_body.find("vmxoff_instruction").unwrap();
        let intercepts_clear = off_body.find("state.intercepts = None;").unwrap();
        assert!(vmxoff_insn < intercepts_clear);
    }

    #[test]
    fn pin_vm_rs_vmcs_write_through_bound_documented() {
        let src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/vm.rs"
        ))
        .expect("vm.rs");
        // The honest bound for "set_* on a running vCPU": shared pages,
        // live contents — no field re-write, launch-prep only.
        assert!(src.contains("never re-write VMCS fields"));
        assert!(src.contains("configure_vmcs_execution_controls"));
        assert!(src.contains("VMX write-through bound"));
    }

    #[test]
    fn pin_svm_side_unaffected() {
        let svm = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/arch/x86_64/svm.rs"
        ))
        .expect("svm.rs");
        // SVM wiring (round-2, already live): untouched by the VMX
        // launch-prep change — same call sites, no VMX-only symbols.
        assert!(svm.contains("set_iopm_base(intercepts.iopm_phys())") || svm.contains("set_iopm_base"));
        assert!(svm.contains("set_io_msr_bitmap_intercepts"));
        assert!(!svm.contains("VMCS_CTRL_IO_BITMAP_A"));
        assert!(!svm.contains("vmx_bitmap_proc_bits"));
    }
}

