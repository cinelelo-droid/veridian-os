//! Lane `rev-w24-cpuhp-online`: the hostile independent review
//! of `w24-cpuhp-online` (impl `c2da36f3f`, merged into
//! `wave1/integration` at `683cc1ec5`; merge parents `c2da36f3f`
//! + `162de50d6`; impl's own base `99edf8e52`). Verdict:
//! **SOUND** -- 0 critical / 0 major / 0 minor / 2 notes. Review
//! doc `docs/reviews/REVIEW-W24-CPUHP-ONLINE.md`; evidence
//! `kernel/logs/rev-w24-cpuhp-online/`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! carrier identity (sha256 + line count byte-exact vs the
//! committed `.cmd.txt` and sidecar records); the sync-state
//! walk `v=1 KICKED -> v=3 ALIVE -> v=4 SHOULD_ONLINE -> v=5
//! CPU_ONLINE` verbatim + ordered with the probe's VA math
//! re-derived to `0xffff88800f318018`; the AP->BSP
//! call-function IPI bridged end to end (three `w24 xipi dm=0
//! vec=0x0xfb` sends, all three delivered -- two via the
//! park-wake path `w23 inj src=wake`, one via the serviced path
//! `w23 inj src=ipi vec=0x0xfb @exit=2924`; the w23 ledger
//! closes `ipi=1 wake=4`); the three closed layers all
//! vmm_smoke-only (park-poll interleave, LAPIC-id `>> 24`
//! normalization, storm gate + `remote_ipi` mailbox) with zero
//! kernel/src/shared/init/tools/libveridian bytes in the lane
//! delta; the per-vCPU census byte-exact (`bsp-attempts=2926
//! bsp-exits=2926 ap-attempts=236 ap-exits=236 ap-failures=0
//! rip-changes=186`); the AP-HLT-frontier bound mechanism-correct
//! (the inject door takes vm+vector, every >=32 commit is a
//! broadcast by contract) and honestly named.
//!
//! Two `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals them:
//!
//! - `defect_n_w24ch_rev1_remote_ipi_single_slot` -- the
//!   remote-IPI mailbox is single-slot end to end with silent
//!   overwrite: the sender's `remote_ipi` Option drops an
//!   undrained second send, and `latch_remote_ipi` writes the
//!   shared `self.ipi` latch unconditionally, overwriting a
//!   pending different-vector send (self-IPI/MSI/earlier
//!   forward) with no drop count and no print. Unexercised on
//!   this run (3/3 delivered, serialized same-vector) but a
//!   latent loss in lane-new machinery. FIXED: a counted or
//!   printed drop, or a queued/coalesce-checked latch.
//! - `defect_n_w24ch_rev2_bound_names_kick` -- the bound's
//!   absolute phrasing "no AP-targeted wake source" omits
//!   `SYS_VCPU_KICK`: a vCPU-scoped poke exists
//!   (syscalls.rs:808, used by the leg for virtio drains) but
//!   carries no vector, producing only a no-op KICK exit -- the
//!   bound's conclusion stands but the record should name the
//!   kick and why it cannot carry the call-function vector.
//!   FIXED: the doc or sidecar names the kick beside the bound.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w24_cpuhp_online.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const SMP_ENTRY: &str = "vmm_smoke/src/linux_leg/smp_entry.rs";
    const CONSUMER: &str = "vmm_smoke/src/boot/consumer.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const SYSCALLS: &str = "libveridian/src/syscalls.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W24_CPUHP_ONLINE.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w24-cpuhp-online.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w24_cpuhp_online.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-CPUHP-ONLINE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w24-cpuhp-online.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w24-cpuhp-online/carrier-release.host-smp1-m768.log";
    const CARRIER_CMD: &str = "kernel/logs/w24-cpuhp-online/carrier-release.host-smp1-m768.cmd.txt";
    /// wave1/integration merge tip this review cut from.
    const MERGE_TIP: &str = "683cc1ec5cbb813be110909518cc5e550470163e";
    /// The impl lane's own base -- lane delta = base..impl tip.
    const IMPL_BASE: &str = "99edf8e529700a7b26424ef09d462819669bcdfa";
    /// The impl lane tip (merge first parent).
    const IMPL_TIP: &str = "c2da36f3f3932c603fb9a88dcc21922628f48f8e";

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

    /// Carrier identity: live sha256 + line count against the
    /// committed `.cmd.txt` and sidecar records; the run
    /// completed honestly (terminal marker observed, exit 0).
    #[test]
    fn carrier_identity_verbatim() {
        let sha = live_sha256(CARRIER_LOG);
        assert_eq!(
            sha, "a9bc28bd607376cf0671a9173a0b9c2bb5711da9fa7887e92a97ec2ccf8a1250",
            "carrier sha drifted"
        );
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 29_659, "carrier line count drifted");
        let cmd = read_anchor(CARRIER_CMD);
        assert!(cmd.contains(&sha), ".cmd.txt lost canonical sha");
        let side = read_anchor(LANE_SIDECAR);
        assert!(side.contains(&sha), "sidecar lost canonical sha");
    }

    /// THE SYNC-STATE WALK: the five `w24 sync` lines are present
    /// byte-verbatim and in order -- the va resolve (with the
    /// probe math fields), v=1 KICKED, v=3 ALIVE, v=4
    /// SHOULD_ONLINE, v=5 CPU_ONLINE. The printed n= values are
    /// the AP's own entry counter and are monotone.
    #[test]
    fn sync_state_walk_ordered() {
        let log = read_anchor(CARRIER_LOG);
        let walk = log_lines(&log, "w24 sync");
        assert_eq!(walk.len(), 5, "sync line count drifted: {walk:?}");
        assert_eq!(
            walk[0],
            "[vmm_smoke] w24 sync va=0xffff88800f318018 off=0xffff88808bb8c000 this_off=0xffff88808bb8c000 apva=0xffff88800f318018 gs=0x0 alt_this=0x0 altva=0xffffffff8378c018"
        );
        assert_eq!(walk[1], "[vmm_smoke] w24 sync v=1 n=1");
        assert_eq!(walk[2], "[vmm_smoke] w24 sync v=3 n=26");
        assert_eq!(walk[3], "[vmm_smoke] w24 sync v=4 n=27");
        assert_eq!(walk[4], "[vmm_smoke] w24 sync v=5 n=214");
        // The resolve prints `apva == va`: the AP's own
        // `gs:this_cpu_off` resolution lands on the canonical
        // percpu cell -- the LAPIC-id fix made visible. The
        // single altsync probe read v=0 under gs=0 (the BSP/
        // template cell) and then stayed silent -- live but
        // correctly non-firing.
        assert!(walk[0].contains("apva=0xffff88800f318018"));
        let alt = log_lines(&log, "w24 altsync");
        assert_eq!(alt.len(), 1);
        assert_eq!(alt[0], "[vmm_smoke] w24 altsync v=0 n=1");
        // The probe VA math re-derives: cpuhp_state
        // 0xffffffff8378bfe0 + off 0xffff88808bb8c000 + field
        // offset 0x38 = 0xffff88800f318018.
        let entry = read_anchor(SMP_ENTRY);
        assert!(entry.contains("W24_CPUHP_STATE_VA"));
        assert!(entry.contains("0xffff_ffff_8378_bfe0"));
        assert!(entry.contains("W24_AP_SYNC_STATE_OFF"));
        assert!(entry.contains("wrapping_add(W24_AP_SYNC_STATE_OFF)"));
    }

    /// THE IPI BRIDGE: three `w24 xipi dm=0 vec=0x0xfb` sends
    /// (the doc's ledger quotes n=174 verbatim), all three
    /// delivered -- two via the park-wake path (`w23 inj
    /// src=wake vec=0x0xfb`) and one via the serviced path
    /// (`w23 inj src=ipi vec=0x0xfb @exit=2924`). The w23 done
    /// ledger closes the accounting: `ipi=1 wake=4` (two
    /// forwarded call-functions + two BSP own-deadline wakes
    /// vec=0xec through the park path, plus the one serviced
    /// IPI).
    #[test]
    fn ipi_bridge_delivery_closed() {
        let log = read_anchor(CARRIER_LOG);
        let xipi = log_lines(&log, "w24 xipi");
        assert_eq!(xipi.len(), 3, "xipi send count drifted: {xipi:?}");
        assert_eq!(xipi[0], "[vmm_smoke] w24 xipi dm=0 vec=0x0xfb n=174");
        assert_eq!(xipi[1], "[vmm_smoke] w24 xipi dm=0 vec=0x0xfb n=216");
        assert_eq!(xipi[2], "[vmm_smoke] w24 xipi dm=0 vec=0x0xfb n=230");
        // Deliveries: every forwarded call-function landed.
        assert!(log.contains("[vmm_smoke] w23 inj src=wake vec=0x0xfb @exit=2907"));
        assert!(log.contains("[vmm_smoke] w23 inj src=wake vec=0x0xfb @exit=2913"));
        assert!(log.contains("[vmm_smoke] w23 inj src=ipi vec=0x0xfb @exit=2924"));
        // The BSP's own deadline wakes also rode the park path
        // (vec=0xec src=2) -- the deliveries that used to die at
        // the occupied door.
        assert!(log.contains("[vmm_smoke] w15 wake vec=0xfb src=3 entry=1 polls=170"));
        assert!(log.contains("[vmm_smoke] w15 wake vec=0xfb src=3 entry=3 polls=1"));
        assert!(log.contains("[vmm_smoke] w15 wake vec=0xec src=2 entry=2 polls=13"));
        assert!(log.contains("[vmm_smoke] w15 wake vec=0xec src=2 entry=4 polls=1"));
        // Ledger accounting closes: ipi=1 serviced + wake=4 park.
        let done = log
            .lines()
            .filter(|l| l.contains("w23 done:"))
            .last()
            .unwrap_or("");
        assert_eq!(census_field_u64(done, "ipi"), Some(1));
        assert_eq!(census_field_u64(done, "wake"), Some(4));
        assert_eq!(census_field_u64(done, "due"), Some(11));
        assert_eq!(census_field_u64(done, "vec30"), Some(0));
        assert_eq!(census_field_u64(done, "io"), Some(0));
        assert_eq!(census_field_u64(done, "pic"), Some(0));
    }

    /// THE THREE CLOSED LAYERS, anchored in merged HEAD sources:
    /// (1) the park-poll interleave runs the AP's slice inside
    /// the BSP's halt park and counts steps/commits/refusals;
    /// (2) `local_apic_id` normalizes `raw >> 24` under xAPIC and
    /// the LAPIC_ID MSR read + ICR `id << 24` write + `dest ==
    /// id & 0xff` physical decode round-trip the format; (3) the
    /// broadcast-storm gate `ap_broadcast_noisy` parks recurring
    /// wakes pre-ONLINE while NMI + the `ipi` latch ride ungated,
    /// and the `remote_ipi` mailbox bridges AP->BSP.
    #[test]
    fn three_layers_at_source() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w24_park_steps = 0u64;",
            "let mut w24_park_commits = 0u64;",
            "let mut w24_park_refused = 0u64;",
            "w24_park_steps += 1",
            "smp.complete()",
            "park.lapic",
            "!ap_noisy || park.lapic.pending_ipi().is_some()",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        let con = read_anchor(CONSUMER);
        for needle in [
            "pub fn local_apic_id(&self) -> u32",
            "raw >> 24",
            "LAPIC_ID => u64::from(self.local_apic_id())",
            "dest == id & 0xff",
            "remote_ipi: Option<(u8, u8)>",
            "pub fn take_remote_ipi(&mut self) -> Option<(u8, u8)>",
            "pub fn latch_remote_ipi(&mut self, dm: u8, vector: u8)",
            "self.remote_ipi = Some((dm as u8, vector))",
        ] {
            assert!(con.contains(needle), "consumer.rs lost {needle}");
        }
        let entry = read_anchor(SMP_ENTRY);
        for needle in [
            "pub fn ap_broadcast_noisy(&self) -> bool",
            "self.sync_last < 5",
            "while let Some((dm, vec)) = self.lapic.take_remote_ipi()",
            "bsp_lapic.latch_remote_ipi(dm, vec)",
            "w24 xipi dm=",
            "self.stop(\"AP-HLT-frontier\")",
        ] {
            assert!(entry.contains(needle), "smp_entry.rs lost {needle}");
        }
        // Prior state at the impl's own base was census-only for
        // the Remote destination: no latch existed.
        let base_con = git_show(IMPL_BASE, CONSUMER);
        assert!(
            !base_con.contains("pub fn latch_remote_ipi"),
            "remote_ipi latch predates the lane? re-check scope"
        );
        assert!(
            !base_con.contains("take_remote_ipi"),
            "remote_ipi drain predates the lane? re-check scope"
        );
    }

    /// THE NAMED BOUND: mechanism-correct against the untouched
    /// kernel contract and honestly reported -- the door takes
    /// vm+vector (no vCPU arg), every >=32 commit broadcasts by
    /// definition, occupancy refuses honestly; the run stopped at
    /// the HLT exit exactly once and the census line carries the
    /// bound name. No fabricated post-bound progress.
    #[test]
    fn ap_hlt_frontier_bound_honest() {
        let space = read_anchor(SPACE_RS);
        for needle in [
            "fn vm_inject_interrupt(",
            "broadcast by definition",
            "InjectOccupied",
            "inject_interrupt_vcpu",
        ] {
            assert!(space.contains(needle), "space.rs lost {needle}");
        }
        // The syscall surface: inject is vm+vector; the scoped
        // kick exists but carries no vector (its exit is a
        // no-op arm -- see the defect pin for the naming gap).
        let sys = read_anchor(SYSCALLS);
        assert!(sys.contains("pub fn vm_inject_interrupt(vm_cptr: u64, vector: u8)"));
        assert!(sys.contains("pub fn vcpu_kick(vcpu_cptr: u64)"));
        let entry = read_anchor(SMP_ENTRY);
        assert!(entry.contains("VCPU_RUN_EXIT_KICK => {}"));
        let log = read_anchor(CARRIER_LOG);
        let bound = log_lines(&log, "ext-smp AP bound:");
        assert_eq!(bound.len(), 1, "bound print count drifted: {bound:?}");
        assert_eq!(bound[0], "[vmm_smoke] ext-smp AP bound: AP-HLT-frontier");
        // No other stop names fired; no fabricated progress
        // after the bound (the bound line is the last AP action
        // short of the done census).
        assert!(!log.contains("bound=entry-budget"));
        assert!(!log.contains("unhandled-AP-"));
        assert!(!log.contains("bound=32768"));
        // The bound is the genuinely last sync state: v=5 printed
        // before it and nothing claims v=6+.
        assert!(!log.contains("w24 sync v=6"));
    }

    /// CENSUS: the done line parses to the doc's verbatim fields
    /// and the per-vCPU counters are genuinely distinct
    /// (bsp_entries on the leg vs entries/exits/failures on Ap).
    #[test]
    fn per_vcpu_census_fields() {
        let log = read_anchor(CARRIER_LOG);
        let done = log
            .lines()
            .filter(|l| l.contains("ext-smp done:"))
            .last()
            .expect("census line lost");
        assert_eq!(census_field_u64(done, "bsp-attempts"), Some(2926));
        assert_eq!(census_field_u64(done, "bsp-exits"), Some(2926));
        assert_eq!(census_field_u64(done, "ap-attempts"), Some(236));
        assert_eq!(census_field_u64(done, "ap-exits"), Some(236));
        assert_eq!(census_field_u64(done, "ap-failures"), Some(0));
        assert_eq!(census_field_u64(done, "rip-changes"), Some(186));
        assert_eq!(census_field_u64(done, "protected"), Some(1));
        assert_eq!(census_field_u64(done, "long"), Some(1));
        assert_eq!(census_field_u64(done, "cpl3"), Some(0));
        assert_eq!(census_field_u64(done, "init"), Some(1));
        assert_eq!(census_field_u64(done, "deassert"), Some(1));
        assert_eq!(census_field_u64(done, "sipi"), Some(2));
        assert_eq!(census_field_u64(done, "drop"), Some(1));
        assert!(done.contains("bound=AP-HLT-frontier"));
        // Distinct counters at source: the BSP count lives on
        // the leg, the AP's on the Ap struct.
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("smp.bsp_entries += 1"));
        let entry = read_anchor(SMP_ENTRY);
        assert!(entry.contains("self.entries += 1"));
        assert!(entry.contains("self.exits += 1"));
        assert!(entry.contains("self.failures += 1"));
        // The AP's exits are real work: printed exits show the
        // real-mode verify_cpu class, and the first AP exits are
        // honest small-count prints.
        assert!(log.contains("cs=0x9800"));
        // The park census prints verbatim.
        assert!(log.contains("[vmm_smoke] w24 done: park_steps=188 park_commits=4 park_refused=24"));
    }

    /// Impl scope: the lane delta (impl base..impl tip) touches
    /// exactly the three vmm_smoke files; zero
    /// kernel/src/shared/init/tools/libveridian bytes. This rev
    /// lane authors zero production bytes (first-parent
    /// non-merge walk from the merge tip).
    #[test]
    fn scope_zero_production_bytes() {
        let prod = diff_names(
            IMPL_BASE,
            IMPL_TIP,
            &["kernel/src", "shared", "init", "libveridian", "tools"],
        );
        assert!(
            prod.is_empty(),
            "impl touched kernel/src/shared/init/libveridian/tools: {prod:?}"
        );
        let smoke = diff_names(IMPL_BASE, IMPL_TIP, &["vmm_smoke/src"]);
        assert_eq!(
            smoke,
            vec![
                "vmm_smoke/src/boot/consumer.rs".to_string(),
                "vmm_smoke/src/linux_leg.rs".to_string(),
                "vmm_smoke/src/linux_leg/smp_entry.rs".to_string()
            ],
            "impl vmm_smoke scope drifted"
        );
        // Merge ancestry: impl tip is the merge's first parent.
        assert!(
            is_ancestor(IMPL_TIP, MERGE_TIP),
            "impl tip not in merge ancestry"
        );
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
    /// the lane doc's three-layers story + bound text + ledger;
    /// the sidecar's BASE/sha records; the impl pin file's 7
    /// tests; the committed gate logs.
    #[test]
    fn docs_sidecar_records_hold() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w24 sync v=1 n=1",
            "w24 sync v=3 n=26",
            "w24 sync v=4 n=27",
            "w24 xipi dm=0 vec=0x0xfb n=174",
            "w24 sync v=5 n=214",
            "w23 inj src=ipi vec=0x0xfb",
            "AP-HLT-frontier",
            "bsp-attempts=2926",
            "ap-attempts=236",
            "rip-changes=186",
            "ap_broadcast_noisy",
            "remote_ipi",
            "local_apic_id",
        ] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            "a9bc28bd607376cf0671a9173a0b9c2bb5711da9fa7887e92a97ec2ccf8a1250",
            "AP-HLT-frontier",
            "bsp-attempts=2926",
            "VERDICT",
        ] {
            assert!(side.contains(needle), "sidecar lost {needle}");
        }
        let pin = read_anchor(IMPL_PIN);
        let n_tests = pin.matches("#[test]").count();
        assert_eq!(n_tests, 7, "impl pin test count drifted");
        for gate in [
            "kernel/logs/w24-cpuhp-online/vmm-check.log",
            "kernel/logs/w24-cpuhp-online/feature-check.log",
            "kernel/logs/w24-cpuhp-online/abi-freeze.log",
            "kernel/logs/w24-cpuhp-online/rustfmt-own.log",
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
            "kernel/logs/rev-w24-cpuhp-online/evidence-slices.log",
            "kernel/logs/rev-w24-cpuhp-online/source-audit.log",
            "kernel/logs/rev-w24-cpuhp-online/suite-failed-diff.txt",
            SIDECAR,
            LANE_DOC,
            LANE_SIDECAR,
            CARRIER_LOG,
            CARRIER_CMD,
            IMPL_PIN,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w24_cpuhp_online\""));
        assert!(lib.contains("| w24-cpuhp-online-rev |"));
        assert!(lib.contains("pub mod r_rev_w24_cpuhp_online;"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w24-cpuhp-online-rev |"));
        assert!(tracker.contains("| w24-cpuhp-online |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w24-cpuhp-online/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w24_cpuhp_online;"));
        assert!(successor_admits("| w24-cpuhp-online-rev |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "rev sidecar US-ASCII");
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces ---

    /// F-W24CH-REV-1 (n): the remote-IPI mailbox is single-slot
    /// end to end with silent overwrite at both ends -- the
    /// sender's `remote_ipi = Some(..)` drops an undrained second
    /// send, and `latch_remote_ipi` writes `self.ipi =
    /// Some(vector)` unconditionally, overwriting a pending
    /// different-vector latch with no drop count and no print.
    /// Unexercised on this run (3/3 delivered, serialized
    /// same-vector). FIXED: the receive latch gates or queues or
    /// coalesce-checks (an `is_none()`/`Vec`/`push`/same-vector
    /// shape inside `latch_remote_ipi`), OR a dropped send is
    /// counted/named in census (`ipi_drop`/`ipi_overwrite`/
    /// `ipi_lost`/`remote_ipi_drop` anywhere in consumer.rs).
    #[test]
    fn defect_n_w24ch_rev1_remote_ipi_single_slot() {
        let con = read_anchor(CONSUMER);
        let at = con
            .find("pub fn latch_remote_ipi")
            .expect("latch_remote_ipi removed, not fixed");
        let body = &con[at..con.len().min(at + 1200)];
        let guarded = body.contains("is_none()")
            || body.contains("Vec<")
            || body.contains("push(")
            || body.contains("== Some(vector)");
        let counted = con.contains("ipi_drop")
            || con.contains("ipi_overwrite")
            || con.contains("ipi_lost")
            || con.contains("remote_ipi_drop");
        assert!(
            guarded || counted,
            "remote-IPI path still single-slot silent-overwrite end to end: \
             latch_remote_ipi writes self.ipi unconditionally and no drop \
             census exists"
        );
    }

    /// F-W24CH-REV-2 (n): the bound's absolute phrasing "the
    /// model has no AP-targeted wake source" omits
    /// `SYS_VCPU_KICK` (syscalls.rs:808) -- a vCPU-scoped poke
    /// exists (and the leg uses it for virtio drains) but
    /// carries no vector, producing only a `VCPU_RUN_EXIT_KICK`
    /// exit treated as a no-op. The conclusion (no AP-targeted
    /// interrupt delivery) stands; the record should name the
    /// kick and why it cannot carry the call-function vector.
    /// FIXED: the lane doc or the sidecar names the kick beside
    /// the bound (any of `vcpu_kick`/`VCPU_KICK`/
    /// `SYS_VCPU_KICK`/`VCPU_RUN_EXIT_KICK`).
    #[test]
    fn defect_n_w24ch_rev2_bound_names_kick() {
        let doc = read_anchor(LANE_DOC);
        let side = read_anchor(LANE_SIDECAR);
        let names = [
            "vcpu_kick",
            "VCPU_KICK",
            "SYS_VCPU_KICK",
            "VCPU_RUN_EXIT_KICK",
        ];
        let named = names.iter().any(|n| doc.contains(n) || side.contains(n));
        assert!(
            named,
            "bound still omits SYS_VCPU_KICK -- the scoped-but-vectorless door"
        );
        // Re-anchor the load-bearing truth while we are here:
        // the kick signature still carries no vector.
        let sys = read_anchor(SYSCALLS);
        assert!(sys.contains("pub fn vcpu_kick(vcpu_cptr: u64)"));
    }
}
