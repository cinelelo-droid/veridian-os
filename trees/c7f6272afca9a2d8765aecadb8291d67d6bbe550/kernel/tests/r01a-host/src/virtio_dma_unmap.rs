//! Lane-08: host tests for the `SYS_VIRTIO_DMA_UNMAP` audit closeout.
//!
//! Coverage contract from the task:
//!   - exact-match window gate (`unmap_window_exact`): unmap-of-unmapped
//!     is a typed `WindowNotMapped` rejection, never a silent success;
//!   - window record lifecycle: `record_window` (single live window —
//!     a second record refuses `OrderingViolation`) -> exact match ->
//!     post-commit `retire_window` -> repeated unmap reports not-mapped;
//!   - active-gate ordering: the dispatch arm's `Some(e) if e.active`
//!     guard runs before any window work (mirrored here by
//!     `record_window`'s DeviceInactive refusal);
//!   - ABI return-code pins: the arm's typed outcomes
//!     (`SYS_ERR_DMA_UNSUPPORTED` without `iommu-program` or a
//!     programmed domain, `SYS_ERR_DMA_DENIED` on window mismatch) stay
//!     wired to the documented constants.

use crate::pci::device::Bdf;
use crate::virtio::handoff::{
    record_window, register_device, retire_window, unmap_window_exact, DmaWindow, HandoffError,
    VIRTIO_DEVICES,
};
use crate::virtio_tests::handoff::{
    create_broker_mmio_grant, create_mock_authority, create_mock_device,
};

fn mock_bdf() -> Bdf {
    Bdf {
        segment: 0,
        bus: 0,
        device: 4,
        function: 0,
    }
}

/// The recorded window the G3/D1 driver flow produces: the whole
/// `G3_DMA_VADDR_BASE`..+`G3_DMA_WINDOW_LEN` mapping (identity-IOVA).
const WIN_IOVA: u64 = 0x4002_0000;
const WIN_LEN: u64 = 0x1000;

#[cfg(test)]
fn registered_handle() -> u64 {
    // `reset_devices` is `#[cfg(test)]`-only in production — reference it
    // by full path so this file still compiles in a non-test build.
    crate::virtio::handoff::reset_devices();
    let auth = create_mock_authority();
    let dev = create_mock_device();
    register_device(dev, auth, create_broker_mmio_grant(), mock_bdf())
        .expect("registration ok")
}

#[test]
fn unmap_gate_requires_exact_recorded_window() {
    let _g = crate::test_sync::lock();

    let handle = registered_handle();
    record_window(
        handle,
        DmaWindow {
            iova: WIN_IOVA,
            hpa: 0x0200_0000,
            len: WIN_LEN,
        },
    )
    .expect("record ok");

    let table = VIRTIO_DEVICES.lock();
    let entry = table[handle as usize].as_ref().unwrap();

    // Exact match -> Ok carrying the recorded window.
    let w = unmap_window_exact(entry, WIN_IOVA, WIN_LEN).expect("exact match passes");
    assert_eq!(w.iova, WIN_IOVA);
    assert_eq!(w.len, WIN_LEN);
    assert_eq!(w.hpa, 0x0200_0000);

    // Unmap-of-unmapped variants -> typed WindowNotMapped (the arm maps
    // this to SYS_ERR_DMA_DENIED), never a silent success.
    assert_eq!(
        unmap_window_exact(entry, WIN_IOVA + 0x1000, WIN_LEN),
        Err(HandoffError::WindowNotMapped)
    );
    assert_eq!(
        unmap_window_exact(entry, WIN_IOVA, WIN_LEN + 0x1000),
        Err(HandoffError::WindowNotMapped)
    );
    assert_eq!(
        unmap_window_exact(entry, WIN_IOVA, 0),
        Err(HandoffError::WindowNotMapped)
    );
    // A subrange of the recorded window is still not exact.
    assert_eq!(
        unmap_window_exact(entry, WIN_IOVA, WIN_LEN / 2),
        Err(HandoffError::WindowNotMapped)
    );
    drop(table);
    crate::virtio::handoff::reset_devices();
}

#[test]
fn unmap_gate_rejects_entry_without_window() {
    let _g = crate::test_sync::lock();

    let handle = registered_handle();
    let table = VIRTIO_DEVICES.lock();
    let entry = table[handle as usize].as_ref().unwrap();
    // No SYS_VIRTIO_DMA_MAP ever succeeded -> no recorded window ->
    // nothing could be unmapped even if a backend existed.
    assert!(entry.window.is_none());
    assert_eq!(
        unmap_window_exact(entry, WIN_IOVA, WIN_LEN),
        Err(HandoffError::WindowNotMapped)
    );
    drop(table);
    crate::virtio::handoff::reset_devices();
}

#[test]
fn unmap_record_clear_makes_second_unmap_report_not_mapped() {
    let _g = crate::test_sync::lock();

    let handle = registered_handle();
    record_window(
        handle,
        DmaWindow {
            iova: WIN_IOVA,
            hpa: 0x0200_0000,
            len: WIN_LEN,
        },
    )
    .expect("record ok");

    // Mirrors the dispatch arm: gate under the lock, then after the
    // backend commits the record retires via `retire_window`.
    {
        let table = VIRTIO_DEVICES.lock();
        let entry = table[handle as usize].as_ref().unwrap();
        assert!(unmap_window_exact(entry, WIN_IOVA, WIN_LEN).is_ok());
    }
    assert!(
        retire_window(handle, WIN_IOVA, WIN_LEN),
        "exact-match unmap retires the record (G-19-2)"
    );
    let table = VIRTIO_DEVICES.lock();
    let entry = table[handle as usize].as_ref().unwrap();
    // Second unmap of the same range must now report nothing-mapped.
    assert_eq!(
        unmap_window_exact(entry, WIN_IOVA, WIN_LEN),
        Err(HandoffError::WindowNotMapped)
    );
    drop(table);
    crate::virtio::handoff::reset_devices();
}

#[test]
fn record_window_refuses_second_live_window_and_unmap_follows_record() {
    let _g = crate::test_sync::lock();

    // G-19-2 single-live-window limit: `record_window` refuses a second
    // live window with `OrderingViolation` (the map path rolls the
    // hardware mapping back on that refusal, so nothing unrecorded can
    // exist). The unmap contract is keyed to the record, so naming a
    // refused (never-recorded) mapping is a typed rejection — the verb
    // cannot retire windows the gate never saw.
    let handle = registered_handle();
    record_window(
        handle,
        DmaWindow {
            iova: WIN_IOVA,
            hpa: 0x0200_0000,
            len: WIN_LEN,
        },
    )
    .expect("first record ok");
    assert_eq!(
        record_window(
            handle,
            DmaWindow {
                iova: 0x5000_0000,
                hpa: 0x0300_0000,
                len: 0x2000,
            },
        ),
        Err(HandoffError::OrderingViolation)
    );

    let table = VIRTIO_DEVICES.lock();
    let entry = table[handle as usize].as_ref().unwrap();
    // First record still authoritative — no silent replace.
    assert_eq!(entry.window.unwrap().iova, WIN_IOVA);
    assert_eq!(
        unmap_window_exact(entry, 0x5000_0000, 0x2000),
        Err(HandoffError::WindowNotMapped)
    );
    drop(table);
    crate::virtio::handoff::reset_devices();
}

#[test]
fn record_window_rejects_inactive_device() {
    let _g = crate::test_sync::lock();

    let handle = registered_handle();
    // Deactivate the device the same way teardown does.
    {
        let mut table = VIRTIO_DEVICES.lock();
        table[handle as usize].as_mut().unwrap().active = false;
    }
    assert_eq!(
        record_window(
            handle,
            DmaWindow {
                iova: WIN_IOVA,
                hpa: 0x0200_0000,
                len: WIN_LEN
            }
        ),
        Err(HandoffError::DeviceInactive)
    );
    crate::virtio::handoff::reset_devices();
}

#[test]
fn abi_return_codes_for_unmap_contract_are_pinned() {
    // The dispatch arm's typed outcomes must stay wired to the documented
    // R0.6 DMA error family (shared + kernel ABI twins agree).
    use crate::syscall::abi;
    assert_eq!(abi::SYS_VIRTIO_DMA_UNMAP, 46);
    assert_eq!(abi::SYS_ERR_DMA_UNSUPPORTED, u64::MAX - 6);
    assert_eq!(abi::SYS_ERR_DMA_DENIED, u64::MAX - 7);
    assert_eq!(abi::SYS_ERR_DMA_INVALID, u64::MAX - 8);
    // Ordering guard: the typed codes occupy a descending band just below
    // the generic u64::MAX error — UNSUPPORTED > DENIED > INVALID.
    assert!(abi::SYS_ERR_DMA_UNSUPPORTED > abi::SYS_ERR_DMA_DENIED);
    assert!(abi::SYS_ERR_DMA_DENIED > abi::SYS_ERR_DMA_INVALID);
    assert!(abi::SYS_ERR_DMA_INVALID < u64::MAX);
}
