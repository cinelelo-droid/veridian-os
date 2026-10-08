//! Lane `rev-w25-vcpu-inject`: the hostile independent review of
//! `w25-vcpu-inject` (impl merged into `wave1/integration` at
//! `79976ee71`; merge parents `ddb7d96d3`/`9f074b5d5`, impl
//! merge-base `848337d65`, lane tip `9f074b5d5`). Verdict:
//! **REVISE** -- 0 critical / 0 major / 1 minor / 1 note.
//! Review doc `docs/reviews/REVIEW-W25-VCPU-INJECT.md`; evidence
//! `kernel/logs/rev-w25-vcpu-inject/`.
//!
//! Green re-derivation pins cover the claims that held up
//! byte-exact on the committed carrier: the probe send rode the
//! real ICR decode (xAPIC, `icrh=0x1000000`, dest = the AP's
//! APIC id 1 -> Remote), the staged entry exists verbatim
//! (`w25inj xipi-to-ap dm=0 vec=0x0x42`, `to_ap=1` proves it is
//! the only entry the AP's `ipi` set ever received, so `pend=1`
//! can only mean the 0x42 front), non-delivery is proven by
//! absence (the model carries no consume call for the AP's
//! pending set at all), `reflection_targeted` is the only
//! scoped carve-out on the commit-door surface (enumerated:
//! rows 52/53/71/72/76 are the full vCPU-cptr door set, only
//! row 56 stages a vector, `inject_interrupt_vcpu` has exactly
//! one caller inside the broadcast loop), and no silent BSP
//! landing exists (the probe resolved Remote onto the outbound
//! mailbox; the BSP's only `ipi` latches are the guest's own
//! w24 AP->BSP sends).
//!
//! Two `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_m_w25vi_rev1_never_calls_row56_false` -- the
//!   counters' "BY CONSTRUCTION" justification is false: the
//!   leg DID call `SYS_VM_INJECT_INTERRUPT`, 21 times on this
//!   very carrier (`w23 done: ... ipi=1 due=11 wake=4 refl=5`
//!   at :29772, one `w23 inj src=` line per commit), and every
//!   >=32 commit broadcast-staged on every populated non-dying
//!   vCPU including the AP (`src=ipi vec=0x0xfb` re-staged the
//!   AP's own call-function vector onto it). The bound holds;
//!   the stated reason does not. FIXED: the doc/sidecar/row/
//!   prologue sentences name the real reason (no scoped commit
//!   was ever attempted; the counters never observe row 56).
//! - `defect_n_w25vi_rev2_kick_only_door_overbroad` -- "the
//!   only vCPU-addressed door" misenumerates the surface the
//!   doc asks the reader to enumerate: rows 52/53/71/72 also
//!   take `vcpu_cptr`. KICK is the only vCPU-addressed *event*
//!   door and it is vectorless, so the conclusion stands; the
//!   enumeration is wrong. FIXED: the sentence scopes the
//!   claim or lists the full door set.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_vcpu_inject.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const SMP_RS: &str = "vmm_smoke/src/linux_leg/smp_entry.rs";
    const CON_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const ABI_RS: &str = "shared/src/syscall_abi.rs";
    const SYSCALLS_RS: &str = "libveridian/src/syscalls.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_VCPU_INJECT.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-vcpu-inject.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_vcpu_inject.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-VCPU-INJECT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-vcpu-inject.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-vcpu-inject/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-vcpu-inject/carrier-release.host-smp1-m768.cmd.txt";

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

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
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

    /// Whitespace-flat form of a doc (claims wrap lines).
    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// The final `w25inj done:` census line.
    fn w25inj_census(log: &str) -> &str {
        log.lines()
            .filter(|l| l.contains("w25inj done:"))
            .last()
            .expect("w25inj census line")
    }

    /// The final `w23 done:` commit census line.
    fn w23_census(log: &str) -> &str {
        log.lines()
            .filter(|l| l.contains("w23 done:") && l.contains("refl="))
            .last()
            .expect("w23 census line")
    }

    // --- A. green re-derivation pins -----------------------

    /// Carrier identity: line count + sha256 (via its committed
    /// `.cmd.txt` record) + clean teardown + the AP bound name.
    #[test]
    fn carrier_identity_and_censuses() {
        let log = read_anchor(LOG);
        assert_eq!(
            log.lines().count(),
            29_790,
            "canonical carrier line count drifted"
        );
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_log_sha256=de69b4bc97549784399b355bbbbd28ea4f9d1e26b746c35d74e282fad10df641",
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
            "smp=1",
        ] {
            assert!(cmd.contains(needle), "cmd.txt missing {needle}");
        }
        assert!(
            log.contains("exiting; teardown via SYS_PROCESS_EXIT"),
            "canonical teardown marker drifted"
        );
        assert!(
            log.contains("Linux version 7.1.13"),
            "canonical kernel banner drifted"
        );
        // The AP's bound is the designed AP-HLT frontier.
        assert!(
            log.contains("ext-smp AP bound: AP-HLT-frontier"),
            "AP bound marker drifted"
        );
    }

    /// THE BOUND LEDGER, byte-exact: probe -> drain -> censuses,
    /// in committed order, each field re-parsed.
    #[test]
    fn bound_ledger_wire_order() {
        let log = read_anchor(LOG);
        let order = [
            "ext-smp AP bound: AP-HLT-frontier",
            "w25inj probe vec=0x0x42 icrh=0x0x1000000 xapic",
            "w25inj xipi-to-ap dm=0 vec=0x0x42 n=236",
            "ext-smp done: icr=4 init=1 deassert=1 sipi=2",
            "w25inj done: probe=1",
            "w23 done: vec30=0",
        ];
        let mut prev = 0usize;
        for (i, needle) in order.iter().enumerate() {
            let pos = line_idx(&log, needle);
            if i > 0 {
                assert!(pos > prev, "out of order: {needle}");
            }
            prev = pos;
        }
        let c = w25inj_census(&log);
        for (name, want) in [
            ("probe=", 1),
            ("to_ap=", 1),
            ("pend=", 1),
            ("nmi=", 0),
            ("ap_ipi_drop=", 0),
            ("delivered=", 0),
            ("bsp_staged=", 0),
        ] {
            assert_eq!(field(c, name), want, "w25inj census {name} drifted");
        }
        assert!(c.contains("door=row56"), "census door field drifted");
        // ext-smp census fields the probe must not disturb.
        let ext = log
            .lines()
            .filter(|l| l.contains("ext-smp done: icr="))
            .last()
            .expect("ext-smp census");
        for (name, want) in [
            ("icr=", 4),
            ("init=", 1),
            ("deassert=", 1),
            ("sipi=", 2),
            ("ap-attempts=", 236),
            ("bsp-attempts=", 2933),
            ("kicks=", 0),
            ("xipi_drop=", 0),
            ("ipi_drop=", 0),
        ] {
            assert_eq!(field(ext, name), want, "ext-smp {name} drifted");
        }
        assert!(ext.contains("bound=AP-HLT-frontier"));
    }

    /// The staged entry exists verbatim: `to_ap=1` means exactly
    /// one mailbox drain ever ran in this carrier, and that one
    /// drain printed `dm=0 vec=0x0x42` -- so the `ipi` front the
    /// `pend=1` census reads can only be the probe's vector.
    /// The pending set's only producer is the drain itself.
    #[test]
    fn staged_entry_verbatim_single_producer() {
        let log = read_anchor(LOG);
        let drains: Vec<&str> = log
            .lines()
            .filter(|l| l.contains("w25inj xipi-to-ap"))
            .collect();
        assert_eq!(drains.len(), 1, "xipi-to-ap drain count drifted");
        assert!(
            drains[0].contains("dm=0 vec=0x0x42"),
            "staged entry is not the probe's 0x42"
        );
        let c = w25inj_census(&log);
        assert_eq!(field(c, "to_ap="), 1, "to_ap drifted");
        assert_eq!(field(c, "pend="), 1, "pend drifted");
        // The only producer of AP `ipi` entries is the drain's
        // `latch_remote_ipi`; nothing else touches the AP unit's
        // pending set.
        let smp = read_anchor(SMP_RS);
        assert_eq!(
            smp.matches("self.lapic.latch_remote_ipi(").count(),
            1,
            "AP latch producer count drifted"
        );
        assert!(
            !smp.contains("self.lapic.latch_ipi_vec("),
            "second AP pending producer exists"
        );
    }

    /// Non-delivery is proven by absence, not assertion: no
    /// consume path for the AP's `ipi` set exists anywhere --
    /// `take_ipi`/`take_ipi_kind`/`pending_ipi`/`pending_nmi`
    /// are never called on the AP unit; the only reads are the
    /// raw census peeks. The AP also parked at
    /// `VCPU_RUN_EXIT_HALT` -> `stop("AP-HLT-frontier")` before
    /// the probe ran.
    #[test]
    fn non_delivery_by_absence() {
        let smp = read_anchor(SMP_RS);
        for consume in [
            "self.lapic.take_ipi(",
            "self.lapic.take_ipi_kind(",
            "self.lapic.pending_ipi(",
            "self.lapic.pending_nmi(",
        ] {
            assert!(!smp.contains(consume), "AP consume path exists: {consume}");
        }
        // The peeks that do exist are the raw-latch reads.
        assert!(smp.contains("self.lapic.ipi_latched()"));
        assert!(smp.contains("self.lapic.nmi_latched()"));
        // The leg's BSP-side consume path lives on a different
        // unit (`lapic`/`park.lapic` in linux_leg.rs), which is
        // why the BSP never sees the probe's vector either.
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("lapic.take_ipi_kind()"));
        // The AP parked at the HALT frontier before the probe:
        // `ap-attempts=236` then `stop` names the bound.
        let log = read_anchor(LOG);
        assert!(log.contains("ap-attempts=236 ap-exits=236"));
        let bound_at = line_idx(&log, "ext-smp AP bound: AP-HLT-frontier");
        let probe_at = line_idx(&log, "w25inj probe vec=0x0x42");
        assert!(bound_at < probe_at, "probe ran before AP parked?");
    }

    /// The commit-door surface, enumerated: only row 56 stages
    /// a guest vector; `inject_interrupt_vcpu` has exactly one
    /// caller (the broadcast loop); the full vCPU-cptr door set
    /// is rows 52/53/71/72/76 and none of the non-56 doors
    /// carries a vector; `SYS_VCPU_INJECT*` does not exist
    /// among the 130 ABI rows.
    #[test]
    fn commit_door_surface_enumerated() {
        let space = read_anchor(SPACE_RS);
        assert_eq!(
            space.matches("inject_interrupt_vcpu(").count(),
            1,
            "inject_interrupt_vcpu gained a caller outside the broadcast loop"
        );
        let vm = read_anchor("kernel/src/vm.rs");
        assert!(
            vm.contains("pub fn inject_interrupt_vcpu(vcpu: &mut VcpuObject"),
            "per-vCPU inject def drifted"
        );
        assert!(space.contains("fn vm_inject_interrupt"));
        assert!(space.contains("reflection_targeted"));
        let abi = read_anchor(ABI_RS);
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
        assert!(!abi.contains("SYS_VCPU_INJECT"), "scoped inject row exists");
        // The wire carries vm+vector only: libveridian's door
        // passes RDX/R10/R8 literal-0; KICK takes vcpu_cptr alone.
        let sc = read_anchor(SYSCALLS_RS);
        assert!(
            sc.contains("syscall(SYS_VM_INJECT_INTERRUPT, vm_cptr, vector as u64, 0, 0, 0)"),
            "inject wire shape drifted"
        );
        assert!(
            sc.contains("syscall(SYS_VCPU_KICK, vcpu_cptr, 0, 0, 0, 0)"),
            "kick wire shape drifted"
        );
    }

    /// `reflection_targeted` is the only scoped carve-out on
    /// the door -- and it is not a selectable target: it fires
    /// only when the committing vector is <32 and equals a
    /// vCPU's own `reported_exception`. The carrier exercised
    /// it: 5 `src=refl` commits at vec=0x0e, all the BSP's own
    /// exceptions reflecting back to the BSP.
    #[test]
    fn reflection_carveout_scoped_and_exercised() {
        let space = read_anchor(SPACE_RS);
        let f = flat(&space);
        for needle in ["reflection_targeted", "reported_exception"] {
            assert!(f.contains(needle), "space.rs missing {needle}");
        }
        let log = read_anchor(LOG);
        let refl = log
            .lines()
            .filter(|l| l.contains("w23 inj src=refl"))
            .count();
        assert_eq!(refl, 5, "refl commit count drifted");
        assert!(
            log.contains("w23 inj src=refl vec=0x0xe"),
            "refl vector drifted"
        );
        // Every refl commit carried vector <32 by definition.
        assert_eq!(field(w23_census(&log), "refl="), 5);
    }

    /// No silent BSP landing: the probe's send resolved Remote
    /// (dest=1, the AP's APIC id -- never the BSP's 0), rode the
    /// outbound mailbox `remote_ipi`, and the drain emptied the
    /// mailbox onto the AP. The BSP's only `ipi` latches in the
    /// whole run are the three pre-existing w24 AP->BSP guest
    /// sends (0xfb, all BEFORE the probe ever ran).
    #[test]
    fn no_silent_bsp_landing() {
        let log = read_anchor(LOG);
        let probe_at = line_idx(&log, "w25inj probe vec=0x0x42");
        let bsps: Vec<usize> = log
            .lines()
            .enumerate()
            .filter(|(_, l)| l.contains("w24 xipi dm=0 vec=0x0xfb"))
            .map(|(i, _)| i)
            .collect();
        assert_eq!(bsps.len(), 3, "BSP-side xipi latch count drifted");
        assert!(
            bsps.iter().all(|&i| i < probe_at),
            "a BSP-side latch postdates the probe"
        );
        // The AP-side drain fired exactly once -- the mailbox
        // was empty before the probe and is empty after it.
        let c = w25inj_census(&log);
        assert_eq!(field(c, "to_ap="), 1);
        // `bsp_staged=0` means: no AP-bound vector ever landed
        // on the BSP's consume side (pending/staged_inject/tail)
        // -- the mailbox is the outbound side by construction.
        assert_eq!(field(c, "bsp_staged="), 0);
        // Source: Remote-resolved sends stage on remote_ipi,
        // and the BSP's `ipi` set is fed only by targeted sends.
        let con = read_anchor(CON_RS);
        assert!(con.contains("fn latch_remote_ipi"));
        assert!(con.contains("remote_ipi"));
    }

    /// The commit census is internally consistent: exactly 21
    /// `w23 inj src=` trace lines, and the census's per-src
    /// fields sum to 21. `src=ipi vec=0x0xfb` is the broadcast
    /// spill the bound names: the AP's own call-function
    /// vector, committed by the leg as a broadcast, staged on
    /// EVERY populated non-dying vCPU -- AP included.
    #[test]
    fn w23_commit_census_consistent() {
        let log = read_anchor(LOG);
        let trace = log.lines().filter(|l| l.contains("w23 inj src=")).count();
        assert_eq!(trace, 21, "w23 inj trace count drifted");
        let c = w23_census(&log);
        let total = field(c, "ipi=") + field(c, "due=") + field(c, "wake=") + field(c, "refl=");
        assert_eq!(total, 21, "census src fields != trace count");
        assert_eq!(field(c, "ipi="), 1);
        assert_eq!(field(c, "due="), 11);
        assert_eq!(field(c, "wake="), 4);
        // The AP-originated 0xfb was committed as a broadcast.
        assert!(log.contains("w23 inj src=ipi vec=0x0xfb"));
    }

    /// Route half machinery is real code: the w24 FIFO mailbox
    /// (`remote_ipi` front + `remote_ipi_q`, `remote_ipi_drop`
    /// overflow), the IRR-style pending set (`ipi` front +
    /// `ipi_q`, coalesce on repeat, `ipi_drop` overflow), the
    /// `icr_enabled` gate on `pending_*`/`take_*` (the delivery
    /// question) vs the raw `*_latched` peeks (the latch
    /// question), and the drain/probe/census wiring.
    #[test]
    fn route_half_mechanism() {
        let con = read_anchor(CON_RS);
        for needle in [
            "remote_ipi",
            "remote_ipi_q",
            "fn latch_remote_ipi",
            "fn take_remote_ipi",
            "fn ipi_latched",
            "fn nmi_latched",
            "fn latch_ipi_vec",
            "ipi_drop",
            "fn pending_ipi",
            "icr_enabled",
        ] {
            assert!(con.contains(needle), "consumer.rs missing {needle}");
        }
        let smp = read_anchor(SMP_RS);
        for needle in [
            "fn xipi_to_ap",
            "bsp_lapic.take_remote_ipi()",
            "self.lapic.latch_remote_ipi(dm, vec)",
            "fn w25inj_probe",
            "bsp_lapic.write(con::LAPIC_ICR",
            "w25inj done:",
        ] {
            assert!(smp.contains(needle), "smp_entry.rs missing {needle}");
        }
        // The probe drains immediately after the ICR write.
        let at = smp.find("bsp_lapic.write(con::LAPIC_ICR").unwrap();
        assert!(
            smp[at..at + 800].contains("self.xipi_to_ap(bsp_lapic)"),
            "probe does not drain after the send"
        );
        // And the leg calls it once, inside the feature gate,
        // before the census print.
        let leg = read_anchor(LEG_RS);
        let cfg_at =
            leg.find("#[cfg(feature = \"ext-smp-ipi\")]\n    {\n        // w25-vcpu-inject");
        assert!(cfg_at.is_some(), "probe callsite gate drifted");
        let at = cfg_at.unwrap();
        let probe_at = leg[at..].find("smp.w25inj_probe(&mut lapic)").unwrap();
        let finish_at = leg[at..].find("smp.finish(exits, &lapic)").unwrap();
        assert!(probe_at < finish_at, "probe must precede finish");
    }

    /// Impl scope: the merge's first-parent production delta is
    /// exactly the declared set (three vmm_smoke files); zero
    /// kernel/src/shared/libveridian/init bytes; the impl
    /// deliverables all exist; this rev lane authored zero
    /// production bytes.
    #[test]
    fn impl_scope_and_merge_topology() {
        let prod = diff_names(
            "ddb7d96d36d539dfcd1b8c079e41dcc2de9a8005",
            "79976ee71905658a3f961ecaadc60da4a77ec34b",
            &[
                "kernel/src",
                "shared",
                "init",
                "vmm_smoke",
                "tools",
                "libveridian",
            ],
        );
        assert_eq!(
            prod,
            vec![
                "vmm_smoke/src/boot/consumer.rs".to_string(),
                "vmm_smoke/src/linux_leg.rs".to_string(),
                "vmm_smoke/src/linux_leg/smp_entry.rs".to_string(),
            ],
            "impl merge touched undeclared production: {prod:?}"
        );
        for path in [LANE_DOC, LANE_SIDECAR, IMPL_PIN, LOG, LOG_CMD] {
            assert!(
                repo_root().join(path).exists(),
                "missing impl deliverable {path}"
            );
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-vcpu-inject |"));
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_w25_vcpu_inject\""));
        assert!(lib.contains("| w25-vcpu-inject |"));
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/w25-vcpu-inject/"));
        // This rev lane authored zero production bytes.
        // Re-aim (integrator, union): the rev-scope window
        // pins the review lane's own commit range (rev merge's
        // first-parent base -> the rev merge) so later union
        // grafts never count as this lane's bytes -- same class
        // as the cfg8/corr-mempolicy LANE_HEAD heal.
        let rev = diff_names(
            "6124b32965896d40fb16ef69b0b7d991c2f0e254",
            "4743cfa20564382e84d18890abf45ebede62a222",
            &[
                "kernel/src",
                "shared",
                "init",
                "vmm_smoke",
                "tools",
                "libveridian",
            ],
        );
        assert!(
            rev.is_empty(),
            "rev lane authored production bytes: {rev:?}"
        );
    }

    /// Rev-lane bookkeeping: review doc, evidence slices,
    /// source audit, suite-diff, sidecar, TRACK-U END row,
    /// lib.rs x3 admits, .gitignore negation, US-ASCII.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w25-vcpu-inject/evidence-slices.log",
            "kernel/logs/rev-w25-vcpu-inject/source-audit.log",
            "kernel/logs/rev-w25-vcpu-inject/suite-failed-diff.txt",
            SIDECAR,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w25_vcpu_inject\""));
        assert!(lib.contains("| w25-vcpu-inject-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-vcpu-inject-rev |"));
        assert!(tracker.contains("| w25-vcpu-inject |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-vcpu-inject/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w25_vcpu_inject;"));
        assert!(successor_admits("| w25-vcpu-inject-rev |"));
        let sidecar = read_anchor(SIDECAR);
        assert!(
            sidecar.contains("test result:"),
            "rev sidecar missing the committed suite result"
        );
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "rev sidecar US-ASCII");
        let _ = anchor_path(SELF_RS);
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces ---

    /// F-W25VI-REV-1 (m): the bound counters' "BY CONSTRUCTION"
    /// justification is false. The doc says "the leg never
    /// calls `SYS_VM_INJECT_INTERRUPT`, so no broadcast was
    /// committed" -- but the carrier's own `w23` census records
    /// 21 commits through that exact door (refl=5 due=11
    /// wake=4 ipi=1, one `w23 inj src=` trace line each), and
    /// every >=32 one broadcast-staged the vector on every
    /// populated non-dying vCPU, AP included (`src=ipi
    /// vec=0x0xfb` staged the AP's own call-function vector
    /// back onto it -- the broadcast spill the bound names).
    /// The bound survives: no SCOPED commit was ever
    /// attempted, and `ap_delivered`/`bsp_staged` are
    /// declared-0 fields no code path can move. The stated
    /// reason is contradicted by the lane's own evidence on
    /// four surfaces (doc, impl sidecar, impl pin prologue,
    /// TRACK-U row) plus two source comments. FIXED: the
    /// sentences name the real reason -- no scoped commit was
    /// attempted and the counters never observe the door --
    /// or drop the never-called/no-broadcast claim.
    #[test]
    fn defect_m_w25vi_rev1_never_calls_row56_false() {
        // Re-anchors (stay green): the commits the claim denies
        // are verbatim in the lane's own carrier, and the door
        // they ride really is the broadcast path.
        let log = read_anchor(LOG);
        let trace = log.lines().filter(|l| l.contains("w23 inj src=")).count();
        assert_eq!(trace, 21, "the 21 commits exist on the wire");
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.matches("vm_inject_interrupt(vm_cptr").count() >= 3,
            "the leg's row-56 call sites exist"
        );
        // FIXED surfaces: the false literals are gone. A correct
        // fix re-scopes the subject (the w25inj machinery, or
        // scoped commits) or names the counters' real
        // semantics -- it cannot keep claiming the door was
        // never called / no broadcast ever committed.
        let doc = flat(&read_anchor(LANE_DOC));
        assert!(
            !doc.contains("the leg never calls `SYS_VM_INJECT_INTERRUPT`"),
            "lane doc still claims the leg never calls row 56 -- the \
             carrier's own w23 census records 21 commits through it"
        );
        let sc = flat(&read_anchor(LANE_SIDECAR));
        assert!(
            !sc.contains("no broadcast path was exercised"),
            "impl sidecar still claims no broadcast path was exercised \
             -- 21 commits ran it on this carrier"
        );
        let tracker = flat(&read_anchor(TRACKER));
        assert!(
            !tracker.contains("no broadcast ever committed"),
            "impl TRACK-U row still claims no broadcast ever committed"
        );
        let pin = flat(&read_anchor(IMPL_PIN));
        assert!(
            !pin.contains("no broadcast was ever committed"),
            "impl pin prologue still claims no broadcast was ever committed"
        );
    }

    /// F-W25VI-REV-2 (n): "the only vCPU-addressed door on the
    /// surface" misenumerates the commit-door surface the doc
    /// itself asks to enumerate: `SYS_VCPU_RUN` (52),
    /// `SYS_VCPU_PAUSE` (53), `SYS_VCPU_REGS` (71) and
    /// `SYS_VCPU_SREGS` (72) all take `vcpu_cptr`. KICK is the
    /// only vCPU-addressed *event* door, and it is vectorless
    /// -- the conclusion (no vector-bearing scoped door exists)
    /// stands; the enumeration is wrong on three surfaces (doc,
    /// impl pin prologue + test comment, TRACK-U row). FIXED:
    /// the sentence scopes the claim to event doors (or lists
    /// the full five-door set).
    #[test]
    fn defect_n_w25vi_rev2_kick_only_door_overbroad() {
        // Re-anchors (stay green): the full vCPU-cptr door set
        // really exists in the ABI, and KICK really is the only
        // vectorless event door among them.
        let abi = read_anchor(ABI_RS);
        for row in [
            "SYS_VCPU_RUN: u64 = 52",
            "SYS_VCPU_PAUSE: u64 = 53",
            "SYS_VCPU_REGS: u64 = 71",
            "SYS_VCPU_SREGS: u64 = 72",
            "SYS_VCPU_KICK: u64 = 76",
        ] {
            assert!(abi.contains(row), "ABI missing {row}");
        }
        let sc = read_anchor(SYSCALLS_RS);
        for door in ["vcpu_cptr: u64", "SYS_VCPU_KICK"] {
            assert!(sc.contains(door), "syscalls.rs missing {door}");
        }
        // FIXED surfaces: the overbroad enumeration is gone.
        let doc = flat(&read_anchor(LANE_DOC));
        assert!(
            !doc.contains("only vCPU-addressed door"),
            "lane doc still calls KICK the only vCPU-addressed door \
             -- RUN/PAUSE/REGS/SREGS take vcpu_cptr too"
        );
        let tracker = flat(&read_anchor(TRACKER));
        assert!(
            !tracker.contains("only vCPU-addressed door"),
            "impl TRACK-U row still calls KICK the only vCPU-addressed \
             door"
        );
        let pin = flat(&read_anchor(IMPL_PIN));
        assert!(
            !pin.contains("only vCPU-addressed door"),
            "impl pin still calls KICK the only vCPU-addressed door"
        );
    }
}
