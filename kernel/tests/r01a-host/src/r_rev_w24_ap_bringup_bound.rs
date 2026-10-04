//! Lane `rev-w24-ap-bringup-bound`: the hostile independent review
//! of `w24-ap-bringup-bound` (impl `12c7b92af`, merged into
//! `wave1/integration` at `855ecb1b0`). Verdict: **REVISE** --
//! 0 critical / 0 major / 2 minor / 2 notes. Review doc
//! `docs/reviews/REVIEW-W24-AP-BRINGUP-BOUND.md`; evidence
//! `kernel/logs/rev-w24-ap-bringup-bound/`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! three authored sub-1MiB pages (ZPAGE 0x7000, GDT 0x9000, ACPI
//! 0xF0000) mapped `perms_rwx` at source with the initrd/LAPIC
//! residuals honestly scoped; the AP exit ledger byte-exact
//! through all 32 printed exits (real-mode verify_cpu at
//! cs=0x9800, the EFER rdmsr/wrmsr, the evolved `cr0=0x80050033
//! efer=0xd01` door image at exit 10, the kernel-VA CPUID at exit
//! 11, LAPIC MMIO at 0xfee00020 served, GS_BASE percpu write,
//! the cpuhp TIMER park at 0xffffffff812ffbab); the two-layer
//! attribution independently corroborated by ext-vmcs-state's
//! own committed carrier (identical 36-exit kernel-VA frontier
//! under the OLD perms_rw); bound honesty (`entry-budget` = the
//! never-stopped placeholder; zero `ext-smp AP bound:` lines);
//! per-vCPU census counters; impl production scope zero
//! kernel/src/shared/init/tools bytes; carrier identity
//! (sha256 + line counts byte-exact vs committed records).
//!
//! Four `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals them:
//!
//! - `defect_m_w24ap_rev1_diag_acc_mislabels` -- `w24_ept_diag`'s
//!   `match p1 >> 60` maps 1=>"read", 2=>"exec", 3=>"cond", _=>"?"
//!   while the door encodes `p1 = gva | access<<60` over
//!   `MemAccess{Read=0, Write=1, Exec=2, ReadWrite=3}` (vm.rs):
//!   Write prints "read", Read prints "?", `cond` names a class
//!   neither backend emits. Only Exec (the bound the arm was
//!   built around) labels correctly. FIXED: decode 0/1/2/3
//!   against the real enum.
//! - `defect_m_w24ap_rev2_kptr_scan_dead_band` -- the kptr scan's
//!   predicate `(0xffffff8000000000..0xffffffff00000000)
//!   .contains(&v)` is a VA hole: kernel text (tr_start ~
//!   0xffffffff81xxxxxx, the pointer the scan exists to find)
//!   sits above the exclusive upper bound, physmap (0xffff8880..)
//!   below the lower. The scan can never print. FIXED: a band
//!   covering the kernel-VA classes the comment names.
//! - `defect_n_w24ap_rev3_tracku_test_count` -- the TRACK-U row's
//!   pin cell reads "5 tests"; the committed pin file carries six
//!   `#[test]` fns and the sidecar says 6/6. FIXED: "6 tests".
//! - `defect_n_w24ap_rev4_companion_recipe_omitted` -- the
//!   sidecar's companion recipe records "Same command" but the
//!   "perms_rw restored" shape required an uncommitted three-site
//!   source toggle the record never names; the recorded commands
//!   cannot reproduce run 2. FIXED: the toggle is named in the
//!   COMPANION RUN section.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w24_ap_bringup_bound.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const SMP_ENTRY: &str = "vmm_smoke/src/linux_leg/smp_entry.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W24_AP_BRINGUP_BOUND.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w24-ap-bringup-bound.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w24_ap_bringup_bound.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-AP-BRINGUP-BOUND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w24-ap-bringup-bound.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w24-ap-bringup-bound/carrier-release.host-smp1-m768.log";
    const CARRIER_CMD: &str =
        "kernel/logs/w24-ap-bringup-bound/carrier-release.host-smp1-m768.cmd.txt";
    const BASE_DIAG_LOG: &str = "kernel/logs/w24-ap-bringup-bound/carrier-base-diag.log";
    const OLD_LOG: &str = "kernel/logs/ext-smp-ipi/carrier.log";
    const VMCS_LOG: &str = "kernel/logs/ext-vmcs-state/carrier.log";
    const MERGE_TIP: &str = "855ecb1b00e01baa340d559d0e0b3bd48fb2f384";
    const MERGE_PARENT1: &str = "6e21830136260e62252856724d9623c8af02567a";

    /// The committed log's lines that contain `prefix`.
    fn log_lines<'a>(log: &'a str, prefix: &str) -> Vec<&'a str> {
        log.lines().filter(|l| l.contains(prefix)).collect()
    }

    /// Pull `key=value` fields out of one census line and parse
    /// the value for `want` as u64 -- first number of a list
    /// field.
    fn census_field_u64(line: &str, want: &str) -> Option<u64> {
        for tok in line.split_whitespace() {
            if let Some((k, v)) = tok.split_once('=') {
                if k == want {
                    return v.split(',').next()?.parse::<u64>().ok();
                }
            }
        }
        None
    }

    /// `git show <rev>:<path>` -> file contents at that rev.
    fn git_show(rev: &str, path: &str) -> String {
        let out = Command::new("git")
            .args(["show", &format!("{rev}:{path}")])
            .current_dir(repo_root())
            .output()
            .expect("git show runs");
        assert!(out.status.success(), "git show {rev}:{path} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only <a> <b> -- <paths...>` -> names.
    fn diff_names(from: &str, to: &str, paths: &[&str]) -> Vec<String> {
        let mut args = vec!["diff", "--name-only", from, to, "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff {from}..{to} failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    /// `git log --first-parent --no-merges --name-only --format= <from>..HEAD`
    /// -> files touched by lane-authored non-merge commits only. A
    /// `git diff <tip>..HEAD` after a base-merge union credits the
    /// sibling's merged bytes to this lane; walking the first-parent
    /// non-merge chain isolates what this lane authored.
    fn lane_authored_names(from: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{from}..HEAD");
        let mut args = vec![
            "log",
            "--first-parent",
            "--no-merges",
            "--name-only",
            "--format=",
            range.as_str(),
            "--",
        ];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git log runs");
        assert!(out.status.success(), "git log {from}..HEAD failed");
        let mut names: Vec<String> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// `sha256sum <path>` of a committed file, recomputed live.
    fn live_sha256(rel: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(rel)
            .current_dir(repo_root())
            .output()
            .expect("sha256sum runs");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string()
    }

    /// `git merge-base --is-ancestor <a> <b>` -> exit status.
    fn is_ancestor(anc: &str, desc: &str) -> bool {
        Command::new("git")
            .args(["merge-base", "--is-ancestor", anc, desc])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs")
            .status
            .success()
    }

    // --- A. green re-derivation pins -----------------------

    /// Both new carriers' identities: live sha256 + line counts
    /// against the committed `.cmd.txt` and sidecar records.
    #[test]
    fn carrier_identity_verbatim() {
        let sha_c = live_sha256(CARRIER_LOG);
        let sha_b = live_sha256(BASE_DIAG_LOG);
        let cmd = read_anchor(CARRIER_CMD);
        assert!(cmd.contains(&sha_c), "cmd.txt lost canonical sha");
        let side = read_anchor(LANE_SIDECAR);
        assert!(side.contains(&sha_c), "sidecar lost canonical sha");
        assert!(side.contains(&sha_b), "sidecar lost base-diag sha");
        let log_c = read_anchor(CARRIER_LOG);
        let log_b = read_anchor(BASE_DIAG_LOG);
        assert_eq!(
            log_c.lines().count(),
            30_535,
            "canonical line count drifted"
        );
        assert_eq!(
            log_b.lines().count(),
            30_534,
            "base-diag line count drifted"
        );
        // The two runs are genuinely distinct executions:
        // physical addresses and counters diverge, so one is not
        // a doctored copy of the other.
        assert!(
            !log_c.contains("bsp-attempts=2915"),
            "canonical carries the companion's counters"
        );
        assert!(log_b.contains("bsp-attempts=2915"));
    }

    /// THE FIX: the three authored pages carry perms_rwx at the
    /// exact map sites; initrd keeps perms_rw; the LAPIC stub is
    /// cfg-gated unmapped under ext-smp-ipi; the perms aliases
    /// compose correctly.
    #[test]
    fn fix_faithful_at_source() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let perms_rw = GMAP_PERM_READ | GMAP_PERM_WRITE;",
            "let perms_rwx = perms_rw | GMAP_PERM_EXEC;",
            "gmem_map(gmem_cptr, slot, ZPAGE_GPA as u64, perms_rwx)",
            "gmem_map(gmem_cptr, slot, GDT_GPA as u64, perms_rwx)",
            "gmem_map(gmem_cptr, slot, ACPI_GPA as u64, perms_rwx)",
            "gmem_map(gmem_cptr, slot, CMDLINE_GPA as u64, perms_rwx)",
            "perms_rw -- a high-GPA data payload outside this class",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // The LAPIC stub keeps perms_rw inside a `!cfg!(feature
        // = "ext-smp-ipi")` guard -- skipped under this feature,
        // the MMIO arm serves the window instead.
        assert!(leg.contains("LAPIC_STUB_GPA, perms_rw"));
        assert!(
            leg.contains("!cfg!(feature = \"ext-smp-ipi\")"),
            "LAPIC stub lost its cfg gate"
        );
        // No authored page regressed to perms_rw.
        for gpa in ["ZPAGE_GPA", "GDT_GPA", "ACPI_GPA", "CMDLINE_GPA"] {
            assert!(
                !leg.contains(&format!("{gpa} as u64, perms_rw)")),
                "{gpa} regressed to exec-deny"
            );
        }
    }

    /// AP PROGRESS: the exit ledger byte-exact in the committed
    /// canonical log -- real-mode verify_cpu, the EFER pair, the
    /// evolved door image, kernel-VA CPUID, LAPIC MMIO, GS_BASE,
    /// the cpuhp park -- plus the census verbatim.
    #[test]
    fn ap_exit_ledger_verbatim() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "[vmm_smoke] ext-smp AP entry: cs-base=0x99000 rip=0",
            "ext-smp AP exit: n=1 kind=0x5 p0=0x0 p1=0x0 rip=0x1078 cr0=0x60000030 efer=0x0 cs=0x9800",
            "ext-smp AP exit: n=7 kind=0xf p0=0x1c p1=0x0 rip=0x99fa1 cr0=0x50033 efer=0x0 cs=0x8",
            "ext-smp AP exit: n=8 kind=0x4 p0=0xc0000080 p1=0x0 rip=0x99fb0",
            "ext-smp AP exit: n=9 kind=0x4 p0=0x1c0000080 p1=0x901 rip=0x99fcd",
            "ext-smp AP exit: n=10 kind=0xf p0=0x1c p1=0x0 rip=0x99fd5 cr0=0x80050033 efer=0xd01 cs=0x8",
            "ext-smp AP exit: n=11 kind=0x5 p0=0xc000008000000000 p1=0x0 rip=0xffffffff812a058b cr0=0x80050033 efer=0xd01 cs=0x10",
            "ext-smp AP exit: n=20 kind=0x7 p0=0xfee00020 p1=0x0 rip=0xffffffff812a0484",
            "ext-smp AP exit: n=21 kind=0x4 p0=0x1c0000101 p1=0xffff88808bc8c000",
            "ext-smp AP exit: n=32 kind=0xc p0=0x0 p1=0x0 rip=0xffffffff812ffbab",
        ] {
            assert!(log.contains(needle), "carrier lost {needle}");
        }
        assert_eq!(
            log_lines(&log, "ext-smp AP exit:").len(),
            32,
            "printed ledger drifted"
        );
        assert!(log.contains(
            "ext-smp done: icr=4 init=1 deassert=1 sipi=2 drop=1 vector=0x99 bsp-attempts=2916 bsp-exits=2916 ap-attempts=36 ap-exits=36 ap-failures=0 rip-changes=31 protected=1 long=1 cpl3=0 bound=entry-budget"
        ));
        // The stale door print of the old run is gone at exit 10;
        // the old bound's name never appears.
        assert!(!log.contains("ext-smp AP bound: unhandled-AP-EPT"));
        assert!(!log.contains("p0=0x7000"));
    }

    /// THE TWO-LAYER ATTRIBUTION: ext-vmcs-state's own committed
    /// carrier -- run under the OLD perms_rw before this lane --
    /// already carries the identical kernel-VA frontier; the
    /// prior lane's carrier carries the old bound; db1292091 is
    /// an ancestor of the merge tip; the relocated sreg sync
    /// follows the CR-emulation folds at HEAD.
    #[test]
    fn upstream_layer_corroborated() {
        let vmcs = read_anchor(VMCS_LOG);
        assert!(vmcs.contains(
            "ext-smp AP exit: n=11 kind=0x5 p0=0xc000008000000000 p1=0x0 rip=0xffffffff812a058b"
        ));
        assert!(vmcs.contains("ap-attempts=36 ap-exits=36"));
        assert!(vmcs.contains("bound=entry-budget"));
        assert!(vmcs.contains("rip=0xffffffff812ffbab"));
        let old = read_anchor(OLD_LOG);
        assert!(old.contains("ext-smp AP bound: unhandled-AP-EPT"));
        assert!(old.contains("p0=0x7000 p1=0x2000000000000000 rip=0x6fff"));
        assert!(old.contains("ap-attempts=11 ap-exits=11"));
        assert!(old.contains("long=0"));
        assert!(
            is_ancestor("db1292091aac6e1a716c2d07b7b9afbc4022721b", MERGE_TIP),
            "ext-vmcs-state not in merge ancestry"
        );
        // The relocated sync follows both CR emulators and the
        // regs fold at HEAD -- the evolved-image mechanism is in.
        let run = read_anchor(VMXRUN_RS);
        let regs = run
            .find("vmx::sync_regs_from_vmcs(regs, &frame)")
            .expect("regs sync lost");
        let sregs = run
            .find("vmx::sync_sregs_from_vmcs(&mut vmcs.sregs)")
            .expect("sregs sync lost");
        let cr0emu = run.find("vmx::emulate_cr0_write").expect("cr0 emu lost");
        let cr4emu = run.find("vmx::emulate_cr4_write").expect("cr4 emu lost");
        assert!(
            regs < cr0emu && cr0emu < sregs && cr4emu < sregs,
            "sync order drifted from post-emulation"
        );
        let vm = read_anchor(VM_RS);
        assert!(vm.contains("pub(crate) evolved: VmxGuestState"));
        assert!(vm.contains("pub(crate) struct VmxGuestState"));
    }

    /// BOUND HONESTY: no AP stop fired on either new run;
    /// `bound=entry-budget` is the armed placeholder; the cpuhp
    /// park dominates the printed tail; the per-vCPU census is
    /// honest and the next bound is the BSP-side handshake named
    /// in the doc.
    #[test]
    fn bound_honesty() {
        for path in [CARRIER_LOG, BASE_DIAG_LOG] {
            let log = read_anchor(path);
            assert!(
                !log.contains("ext-smp AP bound:"),
                "{path} carried an AP stop line"
            );
            assert!(log.contains("bound=entry-budget"));
        }
        let log = read_anchor(CARRIER_LOG);
        let park = log.matches("rip=0xffffffff812ffb").count();
        assert!(park >= 5, "cpuhp park rips missing: {park}");
        // entry-budget is the placeholder: it is set at
        // Action::Start and only a real stop overwrites it.
        let entry = read_anchor(SMP_ENTRY);
        assert!(entry.contains("\"entry-budget\""));
        assert!(entry.contains("self.stop(\"unhandled-AP-EPT\");"));
        assert!(entry.contains("fn stop("));
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "SYNC_STATE_ALIVE",
            "SYNC_STATE_SHOULD_ONLINE",
            "cpuhp_ap_sync_alive",
            "entry-budget",
        ] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
    }

    /// Per-vCPU census: the done line parses to the doc's
    /// verbatim fields on both runs, and the BSP/AP counters are
    /// distinct (bsp-attempts != ap-attempts).
    #[test]
    fn per_vcpu_census_fields() {
        for (path, bsp) in [(CARRIER_LOG, 2916), (BASE_DIAG_LOG, 2915)] {
            let log = read_anchor(path);
            let done = log
                .lines()
                .filter(|l| l.contains("ext-smp done:"))
                .last()
                .unwrap_or("");
            assert_eq!(census_field_u64(done, "bsp-attempts"), Some(bsp));
            assert_eq!(census_field_u64(done, "ap-attempts"), Some(36));
            assert_eq!(census_field_u64(done, "ap-exits"), Some(36));
            assert_eq!(census_field_u64(done, "ap-failures"), Some(0));
            assert_eq!(census_field_u64(done, "long"), Some(1));
            assert_eq!(census_field_u64(done, "protected"), Some(1));
            assert_eq!(census_field_u64(done, "cpl3"), Some(0));
            assert_eq!(census_field_u64(done, "sipi"), Some(2));
            assert_eq!(census_field_u64(done, "drop"), Some(1));
        }
        // cpu1's per-cpu threads exist in the task dump.
        let log = read_anchor(CARRIER_LOG);
        assert!(log.contains("comm=0x312f7068757063"));
        assert!(log.contains("comm=cpuhp/1"));
        assert!(log.contains("comm=migration/1"));
        assert!(log.contains("comm=ksoftirqd/1"));
        assert!(log.contains("comm=kworker/1:0"));
        // No userspace claim.
        assert!(log.contains("user_exits=0"));
    }

    /// The companion run: identical frontier under the restored
    /// perms_rw, zero diag bytes -- the upstream trigger is gone
    /// and no unhandled EPT recurred.
    #[test]
    fn companion_frontier_verbatim() {
        let log = read_anchor(BASE_DIAG_LOG);
        for needle in [
            "ext-smp AP exit: n=11 kind=0x5 p0=0xc000008000000000 p1=0x0 rip=0xffffffff812a058b",
            "rip=0xffffffff812ffbab",
            "ext-smp done: icr=4 init=1 deassert=1 sipi=2 drop=1 vector=0x99",
        ] {
            assert!(log.contains(needle), "base-diag lost {needle}");
        }
        assert!(!log.contains("w24 diag gpa="));
        assert!(!log.contains("ext-smp AP bound:"));
        assert_eq!(log_lines(&log, "ext-smp AP exit:").len(), 32);
    }

    /// Impl scope: the merge's production surface is exactly the
    /// two vmm_smoke files; zero kernel/src/shared/init/tools/
    /// libveridian bytes. This lane authors zero production bytes.
    #[test]
    fn impl_scope_zero_production_bytes() {
        let prod = diff_names(
            MERGE_PARENT1,
            MERGE_TIP,
            &["kernel/src", "shared", "init", "libveridian", "tools"],
        );
        assert!(
            prod.is_empty(),
            "impl touched kernel/src/shared/init/libveridian/tools: {prod:?}"
        );
        let smoke = diff_names(MERGE_PARENT1, MERGE_TIP, &["vmm_smoke/src"]);
        assert_eq!(
            smoke,
            vec![
                "vmm_smoke/src/linux_leg.rs".to_string(),
                "vmm_smoke/src/linux_leg/smp_entry.rs".to_string()
            ],
            "impl vmm_smoke scope drifted"
        );
        // Lane-authored surface: first-parent non-merge commits
        // only -- a `diff <tip>..HEAD` after a base-merge union
        // credits the sibling's merged bytes to this lane.
        let rev = lane_authored_names(
            MERGE_TIP,
            &[
                "kernel/src",
                "shared",
                "init",
                "libveridian",
                "tools",
                "vmm_smoke/src",
            ],
        );
        assert!(
            rev.is_empty(),
            "rev lane authored production bytes: {rev:?}"
        );
    }

    /// Docs + records hold the claimed mechanisms and identities:
    /// the lane doc's two-layer story + diag description; the
    /// sidecar's BASE/COMMITS/sha records; the gate logs present.
    #[test]
    fn docs_sidecar_records_hold() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "perms_rwx",
            "perms_rw",
            "ext-vmcs-state",
            "db1292091",
            "secondary_startup_64",
            "cpuhp_ap_sync_alive",
            "0xffffffff812ffbab",
            "w24_ept_diag",
            "entry-budget",
            "long=1",
            "unhandled-AP-EPT",
        ] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            "b738f8dc57a73effe39dcc33846f1ded53a3bf15",
            "a8e113c2ed8c5b199dce1af62f3c824d33b51c721d1b82565ced888ce74a451e",
            "6f3a49b819b8f9ab69f85eb5a5c19107b63fe7d38cd6933ff4eaf99b15609815",
            "PASS-bound-moved",
            "entry-budget",
        ] {
            assert!(side.contains(needle), "sidecar lost {needle}");
        }
        let pin = read_anchor(IMPL_PIN);
        let n_tests = pin.matches("#[test]").count();
        assert_eq!(n_tests, 6, "impl pin test count drifted");
        for gate in [
            "kernel/logs/w24-ap-bringup-bound/vmm-check.log",
            "kernel/logs/w24-ap-bringup-bound/feature-check.log",
            "kernel/logs/w24-ap-bringup-bound/abi-freeze.log",
            "kernel/logs/w24-ap-bringup-bound/rustfmt-own.log",
        ] {
            assert!(repo_root().join(gate).exists(), "missing gate log {gate}");
        }
    }

    /// Rev-lane bookkeeping: review doc, evidence slices, source
    /// audit, suite-diff, sidecar, TRACK-U END row, lib.rs x3
    /// admits, .gitignore negation, US-ASCII authored bytes.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w24-ap-bringup-bound/evidence-slices.log",
            "kernel/logs/rev-w24-ap-bringup-bound/source-audit.log",
            "kernel/logs/rev-w24-ap-bringup-bound/suite-failed-diff.txt",
            SIDECAR,
            LANE_DOC,
            LANE_SIDECAR,
            CARRIER_LOG,
            BASE_DIAG_LOG,
            CARRIER_CMD,
            IMPL_PIN,
            VMCS_LOG,
            OLD_LOG,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w24_ap_bringup_bound\""));
        assert!(lib.contains("| w24-ap-bringup-bound-rev |"));
        assert!(lib.contains("pub mod r_rev_w24_ap_bringup_bound;"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w24-ap-bringup-bound-rev |"));
        assert!(tracker.contains("| w24-ap-bringup-bound |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w24-ap-bringup-bound/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w24_ap_bringup_bound;"));
        assert!(successor_admits("| w24-ap-bringup-bound-rev |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "rev sidecar US-ASCII");
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces ---

    /// F-W24AP-REV-1 (m): `w24_ept_diag`'s access-class decode is
    /// `match p1 >> 60 { 1 => "read", 2 => "exec", 3 => "cond",
    /// _ => "?" }` while the door encodes `MemAccess{Read=0,
    /// Write=1, Exec=2, ReadWrite=3}` at `p1 = gva | access<<60`
    /// (vm.rs). On the live classes: Write (1) prints "read",
    /// Read (0) -- the most common class -- prints "?", and
    /// "cond" invents a name for a value neither backend emits.
    /// FIXED: every arm names the real class -- a `0 =>` arm
    /// exists, `1 => "read"` and `3 => "cond"` are gone.
    #[test]
    fn defect_m_w24ap_rev1_diag_acc_mislabels() {
        let entry = read_anchor(SMP_ENTRY);
        // The door encoding the decode must match, re-derived.
        let vm = read_anchor(VM_RS);
        assert!(vm.contains("Read = 0"));
        assert!(vm.contains("Write = 1"));
        assert!(vm.contains("Exec = 2"));
        assert!(vm.contains("(access as u64) << 60"));
        // FIXED surface: the match covers all four classes with
        // honest labels.
        assert!(
            !entry.contains("1 => \"read\""),
            "diag still labels Write(1) as read"
        );
        assert!(
            !entry.contains("3 => \"cond\""),
            "diag still invents cond for ReadWrite(3)"
        );
        assert!(entry.contains("0 =>"), "diag still leaves Read(0) unnamed");
    }

    /// F-W24AP-REV-2 (m): the kptr scan's predicate
    /// `(0xffffff8000000000..0xffffffff00000000).contains(&v)` is a
    /// VA hole -- the `trampoline_header->start` value it exists
    /// to find (kernel text, ~0xffffffff81xxxxxx) is above the
    /// exclusive upper bound and physmap (0xffff8880..) is below
    /// the lower. The scan is dead by construction for its stated
    /// purpose. FIXED: the predicate's band covers the kernel-VA
    /// classes the comment names -- re-derived live: parse the
    /// `..` bounds off the contains line and require the observed
    /// tr_start class inside.
    #[test]
    fn defect_m_w24ap_rev2_kptr_scan_dead_band() {
        let entry = read_anchor(SMP_ENTRY);
        let line = entry
            .lines()
            .find(|l| l.contains("contains(&v)"))
            .expect("kptr scan removed, not fixed");
        // Parse (LO..HI).contains(&v) -- `..=` tolerated.
        let open = line.find('(').expect("kptr predicate shape drifted");
        let dots = line.find("..").expect("kptr range drifted");
        let close = line.find(')').expect("kptr range drifted");
        let parse = |s: &str| -> u64 {
            u64::from_str_radix(
                &s.trim()
                    .trim_start_matches('=')
                    .trim()
                    .replace('_', "")
                    .replace("0x", ""),
                16,
            )
            .expect("kptr bound parse")
        };
        let lo = parse(&line[open + 1..dots]);
        let hi = parse(&line[dots + 2..close]);
        // The observed landing: exit 11's rip=0xffffffff812a058b
        // is the class tr_start holds. The band must cover it.
        assert!(
            lo <= 0xffff_ffff_8100_0000 && hi >= 0xffff_ffff_8200_0000,
            "kptr band {lo:#x}..{hi:#x} still excludes the kernel-text VA \
             the scan exists to find (0xffffffff81xxxxxx)"
        );
    }

    /// F-W24AP-REV-3 (n): the TRACK-U row's pin cell records
    /// "5 tests" while the committed pin file carries six
    /// #[test] fns (sidecar: 6/6 green). FIXED: "6 tests" on the
    /// row.
    #[test]
    fn defect_n_w24ap_rev3_tracku_test_count() {
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(pin.matches("#[test]").count(), 6);
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w24-ap-bringup-bound |"))
            .expect("TRACK-U row lost");
        assert!(
            row.contains("6 tests"),
            "TRACK-U row still miscounts the pin file (5 vs 6)"
        );
    }

    /// F-W24AP-REV-4 (n): the sidecar's COMPANION RUN section
    /// records "Same command" but omits the uncommitted source
    /// toggle (the three authored-page map sites reverted to
    /// perms_rw) that produced the "perms_rw restored" shape --
    /// the recorded commands cannot reproduce run 2. FIXED: the
    /// section names the toggle mechanism.
    #[test]
    fn defect_n_w24ap_rev4_companion_recipe_omitted() {
        let side = read_anchor(LANE_SIDECAR);
        let at = side.find("COMPANION RUN").expect("companion section lost");
        let end = side[at..]
            .find("FORMAL REPRODUCTION")
            .map(|i| at + i)
            .unwrap_or(side.len());
        let section = &side[at..end];
        for marker in ["revert", "uncommitted", "toggle", "perms_rwx"] {
            if section.contains(marker) {
                return;
            }
        }
        panic!(
            "companion recipe still omits the source toggle: the recorded \
             commands produce perms_rwx, not the restored perms_rw shape"
        );
    }
}
