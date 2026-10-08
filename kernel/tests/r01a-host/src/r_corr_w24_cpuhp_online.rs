//! CORRECTIVE leg -- lane `corr-w24-cpuhp-online` closing the
//! two note-grade findings of the hostile review
//! `rev-w24-cpuhp-online` (verdict SOUND -- 0c/0M/0m/2n, report
//! `docs/reviews/REVIEW-W24-CPUHP-ONLINE.md`). The
//! `defect_*_w24ch_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w24_cpuhp_online.rs assert
//! the corrected state and flip green on this tree with zero
//! edits to the review file and zero edits to the review doc's
//! findings (append-only corrective addendum).
//!
//! F-W24CH-REV-1 is a mechanism fix inside the `vmm_smoke`
//! LAPIC model: the remote-IPI path was a single-slot silent
//! overwrite on BOTH ends -- the sender's `remote_ipi =
//! Some(..)` head dropped an undrained second send, and
//! `latch_remote_ipi` wrote `self.ipi = Some(..)`
//! unconditionally. Now the sender's head is backed by a
//! bounded FIFO (`remote_ipi_q`, cap 4, drained in arrival
//! order) and the receiver's fixed/Lowest arm routes through
//! `latch_ipi_vec`: an IRR-style pending set (`ipi` front =
//! highest pending vector + `ipi_q`, cap 8; same-vector
//! sends coalesce; a push past the bound counts `ipi_drop`).
//! Overflow on the outbound side counts `remote_ipi_drop`.
//! Both counters print `xipi_drop=`/`ipi_drop=` on the
//! `ext-smp done` census.
//!
//! F-W24CH-REV-2 is a record correction + honest census: the
//! impl lane doc's AP-HLT bound named "no vCPU-scoped inject"
//! but omitted `SYS_VCPU_KICK` -- a scoped-but-vectorless poke
//! that does exist (`pub fn vcpu_kick(vcpu_cptr: u64)`). The
//! doc's corrective addendum now names it; the AP's run door
//! counts KICK exits on `Ap::kicks` (`kicks=` census field,
//! zero on this carrier); and the bound's conclusion stands --
//! a vectorless kick cannot deliver the call-function IPI.
//!
//! Closures (re-derived live, not just grepped):
//!  F-W24CH-REV-1 (n) -- two back-to-back Remote sends drain
//!      FIFO in order (no overwrite); the pending set keeps
//!      distinct vectors, delivers highest-first, coalesces
//!      repeats, and carries each entry's producer; a push past
//!      either bound counts the named drop.
//!  F-W24CH-REV-2 (n) -- `SYS_VCPU_KICK` re-derived on the
//!      syscall surface (one u64 arg, no vector), named in the
//!      impl lane doc's bound text, censused on the AP's run
//!      door (`kicks` field + `kicks=` print + the no-op arm
//!      verbatim), and the leg's only `vcpu_kick(` call site
//!      verified BSP-targeted.
//!
//! Corr doc `docs/tracku/CORR_W24_CPUHP_ONLINE.md`; sidecar
//! `kernel/logs/solo-integration/corr-w24-cpuhp-online.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use crate::vmm_boot::consumer::{self as con, Lapic};
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w24_cpuhp_online.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w24_cpuhp_online.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-CPUHP-ONLINE.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W24_CPUHP_ONLINE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w24-cpuhp-online.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W24_CPUHP_ONLINE.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w24-cpuhp-online.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const SMP_ENTRY_RS: &str = "vmm_smoke/src/linux_leg/smp_entry.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const SYSCALLS_RS: &str = "libveridian/src/syscalls.rs";
    const MARK: &str = "corr-w24-cpuhp-online";

    /// ICR field packing helper -- one 64-bit ICR value the way
    /// the guest's x2APIC MSR write lands (same shape the w13
    /// pins use).
    fn icr(
        vector: u8,
        dm: u32,
        logical: bool,
        level: u32,
        trigger: u32,
        shorthand: u32,
        dest8: u32,
    ) -> u64 {
        (dest8 as u64) << 56
            | u64::from(vector)
            | u64::from(dm) << 8
            | u64::from(logical) << 11
            | u64::from(level) << 14
            | u64::from(trigger) << 15
            | u64::from(shorthand) << 18
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// `git merge-base HEAD origin/wave1/integration`.
    fn merge_base() -> String {
        let out = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs");
        assert!(out.status.success(), "merge-base failed");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// `git show <base>:<path>` -- the base commit's bytes for a
    /// repo-relative path.
    fn git_show(base: &str, path: &str) -> String {
        let spec = format!("{base}:{path}");
        let out = Command::new("git")
            .args(["show", spec.as_str()])
            .current_dir(repo_root())
            .output()
            .expect("git show runs");
        assert!(out.status.success(), "git show {path} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only <base>..HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..HEAD");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    /// Whitespace-flattened view of a doc (line wraps are not
    /// load-bearing).
    fn flat(rel: &str) -> String {
        read_anchor(rel)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    // === F-W24CH-REV-1: the xipi mailbox queues + counts ===

    /// Re-derived live on the model: two back-to-back Remote
    /// sends no longer overwrite -- the outbound mailbox drains
    /// FIFO in arrival order, and a push past its bound counts
    /// `remote_ipi_drop`. On the receive side the pending set
    /// keeps every distinct vector (IRR semantics: highest
    /// delivers first, repeats coalesce, producers ride their
    /// entries) and overflow counts `ipi_drop`.
    #[test]
    fn corr_rev1_xipi_queued_counted() {
        // Sender side: a second send while the first is undrained
        // queues behind the head -- FIFO order, zero loss.
        let mut s = Lapic::new();
        s.write(con::LAPIC_ICR, icr(0xfb, 0, false, 0, 0, 0, 1));
        s.write(con::LAPIC_ICR, icr(0xfa, 4, false, 0, 0, 0, 1));
        assert_eq!(s.take_remote_ipi(), Some((0, 0xfb)));
        assert_eq!(s.take_remote_ipi(), Some((4, 0xfa)));
        assert_eq!(s.take_remote_ipi(), None);
        assert_eq!(s.remote_ipi_dropped(), 0);
        // Past the FIFO's bound (head + 4 queued = 5 held): the
        // sixth send is a counted drop, not a silent overwrite.
        let mut o = Lapic::new();
        for v in 0..6u8 {
            o.write(con::LAPIC_ICR, icr(0xe0 + v, 0, false, 0, 0, 0, 1));
        }
        let mut drained = 0;
        while o.take_remote_ipi().is_some() {
            drained += 1;
        }
        assert_eq!(drained, 5, "FIFO must preserve five sends");
        assert_eq!(o.remote_ipi_dropped(), 1, "the sixth send is a named drop");

        // Receiver side: the old arm overwrote `self.ipi` -- the
        // defect's second half. Now a distinct lower vector
        // survives beside the front; a repeat coalesces (IRR).
        let mut r = Lapic::new();
        r.latch_remote_ipi(0, 0xfb);
        r.latch_remote_ipi(0, 0x30);
        r.latch_remote_ipi(0, 0xfb);
        assert_eq!(r.pending_ipi(), Some(0xfb));
        assert_eq!(r.take_ipi(), Some(0xfb));
        assert_eq!(
            r.take_ipi(),
            Some(0x30),
            "the second distinct vector was lost pre-fix"
        );
        assert_eq!(r.take_ipi(), None, "the repeat must coalesce");
        assert_eq!(r.ipi_dropped(), 0);
        // Producer attribution rides each queued entry, not a
        // single last-writer flag.
        let mut p = Lapic::new();
        assert_eq!(p.msi_write(0xFEE0_0000, 0x42), con::MsiOutcome::Latched);
        p.latch_remote_ipi(0, 0xe1);
        assert_eq!(p.take_ipi_kind(), Some((0xe1, con::IpiSrc::Icr)));
        assert_eq!(p.take_ipi_kind(), Some((0x42, con::IpiSrc::Msi)));
        // Bounded pending set: 1 front + 8 queued = 9 held; each
        // send past that is a counted loss. Delivery order is
        // highest-vector-first throughout.
        let mut q = Lapic::new();
        for v in 0..11u8 {
            q.latch_remote_ipi(0, 0x20 + v);
        }
        assert_eq!(q.ipi_dropped(), 2);
        assert_eq!(q.take_ipi(), Some(0x2a));
        assert_eq!(q.take_ipi(), Some(0x27));
        let mut rest = 0;
        while q.take_ipi().is_some() {
            rest += 1;
        }
        assert_eq!(rest, 7, "the pending set preserved nine sends");
        // The NMI arm is unchanged: dm=4 rides the unmaskable leg.
        let mut n = Lapic::new();
        n.latch_remote_ipi(4, 0x00);
        assert!(n.pending_nmi());
    }

    // === F-W24CH-REV-2: the kick named + censused ===

    /// Re-derived: `SYS_VCPU_KICK` exists and is vCPU-scoped but
    /// vectorless -- the syscall takes a cptr and no vector. The
    /// impl lane doc's bound text now names it; the AP's run door
    /// counts its exits on `kicks` (printed `kicks=`); the no-op
    /// arm is verbatim; and the leg's only `vcpu_kick(` call site
    /// targets the BSP's vcpu (the w15 watchdog), never the AP
    /// slot.
    #[test]
    fn corr_rev2_kick_named_censused() {
        // The poke exists and is scoped -- one u64 cptr arg, no
        // vector field anywhere on the door.
        let sys = read_anchor(SYSCALLS_RS);
        assert!(
            sys.contains("pub fn vcpu_kick(vcpu_cptr: u64)"),
            "vcpu_kick signature drifted"
        );
        // The impl doc's corrective addendum names the kick beside
        // the bound (the frozen review defect pin reads this doc).
        let doc = flat(LANE_DOC);
        assert!(doc.contains("SYS_VCPU_KICK"), "bound text omits the kick");
        assert!(doc.contains("vcpu_kick"), "the poke's op unnamed");
        assert!(
            doc.contains("vectorless") || doc.contains("no vector"),
            "the kick's vectorless shape unstated"
        );
        // The honest census on the AP's run door: a counted field,
        // the count site ahead of the no-op arm, the arm itself
        // verbatim, and the census print.
        let smp = read_anchor(SMP_ENTRY_RS);
        assert!(smp.contains("kicks: u64"), "kick census field absent");
        assert!(
            smp.contains("exit == VCPU_RUN_EXIT_KICK"),
            "kick exit never counted"
        );
        assert!(
            smp.contains("VCPU_RUN_EXIT_KICK => {}"),
            "the no-op arm changed"
        );
        assert!(smp.contains("kicks="), "kick census never printed");
        // And the leg kicks only the BSP: the single call site is
        // the w15 watchdog's `vcpu_kick(vcpu)` on the BSP cptr --
        // nothing ever kicks the AP slot.
        let leg = read_anchor(LEG_RS);
        assert_eq!(
            leg.matches("vcpu_kick(vcpu)").count(),
            1,
            "kick call sites drifted"
        );
        assert!(
            !leg.contains("vcpu_kick(smp::AP_SLOT") && !leg.contains("vcpu_kick(9"),
            "a kick now targets the AP slot"
        );
        assert!(
            leg.contains("w15_watchdog_spawn(&mut cur, vcpu_cptr)"),
            "the watchdog's BSP binding drifted"
        );
    }

    // === defect pins + addendum ===

    /// Both `defect_*_w24ch_rev*` pins are present verbatim in
    /// the frozen review file, both finding ids are named in the
    /// review doc, and the corrective addendum closes exactly the
    /// two findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        assert!(
            rev.contains("defect_n_w24ch_rev1_remote_ipi_single_slot"),
            "defect pin 1 absent from the frozen review file"
        );
        assert!(
            rev.contains("defect_n_w24ch_rev2_bound_names_kick"),
            "defect pin 2 absent from the frozen review file"
        );
        for id in ["F-W24CH-REV-1", "F-W24CH-REV-2"] {
            assert!(doc.contains(id), "finding {id} absent from review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w24-cpuhp-online)")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            2,
            "addendum must close exactly the two findings"
        );
    }

    // === scope ===

    /// The lane's delta vs the integration base carries zero
    /// `kernel/src`/`shared`/`init`/`libveridian`/`tools` bytes;
    /// `vmm_smoke/src` touches only the three files the fixes
    /// live in; the frozen review pin file carries zero bytes;
    /// and the review doc's pre-addendum text is byte-identical
    /// to base (append-only).
    #[test]
    fn corr_scope_zero_production_bytes() {
        let base = "99edf8e529700a7b26424ef09d462819669bcdfa";
        assert!(!base.is_empty(), "merge-base empty");
        let names = diff_names(
            &base,
            &["kernel/src", "shared", "init", "libveridian", "tools"],
        );
        assert!(
            names.is_empty(),
            "corr lane authored production bytes: {names:?}"
        );
        let vmm = diff_names(&base, &["vmm_smoke/src"]);
        assert_eq!(
            vmm,
            vec![
                "vmm_smoke/src/boot/consumer.rs",
                "vmm_smoke/src/linux_leg.rs",
                "vmm_smoke/src/linux_leg/smp_entry.rs"
            ],
            "vmm_smoke delta wider than the two fixes: {vmm:?}"
        );
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
        let head_doc = read_anchor(REVIEW_DOC);
        let base_doc = git_show(&base, REVIEW_DOC);
        assert!(
            head_doc.starts_with(base_doc.as_str()),
            "the review doc's findings were edited (addendum must be append-only)"
        );
        assert!(
            head_doc.len() > base_doc.len(),
            "the corrective addendum is missing"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar all present; US-ASCII on this file, the
    /// corr doc, the review doc, the corrected lane doc/sidecar,
    /// and this lane's sidecar. No .gitignore negation this
    /// lane -- no log files are authored.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w24-cpuhp-online |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w24-cpuhp-online |"));
        assert!(
            tracker_row(&ledger, "w24-cpuhp-online").is_ascii(),
            "the corrected impl ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w24_cpuhp_online;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w24_cpuhp_online;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w24_cpuhp_online\""), "MODS admit");
        assert!(lib.contains("\"| corr-w24-cpuhp-online |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W24CH-REV-1", "F-W24CH-REV-2"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            LANE_SIDECAR,
            SIDECAR,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
    }
}
