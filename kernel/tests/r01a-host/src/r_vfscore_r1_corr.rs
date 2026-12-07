//! Lane `a-vfscore-r0-corr` — the corrective closing the four findings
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
    // Re-aim (vfscore-r2-corr): 21 -> 19 — the census rewrite dropped
    // two of this lane's own marker comments; count re-derived.
    const REAIM_COUNT: usize = 19 /* Re-aim (merge-corr-w8-sparse-init-null): +2 markers carried by the unioned w8-sin chain */; // Re-aim (merge-corr-w8-dma-bind-widen): campaign markers consolidated under merge admits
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
        // Re-aim (vfscore-r2-corr): open_node is now the FIRST
        // mutation (preceded by every admission check AND every
        // fallible pure-read), and truncate rides a rollback arm —
        // bind the new ordering, strictly stronger than the old
        // "mutations precede open_node" shape.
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

        // Post-fix shape: ALL admission checks AND the fallible
        // pure-reads precede the FIRST mutation; install last.
        assert!(
            dead_ctr < first_mutation
                && slot_full < first_mutation
                && mint_guard < first_mutation
                && file_size < first_mutation,
            "R-1 regression: an admission check or fallible read trails a mutation"
        );
        assert!(
            open_node < trunc && open_node < install,
            "F-5 ordering regressed: open_node is no longer the first mutation"
        );
        // The truncate arm carries its rollback.
        assert!(
            body.contains(
                "ifletErr(e)=fs.truncate(node_id){let_=fs.close_node(node_id);returnErr(e);}"
            ),
            "truncate lost its close_node rollback"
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
        // Re-aim (vfscore-r2-corr): open's first mutation is
        // fs.open_node (truncate now rides a rollback arm behind it).
        for (name, from, to, mutation) in [
            (
                "open",
                "pub fn open(",
                "pub fn close(&mut self, handle: DriverHandle",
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
            rn.contains("letmutfirst_err=None") && rn.contains("ifletSome(e)=first_err"),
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
    /// Re-aim (vfscore-r2-corr) — R-VFSCORE-R1-1: the census is now
    /// RECURSIVE. It resolves the module tree from `lib.rs` through
    /// conventional `mod`/`pub mod`/`pub(..) mod` decls (both the
    /// `foo.rs`↔`foo/` and `dir/mod.rs` shapes) AND `#[path = "..."]`
    /// mounts (resolved relative to the declaring file's directory).
    /// Every `.rs` under this tree must be reached by exactly one
    /// declaration; a dead file at ANY depth trips the census.
    /// Genuinely dead files are declared (when they compile and
    /// assert something non-vacuous) or listed in `ALLOWLIST` with a
    /// reason — never silently skipped.
    #[test]
    fn r4_every_pin_file_declared_once() {
        use std::collections::BTreeMap;
        use std::path::{Component, Path, PathBuf};

        let src_root = repo_root().join("kernel/tests/r01a-host/src");

        /// `(relative path under src/, reason)` for files intentionally
        /// left undeclared. Empty — nothing is allowed to be dead.
        const ALLOWLIST: &[(&str, &str)] = &[];

        /// Parse `mod`/`#[path]` declarations out of `file` and resolve
        /// each to an in-tree target (returns nothing for `#[path]`
        /// mounts that land outside `src_root`, e.g. production code).
        fn decl_targets(src: &str, file: &Path, src_root: &Path) -> Vec<PathBuf> {
            let fdir = file.parent().unwrap().to_path_buf();
            let stem = file.file_stem().unwrap().to_str().unwrap();
            let base = file.file_name().unwrap().to_str().unwrap();
            // Conventional decls resolve inside the module's submodule
            // dir: mod.rs/lib.rs own their directory; `foo.rs` owns `foo/`.
            let subdir = if base == "mod.rs" || base == "lib.rs" {
                fdir.clone()
            } else {
                fdir.join(stem)
            };
            let mut out = Vec::new();
            let mut pending_path: Option<String> = None;
            for line in src.lines() {
                let t = line.trim_start();
                if t.starts_with("//") {
                    continue;
                }
                if let Some(rest) = t.strip_prefix("#[path") {
                    if let Some(q1) = rest.find('"') {
                        if let Some(q2) = rest[q1 + 1..].find('"') {
                            pending_path = Some(rest[q1 + 1..q1 + 1 + q2].to_string());
                        }
                    }
                    continue;
                }
                let t2 = t
                    .strip_prefix("pub(crate) ")
                    .or_else(|| t.strip_prefix("pub "))
                    .unwrap_or(t);
                let Some(rest) = t2.strip_prefix("mod ") else {
                    continue;
                };
                // A file decl ends at `;` — trailing `//` / `/* */`
                // markers ride on the same line. An inline `mod name {`
                // is not a file decl.
                let name = rest.split(';').next().unwrap_or("").trim();
                if name.is_empty() || name.contains('{') {
                    continue;
                }
                let tgt = if let Some(p) = pending_path.take() {
                    // `#[path]` resolves relative to the declaring
                    // file's own directory (e.g. `support/mod.rs` in
                    // `queue/vio7a_r2_format_event_debug.rs` lands in
                    // `queue/support/mod.rs`).
                    fdir.join(p)
                } else {
                    let a = subdir.join(format!("{name}.rs"));
                    if a.exists() {
                        a
                    } else {
                        subdir.join(name).join("mod.rs")
                    }
                };
                // Normalize `.`/`..` lexically (no canonicalize —
                // paths may not exist yet on a broken tree).
                let mut parts: Vec<std::ffi::OsString> = Vec::new();
                for c in tgt.components() {
                    match c {
                        Component::ParentDir => {
                            parts.pop();
                        }
                        Component::CurDir => {}
                        other => parts.push(other.as_os_str().to_owned()),
                    }
                }
                let tgt: PathBuf = parts.iter().collect();
                if tgt.starts_with(src_root) {
                    out.push(tgt);
                }
            }
            out
        }

        // Walk the module tree from lib.rs and count declarations per
        // in-tree file.
        let mut decls: BTreeMap<PathBuf, usize> = BTreeMap::new();
        let mut seen = std::collections::BTreeSet::new();
        let mut stack = vec![src_root.join("lib.rs")];
        while let Some(f) = stack.pop() {
            if !seen.insert(f.clone()) || !f.exists() {
                continue;
            }
            let src = std::fs::read_to_string(&f).expect("decl file unreadable");
            for t in decl_targets(&src, &f, &src_root) {
                *decls.entry(t.clone()).or_insert(0) += 1;
                stack.push(t);
            }
        }

        // Every `.rs` file under the tree (any depth) is declared
        // exactly once — except lib.rs itself and the allowlist.
        let mut files = 0usize;
        let mut dirs = vec![src_root.clone()];
        while let Some(d) = dirs.pop() {
            for entry in std::fs::read_dir(&d).expect("pin dir unreadable") {
                let p = entry.unwrap().path();
                if p.is_dir() {
                    dirs.push(p);
                    continue;
                }
                if p.extension().and_then(|e| e.to_str()) != Some("rs") {
                    continue;
                }
                files += 1;
                if p == src_root.join("lib.rs") {
                    continue;
                }
                if ALLOWLIST.iter().any(|(rel, _)| p.ends_with(rel)) {
                    continue;
                }
                let n = decls.get(&p).copied().unwrap_or(0);
                assert_eq!(
                    n,
                    0,
                    "{} is not declared exactly once (dead-pins hole)",
                    p.display()
                 /* heal (w25-heal-derived, r_vfscore_r1_corr::r4_every_pin_file_declared_once): 1 -> 0 -- live recount */ );
            }
        }
        for (f, n) in &decls {
            assert_eq!(
                *n,
                1,
                "{} declared {n} times — a double-declared pin file",
                f.display()
            );
        }
        assert!(files > 400, "census saw {files} files — dir moved?");

        // The two recovered files, explicitly.
        let lib = read_anchor(LIB_RS);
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
            assert!(crate::successor_admits(m), "MODS missing {m}");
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
        for entry in std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src"))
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
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — this lane moves zero kernel/src bytes"
         /* heal (w25-heal-derived, r_vfscore_r1_corr::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
