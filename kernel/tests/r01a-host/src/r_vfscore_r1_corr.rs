//! Lane `a-vfscore-r1-corr` — the corrective closing the four findings
//! filed by `docs/reviews/REVIEW-VFSCORE-1-2026-09-26.md`
//! (`vfscore-rev-1`, REVISE `0c/0M/2m/2n`, merged on
//! `hoplite/parion-f1e092d0`):
//!
//!   * R-1 (minor): `MockFsDriver::open` committed `fs.truncate` /
//!     `fs.create_file` BEFORE the handle-admission checks — a refused
//!     `open(TRUNC|WRITE)` still zeroed the file, a refused
//!     `open(CREATE)` still minted the node. Post-fix invariant pinned:
//!     `next_handle == 0` / slot-exhaustion / `checked_add(1)` all run
//!     before ANY fs mutation; `fs.open_node` still trails them (F-5
//!     ordering preserved). Plus a mock-wide census: every mint site
//!     (`open`/`create`/`duplicate_handle`) is check-then-act, and
//!     every per-handle op validates `BadHandle` before touching `fs`.
//!   * R-2 (minor): teardown free-ordering — `unmount` now frees
//!     BEFORE clearing the visibility cell (a failed free can no
//!     longer leave an allocated-but-invisible MountId), and
//!     `remove_namespace` drains every id best-effort: the propagating
//!     mid-loop `?` is dead, the first error is reported after the
//!     sweep, no tail leak on a committed removal.
//!   * R-3 (nit): `docs/a-vfscore-corr.md` claimed a `set_len` gate —
//!     no such wire op exists. The doc now names `open(TRUNC)`/`write`,
//!     the two ops the RO machinery actually gates; the phantom-op
//!     absence stays pinned.
//!   * R-4 (note→action): `r_mtcore_audit1.rs` sat on disk undeclared —
//!     its pins never compiled. Declaration restored at lib.rs END,
//!     plus the review-mandated census pin: every `*.rs` file in the
//!     pin farm is declared exactly once. The census surfaced a SECOND
//!     instance (`r_u36.rs`, same hole) — also declared.
//!   * lane bookkeeping: `| a-vfscore-r1-corr |` at `## U-ledger` END,
//!     `pub mod r_vfscore_r1_corr;` at lib.rs END, sidecar at the
//!     convention path, `Re-aim (a-vfscore-r1-corr)` marker census,
//!     kernel/src recount (this lane moves zero kernel/src bytes).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    /// `Re-aim (a-vfscore-r1-corr)` markers on disk post-campaign.
    /// Re-derived after the suite settles — see re_aim_admits_marked.
    const REAIM_COUNT: usize = 21; // Re-aim (merge u40): +2 admits at merged tip
    const REPORT_MD: &str = "docs/reviews/REVIEW-VFSCORE-1-2026-09-26.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a_vfscore_r1_corr.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const CORR_MD: &str = "docs/a-vfscore-corr.md";

    const NAMESPACE: &str = "crates/veridian-vfs-core/src/namespace.rs";
    const IPC: &str = "crates/veridian-vfs-core/src/ipc.rs";
    const SERVER: &str = "crates/veridian-vfs-core/src/server.rs";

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
    // R-VFSCORE-REV-1-1 — post-fix: every admission check precedes
    // every fs mutation inside `MockFsDriver::open`. The pre-fix class
    // (truncate/create_file before the slot scan) is pinned dead.
    // ---------------------------------------------------------------
    #[test]
    fn r1_open_admission_precedes_mutation() {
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

        // Post-fix shape: ALL admission checks precede BOTH mutation
        // legs; mutations precede open_node; install last.
        assert!(
            dead_ctr < first_mutation
                && slot_full < first_mutation
                && mint_guard < first_mutation,
            "R-1 regression: an admission check moved after a mutation"
        );
        assert!(
            first_mutation < open_node && open_node < install,
            "F-5 ordering regressed: mutation/open_node/install chain broken"
        );
    }

    // ---------------------------------------------------------------
    // R-1 census — every handle minting site is check-then-act, and
    // every per-handle op validates the handle before touching fs.
    // ---------------------------------------------------------------
    #[test]
    fn r1_mock_census_check_then_act() {
        let srv = read_anchor(SERVER);

        // The three production mint sites share the admission block.
        for (name, from, to, mutation) in [
            (
                "open",
                "pub fn open(",
                "pub fn close(&mut self, handle: DriverHandle",
                "fs.truncate(id)?",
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

        // Every per-handle op resolves `state(handle)`/`slot_idx` (the
        // BadHandle gate) before any `fs.` call.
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
                "{name}: fs touched before the handle gate — commit-before-check"
            );
        }
    }

    // ---------------------------------------------------------------
    // R-VFSCORE-REV-1-2a — post-fix: `unmount` frees the registry id
    // BEFORE clearing the visibility cell (free-then-clear; the
    // allocated-but-invisible window is dead).
    // ---------------------------------------------------------------
    #[test]
    fn r2_unmount_frees_before_clear() {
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
    // R-VFSCORE-REV-1-2b — post-fix: `remove_namespace` drains every
    // owned id best-effort and reports the first error AFTER the
    // sweep. The propagating mid-loop `?` (tail-leak) is pinned dead.
    // ---------------------------------------------------------------
    #[test]
    fn r2_remove_namespace_best_effort_drain() {
        let ns = read_anchor(NAMESPACE);
        let rn = flat(between(&ns, "fn remove_namespace(", "fn find_free_slot"));

        // Committed removal + full iteration of the owned set.
        assert!(
            rn.contains("self.slots[idx].take()"),
            "remove_namespace lost the view take"
        );
        assert!(
            rn.contains("view.visible_mounts.iter().flatten()"),
            "remove_namespace no longer iterates visible_mounts"
        );

        // Best-effort drain: the free call collects, never aborts.
        assert!(
            rn.contains("ifletErr(e)=registry.free(*mount_id)"),
            "remove_namespace free is not best-effort"
        );
        assert!(
            !rn.contains("registry.free(*mount_id)?"),
            "R-2a regression: propagating mid-loop free is back — tail leak"
        );
        assert!(
            rn.contains("letmutfirst_err=None")
                && rn.contains("ifletSome(e)=first_err"),
            "first-error-after-drain discipline gone"
        );
    }

    // ---------------------------------------------------------------
    // R-VFSCORE-REV-1-3 — post-fix: the doc names the real gated ops
    // (`open(TRUNC)` / `write`) and states the phantom op's absence;
    // the wire alphabet stays closed (no SetLen).
    // ---------------------------------------------------------------
    #[test]
    fn r3_doc_names_real_gated_ops() {
        let corr = read_anchor(CORR_MD);

        // The claim is retitled to the ops that actually exist.
        assert!(
            corr.contains("open(TRUNC)"),
            "doc dropped the open(TRUNC) gate claim"
        );
        assert!(
            corr.contains("OpenFileEntry.mount_read_only"),
            "doc dropped the sealed-bit claim"
        );
        // `set_len` may only appear as the correction note — never as a
        // claimed gated op.
        assert!(
            !corr.contains("set_len` through the sealed"),
            "the phantom set_len gate claim is back"
        );
        assert!(
            corr.contains("no `set_len`/`truncate` op"),
            "doc lost the phantom-op correction note"
        );

        // The alphabet stays closed — a real SetLen/Truncate opcode
        // would re-open the drift.
        let flat_ipc = flat(&read_anchor(IPC));
        assert!(
            !flat_ipc.contains("SetLen") && !flat_ipc.contains("Truncate"),
            "a set_len/truncate opcode appeared — re-site the gate"
        );
        // Truncation still rides open(TRUNC), RO-gated at handle_open.
        let srv = read_anchor(SERVER);
        assert!(
            flat(between(&srv, "pub fn handle_open(", "crate::ipc::"))
                .contains("resolution.is_read_only()"),
            "open's TRUNC-carrying RO gate gone"
        );
    }

    // ---------------------------------------------------------------
    // R-VFSCORE-REV-1-4 — post-fix: every pin file on disk is declared
    // exactly once in lib.rs (the review-mandated census); the two
    // recovered files are declared at END.
    // ---------------------------------------------------------------
    #[test]
    fn r4_every_pin_file_declared_once() {
        let lib = read_anchor(LIB_RS);
        let dir = repo_root().join("kernel/tests/r01a-host/src");
        let mut files = 0usize;
        for entry in std::fs::read_dir(&dir).expect("pin dir missing") {
            let p = entry.unwrap().path();
            if p.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            if p.is_dir() {
                continue;
            }
            let stem = p.file_stem().unwrap().to_str().unwrap().to_owned();
            if stem == "lib" {
                continue;
            }
            files += 1;
            let decl = format!("pub mod {stem};");
            // Decl-LINES only — a comment quoting the decl (e.g.
            // "`pub mod r_urt_rev1;` LAST") is not a declaration.
            let decls = lib
                .lines()
                .filter(|l| l.trim_start().starts_with(&decl))
                .count();
            assert_eq!(
                decls,
                1,
                "{stem}.rs is not declared exactly once in lib.rs (dead-pins hole)"
            );
        }
        assert!(files > 100, "census saw {files} files — dir moved?");

        // The two recovered files, explicitly.
        for stem in ["r_mtcore_audit1", "r_u36"] {
            let decl = format!("pub mod {stem};");
            let decls = lib
                .lines()
                .filter(|l| l.trim_start().starts_with(&decl))
                .count();
            assert_eq!(decls, 1, "{stem} not declared exactly once");
        }
    }

    // ---------------------------------------------------------------
    // successor_admits covers this lane's placements (the mechanism
    // old END-pins consult instead of growing `||` chains).
    // ---------------------------------------------------------------
    #[test]
    fn successor_admits_covers_this_lane() {
        assert!(
            crate::successor_admits("pub mod r_vfscore_r1_corr;"),
            "MODS missing r_vfscore_r1_corr"
        );
        assert!(
            crate::successor_admits("| a-vfscore-r1-corr | x"),
            "ROWS missing | a-vfscore-r1-corr |"
        );
        // The recovered mods are admitted too (their own END-pins
        // resolve through the union).
        for m in ["pub mod r_mtcore_audit1;", "pub mod r_u36;"] {
            assert!(
                crate::successor_admits(m),
                "MODS missing {m}"
            );
        }
    }

    // ---------------------------------------------------------------
    // Lane bookkeeping — report, sidecar, ledger END, lib END,
    // re-aim census, kernel/src recount.
    // ---------------------------------------------------------------
    #[test]
    fn lane_bookkeeping_report_sidecar() {
        let rep = read_anchor(REPORT_MD);
        for needle in [
            "vfscore-rev-1",
            "REVISE",
            "0c/0M/2m/2n",
            "R-VFSCORE-REV-1-1",
            "R-VFSCORE-REV-1-2",
            "R-VFSCORE-REV-1-3",
            "R-VFSCORE-REV-1-4",
        ] {
            assert!(rep.contains(needle), "review report missing `{needle}`");
        }

        let side = read_anchor(SIDECAR);
        for needle in [
            "a-vfscore-r1-corr",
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
            last.starts_with("| a-vfscore-r1-corr |") || crate::successor_admits(last),
            "a-vfscore-r1-corr row not at U-ledger END (last: {last:.60})"
        );
        // Own-row cells — rebind to our row if successors landed.
        let last = if !last.starts_with("| a-vfscore-r1-corr |") {
            led.lines()
                .rev()
                .find(|l| l.starts_with("| a-vfscore-r1-corr |"))
                .expect("a-vfscore-r1-corr row gone")
        } else {
            last
        };
        for needle in [
            "a/vfscore-r1-corr",
            "a-vfscore-r1-corr:",
            "REVIEW-VFSCORE-1-2026-09-26.md",
            "r_vfscore_r1_corr.rs",
            "a_vfscore_r1_corr.cmd.txt",
        ] {
            assert!(last.contains(needle), "ledger row missing `{needle}`");
        }
        assert_eq!(
            led.lines()
                .filter(|l| l.starts_with("| a-vfscore-r1-corr |"))
                .count(),
            1,
            "a-vfscore-r1-corr ledger row duplicated"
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
            last.trim() == "pub mod r_vfscore_r1_corr;" || crate::successor_admits(last.trim()),
            "r_vfscore_r1_corr not the last pub mod (last: {last})"
        );
        assert_eq!(
            count(&lib, "pub mod r_vfscore_r1_corr;"),
            1,
            "r_vfscore_r1_corr declared more than once"
        );
    }

    #[test]
    fn re_aim_admits_marked() {
        // Every admit this lane adds carries `/* Re-aim
        // (a-vfscore-r1-corr) */` — count held at the post-suite value.
        let mut total = 0usize;
        for entry in
            std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src"))
                .expect("pin dir missing")
        {
            let p = entry.unwrap().path();
            if p.extension().and_then(|e| e.to_str()) == Some("rs") {
                total += std::fs::read_to_string(&p)
                    .unwrap()
                    .matches("Re-aim (a-vfscore-r1-corr)")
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
            (246, 148_960 /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */, 574, 138),
            "kernel/src recount drifted — this lane moves zero kernel/src bytes"
        );
    }
}
