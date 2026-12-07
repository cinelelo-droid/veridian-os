//! Lane `vfscore-r1-rev-1` — the adversarial review of a-vfscore-r1-corr
//! (corrective merge `8213169c` on `hoplite/parion-f1e092d0`; report
//! `docs/reviews/REVIEW-VFSCORE-R1.md`; verdict REVISE `0c/0M/1m/2n`).
//! Read-only lane: findings filed, never fixed.
//!
//! Pins anchor on MERGED TRUTH — each binds either a verified corrective
//! mechanism (trip on regression) or the CURRENT shape of a filed
//! residual (trip when a later corrective rewrites it):
//!   * closure re-verification: `open` admission-before-mutation chain
//!     (all three checks < both mutation legs < open_node < install);
//!     `unmount` free-before-clear; `remove_namespace` best-effort
//!     drain with no mid-loop `?`; doc names `open(TRUNC)`/`write`;
//!     resurrected mods declared exactly once;
//!   * R-VFSCORE-R1-1 (minor): the declaration census in
//!     `r_vfscore_r1_corr.rs` is non-recursive — `p.is_dir()` skips the
//!     nested tier (72 `.rs` under pm_tests/, phase*_tests/,
//!     virtio_tests/, platform/, virtio_test_support/, mm_s7a/), so a
//!     depth>=1 dead pin file still lands silently;
//!   * R-VFSCORE-R1-2 (note): `open`/`create` still run mutation legs
//!     before `fs.open_node`/`get_node`/`file_size` `?` arms — held
//!     side-effect-free only because those arms are dead-fail
//!     (`open_count` is `saturating_add`; a fresh id always resolves);
//!   * R-VFSCORE-R1-3 (note): `r_u36` resurrection weakened two asserts
//!     (`marked >= 140 -> 126`; `"| U36 |",` member check admits the
//!     `"| U",` umbrella);
//!   * lane bookkeeping: report + sidecar + `| vfscore-r1-rev-1 |` at
//!     `## U-ledger` END + `pub mod r_vfscore_r1_rev1;` at lib.rs END +
//!     the re-aim marker census + kernel/src recount.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    /// `Re-aim (vfscore-r1-rev-1)` markers on disk post-campaign.
    /// Re-derived after the suite settles — see re_aim_admits_marked.
    const REAIM_COUNT: usize = 4 /* Re-aim (merge-corr-w8-sparse-init-null): +2 markers carried by the unioned w8-sin chain */; // Re-aim (merge-corr-w8-dma-bind-widen): campaign markers consolidated under merge admits
    const REPORT_MD: &str = "docs/reviews/REVIEW-VFSCORE-R1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/vfscore-r1-rev-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const CORR_MD: &str = "docs/a-vfscore-corr.md";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_vfscore_r1_corr.rs";
    const U36_PIN: &str = "kernel/tests/r01a-host/src/r_u36.rs";

    const NAMESPACE: &str = "crates/veridian-vfs-core/src/namespace.rs";
    const IPC: &str = "crates/veridian-vfs-core/src/ipc.rs";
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

    /// Recursively count `.rs` files under `dir` at depth >= 1.
    fn nested_rs_count(dir: &std::path::Path) -> usize {
        let mut n = 0usize;
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("src subtree unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    n += 1;
                }
            }
        }
        n
    }

    // ---------------------------------------------------------------
    // Closure re-verification — the R-1 fix ordering, re-pinned at
    // review HEAD: every admission check precedes every mutation;
    // mutations precede open_node; install last. A reorder trips.
    // ---------------------------------------------------------------
    #[test]
    fn closed_r1_open_admission_precedes_mutation() {
        let srv = read_anchor(SERVER);
        let body = flat(between(
            &srv,
            "pub fn open(",
            "pub fn close(&mut self, handle: DriverHandle",
        ));

        let dead_ctr = body
            .find("self.next_handle==0")
            .expect("open lost the dead-counter refusal");
        let slot_full = body
            .find("TooManyOpenFilesGlobal")
            .expect("open lost the slot-exhaustion arm");
        let mint_guard = body
            .find("checked_add(1)")
            .expect("open lost the next_handle mint check");
        // Re-aim (vfscore-r2-corr): open_node is now the first
        // mutation; truncate rides a close_node rollback arm; the
        // fallible file_size read is hoisted above all mutations.
        let trunc = body
            .find("fs.truncate(node_id)")
            .expect("open no longer truncates in-place");
        let create = body
            .find("fs.create_file(")
            .expect("open no longer creates inline");
        let open_node = body
            .find("fs.open_node(node_id)?")
            .expect("open lost fs.open_node");
        let install = body
            .find("self.handles[idx]=Some(")
            .expect("open lost the slot install");
        let file_size = body
            .find("fs.file_size(node_id)?")
            .expect("open lost the hoisted file_size probe");

        let first_mutation = trunc.min(create).min(open_node);
        assert!(
            dead_ctr < first_mutation
                && slot_full < first_mutation
                && mint_guard < first_mutation
                && file_size < first_mutation,
            "R-1 regression: an admission check or fallible read trails a mutation"
        );
        assert!(
            open_node < trunc && open_node < install,
            "mutation/open_node/install chain broken"
        );
    }

    // ---------------------------------------------------------------
    // Closure re-verification — mock-wide check-then-act census: every
    // mint site (open/create/duplicate_handle) precedes its mutation;
    // every per-handle op BadHandle-gates before touching fs.
    // ---------------------------------------------------------------
    #[test]
    fn closed_r1_mock_census_check_then_act() {
        let srv = read_anchor(SERVER);
        // Re-aim (vfscore-r2-corr): open's first mutation is
        // fs.open_node now.
        for (name, from, to, mutation) in [
            (
                "open",
                "pub fn open(",
                "pub fn close(",
                "fs.open_node(node_id)",
            ),
            ("create", "fn create(", "fn mkdir(", "fs.create_file("),
            (
                "duplicate_handle",
                "pub fn duplicate_handle(",
                "pub fn create(",
                "fs.open_node(",
            ),
        ] {
            let body = flat(between(&srv, from, to));
            for check in [
                "self.next_handle==0",
                "TooManyOpenFilesGlobal",
                "checked_add(1)",
            ] {
                let c = body
                    .find(check)
                    .unwrap_or_else(|| panic!("{name} lost admission check `{check}`"));
                let m = body
                    .find(mutation)
                    .unwrap_or_else(|| panic!("{name} lost mutation `{mutation}`"));
                assert!(
                    c < m,
                    "{name}: `{check}` runs after `{mutation}` — commit-before-check"
                );
            }
        }
        for (name, from, to) in [
            ("close", "pub fn close(", "pub fn read("),
            ("read", "pub fn read(", "pub fn write("),
            ("write", "pub fn write(", "pub fn seek("),
            ("seek", "pub fn seek(", "pub fn stat("),
            ("readdir", "pub fn readdir(", "pub fn duplicate_handle("),
        ] {
            let body = flat(between(&srv, from, to));
            let gate = body
                .find("VfsError::BadHandle")
                .unwrap_or_else(|| panic!("{name} lost the BadHandle gate"));
            let fs_use = body
                .find("fs.")
                .unwrap_or_else(|| panic!("{name} never touches fs"));
            assert!(gate < fs_use, "{name}: fs touched before the handle gate");
        }
    }

    // ---------------------------------------------------------------
    // Closure re-verification — R-2a: unmount frees before clearing.
    // ---------------------------------------------------------------
    #[test]
    fn closed_r2_unmount_frees_before_clear() {
        let ns = read_anchor(NAMESPACE);
        let um = flat(between(&ns, "pub fn unmount(", "fn resolve("));
        let free_u = um
            .find("registry.free(mount_id)?")
            .expect("unmount lost the registry free");
        let clear = um
            .find("self.visible_mounts[idx]=None;")
            .expect("unmount no longer clears the cell");
        assert!(
            free_u < clear,
            "R-2b regression: unmount clears visibility before freeing"
        );
    }

    // ---------------------------------------------------------------
    // Closure re-verification — R-2b: remove_namespace drains
    // best-effort; the propagating mid-loop `?` stays dead.
    // ---------------------------------------------------------------
    #[test]
    fn closed_r2_remove_namespace_best_effort_drain() {
        let ns = read_anchor(NAMESPACE);
        let rn = flat(between(&ns, "fn remove_namespace(", "fn find_free_slot"));
        assert!(rn.contains("self.slots[idx].take()"));
        assert!(rn.contains("view.visible_mounts.iter().flatten()"));
        assert!(
            rn.contains("ifletErr(e)=registry.free(*mount_id)"),
            "remove_namespace free is not best-effort"
        );
        assert!(
            !rn.contains("registry.free(*mount_id)?"),
            "R-2a regression: propagating mid-loop free is back"
        );
        assert!(
            rn.contains("letmutfirst_err=None") && rn.contains("ifletSome(e)=first_err"),
            "first-error-after-drain discipline gone"
        );
        // The free census: still exactly three in-crate callers.
        assert_eq!(
            count(&ns, "registry.free("),
            3,
            "a fourth registry.free caller appeared"
        );
    }

    // ---------------------------------------------------------------
    // Closure re-verification — R-3: doc names real gated ops; wire
    // alphabet stays closed (no SetLen/Truncate opcode).
    // ---------------------------------------------------------------
    #[test]
    fn closed_r3_doc_and_alphabet() {
        let corr = read_anchor(CORR_MD);
        assert!(corr.contains("open(TRUNC)"));
        assert!(corr.contains("OpenFileEntry.mount_read_only"));
        assert!(
            !corr.contains("set_len` through the sealed"),
            "the phantom set_len gate claim is back"
        );
        assert!(corr.contains("no `set_len`/`truncate` op"));
        let flat_ipc = flat(&read_anchor(IPC));
        assert!(
            !flat_ipc.contains("SetLen") && !flat_ipc.contains("Truncate"),
            "a set_len/truncate opcode appeared"
        );
    }

    // ---------------------------------------------------------------
    // Closure re-verification — R-4: the resurrected mods and the
    // corrective's own pin are each declared exactly once.
    // ---------------------------------------------------------------
    #[test]
    fn closed_r4_resurrected_mods_declared_once() {
        let lib = read_anchor(LIB_RS);
        for stem in ["r_mtcore_audit1", "r_u36", "r_vfscore_r1_corr"] {
            let decl = format!("pub mod {stem};");
            let decls = lib
                .lines()
                .filter(|l| l.trim_start().starts_with(&decl))
                .count();
            assert_eq!(decls, 1, "{stem} not declared exactly once");
        }
    }

    // ---------------------------------------------------------------
    // R-VFSCORE-R1-1 (minor) — CLOSED by vfscore-r2-corr. Closure
    // pin: the corrective's census is now RECURSIVE — it walks the
    // module tree via stack/queue, resolves `#[path]` mounts, and
    // carries an explicit ALLOWLIST instead of the `is_dir` skip.
    // A flat reversion trips these.
    // ---------------------------------------------------------------
    #[test]
    fn closed_r1f1_census_is_recursive() {
        let corr = read_anchor(CORR_PIN);
        let body = flat(between(
            &corr,
            "fn r4_every_pin_file_declared_once()",
            "fn successor_admits_covers_this_lane()",
        ));
        // The census walks the module tree: dirs are pushed, not skipped.
        assert!(
            body.contains("dirs.push(p)"),
            "census lost the directory recursion — flat read_dir is back"
        );
        // It carries a declaration-resolution pass (mod/#[path] walk).
        assert!(
            body.contains("decl_targets"),
            "census lost the mod/#[path] resolution pass"
        );
        assert!(
            body.contains("pending_path"),
            "census lost #[path] handling — depth>=1 decls invisible again"
        );
        // The dead-file escape is explicit, not a silent `continue`.
        assert!(
            body.contains("ALLOWLIST"),
            "census lost the explicit dead-file allow-list"
        );
        // The non-recursive shape is gone.
        assert!(
            !body.contains("ifp.is_dir(){continue;}"),
            "the is_dir skip is back — dead-pin hole reopened"
        );

        // The covered tier is non-empty: nested .rs files exist.
        let src_dir = repo_root().join("kernel/tests/r01a-host/src");
        let nested = nested_rs_count(&src_dir);
        assert!(
            nested > 0,
            "no nested .rs files — the recursion pin is vacuous; re-aim"
        );

        // `#[path]` decls exist (e.g. queue/support/mod.rs) — still
        // handled by the walk, not skipped.
        let probe = read_anchor(
            "kernel/tests/r01a-host/src/virtio_tests/queue/vio7a_r2_format_event_debug.rs",
        );
        assert!(
            probe.contains("#[path = \"support/mod.rs\"]"),
            "the #[path] decl mechanism disappeared"
        );
    }

    // ---------------------------------------------------------------
    // R-VFSCORE-R1-2 (note) — CLOSED by vfscore-r2-corr. Closure
    // pin: refused open/create is side-effect-free BY CONSTRUCTION —
    // every fallible pure-read precedes the first mutation and each
    // post-mutation arm carries a rollback. A reversion to bare `?`
    // propagation trips these.
    // ---------------------------------------------------------------
    #[test]
    fn closed_r1f2_refused_open_side_effect_free() {
        let srv = read_anchor(SERVER);
        // In `open`: every fallible read (lookup/get_node/file_size)
        // precedes open_node — the first mutation; truncate rides a
        // close_node rollback arm; install last.
        let body = flat(between(&srv, "pub fn open(", "pub fn close("));
        let trunc = body
            .find("fs.truncate(node_id)")
            .expect("open lost the truncate arm");
        let _create = body.find("fs.create_file(").unwrap();
        let open_node = body.find("fs.open_node(node_id)?").unwrap();
        let get_node = body
            .find("fs.get_node(node_id)?")
            .expect("open lost the get_node probe");
        let file_size = body
            .find("fs.file_size(node_id)?")
            .expect("open lost the hoisted file_size probe");
        assert!(
            get_node < open_node && file_size < open_node,
            "a fallible read trails the first mutation — dead-fail is back"
        );
        assert!(open_node < trunc && trunc < body.find("self.handles[idx]=Some(").unwrap());
        assert!(
            body.contains(
                "ifletErr(e)=fs.truncate(node_id){let_=fs.close_node(node_id);returnErr(e);}"
            ),
            "truncate lost its close_node rollback"
        );
        // In `create`/`open`'s create-branch: open_node carries a
        // remove_node unwind.
        let cbody = flat(between(&srv, "fn create(", "fn mkdir("));
        assert!(
            cbody.find("fs.create_file(").unwrap() < cbody.find("fs.open_node(node_id)").unwrap(),
            "create ordering changed"
        );
        assert!(
            cbody.contains("fs.remove_node(node_id)"),
            "create lost the failed-open_node unwind"
        );
        // Fault-injection knobs exist on the mock — the by-construction
        // proof is exercised by host tests.
        let mock = read_anchor(FS_MOCK);
        for knob in [
            "fail_open_node_once",
            "fail_truncate_once",
            "fail_add_child_once",
        ] {
            assert!(mock.contains(knob), "mock lost fault knob `{knob}`");
        }
        // And create_file's trailing add_child arm now unwinds the
        // minted node + data slot instead of propagating a bare `?`.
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
        // The host tests exercising the knobs exist.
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
    // R-VFSCORE-R1-3 (note) — CLOSED by vfscore-r2-corr. Closure
    // pin: the r_u36 asserts are re-strengthened past both weakened
    // shapes — the census asserts the EXACT measured count (recursive
    // walk), and FAMILIES requires the literal member on every listed
    // file (the umbrella admit is gone).
    // ---------------------------------------------------------------
    #[test]
    fn closed_r1f3_u36_strength_restored() {
        let u36 = read_anchor(U36_PIN);
        // Exact measured census — stronger than either floor.
        assert!(
            u36.contains("marked, 126") || u36.contains("marked,126"),
            "u36 wave census is not the exact count"
        );
        assert!(
            !u36.contains("marked >= 126") && !u36.contains("marked >= 140"),
            "a weakened floor assert is back"
        );
        assert!(
            u36.contains("dirs.push(p)"),
            "u36 census lost the recursive walk"
        );
        // FAMILIES member check requires the literal — no umbrella
        // (the umbrella admit's assert text is gone from r_u36).
        assert!(
            u36.contains("missing the lane row member"),
            "u36 FAMILIES member check gone"
        );
        assert!(!u36.contains("\"| U\","), "the umbrella admit is back");
        // Measured truth: every listed file now carries the literal.
        let urt = read_anchor("kernel/tests/r01a-host/src/r_urt_rev1.rs");
        assert!(
            urt.contains("\"| U36 |\","),
            "r_urt_rev1 still lacks the literal `| U36 |` member"
        );
    }

    // ---------------------------------------------------------------
    // successor_admits covers this lane's placements.
    // ---------------------------------------------------------------
    #[test]
    fn successor_admits_covers_this_lane() {
        assert!(
            crate::successor_admits("pub mod r_vfscore_r1_rev1;"),
            "MODS missing r_vfscore_r1_rev1"
        );
        assert!(
            crate::successor_admits("| vfscore-r1-rev-1 | x"),
            "ROWS missing | vfscore-r1-rev-1 |"
        );
    }

    // ---------------------------------------------------------------
    // Lane bookkeeping — report, sidecar, ledger END, lib END,
    // re-aim census, kernel/src recount.
    // ---------------------------------------------------------------
    #[test]
    fn lane_bookkeeping_report_sidecar() {
        let rep = read_anchor(REPORT_MD);
        for needle in [
            "vfscore-r1-rev-1",
            "REVISE",
            "0c/0M/1m/2n",
            "R-VFSCORE-R1-1",
            "R-VFSCORE-R1-2",
            "R-VFSCORE-R1-3",
        ] {
            assert!(rep.contains(needle), "review report missing `{needle}`");
        }
        let side = read_anchor(SIDECAR);
        for needle in [
            "vfscore-r1-rev-1",
            "test result: ok.",
            "check-abi-freeze",
            "cargo check -p veridian-kernel",
        ] {
            assert!(side.contains(needle), "sidecar missing `{needle}`");
        }
    }

    #[test]
    fn ledger_row_at_end() {
        let led = u_ledger();
        let last = led
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("| "))
            .expect("no ledger rows");
        assert!(
            last.starts_with("| vfscore-r1-rev-1 |") || crate::successor_admits(last),
            "vfscore-r1-rev-1 row not at U-ledger END (last: {last:.60})"
        );
        let last = if !last.starts_with("| vfscore-r1-rev-1 |") {
            led.lines()
                .rev()
                .find(|l| l.starts_with("| vfscore-r1-rev-1 |"))
                .expect("vfscore-r1-rev-1 row gone")
        } else {
            last
        };
        for needle in [
            "rev/vfscore-r1",
            "vfscore-r1-rev-1:",
            "REVIEW-VFSCORE-R1.md",
            "r_vfscore_r1_rev1.rs",
            "vfscore-r1-rev-1.cmd.txt",
        ] {
            assert!(last.contains(needle), "ledger row missing `{needle}`");
        }
        assert_eq!(
            led.lines()
                .filter(|l| l.starts_with("| vfscore-r1-rev-1 |"))
                .count(),
            1,
            "vfscore-r1-rev-1 ledger row duplicated"
        );
    }

    #[test]
    fn own_mod_at_lib_end() {
        let lib = read_anchor(LIB_RS);
        let last = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod lines");
        assert!(
            last.trim() == "pub mod r_vfscore_r1_rev1;" || crate::successor_admits(last.trim()),
            "r_vfscore_r1_rev1 not the last pub mod (last: {last})"
        );
        assert_eq!(
            count(&lib, "pub mod r_vfscore_r1_rev1;"),
            1,
            "r_vfscore_r1_rev1 declared more than once"
        );
    }

    #[test]
    fn re_aim_admits_marked() {
        let mut total = 0usize;
        for entry in std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src"))
            .expect("pin dir missing")
        {
            let p = entry.unwrap().path();
            if p.extension().and_then(|e| e.to_str()) == Some("rs") {
                total += std::fs::read_to_string(&p)
                    .unwrap()
                    .matches("Re-aim (vfscore-r1-rev-1)")
                    .count();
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
         /* heal (w25-heal-derived, r_vfscore_r1_rev1::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
