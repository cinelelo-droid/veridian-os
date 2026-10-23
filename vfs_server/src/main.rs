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
    pack_chunk_words, pack_list_record, splice_write_chunk, D3_CHUNK_BYTES, D3_CHUNK_DATA_WORDS,
    D3_OP_CHUNK, D3_OP_DONE, D3_OP_ERR,
    D3_OP_HELLO, D3_OP_LOAD_RANGE, D3_OP_STORE_CHUNK, D3_OP_STORE_RANGE, D3_VFS_CLOSE,
    D3_VFS_APPEND, D3_VFS_COMPACT, D3_VFS_CREATE, D3_VFS_DELETE, D3_VFS_HELLO, D3_VFS_LIST,
    D3_VFS_LIST_ENTRY_BYTES, D3_VFS_OPEN, D3_VFS_READ, D3_VFS_REMOUNT, D3_VFS_RENAME,
    D3_VFS_RENAME_REPLACE, D3_VFS_STAGE_BYTES, D3_VFS_STAT, D3_VFS_SYNC,
    D3_VFS_TRUNCATE, D3_VFS_UNMOUNT, D3_VFS_VSTAT, D3_VFS_WCHUNK, D3_VFS_WRITE,
};
use veridian_vfs_proto::{
    BlockVfsTransport, BufferRef, FileDescriptor, FileMode, FileType, OpenFlags, PathRef,
    ProcessId, VfsClient, VfsError, VfsResult,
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

/// The `blk` provider endpoint — deposited once after the startup
/// lookup. The fn-pointer accessors below read it so the mounted
/// transport's type is fully concrete: a D3_VFS_REMOUNT rebuild must
/// type-unify with the initial mount's transport (distinct closure
/// expressions would each mint their own unnameable type).
static mut PROVIDER_EP: u64 = 0;

/// The mounted transport's concrete type: fn-pointer accessors over
/// [`PROVIDER_EP`].
type Mounted = BlockVfsTransport<
    fn(u64, u64, &mut [u8]) -> VfsResult<()>,
    fn(u64, &[u8]) -> VfsResult<()>,
>;

/// The mounted client (`None` == unmounted). Lives in .bss, not the
/// serve loop's frame: a `VfsClient` is ~3.7 KiB (its fd table alone is
/// 2560 B) and the agents' stacks are 16 KiB, so keeping it plus the
/// read buffer on the stack leaves the deep READ/OPEN inlining no room.
/// Single-threaded serve loop — the borrow taken at the top of each
/// iteration is the only live one (the provider transport hops never
/// re-enter it).
static mut CLIENT: Option<VfsClient<Mounted>> = None;

/// READ staging buffer, off the stack for the same reason.
static mut FILE_BUF: [u8; 2048] = [0; 2048];

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    loop {
        unsafe { asm!("hlt", options(nomem, nostack)) }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    boot();
    serve()
}

/// Boot chain: `blk` lookup → HELLO → first mount → `vfs` registration.
/// Runs in its own frame — `_start` never returns, so anything it kept
/// on the stack would sit dead under the serve loop forever; delegating
/// lets every temporary here die with the return before `serve` runs.
fn boot() {
    print("[VFS] alive\n");

    // 1. Look the block provider up (bounded retry — the driver registers
    //    `blk` only after its whole D1/D2/D3a device-evidence sequence, so
    //    this rendezvous must outlast it; mirrors the client's 512-round
    //    `vfs` lookup bound on the other side).
    let mut provider_ep = u64::MAX;
    for _ in 0..65536 {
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
    unsafe {
        PROVIDER_EP = provider_ep;
    }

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
    //    protocol below is the transport's sector backend). The remount
    //    body builds the first mount too — one construction path, and
    //    its construction temporaries stay out of the serve loop's
    //    frame union.
    if !remount_into(unsafe { &mut *(&raw mut CLIENT) }) {
        print("[VFS] FAIL reason=mount\n");
        park();
    }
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

}

/// The fn-pointer sector accessors: both read [`PROVIDER_EP`] (set once
/// after the lookup, never mutated afterward) and forward to the chunk
/// protocol below. Concrete fn items — not closures — so every
/// [`mount_transport`] product has the same [`Mounted`] type.
fn provider_read(lba: u64, count: u64, buf: &mut [u8]) -> VfsResult<()> {
    provider_read_range(unsafe { PROVIDER_EP }, lba, count, buf)
}

fn provider_write(lba: u64, data: &[u8]) -> VfsResult<()> {
    provider_write_range(unsafe { PROVIDER_EP }, lba, data)
}

/// Build the mounted transport. `BlockVfsTransport::new` re-reads and
/// re-validates sector 0 THROUGH the provider on every call — the
/// D3_VFS_REMOUNT path below uses this same constructor, so a remount
/// is a real device round-trip (a fresh superblock read plus a fresh
/// handle table), never a cached structure.
fn mount_transport() -> VfsResult<Mounted> {
    BlockVfsTransport::new(provider_read, provider_write)
}

/// Rebuild the mounted client into `slot` — the D3_VFS_REMOUNT body.
/// `#[inline(never)]` keeps its ~4 KiB of construction temporaries
/// (the transport probe plus the `VfsClient`) in their own frame
/// instead of the serve loop's unioned one.
#[inline(never)]
fn remount_into(slot: &mut Option<VfsClient<Mounted>>) -> bool {
    match mount_transport() {
        Ok(transport) => {
            *slot = Some(VfsClient::new(ProcessId::new(7), transport));
            true
        }
        Err(_) => false,
    }
}

/// The client-facing loop (SEND+RECV only, the addendum's chunk
/// discipline): OPEN resolves against the mounted transport, READ streams
/// the file bytes back as chunk messages terminated by DONE, CLOSE
/// releases the handle. Responses SEND to the client's HELLO endpoint.
/// The lane-02 persistence ops ride the same discipline: SYNC re-asserts
/// the write-through commit point, UNMOUNT drops the mounted client
/// wholesale (every handle dies with it and the staged write coverage
/// drains), REMOUNT rebuilds it from a fresh superblock probe through
/// the provider, and the navigation ops serve directory enumeration
/// (LIST, a bounded record chunk-stream) and name → metadata probes
/// (STAT, one typed reply word-set — a name miss is a clean ERR, never
/// a hang). The mutation ops mutate the mounted image through the
/// transport's table backends: CREATE mints a writable tail entry
/// (extent zero-filled, superblock persisted through the provider
/// before the mounted table commits) and DELETE compacts the entry
/// away; both answer the STAT-shaped tagged reply on success and a
/// clean ERR on any reject. While unmounted every file op — and SYNC —
/// replies ERR.
fn serve() -> ! {
    let mut out = [0u64; 16];
    loop {
        let w0 = recv_out(CHILD_CSPACE_SELF_ENDPOINT_SLOT, &mut out, 0);
        let target = unsafe { CLIENT_EP };
        let client = unsafe { &mut *(&raw mut CLIENT) };
        match w0 {
            D3_VFS_HELLO => {
                // cap_slots[0] lands at out[13].
                unsafe {
                    CLIENT_EP = out[13];
                }
            }
            D3_VFS_OPEN => {
                let Some(client) = client.as_mut() else {
                    send_one(target, D3_OP_ERR);
                    continue;
                };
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
                    Err(e) => {
                        // Fail-visible: name the reject so a silent
                        // ERR reply can be told apart from a lost reply.
                        print("[VFS] open err=");
                        print_hex(e as i32 as u64);
                        print("\n");
                        send_one(target, D3_OP_ERR);
                    }
                }
            }
            D3_VFS_READ => {
                let Some(client) = client.as_mut() else {
                    send_one(target, D3_OP_ERR);
                    continue;
                };
                let fd = FileDescriptor::new(out[5] as i32);
                let file_buf = unsafe { &mut *(&raw mut FILE_BUF) };
                let len = core::cmp::min(out[6] as usize, file_buf.len());
                let read = client.read(fd, BufferRef::new(file_buf.as_mut_ptr() as u64, len as u32));
                match read {
                    Ok(bytes) => {
                        send_chunked(target, &file_buf[..bytes as usize]);
                    }
                    Err(e) => {
                        print("[VFS] read err=");
                        print_hex(e as i32 as u64);
                        print("\n");
                        send_one(target, D3_OP_ERR);
                    }
                }
            }
            D3_VFS_CLOSE => {
                let Some(client) = client.as_mut() else {
                    send_one(target, D3_OP_ERR);
                    continue;
                };
                let fd = FileDescriptor::new(out[5] as i32);
                let _ = client.close(fd);
                send_one(target, 0);
            }
            D3_VFS_WCHUNK => {
                // Requester→server write stream (the STORE_CHUNK mirror):
                // sequential splice into WRITE_STAGE; a dropped chunk only
                // fails the commit's coverage check — never a response here,
                // the commit carries the verdict. While unmounted the chunk
                // drops like an out-of-order one: staging only exists under
                // a live mount, so nothing staged out-of-mount can satisfy a
                // later commit's coverage.
                if client.is_some() {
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
            }
            D3_VFS_WRITE => {
                let Some(client) = client.as_mut() else {
                    send_one(target, D3_OP_ERR);
                    continue;
                };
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
            D3_VFS_SYNC => {
                // The stack is write-through: a D3_VFS_WRITE commit only
                // answers DONE after the provider's STORE_RANGE landed on
                // the device, so there is no cache to drain — DONE
                // re-asserts that commit-point invariant. Unmounted still
                // replies ERR (the op names a filesystem, not a stage).
                send_one(
                    target,
                    if client.is_some() { D3_OP_DONE } else { D3_OP_ERR },
                );
            }
            D3_VFS_UNMOUNT => {
                if client.is_some() {
                    // Drop client + transport in one step: every open
                    // handle dies with the fd table, and the staged write
                    // coverage drains so a stream killed mid-flight can
                    // never leak into the next mount.
                    *client = None;
                    unsafe {
                        WRITE_STAGED = 0;
                    }
                    print("[D3] vfs server: unmount ok\n");
                    send_one(target, D3_OP_DONE);
                } else {
                    send_one(target, D3_OP_ERR);
                }
            }
            D3_VFS_REMOUNT => {
                if client.is_some() {
                    // Refuse to remount over a live mount — silently
                    // orphaning handles would hide the state transition
                    // this op exists to evidence.
                    send_one(target, D3_OP_ERR);
                } else if remount_into(client) {
                    print("[D3] vfs server: remount ok\n");
                    send_one(target, D3_OP_DONE);
                } else {
                    print("[VFS] FAIL reason=remount\n");
                    send_one(target, D3_OP_ERR);
                }
            }
            D3_VFS_LIST => {
                // Directory enumeration: serialize the mounted entry
                // table into FILE_BUF as fixed D3_VFS_LIST_ENTRY_BYTES
                // records, then stream it back on the READ reply
                // discipline (chunk messages + DONE) — a bounded
                // payload (≤ 6 × 80 = 480 B) that mints no handle.
                // Unmounted fails closed.
                let Some(client) = client.as_ref() else {
                    send_one(target, D3_OP_ERR);
                    continue;
                };
                let file_buf = unsafe { &mut *(&raw mut FILE_BUF) };
                let mut off = 0usize;
                let listed = client.transport().for_each_entry(|name, byte_len| {
                    if off + D3_VFS_LIST_ENTRY_BYTES <= file_buf.len()
                        && pack_list_record(
                            &mut file_buf[off..off + D3_VFS_LIST_ENTRY_BYTES],
                            name,
                            byte_len,
                        )
                    {
                        off += D3_VFS_LIST_ENTRY_BYTES;
                    }
                });
                print("[D3] vfs server: list entries=");
                print_hex(listed as u64);
                print("\n");
                send_chunked(target, &file_buf[..off]);
            }
            D3_VFS_STAT => {
                // Name → metadata probe: resolve directly against the
                // mounted entry table (no handle is minted — a stat can
                // never exhaust the table). A miss is a clean ERR word,
                // never a hang; an OK reply is one 8-word message
                // [D3_VFS_STAT, exists, byte_len, file_type, writable,
                // 0,0,0] — the echoed op tags it, so payload values can
                // never alias ERR/DONE.
                let Some(client) = client.as_ref() else {
                    send_one(target, D3_OP_ERR);
                    continue;
                };
                let name = name_from_words(&out[5..9]);
                let name_len = name.iter().position(|&byte| byte == 0).unwrap_or(32);
                match client.transport().stat_name_full(&name[..name_len]) {
                    Some((byte_len, writable, open_handles)) => {
                        let reply = [
                            D3_VFS_STAT,
                            1, // exists
                            byte_len,
                            FileType::File.raw() as u64,
                            writable as u64,
                            open_handles,
                            0,
                            0,
                        ];
                        let _ = send_words(target, &reply);
                    }
                    None => {
                        print("[VFS] stat miss\n");
                        send_one(target, D3_OP_ERR);
                    }
                }
            }
            D3_VFS_VSTAT => {
                // Volume metadata probe (`df`/`vfsfree`): one tagged
                // reply carrying the mounted layout's honest bookkeeping
                // — entry count, the tail allocation high-water, summed
                // file bytes, the superblock's recorded device extent
                // (0 = pre-extension image, reported verbatim so the
                // caller prints "capacity unknown" instead of a
                // fabricated bound), and the live handle count. No
                // handle is minted and no stream runs.
                let Some(client) = client.as_ref() else {
                    send_one(target, D3_OP_ERR);
                    continue;
                };
                let (entry_count, tail_lba, file_bytes, total_sectors, open_handles) =
                    client.transport().volume_stat();
                let reply = [
                    D3_VFS_VSTAT,
                    entry_count,
                    tail_lba,
                    file_bytes,
                    total_sectors,
                    open_handles,
                    0,
                    0,
                ];
                let _ = send_words(target, &reply);
            }
            D3_VFS_CREATE => {
                // words [op, name0..3, byte_len]: mint a fresh writable
                // entry at the next free tail extent — the transport
                // zero-fills the extent and persists the rebuilt
                // superblock through the provider before the mounted
                // table commits. The tagged reply reports the minted
                // entry on the STAT field shape; every reject — bad or
                // duplicate name, full table, out-of-bound length, a
                // device write failure — is a clean ERR. Words 5..9 are
                // gated on the received length (the OPEN flags-word
                // convention): a short request never decodes stale
                // words.
                let Some(client) = client.as_mut() else {
                    send_one(target, D3_OP_ERR);
                    continue;
                };
                if out[2] < 6 {
                    send_one(target, D3_OP_ERR);
                    continue;
                }
                let name = name_from_words(&out[5..9]);
                let name_len = name.iter().position(|&byte| byte == 0).unwrap_or(32);
                let byte_len = out[9];
                match client
                    .transport_mut()
                    .create_entry(&name[..name_len], byte_len)
                {
                    Ok(()) => {
                        print("[D3] vfs server: create ok\n");
                        let reply = [
                            D3_VFS_CREATE,
                            1, // created
                            byte_len,
                            FileType::File.raw() as u64,
                            1, // writable — create implies write intent
                            0,
                            0,
                            0,
                        ];
                        let _ = send_words(target, &reply);
                    }
                    Err(e) => {
                        print("[VFS] create err=");
                        print_hex(e as i32 as u64);
                        print("\n");
                        send_one(target, D3_OP_ERR);
                    }
                }
            }
            D3_VFS_DELETE => {
                // words [op, name0..3]: remove the named entry — the
                // table compacts in superblock order, the mask
                // re-derives inside the rebuilt superblock, and the
                // candidate persists through the provider before the
                // mounted table commits. The tagged reply reports the
                // removed entry's former attributes; a miss, a busy
                // victim (a live handle would alias a shifted entry),
                // a bad name, or a device write failure is a clean ERR.
                let Some(client) = client.as_mut() else {
                    send_one(target, D3_OP_ERR);
                    continue;
                };
                if out[2] < 5 {
                    send_one(target, D3_OP_ERR);
                    continue;
                }
                let name = name_from_words(&out[5..9]);
                let name_len = name.iter().position(|&byte| byte == 0).unwrap_or(32);
                match client.transport_mut().delete_entry(&name[..name_len]) {
                    Ok((byte_len, writable)) => {
                        print("[D3] vfs server: delete ok\n");
                        let reply = [
                            D3_VFS_DELETE,
                            1, // removed
                            byte_len,
                            FileType::File.raw() as u64,
                            writable as u64,
                            0,
                            0,
                            0,
                        ];
                        let _ = send_words(target, &reply);
                    }
                    Err(e) => {
                        print("[VFS] delete err=");
                        print_hex(e as i32 as u64);
                        print("\n");
                        send_one(target, D3_OP_ERR);
                    }
                }
            }
            D3_VFS_APPEND => {
                // words [op, name0..3, len]: the COMMIT of an append
                // stream — the requester already staged the payload
                // through D3_VFS_WCHUNK exactly like a write stream; the
                // transport's append_entry backend GROWS the named
                // entry's declared byte_len by len and lands the staged
                // bytes at the old end (VRD1FS length mutation is a
                // table op, never a handle-offset trick). The candidate
                // superblock persists through the provider before the
                // mounted table commits — the CREATE ordering. The
                // tagged reply reports the GROWN entry on the STAT
                // field shape; every reject — name miss, read-only
                // entry, coverage break, intersecting extent, the
                // file-bound or a recorded device-extent overrun, a
                // device write failure — is a clean ERR. Words 5..9
                // are gated on the received length (the OPEN/CREATE
                // word convention).
                let Some(client) = client.as_mut() else {
                    send_one(target, D3_OP_ERR);
                    continue;
                };
                if out[2] < 6 {
                    send_one(target, D3_OP_ERR);
                    continue;
                }
                let name = name_from_words(&out[5..9]);
                let name_len = name.iter().position(|&byte| byte == 0).unwrap_or(32);
                let len = out[9] as usize;
                let staged = unsafe { WRITE_STAGED };
                let result = if len <= D3_VFS_STAGE_BYTES && len <= staged {
                    let stage = unsafe { &*(&raw const WRITE_STAGE) };
                    client
                        .transport_mut()
                        .append_entry(&name[..name_len], &stage[..len])
                } else {
                    Err(VfsError::InvalidInput)
                };
                // The stage belongs to the stream that committed — a
                // refused append never leaves coverage for a later one.
                unsafe {
                    WRITE_STAGED = 0;
                }
                match result {
                    Ok(new_len) => {
                        print("[D3] vfs server: append ok\n");
                        let reply = [
                            D3_VFS_APPEND,
                            1, // appended
                            new_len,
                            FileType::File.raw() as u64,
                            1, // writable — a refused grow never lands here
                            0,
                            0,
                            0,
                        ];
                        let _ = send_words(target, &reply);
                    }
                    Err(e) => {
                        print("[VFS] append err=");
                        print_hex(e as i32 as u64);
                        print("\n");
                        send_one(target, D3_OP_ERR);
                    }
                }
            }
            D3_VFS_RENAME => {
                // words [op, src_name0..3, len]: the COMMIT of a rename
                // request — the requester already staged the raw
                // destination name through D3_VFS_WCHUNK (one chunk
                // carries it whole); len is bounded by the 32-byte
                // ServiceName bound — a longer commit would mint a
                // name no name-addressed op could ever reach again; the transport's
                // rename_entry backend rewrites the entry's inline
                // name field in the candidate superblock and persists
                // it through the provider before the mounted table
                // commits — the APPEND ordering, and like append a
                // table-level op, never a handle op (the slot index is
                // stable so live handles stay valid). The tagged reply
                // reports the RENAMED entry on the STAT field shape;
                // every reject — source-name miss, destination already
                // present, bad destination bytes, coverage break, a
                // device write failure — is a clean ERR. Words 5..9
                // are gated on the received length (the CREATE/APPEND
                // convention).
                let Some(client) = client.as_mut() else {
                    send_one(target, D3_OP_ERR);
                    continue;
                };
                if out[2] < 6 {
                    send_one(target, D3_OP_ERR);
                    continue;
                }
                let old_name = name_from_words(&out[5..9]);
                let old_len = old_name
                    .iter()
                    .position(|&byte| byte == 0)
                    .unwrap_or(32);
                let len = out[9] as usize;
                // Optional REPLACE flag at message word6 (out[10]) —
                // gated on the received length like the OPEN flags
                // word: a 6-word request is the pre-extension rename
                // that refuses every existing destination.
                let replace =
                    out[2] >= 7 && out[10] & D3_VFS_RENAME_REPLACE != 0;
                let staged = unsafe { WRITE_STAGED };
                let result = if len > 0 && len <= D3_CHUNK_BYTES && len <= staged {
                    let stage = unsafe { &*(&raw const WRITE_STAGE) };
                    if replace {
                        client
                            .transport_mut()
                            .rename_entry_over(&old_name[..old_len], &stage[..len])
                    } else {
                        client
                            .transport_mut()
                            .rename_entry(&old_name[..old_len], &stage[..len])
                    }
                } else {
                    Err(VfsError::InvalidInput)
                };
                // The stage belongs to the stream that committed — a
                // refused rename never leaves coverage for a later one.
                unsafe {
                    WRITE_STAGED = 0;
                }
                match result {
                    Ok((byte_len, writable)) => {
                        print("[D3] vfs server: rename ok\n");
                        let reply = [
                            D3_VFS_RENAME,
                            1, // renamed
                            byte_len,
                            FileType::File.raw() as u64,
                            writable as u64,
                            0,
                            0,
                            0,
                        ];
                        let _ = send_words(target, &reply);
                    }
                    Err(e) => {
                        print("[VFS] rename err=");
                        print_hex(e as i32 as u64);
                        print("\n");
                        send_one(target, D3_OP_ERR);
                    }
                }
            }
            D3_VFS_TRUNCATE => {
                // words [op, name0..3, len]: the COMMIT of a rewrite
                // stream — the requester already staged the entry's
                // WHOLE new content through D3_VFS_WCHUNK exactly like
                // an append stream; the transport's rewrite_entry
                // backend resizes the candidate table's byte_len to
                // len (shrink releases tail sectors into the
                // free-map-less abandonment every mutation already
                // produces; grow passes the append intersection/
                // device-extent gates and zero-fills the newly
                // claimed sectors first), persists the superblock
                // through the provider BEFORE the mounted table
                // commits — the shrink-first ordering — then lands
                // the staged bytes at offset 0 through the WRITE
                // path's span writer. The tagged reply reports the
                // RESIZED entry on the STAT field shape; every reject
                // — name miss, read-only entry, coverage break, the
                // file-bound, an extent collision or device-extent
                // overrun on a grow, a device write failure — is a
                // clean ERR. len 0 is a real truncate-to-empty.
                // Words 5..9 are gated on the received length (the
                // CREATE/APPEND word convention).
                let Some(client) = client.as_mut() else {
                    send_one(target, D3_OP_ERR);
                    continue;
                };
                if out[2] < 6 {
                    send_one(target, D3_OP_ERR);
                    continue;
                }
                let name = name_from_words(&out[5..9]);
                let name_len = name.iter().position(|&byte| byte == 0).unwrap_or(32);
                let len = out[9] as usize;
                let staged = unsafe { WRITE_STAGED };
                let result = if len <= D3_VFS_STAGE_BYTES && len <= staged {
                    let stage = unsafe { &*(&raw const WRITE_STAGE) };
                    client
                        .transport_mut()
                        .rewrite_entry(&name[..name_len], &stage[..len])
                } else {
                    Err(VfsError::InvalidInput)
                };
                // The stage belongs to the stream that committed — a
                // refused rewrite never leaves coverage for a later
                // one.
                unsafe {
                    WRITE_STAGED = 0;
                }
                match result {
                    Ok(new_len) => {
                        print("[D3] vfs server: rewrite ok\n");
                        let reply = [
                            D3_VFS_TRUNCATE,
                            1, // rewritten
                            new_len,
                            FileType::File.raw() as u64,
                            1, // writable — a refused rewrite never lands here
                            0,
                            0,
                            0,
                        ];
                        let _ = send_words(target, &reply);
                    }
                    Err(e) => {
                        print("[VFS] rewrite err=");
                        print_hex(e as i32 as u64);
                        print("\n");
                        send_one(target, D3_OP_ERR);
                    }
                }
            }
            D3_VFS_COMPACT => {
                // words [op]: the reclaim op. The fixed layout carries
                // no free-space map — delete's vacated extents,
                // rename-over's victim, a rewrite-shrink's released
                // tail sectors all stay abandoned inside the high-
                // water — and the superblock's 8 reserved bytes could
                // never hold a real bitmap (a 16 Ki-sector device
                // needs 2 KiB of map plus a two-sector atomic commit
                // the ordering cannot express). So the transport's
                // compact_layout repacks every live extent
                // contiguously from LBA 1 through the free tail as
                // bounce space, persisting a self-consistent candidate
                // superblock at each step (the candidate-persist-first
                // ordering carried to a multi-sector move): every
                // crash lands on a complete layout — old, bounce, or
                // final — and a mid-pass device failure leaves device
                // and mounted table agreed (the op is re-runnable).
                // The high-water then re-derives from the packed
                // table: the reclaimed span rejoins the allocatable
                // pool and VSTAT's tail accounting reflects it. The
                // tagged reply reports (new_tail, reclaimed,
                // entry_count); every reject — the bounce cannot fit
                // the recorded device extent, a device failure — is a
                // clean ERR, and unmounted fails closed.
                let Some(client) = client.as_mut() else {
                    send_one(target, D3_OP_ERR);
                    continue;
                };
                match client.transport_mut().compact_layout() {
                    Ok((new_tail, reclaimed)) => {
                        print("[D3] vfs server: compact ok\n");
                        let entry_count = client.transport().volume_stat().0;
                        let reply = [
                            D3_VFS_COMPACT,
                            1, // compacted
                            new_tail,
                            reclaimed,
                            entry_count,
                            0,
                            0,
                            0,
                        ];
                        let _ = send_words(target, &reply);
                    }
                    Err(e) => {
                        print("[VFS] compact err=");
                        print_hex(e as i32 as u64);
                        print("\n");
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
        if w0 != D3_OP_CHUNK || w0 >= u64::MAX - 2 || out[2] != 8 {
            if w0 >= u64::MAX - 2 {
                print("[VFS] range recv timeout\n");
            } else {
                print("[VFS] range bad op=");
                print_hex(w0);
                print("\n");
            }
            return Err(VfsError::IoError);
        }
        receiver.push(out[5], &out[6..12]).map_err(|_| VfsError::IoError)?;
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
        // pack_chunk_words bounds the tail: 512 % 48 = 32, so the last
        // chunk of every sector write carries 4 words + zero pad — the
        // unguarded copy this replaces panicked on data[len..len+8].
        let end = core::cmp::min(off + D3_CHUNK_BYTES, data.len());
        msg[2..8].copy_from_slice(&pack_chunk_words(&data[off..end]));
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
        // Partial tail words must carry their real bytes (zero-padded) —
        // a whole-words-only copy silently zeroes the last len%8 bytes of
        // an arbitrary-length file read.
        let end = core::cmp::min(off + D3_CHUNK_BYTES, data.len());
        msg[2..8].copy_from_slice(&pack_chunk_words(&data[off..end]));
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
/// Returns the received word0 (rax); IPC errors ride the top of the u64
/// range — MAX (generic), MAX-1 (SYS_ERR_IPC_TIMEOUT), MAX-2 (copyout).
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
