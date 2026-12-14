#![no_std]
#![no_main]

use core::panic::PanicInfo;
use libveridian::ipc::{LookupRequest, OP_LOOKUP, OP_REGISTER, RegisterRequest};
use libveridian::syscalls::{ipc_receive, ipc_reply_recv, log_delivered_argv, print};
fn print_u64(mut v: u64) {
    if v == 0 {
        print("0");
        return;
    }
    let mut buf = [0u8; 20];
    let mut i = buf.len();
    while v != 0 {
        i -= 1;
        buf[i] = b'0' + (v % 10) as u8;
        v /= 10;
    }
    print(unsafe { core::str::from_utf8_unchecked(&buf[i..]) });
}
use libveridian::types::{
    CHILD_CSPACE_REGISTRY_SLOT, CapRights, CapType, Capability, MessageRegisters, RecvOutput,
};
use libveridian::{SYS_ERR_IPC_COPYOUT, SYS_ERR_IPC_TIMEOUT};

mod recovery;

mod table;

use table::{RegisterOutcome, ServiceTable};

const MAX_SERVICES: usize = 32;

#[unsafe(no_mangle)]
pub extern "C" fn _start(arg_ptr: u64, arg_len: u64) -> ! {
    // Consume the START argv pair delivered by `spawn_agent`
    // (`b"agent\0"`): the shared helper validates before any read
    // and logs under the [registry] tag; the legacy zero pair
    // returns untouched. Logging is the only effect here.
    log_delivered_argv("[registry]", arg_ptr, arg_len);

    let endpoint = CHILD_CSPACE_REGISTRY_SLOT;
    let mut registry = ServiceTable::<MAX_SERVICES>::new();
    let mut out = RecvOutput::new();

    // Initial receive (no reply)
    if recovery::ipc_result(ipc_receive(endpoint, &mut out)).is_err() {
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

        // No per-request serial prints: a client polling
        // OP_LOOKUP before its service registers would flood
        // serial and starve that service. Register, lookup
        // success, and non-NOT_FOUND errors still log below.
        if msg.words[0] == OP_REGISTER {
            print("[registry] Received IPC! op=OP_REGISTER\n");
        } else if msg.words[0] != OP_LOOKUP {
            print("[registry] Received IPC! op=UNKNOWN_OP\n");
        }

        match msg.words[0] {
            OP_REGISTER => {
                if let Some(req) = RegisterRequest::from_message(&msg) {
                    if out.extra_caps_count > 0 {
                        let cap_cptr = out.cap_slots[0];
                        print("[registry] register cap slot=");
                        print_u64(cap_cptr);
                        print("\n");
                        // Owner = sender's unforgeable registry badge
                        // (per-client mint, wave47 lane7); only the
                        // same badge may re-register its name.
                        match registry.register(req.name.into_words(), cap_cptr, out.badge) {
                            RegisterOutcome::Ok => {}
                            RegisterOutcome::Full => status = 3, // REGISTRY_FULL
                            RegisterOutcome::NotOwner => status = 5, // NOT_OWNER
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
                    if let Some(cap) = registry.lookup(&req.name.into_words()) {
                        status = 0; // OK
                        print("[registry] OP_LOOKUP found\n");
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

        if status != 0 && status != 1 {
            // NOT_FOUND is the expected poll-before-register
            // answer and stays silent (see above).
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
                print("NOT_OWNER\n");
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
        let reply_result = recovery::ipc_result(rr);
        let reply_failed = reply_result.is_err();
        let next_request = recovery::next_request(reply_result, || {
            recovery::ipc_result(ipc_receive(endpoint, &mut out))
        });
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
