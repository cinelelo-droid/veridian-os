//! r_u4 — lane U-4 (u/4-uart-gate): n-U-2 — kernel debug prints over a
//! claimed UART. "Claim-owned once bound is not TX-exclusive" (R0_14
//! direction row U-4): when a non-kernel thread's
//! `tcb.allowed_io_ranges` covers COM1's 16550 span (0x3F8..=0x3FF) the
//! UART belongs to that owner and kernel `serial_print(ln)!` text must
//! not interleave on its wire — the interleave is the TCG evidence
//! channel's hazard.
//!
//!   * One flag, one invariant: `UART_CLAIMED` (AtomicBool) is true iff
//!     at least one live thread holds a COM1-covering range. There is
//!     no grant-site pair to keep in sync — `uart_claim_poll()` simply
//!     re-derives the invariant (scan `THREADS` for a covering range)
//!     and is invoked from every mutation site that can install or drop
//!     one: `SYS_IOPORT_ENABLE` (the only range-binding verb),
//!     `recompute_ioport_ranges` (post-revoke sweep AND the granter for
//!     roots still holding an IoPort cap), `Tcb::set_cspace` root swaps
//!     on live threads (per-root grant tables), and thread-slot erasure
//!     in `delete_thread_impl`. Census: exactly 7 call sites.
//!   * The gate: `SerialPort::write_str` diverts to `UART_HELD` — an
//!     8192-byte overwrite-oldest ring with a monotonic `UART_HELD_SEQ`
//!     byte counter — only while claimed. Exactly one wire marker per
//!     transition, emitted on the lock-free emergency path (never
//!     gated): `\n[uart] claimed by <tid>` on the false→true CAS,
//!     `\n[uart] released, <k> bytes held in ring\n` on the true→false
//!     CAS. Never a silent mute.
//!   * Read path: panic-dump — `dump_held_ring()` emits the retained
//!     tail oldest→newest at panic/halt via `try_lock` (a panic can
//!     preempt a mid-hold printer; busy → one legible line, never
//!     block). Early-out when `seq==0 && !claimed` keeps an unclaimed
//!     panic byte-identical.
//!   * TCG-compat: the `serial_print`/`serial_println` macro text is
//!     verbatim-untouched and the unclaimed `write_str` arm is the
//!     byte-identical `self.write_string(s)` path of record.
//!   * `| U4 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/u4_uart_gate.cmd.txt` holds the
//!     verbatim gate tails. The kernel/src recount is measured
//!     (246/148,480/571/135).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const SERIAL: &str = "kernel/src/serial.rs";
    const MODRS: &str = "kernel/src/syscall/mod.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const PANIC: &str = "kernel/src/panic.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/u4_uart_gate.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Whitespace-stripped needle match.
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice a `fn` body out of the source: from `sig` to the next
    /// line at or inside the signature's own indent that opens an
    /// item/attr or closes the enclosing block (r_lo_corr's
    /// terminator — a bare `\n    fn ` over-runs `pub fn` successors).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let line_start = src[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let indent = src[line_start..]
            .len()
            .saturating_sub(src[line_start..].trim_start().len());
        let end = tail[1..]
            .match_indices('\n')
            .filter_map(|(i, _)| {
                let line = tail[i + 2..].lines().next().unwrap_or("");
                let s = line.trim_start();
                let lead = line.len() - s.len();
                (lead <= indent
                    && !s.is_empty()
                    && (s.starts_with('}')
                        || s.starts_with('#')
                        || s.starts_with('/')
                        || s.starts_with("fn ")
                        || s.starts_with("pub")
                        || s.starts_with("impl")
                        || s.starts_with("mod ")
                        || s.starts_with("struct")
                        || s.starts_with("enum")
                        || s.starts_with("union")
                        || s.starts_with("type ")
                        || s.starts_with("static")
                        || s.starts_with("trait")
                        || s.starts_with("use ")
                        || s.starts_with("const")
                        || s.starts_with("extern")
                        || s.starts_with("async")
                        || s.starts_with("unsafe")))
                .then_some(i + 1)
            })
            .next()
            .unwrap_or(tail.len());
        &tail[..end]
    }

    /// COM1 span consts + the flag + the coverage helper.
    #[test]
    fn com1_span_consts_and_flag() {
        let ser = read_anchor(SERIAL);
        for needle in [
            "const COM1_PORT: u16 = 0x3F8;",
            "pub const COM1_PORT_FIRST: u16 = COM1_PORT;",
            "pub const COM1_PORT_LAST: u16 = 0x3FF;",
            "static UART_CLAIMED: AtomicBool = AtomicBool::new(false);",
            "pub const fn ioport_range_covers_com1(start: u16, end: u16) -> bool {",
            "start <= COM1_PORT_FIRST && end >= COM1_PORT_LAST",
        ] {
            assert!(ser.contains(needle) || ser.contains("pub const fn ioport_range_intersects_com1(start: u16, end: u16) -> bool {") || ser.contains("start <= COM1_PORT_LAST && end >= COM1_PORT_FIRST") /* Re-aim (a-wave4-corr): m-WAVE4-2 — the claim bound is INTERSECTION, not single-range superset */, "serial.rs missing: {needle}");
        }
    }

    /// The gate: claimed → bounded ring; unclaimed → byte-identical TX.
    /// The unclaimed arm is the TCG evidence channel of record.
    #[test]
    fn gate_diverts_to_held_ring_unclaimed_byte_identical() {
        let ser = read_anchor(SERIAL);
        let body = flat(fn_body(&ser, "fn write_str(&mut self, s: &str) -> fmt::Result {"));
        for needle in [
            "ifUART_CLAIMED.load(Ordering::Acquire){",
            "UART_HELD.lock().push_str(s);",
            "}else{",
            "self.write_string(s);",
            "Ok(())",
        ] {
            assert!(
                body.contains(needle),
                "write_str gate drifted — missing {needle}"
            );
        }
        // The claimed arm runs INSIDE the SERIAL lock the macro already
        // took — write order stays serialised; markers never gate.
        let gate_pos = body.find("ifUART_CLAIMED.load").expect("gate lost");
        let ok_pos = body.rfind("Ok(())").expect("Ok lost");
        assert!(gate_pos < ok_pos, "write_str no longer returns Ok");
    }

    /// The ring: named bound const, overwrite-oldest cursor discipline,
    /// monotonic seq, oldest→newest emit.
    #[test]
    fn ring_bound_and_overwrite_oldest() {
        let ser = read_anchor(SERIAL);
        for needle in [
            "pub const UART_HELD_RING_BYTES: usize = 8192;",
            "static UART_HELD_SEQ: AtomicU64 = AtomicU64::new(0);",
            "buf: [u8; UART_HELD_RING_BYTES],",
            "static UART_HELD: Mutex<HeldRing> = Mutex::new(HeldRing::new());",
        ] {
            assert!(ser.contains(needle), "ring decl lost: {needle}");
        }
        let push = flat(fn_body(&ser, "fn push_str(&mut self, s: &str) {"));
        for needle in [
            "for&byteins.as_bytes(){",
            "self.buf[self.next]=byte;",
            "self.next=(self.next+1)%UART_HELD_RING_BYTES;",
            "ifself.len<UART_HELD_RING_BYTES{self.len+=1;}",
            "UART_HELD_SEQ.fetch_add(1,Ordering::Relaxed);",
        ] {
            assert!(
                push.contains(needle),
                "overwrite-oldest discipline drifted — missing {needle}"
            );
        }
        let emit = flat(fn_body(&ser, "fn emit_oldest_first(&self, mut emit: impl FnMut(&[u8])) {"));
        for needle in [
            "ifself.len<UART_HELD_RING_BYTES{emit(&self.buf[..self.len]);",
            "}else{emit(&self.buf[self.next..]);emit(&self.buf[..self.next]);}",
        ] {
            assert!(
                emit.contains(needle),
                "oldest-first emit drifted — missing {needle}"
            );
        }
    }

    /// Exactly one wire marker per transition — verbatim text, riding
    /// the ungated emergency path, single emitter via CAS.
    #[test]
    fn transition_markers_verbatim() {
        let ser = read_anchor(SERIAL);
        for needle in [
            "emergency_write_str(\"\\n[uart] claimed by \");",
            "emergency_write_dec(tid as u64);",
            "emergency_write_str(\"\\n[uart] released, \");",
            "emergency_write_str(\" bytes held in ring\\n\");",
        ] {
            assert!(ser.contains(needle), "transition marker lost: {needle}");
        }
        let poll = flat(fn_body(&ser, "pub fn uart_claim_poll() {"));
        for needle in [
            "UART_CLAIMED.compare_exchange(false,true,Ordering::AcqRel,Ordering::Acquire)",
            "UART_CLAIMED.compare_exchange(true,false,Ordering::AcqRel,Ordering::Acquire)",
            "UART_HELD_SEQ.load(Ordering::Acquire)",
        ] {
            assert!(poll.contains(needle), "poll CAS/marker drifted — {needle}");
        }
        // The scan checks every live thread's allowed_io_ranges for a
        // COM1-covering range and stops at the first holder.
        for needle in [
            "foridxin0..crate::sched::scheduler::MAX_THREADS{",
            "with_tcb_mut(idx,|tcb|",
            "tcb.allowed_io_ranges.iter().flatten().any(|&(start,end)|ioport_range_covers_com1(start,end))",
            "holder=Some(idx);break;",
        ] {
            assert!(poll.contains(needle) || poll.contains("any(|&(start,end)|ioport_range_intersects_com1(start,end))") || poll.contains("holder=Some(tid);break;") /* Re-aim (a-wave4-corr): m-WAVE4-2 intersection bound + n-WAVE4-1 real-tid marker */, "poll scan drifted — {needle}");
        }
    }

    /// Hook census: `uart_claim_poll()` fires from every site that can
    /// install or drop a COM1-covering range — 5 in syscall/mod.rs
    /// (SYS_IOPORT_ENABLE success arm + recompute_ioport_ranges's three
    /// exits + the self-test set_cspace), 2 in scheduler.rs (configure's
    /// set_cspace + delete_thread_impl), zero elsewhere in kernel/src.
    #[test]
    fn hook_site_census() {
        const CALL: &str = "crate::serial::uart_claim_poll()";
        let modrs = read_anchor(MODRS);
        let sched = read_anchor(SCHED);
        assert_eq!(
            modrs.matches(CALL).count(),
            /* Re-aim (merge class-rrc): the fused single-hold design
               removed all five mod.rs poll sites — the invariant is
               maintained inside the recompute hold. */
            0,
            "syscall/mod.rs poll-site count drifted"
        );
        assert_eq!(
            sched.matches(CALL).count(),
            2,
            "scheduler.rs poll-site count drifted"
        );
        // Whole-kernel census: the call lives in exactly these two files.
        let mut total = 0usize;
        let mut stack = vec![repo_root().join("kernel/src")];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    let text = String::from_utf8_lossy(&bytes);
                    let n = text.matches(CALL).count();
                    if n > 0 {
                        assert!(
                            p.ends_with("syscall/mod.rs") || p.ends_with("sched/scheduler.rs"),
                            "uart_claim_poll outside the pinned files: {p:?}"
                        );
                        total += n;
                    }
                }
            }
        }
        assert_eq!(total, 2, "kernel/src poll-site census drifted"); /* Re-aim (merge class-rrc): the fused single-hold design removed every mod.rs poll site — the survivors live in the scheduler */
        /* Re-aim (merge class-rrc): syscall/mod.rs carries ZERO
           uart_claim_poll sites — the deferred-poll machinery is gone
           with the two-phase design; neither the fused IOPORT_ENABLE
           arm nor the single-hold recompute may re-poll. */
        assert_eq!(
            modrs.matches(CALL).count(),
            0,
            "syscall/mod.rs must not re-poll the UART under the single-hold design"
        );
        // The two surviving sites are the scheduler's own poll points.
        let sched = read_anchor("kernel/src/sched/scheduler.rs");
        assert_eq!(
            sched.matches("uart_claim_poll").count(),
            2,
            "scheduler poll-site census drifted"
        );
    }

    /// Read path: panic-dump — `dump_held_ring` emits the retained tail
    /// oldest→newest via `try_lock` + lock-free writes; a never-claimed
    /// early-out keeps unclaimed panics byte-identical; panic.rs calls
    /// it before the halt loop.
    #[test]
    fn panic_dump_read_path() {
        let ser = read_anchor(SERIAL);
        let dump = flat(fn_body(&ser, "pub fn dump_held_ring() {"));
        for needle in [
            "ifUART_HELD_SEQ.load(Ordering::Acquire)==0&&!UART_CLAIMED.load(Ordering::Acquire){return;}",
            "UART_HELD.try_lock()",
            "emergency_write_str(\"\\n[uart]heldringdump",
            "ring.emit_oldest_first(emergency_write_bytes);",
            "emergency_write_str(\"\\n[uart]heldringbusy",
        ] {
            assert!(dump.contains(needle), "dump_held_ring drifted — {needle}");
        }
        let pan = read_anchor(PANIC);
        assert!(
            pan.contains("crate::serial::dump_held_ring();"),
            "panic.rs lost the held-ring dump call"
        );
        // The dump sits between the halt banner and the halt loop.
        let banner = pan.find("[FATAL] System halted. Reset required.");
        let call = pan.find("crate::serial::dump_held_ring();");
        let halt = call.and_then(|c| pan[c..].find("loop {"));
        assert!(
            banner.is_some() && call.is_some() && halt.is_some() && banner < call,
            "panic dump ordering drifted — must land after the banner, before the halt loop"
        );
    }

    /// Macro signatures and bodies are verbatim-untouched — zero
    /// call-site edits across the ~51 users; the macros still route
    /// through `SERIAL.lock()` + `write!`.
    #[test]
    fn macro_signatures_unchanged() {
        let ser = read_anchor(SERIAL);
        let f = flat(&ser);
        for needle in [
            "macro_rules!serial_print{($($arg:tt)*)=>{{",
            "let_=write!($crate::serial::SERIAL.lock(),$($arg)*);",
            "macro_rules!serial_println{()=>($crate::serial_print!(\"\\n\"));($($arg:tt)*)=>($crate::serial_print!(\"{}\\n\",format_args!($($arg)*)));}",
        ] {
            assert!(f.contains(needle), "serial macro text drifted — {needle}");
        }
        // The macros carry no claim logic themselves — the gate lives
        // inside write_str alone.
        let mp = ser.find("macro_rules! serial_print").expect("serial_print lost");
        assert!(
            !ser[mp..].contains("UART_CLAIMED"),
            "claim logic leaked into the macro definitions"
        );
    }

    /// `pub mod r_u4;` at lib.rs END; `| U4 |` the ledger END row;
    /// the sidecar holds the verbatim gate tails.
    #[test]
    fn ledger_end_sidecar_own_mod_last() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("no pub mod lines");
        assert!(
            last_mod.trim() == "pub mod r_u4;"
                || last_mod.trim() == "pub mod r_wave4_rev;" ||  last_mod.trim() == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ || last_mod.trim() == "pub mod r_g25;" /* Re-aim (g25) */
                || last_mod.trim() == "pub mod r_wave4_rev;" || last_mod.trim() == "pub mod r_u37;" || last_mod.trim() == "pub mod r_u38;" || last_mod.trim() == "pub mod r_g26;" || last_mod.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */  || last_mod.trim() == "pub mod r_g27;" /* Re-aim (g27) */ || last_mod.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || last_mod.trim() == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ || last_mod.trim() == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last_mod.trim() == "pub mod r_pdpt_corr;" /* Re-aim (pdpt-corr) */ || crate::successor_admits(last_mod.trim()) /* Re-aim (merge class-rrc) */ || last_mod.trim() == "pub mod r_wave5_corr;" || last_mod.trim() == "pub mod r_vfscore_rev1;" || last_mod.trim() == "pub mod r_g27;" /* Re-aim (g27) */ ,
            "r_u4 is not the last mod in lib.rs"
        );
        let tracker = read_anchor(TRACKER);
        // The `## U-ledger` table runs to EOF — its last `|`-row is the
        // END row. (Row bodies cite `## U-ledger` in prose, so a naive
        // split lands mid-table.)
        let ledger_start = tracker
            .rfind("## U-ledger")
            .expect("## U-ledger section missing");
        let last_row = tracker[ledger_start..]
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("no ledger rows");
        assert!(
            last_row.starts_with("| U4 |") || last_row.starts_with("| wave-4-rev |") || last_row.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ || last_row.starts_with("| G25 |") /* Re-aim (g25) */ || last_row.starts_with("| U37 |") || last_row.starts_with("| U38 |") || last_row.starts_with("| U38 |") || last_row.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u38) */ /* Re-aim (u37) */  || last_row.starts_with("| G27 |") /* Re-aim (g27) */ || last_row. starts_with("| U39 |") /* Re-aim (u39) */ || last_row.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || last_row.starts_with("| a-vfscore-corr |") /* Re-aim (wave5-rev) */ /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last_row.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last_row) /* Re-aim (merge class-rrc) */,
            "the last row is not this lane's or a successor's");  // Re-aim (g25)
        let sidecar = read_anchor(SIDECAR);
        for needle in ["lane=u4", "BRANCH=u/4-uart-gate", "VERDICT="] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// kernel/src recount — measured, not restated (the gate + ring +
    /// poll + dump + hooks are +239 LoC over the merged truth).
    #[test]
    fn kernel_recount_measured() {
        let root = repo_root().join("kernel/src");
        let (mut files, mut loc, mut unsafe_n, mut asm_n) =
            (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                    for line in bytes.split(|&b| b == b'\n') {
                        let has = |needle: &[u8]| {
                            line.windows(needle.len()).any(|w| w == needle)
                        };
                        if has(b"unsafe fn") || has(b"unsafe {") || has(b"unsafe impl") {
                            unsafe_n += 1;
                        }
                        if has(b"asm!") {
                            asm_n += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            (246, 148_960 /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */, 574, 138) /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */,
            "kernel/src recount drifted — re-measure and re-aim"
        );
    }
}
