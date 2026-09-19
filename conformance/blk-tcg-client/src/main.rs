#![no_std]
#![no_main]

use core::arch::asm;
use core::fmt::Write;
use core::panic::PanicInfo;

use blk_conf::cases::{Config, Outcome};
use blk_conf::link::{D3Link, LinkError};
use blk_conf::table::render;
use libveridian::ipc::{OP_LOOKUP, ServiceName};
use libveridian::syscalls::{ipc_call, ipc_send, print, yield_now};
use libveridian::types::{
    CHILD_CSPACE_REGISTRY_SLOT, CHILD_CSPACE_SELF_ENDPOINT_SLOT, CapRights, CapType, Capability,
    MessageRegisters, RecvOutput,
};
use veridian_shared::d3_contract::D3_OP_HELLO;

const OP_TIMEOUT_US: u64 = 5_000_000;
const AGENT_RUST_OUTPUT_BYTES: usize = 1024;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    park()
}

struct IpcLink {
    provider_ep: u64,
}

impl D3Link for IpcLink {
    fn hello(&mut self) -> Result<(), LinkError> {
        let mut msg = MessageRegisters::new();
        msg.words[0] = D3_OP_HELLO;
        msg.info.length = 1;
        msg.cap_transfer[0] = Some(Capability {
            cap_type: CapType::Endpoint,
            object_ref: CHILD_CSPACE_SELF_ENDPOINT_SLOT,
            rights: CapRights::ALL,
            badge: 0,
        });
        msg.info.extra_caps = 1;
        ipc_send(self.provider_ep, &msg);
        Ok(())
    }

    fn send(&mut self, words: &[u64; 8]) -> Result<(), LinkError> {
        let mut msg = MessageRegisters::new();
        msg.words = *words;
        msg.info.length = 8;
        ipc_send(self.provider_ep, &msg);
        Ok(())
    }

    fn recv(&mut self) -> Result<[u64; 8], LinkError> {
        let mut out = RecvOutput::new();
        if recv_out(CHILD_CSPACE_SELF_ENDPOINT_SLOT, &mut out, OP_TIMEOUT_US) == u64::MAX {
            return Err(LinkError::Timeout);
        }
        Ok(out.words)
    }
}

struct PrefixedOutput {
    bytes: [u8; AGENT_RUST_OUTPUT_BYTES],
    len: usize,
    line_start: bool,
}

impl PrefixedOutput {
    const fn new() -> Self {
        Self {
            bytes: [0; AGENT_RUST_OUTPUT_BYTES],
            len: 0,
            line_start: true,
        }
    }

    fn flush(self) {
        if let Ok(text) = core::str::from_utf8(&self.bytes[..self.len]) {
            print(text);
        } else {
            print("[BLK-CONF] FAIL reason=output-encoding\n");
        }
    }
}

impl Write for PrefixedOutput {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        for byte in text.bytes() {
            if self.line_start {
                self.push_bytes(b"[BLK-CONF] ")?;
                self.line_start = false;
            }
            self.push(byte)?;
            if byte == b'\n' {
                self.line_start = true;
            }
        }
        Ok(())
    }
}

impl PrefixedOutput {
    fn push(&mut self, byte: u8) -> core::fmt::Result {
        if self.len == self.bytes.len() {
            return Err(core::fmt::Error);
        }
        self.bytes[self.len] = byte;
        self.len += 1;
        Ok(())
    }

    fn push_bytes(&mut self, bytes: &[u8]) -> core::fmt::Result {
        for byte in bytes {
            self.push(*byte)?;
        }
        Ok(())
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    print("[BLK-CONF] alive\n");

    let provider_ep = match lookup_provider() {
        Some(endpoint) => endpoint,
        None => {
            print("[BLK-CONF] FAIL reason=blk-lookup\n");
            park();
        }
    };
    print("[BLK-CONF] blk provider endpoint ok\n");

    let mut link = IpcLink { provider_ep };
    let verdicts = blk_conf::cases::run_all(
        &mut link,
        &Config {
            scratch_lba: 64,
            backing_sectors: 2048,
            fresh_provider: false,
        },
    );
    let mut output = PrefixedOutput::new();
    if render(&verdicts, &mut output).is_err() {
        print("[BLK-CONF] FAIL reason=table-output\n");
        park();
    }
    output.flush();

    let failed = verdicts
        .iter()
        .any(|verdict| matches!(verdict.outcome, Outcome::Fail(_)));
    if failed {
        print("[BLK-CONF] verdict=FAIL\n");
    } else {
        print("[BLK-CONF] verdict=PASS\n");
    }
    park()
}

fn lookup_provider() -> Option<u64> {
    for _ in 0..256 {
        let mut msg = MessageRegisters::new();
        msg.words[0] = OP_LOOKUP;
        let name_words = ServiceName::from_str("blk").into_words();
        msg.words[1..5].copy_from_slice(&name_words);
        msg.info.length = 5;
        let mut out = RecvOutput::new();
        ipc_call(CHILD_CSPACE_REGISTRY_SLOT, &msg, &mut out, 0);
        if out.words[0] == 0 && out.extra_caps_count > 0 {
            return Some(out.cap_slots[0]);
        }
        yield_now();
    }
    None
}

fn recv_out(endpoint: u64, out: &mut RecvOutput, timeout_us: u64) -> u64 {
    let ret: u64;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") 2u64 => ret,
            in("rdi") endpoint,
            in("rsi") 0u64,
            in("rdx") 0u64,
            in("r14") out as *mut RecvOutput as u64,
            in("r15") timeout_us,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    ret
}

fn park() -> ! {
    loop {
        yield_now();
    }
}
