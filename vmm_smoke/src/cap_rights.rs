//! Guest-triggered CNode rights exercise; no new authority or object allocation.
#[cfg(test)]
use crate::syscall_abi::{SYS_CNODE_COPY, SYS_CNODE_MINT, SYS_CNODE_REVOKE};
#[cfg(not(test))]
use libveridian::{SYS_CNODE_COPY, SYS_CNODE_MINT, SYS_CNODE_REVOKE};

// The loader moves the GRANT-bearing payload CNode here. Slot 0 is WRITE-only.
pub const SOURCE: u64 = 200;
// Unused child-root slots, below watchdog 236/237 and the consumer's 240 band.
pub const PARENT: u64 = 233;
pub const CHILD: u64 = 234;
pub const PROBE: u64 = 235;

pub trait Door {
    fn call(&mut self, nr: u64, args: [u64; 5]) -> u64;
    fn mark(&mut self, text: &'static str);
}

/// The legacy CNode refusal wire is MAX, signed -1 (-EPERM); no new errno.
/// Successful COPY after both refusals verifies that neither installed PROBE.
pub fn exercise(door: &mut impl Door) -> bool {
    if door.call(SYS_CNODE_MINT, [SOURCE, 0, PARENT, 11, 0]) != 0 {
        return false;
    }
    let checked = door.call(SYS_CNODE_MINT, [PARENT, 0, CHILD, 1, 0]) == 0
        && door.call(SYS_CNODE_COPY, [CHILD, 0, PROBE, 0, 0]) == u64::MAX
        && door.call(SYS_CNODE_COPY, [PARENT, CHILD, PROBE, 0, 0]) == u64::MAX
        && door.call(SYS_CNODE_COPY, [PARENT, 0, PROBE, 0, 0]) == 0;
    // Revoke even after an intermediate refusal/mismatch: only our minted
    // parent is targeted. The original self-cap/root object stays live.
    let revoked = door.call(SYS_CNODE_REVOKE, [PARENT, 0, 0, 0, 0]) == 0;
    if !(checked && revoked)
        || door.call(SYS_CNODE_COPY, [CHILD, 0, PROBE, 0, 0]) != u64::MAX
        || door.call(SYS_CNODE_COPY, [PROBE, 0, CHILD, 0, 0]) != u64::MAX
        || door.call(SYS_CNODE_MINT, [PARENT, 0, CHILD, 31, 0]) != u64::MAX
    {
        return false;
    }
    door.mark("[vmm_smoke] ext-cap-rights: narrow R; COPY allowed; missing GRANT/WRITE=-EPERM (-1); revoke descendants refused=-EPERM (-1)\n");
    true
}

#[cfg(not(test))]
#[inline(never)]
pub fn run() {
    struct RealDoor;
    impl Door for RealDoor {
        #[inline(never)]
        fn call(&mut self, nr: u64, a: [u64; 5]) -> u64 {
            unsafe { libveridian::syscalls::syscall(nr, a[0], a[1], a[2], a[3], a[4]) }
        }
        fn mark(&mut self, text: &'static str) {
            libveridian::syscalls::print(text);
        }
    }
    if !exercise(&mut RealDoor) {
        libveridian::syscalls::print(
            "[vmm_smoke] ext-cap-rights: exercise refused/mismatched; coverage incomplete\n",
        );
    }
}
