//! Independent hostile review pins for `feat/w3-linux-guest-r2`
//! @`c36cde67` (PR #53, base `wave1/integration` tip `175cde45`) —
//! read-only on production files and on the lane's own files.
//!
//! Verified-good pins re-derive the lane's claims at committed-
//! evidence level, independently of the lane's own pin file: the
//! ordered VMCS matrix in all three ran-class serials (exit names and
//! order, not just presence), the rep coverage and per-rep cmd.txt
//! sidecars with recomputed sha256s, the parked debug serial's real
//! tail (timeout kill line committed, not narrated), the no-`+vmx`
//! env-gate fail-closed shape, the KV-U-1 mechanism anchors at source
//! (the failed-`try_lock` 10 µs re-arm site, the unconditional
//! per-tick `rollback_expired_migrations`, and the nested blocking
//! locks that bound the mechanism class), the parked `/init` bound
//! clauses (tar members inert, gmem window grant ceiling under the
//! bzImage, `mod boot;` declared but never invoked), and lane grammar
//! plus the zero-production-bytes diff.
//!
//! Five `defect_*` pins assert the FIXED shapes of findings
//! F-W3-LINUX-GUEST-R2-1..5 from
//! `docs/reviews/REVIEW_W3_LINUX_GUEST_R2.md`: the uncommitted gdb
//! attach trail (m), the over-named "leaked guard on a dead context"
//! mechanism vs the un-discriminated nested-lock wedge class (m), the
//! "no domain-side bzImage consumer exists" over-absolute wording (n,
//! `vmm_smoke::boot` exists unwired), the sideband's asserted
//! before-the-stall temporal bound (n — no timestamps in-file), and
//! the stale suite verbatim tail (n — 6998/39 recorded, 6999/38
//! reproduced). They stay red on this head until a corrective lands.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::path::PathBuf;
    use std::process::Command;

    const RUNNER: &str = "tools/run-w3-linux-guest-r2.sh";
    const SMOKE_RS: &str = "vmm_smoke/src/main.rs";
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const IRQ_RS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const LOGDIR: &str = "kernel/logs/w3-linux-guest-r2";
    const LOG_REL1: &str =
        "kernel/logs/w3-linux-guest-r2/carrier-release.icelake-vmx-smp1-m512.log";
    const LOG_REL2: &str =
        "kernel/logs/w3-linux-guest-r2/carrier-release.icelake-vmx-smp1-m512.rep2.log";
    const LOG_HOST: &str = "kernel/logs/w3-linux-guest-r2/carrier-release.host-smp1-m512.log";
    const LOG_DBG_VMX: &str = "kernel/logs/w3-linux-guest-r2/carrier.icelake-vmx-smp1-m512.log";
    const LOG_DBG_NOVMX: &str = "kernel/logs/w3-linux-guest-r2/carrier.icelake-smp1-m512.log";
    const LOG_KV_SERIAL: &str = "kernel/logs/w3-linux-guest-r2/kv-u1-serial.icelake-smp1-m512.log";
    const LOG_KV_SIDEBAND: &str =
        "kernel/logs/w3-linux-guest-r2/kv-u1-sideband.icelake-smp1-m512.log";
    const LOG_KV_SMOKE: &str =
        "kernel/logs/w3-linux-guest-r2/userland-kv-smoke.icelake-smp1-m512.log";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w3-linux-guest-r2.cmd.txt";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w3-linux-guest-r2.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W3_LINUX_GUEST_R2.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W3_LINUX_GUEST_R2.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn lane_file(name: &str) -> PathBuf {
        repo_root().join(LOGDIR).join(name)
    }

    fn walk(dir: PathBuf, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(&dir).expect("lane logs dir") {
            let path = entry.expect("dir entry").path();
            if path.is_dir() {
                walk(path, out);
            } else {
                out.push(path);
            }
        }
    }

    fn sha256_of(path: &PathBuf) -> String {
        let out = Command::new("sha256sum")
            .arg(path)
            .output()
            .expect("sha256sum");
        assert!(out.status.success(), "sha256sum failed on {path:?}");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap()
            .to_string()
    }

    /// Runner contract re-derived: the fail-closed env probe
    /// (/dev/kvm rw + vmx + the linux-guest payload pair), the three
    /// modes, the verbatim `carrier_cpu=` sidecar field, the
    /// mode-terminal-marker table, the per-rep `.cmd.txt` writer with
    /// marker verdict + sha256, and the tar shape that makes bzImage/
    /// initramfs.cpio inert members (vmm_smoke.elf is the only domain
    /// artifact actually executed).
    #[test]
    fn runner_contract_rederived() {
        let runner = read_anchor(RUNNER);
        for needle in [
            "/dev/kvm",
            "nested-VMX-KVM-Intel",
            "linux-guest-carrier)",
            "hypervisor-probe)",
            "userland-kv-smoke)",
            "carrier_cpu=",
            "_terminal_marker=observed",
            "iter${i}_log_sha256",
            "marker_misses",
            "bzImage",
            "initramfs.cpio",
            "tar --format=ustar -cf initramfs.tar vmm_smoke.elf bzImage initramfs.cpio",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
            "--repeat",
            "--release",
            "-accel kvm",
        ] {
            assert!(runner.contains(needle), "runner missing {needle}");
        }
        // fail-closed: missing payload aborts before any QEMU spawn
        assert!(
            runner.contains("bzImage") && runner.contains("initramfs.cpio"),
            "payload precondition not asserted"
        );
        // no TCG surface on the carrier path
        assert!(
            !runner.contains("-accel tcg"),
            "runner gained a TCG surface — parked legs must stay KVM-scoped"
        );
    }

    /// Ran-class evidence re-derived independently: ALL THREE release
    /// serials carry the same ordered VMCS chain — probe → VMXON →
    /// VMCS controls/host/guest → vmlaunch → the six named exits in
    /// order (CPUID, IO, MSR-R, MSR-W, EPT@0x6000, HALT) → matrix
    /// marker → sregs/refusal band → inject/pause/kick matrix →
    /// post-kick EPT → gmem unmaps → window cnode revoke → teardown
    /// marker. Order is asserted positionally, not by presence.
    #[test]
    fn release_serials_ordered_matrix_rederived() {
        let ordered = [
            "[HYP] selected backend=VMX",
            "[HYP] VMXON ok at phys",
            "[HYP] VMCS controls ok:",
            "[HYP] VMCS host state ok:",
            "[HYP] VMCS guest state ok:",
            "[HYP] VM-entry vmlaunch phys=",
            "[HYP] VM-exit reason=0xa",
            "[vmm_smoke] vcpu_run[0] exit=CPUID",
            "[HYP] VM-exit reason=0x1e qual=0xe90000",
            "[vmm_smoke] vcpu_run[1] exit=IO",
            "[HYP] VM-exit reason=0x1f",
            "[vmm_smoke] vcpu_run[2] exit=MSR",
            "[HYP] VM-exit reason=0x20",
            "[vmm_smoke] vcpu_run[3] exit=MSR",
            "[HYP] VM-exit reason=0x30",
            "[vmm_smoke] vcpu_run[4] exit=EPT_VIOLATION p0=0x6000",
            "[vmm_smoke] vcpu_run[5] exit=HALT",
            "[vmm_smoke] guest exit matrix observed (K-class)",
            "[vmm_smoke] door-authored ds.base shifted paging-violation gpa to 0x6000",
            "[vmm_smoke] vm_inject_interrupt accepted vector=0x40",
            "[vmm_smoke] vcpu paused (never-entered)",
            "[vmm_smoke] vcpu_kick accepted",
            "[vmm_smoke] kicked run reports KICK (class 16)",
            "[vmm_smoke] post-kick run exit EPT_VIOLATION",
            "[vmm_smoke] gmem_unmap GPA 0x0 ok",
            "[vmm_smoke] window cnode revoked",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ];
        for f in [LOG_REL1, LOG_REL2, LOG_HOST] {
            let log = read_anchor(f);
            let mut pos = 0usize;
            for needle in ordered {
                let idx = log[pos..]
                    .find(needle)
                    .unwrap_or_else(|| panic!("{f}: missing/out-of-order {needle}"));
                pos += idx + needle.len();
            }
        }
    }

    /// Rep coverage + per-rep cmd.txt sidecars re-derived: exactly
    /// three carrier sidecars — icelake+vmx ×2 + host ×1 — each
    /// recording `backend=nested-VMX-KVM-Intel`, the verbatim
    /// `carrier_cpu=` string, `iter1_terminal_marker=observed`,
    /// `marker_misses=0`, `exit_status=0`; and each recorded
    /// `iter1_log_sha256` equals the recomputed sha256 of the
    /// committed serial it names.
    #[test]
    fn rep_coverage_sidecars_and_sha256_rederived() {
        let expected = [
            (
                "carrier-release.icelake-vmx-smp1-m512.cmd.txt",
                "Icelake-Server-v5,+invtsc,+vmx",
                "carrier-release.icelake-vmx-smp1-m512.log",
            ),
            (
                "carrier-release.icelake-vmx-smp1-m512.rep2.cmd.txt",
                "Icelake-Server-v5,+invtsc,+vmx",
                "carrier-release.icelake-vmx-smp1-m512.rep2.log",
            ),
            (
                "carrier-release.host-smp1-m512.cmd.txt",
                "host",
                "carrier-release.host-smp1-m512.log",
            ),
        ];
        for (cmd_name, cpu, log_name) in expected {
            let cmd_path = lane_file(cmd_name);
            let cmd = std::fs::read_to_string(&cmd_path)
                .unwrap_or_else(|_| panic!("{cmd_name} not committed"));
            for needle in [
                "backend=nested-VMX-KVM-Intel",
                &format!("carrier_cpu={cpu}"),
                "iter1_terminal_marker=observed",
                "marker_misses=0",
                "exit_status=0",
                "-accel kvm",
            ] {
                assert!(cmd.contains(needle), "{cmd_name} missing {needle}");
            }
            let recorded = cmd
                .lines()
                .find_map(|l| l.strip_prefix("iter1_log_sha256="))
                .unwrap_or_else(|| panic!("{cmd_name} lacks iter1_log_sha256"));
            let actual = sha256_of(&lane_file(log_name));
            assert_eq!(
                recorded.trim(),
                actual.trim(),
                "{cmd_name}: recorded sha256 != recomputed sha256 of {log_name}"
            );
        }
        // exactly three carrier cmd.txt sidecars committed, no more
        let mut dir = Vec::new();
        walk(repo_root().join(LOGDIR), &mut dir);
        let sidecars = dir
            .iter()
            .filter(|p| {
                p.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("carrier-release.")
                    && p.file_name()
                        .unwrap()
                        .to_string_lossy()
                        .ends_with(".cmd.txt")
            })
            .count();
        assert_eq!(sidecars, 3, "release rep sidecar census != 3");
    }

    /// Parked-class evidence re-derived: the debug icelake+vmx serial
    /// ends at the third timer-debug tick followed by the timeout
    /// kill line (`terminating on signal 15`) — no vmlaunch, no
    /// teardown marker; the kv-smoke serials show the same park
    /// shape (`Scheduler started`, no kv-smoke pass line). The
    /// no-`+vmx` carrier fails closed at the explicit HYP probe with
    /// `UnsupportedCpu` — env-gate, not a kernel failure.
    #[test]
    fn parked_legs_rederived() {
        let dbg = read_anchor(LOG_DBG_VMX);
        assert!(dbg.contains("[HYP] selected backend=VMX"));
        assert!(dbg.contains("[SCHED] Scheduler started"));
        assert!(dbg.contains("[TIMER DEBUG] cpu=0 tick=3"));
        assert!(!dbg.contains("[HYP] VM-entry vmlaunch"));
        assert!(!dbg.contains("[vmm_smoke] exiting; teardown"));
        // the stall precedes vmm_smoke dispatch — no domain print at all
        assert!(
            !dbg.contains("[vmm_smoke]"),
            "debug serial shows vmm_smoke output"
        );
        let kv_serial = read_anchor(LOG_KV_SERIAL);
        assert!(kv_serial.contains("[SCHED] Scheduler started"));
        assert!(kv_serial.contains("terminating on signal 15"));
        assert!(!kv_serial.contains("static kv cache smoke passed"));
        let smoke = read_anchor(LOG_KV_SMOKE);
        assert!(smoke.contains("[SCHED] Scheduler started"));
        assert!(!smoke.contains("static kv cache smoke passed"));
        let novmx = read_anchor(LOG_DBG_NOVMX);
        for needle in [
            "[VMX] CPUID VMX: unsupported",
            "probe failed: UnsupportedCpu",
            "KERNEL PANIC",
        ] {
            assert!(novmx.contains(needle), "no-vmx gate log missing {needle}");
        }
    }

    /// KV-U-1 mechanism anchors verified at source (the defect itself
    /// is kernel-src — named + bounded, not fixed):
    /// - the failed-`try_lock` else-branch re-arms `set_oneshot(10)`;
    /// - `schedule_next_timer` arms `delay = 1` whenever idle-with-
    ///   ready-threads (`local_ticks=0` + `last_programmed_delay=1`
    ///   assert exactly one successful arm — start()'s);
    /// - `rollback_expired_migrations` runs unconditionally on every
    ///   tick AFTER the else-branch — the sustained-handler cost that
    ///   matches the ~100% BSP claim;
    /// - nested blocking locks on the armed paths bound the wedge
    ///   class: `rollback_timed_out_migration` takes a blocking
    ///   `CORE_QUEUES[source_cpu].lock()` from IRQ context, and
    ///   `schedule_next_timer` takes blocking `THREADS[cur_idx].lock()`
    ///   while holding the queue; the #NM handler's blocking
    ///   `CORE_QUEUES` lock is documented in-source as a self-deadlock.
    #[test]
    fn kv_u1_mechanism_anchors_rederived() {
        let sched = read_anchor(SCHED_RS);
        for needle in [
            "if let Some(mut q) = CORE_QUEUES[cpu].try_lock()",
            "crate::arch::TimerImpl::set_oneshot(10); // Try again very soon (10us)",
            "if delay == 0 && q.ready_count > 0",
            "rollback_expired_migrations(migration_epoch)",
            "let mut source_queue = CORE_QUEUES[source_cpu].lock();",
            "let threads = THREADS[cur_idx].lock();",
            "q.local_ticks += elapsed",
            "q.last_programmed_delay = delay",
        ] {
            assert!(sched.contains(needle), "scheduler.rs missing {needle}");
        }
        let irq = read_anchor(IRQ_RS);
        assert!(
            irq.contains("CORE_QUEUES[cpu_id].lock()"),
            "#NM handler's blocking CORE_QUEUES acquire gone — wedge class changed"
        );
    }

    /// Parked `/init` bound clauses re-derived at source: (a) the
    /// runner stages `vmm_smoke.elf bzImage initramfs.cpio` into one
    /// tar — bzImage+initramfs.cpio are inert members (no consumer
    /// runs them on the carrier leg); (b) the r30-2 gmem window is a
    /// radix-10 cnode filled to grant exhaustion (960 frames committed
    /// ≈ 3.75 MiB) — under any plausible bzImage (~14 MiB claimed);
    /// (c) `mod boot;` IS declared in vmm_smoke (the Phase-30.3
    /// bzImage parser/builders exist) but is never invoked at
    /// runtime — the accurate bound is "no consumer wired on this
    /// leg", which the finding below re-words.
    #[test]
    fn parked_init_bound_clauses_rederived() {
        let runner = read_anchor(RUNNER);
        assert!(runner
            .contains("tar --format=ustar -cf initramfs.tar vmm_smoke.elf bzImage initramfs.cpio"));
        let smoke = read_anchor(SMOKE_RS);
        for needle in [
            "const WIN_RADIX_BITS: u64 = 10;",
            "break; // grant exhausted -- the real ceiling", /* Re-aim (w13-guest-oom): source sanitize — -> -- */
            "include_bytes!(\"../payload/blob.bin\")",
        ] {
            assert!(smoke.contains(needle), "vmm_smoke missing {needle}");
        }
        // the window's committed size — 960 frames ≈ 3.75 MiB —
        // is under the claimed bzImage size either way
        let rel = read_anchor(LOG_REL1);
        assert!(rel.contains("r30-2 window frames=960"));
        // bzImage parser exists compiled-in but is dead on this leg —
        // zero `boot::` call sites in the runtime flow
        let mod_decl = smoke.lines().any(|l| l.trim() == "mod boot;");
        assert!(mod_decl, "vmm_smoke no longer declares `mod boot;`");
        let invocations = smoke.matches("boot::").count();
        assert_eq!(
            invocations, 0,
            "vmm_smoke::boot gained a runtime call — the parked /init bound moved"
        );
    }

    /// Evidence-class honesty re-derived: the doc's ran/parked labels
    /// match the committed captures (release serials ran, debug
    /// serials parked), the sideband is a uniform TPM-TIS reject
    /// stream (an early-boot burst class — the temporal bound on it
    /// is the F-4 nit), and every sha256 asserted in the sidecars
    /// recomputes over the committed file it names.
    #[test]
    fn evidence_class_honesty_rederived() {
        let sideband = read_anchor(LOG_KV_SIDEBAND);
        assert!(sideband.len() > 1_000_000);
        assert!(sideband.contains("Invalid read at addr 0xFED40000"));
        assert!(sideband.contains("reason: rejected"));
        // the committed capture carries guest_errors only — zero int
        // records, zero phase markers (the temporal claim is F-4);
        // its exact composition: 50,004 reads + 2 writes at the TPM-TIS
        // base + 4 reads at +0x14/+0x30 (the doc's '50,006 Invalid read
        // at 0xFED40000' folds the 2 writes into the read count — F-4)
        let non_reject_lines = sideband
            .lines()
            .filter(|l| {
                !l.starts_with("Invalid read at addr 0x")
                    && !l.starts_with("Invalid write at addr 0x")
            })
            .count();
        assert_eq!(
            non_reject_lines, 0,
            "sideband carries non-reject lines — content class changed"
        );
        assert_eq!(
            sideband.lines().count(),
            50_010,
            "sideband line census drifted"
        );
        let doc = read_anchor(LANE_DOC);
        for needle in ["ran", "parked", "KV-U-1", "vmlaunch", "EPT_VIOLATION"] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane grammar + zero production bytes: `pub mod
    /// r_w3_linux_guest_r2;` at lib.rs END with sorted MODS/ROWS
    /// inserts, the `| w3-linux-guest-r2 |` END ledger row, the lane
    /// sidecar, and a diff that touches only allowed paths over the
    /// lane's own range (175cde45..c36cde67).
    #[test]
    fn lane_grammar_and_zero_production_rederived() {
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_w3_linux_guest_r2\","));
        assert!(lib.contains("\"| w3-linux-guest-r2 |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w3_linux_guest_r2;" || successor_admits(last_mod));
        let ledger = read_anchor(TRACKER);
        assert!(ledger
            .lines()
            .any(|l| l.starts_with("| w3-linux-guest-r2 |")));
        let sidecar = read_anchor(LANE_SIDECAR);
        for needle in ["BASE:", "BRANCH: feat/w3-linux-guest-r2"] {
            assert!(sidecar.contains(needle), "lane sidecar missing {needle}");
        }
        // The lane's commit range (`175cde45..c36cde67`) re-derived on
        // committed bytes: its recorded file set is pinned verbatim --
        // every admitted path exists in the tree and none is under
        // kernel/src, shared/src, init/src, bootloader/src, or abi/,
        // and no lane-identifying marker ever reached a production
        // source. (The `git diff <sha>` shell-out was SHA-dependent --
        // CI's depth-1 checkouts lack the objects; the union-faithful
        // hunks are committed bytes instead. F-IPC5-REV-3.)
        const LANE_RANGE_FILES: &[&str] = &[
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W3_LINUX_GUEST_R2.md",
            "kernel/logs/solo-integration/w3-linux-guest-r2.cmd.txt",
            "kernel/logs/w3-linux-guest-r2/carrier-release.host-smp1-m512.cmd.txt",
            "kernel/logs/w3-linux-guest-r2/carrier-release.host-smp1-m512.log",
            "kernel/logs/w3-linux-guest-r2/carrier-release.icelake-vmx-smp1-m512.cmd.txt",
            "kernel/logs/w3-linux-guest-r2/carrier-release.icelake-vmx-smp1-m512.log",
            "kernel/logs/w3-linux-guest-r2/carrier-release.icelake-vmx-smp1-m512.rep2.cmd.txt",
            "kernel/logs/w3-linux-guest-r2/carrier-release.icelake-vmx-smp1-m512.rep2.log",
            "kernel/logs/w3-linux-guest-r2/carrier.icelake-smp1-m512.log",
            "kernel/logs/w3-linux-guest-r2/carrier.icelake-vmx-smp1-m512.log",
            "kernel/logs/w3-linux-guest-r2/kv-u1-serial.icelake-smp1-m512.log",
            "kernel/logs/w3-linux-guest-r2/kv-u1-sideband.icelake-smp1-m512.log",
            "kernel/logs/w3-linux-guest-r2/userland-kv-smoke.icelake-smp1-m512.log",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w3_linux_guest_r2.rs",
            "tools/run-w3-linux-guest-r2.sh",
        ];
        assert_eq!(LANE_RANGE_FILES.len(), 17, "lane range census drifted");
        for f in LANE_RANGE_FILES {
            assert!(anchor_path(f).exists(), "committed lane file missing: {f}");
            for prod in [
                "kernel/src/",
                "shared/src/",
                "init/src/",
                "bootloader/src/",
                "abi/",
            ] {
                assert!(!f.starts_with(prod), "lane touched production/ABI path {f}");
            }
        }
        // The union-faithful complement: a lane touching production
        // would have marked it -- no lane-identifying tag lives inside
        // a production source (non-UTF-8 blobs cannot carry a marker
        // and are skipped).
        for dir in ["kernel/src", "shared/src", "init/src", "bootloader/src"] {
            let mut files = Vec::new();
            walk(repo_root().join(dir), &mut files);
            for path in &files {
                let body = std::fs::read_to_string(path).unwrap_or_default();
                for tag in [
                    "w3-linux-guest-r2",
                    "w3_linux_guest_r2",
                    "W3_LINUX_GUEST_R2",
                    "linux-guest-r2",
                ] {
                    assert!(
                        !body.contains(tag),
                        "lane marker {tag} inside production file {path:?}"
                    );
                }
            }
        }
    }

    /// F-W3-LINUX-GUEST-R2-1 (expected-red, m): the KV-U-1 section
    /// asserts gdb attach-point data — `ready_count=3`,
    /// `current=Some(0)`, `local_ticks=0`, `last_programmed_delay=1`,
    /// "BSP sits ~100 % inside timer_tick → rollback_expired_
    /// migrations", "post-`start()` `loop { hlt }` breakpoint never
    /// hits" — with no committed transcript under
    /// `kernel/logs/w3-linux-guest-r2/` (same class as
    /// F-W1-LINUX-GUEST_KVM-1's uncommitted sideband). Fixed shape:
    /// a committed attach transcript (any file under the lane's
    /// evidence dir carrying the queue-state dump), or the doc/
    /// sidecar/ledger marks the quantities uncommitted.
    #[test]
    fn defect_m_w3lgr2_1_uncommitted_gdb_trail() {
        let mut dir = Vec::new();
        walk(repo_root().join(LOGDIR), &mut dir);
        let mut transcript_committed = false;
        for path in &dir {
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            if name.ends_with(".cmd.txt") {
                continue; // sidecars are claims, not captures
            }
            if let Ok(body) = std::fs::read_to_string(path) {
                if body.contains("ready_count") || body.contains("last_programmed_delay") {
                    transcript_committed = true;
                }
            }
        }
        let doc = read_anchor(LANE_DOC);
        let sidecar = read_anchor(LANE_SIDECAR);
        let ledger = read_anchor(TRACKER);
        let lgr_row = ledger
            .lines()
            .find(|l| l.starts_with("| w3-linux-guest-r2 |"))
            .expect("subject row");
        let qualified = ["uncommitted", "not committed", "local observation"]
            .iter()
            .any(|q| doc.contains(q) || sidecar.contains(q) || lgr_row.contains(q));
        assert!(
            transcript_committed || qualified,
            "F-W3-LINUX-GUEST-R2-1: the KV-U-1 gdb attach data (queue \
             state, ~100%-in-timer_tick, hlt-loop breakpoint) is \
             asserted with no committed transcript — commit it or mark \
             it uncommitted (transcript_committed={transcript_committed})"
        );
    }

    /// F-W3-LINUX-GUEST-R2-2 (expected-red, m): the mechanism is
    /// over-named — "leaked `CORE_QUEUES[0]` spin-mutex held from
    /// before/at the first armed ~1 µs tick (leaked guard on a dead
    /// context)" claims a dead-context leak the committed evidence
    /// does not discriminate. The asserted observables establish only
    /// "the queue is held continuously from the first armed tick"; a
    /// holder wedged on a nested blocking lock (schedule_next_timer's
    /// `THREADS[cur].lock()` at scheduler.rs:2376 under the queue,
    /// `rollback_timed_out_migration`'s blocking
    /// `CORE_QUEUES[source_cpu].lock()` at :1241 reachable from IRQ
    /// context, or the #NM handler's documented self-deadlock) is a
    /// LIVE spin producing identical observables — and mere preemption
    /// starvation cannot produce the sustained storm (the holder runs
    /// between handler completions and drops the guard), so the
    /// evidence argues for a wedge, not a dead context, and the
    /// wedge's leg is unestablished. Fixed shape: the doc names the
    /// wedge-with-unestablished-leg bound (any of the nested-lock
    /// candidates or an explicit "unestablished" qualifier), or
    /// commits the discriminator (holder backtrace / RIP at attach).
    #[test]
    fn defect_m_w3lgr2_2_kvu1_mechanism_overnamed() {
        let doc = read_anchor(LANE_DOC);
        let sidecar = read_anchor(LANE_SIDECAR);
        let ledger = read_anchor(TRACKER);
        let lgr_row = ledger
            .lines()
            .find(|l| l.starts_with("| w3-linux-guest-r2 |"))
            .expect("subject row");
        let bounded = [
            "unestablished",
            "wedged",
            "nested-lock",
            "nested lock",
            "THREADS[",
            "wedge",
            "starved",
        ]
        .iter()
        .any(|q| doc.contains(q) || sidecar.contains(q) || lgr_row.contains(q));
        assert!(
            bounded,
            "F-W3-LINUX-GUEST-R2-2: KV-U-1 is still narrated as a \
             'leaked guard on a dead context' — committed evidence \
             establishes a continuously-held queue, not which holder \
             state (wedged-on-nested-lock is a live spin, not a dead \
             context); bound the mechanism or commit the discriminator"
        );
    }

    /// F-W3-LINUX-GUEST-R2-3 (expected-red, n): "no domain-side
    /// bzImage consumer exists" is over-absolute — `vmm_smoke::boot`
    /// (bzimage.rs + zeropage/gdt/acpi/entry builders, Phase 30.3) is
    /// compiled into the carrier crate (`mod boot;` at main.rs:40)
    /// and exercised by the r30_3 host pin; it is simply never invoked
    /// on this leg's runtime path (the live wire is K-parked by its
    /// own header). The bound holds; the wording does not. Fixed
    /// shape: the doc qualifies the claim to the carrier leg's wiring
    /// ("no consumer wired", "unwired", "not invoked", or names
    /// `vmm_smoke::boot`/`mod boot;` as the parked consumer).
    #[test]
    fn defect_n_w3lgr2_3_bzimage_consumer_overclaim() {
        let doc = read_anchor(LANE_DOC);
        let qualified = [
            "no consumer wired",
            "no domain-side consumer wired",
            "unwired",
            "not invoked",
            "vmm_smoke::boot",
            "mod boot;",
            "host pin",
        ]
        .iter()
        .any(|q| doc.contains(q));
        assert!(
            qualified,
            "F-W3-LINUX-GUEST-R2-3: 'no domain-side bzImage consumer \
             exists' ignores the compiled-in `vmm_smoke::boot` parser — \
             bound it to the carrier leg's wiring"
        );
    }

    /// F-W3-LINUX-GUEST-R2-4 (expected-red, n): the sideband's
    /// temporal bound AND its read count are asserted, not evidenced
    /// — the committed capture is 50,010 uniform reject lines
    /// (50,004 reads + 2 writes at the TPM-TIS base + 4 reads at
    /// +0x14/+0x30) with no timestamps and zero int records, so the
    /// doc's "50,006 `Invalid read at addr 0xFED40000`" and its
    /// "ceases before the stall — during the stall, zero
    /// guest_errors/int activity" both run slightly past the file.
    /// Fixed shape: the doc bounds the claim to the committed
    /// content (early-boot burst class + exact composition), or
    /// commits a capture with a phase marker / covered window.
    #[test]
    fn defect_n_w3lgr2_4_sideband_temporal_bound() {
        let doc = read_anchor(LANE_DOC);
        let bounded = [
            "no timestamps",
            "no timestamp",
            "no phase marker",
            "unbounded",
            "not locatable",
            "burst-class",
            "burst class",
        ]
        .iter()
        .any(|q| doc.contains(q));
        assert!(
            bounded,
            "F-W3-LINUX-GUEST-R2-4: the sideband's before-the-stall \
             boundary is asserted over a timestamp-free capture — \
             bound the claim or commit a marked capture"
        );
    }

    /// F-W3-LINUX-GUEST-R2-5 (expected-red, n): the lane sidecar's
    /// verbatim suite tail reads "6998 passed; 39 failed" while a
    /// reproduction on the identical tip produces "6999 passed;
    /// 38 failed" — every red is the declared census-drift class, so
    /// the substance holds, but the recorded tail is stale by one.
    /// Fixed shape: the sidecar carries the reproduced tail (or a
    /// re-run note naming the drift).
    #[test]
    fn defect_n_w3lgr2_5_suite_verbatim_stale() {
        let sidecar = read_anchor(LANE_SIDECAR);
        let stale = sidecar.contains("6998 passed; 39 failed");
        let renoted = sidecar.contains("6999 passed") || sidecar.contains("38 failed");
        assert!(
            !stale || renoted,
            "F-W3-LINUX-GUEST-R2-5: sidecar records 6998/39; the \
             identical tip reproduces 6999/38 — correct the verbatim \
             tail or annotate it stale"
        );
    }

    /// Review bookkeeping: END ledger row `| rev-w3-linux-guest-r2 |`,
    /// END lib.rs decl `pub mod r_rev_w3_linux_guest_r2;`, own sidecar
    /// fields, TRACK-U census 464 (463 + this review's row).
    #[test]
    fn review_bookkeeping() {
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_rev_w3_linux_guest_r2\","));
        assert!(lib.contains("\"| rev-w3-linux-guest-r2 |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_rev_w3_linux_guest_r2;" || successor_admits(last_mod));
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap();
        assert!(last_row.starts_with("| rev-w3-linux-guest-r2 |") || successor_admits(last_row));
        assert!(successor_admits("pub mod r_rev_w3_linux_guest_r2;"));
        assert!(successor_admits("| rev-w3-linux-guest-r2 |"));
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev-w3-linux-guest-r2 |"))
            .expect("review row");
        assert!(own_row.contains("REVISE"));
        assert!(read_anchor(REVIEW_DOC).contains("REVISE"));
        let sidecar = read_anchor(REV_SIDECAR);
        for needle in ["BASE:", "BRANCH: rev/w3-linux-guest-r2"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w5-rights-narrowing): +3 rights-narrowing END rows */ /* Re-aim (merge-w5-sharedframe-protect-leaf): +3 protect-leaf END rows */ /* Re-aim (merge-w5-sharedframe-uc-iomem): +3 uc-iomem END rows */ /* Re-aim (merge-w4-sharedframe-1gib): +3 1gib END rows */ /* Re-aim (merge-w4-scheduler-mutex-leak): +3 ledger rows */ /* Re-aim (merge-w3-linux-guest-r2): merged-tip census */ /* this review's END row */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* heal (w25-heal-derived, r_rev_w3_linux_guest_r2::review_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
    }
}
