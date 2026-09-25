//! Phase 40 wfix-1 — the amendment-or-fix lane pins: the 40.3 audit's
//! F-40-3-1 and F-40-3-3 dispositions, resolved.
//!
//! * **F-40-3-1 → direction (a), wrapper-only.** Freeze row 17's
//!   Args(in) already names `R9=initial_rdi(0=none)` and the dispatch
//!   arm reads `frame.r9` (r24_8c pins the read) — the wire carried
//!   the arg; the wrapper dropped it. libveridian is contract-internal
//!   (outside the freeze boundary), so no §13 amendment and no
//!   manifest regen: the fix is the `vspace_map_frame_into`-precedent
//!   sibling `tcb_configure_rdi` (rides `syscall7`, arg6 → R9), and
//!   init's private `syscall7(SYS_TCB_CONFIGURE,…)` arm dies — the
//!   `pub(crate) fn tcb_configure_rdi` name survives as a delegation
//!   shim so the r24_8c loader pin and its single call site stand.
//!   The other `syscall7` helpers in init (SYS_SEND multi-word sends,
//!   TCB_FAULT_REPLY, SYS_CALL) are unrelated arg6/arg7 users the lib
//!   cannot express — not the F-40-3-1 bypass.
//! * **F-40-3-3 → `ipc_send` returns `u64`.** Row 1's out surface
//!   (0 delivered / `MAX` wake-refusal / `MAX-1`/`MAX-10` wake errors /
//!   `MAX-2` post-commit copyout) rides RAX, and the IPC-class
//!   convention returns the raw code (`ipc_receive`,
//!   `ipc_reply_recv`, `ipc_receive_zero_copy` all return `u64`
//!   verbatim). F-40-3-4 folds in per the audit's disposition:
//!   `print` returns the row-4 code the same way.
//! * **Caller sweep — nothing was invisible.** `ipc_send` had zero
//!   in-repo call sites; every SYS_SEND consumer hand-rolls its asm
//!   and already consumes RAX — init's `send_words` /
//!   `send_words_with_caps` return the code, virtio-blk's
//!   `send_words`/`send_one`/`hello_deposit` retry on nonzero,
//!   `ipc_copyout` reads `rc`, and init's r01b3 arm sites test
//!   `!= u64::MAX` / `!= 0` directly. The one `let _ =` discard
//!   (echo_srv's registration send) lives inside the self-contained
//!   `.echo_srv.text` payload section that physically cannot call
//!   libveridian — recorded as a note, not a fix.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const SYSCALLS_RS: &str = "libveridian/src/syscalls.rs";
    const INIT_RUNTIME: &str = "init/src/runtime.rs";
    const INIT_LOADER: &str = "init/src/loader.rs";
    const INIT_MAIN: &str = "init/src/main.rs";
    const VBLK_RS: &str = "crates/virtio-blk-driver/src/main.rs";
    const PLAN: &str = "PLAN-PHASE40.md";
    const FREEZE: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/r40-wfix-1.cmd.txt";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice `src[start_marker..end_marker)` — panics when absent.
    fn between(src: &str, start_marker: &str, end_marker: &str) -> String {
        let start = src
            .find(start_marker)
            .unwrap_or_else(|| panic!("{start_marker} not found"));
        let rest = &src[start..];
        let end = rest
            .find(end_marker)
            .unwrap_or_else(|| panic!("{end_marker} not found after {start_marker}"));
        rest[..end].to_string()
    }

    /// F-40-3-1(a): the sibling emits the frozen row-17 register map —
    /// RDI=tcb, RSI=entry, RDX=stack_top, R10=vspace_root,
    /// R8=cspace_cptr, **R9=initial_rdi** — via `syscall7`'s arg6 slot.
    #[test]
    fn wfix1_tcb_configure_rdi_carries_initial_rdi_on_r9() {
        let src = read_anchor(SYSCALLS_RS);
        let body = flat(&between(&src, "pub fn tcb_configure_rdi(", "\n}\n"));
        assert!(
            body.contains("syscall7(SYS_TCB_CONFIGURE,"),
            "the sibling must emit SYS_TCB_CONFIGURE via syscall7 (arg6->R9)"
        );
        let emit = body.find("SYS_TCB_CONFIGURE,").expect("opcode emitted");
        let tail = &body[emit + "SYS_TCB_CONFIGURE,".len()..];
        let order = [
            "tcb_cptr",
            "entry",
            "user_stack_top",
            "vspace_root",
            "cspace_root_cptr",
            "initial_rdi",
        ]
        .map(|arg| {
            tail.find(arg)
                .unwrap_or_else(|| panic!("{arg} missing from the syscall7 arg list"))
        });
        let mut sorted = order;
        sorted.sort_unstable();
        assert_eq!(
            order, sorted,
            "row-17 args must emit in RDI/RSI/RDX/R10/R8/R9 order"
        );
        // The wire's "none" encoding for arg7 is 0 — R12 stays reserved-zero.
        assert!(
            body.contains("initial_rdi,0,)"),
            "arg7 must stay 0 — R12 is reserved-zero on the frozen wire"
        );
    }

    /// F-40-3-1(a): the 5-arg convenience stays on `syscall()` — R9 = 0
    /// = the frozen "none" — so every non-driver spawn is untouched.
    #[test]
    fn wfix1_tcb_configure_keeps_the_zero_rdi_convenience() {
        let src = read_anchor(SYSCALLS_RS);
        let body = flat(&between(&src, "pub fn tcb_configure(", "\n}\n"));
        assert!(
            body.contains("syscall(SYS_TCB_CONFIGURE,"),
            "plain tcb_configure must stay on the 5-arg syscall"
        );
        assert!(
            !body.contains("syscall7(") && !body.contains("initial_rdi"),
            "plain tcb_configure must not carry an initial_rdi channel"
        );
    }

    /// F-40-3-1(a): init's private arm dies — runtime keeps the
    /// `tcb_configure_rdi` name only as a delegation to the libveridian
    /// sibling, and `spawn_driver_domain` remains the sole call site.
    #[test]
    fn wfix1_init_private_tcb_configure_syscall7_is_gone() {
        for file in [INIT_RUNTIME, INIT_LOADER, INIT_MAIN] {
            let src = read_anchor(file);
            assert!(
                !flat(&src).contains("syscall7(SYS_TCB_CONFIGURE"),
                "{file} must not hand-roll TCB_CONFIGURE — the lib carries R9"
            );
        }
        let rt = read_anchor(INIT_RUNTIME);
        let shim = flat(&between(&rt, "pub(crate) fn tcb_configure_rdi(", "\n}\n"));
        assert!(
            shim.contains("libveridian::syscalls::tcb_configure_rdi("),
            "the init name must delegate to the libveridian sibling"
        );
        assert!(
            !shim.contains("unsafe") && !shim.contains("asm!"),
            "no private syscall arm may remain inside the shim"
        );
        let loader = read_anchor(INIT_LOADER);
        assert_eq!(
            loader.matches("tcb_configure_rdi(").count(),
            1,
            "spawn_driver_domain stays the single call site"
        );
    }

    /// F-40-3-3: `ipc_send` returns the frozen row-1 code — RAX is
    /// captured (`=> ret`) and handed back verbatim, matching the
    /// IPC-class convention (`ipc_receive`/`ipc_reply_recv` → u64).
    #[test]
    fn wfix1_ipc_send_returns_the_wire_code() {
        let src = read_anchor(SYSCALLS_RS);
        assert!(
            src.contains("pub fn ipc_send(endpoint: u64, msg: &MessageRegisters) -> u64 {"),
            "ipc_send must return the row-1 code"
        );
        let body = flat(&between(&src, "pub fn ipc_send(", "\n}\n"));
        assert!(
            body.contains("inout(\"rax\")SYS_SEND=>ret"),
            "RAX must be captured, not discarded"
        );
        assert!(
            body.ends_with("ret"),
            "the captured code must be returned verbatim"
        );
    }

    /// F-40-3-4 (fold-in per the audit's disposition): `print` returns
    /// the row-4 code — the same `MAX`-refusal surface callers had no
    /// way to see.
    #[test]
    fn wfix1_print_returns_the_wire_code() {
        let src = read_anchor(SYSCALLS_RS);
        assert!(
            src.contains("pub fn print(s: &str) -> u64 {"),
            "print must return the row-4 code"
        );
    }

    /// The F-40-3-3 caller sweep, pinned: every in-repo SYS_SEND
    /// consumer already reads RAX — init's send helpers return the
    /// code and virtio-blk's send arms retry on nonzero — so the
    /// widened return changes nothing they can miss.
    #[test]
    fn wfix1_caller_sweep_sends_already_consume_rax() {
        let rt = read_anchor(INIT_RUNTIME);
        for helper in [
            "pub(crate) fn send_words(",
            "pub(crate) fn send_words_with_caps(",
        ] {
            let body = flat(&between(&rt, helper, "\n}\n"));
            assert!(
                body.contains("syscall7(SYS_SEND,"),
                "init's {helper} must still emit and return the SYS_SEND code"
            );
        }
        let vblk = read_anchor(VBLK_RS);
        assert!(
            vblk.contains("inlateout(\"rax\") 1u64 => ret"),
            "virtio-blk send arms must keep reading RAX"
        );
        assert!(
            vblk.contains("if ret == 0 {"),
            "virtio-blk send arms must keep acting on the code"
        );
    }

    /// Nothing wire-level moved: freeze row 17 still names
    /// `R9=initial_rdi(0=none)` and row 1 still owns the wake/copyout
    /// out surface — the fix was contract-internal, so §13 gains no
    /// row and the manifest is untouched.
    #[test]
    fn wfix1_frozen_rows_unchanged() {
        let freeze = read_anchor(FREEZE);
        assert!(
            freeze.contains("R9=initial_rdi(0=none)")
                || flat(&freeze).contains("R9=initial_rdi"),
            "freeze row 17 must keep the R9 arg — this lane adds none"
        );
        let tail_after_17 = freeze.split("SYS_TCB_CONFIGURE").nth(1).unwrap_or("");
        assert!(
            tail_after_17.contains("initial_rdi"),
            "freeze row 17 must keep naming initial_rdi"
        );
        assert!(
            freeze.contains("SYS_SEND"),
            "freeze row 1 must still pin SYS_SEND"
        );
    }

    /// The lane's own record: PLAN-PHASE40's `## Ledger` ends with the
    /// 40-wfix-1 row, and the run-record sidecar exists.
    #[test]
    fn wfix1_ledger_row_at_end_and_sidecar() {
        let plan = read_anchor(PLAN);
        let ledger = plan
            .split("## Ledger")
            .nth(1)
            .expect("ledger section missing")
            .split("## Sign-off")
            .next()
            .expect("sign-off missing");
        let last_row = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("ledger rows missing");
        assert!(
            last_row.starts_with("| 40-wfix-1 |")
                    || last_row.starts_with("| g")
                    // Re-aim (audit-shared-1): audit lanes' rows may end.
                    || last_row.starts_with("| audit-")
                    // Re-aim (a-shared-corr): the corrective lane's row may end.
                    // Re-aim (shared-rev-1): the review lane's row may end.
                    || last_row.starts_with("| a-")
                    || last_row.starts_with("| shared-rev-1 |")
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || last_row.starts_with("| audit-init-1 |")
                                        // Re-aim (shell-rev-1): the shell review lane lands at END.
                                                                                || last_row.starts_with("| shell-rev-1 |")
                                                                                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                                                                                                || last_row.starts_with("| a-init-corr |")
                                                                                                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || last_row.starts_with("| vfs3-rev-1 |")
                                                                                                                                                                                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_row.starts_with("| init-rev-1 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_row.starts_with("| g22 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_row.starts_with("| U30 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_row.starts_with("| g22-rev-1 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_row.starts_with("| g22-r1-corr |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_row.starts_with("| U33 |"),
            "the wfix-1 row must be the ledger's last: {last_row}"
        );
        let sidecar = read_anchor(SIDECAR);
        assert!(
            sidecar.contains("r40-wfix-1"),
            "the wfix-1 sidecar must name the lane"
        );
    }
}
