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
    const REAIM_COUNT: usize = 4;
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
        let trunc = body
            .find("fs.truncate(id)?")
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

        let first_mutation = trunc.min(create);
        assert!(
            dead_ctr < first_mutation
                && slot_full < first_mutation
                && mint_guard < first_mutation,
            "R-1 regression: an admission check trails a mutation leg"
        );
        assert!(
            first_mutation < open_node && open_node < install,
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
        for (name, from, to, mutation) in [
            ("open", "pub fn open(", "pub fn close(", "fs.truncate(id)?"),
            ("create", "fn create(", "fn mkdir(", "fs.create_file("),
            (
                "duplicate_handle",
                "pub fn duplicate_handle(",
                "pub fn create(",
                "fs.open_node(",
            ),
        ] {
            let body = flat(between(&srv, from, to));
            for check in ["self.next_handle==0", "TooManyOpenFilesGlobal", "checked_add(1)"] {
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
            assert!(
                gate < fs_use,
                "{name}: fs touched before the handle gate"
            );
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
        assert_eq!(count(&ns, "registry.free("), 3, "a fourth registry.free caller appeared");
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
    // R-VFSCORE-R1-1 (minor) — the corrective's census pin is
    // NON-RECURSIVE: it skips directories, so the dead-pin hole it
    // closed at depth 0 survives at depth >=1. These asserts bind the
    // CURRENT blind spot — a recursive census trips them.
    // ---------------------------------------------------------------
    #[test]
    fn f1_declaration_census_is_flat_only() {
        let corr = read_anchor(CORR_PIN);
        let body = flat(between(
            &corr,
            "fn r4_every_pin_file_declared_once()",
            "fn successor_admits_covers_this_lane()",
        ));
        // The census reads the top-level dir and skips directories.
        assert!(
            body.contains("read_dir(&dir)"),
            "census no longer does a flat read_dir"
        );
        assert!(
            body.contains("p.is_dir()"),
            "census lost the is_dir skip — recursion landed? re-bind"
        );
        assert!(
            !body.contains("stack.push") && !body.contains("visit_dirs"),
            "census went recursive — re-aim this pin"
        );

        // And the uncovered tier is non-empty on disk right now.
        let src_dir = repo_root().join("kernel/tests/r01a-host/src");
        let nested = nested_rs_count(&src_dir);
        assert!(
            nested > 0,
            "no nested .rs files — the blind spot is vacuous; re-aim"
        );

        // `#[path]` decls exist too (e.g. queue/support/mod.rs) — a
        // second uncensused declaration mechanism.
        let probe = read_anchor(
            "kernel/tests/r01a-host/src/virtio_tests/queue/vio7a_r2_format_event_debug.rs",
        );
        assert!(
            probe.contains("#[path = \"support/mod.rs\"]"),
            "the #[path] decl mechanism disappeared"
        );
    }

    // ---------------------------------------------------------------
    // R-VFSCORE-R1-2 (note) — mutations still precede the trailing `?`
    // arms in `open`/`create`; side-effect-free refusal is held by
    // dead-fail (saturating_add open_count, freshly-resolved id), not
    // by construction. If `open_node` becomes fallible the R-1 class
    // reopens — this pin binds that justification.
    // ---------------------------------------------------------------
    #[test]
    fn f2_post_mutation_arms_are_dead_fail() {
        let srv = read_anchor(SERVER);
        // In `open`: mutations precede open_node (necessarily — it
        // needs node_id); open_node precedes the get_node/file_size
        // probes; install last.
        let body = flat(between(&srv, "pub fn open(", "pub fn close("));
        let trunc = body.find("fs.truncate(id)?").unwrap();
        let create = body.find("fs.create_file(").unwrap();
        let open_node = body.find("fs.open_node(node_id)?").unwrap();
        let get_node = body
            .rfind("fs.get_node(node_id)?")
            .expect("open lost the post-open get_node probe");
        assert!(trunc.min(create) < open_node && open_node < get_node);
        // In `create`: create_file precedes open_node.
        let cbody = flat(between(&srv, "fn create(", "fn mkdir("));
        assert!(
            cbody.find("fs.create_file(").unwrap() < cbody.find("fs.open_node(node_id)?").unwrap(),
            "create ordering changed"
        );
        // The justification: open_node's count bump is saturating —
        // it can only fail via get_node_mut on a just-resolved id.
        let mock = read_anchor(FS_MOCK);
        let on = flat(between(&mock, "pub fn open_node(", "pub fn close_node("));
        assert!(
            on.contains("saturating_add(1)"),
            "open_node gained a fallible count — R-1 class reopens"
        );
        // And create_file's trailing `add_child` `?` rides on a
        // just-proven dir-room check — same dead-fail shape.
        let cf = flat(between(&mock, "pub fn create_file(", "pub fn remove_node("));
        assert!(
            cf.find("check_dir_has_room(parent_id)?").unwrap()
                < cf.find("add_child(parent_id,id)?").unwrap()
        );
    }

    // ---------------------------------------------------------------
    // R-VFSCORE-R1-3 (note) — the r_u36 resurrection edits weakened
    // two asserts relative to their (never-compiled) text: the re-aim
    // wave floor and the FAMILIES literal member check. Bind the
    // current weakened shapes — a re-tightening trips.
    // ---------------------------------------------------------------
    #[test]
    fn f3_u36_resurrection_weakened_asserts() {
        let u36 = read_anchor(U36_PIN);
        // Floor re-derived to the measured census (126 on disk).
        assert!(
            u36.contains("marked >= 126"),
            "u36 wave floor moved — re-derive this pin"
        );
        assert!(
            !u36.contains("marked >= 140"),
            "the original 140 floor is back"
        );
        // FAMILIES member check admits the `"| U"` umbrella (the
        // corrective's own comment names it).
        assert!(
            u36.contains("umbrella"),
            "u36 umbrella admit gone — literal member restored? re-derive"
        );
        // Measured truth: the umbrella really is required — at least
        // one listed file lacks the literal member.
        let urt = read_anchor("kernel/tests/r01a-host/src/r_urt_rev1.rs");
        assert!(
            !urt.contains("\"| U36 |\",") && urt.contains("\"| U\","),
            "r_urt_rev1 gained the literal member — umbrella admit rebindable"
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
        for entry in
            std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src"))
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
        let (mut files, mut loc, mut unsafe_n, mut asm_n) =
            (0usize, 0usize, 0usize, 0usize);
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
            (246, 148_753, 574, 138),
            "kernel/src recount drifted — this lane moves zero kernel/src bytes"
        );
    }
}
