//! r_e2e_vfs_storage -- the e2e-vfs-storage lane pin: sustained
//! VFS + tmpfs + virtio-blk + program-execution exercise over the
//! TCG userland suite, and the four healed defects it surfaced
//! (corr-e2e-vfs).
//!
//!   * Harness: `tools/run-userland-tcg.sh --e2e-vfs` stages three
//!     corrupt `user-*.elf` DATA members (bad-magic, short-header,
//!     phdr-past-EOF), appends `,uart-claim-mirror` to the kernel
//!     features, and injects the W1-W10 sustained-use block after
//!     the stock chain: write/cat/overwrite/append cycles, 64 small
//!     writes, an 8192B-cap file (file-too-large bound), populated
//!     `ls`, tmpfs source/exec + the ATTR_EXEC gate, `run` off
//!     tmpfs and blk, parked-session admission + leak probes
//!     (bulkread/fsbind/fsprobe), the 8-file pool bound + free-slot
//!     re-admit, EOF edges, interleaved blk reads under write load,
//!     missing/corrupt ELF refusals, spawn-pool exhaustion +
//!     recovery, and `ps`/`df`/`mounts` census tails. CHAIN_E2E +
//!     ORDER_PAIRS_E2E gate the evidence; the census cells are
//!     `[E2E] legs=...` rows.
//!   * F-E2E-VFS-1 (console rx starvation): CONSOLE_OP_READ drained
//!     only the IRQ-fed ring -- an injected byte whose UART IRQ was
//!     masked/retired sat in the hardware FIFO forever, so the
//!     in-domain evidence client's poll held the console epoch for
//!     its full 2^22 bound while the shell's HELLO spun `busy` --
//!     a boot wedge. READ now drains the hardware FIFO on an empty
//!     ring.
//!   * F-E2E-VFS-2 (evidence blindness): n-U-2's claimed-UART
//!     diversion stranded every SYS_PRINT marker once the console
//!     domain took its permanent COM1 ioport grant -- scripted
//!     marker-gated legs went blind for the rest of the boot.
//!     `uart-claim-mirror` keeps the `[uart] claimed|released`
//!     markers but mirrors prints through the claim; the stock
//!     build is byte-for-byte unchanged, and the runner opts in
//!     only under `--e2e-vfs`.
//!   * F-E2E-VFS-3 (born-expired pull deadlines): ipc-fase5's
//!     absolute-R15 redefinition turned `ipc_deadline_after(0)`
//!     from "unbounded" into "deadline = now" -- every D3 NEXT pull
//!     armed a born-expired deadline, lapsed on entry, and no
//!     stream word ever landed: VFS mount could never complete
//!     (FAIL reason=mount) and each lapsed call left a stale `-1`
//!     send delivered to the provider door. `0` maps back to the
//!     R15=0 (unarmed) operand; positive budgets are unchanged.
//!   * F-E2E-VFS-4 (demo-exit wedge): every user/fetch FAIL arm
//!     parked the domain -- `wait pid=` never returned and the
//!     whole COM1 injection chain died behind a failed demo.
//!     FAIL arms now print `[FETCH] exit` and `process_exit()`.
//!
//! Records: `docs/tracku/E2E_VFS_STORAGE.md`, TRACK-U `|
//! e2e-vfs-storage |` END row, `.gitignore` negations, evidence
//! under `kernel/logs/e2e-vfs-storage/`, sidecar
//! `kernel/logs/solo-integration/e2e-vfs-storage.cmd.txt`,
//! AUDIT_FINDINGS `| F-E2E-VFS-N |` ledger rows.
//!
//! Equal-or-greater: every prior pin stands; this pin binds only
//! committed bytes -- runner needles, healed-code literals,
//! ledger/doc rows, and committed evidence receipts.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const RUNNER: &str = "tools/run-userland-tcg.sh";
    const SERIAL: &str = "kernel/src/serial.rs";
    const KCARGO: &str = "kernel/Cargo.toml";
    const CONSOLE: &str = "console/src/main.rs";
    const SYSCALLS: &str = "libveridian/src/syscalls.rs";
    const FETCH: &str = "user/fetch/src/main.rs";
    const ASK: &str = "user/ask/src/main.rs";
    const BENCH: &str = "user/bench/src/main.rs";
    const BYE: &str = "user/bye/src/main.rs";
    const SHELL: &str = "shell/src/main.rs";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const DOC: &str = "docs/tracku/E2E_VFS_STORAGE.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/e2e-vfs-storage.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/e2e-vfs-storage/track-u7-userland-tcg.log";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// Whitespace-stripped needle match.
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// (i) Harness needles -- the `--e2e-vfs` flag, the staged
    /// corrupt members, the mirror-feature opt-in, the inject
    /// block, and the chain/pair/census cells.
    #[test]
    fn e2e_vfs_runner_machinery() {
        let f = flat(&read_anchor(RUNNER));
        for needle in [
            "--e2e-vfs)e2e_vfs=1;shift;;",
            "uart-claim-mirror",
            "CHAIN_E2E=(",
            "ORDER_PAIRS_E2E=(",
            "e2e_send()",
            "[inject]e2e-vfs-storageblockdone",
            "scan_chain\"E2E\"",
            "echo-nE2E",
            "user-corrupt",
            "user-tiny",
            "user-phdr",
        ] {
            assert!(f.contains(needle), "runner machinery missing `{needle}`");
        }
        // the W-block's sustained legs (send lines, flattened)
        for needle in [
            "writetmp:w1AAAABBBB",
            "appendtmp:w1YYYY",
            "writetmp:big00",
            "echoechoe2e-tmpfs-exec-ok>tmp:prog",
            "chmod+xtmp:prog",
            "sourcetmp:prog",
            "runbulkread",
            "runfsbind",
            "runfsprobe",
            "writetmp:p4P",
            "rmtmp:p3",
            "writetmp:p9P9",
            "touchtmp:p3",
            "cathello.txt",
            "catmultisector.bin",
            "catabout.txt",
            "runcorrupt",
            "runtiny",
            "runphdr",
            "runmissing",
            "runechoarg1arg2",
            "runpmprobe",
        ] {
            assert!(f.contains(needle), "W-block leg missing `{needle}`");
        }
    }

    /// (ii) The four heals carry their corr literals.
    #[test]
    fn e2e_vfs_heals() {
        // F-E2E-VFS-1: console READ drains the UART FIFO on an
        // empty ring -- the opportunistic drain arm exists.
        let c = flat(&read_anchor(CONSOLE));
        for needle in ["corr-e2e-vfs(F-E2E-VFS-1)", "None=>matchuart_drain_rx(){"] {
            assert!(c.contains(needle), "F-E2E-VFS-1 heal missing `{needle}`");
        }
        // F-E2E-VFS-2: the mirror feature + the gated diversion.
        let s = flat(&read_anchor(SERIAL));
        for needle in ["corr-e2e-vfs(F-E2E-VFS-2)", "uart-claim-mirror"] {
            assert!(s.contains(needle), "F-E2E-VFS-2 heal missing `{needle}`");
        }
        let kc = flat(&read_anchor(KCARGO));
        assert!(
            kc.contains("uart-claim-mirror=[]"),
            "kernel feature `uart-claim-mirror` not declared"
        );
        // F-E2E-VFS-3: zero-budget maps to the unarmed operand.
        let sy = flat(&read_anchor(SYSCALLS));
        for needle in ["corr-e2e-vfs(F-E2E-VFS-3)", "ifbudget_us==0{0}else{"] {
            assert!(sy.contains(needle), "F-E2E-VFS-3 heal missing `{needle}`");
        }
        // F-E2E-VFS-4: fetch FAIL arms exit, never park -- and the
        // same class closed in ask/bench/bye (hello + filereader
        // park BY DESIGN: the live-band / epochs-held demos).
        let fe = flat(&read_anchor(FETCH));
        for needle in [
            "corr-e2e-vfs(F-E2E-VFS-4)",
            "[FETCH]exit\\n\");",
            "process_exit();",
        ] {
            assert!(fe.contains(needle), "F-E2E-VFS-4 heal missing `{needle}`");
        }
        assert!(
            !fe.contains("park()"),
            "F-E2E-VFS-4 regression: a park() FAIL wedge survives"
        );
        let ak = flat(&read_anchor(ASK));
        for needle in ["corr-e2e-vfs(F-E2E-VFS-4)", "[ASK]exit\\n\");"] {
            assert!(
                ak.contains(needle),
                "F-E2E-VFS-4 ask heal missing `{needle}`"
            );
        }
        assert!(
            !ak.contains("park()"),
            "F-E2E-VFS-4 regression: a park() FAIL wedge survives in ask"
        );
        for (path, tag) in [(BENCH, "BENCH"), (BYE, "BYE")] {
            let f = flat(&read_anchor(path));
            assert!(
                !f.contains("park()"),
                "F-E2E-VFS-4 regression: a park() wedge survives in {tag}"
            );
        }
    }

    /// (iii) Records -- the ledger rows, the doc, the TRACK-U END
    /// row, the lib admits, the .gitignore negations, the sidecar.
    #[test]
    fn e2e_vfs_records() {
        let led = read_anchor(LEDGER);
        for needle in [
            "| F-E2E-VFS-1 |",
            "| F-E2E-VFS-2 |",
            "| F-E2E-VFS-3 |",
            "| F-E2E-VFS-4 |",
            "| F-E2E-VFS-5 |",
            "e2e-vfs-storage | corr-e2e-vfs | MERGED |",
        ] {
            assert!(led.contains(needle), "ledger row missing `{needle}`");
        }
        let doc = read_anchor(DOC);
        for needle in [
            "F-E2E-VFS-1",
            "F-E2E-VFS-2",
            "F-E2E-VFS-3",
            "F-E2E-VFS-4",
            "--e2e-vfs",
        ] {
            assert!(doc.contains(needle), "doc missing `{needle}`");
        }
        let tr = read_anchor(TRACKER);
        assert!(
            tr.contains("| e2e-vfs-storage |"),
            "TRACK-U `| e2e-vfs-storage |` END row missing"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_e2e_vfs_storage\""),
            "MODS seat for r_e2e_vfs_storage missing"
        );
        assert!(
            lib.contains("pub mod r_e2e_vfs_storage;"),
            "pub mod r_e2e_vfs_storage END decl missing"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/e2e-vfs-storage/**/*.log",
            "!kernel/logs/e2e-vfs-storage/**/*.txt",
            "!kernel/logs/solo-integration/e2e-vfs-storage.cmd.txt",
        ] {
            assert!(
                gi.contains(needle),
                ".gitignore negation missing `{needle}`"
            );
        }
        let sc = read_anchor(SIDECAR);
        assert!(!sc.trim().is_empty(), "e2e-vfs-storage sidecar is empty");
    }

    /// (iv) Evidence receipts -- the committed run log carries the
    /// mount + blk read, the sustained legs, and the heal
    /// corroborations LIVE.
    #[test]
    fn e2e_vfs_evidence_receipts() {
        let ev = read_anchor(EVIDENCE);
        for needle in [
            "[D1] VFS mount ok",
            "[D1] VFS read \"hello.txt\" = VERIDIAN-D1-FILE-CONTENT-0",
            "[SHELL] console hello ack",
            "veridian shell (u4)",
            "[SHELL] write name=tmp:w1",
            "append name=tmp:w1",
            "wc name=big",
            "cat bulk_reads=",
            "source_lines=",
            "[SPAWN] run bulkread",
            "[BR] parked",
            "[FSBIND] exiting epochs-held",
            "[FSPROBE] done",
            "[SHELL] leg run-malformed: PASS",
            "[SHELL] leg run-no-such-program: PASS",
            "[SHELL] leg run-unknown-op: PASS",
            "[BR] parked",
            "[FETCH] exit",
        ] {
            assert!(ev.contains(needle), "evidence receipt missing `{needle}`");
        }
    }
}
