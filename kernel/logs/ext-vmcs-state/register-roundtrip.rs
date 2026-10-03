fn seed(block: u64, paging: bool) -> vm::VcpuSregImage {
    BANK.lock().unwrap().clear();
    let mut image = vm::VcpuSregImage::new(CR0_NE, CR4_VMXE);
    image.set(36, 0x50033 | if paging { CR0_PG } else { 0 });
    image.set(38, CR4_VMXE | 0x20);
    image.set(39, 0x901 | if paging { EFER_LMA } else { 0 });
    image.evolved.interruptibility = block;
    configure_vmcs_guest_state(&mut image).unwrap();
    image
}

fn restore(image: &mut vm::VcpuSregImage) -> (u64, bool) {
    BANK.lock().unwrap().clear();
    configure_vmcs_guest_state(image).unwrap();
    unsafe {
        let cr0 = vmread(VMCS_GUEST_CR0).unwrap();
        let efer = vmread(VMCS_GUEST_EFER).unwrap();
        let paging = cr0 & CR0_PG != 0;
        assert_eq!(efer & EFER_LMA != 0, paging);
        assert_eq!(
            vmread(VMCS_CTRL_VM_ENTRY_CONTROLS).unwrap() & (1 << 9) != 0,
            paging
        );
        (vmread(VMCS_GUEST_INTERRUPTIBILITY).unwrap(), paging)
    }
}

pub fn roundtrip(block: u64, paging: bool, write: Option<bool>) -> (u64, bool) {
    let mut image = seed(block, paging);
    if let Some(paging) = write {
        emulate_cr0_write(0x50033 | if paging { CR0_PG } else { 0 }).unwrap();
    }
    let fields = [VMCS_GUEST_CR0, VMCS_GUEST_CR4, VMCS_GUEST_EFER];
    let expected = fields.map(|field| unsafe { vmread(field).unwrap() });
    sync_sregs_from_vmcs(&mut image).unwrap();
    let restored = restore(&mut image);
    for (field, value) in fields.into_iter().zip(expected) {
        assert_eq!(unsafe { vmread(field).unwrap() }, value);
    }
    restored
}

pub fn registers() {
    let fields = [
        VMCS_GUEST_INTERRUPTIBILITY,
        VMCS_GUEST_ACTIVITY_STATE,
        VMCS_GUEST_PENDING_DEBUG_EXCEPTIONS,
        VMCS_GUEST_DR7,
        VMCS_GUEST_SYSENTER_CS,
        VMCS_GUEST_SYSENTER_ESP,
        VMCS_GUEST_SYSENTER_EIP,
        VMCS_GUEST_PAT,
        VMCS_GUEST_DEBUGCTL,
    ];
    let reset = [0, 0, 0, 0x400, 0, 0, 0, 0x0007_0406_0007_0406, 0];
    let evolved = [
        8,
        1,
        0x1000,
        0x401,
        0x10,
        0x12340,
        0x56780,
        0x0007_0406_0007_0400,
        1,
    ];
    BANK.lock().unwrap().clear();
    configure_vmcs_guest_state(&mut vm::VcpuSregImage::new(CR0_NE, CR4_VMXE)).unwrap();
    for (field, value) in fields.iter().zip(reset) {
        assert_eq!(unsafe { vmread(*field).unwrap() }, value);
    }
    let mut cases = 0;
    for cpu in 0..2 {
        for paging in [false, true] {
            for variant in 0..2 {
                let mut image = seed(0, paging);
                let values = if variant == 0 { reset } else { evolved };
                for (field, value) in fields.iter().zip(values) {
                    unsafe { vmwrite(*field, value).unwrap() };
                }
                // Distinct syscall addresses detect wrong-field or sibling copies.
                unsafe { vmwrite(VMCS_GUEST_SYSENTER_EIP, values[6] + cpu * 0x1000).unwrap() };
                sync_sregs_from_vmcs(&mut image).unwrap();
                restore(&mut image);
                for (idx, field) in fields.iter().enumerate() {
                    let expected = values[idx] + if idx == 6 { cpu * 0x1000 } else { 0 };
                    assert_eq!(unsafe { vmread(*field).unwrap() }, expected);
                    cases += 1;
                }
            }
            for value in [false, true] {
                assert_eq!(roundtrip(8, paging, Some(value)), (8, value));
                let mut image = seed(8, paging);
                let cr4 = CR4_VMXE | if value { 0x20 } else { 0 };
                emulate_cr4_write(cr4).unwrap();
                sync_sregs_from_vmcs(&mut image).unwrap();
                restore(&mut image);
                assert_eq!(unsafe { vmread(VMCS_GUEST_CR4).unwrap() }, cr4);
                image.set(39, if value { 0x901 } else { 0x101 });
                apply_sregs_to_vmcs(&mut image).unwrap();
                sync_sregs_from_vmcs(&mut image).unwrap();
                let expected = unsafe { vmread(VMCS_GUEST_EFER).unwrap() };
                configure_vmcs_guest_state(&mut image).unwrap();
                assert_eq!(unsafe { vmread(VMCS_GUEST_EFER).unwrap() }, expected);
            }
        }
    }
    println!("evolved field roundtrips: {cases} checks; 9 fields; 2 CPUs; reset/evolved palettes; paging=0,1; live CR0/CR4/EFER folds; 0 mismatches");
    assert_eq!(cases, 72);
}
