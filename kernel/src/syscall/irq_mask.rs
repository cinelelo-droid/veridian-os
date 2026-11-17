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
    // F-IRQ-11: hold registry through MMIO; callback must not take CAP/CDT locks.
    mask(irq)?;
    Ok(true)
}
