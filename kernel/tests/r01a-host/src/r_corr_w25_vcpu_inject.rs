//! CORRECTIVE leg -- lane `corr-w25-vcpu-inject` closing the
//! two findings of the hostile review `rev-w25-vcpu-inject`
//! (verdict REVISE -- 0c/0M/1m/1n, report
//! `docs/reviews/REVIEW-W25-VCPU-INJECT.md`). The
//! `defect_*_w25vi_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w25_vcpu_inject.rs assert
//! the corrected states and flip green on this tree with zero
//! edits to the review file and zero edits to the review doc's
//! findings (append-only corrective addendum). The findings:
//!
//!  F-W25VI-REV-1 (m) -- the bound counters' "BY CONSTRUCTION"
//!      justification was false on the lane's own carrier: the
//!      doc/sidecar/impl-pin-prologue/TRACK-U row (plus two
//!      `smp_entry.rs` comments) claimed the leg never calls
//!      `SYS_VM_INJECT_INTERRUPT` and no broadcast was
//!      committed, but the committed `w23` census records 21
//!      commits through row 56 on this very carrier (`ipi=1
//!      due=11 wake=4 refl=5`, one `w23 inj src=` trace line
//!      per commit; `src=ipi vec=0x0xfb` broadcast-staged the
//!      AP's own call-function vector onto it). CLOSED: every
//!      carrying surface now names the real reason -- no
//!      scoped commit was ever attempted, no AP-bound send
//!      ever rode the broadcast door, and the declared-0
//!      counters never observe row 56's commits.
//!  F-W25VI-REV-2 (n) -- "`SYS_VCPU_KICK` (row 76) is the only
//!      vCPU-addressed door on the surface" misenumerated the
//!      commit-door surface: RUN (52), PAUSE (53), REGS (71),
//!      SREGS (72) also take `vcpu_cptr`. CLOSED: every
//!      carrying surface now scopes the claim to the only
//!      vCPU-addressed *event* door (vectorless) -- the doc
//!      additionally states the full five-door set. The
//!      conclusion (no vector-bearing scoped door exists) is
//!      untouched.
//!
//! Both fixes are narration-layer only: zero
//! kernel/src/shared/init/libveridian/tools bytes; the
//! `vmm_smoke` delta is exactly the two `smp_entry.rs` comment
//! blocks the review named. No corrective carrier re-run is
//! owed -- no runtime bytes changed -- and each fix's
//! obligation is re-derived host-side below (the committed
//! carrier's `w23` census re-parsed, the vCPU-cptr door set
//! re-enumerated from the ABI + libveridian wires).
//!
//! Corr doc `docs/tracku/CORR_W25_VCPU_INJECT.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-vcpu-inject.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-vcpu-inject/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_vcpu_inject.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_vcpu_inject.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_vcpu_inject.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-VCPU-INJECT.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_VCPU_INJECT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-vcpu-inject.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_VCPU_INJECT.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-vcpu-inject.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-vcpu-inject/carrier-release.host-smp1-m768.log";
    const SMP_RS: &str = "vmm_smoke/src/linux_leg/smp_entry.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const ABI_RS: &str = "shared/src/syscall_abi.rs";
    const SYSCALLS_RS: &str = "libveridian/src/syscalls.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const MARK: &str = "corr-w25-vcpu-inject";

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// Whitespace-flat form of a doc (claims wrap lines).
    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// Parse `key=value` from a census line.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The final `w23 done:` commit census line.
    fn w23_census(log: &str) -> &str {
        log.lines()
            .filter(|l| l.contains("w23 done:") && l.contains("refl="))
            .last()
            .expect("w23 census line")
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

    /// `git diff --name-only <range> -- <paths...>`; a plain
    /// sha means `<base>..HEAD`, a `a..b` string is used
    /// verbatim (the union-pinned lane window).
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = if base.contains("..") {
            base.to_string()
        } else {
            format!("{base}..HEAD")
        };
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

    // === F-W25VI-REV-1: the real reason named on every surface

    /// Re-derived: the 21 row-56 commits the denied claim hid are
    /// counted live off the committed carrier (one `w23 inj src=`
    /// line per commit; the `w23` census's per-src fields sum to
    /// 21), the leg's `vm_inject_interrupt` callsites are
    /// re-grepped, and every carrying surface is re-read -- the
    /// never-called/no-broadcast literals are gone and the real
    /// reason (no scoped commit attempted; the counters never
    /// observe row 56; the broadcasts that ran were BSP-bound
    /// deliveries, none an AP-bound send) is present.
    #[test]
    fn corr_rev1_real_reason_named() {
        // Re-anchor on committed bytes: the broadcasts the old
        // claim denied really ran.
        let log = read_anchor(LOG);
        let trace = log.lines().filter(|l| l.contains("w23 inj src=")).count();
        assert_eq!(trace, 21, "the 21 commits exist on the wire");
        let c = w23_census(&log);
        let total = field(c, "ipi=") + field(c, "due=") + field(c, "wake=") + field(c, "refl=");
        assert_eq!(total, 21, "census src fields != trace count");
        assert!(
            log.contains("w23 inj src=ipi vec=0x0xfb"),
            "the AP's own vector was re-staged onto it via broadcast"
        );
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.matches("vm_inject_interrupt(vm_cptr").count() >= 3,
            "the leg's row-56 call sites exist"
        );
        // Fixed surfaces: the false literals are gone AND the
        // real reason is named.
        let doc = flat(&read_anchor(LANE_DOC));
        assert!(
            !doc.contains("the leg never calls `SYS_VM_INJECT_INTERRUPT`"),
            "lane doc still claims the leg never calls row 56"
        );
        assert!(
            doc.contains("no scoped commit was ever attempted"),
            "lane doc never named the real reason"
        );
        assert!(
            doc.contains("no AP-bound send ever rode the broadcast door"),
            "lane doc never scoped the broadcasts BSP-bound"
        );
        let sc = flat(&read_anchor(LANE_SIDECAR));
        assert!(
            !sc.contains("no broadcast path was exercised"),
            "impl sidecar still claims no broadcast path was exercised"
        );
        assert!(
            sc.contains("no scoped commit was ever attempted"),
            "impl sidecar never named the real reason"
        );
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-vcpu-inject");
        assert!(!row.is_empty(), "TRACK-U impl row gone");
        let rowf = flat(row);
        assert!(
            !rowf.contains("no broadcast ever committed"),
            "impl TRACK-U row still claims no broadcast ever committed"
        );
        assert!(
            rowf.contains("no AP-bound send ever rode the broadcast door"),
            "impl row never named the real reason"
        );
        let pin = flat(&read_anchor(IMPL_PIN));
        assert!(
            !pin.contains("no broadcast was ever committed"),
            "impl pin still claims no broadcast was ever committed"
        );
        assert!(
            pin.contains("no scoped commit was ever attempted"),
            "impl pin never named the real reason"
        );
        // The two source comments the review named.
        let smp = read_anchor(SMP_RS);
        let smpf = flat(&smp);
        assert!(
            !smpf.contains("The leg never calls"),
            "smp_entry field comment still claims the leg never calls"
        );
        assert!(
            !smpf.contains("never commits it"),
            "smp_entry census comment still claims the leg never commits"
        );
        assert!(
            smpf.contains("No scoped commit is ever attempted"),
            "smp_entry field comment never named the real reason"
        );
        // The `//` prefixes interrupt the flat form; this needle
        // sits on one physical comment line.
        assert!(
            smp.contains("AP-bound commit is ever attempted through it"),
            "smp_entry census comment never named the real reason"
        );
    }

    // === F-W25VI-REV-2: the enumeration scoped to event doors

    /// Re-derived: the full vCPU-cptr door set is enumerated live
    /// from the ABI constants and the libveridian wires (RUN 52,
    /// PAUSE 53, REGS 71, SREGS 72, KICK 76 -- five doors, KICK
    /// the only vectorless *event* door), row 56's wire is
    /// `vm_cptr + vector`, and every carrying surface now scopes
    /// the claim to the event door (the doc also lists the full
    /// set). The conclusion stands: no vector-bearing scoped
    /// door exists.
    #[test]
    fn corr_rev2_enumeration_scoped() {
        // The ABI rows re-anchored, and the full 130-row surface
        // still has no `SYS_VCPU_INJECT*`.
        let abi = read_anchor(ABI_RS);
        for row in [
            "SYS_VCPU_RUN: u64 = 52",
            "SYS_VCPU_PAUSE: u64 = 53",
            "SYS_VM_INJECT_INTERRUPT: u64 = 56",
            "SYS_VCPU_REGS: u64 = 71",
            "SYS_VCPU_SREGS: u64 = 72",
            "SYS_VCPU_KICK: u64 = 76",
        ] {
            assert!(abi.contains(row), "ABI missing {row}");
        }
        let rows: std::collections::BTreeSet<String> = abi
            .split("pub const ")
            .skip(1)
            .filter_map(|s| s.split(':').next())
            .filter(|n| n.starts_with("SYS_"))
            .map(|s| s.to_string())
            .collect();
        // Re-aim (integrator): live ABI count 131 --
        // SYS_VM_VCPU_INIT=94 landed via the ext-vcpu-init
        // lane; scoped-inject absence is unaffected.
        assert_eq!(rows.len(), 131, "ABI row count drifted");
        assert!(!abi.contains("SYS_VCPU_INJECT"), "scoped inject row exists");
        // Enumerate the vCPU-cptr doors live: a door fn is a
        // `pub fn` body referencing a `SYS_` constant; it is
        // vCPU-addressed iff `vcpu_cptr` rides its RDI arg. The
        // convenience wrappers (vcpu_reg_read &co) call the
        // door fns and reference no `SYS_` constant themselves.
        let sc = read_anchor(SYSCALLS_RS);
        let mut doors: Vec<String> = Vec::new();
        for chunk in sc.split("pub fn ").skip(1) {
            let body_end = chunk.find("\npub fn ").unwrap_or(chunk.len());
            let body = &chunk[..body_end];
            if !body.contains("SYS_") || !body.contains("vcpu_cptr") {
                continue;
            }
            if !body.contains("in(\"rdi\") vcpu_cptr") && !body.contains("vcpu_cptr, 0, 0, 0, 0") {
                continue;
            }
            for name in body.match_indices("SYS_VCPU_").map(|(i, _)| i) {
                let tail: String = body[name..]
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                doors.push(tail);
            }
        }
        doors.sort();
        doors.dedup();
        assert_eq!(
            doors,
            vec![
                "SYS_VCPU_KICK".to_string(),
                "SYS_VCPU_PAUSE".to_string(),
                "SYS_VCPU_REGS".to_string(),
                "SYS_VCPU_RUN".to_string(),
                "SYS_VCPU_SREGS".to_string(),
            ],
            "vCPU-cptr door set drifted: {doors:?}"
        );
        // KICK's wire is vectorless (four literal-0 tail args);
        // row 56's wire takes `vm_cptr` -- not vCPU-addressed.
        assert!(
            sc.contains("syscall(SYS_VCPU_KICK, vcpu_cptr, 0, 0, 0, 0)"),
            "kick wire shape drifted"
        );
        assert!(
            sc.contains("syscall(SYS_VM_INJECT_INTERRUPT, vm_cptr, vector as u64, 0, 0, 0)"),
            "inject wire shape drifted"
        );
        let space = read_anchor(SPACE_RS);
        assert!(
            space.contains("broadcast by definition"),
            "the broadcast contract comment drifted"
        );
        // Fixed surfaces: the overbroad enumeration is gone and
        // the event-door scope is named.
        let doc = flat(&read_anchor(LANE_DOC));
        assert!(
            !doc.contains("only vCPU-addressed door"),
            "lane doc still overbroad"
        );
        assert!(
            doc.contains("only vCPU-addressed *event* door"),
            "lane doc never scoped KICK to the event door"
        );
        assert!(
            doc.contains("RUN (52), PAUSE (53), REGS (71), SREGS (72), KICK (76)"),
            "lane doc never stated the full vCPU-cptr set"
        );
        let ledger = read_anchor(TRACKER);
        let rowf = flat(tracker_row(&ledger, "w25-vcpu-inject"));
        assert!(
            !rowf.contains("only vCPU-addressed door"),
            "impl TRACK-U row still overbroad"
        );
        assert!(
            rowf.contains("only vCPU-addressed *event* door"),
            "impl row never scoped KICK to the event door"
        );
        let pin = flat(&read_anchor(IMPL_PIN));
        assert!(
            !pin.contains("only vCPU-addressed door"),
            "impl pin still overbroad"
        );
        assert!(
            pin.contains("only vCPU-addressed *event* door"),
            "impl pin never scoped KICK to the event door"
        );
    }

    // === defect pins + addendum ===

    /// The two `defect_*_w25vi_rev*` pins are present verbatim
    /// in the frozen review file, the two finding ids are named
    /// in the review doc, and the corrective addendum closes
    /// exactly the two findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w25vi_rev1_never_calls_row56_false",
            "defect_n_w25vi_rev2_kick_only_door_overbroad",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        for id in ["F-W25VI-REV-1", "F-W25VI-REV-2"] {
            assert!(doc.contains(id), "finding {id} absent from review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-vcpu-inject)")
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
    /// the `vmm_smoke` delta is exactly the two named
    /// `smp_entry.rs` comment blocks; the frozen review pin file
    /// carries zero bytes in the delta.
    #[test]
    fn corr_scope_zero_production_bytes() {
        // Re-aim (integrator, union): the scope window pins the
        // corr lane's own commit range (its merge's first
        // parent base -> the corr merge) so later union grafts
        // (every production merge since) never enter it -- same
        // class as the cfg8/corr-mempolicy LANE_HEAD heal.
        let base =
            "6841cad71058ef0b730e1108a8c14ca8e3db46ff..d826473efe8bf9d01b5f62fe11b5bcf31c479fe8";
        assert!(!base.is_empty(), "merge-base empty");
        let names = diff_names(
            &base,
            &["kernel/src", "shared", "init", "libveridian", "tools"],
        );
        assert!(
            names.is_empty(),
            "corr lane authored production bytes: {names:?}"
        );
        let smoke = diff_names(&base, &["vmm_smoke/src"]);
        assert_eq!(
            smoke,
            vec![SMP_RS.to_string()],
            "vmm_smoke delta must be exactly the named smp_entry comments: {smoke:?}"
        );
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar + gate-log .gitignore negations all
    /// present; US-ASCII on this file, the corr doc, the review
    /// doc, and the corrected lane surfaces.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-vcpu-inject |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-vcpu-inject |"));
        assert!(
            tracker_row(&ledger, "w25-vcpu-inject").is_ascii(),
            "the corrected impl ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_vcpu_inject;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_vcpu_inject;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_vcpu_inject\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-vcpu-inject |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25VI-REV-1", "F-W25VI-REV-2"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            LANE_SIDECAR,
            SIDECAR,
            IMPL_PIN,
            SMP_RS,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The gate logs land under
        // kernel/logs/corr-w25-vcpu-inject/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-vcpu-inject/**/*.log",
            "!kernel/logs/corr-w25-vcpu-inject/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
