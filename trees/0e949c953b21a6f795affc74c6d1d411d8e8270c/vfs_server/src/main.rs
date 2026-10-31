//! The separate VFS server (ADR-0009 + the PLAN-PHASE10 10.6 addendum).
//!
//! Boots as an initramfs agent (agent idx 4 — the registry/llm/vision
//! pattern). Looks the block provider up as `blk`, HELLOs it with a copy
//! of this server's receive endpoint, mounts the fixed-layout VRD1FS
//! THROUGH the provider, registers itself as `vfs`, and serves
//! open/read/write/close to clients. Per the addendum, data crosses the
//! IPC in bounded 8-word register chunks over pure SEND+RECV (no
//! reply-chain machinery on this path); the device-level streaming (one
//! virtio-blk request per range) stays at the provider. Writes arrive as
//! the same bounded chunks on the requester→server direction
//! ([`D3_VFS_WCHUNK`], staged exactly like the provider's STORE_CHUNK)
//! plus a [`D3_VFS_WRITE`] commit — the 10.6 write path the serve loop
//! was contracted for. Single-threaded and single-client: the serve loop
//! and the provider transport calls are phase-separated, so the one
//! receive endpoint never multiplexes concurrent traffic.

#![no_std]
#![no_main]

mod chunk_receiver;

use core::arch::asm;
use core::panic::PanicInfo;

use libveridian::ipc::{OP_LOOKUP, OP_REGISTER, RegisterRequest, ServiceName};
use libveridian::syscalls::{ipc_call, ipc_send, print, yield_now};
use libveridian::types::{
    CapRights, CapType, Capability, CHILD_CSPACE_REGISTRY_SLOT, CHILD_CSPACE_SELF_ENDPOINT_SLOT,
    MessageRegisters, RecvOutput,
};
use veridian_shared::d3_contract::{
    splice_write_chunk, D3_CHUNK_BYTES, D3_CHUNK_DATA_WORDS, D3_OP_CHUNK, D3_OP_DONE, D3_OP_ERR,
    D3_OP_HELLO, D3_OP_LOAD_RANGE, D3_OP_STORE_CHUNK, D3_OP_STORE_RANGE, D3_VFS_CLOSE,
    D3_VFS_HELLO, D3_VFS_OPEN, D3_VFS_READ, D3_VFS_STAGE_BYTES, D3_VFS_WCHUNK, D3_VFS_WRITE,
};
use veridian_vfs_proto::{
    BlockVfsTransport, BufferRef, FileDescriptor, FileMode, OpenFlags, PathRef, ProcessId,
    VfsClient, VfsError, VfsResult,
};

/// Fail-visible deadline for every provider hop (C1 typed timeouts).
const OP_TIMEOUT_US: u64 = 5_000_000;

/// The evidence client's receive endpoint (deposited by the D3_VFS_HELLO
/// cap transfer) — every client-facing response SENDs here.
static mut CLIENT_EP: u64 = 0;

/// The write stage (the requester-side mirror of the provider's
/// PROVIDER_STAGE): D3_VFS_WCHUNK messages splice in sequentially, the
/// D3_VFS_WRITE commit consumes `stage[..len]`.
static mut WRITE_STAGE: [u8; D3_VFS_STAGE_BYTES] = [0; D3_VFS_STAGE_BYTES];
/// Bytes staged so far by the current write stream.
static mut WRITE_STAGED: usize = 0;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    loop {
        unsafe { asm!("hlt", options(nomem, nostack)) }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    print("[VFS] alive\n");

    // 1. Look the block provider up (bounded retry — the driver registers
    //    `blk` only after its whole D1/D2/D3a device-evidence sequence, so
    //    this rendezvous must outlast it; mirrors the client's 512-round
    //    `vfs` lookup bound on the other side).
    let mut provider_ep = u64::MAX;
    for _ in 0..512 {
        let mut msg = MessageRegisters::new();
        msg.words[0] = OP_LOOKUP;
        let name_words = ServiceName::from_str("blk").into_words();
        msg.words[1] = name_words[0];
        msg.words[2] = name_words[1];
        msg.words[3] = name_words[2];
        msg.words[4] = name_words[3];
        msg.info.length = 5;
        let mut out = RecvOutput::new();
        ipc_call(CHILD_CSPACE_REGISTRY_SLOT, &msg, &mut out, 0);
        if out.words[0] == 0 && out.extra_caps_count > 0 {
            provider_ep = out.cap_slots[0];
            break;
        }
        yield_now();
    }
    if provider_ep == u64::MAX {
        print("[VFS] FAIL reason=blk-lookup\n");
        park();
    }
    print("[VFS] blk provider endpoint ok\n");

    // 2. HELLO the provider with a copy of this server's receive endpoint
    //    (the provider SENDs its chunk streams there).
    let mut hello = MessageRegisters::new();
    hello.words[0] = D3_OP_HELLO;
    hello.info.length = 1;
    hello.cap_transfer[0] = Some(Capability {
        cap_type: CapType::Endpoint,
        object_ref: CHILD_CSPACE_SELF_ENDPOINT_SLOT,
        rights: CapRights::ALL,
        badge: 0,
    });
    hello.info.extra_caps = 1;
    ipc_send(provider_ep, &hello);

    // 3. Mount the fixed-layout FS THROUGH the provider (the chunk
    //    protocol below is the transport's sector backend).
    let ep = provider_ep;
    let transport = match BlockVfsTransport::new(
        move |lba, count, buf| provider_read_range(ep, lba, count, buf),
        move |lba, data| provider_write_range(ep, lba, data),
    ) {
        Ok(transport) => transport,
        Err(_) => {
            print("[VFS] FAIL reason=mount\n");
            park();
        }
    };
    print("[D3] vfs server: mount ok\n");

    // 4. Register `vfs` (the self endpoint the loader pre-provisioned).
    let mut reg_msg = MessageRegisters::new();
    reg_msg.words[0] = OP_REGISTER;
    let req = RegisterRequest {
        name: ServiceName::from_str("vfs"),
    };
    let req_words = req.name.into_words();
    reg_msg.words[1] = req_words[0];
    reg_msg.words[2] = req_words[1];
    reg_msg.words[3] = req_words[2];
    reg_msg.words[4] = req_words[3];
    reg_msg.info.length = 5;
    reg_msg.cap_transfer[0] = Some(Capability {
        cap_type: CapType::Endpoint,
        object_ref: CHILD_CSPACE_SELF_ENDPOINT_SLOT,
        rights: CapRights::ALL,
        badge: 0,
    });
    reg_msg.info.extra_caps = 1;
    let mut out = RecvOutput::new();
    ipc_call(CHILD_CSPACE_REGISTRY_SLOT, &reg_msg, &mut out, 0);
    if out.words[0] == 0 {
        print("[VFS] registered as vfs\n");
    } else {
        print("[VFS] FAIL reason=vfs-register\n");
        park();
    }

    serve(transport)
}

/// The client-facing loop (SEND+RECV only, the addendum's chunk
/// discipline): OPEN resolves against the mounted transport, READ streams
/// the file bytes back as chunk messages terminated by DONE, CLOSE
/// releases the handle. Responses SEND to the client's HELLO endpoint.
fn serve(
    transport: BlockVfsTransport<
        impl FnMut(u64, u64, &mut [u8]) -> VfsResult<()>,
        impl FnMut(u64, &[u8]) -> VfsResult<()>,
    >,
) -> ! {
    let mut client = VfsClient::new(ProcessId::new(7), transport);
    let mut file_buf = [0u8; 2048];
    let mut out = [0u64; 16];
    loop {
        let w0 = recv_out(CHILD_CSPACE_SELF_ENDPOINT_SLOT, &mut out, 0);
        let target = unsafe { CLIENT_EP };
        match w0 {
            D3_VFS_HELLO => {
                // cap_slots[0] lands at out[13].
                unsafe {
                    CLIENT_EP = out[13];
                }
            }
            D3_VFS_OPEN => {
                let name = name_from_words(&out[5..9]);
                let name_len = name.iter().position(|&byte| byte == 0).unwrap_or(32);
                // Optional flags word (message word5 → out[9], gated on the
                // received length — a 5-word OPEN is the pre-extension
                // READ-only shape). The client library refuses write on a
                // READ-opened handle, so write streams need WRITE/RDWR here;
                // the transport still enforces the entry's writable-mask bit.
                let flags = if out[2] >= 6 {
                    OpenFlags::from(out[9] as u32)
                } else {
                    OpenFlags::READ
                };
                let response = client.open(
                    PathRef::new(name.as_ptr() as u64, name_len as u32),
                    flags,
                    FileMode::empty(),
                );
                match response {
                    Ok(fd) => {
                        send_one(target, fd.0 as u64);
                    }
                    Err(_) => {
                        send_one(target, D3_OP_ERR);
                    }
                }
            }
            D3_VFS_READ => {
                let fd = FileDescriptor::new(out[5] as i32);
                let len = core::cmp::min(out[6] as usize, file_buf.len());
                let read = client.read(fd, BufferRef::new(file_buf.as_mut_ptr() as u64, len as u32));
                match read {
                    Ok(bytes) => {
                        send_chunked(target, &file_buf[..bytes as usize]);
                    }
                    Err(_) => {
                        send_one(target, D3_OP_ERR);
                    }
                }
            }
            D3_VFS_CLOSE => {
                let fd = FileDescriptor::new(out[5] as i32);
                let _ = client.close(fd);
                send_one(target, 0);
            }
            D3_VFS_WCHUNK => {
                // Requester→server write stream (the STORE_CHUNK mirror):
                // sequential splice into WRITE_STAGE; a dropped chunk only
                // fails the commit's coverage check — never a response here,
                // the commit carries the verdict.
                let off = out[5] as usize;
                let words: &[u64; D3_CHUNK_DATA_WORDS] =
                    out[6..6 + D3_CHUNK_DATA_WORDS].try_into().unwrap();
                unsafe {
                    splice_write_chunk(
                        &mut *(&raw mut WRITE_STAGE),
                        &mut *(&raw mut WRITE_STAGED),
                        off,
                        words,
                    );
                }
            }
            D3_VFS_WRITE => {
                let fd = FileDescriptor::new(out[5] as i32);
                let len = out[6] as usize;
                let staged = unsafe { WRITE_STAGED };
                let result = if len <= D3_VFS_STAGE_BYTES && len <= staged {
                    let stage = unsafe { &*(&raw const WRITE_STAGE) };
                    client.write(fd, BufferRef::new(stage.as_ptr() as u64, len as u32))
                } else {
                    Err(VfsError::InvalidInput)
                };
                // The stage belongs to the stream that committed — never
                // let its coverage leak into a later stream.
                unsafe {
                    WRITE_STAGED = 0;
                }
                match result {
                    Ok(bytes) if bytes as usize == len => {
                        send_one(target, D3_OP_DONE);
                    }
                    _ => {
                        send_one(target, D3_OP_ERR);
                    }
                }
            }
            _ => {
                send_one(target, D3_OP_ERR);
            }
        }
    }
}

/// Rebuild a NUL-terminated name from four received message words.
fn name_from_words(words: &[u64]) -> [u8; 32] {
    let mut name = [0u8; 32];
    for i in 0..4 {
        name[i * 8..i * 8 + 8].copy_from_slice(&words[i].to_le_bytes());
    }
    name
}

// ── Provider chunk protocol (ADR-0009 §3 + the 10.6 addendum) ─────────────
// The provider SENDs its chunk streams to this server's receive endpoint
// (the HELLO cap) — every RECV below arms CHILD_CSPACE_SELF_ENDPOINT_SLOT.

fn provider_read_range(ep: u64, lba: u64, count: u64, buf: &mut [u8]) -> VfsResult<()> {
    let req = [D3_OP_LOAD_RANGE, lba, count, 0, 0, 0, 0, 0];
    if send_words(ep, &req) != 0 {
        print("[VFS] range send fail\n");
        return Err(VfsError::IoError);
    }
    let mut out = [0u64; 16];
    let mut receiver = chunk_receiver::ChunkReceiver::new(buf);
    loop {
        let w0 = recv_out(CHILD_CSPACE_SELF_ENDPOINT_SLOT, &mut out, OP_TIMEOUT_US);
        if w0 == D3_OP_DONE {
            return receiver.finish().map_err(|_| VfsError::IoError);
        }
<<<<<<< HEAD
        if w0 != D3_OP_CHUNK || w0 == u64::MAX {
            if w0 == u64::MAX {
                print("[VFS] range recv timeout\n");
            } else {
                print("[VFS] range bad op=");
                print_hex(w0);
                print("\n");
            }
            return Err(VfsError::IoError);
        }
        let off = out[5] as usize;
        if off >= buf.len() {
            return Err(VfsError::IoError);
        }
        // Trailing-chunk discipline: the sender zero-pads the tail, so only
        // words fully inside `buf` land (a 512-byte range = 10×48+32 bytes
        // — the last chunk carries 4 whole words + pad).
        for i in 0..D3_CHUNK_DATA_WORDS {
            if off + i * 8 + 8 <= buf.len() {
                let word = out[6 + i];
                buf[off + i * 8..off + i * 8 + 8].copy_from_slice(&word.to_le_bytes());
            }
        }
=======
        if w0 != D3_OP_CHUNK || w0 == u64::MAX || out[2] != 8 {
            return Err(VfsError::IoError);
        }
        receiver.push(out[5], &out[6..12]).map_err(|_| VfsError::IoError)?;
>>>>>>> integration/native-alpha
    }
}

fn provider_write_range(ep: u64, lba: u64, data: &[u8]) -> VfsResult<()> {
    if data.is_empty() || data.len() % 512 != 0 {
        return Err(VfsError::IoError);
    }
    let mut off = 0usize;
    while off < data.len() {
        let mut msg = [0u64; 8];
        msg[0] = D3_OP_STORE_CHUNK;
        msg[1] = off as u64;
        for i in 0..D3_CHUNK_DATA_WORDS {
            let base = off + i * 8;
            let mut word_bytes = [0u8; 8];
            word_bytes.copy_from_slice(&data[base..base + 8]);
            msg[2 + i] = u64::from_le_bytes(word_bytes);
        }
        if send_words(ep, &msg) != 0 {
            return Err(VfsError::IoError);
        }
        off += D3_CHUNK_BYTES;
    }
    let req = [
        D3_OP_STORE_RANGE,
        lba,
        (data.len() / 512) as u64,
        0,
        0,
        0,
        0,
        0,
    ];
    if send_words(ep, &req) != 0 {
        return Err(VfsError::IoError);
    }
    let mut out = [0u64; 16];
    if recv_out(CHILD_CSPACE_SELF_ENDPOINT_SLOT, &mut out, OP_TIMEOUT_US) != D3_OP_DONE {
        return Err(VfsError::IoError);
    }
    Ok(())
}

/// Stream `data` as chunk messages terminated by a DONE message.
fn send_chunked(ep: u64, data: &[u8]) {
    let mut off = 0usize;
    while off < data.len() {
        let mut msg = [0u64; 8];
        msg[0] = D3_OP_CHUNK;
        msg[1] = off as u64;
        for i in 0..D3_CHUNK_DATA_WORDS {
            let base = off + i * 8;
            if base + 8 <= data.len() {
                let mut word_bytes = [0u8; 8];
                word_bytes.copy_from_slice(&data[base..base + 8]);
                msg[2 + i] = u64::from_le_bytes(word_bytes);
            }
        }
        if send_words(ep, &msg) != 0 {
            return;
        }
        off += D3_CHUNK_BYTES;
    }
    send_one(ep, D3_OP_DONE);
}

// ── Raw IPC wrappers (explicit R15 deadlines — the C1 discipline) ─────────

/// SYS_SEND of a full 8-word message (word0 in RSI, words[1..8] via the
/// extra-words channel). Returns the syscall result (0 = delivered).
fn send_words(ep: u64, words: &[u64; 8]) -> u64 {
    let ret: u64;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") 1u64 => ret, // SYS_SEND
            in("rdi") ep,
            in("rsi") words[0],
            in("rdx") 0u64,
            in("r10") 7u64, // extra words: words[1..8]
            in("r8") words.as_ptr().add(1) as u64,
            in("r9") 0u64,
            in("r12") 0u64,
            in("r15") OP_TIMEOUT_US,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    ret
}

/// Single-word SEND (terminators/acks).
fn send_one(ep: u64, word: u64) -> u64 {
    let ret: u64;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") 1u64 => ret, // SYS_SEND
            in("rdi") ep,
            in("rsi") word,
            in("rdx") 0u64,
            in("r10") 0u64,
            in("r8") 0u64,
            in("r9") 0u64,
            in("r12") 0u64,
            in("r15") OP_TIMEOUT_US,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    ret
}

/// SYS_RECV with the 128-byte RecvOutput landing in `out` (16 u64 words:
/// sender_tid, label, length, badge, words[0..8], caps_count, slots).
/// Returns the received word0 (rax), or MAX on timeout/error.
fn recv_out(ep: u64, out: &mut [u64; 16], timeout_us: u64) -> u64 {
    let ret: u64;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") 2u64 => ret, // SYS_RECV
            in("rdi") ep,
            in("rsi") 0u64,
            in("rdx") 0u64,
            in("r14") out.as_mut_ptr() as u64,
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

/// Diagnostic hex dump of one u64 (serial-only debug aid).
fn print_hex(v: u64) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut buf = [0u8; 18];
    buf[0] = b'0';
    buf[1] = b'x';
    for i in 0..16 {
        buf[2 + i] = HEX[((v >> (60 - i * 4)) & 0xf) as usize];
    }
    print(unsafe { core::str::from_utf8_unchecked(&buf) });
}
