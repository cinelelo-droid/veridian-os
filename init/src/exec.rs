//! Runtime exec service — makes the interactive shell's `run <prog>`
//! spawn real processes: an init-resident managed thread answers
//! SYS_CALLs on a dedicated endpoint, resolves `<prog>.elf` in the
//! staged initramfs archive, and builds the child VSpace/CSpace/TCB
//! through the same canonical-bounds loader path the boot-time agent
//! spawns use (`elfplan::ElfImage::parse` + `loader::map_elf_image`).
//!
//! Process-construction vocabulary (all pre-existing kernel verbs —
//! the survey found the full set already exposed, no new arms):
//! `SYS_RETYPE` (CNode/TCB/Frame/Endpoint) → `SYS_VSPACE_CREATE` →
//! `SYS_FRAME_MAP` scratch-staging + `SYS_VSPACE_MAP_FRAME` per
//! `PT_LOAD` page → `SYS_CNODE_MINT` child-cap injection →
//! `SYS_TCB_CREATE`/`SYS_TCB_CONFIGURE`/`SYS_TCB_SET_PRIORITY`/
//! `SYS_TCB_START`. IPC: `SYS_RECV`/`SYS_REPLY_RECV` server side,
//! `SYS_CALL` client side (see `execproto.rs` for the wire contract).
//!
//! Fail-closed rules:
//! - protocol deviation (label/cmd/length) → `EXEC_ERR_PROTOCOL`, the
//!   server still replies and stays armed;
//! - name rejected by `execproto::validate_program_name` →
//!   `EXEC_ERR_BAD_NAME` (shell-side pre-validates too, but the server
//!   is the authority — the IPC boundary is the trust edge);
//! - ELF rejected by `ElfImage::parse` → `EXEC_ERR_BAD_ELF`, before a
//!   single frame is retyped (same up-front contract as boot spawns);
//! - image+stack larger than the per-child frame window →
//!   `EXEC_ERR_TOO_BIG`, computed BEFORE any retype;
//! - all `EXEC_BANK_SLOTS` windows consumed → `EXEC_ERR_BANK_FULL`
//!   (there is no exit-notification verb, so a used window is retained
//!   for the life of the boot — never silently reused);
//! - any failed syscall mid-spawn → error reply; init never parks.

use crate::execproto::*;
use crate::loader;
use crate::runtime::*;
use crate::tar::TarArchive;
use core::sync::atomic::{AtomicU64, Ordering};
use libveridian::types::{MessageRegisters, RecvOutput};

// -- Root-CNode slots owned by the exec service -------------------------
// 142..147 sit in the audited gap between REG_DOOMED_TCB_SLOT (141) and
// CPTR_PAGER_ENDPOINT (170): nothing else retypes there.
/// Exec service endpoint — minted into the shell's CSpace at slot 12.
pub const CPTR_EXEC_ENDPOINT: u64 = 142;
/// Exec server thread's own TCB cap (init root CSpace).
pub const CPTR_EXEC_SRV_TCB: u64 = 143;
/// First of four frame slots holding the exec server's private stack.
pub const EXEC_SRV_STACK_SLOT: u64 = 144;
/// Exec server stack window in init's VSpace — above the test-frame
/// scratch range (0x6100_*) and below SCRATCH_VADDR (0x7000_0000_0000);
/// four pages, never aliased by any other mapping.
pub const EXEC_SRV_STACK_VA: u64 = 0x0000_6B00_0000_0000;
pub const EXEC_SRV_STACK_PAGES: u64 = 4;
/// `user_arg0` tag for the exec server thread (role marker, not decoded).
pub const EXEC_SRV_ARG0: u64 = 0xE5EC_0000;
/// Reply label — echoes the request label family, distinct word.
pub const EXEC_RESP_LABEL: u64 = 0xE5EC_0000_0000_0002;
/// Shell-side slot that receives the endpoint mint (radix-6 child CSpace:
/// 0 = self root, 10 = wait notification, 11 = console notification).
pub const SHELL_CSPACE_EXEC_SLOT: u64 = 12;

// -- Initramfs stash ------------------------------------------------------
// `_start` receives the archive pointer by value; the exec server answers
// lookups long after that stack frame is gone, so the address range is
// promoted into atomics. The archive bytes are kernel-mapped initramfs —
// valid for the life of init's VSpace.
static INITRAMFS_PTR: AtomicU64 = AtomicU64::new(0);
static INITRAMFS_SIZE: AtomicU64 = AtomicU64::new(0);

/// Called once from `_start` before the archive is consumed by the
/// boot-time spawn sequence.
pub fn stash_initramfs(ptr: *const u8, size: usize) {
    INITRAMFS_PTR.store(ptr as u64, Ordering::Release);
    INITRAMFS_SIZE.store(size as u64, Ordering::Release);
}

fn initramfs() -> Option<(*const u8, usize)> {
    let ptr = INITRAMFS_PTR.load(Ordering::Acquire);
    let size = INITRAMFS_SIZE.load(Ordering::Acquire) as usize;
    if ptr == 0 || size == 0 {
        None
    } else {
        Some((ptr as *const u8, size))
    }
}

/// Next exec-bank window to claim. Only the exec server mutates it;
/// monotonic, never recycled (retained-cap model — see module docs).
static EXEC_BANK_NEXT: AtomicU64 = AtomicU64::new(0);

/// A successfully spawned exec child — the cap coordinates init retains
/// (the child's own copies were minted into its CSpace). The slot fields
/// are the reclaim audit surface; `tid` is the reply payload today.
#[allow(dead_code)]
pub struct SpawnedChild {
    pub bank: u64,
    pub tcb_slot: u64,
    pub cnode_slot: u64,
    pub tid: u64,
}

/// Spawn a fully parsed-bytes ELF image as a new ring-3 process.
/// Returns the retained cap coordinates + child TID, or a wire-level
/// `EXEC_ERR_*` code on any failure (fail-closed, never parks init).
pub fn exec_elf(elf_data: &[u8]) -> Result<SpawnedChild, u64> {
    let image = crate::elfplan::ElfImage::parse(elf_data, loader::USER_SPACE_LIMIT)
        .map_err(|_| EXEC_ERR_BAD_ELF)?;

    // Preflight the frame budget BEFORE claiming a window or retyping
    // anything: an oversized image fails closed with zero side effects.
    let need_pages = exec_required_pages(image.load_segments().map(|seg| seg.page_count()));
    if need_pages > exec_frame_budget() {
        return Err(EXEC_ERR_TOO_BIG);
    }

    // Claim a bank window — only after the image is known to fit.
    let bank = EXEC_BANK_NEXT.fetch_add(1, Ordering::Relaxed);
    if bank >= EXEC_BANK_SLOTS {
        return Err(EXEC_ERR_BANK_FULL);
    }
    let base = exec_bank_slot_base(bank);
    let cnode_slot = base + EXEC_OFF_CNODE;
    let tcb_slot = base + EXEC_OFF_TCB;
    let endpoint_slot = base + EXEC_OFF_ENDPOINT;
    let scratch_slot = base + EXEC_OFF_SCRATCH;

    let vspace_phys = vspace_create();
    if vspace_phys == u64::MAX {
        return Err(EXEC_ERR_RESOURCE);
    }
    // 64-slot child CSpace — the standard non-registry capability set
    // fits in its first 4 slots (self TCB, registry, scratch, endpoint).
    if retype_cnode_into(cnode_slot, 6) == u64::MAX {
        return Err(EXEC_ERR_RESOURCE);
    }
    if retype_tcb(tcb_slot) == u64::MAX {
        return Err(EXEC_ERR_RESOURCE);
    }
    if retype_endpoint(endpoint_slot) == u64::MAX {
        return Err(EXEC_ERR_RESOURCE);
    }
    if retype_frame_4k_into(scratch_slot) == u64::MAX {
        return Err(EXEC_ERR_RESOURCE);
    }

    // Standard child capability set — same rights shape as `spawn_agent`
    // (ADR-0005 least-privilege): self TCB at WRITE, registry endpoint at
    // WRITE, own endpoint RW|GRANT, scratch frame full-rights.
    if cnode_mint(
        tcb_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_SELF_SLOT,
        libveridian::types::CapRights::WRITE.0,
        0,
    ) == u64::MAX
    {
        return Err(EXEC_ERR_RESOURCE);
    }
    if cnode_mint(
        CPTR_REGISTRY_ENDPOINT,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_REGISTRY_SLOT,
        libveridian::types::CapRights::WRITE.0,
        0,
    ) == u64::MAX
    {
        return Err(EXEC_ERR_RESOURCE);
    }
    if cnode_mint(
        endpoint_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_SELF_ENDPOINT_SLOT,
        libveridian::types::CapRights::RW.0 | libveridian::types::CapRights::GRANT.0,
        0,
    ) == u64::MAX
    {
        return Err(EXEC_ERR_RESOURCE);
    }
    // Scratch frame: RW|GRANT|REVOKE — same set `spawn_agent` grants
    // (REVOKE is required for cross-CSpace Frame transfers; the mint arm
    // rejects rights bits outside CapRights::ALL since sec-lane15, so
    // the former 0xFFFF_FFFF idiom would fail closed here).
    if cnode_mint(
        scratch_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_SCRATCH_FRAME_SLOT,
        libveridian::types::CapRights::RW.0
            | libveridian::types::CapRights::GRANT.0
            | libveridian::types::CapRights::REVOKE.0,
        0,
    ) == u64::MAX
    {
        return Err(EXEC_ERR_RESOURCE);
    }

    // Map every validated PT_LOAD page (staging through SCRATCH_VADDR),
    // then the four-page stack — bounded by the preflight.
    let mut frame_cur = base + EXEC_OFF_FRAME_BASE;
    loader::map_elf_image(&image, vspace_phys, &mut frame_cur).map_err(|_| EXEC_ERR_MAP)?;

    let stack_start = EXEC_STACK_TOP - EXEC_STACK_PAGES * 4096;
    for p in 0..EXEC_STACK_PAGES {
        if retype_frame_4k_into(frame_cur) == u64::MAX {
            return Err(EXEC_ERR_RESOURCE);
        }
        if vspace_map_frame(
            frame_cur,
            vspace_phys,
            stack_start + p * 4096,
            veridian_shared::syscall_abi::FRAME_MAP_WRITE,
        ) == u64::MAX
        {
            return Err(EXEC_ERR_MAP);
        }
        frame_cur += 1;
    }

    let tid = tcb_create(tcb_slot, EXEC_SRV_ARG0 + bank);
    if tid == u64::MAX {
        return Err(EXEC_ERR_THREAD);
    }
    if tcb_configure(tcb_slot, image.entry(), EXEC_STACK_TOP, vspace_phys, cnode_slot)
        == u64::MAX
    {
        return Err(EXEC_ERR_THREAD);
    }
    if tcb_set_priority(tcb_slot, 128) == u64::MAX {
        return Err(EXEC_ERR_THREAD);
    }
    if tcb_start(tcb_slot) == u64::MAX {
        return Err(EXEC_ERR_THREAD);
    }

    Ok(SpawnedChild {
        bank,
        tcb_slot,
        cnode_slot,
        tid,
    })
}

/// `run <name>` end-to-end: initramfs lookup + spawn.
pub fn exec_name(name: &[u8]) -> Result<SpawnedChild, u64> {
    validate_program_name(name)?;
    let (ptr, size) = initramfs().ok_or(EXEC_ERR_NO_INITRAMFS)?;
    let mut fname = [0u8; EXEC_FILENAME_CAP];
    let fname_len = build_filename(name, &mut fname).ok_or(EXEC_ERR_BAD_NAME)?;
    let fname_str = core::str::from_utf8(&fname[..fname_len]).map_err(|_| EXEC_ERR_BAD_NAME)?;
    let archive = TarArchive::new(ptr, size);
    let elf_data = archive.find_file(fname_str).ok_or(EXEC_ERR_NOT_FOUND)?;
    exec_elf(elf_data)
}

// -- Tiny single-print line builder ---------------------------------------
// The serial gate is line-oriented; a multi-print line can interleave
// with another thread's output and split a marker. Every exec marker is
// composed into one stack buffer and emitted with a single SYS_PRINT.

fn append(out: &mut [u8], mut n: usize, part: &[u8]) -> usize {
    for &b in part {
        if n < out.len() {
            out[n] = b;
            n += 1;
        }
    }
    n
}

fn push_u64_dec(out: &mut [u8], mut n: usize, mut val: u64) -> usize {
    let mut digits = [0u8; 20];
    let mut d = 20usize;
    if val == 0 {
        d -= 1;
        digits[d] = b'0';
    }
    while val > 0 {
        d -= 1;
        digits[d] = b'0' + (val % 10) as u8;
        val /= 10;
    }
    while d < 20 && n < out.len() {
        out[n] = digits[d];
        n += 1;
        d += 1;
    }
    n
}

fn exec_report(name: &[u8], ok: bool, code_or_tid: u64) {
    let mut line = [0u8; 128];
    let mut n = append(&mut line, 0, b"[exec] run '");
    n = append(&mut line, n, name);
    n = append(&mut line, n, b"': ");
    n = append(
        &mut line,
        n,
        if ok {
            b"spawned tid=".as_slice()
        } else {
            b"error code=".as_slice()
        },
    );
    n = push_u64_dec(&mut line, n, code_or_tid);
    n = append(&mut line, n, b"\n");
    if let Ok(s) = core::str::from_utf8(&line[..n]) {
        print(s);
    }
}

/// The managed-thread entry: receive one request, answer it, re-arm.
/// Runs inside init's VSpace/CSpace on its own provisioned stack.
fn exec_server_entry() -> ! {
    print("[exec] server online\n");
    let mut out = RecvOutput::new();
    let mut word = libveridian::syscalls::ipc_receive(CPTR_EXEC_ENDPOINT, &mut out);
    loop {
        if word == u64::MAX {
            word = libveridian::syscalls::ipc_receive(CPTR_EXEC_ENDPOINT, &mut out);
            continue;
        }
        let status = handle_exec_request(&out);
        let reply = MessageRegisters::one_word(status, EXEC_RESP_LABEL);
        word = libveridian::syscalls::ipc_reply_recv(CPTR_EXEC_ENDPOINT, &reply, &mut out, 0);
    }
}

/// Decode one request, dispatch, and return the reply word0.
fn handle_exec_request(out: &RecvOutput) -> u64 {
    if out.label != EXEC_REQ_LABEL {
        return reply_err(EXEC_ERR_PROTOCOL);
    }
    let mut name_buf = [0u8; EXEC_NAME_WORDS * 8];
    let name = match unpack_name_words(&out.words, out.length, &mut name_buf) {
        Ok(n) => n,
        Err(code) => {
            exec_report(b"?", false, code);
            return reply_err(code);
        }
    };
    // Owned copy: the next unpack overwrites `name_buf`.
    let mut owned = [0u8; EXEC_MAX_NAME];
    owned[..name.len()].copy_from_slice(name);
    match exec_name(name) {
        Ok(child) => {
            exec_report(&owned[..name.len()], true, child.tid);
            reply_ok(child.tid)
        }
        Err(code) => {
            exec_report(&owned[..name.len()], false, code);
            reply_err(code)
        }
    }
}

/// Create the exec endpoint + spawn the exec server thread. Runs on
/// init-tx inside `sender_loop` BEFORE `validate_console_and_shell` —
/// the endpoint must exist when the shell's CSpace is provisioned so the
/// slot-12 mint lands.
pub fn setup_exec_service() -> bool {
    if retype_endpoint(CPTR_EXEC_ENDPOINT) == u64::MAX {
        print("[exec] endpoint retype failed\n");
        return false;
    }
    // Private 4-page stack mapped into init's own VSpace — the
    // auto-provisioned one-page stack is sized for trivial managed
    // threads; the exec path (tar scan + ELF parse + per-page maps) gets
    // real headroom plus an implicit guard below the window.
    for p in 0..EXEC_SRV_STACK_PAGES {
        let slot = EXEC_SRV_STACK_SLOT + p;
        if retype_frame_4k_into(slot) == u64::MAX {
            print("[exec] server stack frame retype failed\n");
            return false;
        }
        if frame_map(
            slot,
            EXEC_SRV_STACK_VA + p * 4096,
            veridian_shared::syscall_abi::FRAME_MAP_WRITE,
        ) == u64::MAX
        {
            print("[exec] server stack map failed\n");
            return false;
        }
    }
    if retype_tcb(CPTR_EXEC_SRV_TCB) == u64::MAX {
        print("[exec] server TCB retype failed\n");
        return false;
    }
    if tcb_create(CPTR_EXEC_SRV_TCB, EXEC_SRV_ARG0) == u64::MAX {
        print("[exec] server TCB create failed\n");
        return false;
    }
    if tcb_configure(
        CPTR_EXEC_SRV_TCB,
        exec_server_entry as *const () as u64,
        EXEC_SRV_STACK_VA + EXEC_SRV_STACK_PAGES * 4096,
        0, // keep target VSpace (init's own)
        0, // keep target CSpace (init's own)
    ) == u64::MAX
    {
        print("[exec] server TCB configure failed\n");
        return false;
    }
    if tcb_set_priority(CPTR_EXEC_SRV_TCB, 128) == u64::MAX {
        print("[exec] server TCB priority failed\n");
        return false;
    }
    if tcb_start(CPTR_EXEC_SRV_TCB) == u64::MAX {
        print("[exec] server TCB start failed\n");
        return false;
    }
    true
}
