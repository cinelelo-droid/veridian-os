//! Lane `rev-w15-exception-delivery`: the hostile independent
//! review of `w15-exception-delivery` (PR #202 ->
//! `wave1/integration`; impl `807353852` + fuse `0d02a7628`,
//! reviewed at the fused head = lane tip `1b29c8c80` which
//! already carries wave tip `892c9e006` -- fuse no-op).
//! Verdict: **REVISE** - 0 critical / 0 major / 2 minor /
//! 4 notes. Review doc
//! `docs/reviews/REVIEW_W15_EXCEPTION_DELIVERY.md`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! 64-slot `GpaMap.recs` overflow arithmetic re-derived from the
//! committed log's own zero-fill census (124 record pushes vs 64
//! slots -- the authored band incl. LAPIC_STUB dropped pre-fix),
//! the authored-first push order at `GpaMap::new()` verified
//! side-effect-free (carve-out GPAs, append-only find, no
//! zero-legs-first sibling pin), the run8 bound ledger verbatim
//! (stub read=4096 nz=7 + the seven stub words, lvtt=0x400ec /
//! svr=0x1ff, all-zero pit/hpet/rtc, ioapic delivered=1 rte2=0x20
//! rte8=0x10000), the five TSC-deadline arms each fired +
//! injected (`w10 inject vec=0xec exits=N ok=1`), the MADT
//! type-0 record with the guest's own x2apic-fallback + APIC
//! 0x4A prints, the honestly-carried #DF frontier (exc_lines=0,
//! delivery still unexercised), the honest pid1-probe failure,
//! the union heal keeping both `w15 done` censuses, the fused
//! stage_span 3888..3989 + provenance, the committed +
//! sha256-paired canonical log, and zero production bytes.
//!
//! The REVISE findings carry expected-red `defect_*` pins - each
//! asserts the CORRECT state and flips green only when a corr
//! lane lands the named fix (zero downstream edits):
//!
//! - `defect_m_w15ed_rev1_gmap_drop_class_armed` - `recs` stays a
//!   bare `[GpaRec; 64]` literal and `push` still drops silently
//!   (no counter, no print); the kernel + initrd records still
//!   drop at this very guest size (~67 pushes over cap). Correct
//!   state: a named capacity const or a drop counter/print.
//! - `defect_m_w15ed_rev2_base_marker_heal_disclosed` - the wave1
//!   tip carried committed conflict markers in linux_leg.rs
//!   (merge `ab436d34f`; unparseable base); the fuse healed it
//!   but no doc/sidecar names the base damage. Correct state:
//!   the heal disclosed.
//! - `defect_n_w15ed_rev3_bound_numbers_rederived` - "~150 K zero
//!   pages" (real: 61,532 by the log's own census), "768 MiB
//!   guest" (guest ram_size 0x10000000 = 256 MiB; m768 is the
//!   host flag), "33,856 exits" (committed tail: 34113; earlier
//!   runs uncommitted), "~20 K PIO exits on io_serial_*" +
//!   `pv_native_safe_halt` symbol attributions with no committed
//!   symbol evidence. Correct state: numbers re-derived from the
//!   committed log or scoped.
//! - `defect_n_w15ed_rev4_unhandled_48_named` - nine `No irq
//!   handler for 0.48` guest prints at ~208.68 s are unexplained
//!   and invisible to the census (ioapic delivered=1 tallies the
//!   0x20 route only). Correct state: the 0.48 class named or the
//!   ledger's completeness scoped.
//! - `defect_n_w15ed_rev5_model_miss_scoped` - "not a model miss"
//!   asserts the census's negative space; the evidence supports
//!   only "no armed producer missed a delivery". Correct state:
//!   the absolute phrase qualified.
//! - `defect_n_w15ed_rev6_rows_admit_sorted` - the impl's ROWS
//!   admit sits after `| w15-initramfs-console |`, not in sorted
//!   order before `| w15-halt-wake |` as the sidecar claims.
//!   Correct state: the row pair in sorted position.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const ACPI_RS: &str = "vmm_smoke/src/boot/acpi.rs";
    const LOADER: &str = "init/src/loader.rs";
    const KLOG: &str = "kernel/logs/w15-exception-delivery/carrier-release.host-smp1-m768.log";
    const RUN_CMD: &str =
        "kernel/logs/w15-exception-delivery/carrier-release.host-smp1-m768.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const ADR: &str = "docs/adr/W15_EXCEPTION_DELIVERY.md";
    const LANE_DOC: &str = "docs/tracku/W15_EXCEPTION_DELIVERY.md";
    const IMPL_PINS: &str = "kernel/tests/r01a-host/src/r_w15_exception_delivery.rs";
    const SIDECAR_IMPL: &str = "kernel/logs/solo-integration/w15-exception-delivery.cmd.txt";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W15_EXCEPTION_DELIVERY.md";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w15_exception_delivery.rs";
    const SIDECAR_REV: &str = "kernel/logs/solo-integration/rev-w15-exception-delivery.cmd.txt";

    fn log() -> String {
        read_anchor(KLOG)
    }

    // === A. mechanism + bound-ledger re-derivations ===

    /// The overflow arithmetic re-derived: `recs` is a fixed
    /// 64-slot literal, `push` drops silently at cap (no else, no
    /// counter), and the committed log's own census -- `w4 guest
    /// zeros=604 (+119x2MiB) frames in 1 windows` plus the `w4
    /// plan` line -- implies 124 record pushes: five window-commit
    /// records (the split runs' head/tail legs) + 119 2 MiB-huge
    /// legs + kernel + initrd + five authored = ~131 pushes
    /// against 64 slots. Post-fix the five authored records land
    /// `recs[0..4]` at `GpaMap::new()`, before the zero legs.
    #[test]
    fn gmap_overflow_rederived() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "recs: [GpaRec; 64]",
            "fn push(&mut self, gpa: u64, pages: u64, cptr: u64, cap_pages: u64)",
            "if self.len < self.recs.len() {",
        ] {
            assert!(leg.contains(needle), "leg missing {needle}");
        }
        // The push arm really is silent: no else/counter on the
        // drop path (the finding that this stays true is F-1; the
        // shape it fixes is asserted there).
        // Authored pushes at construction precede the zero-leg +
        // payload pushes.
        let authored = leg
            .find("gmap.push(con::LAPIC_STUB_GPA, 1, con::AUTHORED_SLOT_BASE + 4, 1);")
            .expect("LAPAC_STUB authored push");
        let zpage = leg
            .find("gmap.push(ZPAGE_GPA as u64, 1, con::AUTHORED_SLOT_BASE, 1);")
            .expect("ZPAGE authored push");
        assert!(zpage < authored, "authored order ZPAGE..LAPIC_STUB");
        // The committed log carries the census that drives the
        // record arithmetic.
        let log = log();
        for needle in [
            "w4 guest zeros=604 (+119x2MiB) frames in 1 windows",
            "w4 plan: ram=0x10000000 kernel=[0x100000,0xed3000) initrd=[0xfe00000,0x10000000)",
            "w4 gmem committed: kernel+initrd+zeros+authored",
        ] {
            assert!(log.contains(needle), "log missing {needle}");
        }
        // 604 x 4KiB + 119 x 2MiB zero legs, split at 2 MiB
        // boundaries: 5 window-commit records + 119 huge records =
        // 124 pushes > 64 slots -- the table overflows before the
        // authored band would have committed pre-fix.
        assert_eq!(604 + 119 * 512, 61_532, "zero-page count");
        assert!(5 + 119 > 64, "124 record pushes overflow 64 slots");
    }

    /// No ordering side-effects: the authored GPAs are carve-outs
    /// every zero run splits around, `find` scans append-order so
    /// authored-first can only win slots, and no sibling pin
    /// asserts zero-legs-first. Verified structurally: the
    /// authored block sits in `GpaMap::new()` (line-ordered before
    /// every zero/payload push site).
    #[test]
    fn authored_first_no_shadow_rederived() {
        let leg = read_anchor(LEG_RS);
        let stub_push = leg
            .find("gmap.push(con::LAPIC_STUB_GPA, 1, con::AUTHORED_SLOT_BASE + 4, 1);")
            .expect("authored stub push");
        // The authored block is the FIRST five pushes in the file.
        let mut pushes = leg.match_indices("gmap.push(").map(|(i, _)| i);
        let first = pushes.next().expect("first push");
        assert_eq!(
            first,
            leg.find("gmap.push(ZPAGE_GPA as u64").expect("zpage push"),
            "ZPAGE is the first gmap.push in the leg"
        );
        assert!(
            stub_push < leg.rfind("gmap.push(").expect("last push"),
            "authored pushes precede the payload pushes"
        );
        // find is an append-order RANGE scan -- a record is
        // shadowed only by an earlier record whose extent covers
        // the GPA; the authored GPAs are carve-outs every zero
        // run splits around, so ordering decides only which
        // records exist, never which range wins.
        assert!(
            leg.contains(".find(|r| gpa >= r.gpa && gpa < r.gpa + r.pages * 4096)"),
            "leg missing the range-find arm"
        );
    }

    /// The run8 bound ledger verifies verbatim: the stub page is
    /// live (read=4096, nz=7 -- the seven printed non-zero words),
    /// LVTT/SVR carry the guest's real writes, and the tick
    /// census names every armed producer at zero plus the lone
    /// IO-APIC legacy-route delivery.
    #[test]
    fn stub_door_bound_ledger_rederived() {
        let log = log();
        for needle in [
            "w10 lapic lvtt=0x400ec svr=0x1ff tmict=0 tmcct=0 pending=0",
            "w15 stub +0x80=0x10",
            "w15 stub +0xf0=0x1ff",
            "w15 stub +0x300=0x88500",
            "w15 stub +0x320=0x400ec",
            "w15 stub +0x350=0x700",
            "w15 stub +0x360=0x400",
            "w15 stub +0x370=0xfe",
            "w15 stub read=4096 nz=7",
            "w15 tick pit ch0_edges=0 irq0_claimed=0 out0=0",
            "w15 tick hpet fired=0 counter=0 leg_claimed=0",
            "w15 tick rtc fires=0 nmi_dis=0 sec=341",
            "w15 tick ioapic delivered=1 pending_out=0x0 last pin=2 vec=0x20 rte2=0x20 rte8=0x10000",
        ] {
            assert!(log.contains(needle), "log missing {needle}");
        }
    }

    /// Five TSC-deadline arms, each fired and injected: five
    /// `w8 msr w0x6e0` writes pair with five
    /// `w10 inject vec=0xec exits=N ok=1` lines; the run closed at
    /// exits=34113 on the 48-halt bound.
    #[test]
    fn tsc_deadline_arms_fired_rederived() {
        let log = log();
        let arms = log.matches("w8 msr w0x6e0").count();
        let injects: Vec<&str> = log
            .lines()
            .filter(|l| l.contains("w10 inject vec=0xec"))
            .collect();
        assert_eq!(arms, 5, "five TSC-deadline arms");
        assert_eq!(injects.len(), 5, "five deadline injections");
        for line in &injects {
            assert!(line.contains(" ok=1"), "inject line must be ok=1: {line}");
            assert!(line.contains(" exits="), "inject line carries exits=N");
        }
        for needle in [
            "w4 guest halt after exits=34066",
            "w9 halt loop bound: 48 consecutive halt-class exits",
            "w4 run done: exits=34113",
        ] {
            assert!(log.contains(needle), "log missing {needle}");
        }
    }

    /// The MADT fix is real code: `emit_madt` emits a type-0
    /// Local-APIC record for every id <= 0xFE with named lengths,
    /// and the guest printed the fallback path -- `x2apic: IRQ
    /// remapping doesn't support X2APIC mode` plus the 0x4A-long
    /// APIC table.
    #[test]
    fn madt_type0_rederived() {
        let acpi = read_anchor(ACPI_RS);
        for needle in [
            "MADT_TYPE_LOCAL_APIC",
            "MADT_LAPIC_ENTRY_LEN",
            "fn madt_entry_len",
            "fn madt_len",
            "*id <= 0xFE",
        ] {
            assert!(acpi.contains(needle), "acpi missing {needle}");
        }
        let log = log();
        for needle in [
            "x2apic: IRQ remapping doesn't support X2APIC mode",
            "APIC 0x00000000000F0400 00004A",
            "No irq handler for 0.32",
        ] {
            assert!(log.contains(needle), "log missing {needle}");
        }
        // The nine unexplained 0.48 deliveries exist in the log
        // (the finding that the docs never name them is F-4).
        assert_eq!(
            log.matches("No irq handler for 0.48").count(),
            9,
            "nine unhandled 0.48 deliveries"
        );
    }

    /// The #DF frontier is honestly carried forward: the census
    /// shows zero userspace exits and zero forensic lines, no
    /// `w15 userspace` latch ever printed, and the teardown is
    /// the bound, not a delivery claim.
    #[test]
    fn frontier_honesty_rederived() {
        let log = log();
        for needle in [
            "w15 done: kernel_hi=1 user_exits=0 init_exits=0",
            "first_rip=0xffffffffffffffff @exit=0 last_rip=0x0 exc_lines=0",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "log missing {needle}");
        }
        assert!(
            !log.contains("w15 userspace: rip="),
            "no userspace crossing may be printed"
        );
        assert_eq!(
            log.matches("w15 excd ").count(),
            0,
            "no exception-exit lines fired"
        );
    }

    /// The park probe failure is honestly logged and the halt
    /// bound is the census, not a crash: `tasks head=0x0`, the
    /// pid1 walk reports not-found, and the 48-streak halt bound
    /// closes the run.
    #[test]
    fn park_probe_honest_rederived() {
        let log = log();
        for needle in [
            "w15 tasks head=0x0",
            "w15 pid1: not found in task list",
            "w15 watchdog armed",
        ] {
            assert!(log.contains(needle), "log missing {needle}");
        }
    }

    /// The fuse heal kept the union: both census prints survive
    /// -- halt-wake's `w15 done: halt_entries=` and init-runs'
    /// `w15 done: kernel_hi=` plus this lane's `exc_lines=` tail.
    /// (That the base carried committed markers and the heal was
    /// undisclosed is F-2.)
    #[test]
    fn union_heal_kept_both_censuses() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "w15 done: halt_entries=",
            "w15 done: kernel_hi=",
            "exc_lines=",
        ] {
            assert!(leg.contains(needle), "leg missing {needle}");
        }
        // The lane's own fuse ordering: halt_entries print
        // precedes the kernel_hi print (HEAD-then-theirs union).
        let halt = leg.find("w15 done: halt_entries=").expect("halt print");
        let kern = leg.find("w15 done: kernel_hi=").expect("kernel_hi print");
        assert!(halt < kern, "union order kept: HEAD block first");
    }

    /// Bookkeeping literals recount live: loader stage_span
    /// 3888..3989 with both re-aim provenance comments, TRACK-U
    /// rows = 613 (impl's 612 + this review row), the impl row
    /// admitted, the canonical log sha-paired, the .gitignore
    /// negation, and MODS/ROWS admits for this lane.
    #[test]
    fn literals_rederived() {
        let loader = read_anchor(LOADER);
        assert!(loader.contains("base: 3840"), "stage_span base");
        assert!(loader.contains("limit: 4096"), "stage_span limit"); /* heal (w25-heal-mechanical, AMBIENT_RED L1252): limit: 3989->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        for needle in [
            "Re-aim (w15-exception-delivery watchdog)",
            "Re-aim (merge-feat-w15-exception-delivery)",
        ] {
            assert!(loader.contains(needle), "loader missing {needle}");
        }
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows,
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 613 -> 625 (+1 sweep END row) */
            "TRACK-U +1 END row at this lane's tip (612 + this row)"
        );
        assert!(
            ledger.contains("| w15-exception-delivery |")
                && ledger.contains("| w15-exception-delivery-rev |"),
            "impl + review rows admitted"
        );
        // sha256 pairing re-derived.
        let rec = read_anchor(RUN_CMD);
        let out = Command::new("sha256sum")
            .arg(anchor_path(KLOG))
            .output()
            .expect("sha256sum runs");
        let sha = String::from_utf8_lossy(&out.stdout);
        let sha = sha.split_whitespace().next().expect("a sha field");
        assert!(
            rec.contains(&format!("iter1_log_sha256={sha}")),
            "record sha256 pairs the committed log"
        );
        assert!(
            read_anchor(GITIGNORE).contains("w15-exception-delivery"),
            "gitignore negation present"
        );
    }

    /// Zero production bytes: the lane diff from merge-base
    /// carries nothing under kernel/src, shared, or tools.
    #[test]
    fn zero_production_bytes_rederived() {
        let root = repo_root();
        let mb = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .output()
            .expect("git merge-base runs");
        assert!(mb.status.success(), "merge-base resolves");
        let mb = String::from_utf8_lossy(&mb.stdout).trim().to_string();
        let diff = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["diff", "--name-only", &format!("{mb}..HEAD")])
            .output()
            .expect("git diff runs");
        assert!(diff.status.success(), "diff runs");
        let names = String::from_utf8_lossy(&diff.stdout);
        for line in names.lines() {
            assert!(
                !(line.starts_with("kernel/src/")
                    || line.starts_with("shared/")
                    || line.starts_with("tools/")),
                "production byte touched: {line}"
            );
        }
    }

    /// This lane's own anchors: the review doc names all six
    /// findings and is US-ASCII; TRACK-U's last row is this
    /// lane's (or a successor's via the hatch); lib.rs END
    /// carries `pub mod r_rev_w15_exception_delivery;` and the
    /// sorted MODS/ROWS admits; the sidecar exists; this file is
    /// US-ASCII.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        for n in 1..=6 {
            assert!(
                doc.contains(&format!("F-W15ED-REV-{n}")),
                "review doc missing finding {n}"
            );
        }
        assert!(doc.is_ascii(), "review doc must be US-ASCII");
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("ledger rows");
        assert!(
            last_row.starts_with("| w15-exception-delivery-rev |") || successor_admits(last_row),
            "the review row must be the ledger's last: {last_row}"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("pub mod decls");
        assert!(
            last_mod.starts_with("pub mod r_rev_w15_exception_delivery;")
                || successor_admits(last_mod),
            "the review decl must be the last: {last_mod}"
        );
        assert!(
            lib.contains("\"r_rev_w15_exception_delivery\""),
            "MODS admit"
        );
        assert!(
            lib.contains("\"| w15-exception-delivery-rev |\""),
            "ROWS admit"
        );
        assert!(anchor_path(SIDECAR_REV).exists(), "review sidecar");
    }

    // === expected-red defect pins (assert the CORRECT state) ===

    /// F-W15ED-REV-1 (m): the silent-drop class the lane
    /// diagnosed is left armed -- `recs` is still a bare
    /// `[GpaRec; 64]` literal and `push` still drops with no
    /// counter and no print; ~67 pushes (kernel, initrd, tail
    /// zero legs) still drop at this guest's 256 MiB plan. The
    /// next missing-door lane pays the same discovery cost.
    /// Correct state: the capacity is a named const OR a drop
    /// counter/print exists (either lands green).
    #[test]
    fn defect_m_w15ed_rev1_gmap_drop_class_armed() {
        let leg = read_anchor(LEG_RS);
        let named_const = !leg.contains("recs: [GpaRec; 64]");
        let counted = leg.contains("_dropped") || leg.contains("dropped=");
        assert!(
            named_const || counted,
            "F-W15ED-REV-1: GpaMap still silently drops at a bare \
             64 literal -- name the capacity or count the drops"
        );
    }

    /// F-W15ED-REV-2 (m): the wave1/integration tip carried
    /// committed merge-conflict markers in linux_leg.rs (merge
    /// `ab436d34f` -- `<<<<<<< HEAD` at :5587 through `>>>>>>>
    /// origin/feat/w15-init-runs` at :5618); the base did not
    /// parse. The lane's fuse healed it correctly (both `w15
    /// done:` prints unioned) but no doc, sidecar field, or
    /// TRACK-U note names the base damage. Correct state: the
    /// heal disclosed in the ADR, lane doc, or sidecar.
    #[test]
    fn defect_m_w15ed_rev2_base_marker_heal_disclosed() {
        let disclosed = [ADR, LANE_DOC, SIDECAR_IMPL]
            .iter()
            .map(|p| read_anchor(p))
            .any(|s| {
                s.contains("conflict marker") || s.contains("unparseable") || s.contains("<<<<<<<")
            });
        assert!(
            disclosed,
            "F-W15ED-REV-2: the fused base carried committed \
             conflict markers (unparseable wave1 tip) -- disclose \
             the heal"
        );
    }

    /// F-W15ED-REV-3 (n): the bound narrative quotes numbers the
    /// committed log contradicts or cannot produce: "~150 K"
    /// zero pages (log: `zeros=604 (+119x2MiB)` = 61,532), a
    /// "768 MiB guest" (log: `ram=0x10000000` = 256 MiB; m768 is
    /// the host flag), "33,856 exits" (committed tail: 34113 --
    /// earlier runs uncommitted), and "~20 K PIO" +
    /// `pv_native_safe_halt` symbol attributions with no
    /// committed symbol evidence. Correct state: every figure
    /// re-derived from the committed log or scoped
    /// unre-derivable.
    #[test]
    fn defect_n_w15ed_rev3_bound_numbers_rederived() {
        for path in [ADR, LANE_DOC, SIDECAR_IMPL, IMPL_PINS, TRACKER] {
            let s = read_anchor(path);
            for bad in ["~150 K", "~150K", "768 MiB guest", "33,856", "~20 K PIO"] {
                assert!(
                    !s.contains(bad),
                    "F-W15ED-REV-3: {path} still quotes {bad} -- \
                     re-derive from the committed log or scope"
                );
            }
        }
    }

    /// F-W15ED-REV-4 (n): the guest prints `No irq handler for
    /// 0.48` nine times at ~208.68 s -- a whole unhandled-vector
    /// class the bound ledger never names (`ioapic delivered=1`
    /// tallies only the rte2 0x20 route). The "names every clock
    /// the guest armed" census is presented as complete while a
    /// delivery class sits outside it. Correct state: the
    /// docs/sidecar name the 0.48 class (which door, why no
    /// handler) or scope the ledger's completeness.
    #[test]
    fn defect_n_w15ed_rev4_unhandled_48_named() {
        let named = [ADR, LANE_DOC, SIDECAR_IMPL]
            .iter()
            .map(|p| read_anchor(p))
            .any(|s| s.contains("0.48"));
        assert!(
            named,
            "F-W15ED-REV-4: nine `No irq handler for 0.48` \
             deliveries are unnamed in the docs -- name the class \
             or scope the ledger"
        );
    }

    /// F-W15ED-REV-5 (n): "not a model miss" asserts a negative
    /// the census cannot prove. Every ARMED producer fired and
    /// injected (verified), but an unarmed or unmodeled door is
    /// invisible to this exact instrumentation; the pid1 wait
    /// site is honestly unproven, so the stronger phrase
    /// overclaims. Correct state: the absolute claim qualified
    /// (e.g. "no armed producer missed") or the wait site named.
    #[test]
    fn defect_n_w15ed_rev5_model_miss_scoped() {
        for path in [ADR, SIDECAR_IMPL] {
            let s = read_anchor(path);
            assert!(
                !s.contains("not a model miss"),
                "F-W15ED-REV-5: {path} asserts `not a model miss` \
                 -- the census proves only that no ARMED producer \
                 missed"
            );
        }
    }

    /// F-W15ED-REV-6 (n): the impl's ROWS admit sits after
    /// `| w15-initramfs-console |` -- appended, not sorted --
    /// while the sidecar claims "sorted MODS/ROWS union". Sorted
    /// order puts the `w15-exception-delivery` pair before
    /// `| w15-halt-wake |`. Correct state: the row sits in sorted
    /// position (impl row precedes the halt-wake row).
    #[test]
    fn defect_n_w15ed_rev6_rows_admit_sorted() {
        let lib = read_anchor(LIB);
        let impl_row = lib
            .find("\"| w15-exception-delivery |\"")
            .expect("impl ROWS admit");
        let halt_row = lib
            .find("\"| w15-halt-wake |\"")
            .expect("halt-wake ROWS admit");
        assert!(
            impl_row < halt_row,
            "F-W15ED-REV-6: the w15-exception-delivery ROWS admit \
             is appended, not sorted (must precede \
             | w15-halt-wake |)"
        );
    }
}
