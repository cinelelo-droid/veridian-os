//! Lane-08: VirtIO device-lifecycle + notification-suppression correctness.
//!
//! Coverage contract from the task:
//!   (a) device reset / deactivation while descriptors are in-flight —
//!       what happens to the live DMA window record: `device_reset` (the
//!       bookkeeping wired to `SYS_VIRTIO_SET_STATUS` status = 0) retires
//!       the window record AND clears armed-queue records — a record that
//!       outlived the reset would wedge re-initialization (`OrderingViolation`
//!       on re-map, `AlreadyConfigured` on re-setup, a stale doorbell on
//!       NOTIFY). `revoke_device`'s teardown does the same for the
//!       deactivated path. At the queue-model layer an in-flight
//!       [`AcquiredChain`] mutably borrows the queue and an
//!       [`OperationalDevice`] immutably borrows the status machine, so
//!       reset-while-in-flight is unrepresentable by construction —
//!       the reachable surface is the handoff table.
//!   (b) VIRTQ notification suppression bits — `avail.flags`
//!       (`AVAIL_F_NO_INTERRUPT`), `used_event` + `need_event`
//!       (VIRTIO_F_EVENT_IDX) on the device→driver side, `used.flags`
//!       (`USED_F_NO_NOTIFY`) + `avail_event` on the driver→device side.
//!       Pinned: suppression only suppresses the *interrupt intent* —
//!       the completion accounting (used element, `used.idx`,
//!       `next_used`, `next_avail`) commits identically, so no
//!       completion is lost under suppression.
//!   (c) deactivate → activate cycle: a handle reused across a reset
//!       starts clean (window + queue arms cleared) while keeping
//!       registration state (active, mint-once latch, broker authority,
//!       bound domain); a revoked slot is a tombstone — never recycled
//!       into a new device a stale capability could alias.
//!
//! Regression pins for the fixes in this commit
//! (`kernel/src/virtio/handoff.rs`):
//!   - NEW `device_reset`: before it, a driver-initiated device reset
//!     left the recorded window and every armed-queue record live —
//!     the stale window blocked remap (`OrderingViolation`) and the
//!     stale arm blocked re-setup (`AlreadyConfigured`) forever after
//!     re-activation;
//!   - `teardown_device` now clears `entry.queues`: the armed records
//!     described hardware queue programming the revocation reset
//!     erased — a tombstone must not claim configured queues.

use crate::cap::capability::{CapRights, CapType, ObjectHandle};
use crate::pci::device::Bdf;
use crate::virtio::core::*;
use crate::virtio::handoff::{
    device_reset, disarm_queue, is_device_active, mark_handed_off, mark_queue_armed,
    mint_device_capability, record_window, register_device, revoke_device, DmaWindow, HandoffError,
    VIRTIO_DEVICES,
};
use crate::virtio::queue::*;
use crate::virtio::queue_gate::{notify_target, validate_queue_setup, QueueGateError, QueueSetupArgs};
use crate::virtio_test_support::ByteMemoryCell;
use crate::virtio_tests::handoff::{
    create_broker_mmio_grant, create_mock_authority, create_mock_device,
};

// ─── shared fixtures ────────────────────────────────────────────────────

const DESC_GPA: u64 = 0;
const AVAIL_GPA: u64 = 0x10000;
const USED_GPA: u64 = 0x20000;
const Q: u16 = 4;

/// used_event sits after the q avail-ring entries (avail + 4 + 2·q).
const USED_EVENT_GPA: u64 = AVAIL_GPA + 4 + 2 * Q as u64;
/// avail_event sits after the q used-ring elements (used + 4 + 8·q).
const AVAIL_EVENT_GPA: u64 = USED_GPA + 4 + 8 * Q as u64;

fn mock_bdf() -> Bdf {
    Bdf {
        segment: 0,
        bus: 0,
        device: 4,
        function: 0,
    }
}

fn registered_handle() -> u64 {
    crate::virtio::handoff::reset_devices();
    let auth = create_mock_authority();
    let dev = create_mock_device();
    register_device(dev, auth, create_broker_mmio_grant(), mock_bdf()).expect("registration ok")
}

/// The recorded window shape the G3/D1 driver flow produces.
const WIN_IOVA: u64 = 0x4002_0000;
const WIN_LEN: u64 = 0x1000;
const WIN_HPA: u64 = 0x0200_0000;

fn record_default_window(handle: u64) {
    record_window(
        handle,
        DmaWindow {
            iova: WIN_IOVA,
            hpa: WIN_HPA,
            len: WIN_LEN,
        },
    )
    .expect("record ok");
}

fn features_basic(st: &DeviceStatusMachine) -> FeatureNegotiation {
    let offered = FeatureSet::empty().with_bit(VIRTIO_F_VERSION_1).unwrap();
    let mut neg = FeatureNegotiation::try_new(
        st.queue_owner(),
        offered,
        FeatureValidationPolicy::sandbox_default(),
    )
    .unwrap();
    neg.set_acknowledged(offered).unwrap();
    neg.accept_features_ok().unwrap();
    neg
}

fn features_event_idx(st: &DeviceStatusMachine) -> FeatureNegotiation {
    let offered = FeatureSet::empty()
        .with_bit(VIRTIO_F_VERSION_1)
        .unwrap()
        .with_bit(VIRTIO_F_EVENT_IDX)
        .unwrap();
    let mut neg = FeatureNegotiation::try_new(
        st.queue_owner(),
        offered,
        FeatureValidationPolicy::sandbox_default(),
    )
    .unwrap();
    neg.set_acknowledged(offered).unwrap();
    neg.accept_features_ok().unwrap();
    neg
}

fn live_status(neg: &FeatureNegotiation, st: &mut DeviceStatusMachine) {
    st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE), None)
        .unwrap();
    st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER), None)
        .unwrap();
    st.driver_write(
        DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK),
        Some(neg.negotiated().unwrap()),
    )
    .unwrap();
    st.driver_write(
        DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK | DRIVER_OK),
        None,
    )
    .unwrap();
}

fn live_queue(mem: &ByteMemoryCell, q: u16, st: &DeviceStatusMachine) -> SplitQueue {
    mem.with_mut(|m| m.allow_all(RegionPermissions::read_write()));
    let mut queue = SplitQueue::new();
    queue.bind_owner(st.queue_owner()).unwrap();
    queue
        .stage_config(SplitQueueConfig::new(
            q,
            256,
            SplitQueueAddresses {
                desc: GuestAddress::new(DESC_GPA),
                avail: GuestAddress::new(AVAIL_GPA),
                used: GuestAddress::new(USED_GPA),
            },
        ))
        .unwrap();
    queue.activate(mem).unwrap();
    queue
}

struct Sp {
    slots: Vec<DescriptorSlot>,
    visited: Vec<u64>,
    intervals: Vec<IntervalSlot>,
    events: Vec<IntervalSlot>,
}

impl Sp {
    fn new(n: usize) -> Self {
        Self {
            slots: vec![DescriptorSlot::empty(); n],
            visited: vec![0u64; visited_words_for(65536)],
            intervals: vec![IntervalSlot::default(); n],
            events: vec![IntervalSlot::default(); n * 2],
        }
    }
    fn scratch(&mut self) -> ChainScratch<'_> {
        ChainScratch::new(
            &mut self.slots,
            &mut self.visited,
            &mut self.intervals,
            &mut self.events,
        )
    }
}

fn read_u16_at(mem: &ByteMemoryCell, gpa: u64) -> u16 {
    let mut b = [0u8; 2];
    mem.read_bytes(GuestAddress::new(gpa), &mut b).unwrap();
    u16::from_le_bytes(b)
}

fn read_u32_at(mem: &ByteMemoryCell, gpa: u64) -> u32 {
    let mut b = [0u8; 4];
    mem.read_bytes(GuestAddress::new(gpa), &mut b).unwrap();
    u32::from_le_bytes(b)
}

fn put_used_event(mem: &ByteMemoryCell, event: u16) {
    mem.with_mut(|m| m.put(USED_EVENT_GPA, &event.to_le_bytes()));
}

/// Stage one pending buffer: descriptor `head` (a single WRITE buffer),
/// avail.flags = `flags`, avail.idx = `avail_idx` with `head` in the ring
/// slot the next acquire will read — `ring[(avail_idx - 1) % q]` (the
/// fixtures publish exactly one new entry per step, so the just-added
/// entry is at the last-published slot).
fn stage_buffer(mem: &ByteMemoryCell, head: u16, avail_idx: u16, flags: u16) {
    let slot = u64::from(avail_idx - 1) % u64::from(Q);
    mem.with_mut(|m| {
        m.put(
            DESC_GPA + u64::from(head) * 16,
            &encode_descriptor(0x8000 + u64::from(head) * 0x100, 8, VIRTQ_DESC_F_WRITE, 0),
        );
        m.put(AVAIL_GPA, &flags.to_le_bytes());
        m.put(AVAIL_GPA + 2, &avail_idx.to_le_bytes());
        m.put(AVAIL_GPA + 4 + 2 * slot, &head.to_le_bytes());
    });
}

/// Acquire the pending chain and complete it with `used_len`.
/// Returns the completion outcome; caller asserts intent + diagnostics.
fn acquire_complete(
    q: &mut SplitQueue,
    op: &OperationalDevice<'_, '_>,
    mem: &mut ByteMemoryCell,
    sp: &mut Sp,
    order: &NopQueueMemoryOrdering,
    used_len: u32,
) -> CompletionOutcome {
    let mut scratch = sp.scratch();
    let active = q.active_mut().unwrap();
    let mut lease = match active
        .acquire_next(
            op,
            &*mem,
            ChainLimits::for_queue(Q).unwrap(),
            &mut scratch,
            order,
        )
        .unwrap()
    {
        PollResult::Acquired(a) => a,
        PollResult::Empty => panic!("expected acquired chain"),
    };
    lease.complete(mem, order, used_len).unwrap()
}

// ─── (a) reset/deactivation with live window + armed queues ─────────────

/// The wedge this fixes: a driver-initiated device reset destroys the
/// hardware queue programming and ends the session the window was mapped
/// for — `device_reset` retires both records so re-initialization starts
/// clean. Without it the stale window blocks every later DMA_MAP
/// (`OrderingViolation` → u64::MAX) and the stale arm blocks every later
/// SETUP_QUEUE (`AlreadyConfigured`).
#[test]
fn device_reset_retires_window_and_queue_arms() {
    let _g = crate::test_sync::lock();

    let handle = registered_handle();
    record_default_window(handle);
    mark_queue_armed(handle, 0, 256, 0x1010).unwrap();
    mark_queue_armed(handle, 3, 128, 0x1018).unwrap();

    device_reset(handle).expect("reset ok");

    crate::virtio::handoff::with_entry(handle, |e| {
        assert!(e.window.is_none(), "window record must die with the reset");
        assert!(
            e.queues.iter().all(Option::is_none),
            "armed records describe hardware state the reset destroyed"
        );
        assert!(e.active, "reset is a re-configure boundary, not a revoke");
    })
    .unwrap();

    // Re-map: the single-window slot is free — no OrderingViolation.
    record_window(
        handle,
        DmaWindow {
            iova: 0x5000_0000,
            hpa: 0x0300_0000,
            len: 0x2000,
        },
    )
    .expect("re-map after reset ok");

    // Re-arm the same index: no QueueAlreadyArmed, and the record holds
    // the NEW doorbell offset — no stale-offset aliasing.
    mark_queue_armed(handle, 0, 64, 0x2000).unwrap();
    crate::virtio::handoff::with_entry(handle, |e| {
        let (idx, off) = notify_target(&e.queues, 0).expect("queue 0 armed again");
        assert_eq!(idx, 0);
        assert_eq!(off, 0x2000);
    })
    .unwrap();
    crate::virtio::handoff::reset_devices();
}

/// NOTIFY must not reach a doorbell whose queue the reset erased.
#[test]
fn device_reset_notify_no_longer_targets_stale_doorbell() {
    let _g = crate::test_sync::lock();

    let handle = registered_handle();
    mark_queue_armed(handle, 0, 256, 0x1010).unwrap();
    device_reset(handle).unwrap();
    crate::virtio::handoff::with_entry(handle, |e| {
        assert_eq!(
            notify_target(&e.queues, 0),
            Err(QueueGateError::NotifyRejected { index: 0 })
        );
    })
    .unwrap();
    crate::virtio::handoff::reset_devices();
}

/// Deactivation (`revoke_device`) while a window + armed queue are live:
/// teardown clears the window AND the queue arms — the tombstone keeps
/// no configured-state claims. Regression pin: `entry.queues` used to
/// survive teardown.
#[test]
fn revoke_retires_window_and_queue_arms() {
    let _g = crate::test_sync::lock();

    let handle = registered_handle();
    record_default_window(handle);
    mark_queue_armed(handle, 0, 256, 0x1010).unwrap();
    mark_queue_armed(handle, 1, 256, 0x1012).unwrap();
    mark_handed_off(handle, ObjectHandle { id: 1, generation: 1 });

    revoke_device(handle).expect("revoke ok");
    assert!(!is_device_active(handle));

    crate::virtio::handoff::with_entry(handle, |e| {
        assert!(e.window.is_none());
        assert!(e.queues.iter().all(Option::is_none));
        // Mint-once is a registration fact: it survives in the tombstone.
        assert!(e.handed_off);
    })
    .unwrap();

    // Every configured-state verb is inactive-gated.
    assert_eq!(
        record_window(
            handle,
            DmaWindow {
                iova: WIN_IOVA,
                hpa: WIN_HPA,
                len: WIN_LEN
            }
        ),
        Err(HandoffError::DeviceInactive)
    );
    assert_eq!(
        mark_queue_armed(handle, 0, 256, 0x1010),
        Err(HandoffError::DeviceInactive)
    );
    assert!(matches!(
        mint_device_capability(handle, CapRights::RW),
        Err(HandoffError::DeviceInactive)
    ));
    crate::virtio::handoff::reset_devices();
}

/// Reset is not a backdoor re-activation: revoked devices reject it,
/// and unknown handles fail closed.
#[test]
fn device_reset_rejects_inactive_and_unknown() {
    let _g = crate::test_sync::lock();

    let handle = registered_handle();
    revoke_device(handle).unwrap();
    assert_eq!(
        device_reset(handle),
        Err(HandoffError::DeviceInactive),
        "a revoked device cannot be reset — the tombstone is terminal"
    );
    crate::virtio::handoff::reset_devices();

    let _handle = registered_handle();
    assert_eq!(device_reset(3), Err(HandoffError::DeviceNotFound));
    assert_eq!(device_reset(99), Err(HandoffError::DeviceNotFound));
    crate::virtio::handoff::reset_devices();
}

/// Reset is idempotent and preserves the mint-once latch: the outstanding
/// capability is still the same registration — reset does not re-mint.
#[test]
fn device_reset_idempotent_and_keeps_handoff_latch() {
    let _g = crate::test_sync::lock();

    let handle = registered_handle();
    let cap = mint_device_capability(handle, CapRights::RW).expect("mint ok");
    assert_eq!(cap.cap_type, CapType::VirtioDevice);
    mark_handed_off(handle, ObjectHandle { id: 1, generation: 1 });

    device_reset(handle).unwrap();
    device_reset(handle).unwrap();

    assert!(is_device_active(handle));
    assert!(
        matches!(
            mint_device_capability(handle, CapRights::RW),
            Err(HandoffError::AlreadyHandedOff)
        ),
        "the cap minted before reset is still outstanding"
    );
    crate::virtio::handoff::reset_devices();
}

/// A reset on a never-configured entry is a clean no-op beyond clearing
/// bookkeeping — including on the software-record arm where a stray
/// `Some` window is still retired.
#[test]
fn device_reset_on_unconfigured_entry_is_clean() {
    let _g = crate::test_sync::lock();

    let handle = registered_handle();
    device_reset(handle).unwrap();
    crate::virtio::handoff::with_entry(handle, |e| {
        assert!(e.window.is_none());
        assert!(e.queues.iter().all(Option::is_none));
        assert!(e.active);
    })
    .unwrap();
    crate::virtio::handoff::reset_devices();
}

/// `iommu-program` arm ordering: the backend unmap must commit before
/// the window record retires. The host facade never programmed a domain,
/// so the unmap fails closed — the record is KEPT (the only evidence of
/// a possibly-live translation) while the stale queue arms are still
/// cleared (they describe hardware state already gone).
#[cfg(feature = "iommu-program")]
#[test]
fn device_reset_failed_backend_unmap_keeps_record() {
    let _g = crate::test_sync::lock();

    use crate::iommu_domain::DmaDomainId;

    let handle = registered_handle();
    crate::virtio::handoff::set_iommu_domain(handle, DmaDomainId(1)).expect("domain bind ok");
    record_default_window(handle);
    mark_queue_armed(handle, 0, 256, 0x1010).unwrap();

    assert_eq!(device_reset(handle), Err(HandoffError::OrderingViolation));
    crate::virtio::handoff::with_entry(handle, |e| {
        assert!(
            e.window.is_some(),
            "failed unmap keeps the record — it must not drop evidence of \
             a still-live translation (G-19-2 lawful order)"
        );
        assert!(e.queues.iter().all(Option::is_none));
        assert!(e.active);
    })
    .unwrap();
    crate::virtio::handoff::reset_devices();
}

/// A recorded window with no bound domain has no hardware translation to
/// retire — the record clears directly.
#[cfg(feature = "iommu-program")]
#[test]
fn device_reset_window_without_domain_clears() {
    let _g = crate::test_sync::lock();

    let handle = registered_handle();
    record_default_window(handle);
    device_reset(handle).expect("reset ok");
    crate::virtio::handoff::with_entry(handle, |e| {
        assert!(e.window.is_none());
    })
    .unwrap();
    crate::virtio::handoff::reset_devices();
}

// ─── (b) VIRTQ notification suppression bits ────────────────────────────

/// avail.flags = NO_INTERRUPT: the completion intent is Suppressed but
/// NOTHING else changes — the used element is written, used.idx and the
/// next_used/next_avail cursors all advance. Suppression suppresses the
/// interrupt, never the accounting.
#[test]
fn flags_suppression_still_commits_accounting() {
    let mut mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_basic(&st);
    live_status(&neg, &mut st);
    let mut q = live_queue(&mem, Q, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();
    let order = NopQueueMemoryOrdering;
    let mut sp = Sp::new(Q as usize);

    // flags=1 (NO_INTERRUPT), two suppressed completions.
    for i in 0..2u16 {
        stage_buffer(&mem, i, i + 1, AVAIL_F_NO_INTERRUPT);
        let out = acquire_complete(&mut q, &op, &mut mem, &mut sp, &order, 4);
        assert_eq!(out.notification, NotificationIntent::Suppressed);
        assert_eq!(out.post_commit_issue, None);
        // Accounting committed identically under suppression.
        let n = u64::from(i) + 1;
        assert_eq!(q.active().unwrap().next_used_idx() as u64, n);
        assert_eq!(q.active().unwrap().next_avail_idx() as u64, n);
        assert_eq!(read_u16_at(&mem, USED_GPA + 2), n as u16);
        assert_eq!(read_u32_at(&mem, USED_GPA + 4 + 8 * (u64::from(i) % 4)), u32::from(i));
    }

    // flags=0 — the interrupt is requested again; accounting still advances.
    stage_buffer(&mem, 2, 3, 0);
    let out = acquire_complete(&mut q, &op, &mut mem, &mut sp, &order, 4);
    assert_eq!(out.notification, NotificationIntent::Required);
    assert_eq!(read_u16_at(&mem, USED_GPA + 2), 3);
}

/// EVENT_IDX: the device notifies iff `used_event` lies in the half-open
/// interval [old_used, new_used) — i.e. when the just-committed used slot
/// reaches the driver-programmed threshold. Every step still commits
/// accounting identically under suppression.
#[test]
fn used_event_threshold_semantics() {
    let mut mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_event_idx(&st);
    live_status(&neg, &mut st);
    let mut q = live_queue(&mem, Q, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();
    let order = NopQueueMemoryOrdering;
    let mut sp = Sp::new(Q as usize);

    // (used_event, want_notification) per step i (old=i, new=i+1):
    // notify iff ue ∈ [old, new) — the committed slot crosses the threshold.
    let steps: [(u16, bool); 6] = [
        (0, true),  // ue == old          → fires
        (5, false), // ue beyond new      → suppressed, accounting commits
        (2, true),  // ue == old          → fires
        (3, true),  // ue == old          → fires
        (5, false), // ue == new boundary → not crossed → suppressed
        (4, false), // ue already behind  → suppressed
    ];
    for (i, &(ue, want)) in steps.iter().enumerate() {
        let head = (i % 4) as u16;
        stage_buffer(&mem, head, i as u16 + 1, 0);
        put_used_event(&mem, ue);
        let out = acquire_complete(&mut q, &op, &mut mem, &mut sp, &order, 4);
        let n = i as u16 + 1;
        assert_eq!(
            out.notification,
            if want {
                NotificationIntent::Required
            } else {
                NotificationIntent::Suppressed
            },
            "step {i}: used_event={ue} old={} new={n}",
            n - 1
        );
        assert_eq!(read_u16_at(&mem, USED_GPA + 2), n);
        assert_eq!(q.active().unwrap().next_used_idx(), n);
        assert_eq!(q.active().unwrap().next_avail_idx(), n);
    }
}

/// Under EVENT_IDX the suppression decision ignores avail.flags entirely:
/// a stale NO_INTERRUPT bit cannot suppress what used_event says to fire.
#[test]
fn event_idx_ignores_avail_flags() {
    let mut mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_event_idx(&st);
    live_status(&neg, &mut st);
    let mut q = live_queue(&mem, Q, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();
    let order = NopQueueMemoryOrdering;
    let mut sp = Sp::new(Q as usize);

    stage_buffer(&mem, 0, 1, AVAIL_F_NO_INTERRUPT);
    put_used_event(&mem, 0); // fires on the first completion
    let out = acquire_complete(&mut q, &op, &mut mem, &mut sp, &order, 4);
    assert_eq!(out.notification, NotificationIntent::Required);
    assert_eq!(out.post_commit_issue, None);
    assert_eq!(read_u16_at(&mem, USED_GPA + 2), 1);
}

/// Reserved bits in avail.flags cannot suppress — fail-open to Required
/// with a typed diagnostic, and the commit still stands.
#[test]
fn reserved_avail_flags_fail_open() {
    let mut mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_basic(&st);
    live_status(&neg, &mut st);
    let mut q = live_queue(&mem, Q, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();
    let order = NopQueueMemoryOrdering;
    let mut sp = Sp::new(Q as usize);

    // NO_INTERRUPT | reserved bit 1 — reserved wins over suppression.
    stage_buffer(&mem, 0, 1, AVAIL_F_NO_INTERRUPT | 0x2);
    let out = acquire_complete(&mut q, &op, &mut mem, &mut sp, &order, 4);
    assert_eq!(out.notification, NotificationIntent::Required);
    assert_eq!(
        out.post_commit_issue,
        Some(PostCommitIssue::ReservedAvailFlags { bits: 0x2 })
    );
    assert_eq!(read_u16_at(&mem, USED_GPA + 2), 1);
}

/// A failed suppression read never loses the completion: the outcome is
/// Required + typed diagnostic (post-commit — the used.idx already
/// committed). avail.flags read fault and used_event read fault both pin
/// the fail-open arm.
#[test]
fn suppression_read_faults_fail_open() {
    // avail.flags read fault (no EVENT_IDX): control-load index 1 is the
    // flags read — index 0 is acquire's avail.idx read; the used.idx
    // write is a control STORE and does not consume a load index.
    let mut mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_basic(&st);
    live_status(&neg, &mut st);
    let mut q = live_queue(&mem, Q, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();
    let order = NopQueueMemoryOrdering;
    let mut sp = Sp::new(Q as usize);

    stage_buffer(&mem, 0, 1, 0);
    mem.set_fault_on_control_load(1, MemoryError::Backend);
    let out = acquire_complete(&mut q, &op, &mut mem, &mut sp, &order, 4);
    assert_eq!(out.notification, NotificationIntent::Required);
    assert_eq!(
        out.post_commit_issue,
        Some(PostCommitIssue::AvailFlagsReadFailed)
    );
    assert_eq!(read_u16_at(&mem, USED_GPA + 2), 1);

    // used_event read fault (EVENT_IDX negotiated).
    let mut mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_event_idx(&st);
    live_status(&neg, &mut st);
    let mut q = live_queue(&mem, Q, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();
    let mut sp = Sp::new(Q as usize);

    stage_buffer(&mem, 0, 1, 0);
    mem.set_fault_on_control_load(1, MemoryError::Backend);
    let out = acquire_complete(&mut q, &op, &mut mem, &mut sp, &order, 4);
    assert_eq!(out.notification, NotificationIntent::Required);
    assert_eq!(
        out.post_commit_issue,
        Some(PostCommitIssue::UsedEventReadFailed)
    );
    assert_eq!(read_u16_at(&mem, USED_GPA + 2), 1);
}

/// Driver→device suppression (the device's published preference):
/// without EVENT_IDX, `Suppressed`/`Enabled` write used.flags =
/// NO_NOTIFY / 0 in guest memory and the shadow. `EventThreshold`
/// requires the feature. With EVENT_IDX, the policy writes avail_event
/// (used + 4 + 8·q) — `Enabled` publishes the current next_avail cursor
/// so the driver notifies only once its avail idx passes the point the
/// device already consumed; `Suppressed` is invalid under EVENT_IDX.
#[test]
fn avail_notification_policy_writes_and_gates() {
    // No EVENT_IDX: used.flags toggling.
    let mut mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_basic(&st);
    live_status(&neg, &mut st);
    let mut q = live_queue(&mem, Q, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();
    let order = NopQueueMemoryOrdering;

    q.active_mut()
        .unwrap()
        .set_available_notification_policy(
            &op,
            &mut mem,
            &order,
            AvailableNotificationPolicy::Suppressed,
        )
        .unwrap();
    assert_eq!(read_u16_at(&mem, USED_GPA), USED_F_NO_NOTIFY);
    assert_eq!(
        q.active().unwrap().runtime_snapshot().used_flags,
        USED_F_NO_NOTIFY
    );

    q.active_mut()
        .unwrap()
        .set_available_notification_policy(
            &op,
            &mut mem,
            &order,
            AvailableNotificationPolicy::Enabled,
        )
        .unwrap();
    assert_eq!(read_u16_at(&mem, USED_GPA), 0);
    assert_eq!(q.active().unwrap().runtime_snapshot().used_flags, 0);

    assert_eq!(
        q.active_mut()
            .unwrap()
            .set_available_notification_policy(
                &op,
                &mut mem,
                &order,
                AvailableNotificationPolicy::EventThreshold(5),
            )
            .unwrap_err(),
        RingError::FeatureNotNegotiated
    );

    // EVENT_IDX: avail_event writes.
    let mut mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_event_idx(&st);
    live_status(&neg, &mut st);
    let mut q = live_queue(&mem, Q, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();
    let order = NopQueueMemoryOrdering;
    let mut sp = Sp::new(Q as usize);

    q.active_mut()
        .unwrap()
        .set_available_notification_policy(
            &op,
            &mut mem,
            &order,
            AvailableNotificationPolicy::EventThreshold(7),
        )
        .unwrap();
    // Guest-visible write at used + 4 + 8·q, mirrored in the shadow.
    assert_eq!(read_u16_at(&mem, AVAIL_EVENT_GPA), 7);
    let snap = q.active().unwrap().runtime_snapshot();
    assert_eq!(snap.avail_event, 7);
    assert!(snap.avail_event_valid);
    // used.flags is untouched under EVENT_IDX.
    assert_eq!(snap.used_flags, 0);
    assert_eq!(read_u16_at(&mem, USED_GPA), 0);

    // Consume two buffers, then Enabled publishes the cursor position
    // (avail_event := next_avail = 2) rather than a fixed threshold.
    for i in 0..2u16 {
        stage_buffer(&mem, i, i + 1, 0);
        acquire_complete(&mut q, &op, &mut mem, &mut sp, &order, 4);
    }
    q.active_mut()
        .unwrap()
        .set_available_notification_policy(
            &op,
            &mut mem,
            &order,
            AvailableNotificationPolicy::Enabled,
        )
        .unwrap();
    assert_eq!(read_u16_at(&mem, AVAIL_EVENT_GPA), 2);
    assert_eq!(q.active().unwrap().runtime_snapshot().avail_event, 2);

    assert_eq!(
        q.active_mut()
            .unwrap()
            .set_available_notification_policy(
                &op,
                &mut mem,
                &order,
                AvailableNotificationPolicy::Suppressed,
            )
            .unwrap_err(),
        RingError::NotificationPolicyInvalid
    );
}

/// `need_event` boundary pins: the notify window is the half-open
/// interval [old, new) in wrapping u16 index space — event == old fires,
/// event == new does not, and a no-progress check never fires.
#[test]
fn need_event_boundary_table() {
    // Single-step completion: notify iff event == old.
    assert!(need_event(3, 4, 3));
    assert!(!need_event(4, 4, 3));
    assert!(!need_event(2, 4, 3));
    // Multi-step window [old, new): event at old and inside fire; at new
    // and before old do not.
    assert!(need_event(3, 6, 3));
    assert!(need_event(5, 6, 3));
    assert!(!need_event(6, 6, 3));
    assert!(!need_event(2, 6, 3));
    // No progress: old == new → nothing crossed → never notify.
    assert!(!need_event(0, 5, 5));
    assert!(!need_event(5, 5, 5));
    // Wrapped window (old=0xFFFE, new=0x0001 after 3 completions):
    // crossed events 0xFFFE, 0xFFFF, 0x0000 fire; 0x0001 and 0xFFFD do not.
    assert!(need_event(0xFFFE, 1, 0xFFFE));
    assert!(need_event(0xFFFF, 1, 0xFFFE));
    assert!(need_event(0, 1, 0xFFFE));
    assert!(!need_event(1, 1, 0xFFFE));
    assert!(!need_event(0xFFFD, 1, 0xFFFE));
}

/// A used_event left far ahead of the cursor suppresses every completion
/// until the threshold is reached — and every one of those completions
/// still lands in the used ring. The interrupt can lag; the accounting
/// cannot.
#[test]
fn deferred_used_event_never_loses_completions() {
    let mut mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_event_idx(&st);
    live_status(&neg, &mut st);
    let mut q = live_queue(&mem, Q, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();
    let order = NopQueueMemoryOrdering;
    let mut sp = Sp::new(Q as usize);

    put_used_event(&mem, 3); // fires when used.idx reaches slot 3's commit
    for i in 0..4u16 {
        stage_buffer(&mem, i % Q, i + 1, 0);
        let out = acquire_complete(&mut q, &op, &mut mem, &mut sp, &order, 2 * u32::from(i) + 1);
        let n = i + 1;
        if i == 3 {
            // need_event(3, 4, 3): the slot-3 commit crosses the threshold.
            assert_eq!(out.notification, NotificationIntent::Required);
        } else {
            assert_eq!(out.notification, NotificationIntent::Suppressed);
        }
        assert_eq!(read_u16_at(&mem, USED_GPA + 2), n);
        // used element committed: id = chain head, len = this used_len.
        let slot = u64::from(i % 4);
        assert_eq!(read_u32_at(&mem, USED_GPA + 4 + 8 * slot), u32::from(i % 4));
        assert_eq!(
            read_u32_at(&mem, USED_GPA + 8 + 8 * slot),
            2 * u32::from(i) + 1
        );
    }
    assert_eq!(q.active().unwrap().next_used_idx(), 4);
    assert_eq!(q.active().unwrap().next_avail_idx(), 4);
}

// ─── (c) deactivate → activate cycle ────────────────────────────────────

/// Full reset → re-init cycle: the reused handle starts clean for
/// configuration (window slot free, queue arms cleared, setup gate
/// accepts the fresh ring) while registration state is preserved —
/// the device stays active and the outstanding cap is not re-mintable.
#[test]
fn reset_cycle_allows_full_reinit() {
    let _g = crate::test_sync::lock();

    let handle = registered_handle();
    let cap = mint_device_capability(handle, CapRights::RW).expect("mint ok");
    assert_eq!(cap.cap_type, CapType::VirtioDevice);
    mark_handed_off(handle, ObjectHandle { id: 1, generation: 1 });
    record_default_window(handle);
    mark_queue_armed(handle, 0, 256, 0x1010).unwrap();

    // While armed, the setup gate reports the wedge the reset must clear.
    {
        let table = VIRTIO_DEVICES.lock();
        let e = table[handle as usize].as_ref().unwrap();
        let args = QueueSetupArgs {
            queue_index: 0,
            queue_size: 256,
            desc_iova: 0x2000_0000,
            avail_iova: 0x2000_0400,
            used_iova: 0x1000_0000,
        };
        assert_eq!(
            validate_queue_setup(&e.authority, 2, 256, &e.queues, &args),
            Err(QueueGateError::AlreadyConfigured { index: 0 })
        );
    }

    device_reset(handle).unwrap();

    // Post-reset: the same gate accepts the fresh configuration — the
    // wedge (a stale arm claiming the queue) is gone.
    {
        let table = VIRTIO_DEVICES.lock();
        let e = table[handle as usize].as_ref().unwrap();
        let args = QueueSetupArgs {
            queue_index: 0,
            queue_size: 256,
            desc_iova: 0x2000_0000,
            avail_iova: 0x2000_0400,
            used_iova: 0x1000_0000,
        };
        let validated = validate_queue_setup(&e.authority, 2, 256, &e.queues, &args)
            .expect("re-setup after reset ok");
        assert_eq!(validated.index, 0);
        assert_eq!(validated.size, 256);
    }

    // And the same handle configures end-to-end again.
    mark_queue_armed(handle, 0, 256, 0x1020).unwrap();
    record_window(
        handle,
        DmaWindow {
            iova: 0x5000_0000,
            hpa: 0x0400_0000,
            len: 0x2000,
        },
    )
    .expect("re-map after reset");
    assert!(matches!(
        mint_device_capability(handle, CapRights::RW),
        Err(HandoffError::AlreadyHandedOff)
    ));
    assert!(is_device_active(handle));
    crate::virtio::handoff::reset_devices();
}

/// A revoked slot is a tombstone: register_device only fills `None`
/// slots, so a dead handle can never be recycled into a live device a
/// stale VirtioDevice capability would silently alias.
#[test]
fn tombstoned_slots_are_never_recycled() {
    let _g = crate::test_sync::lock();

    crate::virtio::handoff::reset_devices();
    let mut handles = Vec::new();
    for _ in 0..crate::virtio::handoff::MAX_VIRTIO_DEVICES {
        handles.push(
            register_device(
                create_mock_device(),
                create_mock_authority(),
                create_broker_mmio_grant(),
                mock_bdf(),
            )
            .expect("table slot"),
        );
    }
    assert_eq!(handles, vec![0, 1, 2, 3]);

    // Revoke one — the slot stays Some (tombstone), not recycled.
    revoke_device(handles[1]).unwrap();
    crate::virtio::handoff::with_entry(handles[1], |e| {
        assert!(!e.active);
        assert!(e.window.is_none());
        assert!(e.queues.iter().all(Option::is_none));
    })
    .unwrap();
    assert_eq!(
        register_device(
            create_mock_device(),
            create_mock_authority(),
            create_broker_mmio_grant(),
            mock_bdf(),
        ),
        Err(HandoffError::TableFull),
        "the revoked slot must not be recycled into a new device"
    );

    // And a stale handle still resolves to the dead tombstone.
    assert!(!is_device_active(handles[1]));
    crate::virtio::handoff::reset_devices();
}

/// reset → revoke ordering: a reset-cleared entry tears down cleanly —
/// no configured state remains for the tombstone either way.
#[test]
fn reset_then_revoke_leaves_clean_tombstone() {
    let _g = crate::test_sync::lock();

    let handle = registered_handle();
    record_default_window(handle);
    mark_queue_armed(handle, 2, 256, 0x1014).unwrap();
    device_reset(handle).unwrap();
    revoke_device(handle).unwrap();
    crate::virtio::handoff::with_entry(handle, |e| {
        assert!(!e.active);
        assert!(e.window.is_none());
        assert!(e.queues.iter().all(Option::is_none));
    })
    .unwrap();
    crate::virtio::handoff::reset_devices();
}

/// Manual disarm still works — clearing an unarmed slot is a no-op and
/// does not disturb other arms (rollback-path idempotence).
#[test]
fn disarm_queue_idempotent_and_selective() {
    let _g = crate::test_sync::lock();

    let handle = registered_handle();
    mark_queue_armed(handle, 0, 256, 0x1010).unwrap();
    mark_queue_armed(handle, 1, 256, 0x1012).unwrap();
    disarm_queue(handle, 0).unwrap();
    disarm_queue(handle, 0).unwrap(); // idempotent
    crate::virtio::handoff::with_entry(handle, |e| {
        assert!(e.queues[0].is_none());
        assert!(e.queues[1].is_some());
    })
    .unwrap();
    crate::virtio::handoff::reset_devices();
}
