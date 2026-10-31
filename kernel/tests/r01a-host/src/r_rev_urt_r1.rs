//! r_rev_urt_r1 — lane `rev/userland-rt-r1`: hostile re-review of
//! the merged `corr/userland-rt-r1` corrective (merge `007d8510`,
//! lane tip `2b725d8f`, base `hoplite/parion-f1e092d0`). Verdict in
//! `docs/audits/REV-USERLAND-RT-R1.md`: SOUND — 0c/0M/0m/0L/5n.
//!
//! Mechanism verification (all four attack axes closed):
//!
//!   (a) F-AURT-1 wire parity — `register_service_scoped` emits the
//!       same REGISTER frame the replaced llm/vision sites wrote
//!       byte-for-byte: words[0]=OP_REGISTER, words[1..5] the
//!       ServiceName::into_words() 32-byte LE name, words[5]=scope
//!       iff `scope != 0 || member.is_some()` (declared length 6),
//!       words[6..8] the member's member_words() pair when Some
//!       (length 8), cap_transfer[0]=Endpoint+ALL deposit with
//!       extra_caps=1. Verified against the pre-merge parent
//!       `007d8510^1` (=`1c5a97d1`) where the hand-rolled sites are
//!       intact. The only behavioral delta is the deadline+retry
//!       leg (`call_deadline` + `0..retries`) replacing the parent's
//!       single block-forever `ipc_call` — same verdict, a NEW
//!       false-fail surface on landed-claim+lapsed-reply (n-RURT-3).
//!   (b) F-AURT-2 masked decode — `pm_row_line`/`exec_sysinfo` mask
//!       `row[1] & 0xFFFF_FFFF` / `row[1] >> 32`, matching the
//!       producer (`row.state | (row.exit_status << 32)` at
//!       pm/src/proc_table.rs:174, exit_status pre-masked to the
//!       low half). No whole-word compare survives anywhere
//!       (`row[1] ==` is tree-absent); no caller consumed the
//!       packed word whole, so the repair breaks nothing.
//!   (c) F-AURT-4 entry alignment — the kernel seeds rsp ≡0 mod16
//!       (STACK_TOP 0x7FFF_FFFF_F000 + `validate_user_stack_top`'s
//!       `raw_rsp & 0xF` gate); `call {entry}` pushes 8 → callee
//!       sees ≡8, the SysV requirement. The audit's literal
//!       suggestion `sub rsp, 8` + `call` would have delivered ≡0
//!       (double-adjust) — the corr's rejection conclusion is
//!       right, though its report misquotes the rejected shape as
//!       "sub rsp, 8 + jmp" (n-RURT-1: that shape would actually
//!       have worked; and the doc's "four trampolines" lists five
//!       sites, n-RURT-2).
//!   (d) defect-pin honesty — `r_audit_userlandrt::defect_pins`
//!       FAILS on the parent worktree (`1c5a97d1`) at F-AURT-1
//!       (6 pass/1 fail) and passes on merged tip — the
//!       re-derived needles discriminate. One needle weakened in
//!       discriminating power: the A-AURT-6/lookup re-aim in
//!       r_d3_audit1 asserts `ifout.extra_caps_count>0` — a
//!       substring shared by the old defective shape
//!       (`out.words[0]==0 && out.extra_caps_count>0`) and the
//!       repaired one; the distinguishing coverage lives in the
//!       corr pin's flat whole-statement needle (n-RURT-5).
//!   (e) merge hygiene — `007d8510` briefly carried a stale+new
//!       duplicate census pair in r_audit_door2.rs (would-fail
//!       state), healed by tip commit `14542dba` before this
//!       review's base (n-RURT-4).
//!
//! Zero production bytes — pins + report + ledger + sidecar.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const URT: &str = "userland_rt/src/lib.rs";
    const TC: &str = "userland_rt/src/toolcall.rs";
    const LLM: &str = "llm_agent/src/main.rs";
    const VISION: &str = "vision_agent/src/main.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const PM_PT: &str = "pm/src/proc_table.rs";
    const PM_DOOR: &str = "pm/src/spawn_door.rs";
    const VFS: &str = "vfs_server/src/main.rs";
    const BLK: &str = "crates/virtio-blk-driver/src/main.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const DEFECT_PINS: &str = "kernel/tests/r01a-host/src/r_audit_userlandrt.rs";
    const DOOR2_CENSUS: &str = "kernel/tests/r01a-host/src/r_audit_door2.rs";
    const D3: &str = "kernel/tests/r01a-host/src/r_d3_audit1.rs";
    const CORR_DOC: &str = "docs/corr/USERLAND-RT-R1.md";
    const AUDIT_DOC: &str = "docs/audits/AUDIT-USERLAND-RT.md";
    const REVIEW: &str = "docs/audits/REV-USERLAND-RT-R1.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-userland-rt-r1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Whitespace-collapsed form for whole-statement needles.
    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// Slice a `fn name(` body out of a source blob (to the next
    /// column-0 `fn ` decl or EOF).
    fn fn_body<'a>(src: &'a str, decl: &str) -> &'a str {
        let start = src
            .find(decl)
            .unwrap_or_else(|| panic!("{decl:?} missing"));
        let rest = &src[start..];
        let end = rest[1..]
            .find("\nfn ")
            .map(|i| i + 1)
            .unwrap_or(rest.len());
        &rest[..end]
    }

    /// Concatenate every *.rs under the listed userland dirs.
    fn userland_sources() -> String {
        let mut out = String::new();
        for dir in [
            "userland_rt/src",
            "vfs_server/src",
            "tmpfs/src",
            "tcg_driver/src",
            "crates/e1000-claim-stub/src",
            "crates/virtio-blk-driver/src",
            "conformance/blk-tcg-client/src",
            "llm_agent/src",
            "vision_agent/src",
            "assistant/src",
            "init/src",
            "registry/src",
            "pm/src",
            "console/src",
            "shell/src",
            "bootcheck/src",
        ] {
            let mut files: Vec<_> = std::fs::read_dir(repo_root().join(dir))
                .unwrap_or_else(|e| panic!("{dir} unreadable: {e}"))
                .filter_map(|e| e.ok())
                .filter(|e| {
                    e.file_name().to_string_lossy().ends_with(".rs")
                })
                .collect();
            files.sort_by_key(|e| e.file_name());
            for e in files {
                out.push_str(
                    &std::fs::read_to_string(e.path()).expect("userland source"),
                );
                out.push('\n');
            }
        }
        out
    }

    /// (a1) The helper emits the wire-identical scoped REGISTER
    /// frame the hand-rolled sites wrote.
    #[test]
    fn scoped_register_emits_wire_frame() {
        let urt = read_anchor(URT);
        let f = flat(&urt);
        // Emit order: op, name words, then the extension pair.
        for needle in [
            "reg_msg.words[0]=OP_REGISTER;",
            "reg_msg.words[1]=req_words[0];",
            "reg_msg.words[2]=req_words[1];",
            "reg_msg.words[3]=req_words[2];",
            "reg_msg.words[4]=req_words[3];",
            "reg_msg.info.length=5;",
            "ifscope!=0||member.is_some(){",
            "reg_msg.words[5]=scope;",
            "reg_msg.info.length=6;",
            "ifletSome(member_name)=member{",
            "reg_msg.words[6]=member_words[0];",
            "reg_msg.words[7]=member_words[1];",
            "reg_msg.info.length=8;",
            "cap_type:CapType::Endpoint,",
            "rights:CapRights::ALL,",
            "reg_msg.info.extra_caps=1;",
        ] {
            assert!(f.contains(needle), "scoped REGISTER emit missing: {needle}");
        }
        // The delegate keeps the unscoped surface: scope 0, no member.
        assert!(
            f.contains("register_service_scoped(registry,name,service_ep,0,None,retries)"),
            "register_service must delegate (0, None)"
        );
        // The boot-class wrapper names REGISTER_SCOPE_BOOT_CLASS.
        assert!(
            urt.contains("REGISTER_SCOPE_BOOT_CLASS")
                && urt.contains("pub fn register_service_boot_class("),
            "boot-class wrapper missing"
        );
        // The reply leg is the deadline+retry discipline (n-RURT-3's
        // behavioral delta — pinned at its merged shape).
        let body = flat(fn_body(&urt, "pub fn register_service_scoped("));
        assert!(
            body.contains("for_in0..retries{")
                && body.contains("call_deadline(registry,&reg_msg,&mutout)")
                && body.contains("yield_now();"),
            "register retry leg drifted"
        );
    }

    /// (a2) Both agents ride the helper; the wire words' producer
    /// is single-homed. The other OP_REGISTER sites (pm, vfs, blk)
    /// remain unscoped length-5 claims — no third scoped row.
    #[test]
    fn scoped_claims_single_homed() {
        let llm = read_anchor(LLM);
        assert!(
            llm.contains("userland_rt::register_service_boot_class(")
                && llm.contains("Some(\"vision_agent\")")
                && llm.contains("REGISTER_RETRIES"),
            "llm membered claim not on the helper"
        );
        assert!(
            !llm.contains("reg_msg.words[5]")
                && !llm.contains("reg_msg.info.length = 8;"),
            "llm still hand-rolls the scoped frame"
        );
        let vis = read_anchor(VISION);
        assert!(
            vis.contains("userland_rt::register_service_boot_class(")
                && vis.contains("None,")
                && vis.contains("LOOKUP_RETRIES"),
            "vision self-claim not on the helper"
        );
        assert!(
            !vis.contains("reg_msg.words[5]")
                && !vis.contains("reg_msg.info.length = 6;"),
            "vision still hand-rolls the scoped frame"
        );
        // Remaining hand-rolled REGISTER sites stay unscoped.
        for (f, name) in [
            (read_anchor(PM_DOOR), "pm"),
            (read_anchor(VFS), "vfs_server"),
            (read_anchor(BLK), "virtio-blk-driver"),
        ] {
            assert!(
                !f.contains("REGISTER_SCOPE_BOOT_CLASS"),
                "{name} grew a scoped claim outside the helper"
            );
        }
    }

    /// (a3) The registry's decode contract still consumes the wire
    /// shape the helper emits: scope at words[5] for length>=6,
    /// member pair words[6..8] for length>=8 (16-byte LE field),
    /// NAME_TAKEN on duplicates, BAD_REQUEST on malformed member
    /// shapes.
    #[test]
    fn registry_decode_contract_holds() {
        let reg = read_anchor(REGISTRY);
        for needle in [
            "msg.info.length >= 6 && msg.words[5] != 0",
            "msg.info.length >= 8",
            "msg.words[6].to_le_bytes()",
            "msg.words[7].to_le_bytes()",
            "status = 6;",
            "BAD_REQUEST — malformed member name",
            "BAD_REQUEST — member on an unscoped row",
            "BAD_REQUEST — half-declared member",
        ] {
            assert!(reg.contains(needle), "registry decode arm missing: {needle}");
        }
    }

    /// (b) The masked decode matches the producer's pack exactly and
    /// no caller relies on the whole-word compare.
    #[test]
    fn masked_decode_and_producer_pack() {
        let tc = read_anchor(TC);
        let pmr = fn_body(&tc, "fn pm_row_line(");
        assert!(
            pmr.contains("row[1] & 0xFFFF_FFFF")
                && pmr.contains("row[1] >> 32")
                && pmr.contains("SPAWN_STATE_FAULTED")
                && pmr.contains("b\" fault \"")
                && pmr.contains("b\" code=\""),
            "pm_row_line masked decode / FAULTED arm missing"
        );
        let sysinfo = fn_body(&tc, "fn exec_sysinfo(");
        assert!(
            sysinfo.contains("row[1] & 0xFFFF_FFFF")
                && sysinfo.contains("b\" fault=\"")
                && sysinfo.contains("b\"procs=na\\n\""),
            "exec_sysinfo fault census / na preservation missing"
        );
        // No whole-word compare survives anywhere in the toolcall.
        assert!(
            !tc.contains("row[1] =="),
            "a whole-word compare on the packed row word survives"
        );
        // The producer's pack is exactly `state | code<<32` with the
        // code field pre-masked into the low half.
        let pt = read_anchor(PM_PT);
        assert!(
            pt.contains("row.state | (row.exit_status << 32)"),
            "pm row pack drifted"
        );
        assert!(
            pt.contains("exit_status") && pt.matches("& 0xFFFF_FFFF").count() >= 1,
            "pm exit_status low-half mask missing"
        );
        // spawn_wait's row readback carries the same masked decode.
        let urt = read_anchor(URT);
        let sw = fn_body(&urt, "pub fn spawn_wait(");
        assert!(
            sw.contains("row[1] & 0xFFFF_FFFF")
                && sw.contains("row[1] >> 32")
                && sw.contains("spawn_contract::SPAWN_ROW_WORDS")
                && sw.contains("row.get_mut(i)"),
            "spawn_wait masked decode / bounded store drifted"
        );
    }

    /// (c) `call {entry}` at every trampoline; the kernel's seed
    /// alignment pins the SysV math.
    #[test]
    fn call_trampolines_and_kernel_seed() {
        // The macro emits `call {entry}` — no `jmp` survives.
        let urt = read_anchor(URT);
        assert!(
            urt.contains("call {entry}") && !urt.contains("jmp {entry}"),
            "domain_entry_asm trampoline not on `call`"
        );
        // The rdi store precedes the call inside the prologue.
        let store = urt.find("mov qword ptr [rip + {slot}], rdi").unwrap();
        let call = urt.find("call {entry}").unwrap();
        assert!(store < call, "the rdi capture must precede the entry call");
        // The four strong-copy trampolines carry the same `call`.
        for (f, name) in [
            ("vfs_server/src/main.rs", "vfs_server"),
            ("tcg_driver/src/main.rs", "tcg_driver"),
            ("crates/e1000-claim-stub/src/main.rs", "e1000-claim-stub"),
            ("crates/virtio-blk-driver/src/main.rs", "virtio-blk-driver"),
        ] {
            let src = read_anchor(f);
            assert!(
                src.contains("call {entry}") && !src.contains("jmp {entry}"),
                "{name} trampoline not on `call`"
            );
        }
        // Tree-wide: no `jmp {entry}` survives in userland.
        let tree = userland_sources();
        assert!(
            !flat(&tree).contains("jmp{entry}"),
            "a `jmp {{entry}}` trampoline survives in userland"
        );
        // Kernel seeds rsp ≡0 mod16: STACK_TOP is page-aligned and
        // the validate gate enforces `raw_rsp & 0xF == 0`.
        let helpers =
            read_anchor("kernel/src/syscall/helpers.rs");
        assert!(
            helpers.contains("raw_rsp & 0xF"),
            "kernel stack-top alignment gate missing"
        );
        let consumer =
            read_anchor("kernel/src/component/consumer.rs");
        assert!(
            consumer.contains("0x7FFF_FFFF_F000"),
            "STACK_TOP seed moved off the aligned page"
        );
    }

    /// (c-bis) DoorHello::Rebound exposes the reap-and-rebind arm.
    #[test]
    fn rebound_variant_exposed() {
        let urt = read_anchor(URT);
        assert!(
            urt.contains("Rebound,") && urt.contains("return DoorHello::Rebound;"),
            "DoorHello::Rebound variant/reap arm missing"
        );
        // The enum is distinguishable by adopters (PartialEq).
        assert!(
            urt.contains("pub enum DoorHello")
                && urt.contains("DoorHello::Bound"),
            "DoorHello surface drifted"
        );
    }

    /// (d) The re-derived defect pins assert the repaired shape —
    /// the needles are the fixed code's own text, not a weakened
    /// or vacuous restatement. Verified honest on parent 1c5a97d1:
    /// defect_pins FAILED there at F-AURT-1.
    #[test]
    fn defect_pins_assert_repaired_shape() {
        let dp = read_anchor(DEFECT_PINS);
        for needle in [
            "words[5]",
            "row[1] & 0xFFFF_FFFF",
            "SPAWN_STATE_FAULTED",
            "Rebound",
        ] {
            assert!(dp.contains(needle), "defect pin lost {needle:?}");
        }
        // The F-AURT-4 needle set requires the call shape and the
        // absence of jmp.
        let flat_dp = flat(&dp);
        assert!(
            flat_dp.contains("call{entry}"),
            "defect pin no longer requires `call {{entry}}`"
        );
        // The lane is pure-tests: no production file moved.
    }

    /// Nits bound at current truth — n-RURT-1..5.
    #[test]
    fn nits_bound_at_current_truth() {
        let doc = read_anchor(CORR_DOC);
        // n-RURT-1: the report's F-AURT-4 rationale misquotes the
        // audit's `sub rsp, 8` + `call` suggestion as the `sub rsp, 8`
        // + `jmp` shape — the rejected conclusion happens to hold
        // for the real suggestion (double-adjust ≡0) but not the
        // quoted one.
        assert!(
            doc.contains("sub rsp, 8") && doc.contains("jmp"),
            "n-RURT-1 flipped — re-derive the review"
        );
        let audit = read_anchor(AUDIT_DOC);
        assert!(
            audit.contains("sub rsp, 8"),
            "audit doc no longer names the suggested fix shape"
        );
        // n-RURT-2: "all four" wording vs five trampoline sites.
        assert!(
            doc.contains("all four") || doc.contains("four"),
            "n-RURT-2 flipped — the trampoline count wording moved"
        );
        // n-RURT-4: the merge-time duplicate census pair in
        // r_audit_door2 was healed by 14542dba — exactly one
        // post-merge row remains.
        let d2 = read_anchor(DOOR2_CENSUS);
        assert_eq!(
            d2.matches("\"userland_rt/src/lib.rs\", 1317").count(),
            1,
            "the userland_rt census row count in r_audit_door2 drifted"
        );
        // n-RURT-5: the lookup-deposit re-aim needle in r_d3_audit1
        // is a substring of both the old and new shapes — the
        // distinguishing pin lives in the corr file's flat needle.
        let d3 = read_anchor(D3);
        assert!(
            d3.contains("ifout.extra_caps_count>0{returnout.cap_slots[0];}"),
            "n-RURT-5 flipped — the shared-substring needle moved"
        );
        let corr = read_anchor(
            "kernel/tests/r01a-host/src/r_userlandrt_r1_corr.rs",
        );
        assert!(
            flat(&corr).contains("ifout.extra_caps_count>0{returnout.cap_slots[0];}")
                || corr.contains("extra_caps_count > 0"),
            "the distinguishing deposit-arm pin is gone"
        );
    }

    /// Merged-tip census cells — every file the corrective moved
    /// holds its merged truth (live counts, not the central table).
    #[test]
    fn merged_truth_census_cells() {
        for (f, want) in [
            (URT, 1317usize),
            (TC, 3966),
            (LLM, 978), /* Re-aim (merge-w13-guest-oom union): llm_agent/main 976 -> 978 at fused tip */
            (VISION, 150),
            (ASSISTANT, 3519),
        ] {
            assert_eq!(
                read_anchor(f).lines().count(),
                want,
                "{f}: merged-truth LoC drifted"
            );
        }
    }

    /// Lane bookkeeping: MODS/ROWS membership, END decl, ledger row,
    /// review doc, sidecar.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        for needle in ["\"r_rev_urt_r1\"", "\"| rev-userland-rt-r1 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let last_decl = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .map(|l| l.trim())
            .unwrap_or("");
        assert!(
            last_decl == "pub mod r_rev_urt_r1;"
                || successor_admits(last_decl),
            "r_rev_urt_r1 must be the END decl or a successor"
        );
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| rev-userland-rt-r1 |")
                || successor_admits(last),
            "rev-userland-rt-r1 must be the ledger END row"
        );
        let rev = read_anchor(REVIEW);
        for needle in [
            "SOUND",
            "n-RURT-1",
            "n-RURT-2",
            "n-RURT-3",
            "n-RURT-4",
            "n-RURT-5",
            "007d8510",
        ] {
            assert!(rev.contains(needle), "review missing {needle:?}");
        }
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP", "BASE", "BRANCH", "VERDICT", "GATES"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }
}
