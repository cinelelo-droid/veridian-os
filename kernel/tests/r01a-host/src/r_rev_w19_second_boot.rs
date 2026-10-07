//! Pins for lane `rev-w19-second-boot` -- the hostile
//! independent review of `feat/w19-second-boot` (impl PR #263,
//! merged `f6dcccba187f63495f39f01022c77105aae0b051` into
//! `wave1/integration`; report
//! `kernel/logs/rev-w19-second-boot/REVIEW-W19-SECOND-BOOT.md`,
//! verdict **REVISE** -- 0c/1M/2m/2n). Every claim re-derived
//! from the committed carrier log (130,277 lines, sha256
//! 7a0b9432f665b39cf66b1f9f0d8e2523164797e9c5053de13c20c36da27c72
//! 10), the committed payload `kernel/payloads/linux/bzImage`,
//! the `vmm_smoke` diff, and the merge pair -- never from the
//! lane's narration.
//!
//!   * `resets=2` re-derived -- req/commit pairs @8326 and
//!     @16668 with `[VM] SYS_VM_RESET gen=1`/`gen=2` between
//!     them; tail `reqs=2 triple=2 commit=2 gen=2`. Real door
//!     commits, not latches.
//!   * Userspace per boot re-derived INDEPENDENTLY of the
//!     census -- `cpl=3` exits at rip=0x401000 inside boot 2
//!     (72185-72186) and boot 3 (114056), `PID: 1 Comm: init`
//!     x3, `Linux version 6.6.14-0-virt` banner x3.
//!   * Root cause re-derived BYTE-EXACT from the payload --
//!     member+0xfd `0f 00 d8` (`ltr eax`, sel 0x20);
//!     member+0x253 `48 01 40 02` (`add [rax+2], rax`);
//!     member+0x264 `48 cb` (`retfq`); pseudo-descriptor at
//!     member+0x9d9060 limit=0x2f base=0x10 (boot-2 recompute
//!     0xAD9070+0xAD9060=0x15B20D0); TSS descriptor byte5=0x89
//!     at member+0x9d9090. All inside member page 2521 --
//!     inside the pages 1..2521 the snapshot restores.
//!   * Cascade semantics re-derived -- code-carrying set
//!     {8,10..=14,17}, SDM 26.2.1.3 pairing, 4/8/16-byte gate
//!     model under PE=0/PE=1/LMA, triple arms the reset door
//!     while `w17r_commit < W17R_MAX_RESETS` (=2), else
//!     `w19 bound: triple past reset door` + break.
//!   * `scrubs=0` honest AND vacuous -- zero vec==13 exits in
//!     the whole log (only 0xe x25); the arm armed but the
//!     restore never let a #GP through.
//!   * Re-POST re-runs the boot path -- wipe `63007p` +
//!     restore `2521p` per commit; banner/decompression/init
//!     recur per boot.
//!   * `domain_stack_pages=16` union comment honest at tip
//!     (arm already 16 at the impl merge -- the underrun
//!     lane's fix; impl adds its bound comment + stage_span
//!     re-aim 3998->4001; the 33,800 B arithmetic verifies:
//!     8-page stack top 0x7fffffff0000 - rsp 0x7ffffffe7bf8 =
//!     0x8408).
//!   * Scope clean -- merge pair = 9 files, zero
//!     kernel/src/shared/tools bytes.
//!   * F-W19SB-REV-1 (M) -- `w19sb_walk` indexes every level
//!     with the PARENT level's bits (`12 + lvl * 9` vs the
//!     sibling walk's `12 + 9*(level-1)`); 0 `w19sb va=`
//!     resolutions, PHYS==LIN everywhere; the doc's
//!     resolved-linear->physical forensic claims never happen.
//!   * F-W19SB-REV-2 (m) -- `stage=userspace` latch is a
//!     tautology: `saw_hi && rip < 0x8000_0000` fires on any
//!     <2GiB post-commit exit (entry stub included), `saw_hi`
//!     global monotone from boot 1, stage never resets per
//!     boot -- no CPL/ring-3 discriminator anywhere.
//!   * F-W19SB-REV-3 (m) -- doc/TRACK-U/sidecar claim boot 3
//!     ran "panic -> triple -> reset commit"; the log shows
//!     `triple past reset door` (W17R_MAX_RESETS=2), no
//!     req/commit n=3; the bound is never named.
//!   * F-W19SB-REV-4 (n) -- the doc's cited probe lines
//!     (`rip=0x100264`, `gdtr=0x15b20d0`, `rip=0x1422f8`) are
//!     uncommitted dev-run output (0 hits in the canonical
//!     log); "faulting bytes are register-form `ltr`" decode
//!     phrasing contradicts the code's own page-0-hole
//!     admission.
//!   * F-W19SB-REV-5 (n) -- `staged head=`/`ltrsite=` empty by
//!     construction (member page 0 refused); `tss@`/`stk=`/
//!     `retcs@` read linear addresses as GPA; doc's
//!     `zero_runs` parenthetical names the complement (the
//!     authored regions, not the wiped gaps).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LOG: &str = "kernel/logs/w19-second-boot/carrier-release.host-smp1-m768.log";
    const BZIMAGE: &str = "kernel/payloads/linux/bzImage";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const IMPL_DOC: &str = "docs/tracku/W19_SECOND_BOOT.md";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w19-second-boot.cmd.txt";
    const REVIEW_DOC: &str = "kernel/logs/rev-w19-second-boot/REVIEW-W19-SECOND-BOOT.md";
    const SLICES: &str = "kernel/logs/rev-w19-second-boot/evidence-slices.log";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w19-second-boot.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/REV_W19_SECOND_BOOT.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// Slice out a region between two needles.
    fn fn_region<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let a = text.find(start).expect("start needle missing");
        let b = text[a + start.len()..]
            .find(end)
            .expect("end needle missing")
            + a
            + start.len();
        &text[a..b]
    }

    /// Count needle occurrences.
    fn count(text: &str, needle: &str) -> usize {
        text.matches(needle).count()
    }

    // === A. Green re-derivations (assert current truth) ===

    /// C-1: the committed carrier log is the lane's stated
    /// artifact and carries every verbatim claim -- three
    /// banners, three panics, two commit pairs, the bound, and
    /// both done tails.
    #[test]
    fn canonical_log_rederived() {
        let log = read_anchor(LOG);
        assert_eq!(
            count(&log, "Linux version 6.6.14-0-virt"),
            3,
            "banner must appear once per boot"
        );
        assert_eq!(count(&log, "sysrq: Trigger a crash"), 3);
        assert_eq!(count(&log, "Kernel panic - not syncing"), 3);
        assert_eq!(count(&log, "PID: 1 Comm: init"), 3);
        assert_eq!(count(&log, "SYS_VM_RESET gen="), 2);
        for needle in [
            "w17r reset req triple @exits=8326",
            "w17r reset commit n=1 @exits=8326 gen=1",
            "w17r reset req triple @exits=16668",
            "w17r reset commit n=2 @exits=16668 gen=2",
            "w19 bound: triple past reset door",
            "w17r done: reqs=2 kbd=0 cf9=0 triple=2 commit=2",
            "w19sb done: resets=2 stage=userspace exits=25003 scrubs=0",
            "w19sb ram wiped=63007p",
            "w19sb member restored=2521p",
            "w19 dlvry v=0xe -> triple",
        ] {
            assert!(log.contains(needle), "canonical log missing {needle}");
        }
        assert_eq!(count(&log, "w19 dlvry v=0xe -> triple"), 3);
        // The scrub never fired and the walk never resolved --
        // committed counts zero.
        assert_eq!(count(&log, "w19sb ltr-scrub"), 0);
        assert_eq!(count(&log, "w19sb va="), 0);
    }

    /// C-2: per-boot ring-3 evidence exists independent of the
    /// stage census -- `cpl=3` user-band exits in boot 2 AND
    /// boot 3, inside each boot's log window.
    #[test]
    fn per_boot_userspace_evidence() {
        let log = read_anchor(LOG);
        // Boot 2 window: commit n=1 .. commit n=2; boot 3
        // window: commit n=2 .. the w19sb done tail.
        let boot2 = fn_region(&log, "w17r reset commit n=1", "w17r reset commit n=2");
        let boot3 = fn_region(&log, "w17r reset commit n=2", "w19sb done:");
        assert!(
            boot2.contains("cpl=3") && boot2.contains("rip=0x401000"),
            "boot 2 must carry ring-3 evidence"
        );
        assert!(
            boot3.contains("cpl=3") && boot3.contains("rip=0x401000"),
            "boot 3 must carry ring-3 evidence"
        );
        assert!(
            boot2.contains("PID: 1 Comm: init") && boot3.contains("PID: 1 Comm: init"),
            "each post-reset boot must show init running"
        );
    }

    /// C-3: the doc's two-wall root cause re-derives byte-exact
    /// from the committed bzImage -- protected-mode member at
    /// file offset 0x3c00 (1+29 setup sectors), member span to
    /// `KERNEL_GPA + 0x9DA000`.
    #[test]
    fn payload_wall_bytes_rederived() {
        let bz = std::fs::read(anchor_path(BZIMAGE)).expect("bzImage readable");
        const PROT: usize = 0x3c00; // (1 + setup_sects=29) * 512
        assert_eq!(bz[0x1F1], 29, "setup_sects");
        // member+0xfd: `0f 00 d8` = ltr eax, after mov eax,0x20.
        assert_eq!(
            &bz[PROT + 0xf8..PROT + 0x100],
            &[0xb8, 0x20, 0x00, 0x00, 0x00, 0x0f, 0x00, 0xd8]
        );
        // member+0x24c: `48 8d 05 0d 8e 9d 00` = lea
        // rax,[rip+0x9d8e0d] -> rax = 0x100253 + 0x9d8e0d =
        // 0xAD9060 (the pseudo-descriptor address).
        assert_eq!(
            &bz[PROT + 0x24c..PROT + 0x253],
            &[0x48, 0x8d, 0x05, 0x0d, 0x8e, 0x9d, 0x00]
        );
        // member+0x253: `48 01 40 02` = add [rax+2], rax -- the
        // self-relocating add (not idempotent).
        assert_eq!(&bz[PROT + 0x253..PROT + 0x257], &[0x48, 0x01, 0x40, 0x02]);
        // member+0x257: `0f 01 10` = lgdt [rax].
        assert_eq!(&bz[PROT + 0x257..PROT + 0x25a], &[0x0f, 0x01, 0x10]);
        // member+0x25a: `6a 10` = push 0x10; member+0x264:
        // `48 cb` = retfq to CS=0x10.
        assert_eq!(&bz[PROT + 0x25a..PROT + 0x25c], &[0x6a, 0x10]);
        assert_eq!(&bz[PROT + 0x264..PROT + 0x266], &[0x48, 0xcb]);
        // member+0x9d9060: the lgdt pseudo-descriptor --
        // limit=0x002f, base=0x10 (boot-2 dirty recompute:
        // 0xAD9070 + 0xAD9060 = 0x15B20D0).
        assert_eq!(
            &bz[PROT + 0x9d9060..PROT + 0x9d906a],
            &[0x2f, 0x00, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
        );
        // member+0x9d9090: GDT[4] = the in-image TSS descriptor
        // -- byte5 0x89 = P + available-32-bit-TSS; boot 1's
        // own LTR sets bit1 (0x8B) in guest RAM.
        assert_eq!(bz[PROT + 0x9d9090 + 5], 0x89, "TSS descriptor byte5");
    }

    /// C-4: the delivery-fault cascade's x86 semantics -- the
    /// code-carrying set, the error-code pairing, the gate-size
    /// model, and the triple->reset-door bound are all present
    /// in source.
    #[test]
    fn cascade_semantics_rederived() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "fn w19_deliver_verdict",
            "W19Dlvry::Triple",
            "W19Dlvry::BoundDoor",
            "W19Dlvry::BoundDf",
            "w19 bound: triple past reset door",
        ] {
            assert!(leg.contains(needle), "leg missing {needle}");
        }
        // The reset door bound: triple -> req only under the
        // cap, else bound + break.
        let arm = fn_region(&leg, "W19Dlvry::Triple =>", "W19Dlvry::BoundDf =>");
        assert!(arm.contains("w17r_commit < W17R_MAX_RESETS"));
        assert!(arm.contains("w17r_reqs += 1"));
        assert!(arm.contains("w17r_triple += 1"));
        assert!(arm.contains("triple past reset door"));
        // Code-carrying set {8,10..=14,17} and the error-code
        // pairing exist in the verdict machinery.
        assert!(leg.contains("w19_code_carrying"));
    }

    /// C-5: the LTR scrub arm is armed post-commit on vec==13
    /// only, gates on a GDT selector + busy-TSS descriptor, and
    /// never fired (zero vec==13 in the log).
    #[test]
    fn ltr_scrub_arm_rederived() {
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("w17r_commit != 0 && vec8 == 13 && w19sb_scrubs < 8"));
        let scrub = fn_region(&leg, "fn w19sb_ltr_scrub", "w19sb ltr-scrub sel=");
        assert!(scrub.contains("VCPU_REG_RAX"));
        assert!(scrub.contains("VCPU_SREG_GDTR_BASE"));
        // busy-TSS gate: system descriptor, type 0xB or 0x3.
        assert!(scrub.contains("0xB") && scrub.contains("!= 0x3"));
        // clears byte5 bit1 (busy bit).
        assert!(scrub.contains("& !0x02"));
        let log = read_anchor(LOG);
        assert_eq!(count(&log, "vector=0xd"), 0, "no vec==13 in the run");
        assert_eq!(count(&log, "scrubs=0"), 1);
    }

    /// C-6: `domain_stack_pages=16` union -- the four-bounds doc
    /// block exists and the reset-commit arithmetic verifies:
    /// live depth at the fault = (8-page stack top
    /// 0x7ffffffe8000+0x8000) - rsp 0x7ffffffe7bf8 = 0x8408 =
    /// 33,800 B vs the 32 KiB provision.
    #[test]
    fn stack_pages_union_rederived() {
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("33,800"), "underrun bound missing");
        assert!(loader.contains("19,448"), "w14 bound missing");
        let arm = fn_region(&loader, "fn domain_stack_pages", "DOMAIN_STACK_PAGES");
        assert!(arm.contains("18"), "vmm_smoke arm must be 18 at tip"); /* Re-aim (integrator, ext-cfgspace union): provision 20 -> 18, fence bound */
        // The 33,800 B live-depth figure: rsp 0x7ffffffe7bf8 at
        // the fault vs the 8-page domain-stack top (floor
        // 0x7ffffffe8000 + 32 KiB).
        let depth = (0x7ffffffe8000u64 + 8 * 4096) - 0x7ffffffe7bf8u64;
        assert_eq!(depth, 0x8408);
        assert_eq!(0x8408u64, 33800);
    }

    /// C-7: merge-pair diff scope -- the impl merge touched only
    /// the whitelisted lane files; zero kernel/src/shared/tools
    /// bytes.
    #[test]
    fn scope_zero_production_bytes() {
        let root = repo_root();
        let diff = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args([
                "diff",
                "--name-only",
                "64bcf1513e1a75314847ad33e7f6fffaebf7d161",
                "f6dcccba187f63495f39f01022c77105aae0b051",
            ])
            .output()
            .expect("merge-pair diff runs");
        assert!(diff.status.success());
        let stdout = String::from_utf8_lossy(&diff.stdout);
        assert!(!stdout.trim().is_empty(), "impl merge pair non-empty");
        for line in stdout.lines() {
            assert!(
                !(line.starts_with("kernel/src/")
                    || line.starts_with("shared/")
                    || line.starts_with("tools/")),
                "production byte touched: {line}"
            );
        }
    }

    // === B. defect_* pins (assert the CORRECTED state; red until corr) ===

    /// F-W19SB-REV-1 (M): `w19sb_walk` indexes each level with
    /// the PARENT level's bits (`12 + lvl * 9`); the sibling
    /// walk's correct form is `12 + 9 * (level - 1)`. Result in
    /// the committed log: zero `w19sb va=` resolutions, every
    /// `gdt@LIN>PHYS=` identity. Corrected state: the walk uses
    /// its own level's index bits.
    #[test]
    fn defect_M_w19sb_rev1_walk_index_level() {
        let leg = read_anchor(LEG_RS);
        let walk = fn_region(&leg, "fn w19sb_walk", "fn w19sb_gread");
        let corrected = !walk.contains("12 + lvl * 9")
            && (walk.contains("lvl - 1") || walk.contains("lvl-1") || walk.contains("level - 1"));
        assert!(
            corrected,
            "F-W19SB-REV-1: w19sb_walk still indexes each level \
             with the parent level's bits (12 + lvl * 9) -- \
             every linear->physical forensic is dead (0 w19sb \
             va= lines in 130,277)"
        );
    }

    /// F-W19SB-REV-2 (m): `stage=userspace` latches on
    /// `saw_hi && rip < 0x8000_0000` -- a 2 GiB band that
    /// admits the entry stub and member text, with `saw_hi`
    /// global monotone from boot 1 and no CPL/ring-3 check.
    /// The tail's `stage=userspace` is a tautology, not a
    /// ring-3 measurement. Corrected state: the latch carries a
    /// ring-3 discriminator (cs/cpl/user-band) or the field is
    /// renamed to what it measures.
    #[test]
    fn defect_m_w19sb_rev2_userspace_latch_semantics() {
        let leg = read_anchor(LEG_RS);
        let latch = fn_region(&leg, "w19sb_saw_hi && w15_rip", "if guest_bytes >");
        let corrected = latch.contains("0x33")
            || latch.contains("cpl")
            || latch.contains("CPL")
            || latch.contains("VCPU_SREG_CS");
        assert!(
            corrected,
            "F-W19SB-REV-2: stage=userspace still latches on a \
             bare <2GiB rip with global saw_hi -- no ring-3 \
             discriminator; it fires on post-commit entry code \
             before any cpl=3 exit"
        );
    }

    /// F-W19SB-REV-3 (m): doc/TRACK-U/sidecar claim boot 3 ran
    /// "panic -> triple -> reset commit"; the committed log
    /// shows `w19 bound: triple past reset door` (the
    /// W17R_MAX_RESETS=2 cap) and no third req/commit. Corrected
    /// state: all three surfaces name the bound for boot 3.
    #[test]
    fn defect_m_w19sb_rev3_boot3_bound_unnamed() {
        let doc = read_anchor(IMPL_DOC);
        let sidecar = read_anchor(IMPL_SIDECAR);
        let tracker = read_anchor(TRACKER);
        let row_start = tracker
            .find("| w19-second-boot |")
            .expect("impl TRACK-U row missing");
        let row_end = tracker[row_start..]
            .find("\n| ")
            .map(|i| row_start + i)
            .unwrap_or(tracker.len());
        let row = &tracker[row_start..row_end];
        let names_bound = |t: &str| {
            t.contains("triple past reset door")
                || t.contains("W17R_MAX_RESETS")
                || t.contains("reset door bound")
                || t.contains("bound:")
        };
        assert!(
            names_bound(&doc) && names_bound(&sidecar) && names_bound(row),
            "F-W19SB-REV-3: boot 3's 'panic -> triple -> reset \
             commit' is overstated in doc/sidecar/TRACK-U -- the \
             committed log shows 'triple past reset door' at \
             the W17R_MAX_RESETS=2 bound; name it"
        );
    }

    /// F-W19SB-REV-4 (n): the doc's cited probe lines
    /// (`rip=0x100264`, `gdtr=0x15b20d0`, `rip=0x1422f8`) are
    /// dev-run output -- zero hits in the committed log -- and
    /// the "faulting bytes are register-form `ltr`" phrasing
    /// contradicts the code's own page-0-hole admission.
    /// Corrected state: the doc marks the citations uncommitted
    /// and names the gate's semantic signature (selector +
    /// busy-TSS descriptor), not byte decode.
    #[test]
    fn defect_n_w19sb_rev4_evidence_provenance() {
        let doc = read_anchor(IMPL_DOC);
        let marked = doc.contains("uncommitted")
            || doc.contains("dev-run")
            || doc.contains("dev run")
            || doc.contains("not in the committed log")
            || doc.contains("signature")
            || doc.contains("selector +");
        assert!(
            marked,
            "F-W19SB-REV-4: doc still cites uncommitted probe \
             lines as evidence (0x100264/0x15b20d0/0x1422f8 \
             absent from the canonical log) and implies a byte \
             decode the page-0 hole makes impossible -- mark \
             the provenance"
        );
    }

    /// F-W19SB-REV-5 (n): `staged head=`/`ltrsite=` print empty
    /// by construction (member page 0 refused by `w19sb_gread`),
    /// `tss@`/`stk=`/`retcs@` read linear addresses as GPA, and
    /// the doc's `zero_runs` parenthetical names the authored
    /// regions (the complement of what is wiped). Corrected
    /// state: the doc names the dead/empty fields and the
    /// inverted span list (or the code drops the dead prints).
    #[test]
    fn defect_n_w19sb_rev5_dead_probe_fields() {
        let doc = read_anchor(IMPL_DOC);
        let consumer = read_anchor(CONSUMER_RS);
        // The doc must either name the construction-dead fields
        // or stop advertising resolved forensics.
        let honest = doc.contains("empty by construction")
            || doc.contains("never resolve")
            || doc.contains("unresolvable through the cptr")
            || !doc.contains("resolved linear->physical through the guest");
        // And the zero_runs list must name the gaps, not the
        // authored spans.
        assert!(consumer.contains("pub fn zero_runs"), "zero_runs exists");
        let list_honest = !doc.contains("zpage, gdt, acpi band, kernel tail, initrd span")
            || doc.contains("complement")
            || doc.contains("between");
        assert!(
            honest && list_honest,
            "F-W19SB-REV-5: doc still advertises probe fields \
             that print empty by construction (staged head=, \
             ltrsite=, tss@/stk=/retcs@ linear-as-GPA) and its \
             zero_runs list names the authored spans rather \
             than the wiped gaps"
        );
    }

    /// Review-lane bookkeeping: review docs US-ASCII + verdict +
    /// finding ids, TRACK-U row, lib.rs x3 admits, .gitignore
    /// negation, sidecar, lane doc, evidence slices,
    /// successor-admit hatches, and this lane's own read-only
    /// scope in the working tree.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W19SB-REV-1",
            "F-W19SB-REV-2",
            "F-W19SB-REV-3",
            "F-W19SB-REV-4",
            "F-W19SB-REV-5",
            "f6dcccba187f63495f39f01022c77105aae0b051",
            "130,277",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        assert!(doc.is_ascii(), "review doc must be US-ASCII");
        let evid = read_anchor(SLICES);
        for needle in [
            "w19sb done: resets=2",
            "w17r reset commit n=2",
            "triple past reset door",
            "000f 00d8", // `0f 00 d8` = ltr eax in the u16-grouped dump
            "cpl=3",
        ] {
            assert!(evid.contains(needle), "slices missing {needle}");
        }
        let lane_doc = read_anchor(LANE_DOC);
        for needle in ["rev-w19-second-boot", "REVISE"] {
            assert!(lane_doc.contains(needle), "lane doc missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w19-second-boot-rev |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_rev_w19_second_boot\"",
            "\"| w19-second-boot-rev |\"",
            "pub mod r_rev_w19_second_boot;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["rev-w19-second-boot", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/rev-w19-second-boot/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_rev_w19_second_boot;"));
        assert!(successor_admits("| w19-second-boot-rev |"));
        // Read-only scope: the working tree must carry no
        // production byte modified relative to HEAD.
        let root = repo_root();
        let diff = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["diff", "--name-only", "HEAD"])
            .output()
            .expect("git diff runs");
        assert!(diff.status.success(), "working-tree diff runs");
        for line in String::from_utf8_lossy(&diff.stdout).lines() {
            assert!(
                !(line.starts_with("kernel/src/")
                    || line.starts_with("shared/")
                    || line.starts_with("tools/")
                    || line.starts_with("vmm_smoke/")
                    || line.starts_with("init/")),
                "read-only scope violated: {line}"
            );
        }
    }
}
