#![no_std]
#![no_main]

use core::panic::PanicInfo;
use libveridian::ipc::{LookupRequest, OP_LOOKUP, OP_REGISTER, RegisterRequest, ServiceName};
use libveridian::syscalls::{ipc_receive, ipc_reply_recv, print};
use libveridian::types::{
    CHILD_CSPACE_REGISTRY_SLOT, CapRights, CapType, Capability, MessageRegisters, RecvOutput,
};

mod recovery;

const MAX_SERVICES: usize = 32;

struct Registry {
    services: [(ServiceName, u64); MAX_SERVICES],
    count: usize,
}

impl Registry {
    const fn new() -> Self {
        Self {
            services: [(ServiceName([0; 32]), 0); MAX_SERVICES],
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
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    let endpoint = CHILD_CSPACE_REGISTRY_SLOT;
    let mut registry = Registry::new();
    let mut out = RecvOutput::new();

    // Initial receive (no reply)
    if ipc_receive(endpoint, &mut out) == u64::MAX {
        print("[registry] initial receive failed; server loop ending\n");
        loop {
            libveridian::syscalls::yield_now();
        }
    }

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
                if let Some(req) = RegisterRequest::from_message(&msg) {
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
                    if let Some(cap) = registry.lookup(&req.name) {
                        status = 0; // OK
                        reply_cap = Some(cap);
                    } else {
                        status = 1; // NOT_FOUND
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
        let reply_failed = rr == u64::MAX;
        let next_request = recovery::next_request(
            if reply_failed { Err(rr) } else { Ok(()) },
            || {
                let result = ipc_receive(endpoint, &mut out);
                if result == u64::MAX {
                    Err(result)
                } else {
                    Ok(())
                }
            },
        );
        if next_request.is_err() {
            print("[registry] receive failed; server loop ending\n");
            break;
        }
        if reply_failed {
            print("[registry] reply failure tolerated; receive re-armed\n");
        }
    }

    // Server contract broken: idle instead of returning from a `!` entry.
    loop {
        libveridian::syscalls::yield_now();
    }
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}
