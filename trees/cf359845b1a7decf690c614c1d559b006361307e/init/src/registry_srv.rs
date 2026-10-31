use veridian_shared::syscall_abi::*;
use libveridian::syscalls::*;
use libveridian::types::*;

#[unsafe(no_mangle)]
#[unsafe(link_section = ".registry_srv.text.start")]
static REGISTRY_SRV_PAYLOAD_START: u8 = 0;

// NOTE: We do NOT use a Rust slice .as_ptr() here because in debug mode that can
// emit a call to a core function in .text which is not mapped in the registry VSpace.
// Instead we obtain the pointer via inline assembly.
#[unsafe(no_mangle)]
#[unsafe(link_section = ".registry_srv.text")]
static REGISTRY_SRV_ONLINE: [u8; 22] = *b"[registry-srv] online\n";

/// Get a raw pointer to REGISTRY_SRV_ONLINE without calling any .text function.
#[inline(always)]
fn registry_srv_online_ptr() -> (*const u8, usize) {
    let ptr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {sym}]",
            out = out(reg) ptr,
            sym = sym REGISTRY_SRV_ONLINE,
            options(nostack, preserves_flags)
        );
    }
    (ptr as *const u8, 22usize)
}

#[inline(never)]
#[unsafe(link_section = ".registry_srv.text")]
fn registry_srv_print(ptr: *const u8, len: usize) {
    unsafe {
        syscall(SYS_PRINT, ptr as u64, len as u64, 0, 0, 0);
    }
}

#[inline(never)]
#[unsafe(link_section = ".registry_srv.text")]
fn registry_srv_yield_now() {
    unsafe {
        syscall(SYS_YIELD, 0, 0, 0, 0, 0);
    }
}

#[inline(never)]
#[unsafe(link_section = ".registry_srv.text")]
fn registry_server_main() -> ! {
    let (msg_ptr, msg_len) = registry_srv_online_ptr();
    registry_srv_print(msg_ptr, msg_len);

    let mut names = [[0u64; REGISTRY_MAX_NAME_WORDS]; 16];
    let mut cptrs = [0u64; 16];
    let mut count = 0;

    loop {
        let mut out = RecvOutput::new();
        // Slot 1 is CHILD_CSPACE_REGISTRY_SLOT
        let word = ipc_receive(1, &mut out);
        if word == u64::MAX {
            registry_srv_yield_now();
            continue;
        }

        let cmd = word;

        if cmd == REGISTRY_CMD_REGISTER {
            if out.extra_caps_count >= 1 && count < 16 {
                // Copy name
                names[count][0] = out.words[1];
                names[count][1] = out.words[2];
                names[count][2] = out.words[3];
                names[count][3] = out.words[4];
                // Copy cap slot provided
                cptrs[count] = out.cap_slots[0];
                count += 1;
            }
        } else if cmd == REGISTRY_CMD_LOOKUP {
            let mut found_cptr = u64::MAX;
            for i in 0..count {
                if names[i][0] == out.words[1]
                    && names[i][1] == out.words[2]
                    && names[i][2] == out.words[3]
                    && names[i][3] == out.words[4]
                {
                    found_cptr = cptrs[i];
                    break;
                }
            }

            if out.extra_caps_count >= 1 {
                let reply_ep = out.cap_slots[0];
                let mut msg = MessageRegisters::new();
                if found_cptr != u64::MAX {
                    msg.words[0] = 0; // status: success
                    msg.cap_transfer[0] = Some(Capability {
                        cap_type: CapType::Endpoint,
                        object_ref: found_cptr,
                        rights: CapRights::RW,
                        badge: 0,
                    });
                    msg.info.extra_caps = 1;
                } else {
                    msg.words[0] = 1; // status: not found
                    msg.info.extra_caps = 0;
                }
                ipc_send(reply_ep, &msg);
            }
        }
    }
}

#[inline(never)]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".registry_srv.text")]
extern "C" fn registry_server_entry() -> ! {
    registry_server_main()
}

#[inline(always)]
pub fn registry_payload_start_addr() -> u64 {
    let addr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {payload_sym}]",
            out = out(reg) addr,
            payload_sym = sym REGISTRY_SRV_PAYLOAD_START,
            options(nostack, preserves_flags)
        );
    }
    addr
}

#[unsafe(no_mangle)]
#[unsafe(link_section = ".registry_srv.text.end")]
static REGISTRY_SRV_PAYLOAD_END: u8 = 0;

#[inline(always)]
pub fn registry_payload_end_inclusive_addr() -> u64 {
    let addr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {payload_sym}]",
            out = out(reg) addr,
            payload_sym = sym REGISTRY_SRV_PAYLOAD_END,
            options(nostack, preserves_flags)
        );
    }
    addr
}

#[inline(always)]
pub fn registry_server_entry_addr() -> u64 {
    let addr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {entry_sym}]",
            out = out(reg) addr,
            entry_sym = sym registry_server_entry,
            options(nostack, preserves_flags)
        );
    }
    addr
}
