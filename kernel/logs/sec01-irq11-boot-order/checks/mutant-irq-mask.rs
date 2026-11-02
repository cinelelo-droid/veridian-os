//! F-IRQ-11: keep the registry decision and INTx mask effect in one hold.
//! The bare-metal caller must additionally disable local interrupts before
//! entering: the interrupt path also takes this registry. No CAP/CDT lookup
//! is permitted from the mask callback (CAP -> registry -> IOAPIC order).

use spin::Mutex;

pub(crate) fn mask_if_unbound<T, E, const N: usize>(
    registry: &Mutex<[Option<T>; N]>,
    irq: u16,
    line_of: impl Fn(&T) -> u16,
    mask: impl FnOnce(u16) -> Result<(), E>,
) -> Result<bool, E> {
    let entries = registry.lock();
    if entries.iter().flatten().any(|entry| line_of(entry) == irq) {
        return Ok(false);
    }
    // Do not drop entries before this call. A rebind must either precede the
    // consult (and suppress the effect), or follow the completed mask.
    drop(entries); // negative control: restore the consult/effect gap
    mask(irq)?;
    Ok(true)
}
