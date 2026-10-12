//! `user/fetch` — the Track U.7 demo suite's file-fetch program
//! (A-U7-DEMOS): a D3_VFS read-path client that proves a spawned
//! domain is a real service *user*, not just a spawn. The evidence
//! shape is `user/filereader`'s client legs distilled to the demo's
//! claim: bind the vfs epoch, OPEN `hello.txt`, READ/NEXT-pull the
//! bytes, CLOSE, then print them with provenance and EXIT via
//! `SYS_PROCESS_EXIT` — `user/bye`'s terminal contract, so the pm
//! door's RUN-time lazy sweep reaps the band for the next `run`.
//!
//! `hello.txt` rides the D1 image verbatim from the earlier legs —
//! vfs is the provider that serves it; the tmpfs namespace is the
//! fallback when no blk-backed provider registered (the same wire,
//! the same demo, honest about which namespace answered).
//!
//! Multi-requester is the standing contract post-U6: this program's
//! HELLO binds its own per-tid session while the shell holds none —
//! sequential requesters, typed refusals, no policy bending.
//!
//! Budget: `spawn_pool::SPAWNED_STAGE_SLOTS = 29` caps the program at
//! 24 PT_LOAD pages — `.get()`/`.get_mut()` keep bounds-check panic
//! sites (and the `core::fmt` machinery they drag) out of the link,
//! the same rule `filereader` names.

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::syscalls::{print, process_exit, thread_arg0};
use userland_rt::{
    call_words, corroborate_ddenv_zero, d3_pull_word, ddenv_args, entry_rdi, lookup_service,
    print_dec, print_hex, pull_bounded,
};
use veridian_shared::d3_contract::{
    d3_vfs_err_code, d3_vfs_err_reply, D3_OP_ACK, D3_OP_CHUNK, D3_OP_CLOSE, D3_OP_ERR,
    D3_OP_NEXT, D3_VFS_CLOSE, D3_VFS_HELLO, D3_VFS_OPEN, D3_VFS_READ,
};
use veridian_shared::slot_layout::DOMAIN_SERVICE_REGISTRY_SLOT;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    print("[FETCH] PANIC\n");
    userland_rt::halt()
}

// `_start` + ENTRY_RDI capture — userland_rt's trampoline.
userland_rt::domain_entry!();

const REG: u64 = DOMAIN_SERVICE_REGISTRY_SLOT;

/// Pulled-word stage: the provenance line wants the byte count BEFORE
/// the content, so the pull is held in a bounded stage. 128 words =
/// 1024 bytes covers every file the demo profiles carry (hello.txt
/// is 50 bytes); a file past the bound truncates at the stage, the
/// count still reports wire truth.
const STAGE_WORDS: usize = 128;

/// The demo path — VRD1FS's first entry, byte-verbatim since the D1
/// image landed. Track-U B1 (SPAWN-RUNV): `argv[1]` overrides it —
/// `run fetch <path>` stages the path through the pm door's ARG
/// pushes into this domain's DDENV args block.
const FETCH_PATH: &str = "hello.txt";

/// vfs READ window — the server's own bound (the shell's sector-leg
/// rule: a lapsed READ advances the cursor on an orphaned reply, so
/// one bounded window per op).
const READ_WINDOW: u64 = 512;

/// Pack a name into the 4-word wire field without slice ops — the
/// `filereader` idiom (`get`-guarded, panic-site-free).
fn name_words(name: &str) -> [u64; 4] {
    let b = name.as_bytes();
    let mut words = [0u64; 4];
    let mut i = 0usize;
    while i < 32 {
        let byte = match b.get(i) {
            Some(&c) => c,
            None => 0,
        };
        let wi = i >> 3;
        let sh = (i & 7) * 8;
        if let Some(slot) = words.get_mut(wi) {
            *slot |= (byte as u64) << sh;
        }
        i += 1;
    }
    words
}

fn err(w: u64) -> bool {
    w & 0xffff_ffff == D3_OP_ERR || w == u64::MAX || w == u64::MAX - 1
}

fn hello(ep: u64) -> bool {
    call_words(ep, &[D3_VFS_HELLO, 0, 0, 0, 0, 0, 0, 0]) == D3_OP_ACK
}

/// OPEN + READ-to-EOF on the bound epoch — words staged (bounded),
/// wire words counted. Returns the pulled word count.
fn read_all(ep: u64, path: &str, stage: &mut [u64; STAGE_WORDS]) -> u64 {
    let nw = name_words(path);
    let fd = call_words(ep, &[D3_VFS_OPEN, nw[0], nw[1], nw[2], nw[3], 0, 0, 0]);
    if err(fd) {
        print("[FETCH] open err code=");
        print_dec(if d3_vfs_err_reply(fd) { d3_vfs_err_code(fd) } else { u64::MAX });
        print("\n");
        return 0;
    }
    let mut words = 0u64;
    loop {
        if call_words(ep, &[D3_VFS_READ, fd, READ_WINDOW, 0, 0, 0, 0, 0]) != D3_OP_CHUNK
        {
            break;
        }
        let mut window_words = 0u64;
        {
            // a-d3-corr/F-D3-A-4: the drain is the bounded can't-know
            // pull (`want = usize::MAX` — the armed window is declared
            // nowhere on the reply path), same store semantics as the
            // hand-rolled leg: overlong streams count words past the
            // stage without writing them, a sentinel or lapse ends
            // the pull.
            let base = words;
            pull_bounded(
                || call_words(ep, &[D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]),
                usize::MAX,
                d3_pull_word,
                |got, v| {
                    if let Some(slot) = stage.get_mut(base as usize + got) {
                        *slot = v;
                    }
                    window_words = got as u64 + 1;
                },
            );
            words += window_words;
        }
        if window_words == 0 {
            break; // armed window served nothing — EOF
        }
        if words as usize >= STAGE_WORDS {
            break; // stage bound — the wire count still ran true
        }
    }
    let _ = call_words(ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
    words
}

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    print("[FETCH] alive\n");
    let rdi = entry_rdi();
    let arg0 = thread_arg0();
    if rdi != DDENV_MAP_VADDR || arg0 != DDENV_MAP_VADDR {
        print("[FETCH] FETCH_RDI_MISMATCH rdi=");
        print_hex(rdi);
        print(" arg0=");
        print_hex(arg0);
        print("\n[FETCH] exit\n");
        process_exit();
    }
    if !corroborate_ddenv_zero(rdi) {
        print("[FETCH] FAIL reason=ddenv-not-claims-free\n[FETCH] exit\n");
        process_exit();
    }
    print("[FETCH] domain-arm corroborated\n");

    // Track-U B1: `argv[1]` is the path override (`run fetch
    // <path>`); a RUN or bare `run fetch` stamps argc≤1 and the
    // default stands. The block corroborated with the page, so a
    // present-but-odd block just keeps the default.
    let mut path = FETCH_PATH;
    if let Some(args) = ddenv_args(rdi) {
        if let Some(p) = args.arg(1) {
            if !p.is_empty() {
                path = p;
            }
        }
    }
    print("[FETCH] argv1=");
    print(path);
    print("\n");

    // vfs is the read-path provider — `hello.txt` is staged on it
    // verbatim. tmpfs is the same-wire fallback when no blk provider
    // registered (a profile without the D1 disk still demos the
    // fetch shape honestly, and reports which namespace answered).
    let mut ep = lookup_service(REG, "vfs", 256);
    let mut ns = "vfs";
    if ep == u64::MAX || !hello(ep) {
        ep = lookup_service(REG, "tmpfs", 256);
        ns = "tmpfs";
        if ep == u64::MAX || !hello(ep) {
            print("[FETCH] FAIL reason=provider-absent\n[FETCH] exit\n");
            process_exit();
        }
    }

    let mut stage = [0u64; STAGE_WORDS];
    let words = read_all(ep, path, &mut stage);
    if words == 0 {
        let _ = call_words(ep, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
        // corr-e2e-vfs (F-E2E-VFS-4): every FAIL arm used to park
        // — the domain stayed live, the scripted `wait pid=` never
        // returned, and the whole COM1 injection chain died behind a
        // failed demo. A failed fetch still reports its reason
        // honestly, but now exits so the chain proceeds.
        print("[FETCH] FAIL reason=read-empty\n[FETCH] exit\n");
        process_exit();
    }
    let _ = call_words(ep, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);

    // Provenance first, then the staged bytes — the marker is the
    // claim; the content is the corroboration.
    print("[FETCH] ns=");
    print(ns);
    print(" path=");
    print(path);
    print(" bytes=");
    print_dec(words * 8);
    print("\n");
    let mut i = 0u64;
    while i < words {
        if let Some(slot) = stage.get(i as usize) {
            let b = slot.to_le_bytes();
            match core::str::from_utf8(&b) {
                Ok(s) => print(s),
                Err(_) => print("<nutf8>"),
            };
        }
        i += 1;
    }
    print("\n[FETCH] done\n");

    print("[FETCH] exit\n");
    process_exit()
}
