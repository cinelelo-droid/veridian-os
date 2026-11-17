//! r_e2e_userland_services — the e2e-userland-services lane's record
//! pin (functional-development lane; heals shipped with markers).
//!
//! The lane ran the init/spawned service domains, the IPC surface and
//! the assist pipeline under sustained real use on the claimed-COM1
//! runner and found the wave1-integration tip wedged before the shell
//! prompt. Two usability defects healed here, one left OPEN with its
//! evidence trail recorded:
//!
//!   * F-E2E-SVC-1 (healed): `ipc_deadline_after(0)` stamped an
//!     already-lapsed absolute instant (`sched_now_us() + 0`) instead
//!     of the ABI's unarmed sentinel r15=0. Every zero-budget call/recv
//!     — vfs NEXT pulls (`PULL_TIMEOUT_US`), assistant pulls, every
//!     door's `recv_out(_, 0)` poll — was born dead: the request
//!     delivered but the reply was discarded on a target that had
//!     already timed out. vfs's mount retried its bounded pulls, never
//!     consumed a reply, exhausted `mount_and_serve`'s retries and
//!     parked — `vfs` never registered and the whole userland wedged.
//!     Heal: `budget_us == 0` returns `0` verbatim.
//!   * F-E2E-SVC-2 (healed): every `reap_dead_bound_interrupts` caller
//!     masked the dead line unconditionally, but `BOUND_INTERRUPTS` is
//!     per-binding, not per-line — masking a shared line under a
//!     surviving binding leaves it armed-but-never-firing. All four
//!     IOAPIC-mask legs now consult `irq_line_still_bound` first.
//!   * F-E2E-SVC-3 (OPEN — evidence recorded): post-claim at tip,
//!     IRQ4 never delivers (`irq4 fired`/`rx drained`/`read byte`
//!     absent across runs despite `irq4 bound`+`armed` and injected
//!     bytes); the console evidence client holds the epoch inside its
//!     READ poll forever, every later `CONSOLE_OP_HELLO` answers
//!     `reason=busy`, and `veridian> ` never reaches the wire. A
//!     `SYS_CNODE_REVOKE` sweep reaps a dead IRQ4 binding at ~2k lines
//!     post-claim (`still_bound=false` observed — the console's own
//!     binding is dead/invisible by then); IRQ1 follows at ~28k lines.
//!     `SYS_CNODE_COPY: invalid source capability pointer` storms in
//!     the same window suggest a delegation-time cap-tree death
//!     upstream; suspects include the F-CL cap-lifecycle heals and the
//!     INTx latemask authored-shape path. `check-boot-smoke.sh` wedges
//!     identically at tip — platform-level regression, not harness.
//!
//! Runner re-key (this lane authored): `run-userland-tcg.sh` now
//! drives the claimed-COM1 reality — post-claim `serial_println!`
//! output is ring-held, so the wire evidence is the door-receipt
//! family (`veridian> ` prompts, `spawned <name> pid=N`,
//! `wait pid=N exited|running`, `killed pid=`, refusal tags,
//! `bands used=L/4`), prompts counted via `veridian> ` occurrence
//! minus the unsolicited first, and QEMU runs backgrounded under a
//! watchdog (status 143 accepted, 124 the designed timeout). The
//! sustained legs are scripted: every roster member ≥2×, storm until
//! `pool-exhausted` at bands used=4/4, kill/reap/status refusals,
//! not-spawned/no-such-pid/already-exited legs.
//!
//! Pinned here: the two healed literals, the runner's receipt
//! surface, and the lane's records files — the doc, the TRACK-U row,
//! the sidecar and the evidence logs directory.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const LIBVERIDIAN_SYSCALLS: &str = "libveridian/src/syscalls.rs";
    const SYSCALL_ABI: &str = "kernel/src/syscall/abi.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const RUNNER: &str = "tools/run-userland-tcg.sh";
    const DOC: &str = "docs/tracku/E2E_USERLAND_SERVICES.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/e2e-userland-services.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/e2e-userland-services";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";

    /// F-E2E-SVC-1 healed literal: a zero budget must pass the ABI's
    /// unarmed sentinel through — never stamp an already-lapsed now.
    #[test]
    fn ipc_deadline_after_zero_is_unarmed() {
        let src = read_anchor(LIBVERIDIAN_SYSCALLS);
        assert!(
            src.contains("pub fn ipc_deadline_after(budget_us: u64) -> u64"),
            "ipc_deadline_after must exist in libveridian"
        );
        assert!(
            src.contains("if budget_us == 0"),
            "F-E2E-SVC-1: the zero-budget early-return must exist"
        );
        assert!(
            src.contains("return 0;") || src.contains("== 0 {\n        0"),
            "F-E2E-SVC-1: zero budget must yield the unarmed sentinel"
        );
        // The e2e-vfs-storage lane independently closed the same defect
        // as F-E2E-VFS-3; this lane's marker documents the independent
        // discovery on the claimed-COM1 evidence path.
        assert!(
            src.contains("F-E2E-SVC-1"),
            "the heal carries its finding marker"
        );
    }

    /// F-E2E-SVC-2 healed literal: every IOAPIC mask leg in the reap
    /// callers consults the live-binding consult first.
    #[test]
    fn dead_irq_mask_is_binding_gated() {
        let abi = read_anchor(SYSCALL_ABI);
        assert!(
            abi.contains("pub fn irq_line_still_bound(irq: u16) -> bool"),
            "irq_line_still_bound must exist in abi.rs"
        );
        assert!(
            abi.contains("F-E2E-SVC-2"),
            "the helper carries its finding marker"
        );
        let m = read_anchor(SYSCALL_MOD);
        let guards = m.matches("mask_unbound_irq_line(dead_irq)").count();
        assert!(
            guards >= 4,
            "all IOAPIC mask legs delegate the atomic live-binding commit (found {guards})"
        );
    }

    /// The runner's claimed-mode receipt surface — the door-visible
    /// evidence family the whole sustained suite consumes.
    #[test]
    fn runner_receipt_surface() {
        let src = read_anchor(RUNNER);
        for needle in [
            "cmd_count() {",
            "veridian> ",
            "run_pid() {",
            "CHAIN_WIRE",
            "spawned fetch pid=",
            "wait pid=",
            "killed pid=",
            "pool-exhausted",
            "bands used=4/4",
            "E2E_STORM_BEGIN",
            "not-spawned",
            "no-such-pid",
            "already-exited",
            "U3WIRE",
            "qemu_pid",
        ] {
            assert!(
                src.contains(needle),
                "runner must carry the claimed-mode receipt `{needle}`"
            );
        }
    }

    /// The lane's records surface — doc, TRACK-U row, ledger rows,
    /// sidecar and evidence directory all exist and are non-empty.
    #[test]
    fn records_surface() {
        let root = repo_root();
        let doc = read_anchor(DOC);
        assert!(doc.contains("F-E2E-SVC-1"), "doc records the heal");
        assert!(doc.contains("F-E2E-SVC-3"), "doc records the open wedge");
        let tu = read_anchor(TRACK_U);
        assert!(
            tu.contains("| e2e-userland-services |"),
            "TRACK-U carries the END row"
        );
        let ledger = read_anchor(LEDGER);
        assert!(
            ledger.contains("F-E2E-SVC-1") && ledger.contains("e2e-userland-services"),
            "ledger carries the lane rows"
        );
        let sidecar = root.join(SIDECAR);
        assert!(
            sidecar.is_file()
                && std::fs::metadata(&sidecar)
                    .map(|m| m.len() > 0)
                    .unwrap_or(false),
            "sidecar exists and is non-empty"
        );
        let dir = root.join(EVID_DIR);
        assert!(
            dir.is_dir() && std::fs::read_dir(&dir).unwrap().next().is_some(),
            "evidence directory exists and is non-empty"
        );
        // The debug tee must never be committed — the ring-held gate
        // is the claimed-mode contract.
        let serial = read_anchor("kernel/src/serial.rs");
        assert!(
            !serial.contains("E2E-DEBUG"),
            "the held-ring debug tee must not be committed"
        );
    }
}
