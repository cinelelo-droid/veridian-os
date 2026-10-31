// VMREAD/VMWRITE are total register-bank operations; CPU fixed windows are
// NE-only for CR0 and VMXE for CR4. Hardware entry validation is abstracted.
use std::collections::BTreeMap;
use std::sync::Mutex;

static BANK: Mutex<BTreeMap<u64, u64>> = Mutex::new(BTreeMap::new());

#[derive(Debug)]
enum VmxError {}

unsafe fn vmread(field: u64) -> Result<u64, VmxError> {
    Ok(*BANK.lock().unwrap().get(&field).unwrap_or(&0))
}

unsafe fn vmwrite(field: u64, value: u64) -> Result<(), VmxError> {
    BANK.lock().unwrap().insert(field, value);
    Ok(())
}

unsafe fn vmwrite_checked(field: u64, value: u64, _: &str) -> Result<(), VmxError> {
    unsafe { vmwrite(field, value) }
}

unsafe fn read_msr(msr: u32) -> u64 {
    match msr {
        IA32_VMX_CR0_FIXED0 => CR0_NE,
        IA32_VMX_CR4_FIXED0 => CR4_VMXE,
        IA32_VMX_CR0_FIXED1 | IA32_VMX_CR4_FIXED1 => u64::MAX,
        _ => panic!("unexpected model MSR {msr:#x}"),
    }
}
