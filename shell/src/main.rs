//! `shell.elf` - the Track U.4 native shell service domain (R-U-4,
//! ARCH-DECISION-5). A claims-free `DRIVER_DOMAINS` service entry on
//! `userland_rt`: it registers `shell`, binds the `console` door's
//! single requester epoch (HELLO … CLOSE, the A-31-BLK discipline the
//! contract names), and drives the line discipline over CONSOLE
//! READ/WRITE - the in-init fb+PS/2 shell stays the display-profile
//! fixture; this ELF is the serial-reachable surface.
//!
//! The wire walks, all reply-bound `SYS_CALL` legs on looked-up doors:
//!   * `console` - CONSOLE v1 (0x60..0x68): the epoch HELLO retries on
//!     `busy` until the in-domain evidence client's poll leg CLOSES;
//!     WRITE chunks ≤48 bytes carry the prompt and every command
//!     reply; READ byte-or-none feeds the line editor. The rx worker
//!     already echoes each typed byte on the wire - the shell never
//!     re-echoes (a second echo would double-print), it only writes
//!     the `\x08 \x08` erase on backspace.
//!   * `vfs` - D3_VFS (0x40..0x43): `cat`/`ls`/`mounts` open a fresh
//!     epoch per command (HELLO → ops → `D3_VFS_CLOSE` fd →
//!     `D3_OP_CLOSE` epoch → revoke the deposited door slot). The
//!     epoch release is what makes the shell a sequential requester
//!     behind `assistant`'s boot-time staging leg.
//!   * `assistant` - ASSIST v1 (0x50..0x57): `ask` runs HELLO → PROMPT
//!     (inline ≤40B, PROMPT_CHUNK+PROMPT_COMMIT past it) → NEXT pull
//!     → CLOSE sid. This is the second-client leg G5 deferred.
//!   * `registry` - OP_LOOKUP probes only: v1 publishes no enumerate
//!     op, so `ps`/`domains` report a bounded probe of the known
//!     service names ("domains registered", not threads - init's
//!     bookkeeping door is R-U-6's, not this lane's).
//!
//! `quit`/`exit` are honest: the shell CLOSEs its console epoch and
//! parks - never a shutdown claim.

#![no_std]
#![no_main]

use core::panic::PanicInfo;
use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::ipc::ServiceName;
use libveridian::syscalls::{cnode_revoke, print, yield_now};
use veridian_shared::assist_contract as ac;
use veridian_shared::console_contract as cc;
use veridian_shared::d3_contract::{
    D3_OP_ACK, D3_OP_CHUNK, D3_OP_CLOSE, D3_OP_DONE, D3_OP_ERR, D3_OP_NEXT, D3_VFS_CLOSE,
    D3_VFS_HELLO, D3_VFS_OPEN, D3_VFS_READ,
};
use veridian_shared::slot_layout::{
    DOMAIN_SERVICE_REGISTRY_SLOT, DOMAIN_SERVICE_SELF_ENDPOINT_SLOT,
};
use veridian_shared::spawn_contract as sc;
use userland_rt::{
    call_words, corroborate_ddenv_zero, entry_rdi, halt, lookup_service, park, print_dec,
    print_hex, register_service,
};

#[panic_handler]
fn panic_handler(_info: &PanicInfo) -> ! {
    print("[SHELL] PANIC\n");
    halt()
}

userland_rt::domain_entry!();

/// Registry door (frozen service band).
const REG: u64 = DOMAIN_SERVICE_REGISTRY_SLOT;
/// Our published door - `register_service` carries the cap to `shell`.
const SVC_EP: u64 = DOMAIN_SERVICE_SELF_ENDPOINT_SLOT;

/// Line-editor bound - one input line.
const LINE_CAP: usize = 128;
/// Service-name bound on the vfs OPEN wire (`ServiceName` = 4 words).
const VFS_NAME_CAP: usize = 32;
/// vfs READ window - the server's RD_STAGE bound.
/// One sector per READ — the vfs→blk fetch inside a READ runs on the
/// caller's 400ms reply deadline and NEXT-pulls 8B per leg; multi-
/// sector windows lapse it under TCG (a lapsed reply still advances
/// the file cursor server-side, so the window is unrecoverable).
const VFS_READ_WINDOW: u64 = 512;
/// Bounded retry counts - the boot races these cover are short.
const LOOKUP_RETRIES: u32 = 256;
/// The console epoch HELLO retry bound: console's in-domain evidence
/// client holds the epoch through its READ poll leg - our HELLO spins
/// on `busy` until that leg CLOSES. Generous headroom: the client's
/// bound is 1<<22 polls when no byte is staged.
const HELLO_RETRIES: u32 = 1 << 22;
/// `ask` token budget - bounded wall-clock per prompt on TCG.
const ASK_MAX_NEW: u64 = 32;
/// Yield spins covering a TCG-paced generate after a lapsed PROMPT —
/// the door is synchronous, so the pull arms only once it returns.
const ASK_SETTLE_SPINS: u32 = 65536;
/// Bound on ERR/lapsed NEXT legs inside one pull drain.
const ASK_STALE_MAX: u32 = 64;
/// Yield spins between idle READ polls — every SYS_CALL arms a sched
/// deadline the kernel logs to COM1, so an unthrottled NONE-loop
/// floods the wire and starves TCG peers past reply deadlines. Bytes
/// that do arrive still drain back-to-back (no gap mid-burst).
const RX_POLL_SPINS: u32 = 4096;
/// Registry-probe candidate names for `ps`/`domains`/`mounts` - the
/// known service vocabulary; absent is honest.
const PROBE_NAMES: [&str; 8] = [
    "blk", "vfs", "console", "assistant", "shell", "tmpfs", "pm", "spawn",
];

/// The prompt - lands on the wire verbatim after every command.
const PROMPT: &[u8] = b"veridian> ";

// ── console client legs ────────────────────────────────────────────

/// WRITE `bytes` in ≤`CONSOLE_CHUNK_BYTES` chunks. Returns false on
/// the first ERR reply (typed refusals already print server-side).
fn con_write(con: u64, bytes: &[u8]) -> bool {
    for chunk in bytes.chunks(cc::CONSOLE_CHUNK_BYTES) {
        let mut w = [0u64; 8];
        w[0] = cc::CONSOLE_OP_WRITE;
        w[1] = chunk.len() as u64;
        let payload = unsafe {
            core::slice::from_raw_parts_mut(w[2..].as_mut_ptr().cast::<u8>(), 48)
        };
        payload[..chunk.len()].copy_from_slice(chunk);
        let reply = call_words(con, &w);
        let (class, _) = cc::console_reply_split(reply);
        if class != cc::CONSOLE_OP_ACK {
            return false;
        }
    }
    true
}

/// FLUSH the transmitter - the wire is byte-streaming without it.
fn con_flush(con: u64) {
    let _ = call_words(con, &[cc::CONSOLE_OP_FLUSH, 0, 0, 0, 0, 0, 0, 0]);
}

/// One line of output + CRLF.
fn con_line(con: u64, line: &str) {
    con_write(con, line.as_bytes());
    con_write(con, b"\r\n");
}

/// READ one byte — three honest outcomes (m-U-5): a data byte, an
/// empty rx ring, or a door-side ERR (a foreign-held/dead epoch's
/// BUSY or a dead epoch). Folding the ERR into "no byte" hid every
/// busy/error reply as an idle poll.
enum ConRead {
    Byte(u8),
    None,
    Err(u64),
}

fn con_read(con: u64) -> ConRead {
    let reply = call_words(con, &[cc::CONSOLE_OP_READ, 0, 0, 0, 0, 0, 0, 0]);
    let (class, payload) = cc::console_reply_split(reply);
    match class {
        cc::CONSOLE_OP_BYTE => ConRead::Byte(payload as u8),
        cc::CONSOLE_OP_NONE => ConRead::None,
        _ => ConRead::Err(payload as u64),
    }
}

/// The console epoch HELLO - `busy` retries while the in-domain
/// evidence client still owns the door.
fn con_hello(con: u64) -> bool {
    let mut w = [0u64; 8];
    w[0] = cc::CONSOLE_OP_HELLO;
    w[1] = (cc::CONSOLE_VERSION_MIN as u64) | ((cc::CONSOLE_VERSION_MAX as u64) << 32);
    for _ in 0..HELLO_RETRIES {
        let reply = call_words(con, &w);
        let (class, payload) = cc::console_reply_split(reply);
        if class == cc::CONSOLE_OP_ACK {
            return payload != 0;
        }
        yield_now();
    }
    false
}

// ── registry probe (ps / domains / mounts) ────────────────────────

/// Probe one name - `Some(slot)` deposits the door copy which we
/// revoke immediately (bounded child CSpace: probes must not leak).
fn registry_probe(name: &str) -> bool {
    let slot = lookup_service(REG, name, 1);
    if slot == u64::MAX {
        return false;
    }
    let _ = cnode_revoke(slot);
    true
}

// ── pm spawn-door client legs (Track U.5) ────────────────────────

/// Bind the `pm` door's requester epoch. `Some(ep)` carries a
/// deposited door cap - the caller revokes `ep` after CLOSE.
fn pm_open() -> Option<u64> {
    let ep = lookup_service(REG, "pm", LOOKUP_RETRIES);
    if ep == u64::MAX {
        return None;
    }
    let mut w = [0u64; 8];
    w[0] = sc::SPAWN_OP_HELLO;
    w[1] = (sc::SPAWN_VERSION_MIN as u64) | ((sc::SPAWN_VERSION_MAX as u64) << 32);
    for _ in 0..LOOKUP_RETRIES {
        let reply = call_words(ep, &w);
        let (class, _) = sc::spawn_reply_split(reply);
        if class == sc::SPAWN_OP_ACK {
            return Some(ep);
        }
        yield_now();
    }
    let _ = cnode_revoke(ep);
    None
}

/// Epoch close + door-cap revoke - the sequential-requester handoff.
fn pm_close(ep: u64) {
    let _ = call_words(ep, &[sc::SPAWN_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
    let _ = cnode_revoke(ep);
}

/// A pm ERR payload as a printable tag - the closed alphabet, printed
/// verbatim so the log line and the wire code stay in lockstep.
fn pm_err_tag(con: u64, code: u64) {
    con_write(
        con,
        match code {
            sc::SPAWN_ERR_MALFORMED => b"malformed" as &[u8],
            sc::SPAWN_ERR_UNSUPPORTED_VERSION => b"unsupported-version",
            sc::SPAWN_ERR_UNKNOWN_OP => b"unknown-op",
            sc::SPAWN_ERR_NO_HELLO => b"no-hello",
            sc::SPAWN_ERR_BUSY => b"busy",
            sc::SPAWN_ERR_NO_SUCH_PROGRAM => b"no-such-program",
            sc::SPAWN_ERR_POOL_EXHAUSTED => b"pool-exhausted",
            sc::SPAWN_ERR_SPAWN_FAILED => b"spawn-failed",
            sc::SPAWN_ERR_NO_SUCH_PID => b"no-such-pid",
            sc::SPAWN_ERR_PROGRAM_TOO_LARGE => b"program-too-large",
            _ => b"err",
        },
    );
}

/// `run <name>` - pm door RUN of `user-<name>.elf` as a pool program.
fn cmd_run(con: u64, name: Option<&str>) {
    let Some(name) = name else {
        con_line(con, "run <name> - spawn user-<name>.elf through the pm door");
        return;
    };
    let Some(ep) = pm_open() else {
        con_line(con, "pm: door absent or epoch busy");
        return;
    };
    let mut w = [0u64; 8];
    w[0] = sc::SPAWN_OP_RUN;
    let name_words = ServiceName::from_str(name).into_words();
    w[1] = name_words[0];
    w[2] = name_words[1];
    w[3] = name_words[2];
    w[4] = name_words[3];
    let reply = call_words(ep, &w);
    let (class, payload) = sc::spawn_reply_split(reply);
    if class == sc::SPAWN_OP_ACK {
        con_write(con, b"spawned ");
        con_write(con, name.as_bytes());
        con_write(con, b" pid=");
        print_dec_sid(con, payload as u32);
        con_line(con, " state=live");
    } else {
        con_write(con, b"run ");
        con_write(con, name.as_bytes());
        con_write(con, b": ");
        pm_err_tag(con, payload);
        con_write(con, b"\r\n");
    }
    pm_close(ep);
}

/// `ps` via the pm door's LIST pull - the process table, not the
/// registry probe. Falls back to probes when `pm` is unbound (the U4
/// behavior, kept as the honest degradation path).
fn pm_ps(con: u64) -> bool {
    let Some(ep) = pm_open() else {
        return false;
    };
    let reply = call_words(ep, &[sc::SPAWN_OP_LIST, 0, 0, 0, 0, 0, 0, 0]);
    let (class, count) = sc::spawn_reply_split(reply);
    if class != sc::SPAWN_OP_ACK {
        pm_close(ep);
        return false;
    }
    con_line(con, "processes (pm door LIST):");
    let total = count * sc::SPAWN_ROW_WORDS as u64;
    let mut got = 0u64;
    let mut row_buf = [0u64; 6];
    while got < total {
        let w = call_words(ep, &[sc::SPAWN_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]);
        if w == u64::MAX {
            break;
        }
        let (wc, _) = sc::spawn_reply_split(w);
        if wc == sc::SPAWN_OP_DONE || wc == sc::SPAWN_OP_ERR {
            break;
        }
        row_buf[(got % sc::SPAWN_ROW_WORDS as u64) as usize] = w;
        got += 1;
        if got % sc::SPAWN_ROW_WORDS as u64 == 0 {
            let pid = row_buf[0];
            let state = row_buf[1];
            let mut name_bytes = [0u8; 32];
            for i in 0..4 {
                name_bytes[i * 8..i * 8 + 8]
                    .copy_from_slice(&row_buf[2 + i].to_le_bytes());
            }
            let nlen = name_bytes
                .iter()
                .position(|&b| b == 0)
                .unwrap_or(32);
            con_write(con, b"  pid ");
            print_dec_sid(con, pid as u32);
            con_write(con, b" ");
            con_write(con, if state == sc::SPAWN_STATE_LIVE {
                b"live " as &[u8]
            } else if state == sc::SPAWN_STATE_EXITED {
                b"exit "
            } else {
                b"?    "
            });
            con_write(con, &name_bytes[..nlen]);
            con_write(con, b"\r\n");
        }
    }
    pm_close(ep);
    true
}

// ── vfs client legs (per-command epoch) ───────────────────────────

/// HELLO the vfs door - `busy` retries cover `assistant`'s staging
/// leg overlapping our boot.
fn vfs_hello(ep: u64) -> bool {
    for _ in 0..LOOKUP_RETRIES {
        let r = call_words(ep, &[D3_VFS_HELLO, 0, 0, 0, 0, 0, 0, 0]);
        if r == D3_OP_ACK {
            return true;
        }
        yield_now();
    }
    false
}

/// fd-level close + epoch close - the sequential-requester handoff.
fn vfs_bye(ep: u64, fd: Option<u64>) {
    if let Some(fd) = fd {
        let _ = call_words(ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
    }
    let _ = call_words(ep, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
}

/// Read `fd` to EOF onto the wire in ≤`VFS_READ_WINDOW` stages,
/// NEXT-pulling each armed window. Returns total bytes delivered —
/// word-granular: the wire pads the tail word to 8B (D3_VFS v1
/// carries no exact byte count back to the client).
fn vfs_cat_body(con: u64, ep: u64, fd: u64) -> u64 {
    let mut total = 0u64;
    loop {
        let r = call_words(ep, &[D3_VFS_READ, fd, VFS_READ_WINDOW, 0, 0, 0, 0, 0]);
        if r != D3_OP_CHUNK {
            break;
        }
        let mut window_words = 0u64;
        loop {
            let w = call_words(ep, &[D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]);
            if w == D3_OP_DONE || w == D3_OP_ERR || w == u64::MAX || w == u64::MAX - 1 {
                break;
            }
            let b = w.to_le_bytes();
            con_write(con, &b);
            window_words += 1;
            total += 8;
        }
        if window_words == 0 {
            break; // armed window served nothing - EOF
        }
    }
    total
}

/// `ls <name>` - an open+drain probe reporting word-padded size.
fn cmd_ls(con: u64, name: Option<&str>) {
    let Some(name) = name else {
        con_line(
            con,
            "ls: no enumerate op on D3_VFS v1 - probe a name: ls <name>",
        );
        return;
    };
    if name.len() > VFS_NAME_CAP {
        con_line(con, "ls: name exceeds the 32-byte wire bound");
        return;
    }
    let ep = lookup_service(REG, "vfs", LOOKUP_RETRIES);
    if ep == u64::MAX {
        con_line(con, "ls: vfs not registered");
        return;
    }
    if !vfs_hello(ep) {
        con_line(con, "ls: vfs busy (epoch held)");
        let _ = cnode_revoke(ep);
        return;
    }
    let mut w = [0u64; 8];
    w[0] = D3_VFS_OPEN;
    let nw = ServiceName::from_str(name).into_words();
    w[1..5].copy_from_slice(&nw);
    let fd = call_words(ep, &w);
    if fd == D3_OP_ERR || fd == u64::MAX || fd == u64::MAX - 1 {
        con_write(con, b"ls: open failed for ");
        con_line(con, name);
        vfs_bye(ep, None);
        let _ = cnode_revoke(ep);
        return;
    }
    let n = vfs_cat_body(con, ep, fd);
    vfs_bye(ep, Some(fd));
    let _ = cnode_revoke(ep);
    let _ = con_write(con, b"\r\n");
    con_write(con, name.as_bytes());
    con_write(con, b" - ~");
    let mut num = [0u8; 20];
    let mut i = 20;
    let mut v = n;
    loop {
        i -= 1;
        num[i] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    con_write(con, &num[i..]);
    con_line(con, " bytes (8B-word wire pad)");
    print("[SHELL] ls name=");
    print(name);
    print(" approx-bytes=");
    print_dec(n);
    print("\n");
}

/// `cat <path>` - stream the file verbatim (plus the 8B tail pad).
fn cmd_cat(con: u64, name: Option<&str>) {
    let Some(name) = name else {
        con_line(con, "usage: cat <name>");
        return;
    };
    if name.len() > VFS_NAME_CAP {
        con_line(con, "cat: name exceeds the 32-byte wire bound");
        return;
    }
    let ep = lookup_service(REG, "vfs", LOOKUP_RETRIES);
    if ep == u64::MAX {
        con_line(con, "cat: vfs not registered");
        return;
    }
    if !vfs_hello(ep) {
        con_line(con, "cat: vfs busy (epoch held)");
        let _ = cnode_revoke(ep);
        return;
    }
    print("[SHELL] vfs epoch bound\n");
    let mut w = [0u64; 8];
    w[0] = D3_VFS_OPEN;
    let nw = ServiceName::from_str(name).into_words();
    w[1..5].copy_from_slice(&nw);
    let fd = call_words(ep, &w);
    if fd == D3_OP_ERR || fd == u64::MAX || fd == u64::MAX - 1 {
        con_write(con, b"cat: open failed for ");
        con_line(con, name);
        vfs_bye(ep, None);
        let _ = cnode_revoke(ep);
        print("[SHELL] vfs epoch released\n");
        return;
    }
    let n = vfs_cat_body(con, ep, fd);
    vfs_bye(ep, Some(fd));
    let _ = cnode_revoke(ep);
    let _ = con_write(con, b"\r\n");
    print("[SHELL] cat name=");
    print(name);
    print(" approx-bytes=");
    print_dec(n);
    print("\n");
    print("[SHELL] vfs epoch released\n");
}

// ── assistant client legs (the G5-deferred second client) ─────────

/// `ask <text>` - HELLO → PROMPT (inline ≤40B or chunked) → NEXT pull
/// → CLOSE sid. Every refusal is the wire's typed ERR, surfaced as-is.
fn cmd_ask(con: u64, text: Option<&str>) {
    let Some(text) = text else {
        con_line(con, "usage: ask <prompt text>");
        return;
    };
    if text.is_empty() || text.len() > ac::ASSIST_MAX_PROMPT_BYTES as usize {
        con_line(con, "ask: prompt empty or over the 1024B stage bound");
        return;
    }
    let ep = lookup_service(REG, "assistant", LOOKUP_RETRIES);
    if ep == u64::MAX {
        con_line(con, "ask: assistant not registered");
        return;
    }
    // HELLO: ver window 1..1, no features → SESSION|sid.
    let mut w = [0u64; 8];
    w[0] = ac::ASSIST_OP_HELLO;
    w[1] = (ac::ASSIST_VERSION_MIN as u64) | ((ac::ASSIST_VERSION_MAX as u64) << 32);
    let reply = call_words(ep, &w);
    let (class, sid) = ac::assist_reply_split(reply);
    if class != ac::ASSIST_OP_SESSION {
        con_write(con, b"ask: HELLO refused (ERR ");
        print_dec_sid(con, sid);
        con_line(con, ")");
        let _ = cnode_revoke(ep);
        return;
    }
    print("[SHELL] ask sid=");
    print_dec(sid as u64);
    print("\n");
    // PROMPT: inline ≤40B; longer prompts splice via CHUNK+COMMIT.
    // `lapsed` marks a reply that never came back inside the 400ms
    // call deadline: the door is synchronous, so the generate is still
    // running on its thread and the pull arms when it finishes — a
    // settle-then-drain recovers what a naive retry would shred (a
    // NEXT sent mid-generate pends past the deadline, then gets served
    // anyway and its orphaned reply silently advances the pull cursor).
    let bytes = text.as_bytes();
    let mut armed = false;
    let mut lapsed = false;
    if bytes.len() <= 40 {
        let mut w = [0u64; 8];
        w[0] = ac::ASSIST_OP_PROMPT;
        w[1] = sid as u64;
        w[2] = bytes.len() as u64 | (ASK_MAX_NEW << 32);
        let payload = unsafe {
            core::slice::from_raw_parts_mut(w[3..].as_mut_ptr().cast::<u8>(), 40)
        };
        payload[..bytes.len()].copy_from_slice(bytes);
        let reply = call_words(ep, &w);
        let (class, code) = ac::assist_reply_split(reply);
        armed = class == ac::ASSIST_OP_TOKEN;
        if !armed {
            if reply == u64::MAX || reply == u64::MAX - 1 {
                lapsed = true;
                print("[SHELL] ask prompt-lapsed\n");
                con_line(con, "ask: prompt leg lapsed the reply deadline");
            } else {
                con_write(con, b"ask: PROMPT refused (ERR ");
                print_dec_sid(con, code);
                con_line(con, ")");
            }
        }
    } else {
        let mut chunks_ok = true;
        for (off, chunk) in bytes.chunks(40).enumerate() {
            let mut w = [0u64; 8];
            w[0] = ac::ASSIST_OP_PROMPT_CHUNK;
            w[1] = sid as u64;
            w[2] = (off * 40) as u64;
            let payload = unsafe {
                core::slice::from_raw_parts_mut(w[3..].as_mut_ptr().cast::<u8>(), 40)
            };
            payload[..chunk.len()].copy_from_slice(chunk);
            let reply = call_words(ep, &w);
            let (class, _) = ac::assist_reply_split(reply);
            if class != ac::ASSIST_OP_ACK {
                con_line(con, "ask: PROMPT_CHUNK refused (ERR)");
                chunks_ok = false;
                break;
            }
        }
        if chunks_ok {
            let mut w = [0u64; 8];
            w[0] = ac::ASSIST_OP_PROMPT_COMMIT;
            w[1] = sid as u64;
            w[2] = bytes.len() as u64 | (ASK_MAX_NEW << 32);
            let reply = call_words(ep, &w);
            let (class, code) = ac::assist_reply_split(reply);
            armed = class == ac::ASSIST_OP_TOKEN;
            if !armed {
                if reply == u64::MAX || reply == u64::MAX - 1 {
                    lapsed = true;
                    print("[SHELL] ask prompt-lapsed\n");
                    con_line(con, "ask: commit leg lapsed the reply deadline");
                } else {
                    con_write(con, b"ask: PROMPT_COMMIT refused (ERR ");
                    print_dec_sid(con, code);
                    con_line(con, ")");
                }
            }
        }
    }
    // NEXT pull: WORD replies are raw stage bytes until DONE (compared
    // whole-word — a mid-pull value whose low half matches a reply op
    // is protocol-ambiguous by contract). On a lapsed prompt the door
    // finishes generate first, so a yield settle covers it; NEXTs that
    // still land early get an instant bad-state ERR that consumes
    // nothing, retried a bounded few times.
    let mut got = 0u64;
    if armed || lapsed {
        if lapsed {
            for _ in 0..ASK_SETTLE_SPINS {
                let _ = yield_now();
            }
        }
        let mut stale = 0u32;
        loop {
            let w = call_words(ep, &[ac::ASSIST_OP_NEXT, sid as u64, 0, 0, 0, 0, 0, 0]);
            if w == ac::ASSIST_OP_DONE {
                break;
            }
            if w & 0xffff_ffff == ac::ASSIST_OP_ERR
                || w == u64::MAX
                || w == u64::MAX - 1
            {
                stale += 1;
                if stale > ASK_STALE_MAX {
                    if lapsed {
                        con_line(con, "ask: pull never armed (generate dropped)");
                    }
                    break;
                }
                let _ = yield_now();
                continue;
            }
            con_write(con, &w.to_le_bytes());
            got += 8;
            stale = 0;
        }
        let _ = con_write(con, b"\r\n");
    }
    // CLOSE the sid - the epoch stays the door's.
    let _ = call_words(ep, &[ac::ASSIST_OP_CLOSE, sid as u64, 0, 0, 0, 0, 0, 0]);
    let _ = cnode_revoke(ep);
    print("[SHELL] ask done bytes=");
    print_dec(got);
    print("\n");
}

fn print_dec_sid(con: u64, v: u32) {
    let mut num = [0u8; 10];
    let mut i = 10;
    let mut v = v;
    loop {
        i -= 1;
        num[i] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    con_write(con, &num[i..]);
}

// ── command table ─────────────────────────────────────────────────

const HELP_TEXT: &str =
    "commands: help echo ls cat ask run ps domains mounts hello quit";

fn cmd_help(con: u64) {
    con_line(con, HELP_TEXT);
    con_line(con, "  ls <name> - D3_VFS has no enumerate op; probes a name");
    con_line(con, "  cat <name> - stream file bytes (8B-word tail pad)");
    con_line(con, "  ask <text> - ASSIST generate (stories260k model)");
    con_line(con, "  run <name> - pm door: spawn name.elf as a program domain");
    con_line(con, "  ps/domains - pm door LIST; registry-probe fallback");
    con_line(con, "  quit - release the console epoch and park (not a shutdown)");
}

fn cmd_ps(con: u64) {
    if pm_ps(con) {
        return;
    }
    con_line(con, "domains by registry probe (no thread door - R-U-6):");
    for name in PROBE_NAMES {
        let up = registry_probe(name);
        con_write(con, b"  ");
        con_write(con, name.as_bytes());
        for _ in name.len()..11 {
            let _ = con_write(con, b" ");
        }
        con_line(con, if up { "registered" } else { "absent" });
    }
}

fn cmd_mounts(con: u64) {
    con_line(con, "mounts - provider/probe status:");
    con_write(con, b"  blk   ");
    con_line(
        con,
        if registry_probe("blk") {
            "registered (virtio-blk, D3 provider)"
        } else {
            "not registered"
        },
    );
    con_write(con, b"  vfs   ");
    let ep = lookup_service(REG, "vfs", 4);
    if ep == u64::MAX {
        con_line(con, "not registered");
        return;
    }
    if vfs_hello(ep) {
        vfs_bye(ep, None);
        con_line(con, "registered - VRD1FS ro (registered implies mounted)");
    } else {
        con_line(con, "registered, epoch busy");
    }
    let _ = cnode_revoke(ep);
}

/// Dispatch one edited line - the name is bytes up to the first space,
/// the rest is the single string argument.
fn dispatch(con: u64, line: &[u8]) -> bool {
    let (name, arg) = match line.iter().position(|&b| b == b' ') {
        Some(i) => (&line[..i], {
            let rest = &line[i + 1..];
            let trimmed_len = rest
                .iter()
                .position(|&b| b != b' ')
                .map(|p| &rest[p..]);
            trimmed_len
        }),
        None => (line, None),
    };
    let Ok(name) = core::str::from_utf8(name) else {
        con_line(con, "non-utf8 input dropped");
        return true;
    };
    print("[SHELL] cmd=");
    print(name);
    print("\n");
    match name {
        "help" | "?" => cmd_help(con),
        "echo" => {
            if let Some(rest) = arg {
                let _ = con_write(con, rest);
            }
            let _ = con_write(con, b"\r\n");
        }
        "hello" => con_line(con, "hello from shell.elf - native userland"),
        "ls" => cmd_ls(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "cat" => cmd_cat(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "ask" => cmd_ask(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "run" => cmd_run(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "ps" | "domains" => cmd_ps(con),
        "mounts" => cmd_mounts(con),
        "quit" | "exit" => return false,
        "" => {}
        _ => {
            con_write(con, b"unknown command: ");
            con_write(con, name.as_bytes());
            con_line(con, " - try help");
        }
    }
    true
}

// ── domain entry ──────────────────────────────────────────────────

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    let rdi = entry_rdi();
    if rdi != DDENV_MAP_VADDR {
        print("[SHELL] SHELL_RDI_MISMATCH rdi=");
        print_hex(rdi);
        print("\n");
        park();
    }
    print("[SHELL] SHELL_RDI_MATCH rdi=");
    print_hex(rdi);
    print("\n");
    if !corroborate_ddenv_zero(DDENV_MAP_VADDR) {
        print("[SHELL] SHELL_DDENV_FAIL reason=nonzero-entry\n");
        park();
    }
    print("[SHELL] SHELL_DDENV_CORROBORATED devices=0\n");

    if !register_service(REG, "shell", SVC_EP, LOOKUP_RETRIES) {
        print("[SHELL] FAIL reason=shell-register\n");
        park();
    }
    print("[SHELL] shell registered\n");

    let con = lookup_service(REG, "console", LOOKUP_RETRIES);
    if con == u64::MAX {
        print("[SHELL] FAIL reason=console-absent\n");
        park();
    }
    print("[SHELL] console door=");
    print_dec(con);
    print("\n");

    if !con_hello(con) {
        print("[SHELL] FAIL reason=console-hello\n");
        park();
    }
    print("[SHELL] console hello ack ver=1\n");

    let _ = con_write(
        con,
        b"\r\nveridian shell (u4) - type help\r\n",
    );
    let _ = con_write(con, PROMPT);
    con_flush(con);
    print("[SHELL] prompt up\n");

    let mut line = [0u8; LINE_CAP];
    let mut len = 0usize;
    let mut read_err_streak = 0u32;
    loop {
        let byte = match con_read(con) {
            ConRead::Byte(b) => {
                read_err_streak = 0;
                b
            }
            ConRead::None => {
                for _ in 0..RX_POLL_SPINS {
                    let _ = yield_now();
                }
                continue;
            }
            ConRead::Err(code) => {
                // m-U-5: a busy/error reply is never "no byte" —
                // surface the class once per consecutive streak on
                // the debug channel (the console itself is the
                // suspect channel, so report via SYS_PRINT).
                if read_err_streak == 0 {
                    print("[SHELL] con_read ERR=");
                    print_dec(code);
                    print("\n");
                }
                read_err_streak = read_err_streak.saturating_add(1);
                for _ in 0..RX_POLL_SPINS {
                    let _ = yield_now();
                }
                continue;
            }
        };
        match byte {
            b'\r' | b'\n' => {
                // rx already echoed the newline; dispatch, re-prompt.
                let keep = if len > 0 {
                    dispatch(con, &line[..len])
                } else {
                    true
                };
                len = 0;
                if !keep {
                    con_line(
                        con,
                        "shell: console epoch released, parking (not a shutdown)",
                    );
                    con_flush(con);
                    let _ = call_words(
                        con,
                        &[cc::CONSOLE_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0],
                    );
                    print("[SHELL] parked\n");
                    park();
                }
                let _ = con_write(con, PROMPT);
            }
            0x08 | 0x7f => {
                if len > 0 {
                    len -= 1;
                    let _ = con_write(con, b"\x08 \x08");
                }
            }
            0x20..=0x7e => {
                if len < LINE_CAP {
                    line[len] = byte;
                    len += 1;
                }
            }
            _ => {}
        }
    }
}
