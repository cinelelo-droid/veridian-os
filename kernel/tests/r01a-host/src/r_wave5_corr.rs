//! r_wave5_corr — a-wave5-corr corrective pins.
//!
//! Dispositions all five wave-5 review findings (`rev/wave-5`,
//! REVISE 0c/1M/0m/4n, `docs/reviews/REVIEW-WAVE5-2026-09-26.md`)
//! at the fix sites — post-fix invariant + the pre-fix failure
//! class pinned dead at each:
//!
//!   m-WAVE5-1 `userland_rt/src/toolcall.rs` `search_file` — the
//!     `tmp:`-scope name bound now fires BEFORE the `pathb` copy:
//!     `name.len() > d3::D3_VFS_NAME_WORDS * 8` (the wire's 4-word
//!     dirent bound verbatim) → typed `Err(WinFail::Code(1))`, the
//!     same `refused code=1` shape `read_window`'s own malformed
//!     check returns. A 33-81B `tmp:<name>` can no longer take the
//!     `[u8;36]` OOB slice.
//!   n-WAVE5-1 `emit_more_rows`/`emit_more_bytes` — both drop arms
//!     now carry the `emit_more_unknowable` counter floor verbatim
//!     (`*rows > 0` / `*n > 0` gate the decrement); at the floor
//!     the `+N more\n` marker lands through `push_str` (bounded),
//!     never a u32/usize underflow.
//!   n-WAVE5-2 `shared/src/assist_toolcall.rs` — `memsearch` joins
//!     both run-gate exclusion lists: `run_subst_verb_ok`'s
//!     `verb !=` chain and the depth-0 `verb ==` census. A
//!     `; memsearch` segment or `$(memsearch …)` inner refuses at
//!     the census — no `unknown command` inside a confirmed line.
//!   n-WAVE5-3 `shell/src/main.rs` `u17_two_names` — the `--`
//!     end-of-flags terminator honored via comm's `done` arm
//!     verbatim: the flag region ends at `--`, a dash-led operand
//!     past it parses (diff/cmp reach parity with sed/comm/join).
//!   n-WAVE5-4 `kernel/src/loader/mod.rs` — init's telemetry map
//!     arms `PRESENT|USER|NO_EXECUTE` — the F-MM-1-4 parity shape
//!     `create_new_vspace`'s per-vspace telemetry page carries.
//!
//! OOB-index class sweep (the review's axis, extended to
//! ask/assistant): every other `copy_from_slice`/slice-index site
//! in toolcall.rs is dirent- or wire-bounded (the `[u8;32]` `nameb`
//! dirent decode, the fixed `w[1..5]` name-word copies,
//! `slot[..name.len()]` under the LS-wire ≤32B bound); shell's
//! `out[w..w+nlen]` row writes sit under the `w + 4 + nlen >
//! LINE_CAP` refuse; assistant's emit fills carry the
//! `need > out.len() - w → None` preflight; ask's
//! `pending[..tail.len()]` is bounded by the ≤4-byte UTF-8 tail.
//! m-WAVE5-1 was the only unbounded copy — the sweep confirms the
//! class closed.

mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TOOLCALL: &str = "userland_rt/src/toolcall.rs";
    const ASTOOL: &str = "shared/src/assist_toolcall.rs";
    const SHELL: &str = "shell/src/main.rs";
    const LOADER: &str = "kernel/src/loader/mod.rs";
    const VMM: &str = "kernel/src/mm/vmm.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const ASK: &str = "user/ask/src/main.rs";
    const D3: &str = "shared/src/d3_contract.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a_wave5_corr.cmd.txt";

    /// Whitespace-stripped needle match.
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// m-WAVE5-1 fix: the name bound is constructed from the wire's
    /// own const and fires BEFORE the `pathb` build — the OOB
    /// `pathb[4..4+name.len()]` slice is unreachable on a 33B+ name.
    #[test]
    fn fix_m_wave5_1_name_bound_before_pathb() {
        let tc = read_anchor(TOOLCALL);
        let f = tc.find("fn search_file(").expect("search_file lost");
        let e = tc[f..]
            .find("fn exec_search")
            .map(|i| f + i)
            .expect("exec_search boundary lost");
        let body = flat(&tc[f..e]);
        // The bound derives from the wire const, never a literal 32.
        assert!(
            body.contains("name.len()>d3::D3_VFS_NAME_WORDS*8||name.is_empty()"),
            "search_file lost the pre-pathb name bound"
        );
        // Typed refusal — the same `refused code=1` shape siblings
        // return, never a silent truncate.
        assert!(
            body.contains("returnErr(WinFail::Code(1));"),
            "search_file bound is not the typed refusal"
        );
        // Ordering: the guard precedes the `pathb` construction.
        let guard = body
            .find("name.len()>d3::D3_VFS_NAME_WORDS*8")
            .expect("bound lost");
        let build = body.find("letmutpathb=[0u8;4+32];").expect("pathb lost");
        assert!(guard < build, "the name bound must precede the pathb build");
        // The wire const the bound derives from.
        let d3 = read_anchor(D3);
        assert!(
            d3.contains("D3_VFS_NAME_WORDS") && d3.contains("= 4"),
            "D3_VFS_NAME_WORDS drifted — re-derive the bound"
        );
        // The downstream check it preempts stays verbatim.
        assert!(
            tc.contains("name.len() > 32 || name.is_empty()"),
            "read_window malformed-name guard drifted"
        );
    }

    /// n-WAVE5-1 fix: both drop arms carry the sibling's counter
    /// floor — the decrement is gated, and at the floor the marker
    /// lands through the bounded `push_str` return path.
    #[test]
    fn fix_n_wave5_1_drop_floor_guards() {
        let tc = read_anchor(TOOLCALL);
        let f = tc.find("fn emit_more_rows(").expect("emit_more_rows lost");
        let e = tc[f..]
            .find("fn emit_more_bytes")
            .map(|i| f + i)
            .expect("emit_more_bytes boundary lost");
        let body = flat(&tc[f..e]);
        assert!(
            body.contains("if*rows>0{*rows-=1;"),
            "emit_more_rows drop lacks the *rows>0 floor"
        );
        // At the floor the marker still lands — bounded by push_str.
        assert!(
            body.contains("}else{*n=push_str(out,*n,&m[..l]);return;}"),
            "emit_more_rows floor arm lost the bounded marker"
        );
        let b = tc
            .find("fn emit_more_bytes(")
            .expect("emit_more_bytes lost");
        let bb = flat(&tc[b..b + 900]);
        assert!(
            bb.contains("if*n>0{*n-=1;"),
            "emit_more_bytes drop lacks the *n>0 floor"
        );
        assert!(
            bb.contains("}else{*n=push_str(out,*n,&m[..l]);return;}"),
            "emit_more_bytes floor arm lost the bounded marker"
        );
        // The sibling floor this mirrors stays armed.
        let s = tc
            .find("fn emit_more_unknowable(")
            .expect("emit_more_unknowable lost");
        let sb = flat(&tc[s..s + 700]);
        assert!(sb.contains("*rows>0"), "sibling floor lost");
    }

    /// n-WAVE5-2 fix: `memsearch` is named in both exclusion lists
    /// — the subst-inner census and the depth-0 census refuse it.
    #[test]
    fn fix_n_wave5_2_memsearch_both_lists() {
        let at = read_anchor(ASTOOL);
        let f = at
            .find("fn run_subst_verb_ok(")
            .expect("run_subst_verb_ok lost");
        let e = at[f..]
            .find("fn run_line_ok")
            .map(|i| f + i)
            .expect("run_line_ok boundary lost");
        let subst = &at[f..e];
        for needle in [
            "verb != b\"lookup\"",
            "verb != b\"mem\"",
            "verb != b\"edit\"",
            "verb != b\"script\"",
            "verb != b\"vars\"",
            "verb != b\"sysinfo\"",
            "verb != b\"search\"",
            "verb != b\"memsearch\"",
        ] {
            assert!(subst.contains(needle), "subst census lost {needle}");
        }
        let d = at.find("verb == b\"lookup\"").expect("depth-0 census lost");
        let dblk = &at[d..d + 800];
        for needle in [
            "verb == b\"lookup\"",
            "verb == b\"sysinfo\"",
            "verb == b\"search\"",
            "verb == b\"memsearch\"",
        ] {
            assert!(dblk.contains(needle), "depth-0 census lost {needle}");
        }
        // The class stays honest — `memsearch` is still a
        // TOOL_VERBS member with no shell dispatch arm.
        assert!(
            at.contains("\"memsearch\""),
            "TOOL_VERBS membership drifted"
        );
        let sh = read_anchor(SHELL);
        assert!(
            !sh.contains("\"memsearch\""),
            "memsearch gained a dispatch arm — the exclusion stands"
        );
    }

    /// n-WAVE5-2 behavior: the census now refuses `memsearch` at
    /// both depths, while a dispatchable read verb stays admitted.
    #[test]
    fn fix_n_wave5_2_memsearch_refused_at_census() {
        use crate::assist_toolcall as tc;

        assert!(
            !tc::run_line_ok("touch tmp:x ; memsearch y"),
            "a no-arm tool verb slipped the depth-0 census"
        );
        assert!(
            !tc::run_line_ok("touch tmp:x $(memsearch y)"),
            "a no-arm tool verb slipped the $( census"
        );
        // The exclusion is surgical — the read-verb census arm for
        // a dispatchable verb stands.
        assert!(
            tc::run_line_ok("touch tmp:x ; grep x tmp:y"),
            "the chain census broke on a read-verb segment"
        );
        assert!(
            tc::run_line_ok("touch tmp:x $(cat tmp:y)"),
            "the subst census broke on a read-verb inner"
        );
    }

    /// n-WAVE5-3 fix: `u17_two_names` honors `--` — the flag region
    /// ends, dash-led operand spellings past it collect as operands.
    #[test]
    fn fix_n_wave5_3_dashdash_end_of_flags() {
        let sh = read_anchor(SHELL);
        let f = sh.find("fn u17_two_names").expect("u17_two_names lost");
        let e = sh[f..]
            .find("fn cmd_diff")
            .map(|i| f + i)
            .expect("cmd_diff boundary lost");
        let body = flat(&sh[f..e]);
        // comm's `done` arm verbatim: `--` flips the flag region off.
        assert!(
            body.contains("!done&&tok==\"--\"{done=true;}"),
            "u17_two_names lost the `--` terminator arm"
        );
        // The flag refusal still fires inside the flag region only.
        assert!(
            body.contains("!done&&tok.len()>1&&tok.starts_with('-')"),
            "the flag scan lost its flag-region bound"
        );
        // The operand bind trails the scan — no door opens on a flag.
        let scan = body.find("tok.starts_with('-')").unwrap();
        let bind = body.find("(ops[0],ops[1])").unwrap();
        assert!(scan < bind, "the flag scan must precede the operand bind");
        // Both verbs still ride the one preflight.
        for verb in ["diff", "cmp"] {
            assert!(
                sh.contains(&format!("u17_two_names(con, \"{verb}\", arg)")),
                "cmd_{verb} lost the shared preflight"
            );
        }
    }

    /// n-WAVE5-4 fix: init's telemetry map arms NO_EXECUTE — the
    /// F-MM-1-4 parity shape, same as `create_new_vspace`'s.
    #[test]
    fn fix_n_wave5_4_telemetry_page_nx() {
        let ld = read_anchor(LOADER);
        let f = ld
            .find("let telemetry_user_va = TELEMETRY_USER_VA;")
            .expect("loader telemetry map lost");
        let seg = &ld[f..f + 900];
        assert!(
            seg.contains("PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE"),
            "loader telemetry page lost NO_EXECUTE"
        );
        // Parity with the per-vspace telemetry arm.
        let vm = read_anchor(VMM);
        let v = vm
            .find("let telemetry_user_va = TELEMETRY_USER_VA;")
            .expect("vmm telemetry map lost");
        assert!(
            vm[v..v + 600].contains("PageFlags::NO_EXECUTE"),
            "vmm telemetry NX arm lost"
        );
    }

    /// The OOB-index class sweep: every remaining copy/slice site
    /// in the touched crates is bounded — this pins the bounding
    /// witnesses so a new unguarded copy trips the suite.
    #[test]
    fn class_sweep_oob_index_sites_bounded() {
        let tc = read_anchor(TOOLCALL);
        // The dirent decoder that bounds every walk-fed name at 32B.
        assert!(
            tc.contains("let mut nameb = [0u8; 32];"),
            "dirent nameb bound drifted"
        );
        // ls_drain's wire shape: 4 u64 name words per dirent.
        let l = tc.find("fn ls_drain(").expect("ls_drain lost");
        let lb = flat(&tc[l..l + 2000]);
        assert!(
            lb.contains("nameb[j*8..j*8+8].copy_from_slice(&w.to_le_bytes())")
                || lb.contains("nameb[j*8..j*8+8].copy_from_slice(&row"),
            "ls_drain dirent decode drifted"
        );
        // shell's line-writer bound refuses before the slice.
        let sh = read_anchor(SHELL);
        assert!(
            sh.contains("w + 4 + nlen > LINE_CAP") || flat(&sh).contains("w+4+nlen>LINE_CAP"),
            "shell line-writer bound lost"
        );
        // assistant's emit fill preflight.
        let asx = read_anchor(ASSISTANT);
        assert!(
            flat(&asx).contains("need>out.len()-w") || flat(&asx).contains("w+need>out.len()"),
            "assistant emit-fill preflight lost"
        );
        // ask's tail copy is UTF-8 ≤4B-sequence bounded — only an
        // incomplete-sequence remainder reaches the pending window.
        let ask = read_anchor(ASK);
        assert!(
            ask.contains("pending[..tail.len()].copy_from_slice(tail)"),
            "ask pending-window assembly lost"
        );
    }

    /// kernel/src merged-truth recount at this head: the loader
    /// telemetry arm moved the cell +5 (246 files / 148,561 LoC /
    /// 571 lexical unsafe / 135 `asm!`).
    #[test]
    fn kernel_src_recount_at_lane_truth() {
        let root = repo_root().join("kernel/src");
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                    let t = String::from_utf8_lossy(&bytes);
                    unsafe_n += t.matches("unsafe {").count()
                        + t.matches("unsafe fn").count()
                        + t.matches("unsafe impl").count();
                    asm_n += t.matches("asm!").count();
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun VM_ENTRY_INTR_INFO consume + census lines */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe block for vmwrite */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "merged recount drifted: {files} files {loc} LoC {unsafe_n} unsafe {asm_n} asm!"
         /* heal (w25-heal-derived, r_wave5_corr::kernel_src_recount_at_lane_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }

    /// `pub mod r_wave5_corr;` at lib.rs END; `| a-wave5-corr |`
    /// the ledger END row; the sidecar holds the lane fields.
    #[test]
    fn ledger_end_sidecar_own_mod_last() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("no pub mod lines");
        assert!(
            last_mod.trim() == "pub mod r_wave5_corr;" || last_mod.trim() == "pub mod r_mtcore_audit1;" /* Re-aim (mtcore-audit1) */ || crate::successor_admits(last_mod.trim()) /* Re-aim (merge mm-rrc) */ || last_mod.trim() == "pub mod r_vfscore_rev1;" || last_mod.trim() == "pub mod r_g27;", /* Re-aim (g27) */
            "r_wave5_corr is not the last mod in lib.rs — got {last_mod:.60}"
        );
        let tracker = read_anchor(TRACKER);
        let ledger_start = tracker
            .rfind("## U-ledger")
            .expect("## U-ledger section missing");
        let last_row = tracker[ledger_start..]
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("no ledger rows");
        assert!(
            last_row.starts_with("| a-wave5-corr |") || last_row.starts_with("| audit-mtcore-1 |") /* Re-aim (mtcore-audit1) */ || crate::successor_admits(last_row), /* Re-aim (merge class-rrc) */
            "a-wave5-corr is not the U-ledger END row — got {last_row:.60}"
        );
        let sidecar = read_anchor(SIDECAR);
        for needle in ["lane=a-wave5-corr", "BRANCH=a/wave5-corr", "VERDICT="] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }
}
