//! Phase 40.1 (p40/1-syscalltable): the syscall-table 0–79 census
//! (H, audit) — structural `read_anchor` pins asserting the
//! machine-derived row census, the reserved-row return classes, the
//! feature-gate placements, and the `SyscallFrame` register shape.
//! Zero functional change, zero ABI rows allocated or retired
//! (P40-R4); every pin here asserts a fact that must *survive* the
//! 40.2 freeze verbatim — an unamended change to any of them fails
//! loud, which is the freeze's job.
//!
//! The census these pins encode (docs/audits/
//! AUDIT-BRIEF-PHASE40-40.1.md): 80 rows; 74 implemented
//! (0–66, 70, 71, 73–77); 3 reserved-typed (67–69 →
//! `SYS_ERR_DMA_UNSUPPORTED` via the alternation arm); 3
//! reserved-unknown — Re-aim (a-shared-corr): F-SHARED-1-2 moved
//! armed at A-30-1/A-D1-4/A-D1-3 — reserved rows are 67–69 alone
//! (same claim ⇒ same shape as 67–69; the `_` tail now only owns
//! ≥80/undeclared); 6 dual-named
//! rows (71, 73–77 `SYS_DEVICE_RESERVED_*` aliases); 2
//! named-not-consumed verb slots (A-30-1 @72, A-37-1 @67) with no
//! const ever allocated.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use std::collections::BTreeMap;

    const DISPATCH_RS: &str = "kernel/src/syscall/mod.rs";
    const SHARED_ABI_RS: &str = "shared/src/syscall_abi.rs";
    const KERNEL_ABI_RS: &str = "kernel/src/syscall/abi.rs";

    /// All `SYS_*` names mentioned at arm-pattern position in the
    /// dispatch block. Arm patterns sit at exactly eight spaces of
    /// indentation (`        SYS_… => {`, or a `|`-chain continuation);
    /// body lines are deeper and never contribute.
    fn dispatch_arm_members(src: &str) -> Vec<String> {
        let lines: Vec<&str> = src.lines().collect();
        let start = lines
            .iter()
            .position(|l| l.contains("let ret = match syscall_num"))
            .expect("dispatch match must exist");
        let end = lines[start..]
            .iter()
            .position(|l| l.starts_with("        _ => {"))
            .map(|p| start + p)
            .expect("unknown-syscall arm must exist");
        let mut out = Vec::new();
        for line in &lines[start..end] {
            if !line.starts_with("        ") || line.starts_with("         ") {
                continue;
            }
            let bytes = line.as_bytes();
            let mut i = 0;
            while let Some(pos) = line[i..].find("SYS_") {
                let s = i + pos;
                let mut e = s + 4;
                while e < bytes.len()
                    && (bytes[e].is_ascii_alphanumeric() || bytes[e] == b'_')
                {
                    e += 1;
                }
                out.push(line[s..e].to_string());
                i = e;
            }
        }
        out
    }

    /// The whole arm set: 80 arm-pattern members — the 74
    /// implemented rows plus the 67|68|69 reserved alternation and
    /// the 72|78|79 reserved alternation (Re-aim (a-shared-corr):
    /// F-SHARED-1-2 armed the declared-but-unimplemented device rows
    /// at the typed refusal — the freeze amended via §13). Any
    /// silent allocation or retirement trips this pin, which is the
    /// freeze's machine tripwire.
    /// Re-aim (exit-status-1): ADR-0013 adjoined row 80
    /// `SYS_TCB_EXIT_STATUS` — the served set is now 81 members over
    /// 81 distinct rows (the reserved alternation at 67/68/69
    /// unchanged).
    #[test]
    fn dispatch_arm_set_is_the_frozen_77() {
        let src = read_anchor(DISPATCH_RS);
        let members = dispatch_arm_members(&src);
        assert_eq!(members.len(), 93 /* Re-aim (merge-w13-guest-oom union): +SYS_TCB_BIND_NOTIFICATION row 92 — 102 names / 93 rows / 93 members */ /* Re-aim (merge-corr-ipc-fase3): +SYS_REPLY row 91 — 101 names / 90 rows / 92 members */ /* Re-aim (corr-exp-irq): +1 — A-EXP-IRQ-1 row 88 */ /* Re-aim (merge-corr-ipc-fase1): +1 — union arm member */ /* Re-aim (merge-corr-w8-dma-bind-widen): +1 — A-D1-12 row 86 */ /* Re-aim (w7-sf-dma-unbind): +1 — A-D1-9 row 85 *//* Re-aim (ipc-fase1): +1 — row 86 SYS_TCB_SET_IPC_BUFFER (row 85 parked for w7's DMA-unbind door) */ /* Re-aim (w6-sf-dma-program): +1 — A-D1-8 row 84 */ /* Re-aim (w2-sharedframe-d1): +3 — A-D1-1 rows 81–83 */ /* Re-aim (w3-sharedframe-dma-bind): net 0 — A-D1-3 armed row 79, RESERVED_79 left the alternation */, "arm members: {members:?}"); /* Re-aim (merge-rev-ipc-fase2): union census at merged tip */
        let expected: Vec<&str> = vec![
            "SYS_SEND", "SYS_RECV", "SYS_RETYPE", "SYS_CNODE_COPY",
            "SYS_FRAME_MAP", "SYS_FRAME_UNMAP", "SYS_FRAME_PROTECT",
            "SYS_CSPACE_ROOT_RADIX", "SYS_TCB_CREATE",
            "SYS_PROCESS_EXIT", "SYS_TCB_DELETE", "SYS_TCB_BIND_CURRENT",
            "SYS_TCB_BIND_THREAD", "SYS_TCB_SET_PRIORITY",
            "SYS_TCB_SUSPEND", "SYS_TCB_RESUME", "SYS_TCB_CONFIGURE",
            "SYS_TCB_START", "SYS_THREAD_ID", "SYS_THREAD_ARG0",
            "SYS_PRINT", "SYS_YIELD", "SYS_CNODE_MINT", "SYS_CNODE_MOVE",
            "SYS_CNODE_REVOKE", "SYS_SIGNAL", "SYS_WAIT",
            "SYS_TCB_SET_FAULT_HANDLER", "SYS_TCB_FAULT_GET_SNAPSHOT",
            "SYS_TCB_FAULT_REPLY", "SYS_VSPACE_CREATE",
            "SYS_VSPACE_MAP_FRAME", "SYS_IOPORT_ENABLE",
            "SYS_INTERRUPT_BIND", "SYS_CALL", "SYS_REPLY_RECV",
            "SYS_POLICY_INJECT", "SYS_IRQ_ACK", "SYS_TCB_MIGRATE",
            "SYS_SET_AFFINITY", "SYS_VSPACE_MAP_ANON",
            "SYS_VIRTIO_SETUP_QUEUE", "SYS_VIRTIO_NOTIFY",
            "SYS_VIRTIO_READ_ISR", "SYS_VIRTIO_GET_STATUS",
            "SYS_VIRTIO_SET_STATUS", "SYS_VIRTIO_DMA_MAP",
            "SYS_VIRTIO_DMA_UNMAP", "SYS_VIRTIO_BIND",
            "SYS_VIRTIO_ROUNDTRIP_RESULT", "SYS_VM_CREATE",
            "SYS_VCPU_CREATE", "SYS_VM_DERIVE_GMEM", "SYS_GMEM_MAP",
            "SYS_GMEM_MAP_IOMEM", "SYS_GMEM_UNMAP",
            "SYS_VM_INJECT_INTERRUPT", "SYS_VM_SET_MSR_INTERCEPT",
            "SYS_VM_SET_IO_INTERCEPT", "SYS_VCPU_RUN", "SYS_VCPU_PAUSE",
            "SYS_VCPU_KICK", "SYS_GMEM_MAP_RANGE", "SYS_VCPU_REGS",
            "SYS_DMA_DOMAIN_CREATE", "SYS_DMA_MAP", "SYS_DMA_UNMAP",
            "SYS_DMA_DOMAIN_QUIESCE", "SYS_DMA_DOMAIN_GETFAULT",
            "SYS_DMA_ATTACH_DEVICE", "SYS_DMA_DETACH_DEVICE",
            "SYS_DMA_RESERVED_67", "SYS_DMA_RESERVED_68",
            "SYS_DMA_RESERVED_69", "SYS_VCPU_SREGS", /* Re-aim (merge-w2-vcpu-sregs-72): A-30-1 armed row 72 — member now the served door */
            "SYS_SHAREDFRAME_PROTECT", /* Re-aim (merge-w3-sharedframe-protect): A-D1-4 armed row 78 — member now the served door */
            "SYS_SHAREDFRAME_DMA_BIND", /* Re-aim (w3-sharedframe-dma-bind): A-D1-3 armed row 79 — member now the served door */
            "SYS_DEVICE_CLAIM",
            "SYS_INTERRUPT_MSI_BIND", "SYS_DEVICE_CFG",
            "SYS_TCB_EXIT_STATUS", /* Re-aim (exit-status-1): ADR-0013 row 80 */
            "SYS_SHAREDFRAME_DERIVE", "SYS_SHAREDFRAME_MAP",
            "SYS_SHAREDFRAME_UNMAP", /* Re-aim (w2-sharedframe-d1): A-D1-1 rows 81–83 */
            "SYS_SHAREDFRAME_DMA_PROGRAM", /* Re-aim (w6-sf-dma-program): A-D1-8 armed row 84 — member now the served door */
            "SYS_SHAREDFRAME_DMA_UNBIND", /* Re-aim (w7-sf-dma-unbind): A-D1-9 armed row 85 — member now the served door */
            "SYS_SHAREDFRAME_DMA_WIDEN", /* Re-aim (merge-corr-w8-dma-bind-widen): A-D1-12 armed row 86 */
            "SYS_TCB_SET_IPC_BUFFER", /* Re-aim (ipc-fase1): row 86 armed — member now the served door */
            "SYS_IRQ_CONTROL", /* Re-aim (corr-exp-irq): A-EXP-IRQ-1 armed row 88 */
            "SYS_NBSEND", "SYS_NBRECV", /* Re-aim (ipc-fase2): rows 89/90 armed */
            "SYS_REPLY", /* Re-aim (merge-corr-ipc-fase3): row 91 armed */
            "SYS_TCB_BIND_NOTIFICATION", /* Re-aim (merge-w13-guest-oom union): ipc-fase4 armed row 92 */
        ];
        assert_eq!(expected.len(), 93 /* Re-aim (merge-w13-guest-oom union): +SYS_TCB_BIND_NOTIFICATION row 92 */ /* Re-aim (merge-corr-ipc-fase3): +SYS_REPLY row 91 */ /* Re-aim (corr-exp-irq): +1 row 88 */ /* Re-aim (merge-corr-ipc-fase1): +1 row 87 SET_IPC_BUFFER */ /* Re-aim (merge-corr-w8-dma-bind-widen): +1 — A-D1-12 row 86 */ /* Re-aim (w7-sf-dma-unbind): +1 row 85 *//* Re-aim (ipc-fase1): +1 row 86 */ /* Re-aim (w6-sf-dma-program): +1 row 84 */ /* Re-aim (exit-status-1) */ /* Re-aim (w2-sharedframe-d1): +3 */); /* Re-aim (merge-rev-ipc-fase2): union census at merged tip */
        let mut got = members.clone();
        got.sort();
        let mut want = expected.clone();
        want.sort();
        assert_eq!(got, want);
    }

    /// Re-aim (a-shared-corr): F-SHARED-1-2 — the declared-but-
    /// row `SYS_DEVICE_RESERVED_78` alias const stays — its arm is gone (A-D1-4 armed 78); before the arm it sat
    /// in the typed-refusal arm (same claim ⇒ same shape as the
    /// 67–69 arm; Re-aim (merge-w2-vcpu-sregs-72): A-30-1 consumed row
    /// 72 for the real SYS_VCPU_SREGS arm — it left the reserved
    /// alternation by amendment, not by drift; Re-aim
    /// (w3-sharedframe-dma-bind): A-D1-3 consumed row 79 for the real
    /// SYS_SHAREDFRAME_DMA_BIND arm — same story).
    #[test]
    fn reserved_unknown_rows_stay_unarmed() {
        let src = read_anchor(DISPATCH_RS);
        let members = dispatch_arm_members(&src);
        for name in [
            "SYS_DMA_RESERVED_67",
            "SYS_DMA_RESERVED_68",
            "SYS_DMA_RESERVED_69",
        ] {
            assert!(
                members.iter().any(|m| m == name),
                "{name} lost its typed-refusal arm"
            );
        }
        for name in ["SYS_DEVICE_RESERVED_78"] {
            assert!(
                !members.iter().any(|m| m == name),
                "{name} still parked in the reserved alternation"
            );
        }
        for name in ["SYS_DEVICE_RESERVED_79"] {
            assert!(
                !members.iter().any(|m| m == name),
                "{name} still parked in the reserved alternation"
            );
        }
        // The arm returns the reserved-typed code, not the `_` tail's
        // untyped `u64::MAX` — pinned verbatim in (the parity pin
        // below's window reaches it).
        let kf: String = src.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            kf.contains(
                "crate::syscall::abi::SYS_DMA_RESERVED_67|crate::syscall::abi::SYS_DMA_RESERVED_68|crate::syscall::abi::SYS_DMA_RESERVED_69=>{"
            ),
            "the 78 typed-refusal arm moved"
        );
    }

    /// The remaining named-not-consumed verb slot has no const allocated —
    /// the name lives in docs only (A-37-1 `SYS_DMA_DOMAIN_SET_NOTIFY`);
    /// allocating it is an amendment that must land a const + arm in the
    /// same step. (Re-aim (merge-w2-vcpu-sregs-72): A-30-1 `SYS_VCPU_SREGS`
    /// consumed — const + arm landed together.)
    #[test]
    fn named_not_consumed_verbs_have_no_const() {
        for rel in [SHARED_ABI_RS, KERNEL_ABI_RS] {
            let src = read_anchor(rel);
            for name in ["SYS_DMA_DOMAIN_SET_NOTIFY"] {
                assert!(
                    !src.contains(&format!("pub const {name}")),
                    "{name} must not exist as a const in {rel}"
                );
            }
        }
    }

    /// The reserved-typed arms: `SYS_DMA_RESERVED_{67,68,69}` alone
    /// (Re-aim (a-shared-corr): F-SHARED-1-2; Re-aim
    /// (w3-sharedframe-dma-bind): A-D1-3 armed 79; Re-aim
    /// (merge-w3-sharedframe-protect): A-D1-4 armed 78) share typed
    /// arms returning
    /// `SYS_ERR_DMA_UNSUPPORTED` — a different fail-closed code than
    /// the `_`-arm rows, pinned verbatim.
    #[test]
    fn reserved_typed_arm_returns_dma_unsupported() {
        let src = read_anchor(DISPATCH_RS);
        let lines: Vec<&str> = src.lines().collect();
        let arm = lines
            .iter()
            .position(|l| l.contains("SYS_DMA_RESERVED_69 => {"))
            .expect("reserved alternation arm must exist");
        let window: String = lines[arm..arm + 12].join("\n");
        assert!(
            window.contains("SYS_ERR_DMA_UNSUPPORTED"),
            "reserved arm must return SYS_ERR_DMA_UNSUPPORTED:\n{window}"
        );
        // The 67|68|69 alternation keeps the same refusal shape —
        // the lone reserved arm left (A-D1-3/A-D1-4 armed 79/78).
        let arm2 = lines
            .iter()
            .position(|l| l.contains("SYS_DMA_RESERVED_67"))
            .expect("the 67|68|69 typed-refusal arm must exist");
        let window2: String = lines[arm2..arm2 + 8].join("\n");
        assert!(
            window2.contains("SYS_ERR_DMA_UNSUPPORTED"),
            "67|68|69 arm must return SYS_ERR_DMA_UNSUPPORTED:\n{window2}"
        );
    }

    /// The `_` arm is the generic fail-closed path: `u64::MAX`.
    #[test]
    fn unknown_arm_returns_u64_max() {
        let src = read_anchor(DISPATCH_RS);
        let lines: Vec<&str> = src.lines().collect();
        let arm = lines
            .iter()
            .position(|l| l.starts_with("        _ => {"))
            .expect("unknown-syscall arm must exist");
        let window: String = lines[arm..arm + 12].join("\n");
        assert!(
            window.contains("u64::MAX"),
            "unknown arm must return u64::MAX:\n{window}"
        );
    }

    /// Feature-gate placement on the door rows: every virtio arm is
    /// `#[cfg(feature = "virtio")]`-gated; row 48 additionally requires
    /// `pci-program`; row 39 is `vspace-map-anon`-gated. The gate is on
    /// the line immediately above each arm.
    #[test]
    fn feature_gates_sit_on_their_arms() {
        let src = read_anchor(DISPATCH_RS);
        let lines: Vec<&str> = src.lines().collect();
        let find_arm = |name: &str| -> usize {
            lines
                .iter()
                .position(|l| {
                    l.starts_with("        ")
                        && !l.starts_with("         ")
                        && l.contains(name)
                        && l.contains("=>")
                })
                .unwrap_or_else(|| panic!("arm {name} not found"))
        };
        for name in [
            "SYS_VIRTIO_SETUP_QUEUE",
            "SYS_VIRTIO_NOTIFY",
            "SYS_VIRTIO_READ_ISR",
            "SYS_VIRTIO_GET_STATUS",
            "SYS_VIRTIO_SET_STATUS",
            "SYS_VIRTIO_DMA_MAP",
            "SYS_VIRTIO_DMA_UNMAP",
            "SYS_VIRTIO_BIND",
        ] {
            let i = find_arm(name);
            assert!(
                lines[i - 1].contains("feature = \"virtio\""),
                "{name} arm must be virtio-gated (prev: {})",
                lines[i - 1]
            );
        }
        let i48 = find_arm("SYS_VIRTIO_ROUNDTRIP_RESULT");
        let gate = lines[i48 - 1];
        assert!(
            gate.contains("feature = \"virtio\"")
                && gate.contains("feature = \"pci-program\"")
                && gate.contains("all("),
            "row 48 must carry the dual all() gate: {gate}"
        );
        // Row 39's gate sits inside the arm body (pattern is
        // unconditional; `cfg`/`cfg(not)` pick the impl vs the
        // feature-disabled `u64::MAX` branch).
        let i39 = find_arm("SYS_VSPACE_MAP_ANON");
        // Re-aim (w25-sys2-vspace-safety): bound the assertion by
        // the next dispatch arm, so growth inside row 39 cannot hide
        // its disabled branch beyond a fixed line window.
        let end = lines.iter().enumerate().skip(i39 + 1)
            .find(|(_, l)| l.starts_with("        ")
                && !l.starts_with("         ") && l.contains("=>"))
            .map(|(i, _)| i).expect("next dispatch arm");
        let body: String = lines[i39..end].join("\n");
        assert!(
            body.contains("feature = \"vspace-map-anon\"")
                && body.contains("not(feature = \"vspace-map-anon\")"),
            "row 39 arm must carry the vspace-map-anon cfg pair"
        );
    }

    /// The const-table census (shared twin): 88 `SYS_*` row consts
    /// covering exactly rows 0..=80 densely (Re-aim (exit-status-1):
    /// ADR-0013 adjoined row 80 `SYS_TCB_EXIT_STATUS`); the dual-named
    /// rows are exactly {71, 72, 73, 74, 75, 76, 77} (A-30-1 armed 72).
    #[test]
    fn const_table_census_96_names_87_rows() /* Re-aim (merge-corr-w8-dma-bind-widen) */ {
        let src = read_anchor(SHARED_ABI_RS);
        let mut rows: BTreeMap<u64, Vec<String>> = BTreeMap::new();
        for line in src.lines() {
            let t = line.trim();
            let Some(rest) = t.strip_prefix("pub const SYS_") else {
                continue;
            };
            let Some(colon) = rest.find(':') else { continue };
            let name = &rest[..colon];
            if name.starts_with("ERR") {
                continue;
            }
            let Some(eq) = rest.find('=') else { continue };
            let val_str = rest[eq + 1..]
                .trim_end_matches(';')
                .trim();
            let Ok(v) = val_str.parse::<u64>() else { continue };
            rows.entry(v).or_default().push(name.to_string());
        }
        let total: usize = rows.values().map(Vec::len).sum();
        assert_eq!(total, 102 /* Re-aim (merge-w13-guest-oom union): +1 — SYS_TCB_BIND_NOTIFICATION twin at row 92 */ /* Re-aim (merge-corr-ipc-fase3): +1 — SYS_REPLY twin at row 91 */ /* Re-aim (corr-exp-irq): +1 — A-EXP-IRQ-1 row 88 twin */ /* Re-aim (merge-corr-ipc-fase1): +1 — row 87 twin */ /* Re-aim (merge-corr-w8-dma-bind-widen): +1 — A-D1-12 row 86 */ /* Re-aim (w7-sf-dma-unbind): +1 — A-D1-9 row 85 *//* Re-aim (ipc-fase1): +1 — row 86 twin */ /* Re-aim (w6-sf-dma-program): +1 — A-D1-8 row 84 */ /* Re-aim (merge-w3-sharedframe-protect): +1 — A-D1-4 row 78 twin */ /* Re-aim (w3-sharedframe-dma-bind): +1 — A-D1-3 row 79 twin */ /* Re-aim (merge-w2-sharedframe-d1): +3 — A-D1-1 rows 81–83 twins */ /* Re-aim (merge-w2-vcpu-sregs-72): +1 SYS_VCPU_SREGS */ /* Re-aim (exit-status-1) */, "row consts: {rows:#?}"); /* Re-aim (merge-rev-ipc-fase2): union census at merged tip */
        assert_eq!(rows.len(), 93 /* Re-aim (merge-w13-guest-oom union): +1 — row 92 armed (SYS_TCB_BIND_NOTIFICATION) */ /* Re-aim (merge-corr-ipc-fase3): +1 — row 91 armed (SYS_REPLY) */ /* Re-aim (corr-exp-irq): +1 — row 88 armed */ /* Re-aim (merge-corr-ipc-fase1): +1 — row 87 armed */ /* Re-aim (merge-corr-w8-dma-bind-widen): +1 — A-D1-12 row 86 */ /* Re-aim (w7-sf-dma-unbind): +1 — A-D1-9 row 85 *//* Re-aim (ipc-fase1): +1 — row 86 armed; row 85 parked (no const until w7 lands) */ /* Re-aim (w6-sf-dma-program): +1 — A-D1-8 row 84 */ /* Re-aim (w2-sharedframe-d1): +3 — A-D1-1 rows 81–83 */ /* Re-aim (exit-status-1) */, "distinct rows");
        for r in 2..=92u64 /* Re-aim (merge-w13-guest-oom union): served range now 0..=92 — SYS_TCB_BIND_NOTIFICATION armed */ /* Re-aim (merge-corr-ipc-fase3): served range now 0..=91 — SYS_REPLY armed */ /* Re-aim (corr-exp-irq): served range now 0..=88 */ /* Re-aim (merge-corr-ipc-fase1): served range now 0..=87 */ /* Re-aim (merge-corr-w8-dma-bind-widen): served range now 0..=86 */ /* Re-aim (w7-sf-dma-unbind): served range now 0..=85 */ /* Re-aim (w6-sf-dma-program): served range now 0..=84 */ /* Re-aim (w2-sharedframe-d1): served range now 0..=83 */ /* Re-aim (exit-status-1) */ {
            assert!(rows.contains_key(&r), "row {r} missing");
        }
        /* Re-aim (ipc-fase1): row 86 armed — 85 stays parked for w7's
           door (no const on this branch), so the contiguous check
           remains 0..=84 plus the armed rows past the gap. */
        assert!(rows.contains_key(&86u64), "row 86 armed (IPC-FASE1)");
        /* Re-aim (ipc-fase2): rows 89/90 armed — row 88 parked for
           the sibling exp-irq lane (SYS_IRQ_CONTROL claim). */
        assert!(rows.contains_key(&89u64), "row 89 armed (IPC-FASE2 SYS_NBSEND)");
        assert!(rows.contains_key(&90u64), "row 90 armed (IPC-FASE2 SYS_NBRECV)");
        assert!(rows.contains_key(&91u64), "row 91 armed (IPC-FASE3 SYS_REPLY)");
        let dual: Vec<u64> = rows
            .iter()
            .filter(|(_, v)| v.len() == 2)
            .map(|(r, _)| *r)
            .collect();
        assert_eq!(dual, vec![71, 72, 73, 74, 75, 76, 77, 78, 79]); // Re-aim (merge-w3-sharedframe-protect): row 78 armed, kept RESERVED_78 alias // Re-aim (w3-sharedframe-dma-bind): row 79 armed, kept RESERVED_79 alias // Re-aim (merge-w2-vcpu-sregs-72): row 72 armed, both twins
    }

    /// `SyscallFrame` carries no `r11` field — R11 is clobbered by the
    /// `syscall` instruction and never captured (contract §1); the
    /// freeze pins the register file, so the frame shape is census
    /// evidence.
    #[test]
    fn syscall_frame_has_no_r11() {
        let src = read_anchor(KERNEL_ABI_RS);
        let start = src
            .find("pub struct SyscallFrame {")
            .expect("SyscallFrame must exist");
        let end = src[start..].find('}').map(|p| start + p).unwrap();
        let body = &src[start..end];
        assert!(!body.contains("r11:"), "SyscallFrame must not carry r11");
        for f in [
            "rax:", "rdx:", "rsi:", "rdi:", "rbx:", "rbp:", "r8:",
            "r9:", "r10:", "r12:", "r13:", "r14:", "r15:",
        ] {
            assert!(body.contains(f), "SyscallFrame missing {f}");
        }
    }
}
