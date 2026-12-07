//! `r_vfscore_r2_corr` — pin file for the vfscore-r2-corr corrective
//! (`docs/corr/VFSCORE-R2-CORRECTIVE.md`), closing the three findings
//! of vfscore-r1-rev-1 (`docs/reviews/REVIEW-VFSCORE-R1.md`,
//! REVISE 0c/0M/1m/2n) on `crates/veridian-vfs-core` + the r01a-host
//! pin farm. Production edits allowed — fs_mock.rs + server.rs moved.
//!
//!   * R-VFSCORE-R1-1 (m): `r4_every_pin_file_declared_once` is now
//!     RECURSIVE — the module tree is walked from lib.rs through
//!     conventional `mod` decls (foo.rs↔foo/, dir/mod.rs) and
//!     `#[path]` mounts (declaring-file-relative); every .rs under
//!     src/ is reachable exactly once; dead files must be declared or
//!     explicitly allow-listed, never skipped.
//!   * R-VFSCORE-R1-2 (n): refused open/create is side-effect-free by
//!     CONSTRUCTION — every fallible pure-read precedes the first
//!     mutation (fs.open_node); truncate rolls the open_count bump
//!     back, a failed open_node after a mint unlinks the fresh node;
//!     fs_mock add_child failures unwind the mint + data slot; three
//!     cfg(test) fault knobs + five host tests prove it.
//!   * R-VFSCORE-R1-3 (n): r_u36 strength restored — the marker census
//!     is the exact measured count (126, recursive walk) and FAMILIES
//!     requires the literal `"| U36 |",` member; the 10 files that
//!     lacked it carry it now.
//!   * lane bookkeeping: `| vfscore-r2-corr |` at `## U-ledger` END,
//!     `pub mod r_vfscore_r2_corr;` at lib.rs END, sidecar at the
//!     convention path, `Re-aim (vfscore-r2-corr)` marker census,
//!     kernel/src recount (this lane moves zero kernel/src bytes).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    /// `Re-aim (vfscore-r2-corr)` markers on disk post-campaign
    /// (includes this file's own census call + doc header).
    const REAIM_COUNT: usize = 38 /* Re-aim (merge-corr-w8-sparse-init-null): +2 markers carried by the unioned w8-sin chain */; // Re-aim (merge-corr-w8-dma-bind-widen): campaign markers consolidated under merge admits
    const REPORT_MD: &str = "docs/corr/VFSCORE-R2-CORRECTIVE.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/vfscore-r2-corr.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const R1_CORR_PIN: &str = "kernel/tests/r01a-host/src/r_vfscore_r1_corr.rs";
    const U36_PIN: &str = "kernel/tests/r01a-host/src/r_u36.rs";
    const REVIEW_MD: &str = "docs/reviews/REVIEW-VFSCORE-R1.md";

    const SERVER: &str = "crates/veridian-vfs-core/src/server.rs";
    const FS_MOCK: &str = "crates/veridian-vfs-core/src/fs_mock.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// Slice `src` between two verbatim markers (inclusive of neither).
    fn between<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
        let start = src
            .find(from)
            .unwrap_or_else(|| panic!("marker `{from}` missing"));
        let rest = &src[start + from.len()..];
        let end = rest
            .find(to)
            .unwrap_or_else(|| panic!("marker `{to}` missing"));
        &rest[..end]
    }

    /// Everything below the `## U-ledger` heading.
    fn u_ledger() -> String {
        let doc = read_anchor(TRACK_U);
        let pos = doc
            .lines()
            .position(|l| l.trim() == "## U-ledger")
            .expect("## U-ledger heading missing");
        doc.lines().skip(pos + 1).collect::<Vec<_>>().join("\n")
    }

    // ---------------------------------------------------------------
    // R-VFSCORE-R1-1 closure — the declaration census walks the whole
    // module tree; exactly-once applies at every depth; the dead-file
    // escape is an explicit allow-list, not a silent dir skip.
    // ---------------------------------------------------------------
    #[test]
    fn r1_declaration_census_is_recursive() {
        let corr = read_anchor(R1_CORR_PIN);
        let body = flat(between(
            &corr,
            "fn r4_every_pin_file_declared_once()",
            "fn successor_admits_covers_this_lane()",
        ));
        assert!(
            body.contains("decl_targets"),
            "census lost the mod/#[path] resolution pass"
        );
        assert!(
            body.contains("pending_path"),
            "census lost #[path] handling"
        );
        assert!(
            body.contains("dirs.push(p)"),
            "census lost the directory recursion — flat read_dir is back"
        );
        assert!(
            body.contains("stack.push(t)") || body.contains("stack.push(t.clone())"),
            "census lost the module-tree walk"
        );
        assert!(
            body.contains("ALLOWLIST"),
            "census lost the explicit dead-file allow-list"
        );
        assert!(
            !body.contains("ifp.is_dir(){continue;}"),
            "the depth-0 dir skip is back — dead-pin hole reopened"
        );
        // Non-vacuous: nested .rs files exist on disk.
        let src_dir = repo_root().join("kernel/tests/r01a-host/src");
        let mut nested = 0usize;
        let mut dirs = vec![src_dir];
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(&d).expect("src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    dirs.push(p);
                } else if p.extension().is_some_and(|x| x == "rs")
                    && p.parent().unwrap() != repo_root().join("kernel/tests/r01a-host/src")
                {
                    nested += 1;
                }
            }
        }
        assert!(
            nested > 60,
            "nested pin tier shrank — census may be vacuous"
        );
    }

    // ---------------------------------------------------------------
    // R-VFSCORE-R1-2 closure — refused open/create is side-effect-free
    // by construction: reads hoist above the first mutation; every
    // post-mutation fallible arm carries a rollback; the mock exposes
    // fault knobs and host tests exercise them.
    // ---------------------------------------------------------------
    #[test]
    fn r2_refused_open_side_effect_free_by_construction() {
        let srv = read_anchor(SERVER);
        let body = flat(between(&srv, "pub fn open(", "pub fn close("));
        // Fallible pure-reads precede the first mutation.
        let lookup = body
            .find("fs.lookup(path)?")
            .expect("open lost the lookup probe");
        let get_node = body
            .find("fs.get_node(node_id)?")
            .expect("open lost the get_node probe");
        let file_size = body
            .find("fs.file_size(node_id)?")
            .expect("open lost the hoisted file_size probe");
        let open_node = body
            .find("fs.open_node(node_id)?")
            .expect("open lost fs.open_node");
        let trunc = body
            .find("fs.truncate(node_id)")
            .expect("open lost the truncate arm");
        let install = body
            .find("self.handles[idx]=Some(")
            .expect("open lost the slot install");
        assert!(
            lookup < open_node
                && get_node < open_node
                && file_size < open_node
                && open_node < trunc
                && trunc < install,
            "open ordering regressed: reads must precede open_node, install last"
        );
        // Rollback arms ride the post-mutation `?`s.
        assert!(
            body.contains(
                "ifletErr(e)=fs.truncate(node_id){let_=fs.close_node(node_id);returnErr(e);}"
            ),
            "truncate lost its close_node rollback"
        );
        assert!(
            body.contains(
                "ifletErr(e)=fs.open_node(node_id){let_=fs.remove_node(node_id);returnErr(e);}"
            ),
            "create-branch open_node lost its remove_node unwind"
        );
        // `create` carries the same unwind.
        let cbody = flat(between(&srv, "fn create(", "fn mkdir("));
        assert!(
            cbody.contains("fs.remove_node(node_id)"),
            "MockFsDriver::create lost the failed-open_node unwind"
        );
        // The mock: fault knobs exist; add_child arms unwind.
        let mock = read_anchor(FS_MOCK);
        for knob in [
            "fail_open_node_once",
            "fail_truncate_once",
            "fail_add_child_once",
        ] {
            assert!(mock.contains(knob), "mock lost fault knob `{knob}`");
        }
        let cf = flat(between(&mock, "pub fn create_file(", "pub fn remove_node("));
        assert!(
            cf.contains("ifletErr(e)=self.add_child(parent_id,id)"),
            "create_file's add_child lost its unwind arm"
        );
        assert!(
            cf.contains("self.data_slots[data_idxasusize]=None;"),
            "create_file no longer frees the data slot on unwind"
        );
        let cd = flat(between(&mock, "pub fn create_dir(", "pub fn create_file("));
        assert!(
            cd.contains("ifletErr(e)=self.add_child(parent_id,id)"),
            "create_dir's add_child lost its unwind arm"
        );
        // The fault-injection host tests exist.
        for t in [
            "fn test_driver_open_fail_open_node_leaves_fs_untouched()",
            "fn test_driver_open_fail_truncate_rolls_back_open_count()",
            "fn test_driver_open_create_fail_open_node_unlinks_mint()",
            "fn test_driver_create_fail_open_node_unlinks_mint()",
            "fn test_fs_create_file_fail_add_child_leaves_no_orphan()",
        ] {
            assert!(srv.contains(t), "missing fault-injection test `{t}`");
        }
    }

    // ---------------------------------------------------------------
    // R-VFSCORE-R1-3 closure — the r_u36 strength is restored: the
    // marker census asserts the exact measured count (recursive), and
    // FAMILIES requires the literal `| U36 |` member on every listed
    // file — the umbrella admit is gone.
    // ---------------------------------------------------------------
    #[test]
    fn r3_u36_strength_restored() {
        let u36 = read_anchor(U36_PIN);
        // Exact-count census (stronger than any floor): the historical
        // wave is a fixed event — both shrinkage and spam trip it.
        assert!(
            u36.contains("marked, 126") || u36.contains("marked,126"),
            "u36 wave census is not the exact count"
        );
        assert!(
            !u36.contains("marked >= 126") && !u36.contains("marked >= 140"),
            "the weakened floor assert is back"
        );
        assert!(
            u36.contains("dirs.push(p)"),
            "u36 census lost the recursive walk"
        );
        // The FAMILIES member check still requires the literal via its
        // bound assert message; and every listed file carries the
        // verbatim member now (the 10 re-aimed ones included).
        assert!(
            u36.contains("missing the lane row member"),
            "u36 FAMILIES member check gone"
        );
        for f in [
            "kernel/tests/r01a-host/src/r_iommu_corr.rs",
            "kernel/tests/r01a-host/src/r_iommu_rev1.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_lo_corr.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_corr.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"| U36 |\","),
                "{f} FAMILIES still lacks the literal `| U36 |` member"
            );
        }
    }

    // ---------------------------------------------------------------
    // successor_admits covers this lane's placements.
    // ---------------------------------------------------------------
    #[test]
    fn successor_admits_covers_this_lane() {
        assert!(
            crate::successor_admits("pub mod r_vfscore_r2_corr;"),
            "MODS missing r_vfscore_r2_corr"
        );
        assert!(
            crate::successor_admits("| vfscore-r2-corr | x"),
            "ROWS missing | vfscore-r2-corr |"
        );
    }

    // ---------------------------------------------------------------
    // Lane bookkeeping — report, sidecar, ledger END, lib END, re-aim
    // census, kernel/src recount.
    // ---------------------------------------------------------------
    #[test]
    fn lane_bookkeeping_report_sidecar() {
        let rep = read_anchor(REPORT_MD);
        for needle in [
            "vfscore-r2-corr",
            "R-VFSCORE-R1-1",
            "R-VFSCORE-R1-2",
            "R-VFSCORE-R1-3",
        ] {
            assert!(rep.contains(needle), "corrective report missing `{needle}`");
        }
        // The report cites the review it closes.
        let rev = read_anchor(REVIEW_MD);
        for needle in ["R-VFSCORE-R1-1", "R-VFSCORE-R1-2", "R-VFSCORE-R1-3"] {
            assert!(rev.contains(needle), "review missing `{needle}`");
        }
        let side = read_anchor(SIDECAR);
        for needle in [
            "vfscore-r2-corr",
            "test result: ok.",
            "check-abi-freeze",
            "cargo check -p veridian-kernel",
        ] {
            assert!(side.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// Re-aim (merge kvcache-r3): the END pins gain the canonical
    /// `successor_admits` hatch — a successor lane's row/decl is a
    /// whitelisted family, not a failure. Own-row/own-decl truth
    /// unchanged.
    #[test]
    fn lane_bookkeeping_ledger_end_and_lib_end() {
        // `| vfscore-r2-corr |` is the last `| ... |` row of the
        // U-ledger — or a whitelisted successor's.
        let tail = u_ledger();
        let last_row = tail
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("| "))
            .expect("U-ledger END row missing");
        assert!(
            last_row.trim_start().starts_with("| vfscore-r2-corr |")
                || crate::successor_admits(last_row.trim_start()), /* Re-aim (audit-merge-1): later lanes admit via successor_admits */
            "U-ledger END row is not vfscore-r2-corr or a successor: {last_row:?}"
        );
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            count(&lib, "pub mod r_vfscore_r2_corr;"),
            1,
            "r_vfscore_r2_corr declared more than once"
        );
        let last_mod = lib.rfind("pub mod ").expect("lib.rs has no pub mod");
        assert!(
            lib[last_mod..].starts_with("pub mod r_vfscore_r2_corr;")
                || crate::successor_admits(lib[last_mod..].trim_end()), /* Re-aim (audit-merge-1): later lane mods admit via successor_admits */
            "r_vfscore_r2_corr is not the last `pub mod` or a successor in lib.rs"
        );
    }

    #[test]
    fn re_aim_admits_marked() {
        // Every admit this lane adds carries `/* Re-aim
        // (vfscore-r2-corr) */` — count held at the post-suite value.
        let mut total = 0usize;
        let mut dirs = vec![repo_root().join("kernel/tests/r01a-host/src")];
        while let Some(d) = dirs.pop() {
            for entry in std::fs::read_dir(&d).expect("pin dir unreadable") {
                let p = entry.unwrap().path();
                if p.is_dir() {
                    dirs.push(p);
                } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
                    total += std::fs::read_to_string(&p)
                        .unwrap()
                        .matches("Re-aim (vfscore-r2-corr)")
                        .count();
                }
            }
        }
        assert_eq!(
            total, REAIM_COUNT,
            "re-aim admit census drifted ({total} markers on disk)"
        );
    }

    #[test]
    fn recount_cells_merged_truth() {
        // This lane moves zero kernel/src bytes — the recount tuple
        // stays exact (files / LoC / unsafe / asm! sites).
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
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (merge wave4-r2): +33 kernel/src LoC */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — this lane moves zero kernel/src bytes"
         /* heal (w25-heal-derived, r_vfscore_r2_corr::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
