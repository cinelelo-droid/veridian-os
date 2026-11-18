//! `user/bulkread` — the Track U.12 spawned-client evidence program
//! (A-U12-BULK). It discharges the U6 named carry on the D3_VFS v2
//! wire: bulk reads above the 512-B pull window no longer walk one
//! rendezvous per window — `D3_VFS_READ_BULK` arms a pull of up to
//! `D3_BULK_MAX` bytes in ONE request.
//!
//! Legs (each is a COM1 marker, like `filereader`):
//!   1. `refusal pre-session` — READ_BULK on `vfs` before HELLO is the
//!      typed `no-session` refusal (the op inherits the session gate).
//!   2. `fill` — creates `tmp:br_big.tmp` and writes 4 KiB of a
//!      word-indexed pattern (`PATTERN | (i<<32)`) via WRITE.
//!   3. `refusal len0` / `refusal bad-handle` — the READ op's own
//!      gates verbatim: `len == 0` is `malformed`; a handle the
//!      session did not open is `bad-handle`.
//!   4. `samefd` — chunked READ(512) then READ_BULK on the SAME fd:
//!      the bulk pull resumes at the shared cursor (words 64..511),
//!      byte-verified against the pattern — one honest position.
//!   5. `pull-armed` / `resumed-pull` — SEEK_SET 0, READ_BULK arms a
//!      512-word pull, half is pulled, the program pauses on a bounded
//!      yield spin while the shell's `cat tmp:br_big.tmp` runs its own
//!      bulk read on a SECOND session — then the pull resumes and the
//!      remaining 256 words still verify: independent windows per
//!      requester, an interleaved bulk read never corrupts a staged
//!      pull.
//!   6. `clamp` — READ_BULK len=8192 clamps to `D3_BULK_MAX` (the
//!      READ clamp rule carried up, not a refusal); the pull drains
//!      4096 bytes through `userland_rt::vfs_read_bulk` and verifies.
//!   7. `refusal blk-door` — the raw `blk` door doesn't serve the vfs
//!      band: READ_BULK there is its untyped `D3_OP_ERR` wildcard —
//!      a refusal on the wire, never silent.
//!   8. `vfs samefd` — the same chunked-then-bulk interleave on the
//!      blk-backed provider (multisector.bin): count-only (no known
//!      pattern on disk bytes) — 64+32 words = the 768 B file exactly.
//!   9. `epochs-released` → `parked` — sessions freed so the shell's
//!      legs that follow never see `sessions-full`.
//!
//! Budget: `spawn_pool::SPAWNED_STAGE_SLOTS` caps this program at 24
//! PT_LOAD pages — the code avoids slice/`copy_from_slice` panic paths
//! on purpose (each drags `core::fmt` into the link). COM1 `print`
//! markers are the evidence channel, like `filereader`.

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::syscalls::{print, yield_now};
use userland_rt::{
    call_words, corroborate_ddenv_zero, d3_pull_word, entry_rdi, lookup_service, park,
    print_dec, print_hex, pull_bounded, vfs_read_bulk, PullDrain, PullWord,
};
use veridian_shared::d3_contract::{
    d3_vfs_err, d3_vfs_err_code, d3_vfs_err_reply, D3_BULK_MAX, D3_OP_ACK, D3_OP_CHUNK,
    D3_OP_CLOSE, D3_OP_DONE, D3_OP_ERR, D3_OP_HELLO, D3_OP_NEXT, D3_VFS_ATTR, D3_VFS_CLOSE,
    D3_VFS_CREATE, D3_VFS_DELETE, D3_VFS_ERR_MALFORMED, D3_VFS_ERR_NOT_FOUND,
    D3_VFS_ERR_TOO_MANY_FDS, D3_VFS_HELLO, D3_VFS_MAX_FDS, D3_VFS_OPEN,
    D3_VFS_READ, D3_VFS_READ_BULK, D3_VFS_SEEK, D3_VFS_SEEK_CUR, D3_VFS_SEEK_SET,
    D3_VFS_STAT, D3_VFS_TYPE_FILE, D3_VFS_WRITE,
};
use veridian_shared::slot_layout::DOMAIN_SERVICE_REGISTRY_SLOT;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    print("[BR] PANIC\n");
    userland_rt::halt()
}

// `_start` + ENTRY_RDI capture — userland_rt's trampoline.
userland_rt::domain_entry!();

const REG: u64 = DOMAIN_SERVICE_REGISTRY_SLOT;

/// The fill pattern: word `i` of `br_big.tmp` is `PATTERN | (i<<32)`
/// — the index rides the HIGH word so a data word's low 32 bits are
/// always 0, never aliasing the wire's masked `D3_OP_ERR` (0x37) check
/// (`PATTERN | 55` in the low-word form reads as a typed refusal).
const PATTERN: u64 = 0xB00D_0000_0000_0000;
/// 4 KiB = 512 words — exactly `D3_BULK_MAX`.
const FILE_WORDS: u64 = (D3_BULK_MAX / 8) as u64;

/// Bounded yield spin — the interleave window. TCG runs far slower
/// than hardware, so the pause is sized wide; the runner's
/// ORDER_PAIRS markers prove the shell's `cat` landed inside it.
const PAUSE_YIELDS: u64 = 1 << 21;

fn pause() {
    let mut i = 0u64;
    while i < PAUSE_YIELDS {
        yield_now();
        i += 1;
    }
}

/// Pack a name into the 4-word wire field without slice ops: unrolled
/// fixed indices keep panic sites (and the fmt machinery they pull)
/// out of the link — the 24-page spawn budget depends on it.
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
        words[wi] |= (byte as u64) << sh;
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

fn open(ep: u64, name: &str) -> Result<u64, u64> {
    let nw = name_words(name);
    let fd = call_words(ep, &[D3_VFS_OPEN, nw[0], nw[1], nw[2], nw[3], 0, 0, 0]);
    if err(fd) {
        Err(fd)
    } else {
        Ok(fd)
    }
}

/// CREATE `name` → fd or the typed ERR word (the write-provider's
/// mint path — `br_big.tmp` does not exist until this op).
fn create(ep: u64, name: &str) -> Result<u64, u64> {
    let nw = name_words(name);
    let fd = call_words(
        ep,
        &[D3_VFS_CREATE, nw[0], nw[1], nw[2], nw[3], 0, 0, 0],
    );
    if err(fd) {
        Err(fd)
    } else {
        Ok(fd)
    }
}

fn close_fd(ep: u64, fd: u64) {
    let _ = call_words(ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
}

fn seek_set(ep: u64, fd: u64) -> bool {
    // SEEK replies `D3_OP_ACK | new_off << 32` — check the low word.
    call_words(ep, &[D3_VFS_SEEK, fd, D3_VFS_SEEK_SET, 0, 0, 0, 0, 0]) & 0xffff_ffff
        == D3_OP_ACK
}

/// Drain an armed pull to `D3_OP_DONE`, checking each delivered word
/// against `PATTERN | ((first_idx + k) << 32)`.
/// Returns (words, mismatches).
fn pull_verify(ep: u64, first_idx: u64) -> (u64, u64) {
    let mut words = 0u64;
    let mut bad = 0u64;
    // a-d3-corr/F-D3-A-4: the bounded can't-know pull — same classify
    // shape as the hand-rolled leg (DONE / a bare ERR stops it; the
    // kernel error band lapses it), verified words count via `got`.
    pull_bounded(
        || call_words(ep, &[D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]),
        usize::MAX,
        d3_pull_word,
        |got, w| {
            if w != (PATTERN | ((first_idx + got as u64) << 32)) {
                bad += 1;
            }
            words = got as u64 + 1;
        },
    );
    (words, bad)
}

/// Pull at most `n` words off an armed pull (stops short of DONE —
/// the stream stays armed for the second half), pattern-verified.
fn pull_n_verify(ep: u64, first_idx: u64, n: u64) -> (u64, u64) {
    let mut words = 0u64;
    let mut bad = 0u64;
    while words < n {
        let w = call_words(ep, &[D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]);
        // a-d3-corr/F-D3-A-4: a deliberately partial pull can't route
        // through `pull_bounded` (its terminal read eats word n+1 and
        // would desync the resumed half) — the leg stays hand-bounded
        // but classifies through the shared alphabet: DONE / a bare
        // ERR stops it, the kernel error band lapses it.
        match d3_pull_word(w) {
            PullWord::Data => {}
            PullWord::Sentinel | PullWord::Lapsed => break,
        }
        if w != (PATTERN | ((first_idx + words) << 32)) {
            bad += 1;
        }
        words += 1;
    }
    (words, bad)
}

/// Count-only pull drain (bytes whose pattern is unknown — disk file).
fn pull_count(ep: u64) -> u64 {
    // a-d3-corr/F-D3-A-4: the bounded can't-know pull — `got` is the
    // data-word count ahead of whatever ended the drain.
    match pull_bounded(
        || call_words(ep, &[D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]),
        usize::MAX,
        d3_pull_word,
        |_, _| {},
    ) {
        PullDrain::Done { got, .. }
        | PullDrain::Ambiguous { got, .. }
        | PullDrain::Overrun { got, .. }
        | PullDrain::Lapsed { got } => got as u64,
    }
}

/// Unrolled 8-byte gather off the clamp-leg buffer — panic-site-free.
fn buf_word(buf: &[u8], base: usize) -> u64 {
    let mut w = 0u64;
    let mut k = 0usize;
    while k < 8 {
        let byte = match buf.get(base + k) {
            Some(&b) => b,
            None => 0,
        };
        w |= (byte as u64) << (k * 8);
        k += 1;
    }
    w
}

/// CREATE `tmp:br_big.tmp` and fill 4 KiB of `PATTERN | i` words —
/// 40-byte WRITE ops (`len` ≤ the write wire cap), 103 ops.
fn fill_big(ep: u64) -> u64 {
    let fd = match create(ep, "br_big.tmp") {
        Ok(fd) => fd,
        Err(w) => {
            print("[BR] create br_big err code=");
            print_dec(if d3_vfs_err_reply(w) { d3_vfs_err_code(w) } else { u64::MAX });
            print("\n");
            return 0;
        }
    };
    let mut wrote = 0u64;
    let mut word_idx = 0u64;
    while word_idx < FILE_WORDS {
        // Words 3..8 carry ≤40 payload bytes — write 5 words per op,
        // the tail op takes the remainder (512 % 5 = 2).
        let remaining = FILE_WORDS - word_idx;
        let n_words = if remaining < 5 { remaining } else { 5 };
        let len = n_words * 8;
        let w0 = PATTERN | (word_idx << 32);
        let w1 = PATTERN | ((word_idx + 1) << 32);
        let w2 = PATTERN | ((word_idx + 2) << 32);
        let w3 = PATTERN | ((word_idx + 3) << 32);
        let w4 = PATTERN | ((word_idx + 4) << 32);
        let r = call_words(
            ep,
            &[D3_VFS_WRITE, fd, len, w0, w1, w2, w3, w4],
        );
        if err(r) {
            print("[BR] fill write err code=");
            print_dec(if d3_vfs_err_reply(r) { d3_vfs_err_code(r) } else { u64::MAX });
            print(" at=");
            print_dec(wrote);
            print("\n");
            close_fd(ep, fd);
            return wrote;
        }
        wrote += len;
        word_idx += n_words;
    }
    close_fd(ep, fd);
    wrote
}

// Keep the caller's fd at offset zero for the remaining bulk-read checks.
fn create_full_probe(ep: u64, fd: u64) -> bool {
    let named = |op, name: &str| {
        let nw = name_words(name);
        call_words(ep, &[op, nw[0], nw[1], nw[2], nw[3], 0, 0, 0])
    };
    let stat_ok = || {
        if named(D3_VFS_STAT, "br_big.tmp") != D3_OP_CHUNK {
            return false;
        }
        let len = call_words(ep, &[D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]);
        let kind = call_words(ep, &[D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]);
        let end = call_words(ep, &[D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]);
        len == D3_BULK_MAX as u64 && kind == D3_VFS_TYPE_FILE && end == D3_OP_DONE
    };
    let absent = d3_vfs_err(D3_VFS_ERR_NOT_FOUND);
    // Spawned clients may query ATTR but cannot grant EXEC.
    let attrs = named(D3_VFS_ATTR, "br_big.tmp");
    if attrs != D3_OP_ACK || !stat_ok() || named(D3_VFS_STAT, "br_fd.tmp") != absent {
        return false;
    }

    let mut extra = [u64::MAX; D3_VFS_MAX_FDS - 1];
    let mut full = true;
    for slot in &mut extra {
        match open(ep, "br_big.tmp") {
            Ok(h) => *slot = h,
            Err(_) => full = false,
        }
    }
    let mut ok = full;
    if full {
        let refusal = Err(d3_vfs_err(D3_VFS_ERR_TOO_MANY_FDS));
        // Name validation still wins over capacity, including empty names.
        ok &= create(ep, "") == Err(d3_vfs_err(D3_VFS_ERR_MALFORMED));
        ok &= create(ep, "br_big.tmp\0x") == Err(d3_vfs_err(D3_VFS_ERR_MALFORMED));
        ok &= create(ep, "br_big.tmp") == refusal;
        ok &= create(ep, "br_fd.tmp") == refusal;
        ok &= stat_ok();
        ok &= named(D3_VFS_ATTR, "br_big.tmp") == attrs;
        let still_absent = named(D3_VFS_STAT, "br_fd.tmp") == absent;
        ok &= still_absent;
        // Read through a spare fd: the original cursor must stay at zero.
        if call_words(
            ep,
            &[D3_VFS_READ_BULK, extra[0], D3_BULK_MAX as u64, 0, 0, 0, 0, 0],
        ) == D3_OP_CHUNK
        {
            let (words, bad) = pull_verify(ep, 0);
            ok &= words == FILE_WORDS && bad == 0;
        } else {
            ok = false;
        }
        ok &= call_words(ep, &[D3_VFS_SEEK, fd, D3_VFS_SEEK_CUR, 0, 0, 0, 0, 0])
            == D3_OP_ACK;
        if !still_absent {
            // Clean a leaked name on a broken server, never a pre-existing file.
            let _ = named(D3_VFS_DELETE, "br_fd.tmp");
        }

        let released = call_words(ep, &[D3_VFS_CLOSE, extra[0], 0, 0, 0, 0, 0, 0])
            == D3_OP_ACK;
        extra[0] = u64::MAX;
        ok &= released;
        if released {
            // Reuse the name: the file table can already be full on repeat runs.
            ok &= fill_big(ep) == D3_BULK_MAX as u64;
        }
    }
    for h in extra {
        if h != u64::MAX {
            ok &= call_words(ep, &[D3_VFS_CLOSE, h, 0, 0, 0, 0, 0, 0]) == D3_OP_ACK;
        }
    }
    ok
}

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    print("[BR] alive\n");
    let rdi = entry_rdi();
    if rdi != DDENV_MAP_VADDR {
        print("[BR] BR_RDI_MISMATCH rdi=");
        print_hex(rdi);
        print("\n");
        park();
    }
    if !corroborate_ddenv_zero(rdi) {
        print("[BR] FAIL reason=ddenv-not-claims-free\n");
        park();
    }
    print("[BR] domain-arm corroborated\n");

    let ep_v = lookup_service(REG, "vfs", 512);
    let ep_t = lookup_service(REG, "tmpfs", 512);
    let ep_b = lookup_service(REG, "blk", 512);
    print("[BR] lookup vfs=");
    print_hex(ep_v);
    print(" tmpfs=");
    print_hex(ep_t);
    print(" blk=");
    print_hex(ep_b);
    print("\n");
    if ep_v == u64::MAX || ep_t == u64::MAX || ep_b == u64::MAX {
        print("[BR] FAIL reason=provider-absent\n");
        park();
    }

    // Refusal leg: READ_BULK on vfs before HELLO — the session gate
    // answers `no-session` on the wire, typed, before any op dispatch.
    let r = call_words(
        ep_v,
        &[D3_VFS_READ_BULK, 0, D3_BULK_MAX as u64, 0, 0, 0, 0, 0],
    );
    print("[BR] refusal pre-session code=");
    print_dec(if d3_vfs_err_reply(r) { d3_vfs_err_code(r) } else { u64::MAX });
    print("\n");

    let bound_v = hello(ep_v);
    let bound_t = hello(ep_t);
    print("[BR] bound vfs=");
    print_dec(bound_v as u64);
    print(" tmpfs=");
    print_dec(bound_t as u64);
    print("\n");
    if !bound_v || !bound_t {
        print("[BR] FAIL reason=bind-refused\n");
        park();
    }

    // Fill `tmp:br_big.tmp` with the 4 KiB word-indexed pattern.
    let wrote = fill_big(ep_t);
    print("[BR] fill wrote=");
    print_dec(wrote);
    print("\n");

    let fd_t = match open(ep_t, "br_big.tmp") {
        Ok(fd) => fd,
        Err(w) => {
            print("[BR] FAIL reason=reopen-refused code=");
            print_dec(if d3_vfs_err_reply(w) { d3_vfs_err_code(w) } else { u64::MAX });
            print("\n");
            park();
        }
    };

    if wrote != D3_BULK_MAX as u64 || !create_full_probe(ep_t, fd_t) {
        print("[BR] FAIL reason=create-full\n");
        let _ = call_words(ep_t, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
        let _ = call_words(ep_v, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
        print("[BR] epochs-released\n");
        print("[BR] parked\n");
        park();
    }
    print("[BR] create-full no-mutation=1 recovered=1\n");

    // The READ op's own gates on the bulk alphabet: len==0 →
    // malformed; a foreign handle → bad-handle.
    let r = call_words(ep_t, &[D3_VFS_READ_BULK, fd_t, 0, 0, 0, 0, 0, 0]);
    print("[BR] refusal len0 code=");
    print_dec(if d3_vfs_err_reply(r) { d3_vfs_err_code(r) } else { u64::MAX });
    print("\n");
    let r = call_words(
        ep_t,
        &[D3_VFS_READ_BULK, 77, D3_BULK_MAX as u64, 0, 0, 0, 0, 0],
    );
    print("[BR] refusal bad-handle code=");
    print_dec(if d3_vfs_err_reply(r) { d3_vfs_err_code(r) } else { u64::MAX });
    print("\n");

    // Same-fd leg: chunked READ(512) pulls words 0..63; READ_BULK on
    // the SAME fd then serves words 64..511 — the cursor is the fd's
    // own, so nothing re-reads and nothing skips.
    let r = call_words(ep_t, &[D3_VFS_READ, fd_t, 512, 0, 0, 0, 0, 0]);
    if r != D3_OP_CHUNK {
        print("[BR] FAIL reason=chunked-not-served\n");
        park();
    }
    let (cw, cb) = pull_verify(ep_t, 0);
    let r = call_words(
        ep_t,
        &[D3_VFS_READ_BULK, fd_t, D3_BULK_MAX as u64, 0, 0, 0, 0, 0],
    );
    if r != D3_OP_CHUNK {
        print("[BR] FAIL reason=bulk-not-served\n");
        park();
    }
    let (bw, bb) = pull_verify(ep_t, cw);
    print("[BR] samefd chunked=");
    print_dec(cw);
    print(" bulk=");
    print_dec(bw);
    print(" verified=");
    print_dec((cb == 0 && bb == 0) as u64);
    print("\n");

    // Interleave leg: SEEK back to 0, arm a 512-word bulk pull, take
    // half, then pause while the shell's `cat tmp:br_big.tmp` runs a
    // SECOND session's bulk read of the same file — on resume the
    // staged words still verify (independent windows per requester).
    if !seek_set(ep_t, fd_t) {
        print("[BR] FAIL reason=seek-refused\n");
        park();
    }
    let r = call_words(
        ep_t,
        &[D3_VFS_READ_BULK, fd_t, D3_BULK_MAX as u64, 0, 0, 0, 0, 0],
    );
    if r != D3_OP_CHUNK {
        print("[BR] FAIL reason=interleave-arm-refused\n");
        park();
    }
    let (hw, hb) = pull_n_verify(ep_t, 0, FILE_WORDS / 2);
    print("[BR] pull-armed half=");
    print_dec(hw);
    print("\n");
    pause();
    let (rw, rb) = pull_verify(ep_t, hw);
    print("[BR] resumed-pull words=");
    print_dec(rw);
    print(" verified=");
    print_dec((hb == 0 && rb == 0) as u64);
    print("\n");

    // Clamp leg: a request for MORE than the band serves the band's
    // worth — len=8192 clamps to D3_BULK_MAX=4096 — and drains through
    // the userland_rt helper end-to-end.
    if !seek_set(ep_t, fd_t) {
        print("[BR] FAIL reason=seek2-refused\n");
        park();
    }
    static mut BUF: [u8; D3_BULK_MAX] = [0; D3_BULK_MAX];
    let buf = unsafe { &mut *(&raw mut BUF) };
    match vfs_read_bulk(ep_t, fd_t, (D3_BULK_MAX * 2) as u64, buf) {
        Ok(n) => {
            let mut bad = 0u64;
            let mut i = 0usize;
            while (i as u64) < n / 8 {
                if buf_word(buf, i * 8) != (PATTERN | ((i as u64) << 32)) {
                    bad += 1;
                }
                i += 1;
            }
            print("[BR] clamp requested=8192 served=");
            print_dec(n);
            print(" verified=");
            print_dec((bad == 0) as u64);
            print("\n");
        }
        Err(code) => {
            print("[BR] FAIL reason=clamp-refused code=");
            print_dec(code);
            print("\n");
        }
    }
    close_fd(ep_t, fd_t);

    // blk-door refusal: the raw provider door doesn't serve the vfs
    // band — HELLO prints its own verdict (the mounted vfs provider
    // already holds the blk session, so a second bind is refused:
    // hello=0 is the honest answer) — and READ_BULK itself still
    // meets the wildcard arm's (untyped) ERR on the wire.
    let hb = call_words(ep_b, &[D3_OP_HELLO, 0, 0, 0, 0, 0, 0, 0]);
    print("[BR] blk-door hello=");
    print_dec((hb == D3_OP_ACK) as u64);
    print("\n");
    let r = call_words(
        ep_b,
        &[D3_VFS_READ_BULK, 0, D3_BULK_MAX as u64, 0, 0, 0, 0, 0],
    );
    print("[BR] refusal blk-door code=");
    // a-d3-corr/F-D3-A-6: `err_code` only decodes an actual ERR
    // reply — a lapse/garbage answer prints `u64::MAX` (no code),
    // never a fabricated code.
    print_dec(if d3_vfs_err_reply(r) {
        d3_vfs_err_code(r)
    } else {
        u64::MAX
    });
    print("\n");

    // vfs same-fd leg (count-only — disk bytes carry no known
    // pattern): chunked 512 B then bulk on the same fd; the pulled
    // word counts must add to the 768-byte file exactly (one honest
    // position on the blk-backed provider too).
    if let Ok(fd_v) = open(ep_v, "multisector.bin") {
        let r = call_words(ep_v, &[D3_VFS_READ, fd_v, 512, 0, 0, 0, 0, 0]);
        let cw = if r == D3_OP_CHUNK { pull_count(ep_v) } else { 0 };
        let r = call_words(
            ep_v,
            &[D3_VFS_READ_BULK, fd_v, D3_BULK_MAX as u64, 0, 0, 0, 0, 0],
        );
        let bw = if r == D3_OP_CHUNK { pull_count(ep_v) } else { 0 };
        print("[BR] vfs samefd chunked=");
        print_dec(cw);
        print(" bulk=");
        print_dec(bw);
        print("\n");
        close_fd(ep_v, fd_v);
    } else {
        print("[BR] vfs samefd skipped\n");
    }

    // Release both epochs — the shell's own legs that follow never
    // see `sessions-full` because of this program.
    let _ = call_words(ep_t, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
    let _ = call_words(ep_v, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
    print("[BR] epochs-released\n");

    print("[BR] parked\n");
    park()
}
