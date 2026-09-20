//! The separate VFS server (ADR-0009 + the PLAN-PHASE10 10.6 addendum).
//!
//! Boots as an initramfs agent (agent idx 4 — the registry/llm/vision
//! pattern). Looks the block provider up as `blk`, HELLOs it with a copy
//! of this server's receive endpoint, mounts the fixed-layout VRD1FS
//! THROUGH the provider, registers itself as `vfs`, and serves
//! open/read/close to clients. Per the addendum, data crosses the IPC in
//! bounded 8-word register chunks over pure SEND+RECV (no reply-chain
//! machinery on this path); the device-level streaming (one virtio-blk
//! request per range) stays at the provider. Single-threaded and
//! single-client: the serve loop and the provider transport calls are
//! phase-separated, so the one receive endpoint never multiplexes
//! concurrent traffic.

#![no_std]
#![no_main]

use core::arch::asm;
use core::panic::PanicInfo;

use libveridian::syscalls::{print, signal, wait, yield_now};
use libveridian::types::{
    CHILD_CSPACE_MBX_REQ_NOTIF_SLOT, CHILD_CSPACE_MBX_RSP_NOTIF_SLOT,
    CHILD_CSPACE_READY_NOTIF_SLOT, CHILD_CSPACE_SELF_ENDPOINT_SLOT, VFS_MBX_CHILD_VADDR,
};
use veridian_shared::d3_contract::{
    D3_CHUNK_BYTES, D3_CHUNK_DATA_WORDS, D3_OP_CHUNK, D3_OP_DONE, D3_OP_ERR, D3_OP_HELLO,
    D3_OP_ACK, D3_OP_LOAD_RANGE, D3_OP_STORE_CHUNK, D3_OP_STORE_RANGE, D3_VFS_CLOSE,
    D3_VFS_HELLO, D3_VFS_OPEN, D3_VFS_READ, D3_OP_NEXT,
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

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    loop {
        unsafe { asm!("hlt", options(nomem, nostack)) }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    print("[VFS] alive\n");

    // 1. The `blk` door endpoint is minted into this CSpace by the init
    //    choreo (a spawn_agent child's SYS_CALL wedges on reply delivery
    //    under the P27 kernel — the registry lookup and the `vfs`
    //    registration are init-proxied; every provider hop below is
    //    still direct endpoint IPC). Poll the slot with the HELLO send
    //    itself: an unminted slot fails the cap lookup fast, a live one
    //    delivers to the provider's phase-B door loop.
    let hello = mbx_call([D3_OP_HELLO, 0, 0, 0, 0, 0, 0, 0]);
    if hello[0] != D3_OP_ACK {
        print("[VFS] FAIL reason=blk-door\n");
        park();
    }
    print("[VFS] blk provider endpoint ok\n");

    // 2. Mount the fixed-layout FS THROUGH the provider (the chunk
    //    protocol below is the transport's sector backend). Bounded
    //    retry: a dropped reply must not strand the mount.
    let ep = 0u64; // provider hops ride the init-bridge mailbox
    let mut mounted = None;
    for _ in 0..8 {
        match BlockVfsTransport::new(
            move |lba, count, buf| provider_read_range(ep, lba, count, buf),
            move |lba, data| provider_write_range(ep, lba, data),
        ) {
            Ok(transport) => {
                mounted = Some(transport);
                break;
            }
            Err(_) => {
                print("[VFS] mount retry\n");
                yield_now();
            }
        }
    }
    let Some(transport) = mounted else {
        print("[VFS] FAIL reason=mount\n");
        park();
    };
    print("[D3] vfs server: mount ok\n");

    // 3. Signal the mounted doorbell — the choreo publishes `vfs`
    //    through its own registry channel on this latching mark.
    signal(CHILD_CSPACE_READY_NOTIF_SLOT, 1);
    print("[VFS] serving\n");

    serve(transport)
}

/// The client-facing loop (SEND+RECV only, the addendum's chunk
/// discipline): OPEN resolves against the mounted transport, READ streams
/// the file bytes back as chunk messages terminated by DONE, CLOSE
/// releases the handle. Responses SEND to the client's HELLO endpoint.
/// The pending-READ stage: SYS_REPLY_RECV carries a single word, so a
/// satisfied read arms a per-word `D3_OP_NEXT` pull.
static mut RD_STAGE: [u8; 2048] = [0; 2048];
static mut RD_LEN: usize = 0;
static mut RD_OFF: usize = 0;

fn print_num(v: u64) {
    let mut b = [0u8; 16];
    for i in 0..16 {
        let nib = (v >> ((15 - i) * 4)) & 0xf;
        b[i] = b"0123456789abcdef"[nib as usize];
    }
    print(core::str::from_utf8(&b).unwrap_or("??"));
}

fn serve(
    transport: BlockVfsTransport<
        impl FnMut(u64, u64, &mut [u8]) -> VfsResult<()>,
        impl FnMut(u64, &[u8]) -> VfsResult<()>,
    >,
) -> ! {
    let mut client = VfsClient::new(ProcessId::new(7), transport);
    let mut out = [0u64; 16];
    // 28.7/DQ-28-9(a): the pinned single-requester contract — the first
    // HELLO binds the session to its sender tid (`out[0]` is the
    // kernel-written sender field); a foreign-sender HELLO gets the
    // typed `busy` rejection while the binding stands. Same-sender
    // re-HELLO is idempotent (a retried HELLO after a dropped ACK must
    // not wedge the bound requester); there is no session-close op —
    // one requester per door epoch.
    let mut session_tid: u64 = 0;
    let mut session_open = false;
    let mut w0 = recv_out(CHILD_CSPACE_SELF_ENDPOINT_SLOT, &mut out, 0);
    loop {
        let reply = match w0 {
            D3_VFS_HELLO => {
                if session_open && out[0] != session_tid {
                    print("[D3] vfs ERR op=0x40 reason=busy\n");
                    D3_OP_ERR
                } else {
                    session_open = true;
                    session_tid = out[0];
                    unsafe {
                        CLIENT_EP = out[13];
                    }
                    D3_OP_ACK
                }
            }
            D3_VFS_OPEN => {
                let name = name_from_words(&out[5..9]);
                let name_len = name.iter().position(|&byte| byte == 0).unwrap_or(32);
                let response = client.open(
                    PathRef::new(name.as_ptr() as u64, name_len as u32),
                    OpenFlags::READ,
                    FileMode::empty(),
                );
                match response {
                    Ok(fd) => fd.0 as u64,
                    Err(_) => D3_OP_ERR,
                }
            }
            D3_VFS_READ => {
                // A zero-len read is a dropped-extra-words delivery —
                // callers retry on ERR until the args land.
                if out[6] == 0 {
                    w0 = reply_one(CHILD_CSPACE_SELF_ENDPOINT_SLOT, D3_OP_ERR, &mut out);
                    continue;
                }
                let fd = FileDescriptor::new(out[5] as i32);
                let len = core::cmp::min(out[6] as usize, 2048);
                let stage = unsafe { &mut *(&raw mut RD_STAGE) };
                let read = client.read(fd, BufferRef::new(stage.as_mut_ptr() as u64, len as u32));
                match read {
                    Ok(bytes) => {
                        unsafe {
                            RD_LEN = bytes as usize;
                            RD_OFF = 0;
                        }
                        // CHUNK arms the caller's per-word NEXT pull.
                        D3_OP_CHUNK
                    }
                    Err(_) => D3_OP_ERR,
                }
            }
            D3_OP_NEXT => {
                let off = unsafe { RD_OFF };
                let len = unsafe { RD_LEN };
                if off < len {
                    unsafe {
                        RD_OFF = off + 8;
                    }
                    let stage = unsafe { &*(&raw const RD_STAGE) };
                    let mut b = [0u8; 8];
                    b.copy_from_slice(&stage[off..off + 8]);
                    u64::from_le_bytes(b)
                } else {
                    D3_OP_DONE
                }
            }
            D3_VFS_CLOSE => {
                let fd = FileDescriptor::new(out[5] as i32);
                let _ = client.close(fd);
                0
            }
            _ => D3_OP_ERR,
        };
        w0 = reply_one(CHILD_CSPACE_SELF_ENDPOINT_SLOT, reply, &mut out);
    }
}

/// SYS_REPLY_RECV: reply `word` to the bound caller and block for the
/// next message — returns the next request's word0, `out` its words.
fn reply_one(ep: u64, word: u64, out: &mut [u64; 16]) -> u64 {
    let ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inlateout("rax") 34u64 => ret, // SYS_REPLY_RECV
            inout("rdi") ep => _,
            inout("rsi") word => _,
            inout("rdx") 0u64 => _,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r14") out.as_mut_ptr() as u64 => _,
            inout("r15") 0u64 => _,
            out("r13") _,    // kernel zeroes r13 on IPC delivery
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    ret
}

/// Rebuild a NUL-terminated name from four received message words.
fn name_from_words(words: &[u64]) -> [u8; 32] {
    let mut name = [0u8; 32];
    for i in 0..4 {
        name[i * 8..i * 8 + 8].copy_from_slice(&words[i].to_le_bytes());
    }
    name
}

// ── Provider chunk protocol over the init-bridge mailbox ─────────────
// The mailbox page (request half at offset 0, reply half at offset 64)
// is pre-mapped at VFS_MBX_CHILD_VADDR; the REQ doorbell paces posts
// (bit 0) and per-chunk consumed acks (bit 1), the RSP doorbell marks
// each reply landing. The init bridge forwards these ops onto the
// provider's door endpoint — spawn_agent children can't drive endpoint
// IPC reliably under the P27 kernel (armed waits never lapse, queued
// sends decay), so this leg rides the wedge-immune latching transport.

const MBX_REQ_POSTED: u64 = 1;
const MBX_REQ_ACKED: u64 = 2;

fn mbx_post(words: &[u64; 8]) {
    unsafe {
        let req = VFS_MBX_CHILD_VADDR as *mut u64;
        for i in 0..8 {
            core::ptr::write_volatile(req.add(i), words[i]);
        }
    }
    signal(CHILD_CSPACE_MBX_REQ_NOTIF_SLOT, MBX_REQ_POSTED);
}

fn mbx_wait_rsp() -> [u64; 8] {
    loop {
        let got = wait(CHILD_CSPACE_MBX_RSP_NOTIF_SLOT);
        if got == u64::MAX {
            yield_now();
            continue;
        }
        if got & 1 != 0 {
            break;
        }
    }
    let mut rsp = [0u64; 8];
    unsafe {
        let rsp_p = (VFS_MBX_CHILD_VADDR + 64) as *const u64;
        for i in 0..8 {
            rsp[i] = core::ptr::read_volatile(rsp_p.add(i));
        }
    }
    rsp
}

fn mbx_call(words: [u64; 8]) -> [u64; 8] {
    mbx_post(&words);
    mbx_wait_rsp()
}

fn provider_read_range(_ep: u64, lba: u64, count: u64, buf: &mut [u8]) -> VfsResult<()> {
    mbx_post(&[D3_OP_LOAD_RANGE, lba, count, 0, 0, 0, 0, 0]);
    loop {
        let rsp = mbx_wait_rsp();
        if rsp[0] == D3_OP_DONE {
            return Ok(());
        }
        if rsp[0] != D3_OP_CHUNK {
            return Err(VfsError::IoError);
        }
        let off = rsp[1] as usize;
        if off > buf.len() {
            return Err(VfsError::IoError);
        }
        // The tail chunk is zero-padded to 6 words on the wire — only
        // the bytes inside the requested range are real.
        let bytes_here = core::cmp::min(D3_CHUNK_BYTES, buf.len() - off);
        for i in 0..bytes_here / 8 {
            let word = rsp[2 + i];
            buf[off + i * 8..off + i * 8 + 8].copy_from_slice(&word.to_le_bytes());
        }
        signal(CHILD_CSPACE_MBX_REQ_NOTIF_SLOT, MBX_REQ_ACKED);
    }
}

fn provider_write_range(_ep: u64, lba: u64, data: &[u8]) -> VfsResult<()> {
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
        let rsp = mbx_call(msg);
        if rsp[0] != D3_OP_ACK {
            return Err(VfsError::IoError);
        }
        off += D3_CHUNK_BYTES;
    }
    let rsp = mbx_call([
        D3_OP_STORE_RANGE,
        lba,
        (data.len() / 512) as u64,
        0,
        0,
        0,
        0,
        0,
    ]);
    if rsp[0] != D3_OP_DONE {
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
            inout("r10") 7u64 => _, // extra words: words[1..8]
            inout("r8") words.as_ptr().add(1) as u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r15") OP_TIMEOUT_US => _,
            out("r13") _, // kernel zeroes r13 on IPC delivery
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
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r15") OP_TIMEOUT_US => _,
            out("r13") _, // kernel zeroes r13 on IPC delivery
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
            inout("rdi") ep => _,
            inout("rsi") 0u64 => _,
            inout("rdx") 0u64 => _,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r14") out.as_mut_ptr() as u64 => _,
            inout("r15") timeout_us => _,
            out("r13") _, // kernel zeroes r13 on IPC delivery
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
