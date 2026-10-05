// Included INSIDE the live-source VMCS projection by the concurrency driver.
pub fn palette(cpu: usize, evolved: bool, paging: bool) -> Vec<(u64, u64)> {
    let mut image = seed(if evolved { 8 } else { 0 }, paging);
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
    let values = [
        if evolved { 8 } else { 0 },
        0,
        if evolved { 0x1000 } else { 0 },
        0x400,
        0x10,
        0x7000 + cpu as u64 * 0x1000,
        0x8000 + cpu as u64 * 0x2000,
        0x0007_0406_0007_0406,
        if evolved { 1 } else { 0 },
    ];
    for (field, value) in fields.into_iter().zip(values) {
        unsafe { vmwrite(field, value).unwrap() };
    }
    sync_sregs_from_vmcs(&mut image).unwrap();
    restore(&mut image);
    let result: Vec<_> = fields
        .into_iter()
        .map(|f| (f, unsafe { vmread(f).unwrap() }))
        .collect();
    assert_eq!(result.iter().map(|p| p.1).collect::<Vec<_>>(), values);
    result
}
