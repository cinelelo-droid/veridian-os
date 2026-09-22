#![no_std]
#![no_main]

use core::panic::PanicInfo;
use libveridian::ipc::{LookupRequest, OP_LOOKUP, OP_REGISTER, RegisterRequest, ServiceName};
use libveridian::syscalls::{cnode_mint, cnode_revoke, ipc_receive, ipc_reply_recv, print};
use libveridian::types::{
    CHILD_CSPACE_REGISTRY_SLOT, CHILD_CSPACE_SELF_SLOT, CapRights, CapType, Capability,
    MessageRegisters, RecvOutput,
};

const MAX_SERVICES: usize = 32;

/// U-corr2 (M-U2-3): class-badged EP mints a badged LOOKUP caller
/// receives instead of the stored cap — the requester's own class
/// badge rides the copy, minted at WRITE rights so it cannot be
/// reminted away in-domain (a mint needs the source's GRANT, which
/// this copy never carries). Each service entry gets at most two
/// badge mints (the only class badge in the system today is
/// `DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE`); slots `4000+idx*2+k`,
/// below the radix top and clear of the ≤48-slot deposit window
/// (≤32 registered caps land at 16..47). A mint is a CDT child of
/// the stored cap — it dies with the entry, never outlives it.
const BADGED_MINT_BASE: u64 = 4000;

struct Registry {
    services: [(ServiceName, u64); MAX_SERVICES],
    /// Per-entry `(badge, slot)` mints — lazily minted on first
    /// badged lookup, bounded at two distinct class badges.
    badged_mints: [[(u64, u64); 2]; MAX_SERVICES],
    count: usize,
}

impl Registry {
    const fn new() -> Self {
        Self {
            services: [(ServiceName([0; 32]), 0); MAX_SERVICES],
            badged_mints: [[(0, 0); 2]; MAX_SERVICES],
            count: 0,
        }
    }

    fn register(&mut self, name: ServiceName, cap: u64) -> bool {
        if self.count >= MAX_SERVICES {
            return false;
        }
        self.services[self.count] = (name, cap);
        self.count += 1;
        true
    }

    fn lookup(&self, name: &ServiceName) -> Option<u64> {
        let target = name.to_str();
        for i in 0..self.count {
            if self.services[i].0.to_str() == target {
                return Some(self.services[i].1);
            }
        }
        None
    }

    /// The cptr a LOOKUP deposits for `caller_badge`: the stored cap
    /// itself for an unbadged caller; for a badged caller, a minted
    /// WRITE-only copy carrying the caller's own class badge.
    /// `None` when the mint fails or the entry has no slot left for
    /// a new badge class (the bounded surface names its own limit).
    fn lookup_cptr(&mut self, name: &ServiceName, caller_badge: u64) -> Option<u64> {
        let target = name.to_str();
        let mut idx = usize::MAX;
        for i in 0..self.count {
            if self.services[i].0.to_str() == target {
                idx = i;
                break;
            }
        }
        if idx == usize::MAX {
            return None;
        }
        if caller_badge == 0 {
            return Some(self.services[idx].1);
        }
        for (k, mint) in self.badged_mints[idx].iter().enumerate() {
            if mint.0 == caller_badge {
                return Some(mint.1);
            }
            if mint.0 == 0 {
                let slot = BADGED_MINT_BASE + idx as u64 * 2 + k as u64;
                // The mint narrows to WRITE — the class-badged copy
                // can call the service but never re-mint or forward
                // the badge (both need GRANT).
                if cnode_mint(
                    self.services[idx].1,
                    CHILD_CSPACE_SELF_SLOT,
                    slot,
                    CapRights::WRITE.0 as u64,
                    caller_badge,
                )
                .is_err()
                {
                    return None;
                }
                self.badged_mints[idx][k] = (caller_badge, slot);
                return Some(slot);
            }
        }
        None
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    let endpoint = CHILD_CSPACE_REGISTRY_SLOT;
    let mut registry = Registry::new();
    let mut out = RecvOutput::new();

    // Initial receive (no reply)
    ipc_receive(endpoint, &mut out);

    loop {
        let mut reply_msg = MessageRegisters::empty();

        let mut msg = MessageRegisters::empty();
        msg.words[0] = out.words[0];
        msg.words[1] = out.words[1];
        msg.words[2] = out.words[2];
        msg.words[3] = out.words[3];
        msg.words[4] = out.words[4];
        msg.info.label = out.label;
        msg.info.length = out.length as usize;
        msg.info.extra_caps = out.extra_caps_count as usize;

        let mut status = 0; // OK
        let mut reply_cap = None;

        print("[registry] Received IPC! op=");
        if msg.words[0] == OP_REGISTER {
            print("OP_REGISTER\n");
        } else if msg.words[0] == OP_LOOKUP {
            print("OP_LOOKUP\n");
        } else {
            print("UNKNOWN_OP\n");
        }

        match msg.words[0] {
            OP_REGISTER => {
                // U-rev (M-U-2a): a badged caller is a spawned
                // program — its registry copy is lookup-scoped
                // (WRITE mint at DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE;
                // without GRANT the badge cannot be reminted away in
                // its own cspace). REGISTER is refused typed, never
                // recorded — only badge-0 mints (service domains and
                // init itself) may publish names.
                if out.badge != 0 {
                    status = 5; // REGISTER_DENIED
                } else if let Some(req) = RegisterRequest::from_message(&msg) {
                    if out.extra_caps_count > 0 {
                        let cap_cptr = out.cap_slots[0];
                        if !registry.register(req.name, cap_cptr) {
                            status = 3; // REGISTRY_FULL
                        }
                    } else {
                        status = 4; // MISSING_CAPABILITY
                    }
                } else {
                    status = 2; // BAD_REQUEST
                }
            }
            OP_LOOKUP => {
                if let Some(req) = LookupRequest::from_message(&msg) {
                    // M-U2-3: the deposited EP copy carries the
                    // caller's class badge — a spawned program's
                    // registry EP is itself badged (M-U-2a), so every
                    // service EP it receives arrives badged; services
                    // and the shell ride the badge-0 path unchanged.
                    match registry.lookup_cptr(&req.name, out.badge) {
                        Some(cap) => {
                            status = 0; // OK
                            reply_cap = Some(cap);
                        }
                        None => {
                            status = 1; // NOT_FOUND
                        }
                    }
                } else {
                    status = 2; // BAD_REQUEST
                }
            }
            _ => {
                status = 2; // BAD_OP
            }
        }

        if status != 0 {
            // Very hacky debug prints
            print("[registry] Returning error status! Words: ");
            if status == 2 {
                print("BAD_REQUEST\n");
            } else if status == 3 {
                print("REGISTRY_FULL\n");
            } else if status == 4 {
                print("MISSING_CAPABILITY\n");
            } else if status == 5 {
                print("REGISTER_DENIED\n");
            } else {
                print("UNKNOWN\n");
            }
        }

        // m-U-1: every non-kept deposit is revoked each iteration —
        // a successful REGISTER keeps cap_slots[0] in its table row
        // (minted out to later LOOKUP clients); a refusal, a
        // non-REGISTER arm, or any extra deposit leaks a root slot
        // forever otherwise (the receiver's CSpace is bounded).
        let kept = msg.words[0] == OP_REGISTER && status == 0;
        for i in 0..out.extra_caps_count.min(3) {
            if !(kept && i == 0) {
                let _ = cnode_revoke(out.cap_slots[i as usize]);
            }
        }

        // Send reply and receive next
        reply_msg.words[0] = status;
        if let Some(cptr) = reply_cap {
            reply_msg.cap_transfer[0] = Some(Capability {
                cap_type: CapType::Endpoint, // Assumption for Naming Server
                object_ref: cptr,
                rights: CapRights::ALL,
                badge: 0, // Delegating without a new badge (or keeping the current)
            });
            reply_msg.info.extra_caps = 1;
        } else {
            reply_msg.info.extra_caps = 0;
        }

        let rr = ipc_reply_recv(endpoint, &reply_msg, &mut out, 0);
        if rr == u64::MAX {
            // C1 (PLAN-PHASE11 11.4): a failed reply — the reply target
            // vanished mid-call (client exit, suspend, or IPC timeout) —
            // is logged and tolerated, not fatal. The kernel returns
            // without re-blocking this thread on the endpoint, so the
            // receive must be re-armed before the next iteration; the
            // next delivery overwrites the stale reply link. The naming
            // server outlives a dead client — the D3b provider-thread
            // discipline.
            print("[registry] reply-failure tolerated: re-arming receive\n");
            ipc_receive(endpoint, &mut out);
        }
    }
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}
