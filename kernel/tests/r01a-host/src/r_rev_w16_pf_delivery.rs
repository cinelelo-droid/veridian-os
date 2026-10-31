//! Lane `rev-w16-pf-delivery`: the hostile independent review of
//! `w16-pf-delivery` (PR #223 -> `wave1/integration`; lane commits
//! `bb2c79db6` + `dc8b0339a`, merged at the semantic-union commit
//! `633a92069` -- the wave tip this branch bases on). Verdict:
//! **REVISE** - 0 critical / 2 major / 2 minor / 3 notes. Review
//! doc `kernel/logs/rev-w16-pf-delivery/REVIEW-W16-PF-DELIVERY.md`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! canonical log's sha256 (`b985ebbb...`) + 37,745 line count, the
//! census tails verbatim (`pf_exits=232`, `user_exits=958
//! init_exits=958 first_rip=0x40216f @exit=3908`,
//! `halt_entries=256 wake_deliveries=0 resumed_exits=255
//! park_polls=2048`), the probe chain verbatim and in order
//! (`touch va=0x7f1b2b30a000` -> `reason=0x0
//! qual=0x7f1b2b30a000` -> `touched wr`; `read va=` ->
//! `qual=0x7f1b2b30b000`; `touch2 va=` -> `qual=0x7f1b2b30c000` ->
//! `touched wr2`; `sink=0`; `continued`), the four-gap mechanism
//! surface verbatim at merged truth (CR2 shadow +
//! `vmx::write_cr2` on both entry paths, `staged_inject_code`
//! commit pairing, `staged_inject_tail Vec<(u8, Option<u32>), 4>`,
//! the `position(|(v, _)| *v < 32)` promotion, `last_exit_hlt` +
//! the `guest_intst != u64::MAX` fail-closed guard, the
//! `InjectOccupied` refusal arms, the bit11 code pairing), the
//! honest bounce ledger (exactly 4 `reason=0x80000021` + 4
//! `entry-fail image:` + zero `w4 exception vector=0x8`), and the
//! generating-binary proof (the merged-only tail prints `w16 done:
//! window_exits=` / `w16intx done:` never appear -- the canonical
//! log is lane-build output, so its 48 `w16 inj` lines are commit
//! records under lane-head semantics).
//!
//! The REVISE findings carry expected-red `defect_*` pins - each
//! asserts the CORRECT state and flips green only when a corr leg
//! lands the named fix (zero downstream edits):
//!
//! - `defect_m_pfrev_rev1_inj_marker_inverted` - the
//!   `w16 inj v=0xe` literal prints on door REFUSAL at merged
//!   truth (the `else` arm with `w16_deferred += 1`), while the
//!   surviving comment still reads "w16 inj marks each committed
//!   reflect" and the lane doc's chain read describes commit
//!   semantics. The semantic union silently inverted a pinned
//!   census needle; a re-run under merged code records refusals
//!   where the doc promises commits. Correct state: the `w16 inj`
//!   marker prints behind `is_ok()` again and never inside the
//!   refusal arm.
//! - `defect_m_pfrev_rev2_bounce_re_latch` - an armed event dies
//!   silently on an entry bounce: `w16 del vec=0x40 ty=0`
//!   armed the event into `0x4016` at :12160, the entry bounced
//!   `reason=0x80000021` at :12162 (`intst=0x0` -- the gate had
//!   passed it), the consumed `staged_inject` slot was already
//!   empty, and the bounce path only skips `advance_guest_rip` --
//!   `vec=0x40` never appears again in the whole log. Correct
//!   state: on `entry_failed` the consumed head (+code) is
//!   re-latched, or a named census marks the drop.
//! - `defect_m_pfrev_rev3_bounce_count` - doc/sidecar/TRACK-U say
//!   "Three `reason=0x80000021` bounces" while describing
//!   1 early + 3 retries = 4 events; the log carries exactly 4.
//!   Correct state: the text says four.
//! - `defect_m_pfrev_rev4_census_bound_scope` - the doc's "each
//!   user fault witnessed, armed, and delivered" cites a
//!   `w16 pfd -> w16 inj -> w16 del` chain whose bounds (64/48)
//!   exhaust at :29531/:32731 -- before the probe window opens
//!   at :34697; the printed chain cannot exist for the ring-3
//!   faults the claim cites. Correct state: the clause is
//!   scoped or removed.
//! - `defect_n_pfrev_rev5_unexercised_tail_scope` - gaps (2)/(3)
//!   closed in code but unexercised in the canonical run
//!   (`w16 def`=0, `inject defer`=0, `irq-window exit`=0), and
//!   the doc never scopes it. Correct state: the doc names the
//!   zero-defer evidence scope.
//! - `defect_n_pfrev_rev6_tail_full_silent` - `let _ =` on the
//!   tail `push` (running-blocked defer) and `insert(0, ..)`
//!   (promotion demoting the ext-int head) silently discard a
//!   vector at cap-4 full -- against the merge comment's own
//!   "louder, never silently queued" doctrine. Correct state:
//!   the result is checked (refuse, park, or count the drop).
//!
//! (F-W16PF-REV-7, the tail duplicate edge, is documented in the
//! review doc only - exotic enough not to pin a shape.)

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const CARRIER_LOG: &str = "kernel/logs/w16-pf-delivery/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W16_PF_DELIVERY.md";
    const REVIEW_DOC: &str = "kernel/logs/rev-w16-pf-delivery/REVIEW-W16-PF-DELIVERY.md";
    const SIDECAR_REV: &str = "kernel/logs/solo-integration/rev-w16-pf-delivery.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// Slice `src` between two markers (start inclusive, end
    /// exclusive).
    fn between<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src.find(start).unwrap_or_else(|| panic!("missing {start}"));
        let rest = &src[s..];
        let e = rest.find(end).unwrap_or(rest.len());
        &rest[..e]
    }

    /// Count lines containing a needle.
    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    // === A. The committed numbers re-derived ===

    /// The canonical log's integrity pins plus the census tails
    /// verbatim -- every headline figure re-grepped from the
    /// committed artifact, not trusted.
    #[test]
    fn canonical_log_integrity() {
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 37_745, "carrier log line count");
        for needle in [
            "w15 done: halt_entries=256 wake_deliveries=0 resumed_exits=255 park_polls=2048",
            "w15 done: kernel_hi=1 user_exits=958 init_exits=958 first_rip=0x40216f @exit=3908",
            "w16 done: pf_exits=232",
        ] {
            assert!(log.contains(needle), "log missing {needle}");
        }
        let out = Command::new("sha256sum")
            .arg(anchor_path(CARRIER_LOG))
            .output()
            .expect("sha256sum");
        let hex = String::from_utf8_lossy(&out.stdout);
        assert!(
            hex.starts_with("b985ebbbb68e15fa0f790d8b5f4d697dff5e3b8db785a8961a7c0b6c175d3158"),
            "canonical log sha drifted: {hex}"
        );
    }

    /// The probe chain verbatim and in order -- announce -> #PF
    /// exit with qual == the announced VA -> the receipt print --
    /// for all three fault sites, plus the run's own end markers.
    /// The store/load must retire inside the guest for the
    /// receipts to exist at all: this chain cannot be produced
    /// without a correct #PF delivery.
    #[test]
    fn probe_chain_verbatim() {
        let log = read_anchor(CARRIER_LOG);
        let needles = [
            "w16 pfprobe begin",
            "w16 pfprobe touch va=0x7f1b2b30a000",
            "VM-exit reason=0x0 qual=0x7f1b2b30a000 rip=0x401086",
            "w16 pfprobe touched wr",
            "w16 pfprobe read va=0x7f1b2b30b000",
            "VM-exit reason=0x0 qual=0x7f1b2b30b000 rip=0x4010a9",
            "w16 pfprobe touch2 va=0x7f1b2b30c000",
            "VM-exit reason=0x0 qual=0x7f1b2b30c000 rip=0x4010c4",
            "w16 pfprobe touched wr2",
            "w16 pfprobe sink=0",
            "w16 pfprobe continued",
        ];
        let mut at = 0usize;
        for n in needles {
            let pos = log[at..]
                .find(n)
                .unwrap_or_else(|| panic!("chain needle missing/out of order: {n}"));
            at += pos + n.len();
        }
        // Each probe VA faults exactly once -- no re-fault at the
        // same VA means the first delivery resolved the fault.
        for va in ["0x7f1b2b30a000", "0x7f1b2b30b000", "0x7f1b2b30c000"] {
            let needle = format!("VM-exit reason=0x0 qual={va} ");
            assert_eq!(
                count_lines(&log, &needle),
                1,
                "re-fault or missing exit at {va}"
            );
        }
    }

    /// The four-gap mechanism surface verbatim at merged truth.
    #[test]
    fn mechanism_verbatim() {
        let vm = read_anchor(VM_RS);
        let run = read_anchor(VMXRUN_RS);
        let space = read_anchor(SPACE_RS);
        let vmx = read_anchor(VMX_RS);
        for needle in [
            "pub reported_pf_qual: Option<u64>",
            "pub staged_inject_code: Option<u32>",
            "pub staged_inject_tail: heapless::Vec<(u8, Option<u32>), 4>",
            "pub last_exit_hlt: bool",
            "pub reported_exception: Option<(u8, Option<u32>)>",
            "last_exit_hlt = matches!(result, Ok(VmExit::Halt))",
        ] {
            assert!(vm.contains(needle), "vm.rs missing {needle}");
        }
        // CR2 shadow: latched off the vec-14 exit qual, restored
        // inside the interrupts-off window on both entry paths.
        assert!(
            run.contains("reported_pf_qual = Some(record.qualification)"),
            "pf qual latch missing"
        );
        assert!(
            vmx.contains("pub unsafe fn write_cr2"),
            "vmx::write_cr2 missing"
        );
        assert!(
            run.matches("vmx::write_cr2").count() >= 2,
            "CR2 restore must cover vmlaunch + vmresume"
        );
        // Ordering + promotion + consume.
        for needle in [
            "position(|(v, _)| *v < 32)",
            "staged_inject_tail.push((vector, None))",
            "let halted = unsafe { (*vcpu).last_exit_hlt }",
            "rflags & 0x200",
        ] {
            assert!(run.contains(needle), "vmxrun missing {needle}");
        }
        // The bit11 rule: code written iff ty==3 and a code exists.
        assert!(
            run.contains("0x4018") && run.contains("<< 11"),
            "bit11 code pairing drifted"
        );
        // Refusal machinery: the door refuses an occupied slot.
        assert!(
            space.contains("return Err(VmmError::InjectOccupied)"),
            "door refusal missing"
        );
    }

    /// Falsification (b) verdict pin: the halt-swallow clear is
    /// fail-closed-guarded -- the `u64::MAX` vmread is never
    /// written back, `deliverable` reads false on the phantom,
    /// and the vector parks instead of being injected blind.
    #[test]
    fn fail_closed_guard_verbatim() {
        let run = read_anchor(VMXRUN_RS);
        let swallow = between(&run, "let halted", "if deliverable");
        assert!(
            swallow.contains("guest_intst != u64::MAX"),
            "halt-swallow writes the fail-closed read back"
        );
        // The deliverability gate itself (nohz union).
        assert!(
            run.contains("intst & 0b0111 == 0") && run.contains("rflags & 0x200"),
            "deliverability gate drifted"
        );
    }

    /// The bounce ledger is honest in COUNT at the mechanism --
    /// exactly 4 `reason=0x80000021` exits + 4 `entry-fail image:`
    /// lines + zero `w4 exception vector=0x8` (no #DF, no triple)
    /// -- and the run recovers past every bounce. F-3's defect is
    /// only the doc's "Three" figure.
    #[test]
    fn bounce_ledger_verbatim() {
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(
            count_lines(&log, "VM-exit reason=0x80000021"),
            4,
            "bounce ledger drifted"
        );
        assert_eq!(
            count_lines(&log, "entry-fail image:"),
            4,
            "entry-fail image ledger drifted"
        );
        // One early at real-mode rip, three retries at the same
        // long-mode rip -- both needles present per the doc's own
        // parenthetical.
        for needle in [
            "VM-exit reason=0x80000021 qual=0x0 rip=0x1000",
            "VM-exit reason=0x80000021 qual=0x0 rip=0xffffffff81976cb6",
        ] {
            assert!(log.contains(needle), "bounce needle missing {needle}");
        }
        assert!(!log.contains("w4 exception vector=0x8"), "a #DF appeared");
        // Recovery: the run continues past the last bounce to its
        // own census tail.
        let last_bounce = log.rfind("reason=0x80000021").unwrap();
        let tail = &log[last_bounce..];
        assert!(
            tail.contains("w16 done: pf_exits=232"),
            "run did not recover past the last bounce"
        );
    }

    /// The canonical log is the LANE build's output: the merged
    /// leg's tail prints (`w16 done: window_exits=`, `w16intx
    /// done:`) exist in merged `linux_leg.rs` and appear nowhere
    /// in the log. Under lane-head semantics `w16 inj` printed
    /// behind `is_ok()` -- so the log's 48 `w16 inj` lines are
    /// commit records, consistent with the doc; the inversion is
    /// merged-code-only (F-1).
    #[test]
    fn generating_binary_is_lane_build() {
        let log = read_anchor(CARRIER_LOG);
        let leg = read_anchor(LEG_RS);
        // The merged-only tail prints exist in the leg source.
        assert!(leg.contains("w16intx done:"), "merged tail print missing");
        // ...but never appear in the canonical log.
        assert!(
            !log.contains("w16intx done:"),
            "canonical log carries merged-only census"
        );
        assert!(
            !log.contains("window_exits="),
            "canonical log carries merged-only window census"
        );
        // The 48 inj lines the doc cites are lane-build commits.
        assert_eq!(
            count_lines(&log, "[vmm_smoke] w16 inj v=0xe"),
            48,
            "inj ledger drifted"
        );
    }

    // === B. Lane bookkeeping ===

    /// This lane's own anchors: the review doc exists, names all
    /// seven findings, is US-ASCII; the TRACK-U `| ` row sits at
    /// the ledger END; lib.rs carries the x3 admits; the sidecar
    /// and the gitignore negation exist.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        for n in 1..=7u8 {
            assert!(
                doc.contains(&format!("F-W16PF-REV-{n}")),
                "review doc missing finding {n}"
            );
        }
        assert!(doc.is_ascii(), "review doc must be US-ASCII");
        assert!(doc.contains("REVISE"), "review doc must carry the verdict");
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("ledger rows");
        assert!(
            last_row.starts_with("| w16-pf-delivery-rev |") || successor_admits(last_row),
            "the review row must be the ledger's last: {last_row}"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("pub mod decls");
        assert!(
            last_mod.starts_with("pub mod r_rev_w16_pf_delivery;") || successor_admits(last_mod),
            "the review decl must be the last: {last_mod}"
        );
        assert!(anchor_path(SIDECAR_REV).exists(), "review sidecar missing");
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w16-pf-delivery/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_rev_w16_pf_delivery;"));
        assert!(successor_admits("| w16-pf-delivery-rev |"));
    }

    // === C. Expected-red defect pins (assert the FIXED state) ===

    /// F-W16PF-REV-1 (M): the semantic union inverted the `w16
    /// inj` marker -- the lane printed it behind `is_ok()` (each
    /// committed reflect; the canonical log's 48 lines are that
    /// build's commit records) while merged code prints the same
    /// literal inside the door-refusal `else` arm beside
    /// `w16_deferred += 1`, and the surviving comment still reads
    /// "w16 inj marks each committed reflect". Correct state:
    /// `w16 inj` prints on commit and never on refusal (the
    /// refusal class is `w16_deferred`'s count or a distinct
    /// marker).
    #[test]
    fn defect_m_pfrev_rev1_inj_marker_inverted() {
        let leg = read_anchor(LEG_RS);
        let commit = "vm_inject_interrupt(vm_cptr, vec8)";
        let pos = leg
            .rfind(commit)
            .unwrap_or_else(|| panic!("{commit} missing"));
        let window = &leg[pos..(pos + 1500).min(leg.len())];
        let split = window.find("} else {").expect("the commit arm has no else");
        let ok_arm = &window[..split];
        let err_arm = &window[split..];
        assert!(
            ok_arm.contains("w16 inj") && !err_arm.contains("w16 inj"),
            "F-W16PF-REV-1: `w16 inj` still marks the refusal arm \
             -- the union inverted the lane's commit marker; print \
             it behind is_ok() (or give refusal its own literal) \
             so the log's inj lines mean commits again"
        );
    }

    /// F-W16PF-REV-2 (M): an armed event dies silently on an
    /// entry bounce -- `w16 del vec=0x40` armed the event into
    /// `0x4016` (:12160), the entry bounced `reason=0x80000021`
    /// (:12162, `intst=0x0`), the consumed slot was already empty,
    /// and the bounce path only skips `advance_guest_rip`; the
    /// next entry's unconditional `0x4016` write replaces the
    /// armed event and `vec=0x40` never delivers again. Correct
    /// state: the `entry_failed` path re-latches the consumed
    /// head (+code), or a named census records the drop.
    #[test]
    fn defect_m_pfrev_rev2_bounce_re_latch() {
        let run = read_anchor(VMXRUN_RS);
        let relatch_tokens = [
            "staged_inject =",
            "pending_vector =",
            "re_latch",
            "re-latch",
            "requeue",
            "restag",
            "bounce_drop",
            "entry_fail_drop",
            "rearm",
            "re-arm",
        ];
        // Scan every `entry_failed` site: a fix lands a re-latch
        // within its handling window (the flag's own block or a
        // sibling drop record).
        let mut at = 0usize;
        let mut covered = false;
        while let Some(rel) = run[at..].find("entry_failed") {
            let pos = at + rel;
            let lo = pos.saturating_sub(400);
            let hi = (pos + 1600).min(run.len());
            let window = &run[lo..hi];
            if relatch_tokens.iter().any(|t| window.contains(t)) {
                covered = true;
                break;
            }
            at = pos + "entry_failed".len();
        }
        assert!(
            covered,
            "F-W16PF-REV-2: an entry bounce still drops the armed \
             event -- `entry_failed` only skips advance_guest_rip \
             and nothing re-latches the consumed head (verbatim: \
             `w16 del vec=0x40 ty=0` :12160 -> bounce :12162 -> \
             vec=0x40 never re-delivers); re-stage the armed head \
             (+code) on entry_failed or name a drop census"
        );
    }

    /// F-W16PF-REV-3 (m): doc/sidecar/TRACK-U say "Three
    /// `reason=0x80000021` bounces" while describing 1 early + 3
    /// retries = 4 events; the log carries exactly 4. Correct
    /// state: the count text is four.
    #[test]
    fn defect_m_pfrev_rev3_bounce_count() {
        let doc = read_anchor(LANE_DOC);
        let corrected = [
            "Four `reason=0x80000021`",
            "four `reason=0x80000021`",
            "4 `reason=0x80000021`",
            "one early + three retries",
            "one early plus three retries",
        ]
        .iter()
        .any(|t| doc.contains(t));
        assert!(
            corrected && !doc.contains("Three `reason=0x80000021`"),
            "F-W16PF-REV-3: the doc still says 'Three \
             `reason=0x80000021` bounces' while describing and \
             logging four (1 at rip=0x1000 + 3 retries at \
             rip=0xffffffff81976cb6); the count is four"
        );
    }

    /// F-W16PF-REV-4 (m): the doc's "each user fault witnessed,
    /// armed, and delivered" cites a printed `w16 pfd -> w16 inj
    /// -> w16 del` chain whose bounds (64/48) exhaust at
    /// :29531/:32731 -- before the probe window opens at :34697;
    /// no printed chain can exist for the ring-3 faults the
    /// claim cites (the four vec-0xe del prints are all kernel
    /// rips). Correct state: the clause is scoped to the
    /// printed-census bound or removed.
    #[test]
    fn defect_m_pfrev_rev4_census_bound_scope() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("each user fault witnessed"),
            "F-W16PF-REV-4: the doc still claims every user fault \
             is witnessed by `w16 pfd`/`w16 inj`/`w16 del` -- the \
             print bounds (64/48) exhaust before the probe window; \
             scope the chain claim or name the bound"
        );
    }

    /// F-W16PF-REV-5 (n): gaps (2)/(3) are closed in code but
    /// unexercised in the canonical run -- `w16 def`=0, `[HYP]
    /// w16 inject defer`=0, `irq-window exit`=0: the tail never
    /// held an element, promotion never ran, and under merged
    /// truth the tail's `Option<u32>` code slot is vestigial
    /// (the only producer pushes `(vector, None)`). The doc
    /// never scopes the zero-defer evidence. Correct state: the
    /// doc names that the queue side is code-closed, not
    /// run-exercised.
    #[test]
    fn defect_n_pfrev_rev5_unexercised_tail_scope() {
        let doc = read_anchor(LANE_DOC);
        let scoped = [
            "def=0",
            "unexercised",
            "not exercised",
            "never exercised",
            "zero defer",
            "no defer",
            "never held",
            "code-closed",
            "code-closed",
        ]
        .iter()
        .any(|t| doc.contains(t));
        assert!(
            scoped,
            "F-W16PF-REV-5: the doc never names that the tail/\
             ordering gaps are code-closed but unexercised in the \
             canonical run (`w16 def`=0); scope the evidence claim"
        );
    }

    /// F-W16PF-REV-6 (n): tail-full drops are silent -- both
    /// `let _ = (*vcpu).staged_inject_tail.push((vector, None))`
    /// (running-blocked defer) and `let _ = ...insert(0, (h,
    /// None))` (promotion demoting the ext-int head) discard the
    /// Result at cap-4 full, evaporating a vector against the
    /// merge comment's own "louder, never silently queued"
    /// doctrine. Correct state: the result is checked (refuse,
    /// park, or count the drop).
    #[test]
    fn defect_n_pfrev_rev6_tail_full_silent() {
        let run = read_anchor(VMXRUN_RS);
        assert!(
            !run.contains("let _ = (*vcpu).staged_inject_tail.push")
                && !run.contains("let _ = (*vcpu).staged_inject_tail.insert"),
            "F-W16PF-REV-6: the tail push/insert still silently \
             discard on full -- check the Result (refuse, park, \
             or count the drop)"
        );
    }
}
