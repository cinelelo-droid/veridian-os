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

// Snapshot-based refresh could reinstall revoked permissions.
#[cfg(test)]
pub(crate) fn assert_current_ioport_refresh() {
    use crate::source_pins::read_anchor;

    fn function(src: &str, sig: &str) -> String {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        // Column-zero close accepts both LF and CRLF without widening the body.
        let end = tail.find("\n}").expect("function close missing") + 2;
        tail[..end]
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .flat_map(str::chars)
            .filter(|c| !c.is_whitespace())
            .collect()
    }

    let sched = read_anchor("kernel/src/sched/scheduler.rs");
    assert_eq!(
        function(&sched, "pub(crate) fn refresh_current_ioport_ranges()"),
        concat!(
            "pub(crate)fnrefresh_current_ioport_ranges(){",
            "crate::arch::x86_64::interrupts::without_interrupts(||{",
            "letcpu=crate::mm::tlb::current_cpu_index();",
            "letq=CORE_QUEUES[cpu].lock();",
            "ifletSome(current_idx)=q.current{",
            "letthread=THREADS[current_idx].lock();",
            "ifletSome(entry)=thread.as_ref(){",
            "crate::arch::x86_64::tss::replace_local_ioport_ranges(cpu,&entry.tcb.allowed_io_ranges,);",
            "return;}}",
            "crate::arch::x86_64::tss::replace_local_ioport_ranges(cpu,&[]);",
            "});}"
        ),
        "refresh must install under IRQ/CORE/THREADS protection, deny absent entries, and never silently skip an invalid CPU"
    );
    let tss = read_anchor("kernel/src/arch/x86_64/tss.rs");
    assert_eq!(
        function(&tss, "pub(crate) fn replace_local_ioport_ranges("),
        concat!(
            "pub(crate)fnreplace_local_ioport_ranges(cpu:usize,ranges:&[Option<(u16,u16)>]){",
            "unsafe{CORE_TSS[cpu].replace_ioport_ranges(ranges);}}"
        ),
        "local TSS leaf must use the explicit CPU without topology/lock acquisition or a silent fallback"
    );
}

// Reusing request ranges after releasing grant locks can restore revoked ports.
#[cfg(test)]
pub(crate) fn assert_ioport_enable_refresh(arm: &str) {
    let code: String = arm
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .flat_map(str::chars)
        .filter(|c| !c.is_whitespace())
        .collect();
    assert!(
        code.contains(concat!(
            "grant_io_range(tcb,start,end)});drop(space);",
            "matchresult{Some(Ok(()))=>{crate::serial::uart_claim_poll();",
            "scheduler::refresh_current_ioport_ranges();0}"
        )),
        "ENABLE must close THREADS, drop CAP_SPACE, then poll and refresh only on success"
    );
    assert_eq!(
        code.matches("scheduler::refresh_current_ioport_ranges();").count(),
        1
    );
    assert!(
        !code.contains("enable_io_port("),
        "ENABLE must not apply the request snapshot"
    );
    assert_current_ioport_refresh();
}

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
            "pub const fn ioport_range_intersects_com1(start: u16, end: u16) -> bool {",
            "start <= COM1_PORT_LAST && end >= COM1_PORT_FIRST",
        ] {
            assert!(
                ser.contains(needle), /* Re-aim (succ-table): exact at merged truth via the central table */
                "serial.rs missing: {needle}"
            );
        }
    }

    /// The gate: claimed → bounded ring; unclaimed → byte-identical TX.
    /// The unclaimed arm is the TCG evidence channel of record.
    #[test]
    fn gate_diverts_to_held_ring_unclaimed_byte_identical() {
        let ser = read_anchor(SERIAL);
        let body = flat(fn_body(
            &ser,
            "fn write_str(&mut self, s: &str) -> fmt::Result {",
        ));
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
        let emit = flat(fn_body(
            &ser,
            "fn emit_oldest_first(&self, mut emit: impl FnMut(&[u8])) {",
        ));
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
            "tcb.allowed_io_ranges.iter().flatten().any(|&(start,end)|ioport_range_intersects_com1(start,end))",
            "holder=Some(tid);break;",
        ] {
            assert!(
            poll.contains(needle) /* Re-aim (succ-table): exact at merged truth via the central table */ /* Re-aim (a-wave4-corr) */ /* Re-aim (a-wave4-corr) */, "poll scan drifted — {needle}");
        }
    }

    /// Hook census: `uart_claim_poll()` fires from every site that can
    /// install or drop a COM1-covering range — 4 in syscall/mod.rs
    /// (SYS_IOPORT_ENABLE success arm + recompute_ioport_ranges's
    /// single post-hold exit + both self-test set_cspace sites), 1 in
    /// sched/mod.rs (the ipc probe's set_cspace), 2 in scheduler.rs
    /// (configure's set_cspace + delete_thread_impl), zero elsewhere in
    /// kernel/src.
    ///
    /// wave4-r2-corr (W4CR-1): the census is MECHANICAL — every
    /// live-thread `allowed_io_ranges` writer must be followed by a
    /// poll inside a bounded window, and the only exemptions are
    /// writes on a not-yet-installed `Tcb` (empty->empty) and the
    /// field's own mutation inside `set_cspace` (whose live callers
    /// poll). A merge that drops a call site trips this test; there
    /// is no "maintained inside a hold" — `uart_claim_poll` takes
    /// per-slot THREADS locks and can only ever run post-hold.
    #[test]
    fn hook_site_census() {
        const CALL: &str = "crate::serial::uart_claim_poll()";
        const WINDOW: usize = 2200;
        let modrs = read_anchor(MODRS);
        let sched = read_anchor(SCHED);
        let sched_mod = read_anchor("kernel/src/sched/mod.rs");
        let tcb = read_anchor("kernel/src/sched/tcb.rs");
        // Re-aim (wave4-r2-corr): mod.rs 0 -> 4 (ENABLE arm + recompute
        // chokepoint + self-test install + self-test restore), total
        // 2 -> 7, and the pin now reaches every writer mechanically.
        assert_eq!(
            modrs.matches(CALL).count(),
            4,
            "syscall/mod.rs poll-site count drifted"
        );
        assert_eq!(
            sched.matches(CALL).count(),
            2,
            "scheduler.rs poll-site count drifted"
        );
        assert_eq!(
            sched_mod.matches(CALL).count(),
            1,
            "sched/mod.rs poll-site count drifted"
        );
        // Whole-kernel census: the call lives in exactly these files.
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
                            p.ends_with("syscall/mod.rs")
                                || p.ends_with("sched/scheduler.rs")
                                || p.ends_with("sched/mod.rs"),
                            "uart_claim_poll outside the pinned files: {p:?}"
                        );
                        total += n;
                    }
                }
            }
        }
        assert_eq!(total, 7, "kernel/src poll-site census drifted");
        // Site 1: inside the SYS_IOPORT_ENABLE grant-success arm,
        // BEFORE the TSS bitmap makes the granted ports drivable — a
        // grant-side mark never follows a driven byte.
        let arm_start = modrs.find("SYS_IOPORT_ENABLE =>").expect("arm lost");
        let arm_end = modrs[arm_start..]
            .find("SYS_INTERRUPT_BIND =>")
            .map(|i| arm_start + i)
            .expect("next arm lost");
        let arm = &modrs[arm_start..arm_end];
        assert_eq!(
            arm.matches(CALL).count(),
            1,
            "SYS_IOPORT_ENABLE arm lost its poll"
        );
        let poll_at = arm.find(CALL).expect("poll lost");
        let tss_at = arm.find("scheduler::refresh_current_ioport_ranges();")
            .expect("local TSS refresh lost");
        assert!(
            poll_at < tss_at,
            "the claim mark must precede the current thread's TSS refresh"
        );
        super::assert_ioport_enable_refresh(arm);
        // The poll runs post-hold: CAP_SPACE dropped before it.
        let drop_at = arm.find("drop(space)").expect("space drop lost");
        assert!(
            drop_at < poll_at,
            "the poll must run after CAP_SPACE is released"
        );
        // Site 2: recompute_ioport_ranges's one post-hold exit — the
        // single chokepoint every revoke/move/destroy/teardown caller
        // funnels through.
        let rec = fn_body(&modrs, "pub(crate) fn recompute_ioport_ranges() {");
        assert_eq!(
            rec.matches(CALL).count(),
            1,
            "recompute_ioport_ranges no longer re-polls at its exit"
        );
        let rec_drop = rec.rfind("drop(space)").expect("recompute drop lost");
        let rec_poll = rec.rfind(CALL).expect("recompute poll lost");
        assert!(
            rec_drop < rec_poll,
            "the sweep's poll must run after CAP_SPACE is released"
        );
        assert!(flat(rec).ends_with(
            "drop(space);crate::serial::uart_claim_poll();scheduler::refresh_current_ioport_ranges();"
        ), "the sweep must finish with post-hold poll then current-thread TSS refresh");
        // Mechanical invariant: every writer of a live thread's
        // `allowed_io_ranges` reaches a poll within WINDOW bytes.
        // `enclosing` is the text from the site's enclosing fn decl
        // line to the site — its first line names the fn.
        fn enclosing<'a>(src: &'a str, pos: usize) -> &'a str {
            const HEADS: [&str; 10] = [
                "fn ",
                "pub fn ",
                "pub(crate) fn ",
                "pub(self) fn ",
                "pub(super) fn ",
                "const fn ",
                "unsafe fn ",
                "pub const fn ",
                "pub unsafe fn ",
                "async fn ",
            ];
            let mut start = 0usize;
            for (i, _) in src[..pos].match_indices('\n') {
                let ls = i + 1;
                let s = src[ls..pos].lines().next().unwrap_or("").trim_start();
                if HEADS.iter().any(|h| s.starts_with(h)) {
                    start = ls;
                }
            }
            &src[start..pos]
        }
        let sources: [(&str, &String); 4] = [
            (MODRS, &modrs),
            (SCHED, &sched),
            ("kernel/src/sched/mod.rs", &sched_mod),
            ("kernel/src/sched/tcb.rs", &tcb),
        ];
        // (a) `.set_cspace(` on a live thread — the two constructor
        //     sites write a not-yet-installed Tcb whose ranges are
        //     empty either way (exempt iff the enclosing fn is a
        //     thread constructor AND `Tcb::new` precedes the call).
        for (path, src) in &sources {
            for m in src.match_indices(".set_cspace(") {
                let pos = m.0;
                let win = enclosing(src, pos);
                let decl = win.lines().next().unwrap_or("");
                let fresh_ctor = decl.contains("fn create_user_thread")
                    || decl.contains("fn create_managed_user_thread");
                if fresh_ctor {
                    assert!(
                        win.contains("Tcb::new"),
                        "{path}:{pos}: set_cspace exemption needs a fresh Tcb::new"
                    );
                    continue;
                }
                assert!(
                    src[pos..(pos + WINDOW).min(src.len())].contains(CALL),
                    "{path}:{pos}: live-thread set_cspace has no uart_claim_poll within {WINDOW}B"
                );
            }
        }
        // (b) `allowed_io_ranges =` full-table writes — the in-method
        //     clear inside `Tcb::set_cspace` is covered transitively by
        //     its callers' polls; every other site polls post-hold.
        for (path, src) in &sources {
            for m in src.match_indices("allowed_io_ranges = ") {
                let pos = m.0;
                let decl = enclosing(src, pos).lines().next().unwrap_or("");
                if decl.contains("fn set_cspace") {
                    continue; // the method's live callers poll (a)
                }
                assert!(
                    src[pos..(pos + WINDOW).min(src.len())].contains(CALL),
                    "{path}:{pos}: allowed_io_ranges write has no uart_claim_poll within {WINDOW}B"
                );
            }
        }
        // (b2) `.cspace_root = ` direct field writes — a root write
        //      outside `set_cspace` leaves stale ranges bound to the
        //      new root (the R-CLASS-REV-CORR-1-5 bug shape): every
        //      such site is either inside `fn set_cspace` or within
        //      WINDOW of a poll. (The `.` prefix excludes `let
        //      cspace_root = …` bindings.)
        for (path, src) in &sources {
            for m in src.match_indices(".cspace_root = ") {
                let pos = m.0;
                let decl = enclosing(src, pos).lines().next().unwrap_or("");
                if decl.contains("fn set_cspace") {
                    continue;
                }
                assert!(
                    src[pos..(pos + WINDOW).min(src.len())].contains(CALL),
                    "{path}:{pos}: direct cspace_root write has no uart_claim_poll within {WINDOW}B"
                );
            }
        }
        // (c) `grant_io_range(` — exactly one call site (the fused
        //     ENABLE arm); its success path polls (site 1 asserts the
        //     arm carries it).
        assert_eq!(
            modrs.matches("grant_io_range(tcb").count(),
            1,
            "grant_io_range gained a second call site — poll it"
        );
        // delete-side: the erased slot's ranges die with it — the
        // `*thread = None` site in scheduler.rs reaches a poll.
        let del = sched.find("*thread = None").expect("slot erasure lost");
        assert!(
            sched[del..(del + WINDOW).min(sched.len())].contains(CALL),
            "thread-slot erasure lost its release-side poll"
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
        let mp = ser
            .find("macro_rules! serial_print")
            .expect("serial_print lost");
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
                || last_mod.trim() == "pub mod r_pdpt_corr;" /* Re-aim (pdpt-corr) */ || crate::successor_admits(last_mod.trim()) /* Re-aim (merge class-rrc) */ || last_mod.trim() == "pub mod r_wave5_corr;" || last_mod.trim() == "pub mod r_vfscore_rev1;" || last_mod.trim() == "pub mod r_g27;", /* Re-aim (g27) */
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
                || last_row.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last_row), /* Re-aim (merge class-rrc) */
            "the last row is not this lane's or a successor's"
        ); // Re-aim (g25)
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
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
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
                        let has = |needle: &[u8]| line.windows(needle.len()).any(|w| w == needle);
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
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
            /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — re-measure and re-aim"
         /* heal (w25-heal-derived, r_u4::kernel_recount_measured): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
