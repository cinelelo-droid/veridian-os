//! r_w25_audit_syscall_boundary2 -- lane w25-audit-syscall-boundary2
//! (branch devin/1791660682-w25-audit-syscall-boundary2): the
//! record-only hostile audit of the syscall door boundary pinned at
//! the branch's own base `2fcdfc2094a6be8e3670163d34f7918db88260ed`
//! (the origin/wave1-integration tip the lane rides on; slash and
//! dash aliases equal at dispatch; the audited SHA is the pinned base
//! itself, the window above it is records-only).
//!
//!   * Scope: every dispatcher arm and cfg branch of
//!     kernel/src/syscall/mod.rs (~94 selector arms SYS_YIELD..
//!     SYS_VM_VCPU_INIT plus the `_` catch-all), the bound-interrupt /
//!     MSI machinery of abi.rs (BOUND_INTERRUPTS, MsiVectorSet,
//!     ORPHANED_MSI_ROUTES, PENDING_IRQ_DELIVERIES, drain/unbind/reap
//!     sweeps), the door helpers of helpers.rs (cptr lookup + typed
//!     gates, user addr/entry/stack/rflags validators, recv-output
//!     sinks, send-cap resolvers), the r01b trace hook and the
//!     telemetry page, with shared/src/syscall_abi.rs as the selector/
//!     error mirror -- 6 files, 13,980 lines deep-walked; cap/space,
//!     sched, usercopy, iommu and vm callees traced read-only.
//!   * Verdicts: 0c / 1M / 0m / 2n -- F-SB2-1 (M)
//!     reap_dead_bound_interrupts' evict predicate drops the route
//!     identity the class2-r3 heal added to the sibling drain sweep
//!     (a snapshot->evict window kills a live re-minted binding and
//!     frees a recycled vector beside an armed IRTE); F-SB2-2 (n)
//!     SYS_IRQ_ACK runs consult -> authority -> act across a dropped
//!     hold; F-SB2-3 (n) ORPHANED_MSI_ROUTES' doc claims an ISR
//!     producer that no longer exists.
//!   * Findings F-SB2-1..3 in
//!     `docs/tracku/reviews/w25-audit-syscall-boundary2.md` +
//!     `docs/tracku/AUDIT_FINDINGS.md`
//!     `### w25-audit-syscall-boundary2`; the TRACK-U END row is
//!     `| w25-audit-syscall-boundary2 |`; the contract sidecar
//!     `kernel/logs/solo-integration/w25-audit-syscall-boundary2.cmd.txt`
//!     rides the lane window. The three expected-red defect_sb2_*
//!     test fns pin each finding's healed shape; the defect-site
//!     needle appears only inside them plus the census counter
//!     below.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const DOC: &str = "docs/tracku/reviews/w25-audit-syscall-boundary2.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w25_audit_syscall_boundary2.rs";
    const SYSCALL_ABI: &str = "kernel/src/syscall/abi.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const SYSCALL_HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const SYSCALL_TRACE: &str = "kernel/src/syscall/r01b3_trace.rs";
    const SYSCALL_TELEMETRY: &str = "kernel/src/syscall/telemetry.rs";
    const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
    const BASE: &str = "2fcdfc2094a6be8e3670163d34f7918db88260ed";
    /// Frozen end of the lane's authored window: the content commit.
    /// The records-pin commit that fills this constant rides above it
    /// and is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "174b56b2c3b631e41a7bfad32e50ee7a4dfea629";

    /// The deep-walk census set (6 files) -- the recount runs over
    /// exactly this list, so the doc's totals are re-derivable and
    /// the coverage claim is self-verifying.
    const SCOPE: &[&str] = &[
        "kernel/src/syscall/abi.rs",
        "kernel/src/syscall/helpers.rs",
        "kernel/src/syscall/mod.rs",
        "kernel/src/syscall/r01b3_trace.rs",
        "kernel/src/syscall/telemetry.rs",
        "shared/src/syscall_abi.rs",
    ];

    /// wc-style line count under the merge26 convention: lossy
    /// decode, `'\n'` count +1 when the last line is unterminated.
    fn wc_loc(rel: &str) -> u64 {
        let b = std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let t = String::from_utf8_lossy(&b);
        t.matches('\n').count() as u64 + u64::from(!t.is_empty() && !t.ends_with('\n'))
    }

    fn dir_loc(dir: &str) -> u64 {
        let mut total = 0u64;
        let mut stack = vec![repo_root().join(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    let rel = p
                        .strip_prefix(repo_root())
                        .expect("under root")
                        .to_string_lossy()
                        .to_string();
                    total += wc_loc(&rel);
                }
            }
        }
        total
    }

    #[test]
    fn audit_doc_exists_and_pins_sha() {
        let d = read_anchor(DOC);
        for needle in [
            "w25-audit-syscall-boundary2",
            "2fcdfc2094",
            "0c / 1M / 0m / 2n",
            "F-SB2-1",
            "F-SB2-3",
            "Honest negatives",
            "13,980",
            "Coverage matrix",
            "## Gates",
        ] {
            assert!(d.contains(needle), "review doc missing {needle}");
        }
    }

    /// AUDIT_FINDINGS carries the lane section with all three rows
    /// recorded Status OPEN.
    #[test]
    fn findings_rows_present() {
        let f = read_anchor(FINDINGS);
        assert!(
            f.contains("### w25-audit-syscall-boundary2"),
            "AUDIT_FINDINGS missing ### w25-audit-syscall-boundary2"
        );
        let sec = f.find("### w25-audit-syscall-boundary2").expect("section");
        let tail = &f[sec..];
        for n in 1..=4 {
            let row = format!("| F-SB2-{n} |");
            let at = tail.find(&row).unwrap_or_else(|| panic!("missing {row}"));
            let line = tail[at..].lines().next().expect("row line");
            let want = "| OPEN |";
            assert!(
                line.ends_with(want) || line.ends_with("| MERGED |"),
                "F-SB2-{n} row not {want}/MERGED: {line}"
            );
        }
    }

    /// Lexical recount over the 6-file spine matches the doc's
    /// coverage claims; drift flips this pin red.
    #[test]
    fn lexical_spine_recount() {
        let total: u64 = SCOPE.iter().map(|f| wc_loc(f)).sum();
        assert_eq!(SCOPE.len(), 6, "scope file count drifted");
        assert_eq!(total, 13_980, "scope line census drifted");
    }

    /// F-SB2-1 (M): `reap_dead_bound_interrupts`'s evict predicate
    /// matches only (irq, notification.cdt_node, cdt_gen) -- the
    /// class2-r3 heal added `msi` to the sibling drain sweep for this
    /// exact re-mint race, but the reap sweep kept the weaker
    /// predicate: a claim teardown + rebind in the snapshot->evict
    /// window makes the sweep evict a LIVE binding, the stale route's
    /// owner verdict fails so its IRTE stays armed, and the
    /// unconditional vector free releases a vector plausibly recycled
    /// to the new binding. Healed shape: the reap's `same_entry`
    /// carries the route identity like the drain's does.
    #[test]
    fn defect_sb2_1_reap_evict_lacks_route_identity() {
        let s = read_anchor(SYSCALL_ABI);
        let f = s
            .find("pub fn reap_dead_bound_interrupts")
            .expect("fn drifted");
        let w = &s[f..s.len().min(f + 9_000)];
        let p = w.find("let same_entry").expect("predicate drifted");
        let end = w[p..].find("if same_entry").expect("use drifted");
        // Comments stripped: a `msi` mention in prose must not satisfy
        // the pin -- the healed shape is the production comparator
        // clause itself, plus a handler/claim identity leg closing the
        // INTx re-mint residual (`msi == None` on both sides cannot
        // distinguish A' from A there).
        let stripped: String = w[p..p + end]
            .lines()
            .map(|l| l.split("//").next().unwrap_or(""))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            stripped.contains("entry.msi == bound.msi"),
            "F-SB2-1 healed: the reap evict predicate carries the msi comparator clause"
        );
        assert!(
            stripped.contains("handler") || stripped.contains("claim"),
            "F-SB2-1 healed: the predicate pins handler/claim identity (INTx ABA residual)"
        );
    }

    /// F-SB2-2 (n): both SYS_IRQ_ACK arms snapshot the binding under
    /// one `without_interrupts` consult, then run the authority check
    /// and the act (`msi_rearm` / `ioapic::unmask`) outside the hold
    /// -- a teardown + rebind in the gap lets a stale consult act on a
    /// recycled vector or a now-unbound line. `without_interrupts`
    /// alone is NOT the heal: IF=0 only serializes the local CPU, so
    /// cross-CPU teardown still lands between consult and act. The
    /// healed shape is a serialized re-validation of the registry
    /// entry's identity under `BOUND_INTERRUPTS` fused with the act
    /// (the same guard that serializes mint/evict). `msi_rearm` is
    /// only `MSI_VECTORS.lock().is_allocated(vector)` -- it writes no
    /// hardware, so a "re-arm vector" narration is wrong.
    #[test]
    fn defect_sb2_2_irq_ack_consult_act_toctou() {
        let s = read_anchor(SYSCALL_MOD);
        let mut at = 0usize;
        let mut sites = 0usize;
        while let Some(off) = s[at..].find("abi::irq_ack_allowed(&bound, &interrupt_cap)") {
            let call = at + off;
            let span = &s[call..s.len().min(call + 800)];
            let act = span
                .find("msi_rearm(")
                .or_else(|| span.find("unmask("))
                .expect("act drifted");
            let between = &span[..act];
            assert!(
                between.contains("BOUND_INTERRUPTS"),
                "F-SB2-2 healed: binding identity re-validated under the registry guard fused with the act"
            );
            sites += 1;
            at = call + 1;
        }
        assert_eq!(sites, 2, "SYS_IRQ_ACK ack sites drifted");
    }

    /// F-SB2-4 (n): the F-IO-2 hardware-revert verdict is folded into
    /// `release_msi_route`'s return -- `false` on owner-loss AND on
    /// IEC-failure (band slot still freed, authored IRTE potentially
    /// cached). Two downstream callers discard it: the claim-teardown
    /// sweep (`let _released` :1469) and the dead-binding reap
    /// (:1557), each then freeing the vector unconditionally -- a
    /// rebind can re-mint the vector while the stale IRTE still
    /// delivers into it. The sibling drain gates the free on the
    /// verdict (:1181-1183) -- owner-safe is not hardware-revert-safe.
    /// Healed shape: the `MSI_VECTORS.free` is gated on the release
    /// verdict at both sites.
    #[test]
    fn defect_sb2_4_verdict_discard_vector_free() {
        let s = read_anchor(SYSCALL_ABI);
        let mut at = 0usize;
        let mut sites = 0usize;
        while let Some(off) =
            s[at..].find("let _released = crate::iommu::release_msi_route(&route);")
        {
            let p = at + off;
            let w = &s[p..s.len().min(p + 200)];
            assert!(
                !w.contains("MSI_VECTORS.lock().free(route.vector)"),
                "F-SB2-4 healed: the vector free is gated on the release verdict"
            );
            sites += 1;
            at = p + 1;
        }
        assert_eq!(sites, 2, "verdict-discard sites drifted");
    }

    /// F-SB2-3 (n): `ORPHANED_MSI_ROUTES`'s doc claims "the ISR pushes
    /// to this queue bare" -- post-F-EXPIRQ-REV-3 the ISR only queues
    /// PendingIrqDelivery; `orphan_msi_route`'s sole caller is the
    /// thread-side drain, so the documented ISR producer does not
    /// exist. Healed shape: the stale claim is corrected (or the take
    /// is made IRQ-atomic to match the documented contract).
    #[test]
    fn defect_sb2_3_orphan_queue_doc_stale_isr_claim() {
        let s = read_anchor(SYSCALL_ABI);
        assert!(
            !s.contains("ISR pushes to this queue bare"),
            "F-SB2-3 healed: the orphan-queue doc no longer claims an ISR producer"
        );
    }

    /// The defected shapes, verbatim at pin time (green).
    #[test]
    fn defective_sites_verbatim_at_pin() {
        let a = read_anchor(SYSCALL_ABI);
        let f = a
            .find("pub fn reap_dead_bound_interrupts")
            .expect("fn drifted");
        let w = &a[f..a.len().min(f + 9_000)];
        let p = w.find("let same_entry").expect("predicate drifted");
        let end = w[p..].find("if same_entry").expect("use drifted");
        let pred = &w[p..p + end];
        assert!(pred.contains("entry.irq == bound.irq"));
        assert!(pred.contains("entry.notification.cdt_gen == bound.notification.cdt_gen"));
        let stripped: String = pred
            .lines()
            .map(|l| l.split("//").next().unwrap_or(""))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !stripped.contains("msi"),
            "pin-time defect: the reap predicate lacks route identity"
        );
        assert!(!stripped.contains("handler") && !stripped.contains("claim"));
        // The sibling sweep was already healed -- pin the contrast.
        assert!(a.contains("reg.msi == entry.msi"));
        assert!(a.contains("queued.msi == entry.msi"));
        assert!(a.contains("ISR pushes to this queue bare"));
        // F-SB2-2 verbatim: consult under without_interrupts, hold
        // dropped at the unwrap, authority+act outside -- and no
        // BOUND_INTERRUPTS re-validation between the check and the act.
        let m = read_anchor(SYSCALL_MOD);
        let call = m
            .find("abi::irq_ack_allowed(&bound, &interrupt_cap)")
            .expect("ack drifted");
        let w2 = &m[call.saturating_sub(1_600)..call];
        let atomic = w2.rfind("without_interrupts").expect("atomic");
        let unwrap = w2.rfind("let Some(bound) = bound else").expect("unwrap");
        assert!(
            unwrap > atomic,
            "pin-time defect: the authority check runs after the hold dropped"
        );
        let span = &m[call..call + 800];
        let act = span
            .find("msi_rearm(")
            .or_else(|| span.find("unmask("))
            .expect("act");
        assert!(!span[..act].contains("BOUND_INTERRUPTS"));
        // F-SB2-4 verbatim: two verdict-discard sites, each with the
        // unconditional free adjacent; the drain sibling gates it.
        assert_eq!(
            a.matches("let _released = crate::iommu::release_msi_route(&route);")
                .count(),
            2
        );
        assert!(a.contains("if crate::iommu::release_msi_route(&route) {"));
    }

    /// Verified-clean surfaces pinned green -- if a future lane moves
    /// any of these the honest-negative list in the doc must move too.
    #[test]
    fn honest_negatives_hold() {
        let a = read_anchor(SYSCALL_ABI);
        for n in [
            "reg.msi == entry.msi",
            "queued.msi == entry.msi",
            "fn drain_orphaned_msi_routes",
            "release_msi_route(&route)",
            "ORPHANED_MSI_ROUTES_MAX",
            "pub const SYS_VM_VCPU_INIT: u64 = 94;",
        ] {
            assert!(a.contains(n), "honest-negative drifted: {n}");
        }
        let h = read_anchor(SYSCALL_HELPERS);
        for n in [
            "u8::try_from(raw)",
            "W^X policy forbids WRITE+EXEC mappings",
            "USER_RFLAGS_ALLOWED_BITS | USER_RFLAGS_REQUIRED_BITS",
            "too many extra caps (max 3)",
            "fn resolve_send_caps",
        ] {
            assert!(h.contains(n), "honest-negative drifted: {n}");
        }
        let m = read_anchor(SYSCALL_MOD);
        for n in [
            "SYS_WAIT: r15 deadline unsupported",
            "t.syscall_frame = 0;",
            "arm_ipc_timeout_from_frame",
            "no free allowed_io_ranges slots in TCB",
        ] {
            assert!(m.contains(n), "honest-negative drifted: {n}");
        }
        let t = read_anchor(SYSCALL_TELEMETRY);
        for n in ["if cpu < 4", "TELEMETRY_PHYS_FRAME"] {
            assert!(t.contains(n), "honest-negative drifted: {n}");
        }
        let tr = read_anchor(SYSCALL_TRACE);
        for n in ["SEQUENCE.fetch_add", "queue_lengths"] {
            assert!(tr.contains(n), "honest-negative drifted: {n}");
        }
        let sh = read_anchor(SHARED_ABI);
        for n in [
            "pub const SYS_VM_VCPU_INIT: u64 = 94;",
            "pub const SYS_YIELD: u64 = 0;",
            "pub const SYS_SEND: u64 = 1;",
        ] {
            assert!(sh.contains(n), "honest-negative drifted: {n}");
        }
    }

    /// The census numbers re-derived live at the pin point -- the
    /// asserted equals the live recount including this lane's own
    /// admits (+1 row, +1 decl, +this file's defect sites).
    #[test]
    fn census_re_derived_at_pin_point() {
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_254, /* Re-aim (w25-audit-syscall-boundary2) merge-799ba63ef: 1_253 at merged tip +1 this row */
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_468, /* Re-aim (w25-audit-syscall-boundary2) merge-799ba63ef: 1_467 at merged tip +1 this decl */
            "pub mod decl census"
        );
        let src =
            std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src")).expect("src dir");
        let mut sites = 0usize;
        for e in src {
            let p = e.expect("dirent").path();
            if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                let t = std::fs::read_to_string(&p).expect("src file");
                sites += t.matches("fn defect_").count();
            }
        }
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(mine, 6, "4 defect pins + 2 self-referential needles");
        assert_eq!(
            sites,
            1_577 + mine, /* Re-aim (w25-audit-syscall-boundary2) merge-799ba63ef: merged tip 1_577 (+8 sibling pins) live */
            "defect-site census drifted"
        );
        assert_eq!(
            dir_loc("kernel/src"),
            175_270,
            /* Re-aim (w25-audit-syscall-boundary2): live recount at frozen base */
            "kernel/src total loc"
        );
    }

    /// Zero production bytes changed: the lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (docs + tracker
    /// + pin + lib.rs + .gitignore + evidence + sidecar).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let root = repo_root();
        let out = Command::new("git")
            .args(["diff", "--name-only", BASE, LANE_HEAD])
            .current_dir(&root)
            .output()
            .expect("git diff");
        let names = String::from_utf8(out.stdout).expect("utf8");
        let allowed = [DOC, FINDINGS, TRACKER, SELF_RS, LIB, GITIGNORE];
        for line in names.lines() {
            assert!(
                allowed.contains(&line)
                    || line.starts_with("kernel/logs/w25-audit-syscall-boundary2/")
                    || line == "kernel/logs/solo-integration/w25-audit-syscall-boundary2.cmd.txt",
                "production byte drifted into the audit window: {line}"
            );
        }
    }

    /// Bookkeeping: TRACK-U END row + lib.rs x3 admits + .gitignore
    /// negations + evidence files; END asserts hatch on any successor
    /// landing.
    #[test]
    fn lane_records_admitted() {
        let track = read_anchor(TRACKER);
        assert!(
            track.contains("| w25-audit-syscall-boundary2 |"),
            "TRACK-U missing | w25-audit-syscall-boundary2 | END row"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_w25_audit_syscall_boundary2\""),
            "lib.rs MODS missing r_w25_audit_syscall_boundary2"
        );
        assert!(
            lib.contains("pub mod r_w25_audit_syscall_boundary2;"),
            "lib.rs missing END decl pub mod r_w25_audit_syscall_boundary2;"
        );
        let last_decl = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .map(|l| {
                l.trim() == "pub mod r_w25_audit_syscall_boundary2;" || crate::successor_admits(l)
            });
        assert_eq!(
            last_decl,
            Some(true),
            "lib.rs last pub mod is neither this lane's decl nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/w25-audit-syscall-boundary2/**/*.{log,txt}",
            "!kernel/logs/w25-audit-syscall-boundary2/**/*.log",
            "!kernel/logs/w25-audit-syscall-boundary2/**/*.txt",
            "!kernel/logs/solo-integration/w25-audit-syscall-boundary2.cmd.txt",
        ] {
            assert!(gi.contains(n), ".gitignore missing {n}");
        }
        let ev = anchor_path("kernel/logs/w25-audit-syscall-boundary2");
        assert!(ev.join("census.txt").exists());
        assert!(ev.join("sites.txt").exists());
        assert!(ev.join("suite.log").exists());
        assert!(
            anchor_path("kernel/logs/solo-integration/w25-audit-syscall-boundary2.cmd.txt")
                .exists(),
            "sidecar missing"
        );
    }

    /// US-ASCII on every file this lane adds (doc, pin, evidence,
    /// sidecar) -- the record contract is byte-clean.
    #[test]
    fn added_files_ascii() {
        for rel in [
            DOC,
            SELF_RS,
            "kernel/logs/w25-audit-syscall-boundary2/census.txt",
            "kernel/logs/w25-audit-syscall-boundary2/sites.txt",
            "kernel/logs/w25-audit-syscall-boundary2/suite.log",
            "kernel/logs/solo-integration/w25-audit-syscall-boundary2.cmd.txt",
        ] {
            let b =
                std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
            assert!(b.iter().all(|&c| c < 0x80), "non-ASCII byte in {rel}");
        }
    }
}
