//! Independent review pins for the claimed-COM1 echo readback gate.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use std::process::Command;

    const VERIFY: &str = "tools/verify-echo-readback.py";
    const SERIAL: &str = "kernel/logs/solo-integration/tcg-echo-readback.serial.log";
    const REPORT: &str = "docs/reviews/REVIEW-TCG-ECHO-READBACK-1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-tcg-echo-readback-1.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SESSION: &str = concat!(
        "[uart] claimed by 17\r\n",
        "veridian> export ECHO_V=lit\r\n",
        "veridian> run echo a b\r\n",
        "spawned echo pid=8 state=live\r\n",
        "wait pid=8 exited code=3\r\n",
        "veridian> run echo\r\n",
        "spawned echo pid=9 state=live\r\n",
        "wait pid=9 exited code=1\r\n",
    );

    fn rejected(wire: &str, stage: &str) -> bool {
        let path = crate::source_pins::repo_root().join(VERIFY);
        let _generator_turn = crate::source_pins::generator_turn();
        let output = Command::new("python3")
            .arg("-c")
            .arg("import runpy,sys; verify=runpy.run_path(sys.argv[1])['verify']; ok,reason=verify(sys.argv[2].encode(),sys.argv[3],int(sys.argv[4])); print(reason); sys.exit(1 if ok else 0)")
            .arg(path)
            .arg(wire)
            .arg(stage)
            .arg("0") // Re-aim (corr-echo-gate-defaults): offset mandatory positionally
            .output()
            .expect("python3 verifier fixture");
        assert!(
            output.stderr.is_empty(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        output.status.success()
    }

    #[test]
    fn defect_echo_export_refusal_must_not_pass_envp_readback() {
        let wire = SESSION.replace(
            "veridian> run echo a b",
            "export: variable table full (16 vars)\r\nveridian> run echo a b",
        );
        assert!(
            rejected(&wire, "bare"),
            "exit(argc) cannot attest a refused export or envp"
        );
    }

    #[test]
    fn defect_echo_old_session_cannot_answer_new_injection() {
        let wire = format!("{SESSION}veridian> export ECHO_V=lit\r\n");
        assert!(
            rejected(&wire, "bare"),
            "old ACKs cannot answer an unanswered new export"
        );
    }

    #[test]
    fn evidence_and_bookkeeping() {
        let serial = read_anchor(SERIAL).replace("\r\n", "\n");
        assert!(serial.contains("[uart] claimed by 17"));
        assert!(serial.contains("spawned echo pid=9 state=live\nwait pid=9 exited code=3"));
        assert!(serial.contains("spawned echo pid=10 state=live\nwait pid=10 exited code=1"));
        assert!(!serial.contains("[ECHO] argv"));
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_rev_tcg_echo_readback_1\","));
        assert!(lib.contains("\"| rev-tcg-echo-readback-1 |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_rev_tcg_echo_readback_1;" || successor_admits(last_mod));
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap();
        assert!(last_row.starts_with("| rev-tcg-echo-readback-1 |") || successor_admits(last_row));
        assert!(successor_admits("pub mod r_rev_tcg_echo_readback_1;"));
        assert!(successor_admits("| rev-tcg-echo-readback-1 |"));
        assert!(read_anchor(REPORT).contains("REVISE"));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: rev/tcg-echo-readback-1", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* heal (w25-heal-derived, r_rev_tcg_echo_readback_1::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
    }
}
