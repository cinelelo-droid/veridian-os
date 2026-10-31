#![no_std]
#![no_main]

use core::panic::PanicInfo;
use libveridian::REGISTRY_SUPERVISOR_BADGE;
use libveridian::ipc::{
    DeregisterRequest, LookupRequest, OP_DEREGISTER, OP_LOOKUP, OP_REGISTER, RegisterRequest,
    ServiceName,
};
use libveridian::syscalls::{ipc_receive, ipc_reply_recv, print, tcb_state};
use libveridian::types::{
    CHILD_CSPACE_REGISTRY_SLOT, CapRights, CapType, Capability, MessageRegisters, RecvOutput,
};

const MAX_SERVICES: usize = 32;

/// Lane-07 lifecycle: a binding is `(name, endpoint cptr, owner tid)`.
/// The owner tid is the kernel-delivered `sender_tid` of the REGISTER
/// that created the binding — it cannot be forged by the sender. Only
/// the owner (or the supervisor badge) may replace or deregister the
/// binding; a live service's name therefore cannot be squatted by an
/// unrelated thread, and supervisor teardown (`SYS_TCB_DELETE` +
/// OP_DEREGISTER) remains the managed restart path.
///
/// Lazy liveness (no orphan pinning): an OP_LOOKUP probes the recorded
/// owner tid via `SYS_TCB_STATE`. A dead owner — absent slot, `dying`,
/// or permanently `Inactive` — means the deposited endpoint is a dead
/// letter, so the binding is tombstoned in place and the lookup answers
/// NOT_FOUND; no explicit DEREGISTER is needed and the freed name can be
/// re-bound by the next REGISTER. A merely suspended or faulted owner
/// stays bound: a supervisor can still resume it.
struct Registry {
    services: [(ServiceName, u64, u64); MAX_SERVICES],
    count: usize,
}

impl Registry {
    const fn new() -> Self {
        Self {
            services: [(ServiceName([0; 32]), 0, 0); MAX_SERVICES],
            count: 0,
        }
    }

    fn slot_of(&self, name: &ServiceName) -> Option<usize> {
        let target = name.to_str();
        for i in 0..self.count {
            if self.services[i].0.to_str() == target {
                return Some(i);
            }
        }
        None
    }

    fn register(&mut self, name: ServiceName, cap: u64, owner_tid: u64) -> bool {
        if self.count >= MAX_SERVICES {
            return false;
        }
        self.services[self.count] = (name, cap, owner_tid);
        self.count += 1;
        true
    }

    /// Replace an existing binding in place (owner re-register or
    /// supervisor repair). The deposited cap slot of the superseded
    /// binding leaks inside this CSpace — the registry holds no CNode
    /// cap of its own, so it cannot revoke deposits; the footprint is
    /// bounded by the CNode's radix.
    fn replace(&mut self, idx: usize, cap: u64, owner_tid: u64) {
        self.services[idx].1 = cap;
        self.services[idx].2 = owner_tid;
    }

    fn remove(&mut self, idx: usize) {
        self.count -= 1;
        self.services[idx] = self.services[self.count];
        self.services[self.count] = (ServiceName([0; 32]), 0, 0);
    }

    fn owner_of(&self, idx: usize) -> u64 {
        self.services[idx].2
    }

    fn cap_of(&self, idx: usize) -> u64 {
        self.services[idx].1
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
        } else if msg.words[0] == OP_DEREGISTER {
            print("OP_DEREGISTER\n");
        } else {
            print("UNKNOWN_OP\n");
        }

        // Lane-07 lifecycle: the supervisor bit is the badge init mints
        // onto its own registry cap — agents carry WRITE-only mints and
        // hold no CNode authority, so no agent send can present it.
        let supervisor = out.badge == REGISTRY_SUPERVISOR_BADGE;

        match msg.words[0] {
            OP_REGISTER => {
                if let Some(req) = RegisterRequest::from_message(&msg) {
                    if out.extra_caps_count > 0 {
                        let cap_cptr = out.cap_slots[0];
                        match registry.slot_of(&req.name) {
                            // Replace-on-register: allowed for the recorded
                            // owner (a live service refreshing its binding —
                            // and, per the restart protocol, for the
                            // supervisor re-binding a name it manages).
                            // A different, unsupervised sender squatting a
                            // bound name is refused — the binding survives.
                            Some(idx) => {
                                if supervisor || registry.owner_of(idx) == out.sender_tid {
                                    registry.replace(idx, cap_cptr, out.sender_tid);
                                    status = 0; // OK (replaced)
                                } else {
                                    status = 5; // DENIED — name owned by another tid
                                }
                            }
                            None => {
                                if !registry.register(req.name, cap_cptr, out.sender_tid) {
                                    status = 3; // REGISTRY_FULL
                                }
                            }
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
                    match registry.slot_of(&req.name) {
                        Some(idx) => {
                            // Lane-07 lazy liveness: probe the binding's
                            // recorded owner tid (kernel-delivered at
                            // REGISTER — unforgeable, and monotonic so it
                            // can never alias a recycled slot). A dead
                            // owner means the deposited endpoint is a
                            // dead letter: tombstone the binding here and
                            // answer NOT_FOUND — no explicit DEREGISTER
                            // needed. Suspended/faulted owners stay bound
                            // (a supervisor can still revive them).
                            if tcb_state(registry.owner_of(idx)) != u64::MAX {
                                status = 0; // OK
                                reply_cap = Some(registry.cap_of(idx));
                            } else {
                                registry.remove(idx);
                                status = 1; // NOT_FOUND — lazily tombstoned
                                print("[registry] lazy tombstone: dead owner\n");
                            }
                        }
                        None => {
                            status = 1; // NOT_FOUND
                        }
                    }
                } else {
                    status = 2; // BAD_REQUEST
                }
            }
            OP_DEREGISTER => {
                if let Some(req) = DeregisterRequest::from_message(&msg) {
                    match registry.slot_of(&req.name) {
                        Some(idx) => {
                            if supervisor || registry.owner_of(idx) == out.sender_tid {
                                registry.remove(idx);
                                status = 0; // OK (removed)
                            } else {
                                status = 5; // DENIED — not the owner, not supervisor
                            }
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
            if status == 1 {
                print("NOT_FOUND\n");
            } else if status == 2 {
                print("BAD_REQUEST\n");
            } else if status == 3 {
                print("REGISTRY_FULL\n");
            } else if status == 4 {
                print("MISSING_CAPABILITY\n");
            } else if status == 5 {
                print("DENIED\n");
            } else {
                print("UNKNOWN\n");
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
