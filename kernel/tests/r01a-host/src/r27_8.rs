//! Phase 27.8 — corrective lane pins for the internal-review majors
//! (`REVIEW-INTERNAL-PHASE27-2026-09-20.md`).
//!
//! * **F-1 (HELLO-gate parity):** the registered door's phase-B loop
//!   must enforce the same `session_open` gate the phase-A mailbox
//!   loop carries — a pre-HELLO op takes `no-hello` + `D3_OP_ERR` and
//!   never dispatches (a pre-HELLO `STORE_RANGE` can never commit a
//!   disk write through the published `blk` door).
//! * **F-2 (IPC asm write-surface):** every userspace `asm!` block
//!   containing `syscall` declares the full r8–r15 write surface —
//!   no `in()` on any register the kernel may write on delivery
//!   (RECV/REPLY_RECV write rdi/rsi/rdx/r8/r9/r10/r12; SYS_CALL reply
//!   writes rdx/r8/r9/r10/r12/r13/r14; blocking IPC reads r15 as the
//!   deadline and r14 as the RecvOutput pointer), and r13 is always
//!   declared (the kernel zeroes it on IPC delivery).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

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

    // ── F-1: phase-B door HELLO gate ────────────────────────────────

    /// Both IPC loops gate identically: HELLO opens the session and
    /// any other op before it is a typed `no-hello` rejection that
    /// returns D3_OP_ERR without dispatching.
    #[test]
    fn door_loop_hello_gate_parity_pin() {
        let server = flat(&between(
            &read_anchor("crates/virtio-blk-driver/src/main.rs"),
            "pub extern \"C\" fn provider_server()",
            "fn mbx_reply(",
        ));

        // Phase-A mailbox gate (unchanged contract).
        let phase_a = between(&server, "letmutsession_open=false;", "letdoor=slots().service_ep;");
        let no_hello_a = between(&phase_a, "if!session_open{", "continue;");
        assert!(
            no_hello_a.contains("err_marker(w0,\"no-hello\")")
                && no_hello_a.contains("mbx_reply_word(d3::D3_OP_ERR);"),
            "phase-A mailbox loop must keep its pre-HELLO gate"
        );

        // Phase-B door gate — the fix under test.
        let door = &server[server
            .find("letdoor=slots().service_ep;")
            .expect("door loop")..];
        let open_idx = door.find("letmutsession_open=false;").unwrap_or(usize::MAX);
        let recv_idx = door.find("letmutw0=recv_msg").unwrap_or(0);
        assert!(
            open_idx < recv_idx,
            "door loop must declare session_open before its first recv"
        );
        let hello_arm = between(&door, "d3::D3_OP_HELLO=>{", "d3::D3_OP_ACK");
        assert!(
            hello_arm.contains("session_open=true;"),
            "door HELLO must open the session before ACK"
        );
        let guard = between(&door, "_if!session_open=>{", "d3::D3_OP_LOAD_RANGE=>{");
        assert!(
            guard.contains("err_marker(w0,\"no-hello\")") && guard.contains("d3::D3_OP_ERR"),
            "pre-HELLO door ops: typed no-hello marker + D3_OP_ERR, never dispatched"
        );
        // The guard precedes every dispatching arm: the first arm after
        // HELLO is the gate, not LOAD_RANGE.
        let gate_idx = door.find("_if!session_open=>{").unwrap();
        let load_idx = door.find("d3::D3_OP_LOAD_RANGE=>{").unwrap();
        let hello_idx = door.find("d3::D3_OP_HELLO=>{").unwrap();
        assert!(
            hello_idx < gate_idx && gate_idx < load_idx,
            "gate arm must sit between HELLO and the first dispatching arm"
        );
    }

    // ── F-2: userspace syscall-asm write surface ────────────────────

    /// Every audited userspace file — the tree-wide F-2 inventory.
    const AUDITED: &[&str] = &[
        "crates/virtio-blk-driver/src/main.rs",
        "crates/e1000-claim-stub/src/main.rs",
        "vfs_server/src/main.rs",
        "init/src/main.rs",
        "init/src/loader.rs",
        // Re-aim (wave-a-c5): the registry twin moved to bootcheck
        // wholesale — the audited file lives there now.
        "bootcheck/src/payload_registry.rs",
        "init/src/runtime.rs",
        "libveridian/src/syscalls.rs",
        "ipc_copyout/src/main.rs",
        "ipc_timeout/src/main.rs",
        "provider_svc/src/main.rs",
        "roottask/src/main.rs",
        "roottask_exit/src/main.rs",
        "tcg_driver/src/main.rs",
    ];

    /// The registers the kernel may write on IPC delivery / reply, or
    /// reads as delivery inputs (r14 out-ptr, r15 deadline). `in()` on
    /// any of them lets LLVM cache a stale value across the syscall —
    /// the miscompile class 27.5 diagnosed. r13 must additionally be
    /// named on every syscall site: the kernel zeroes it on delivery,
    /// so an undeclared r13 is an undeclared clobber.
    const KERNEL_WRITTEN: &[&str] = &["r8", "r9", "r10", "r12", "r13", "r14", "r15"];

    /// Grep-style audit: in each audited file, every `asm!` block that
    /// issues `syscall` must carry no `in("rN")` on r8–r15 and must
    /// name r13 somewhere in its operand list.
    #[test]
    fn no_in_on_kernel_written_regs_pin() {
        for file in AUDITED {
            let src = flat(&read_anchor(file));
            let mut rest = src.as_str();
            while let Some(at) = rest.find("asm!(") {
                let body = &rest[at + 5..];
                // The closing paren is followed by `;` or `}` — inner
                // parens (operands/options) always end before `,` or `)`.
                let bytes = body.as_bytes();
                let end = (0..bytes.len().saturating_sub(1))
                    .find(|&i| bytes[i] == b')' && (bytes[i + 1] == b';' || bytes[i + 1] == b'}'))
                    .unwrap_or_else(|| panic!("{file}: unterminated asm! at byte {at}"));
                let block = &body[..end];
                rest = &body[end + 1..];
                if !block.contains("\"syscall\"") {
                    continue; // trampoline/probe blocks — not syscall sites
                }
                for reg in KERNEL_WRITTEN {
                    assert!(
                        !block.contains(&format!("in(\"{reg}\")")),
                        "{file}: `in(\"{reg}\")` on a syscall site — kernel-written \
                         regs must be inout(_)=>_ or an explicit clobber"
                    );
                }
                assert!(
                    block.contains("\"r13\""),
                    "{file}: syscall site must declare r13 (kernel zeroes it on IPC \
                     delivery)"
                );
            }
        }
    }
}
