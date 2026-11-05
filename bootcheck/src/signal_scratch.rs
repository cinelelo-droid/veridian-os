//! Bounded scratch capabilities: a woken caller must not wait on its signaler.

pub(crate) const BASE: u64 = 3000;
pub(crate) const COUNT: u64 = 8;

pub(crate) fn signal_with_scratch(
    mut mint: impl FnMut(u64) -> bool,
    mut signal: impl FnMut(u64) -> u64,
    mut revoke: impl FnMut(u64) -> bool,
) -> u64 {
    for slot in BASE..BASE + COUNT {
        // The kernel mint installs only into an empty slot, atomically.
        if mint(slot) {
            let result = signal(slot);
            return if revoke(slot) { result } else { u64::MAX };
        }
    }
    u64::MAX
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::cell::{Cell, RefCell};

    #[test]
    fn preempting_caller_uses_another_slot_before_signaler_can_revoke() {
        let slots = RefCell::new([false; COUNT as usize]);
        let acquire = |slot| {
            let mut slots = slots.borrow_mut();
            let used = &mut slots[(slot - BASE) as usize];
            if *used {
                false
            } else {
                *used = true;
                true
            }
        };
        let release = |slot| {
            let mut slots = slots.borrow_mut();
            let used = &mut slots[(slot - BASE) as usize];
            assert!(*used);
            *used = false;
            true
        };
        let result = signal_with_scratch(
            acquire,
            |outer| {
                assert_eq!(outer, BASE);
                let nested = signal_with_scratch(
                    acquire,
                    |inner| {
                        assert_eq!(inner, BASE + 1);
                        assert!(slots.borrow()[0], "signaler still owns the first slot");
                        17
                    },
                    release,
                );
                assert_eq!(nested, 17);
                assert!(slots.borrow()[0]);
                23
            },
            release,
        );
        assert_eq!(result, 23);
        assert!(slots.borrow().iter().all(|used| !used));
    }

    #[test]
    fn exhausted_pool_refuses_without_signaling_or_waiting() {
        let attempts = Cell::new(0);
        assert_eq!(
            signal_with_scratch(
                |_| {
                    attempts.set(attempts.get() + 1);
                    false
                },
                |_| panic!("no scratch cap was installed"),
                |_| panic!("nothing to revoke")
            ),
            u64::MAX
        );
        assert_eq!(attempts.get(), COUNT);
    }

    #[test]
    fn failed_signal_still_cleans_up_and_failed_revoke_is_not_success() {
        let revoked = Cell::new(false);
        assert_eq!(
            signal_with_scratch(
                |_| true,
                |_| u64::MAX,
                |_| {
                    revoked.set(true);
                    true
                }
            ),
            u64::MAX
        );
        assert!(revoked.get());
        assert_eq!(signal_with_scratch(|_| true, |_| 0, |_| false), u64::MAX);
    }
}
