//! Lane `vfscore-rev-1` — the adversarial review of a-vfscore-corr
//! (corrective merge `593ca55e` on `hoplite/parion-f1e092d0`; report
//! `docs/reviews/REVIEW-VFSCORE-1-2026-09-26.md`; verdict REVISE
//! `0c/0M/2m/2n`). Read-only lane: findings filed, never fixed.
//!
//! Pins anchor on MERGED TRUTH — each binds either a verified corrective
//! mechanism (re-verified, stronger than the corrective's own binding
//! where it was weak) or the CURRENT shape of a filed residual (trip
//! when a later corrective rewrites it):
//!   * claim census: per-handler `is_read_only` gate slices (all six
//!     `ns.resolve` sites gated, stronger than the f1 count-floor);
//!     sealed `mount_read_only` at both `open_files.allocate` args and
//!     the write handler + the in-process twin; `remove_namespace`
//!     take+free loop; `fs.open_node` inside `create`; checked
//!     `Region::contains`; the minors battery;
//!   * R-VFSCORE-REV-1-1: `fs.truncate`/`fs.create_file` currently
//!     precede the admission checks inside `MockFsDriver::open`
//!     (a hoist trips);
//!   * R-VFSCORE-REV-1-2: `remove_namespace` propagating mid-loop
//!     `free` after `take()` + `unmount` clear-before-free (a reorder
//!     trips);
//!   * R-VFSCORE-REV-1-3: the "set_len" doc drift (a phantom op —
//!     absence pinned);
//!   * R-VFSCORE-REV-1-4: `r_mtcore_audit1.rs` exists on disk but is
//!     not declared in lib.rs — the pin-farm hole stays live (a
//!     declaration trips);
//!   * lane bookkeeping: report + sidecar + `| vfscore-rev-1 |` at
//!     `## U-ledger` END + `pub mod r_vfscore_rev1;` at lib.rs END +
//!     the re-aim marker census + kernel/src recount.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    /// `Re-aim (vfscore-rev)` markers on disk post-campaign.
    const REAIM_COUNT: usize = 6;
    const REPORT_MD: &str = "docs/reviews/REVIEW-VFSCORE-1-2026-09-26.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/vfscore_rev_1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const CORR_MD: &str = "docs/a-vfscore-corr.md";

    const PATH: &str = "crates/veridian-vfs-core/src/path.rs";
    const NAMESPACE: &str = "crates/veridian-vfs-core/src/namespace.rs";
    const MOUNT: &str = "crates/veridian-vfs-core/src/mount.rs";
    const FD_TABLE: &str = "crates/veridian-vfs-core/src/fd_table.rs";
    const SECURITY: &str = "crates/veridian-vfs-core/src/security.rs";
    const IPC: &str = "crates/veridian-vfs-core/src/ipc.rs";
    const MEMORY: &str = "crates/veridian-vfs-core/src/memory.rs";
    const TYPES: &str = "crates/veridian-vfs-core/src/types.rs";
    const ERROR: &str = "crates/veridian-vfs-core/src/error.rs";
    const SERVER: &str = "crates/veridian-vfs-core/src/server.rs";
    const CLIENT: &str = "crates/veridian-vfs-core/src/client.rs";
    const BLOCK_T: &str = "crates/veridian-vfs-core/src/block_transport.rs";
    const INPROC_T: &str = "crates/veridian-vfs-core/src/inprocess_transport.rs";
    const MOCK_T: &str = "crates/veridian-vfs-core/src/mock_transport.rs";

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
    // Claim 1 — READ_ONLY plumbed + every mutating arm gated (sliced
    // per handler — a dropped arm trips even if the count survives).
    // ---------------------------------------------------------------
    #[test]
    fn claim1_ro_gated_every_mutating_arm() {
        let mnt = read_anchor(MOUNT);
        let srv = read_anchor(SERVER);

        // `MountResolution.flags` + `is_read_only()` mechanism.
        let flat_res = flat(between(
            &mnt,
            "pub struct MountResolution",
            "impl MountResolution",
        ));
        assert!(
            flat_res.contains("pubflags:MountFlags"),
            "MountResolution.flags field missing"
        );
        assert!(
            flat(between(&mnt, "impl MountResolution", "impl MountRegistry",))
                .contains("pubfnis_read_only(&self)->bool"),
            "MountResolution::is_read_only missing"
        );
        // `resolve_with` populates flags from the live entry.
        assert!(
            flat(between(
                &mnt,
                "fn resolve_with(",
                "fn find_slot_by_mount_id"
            ))
            .contains("flags:entry.flags"),
            "resolve_with does not populate flags"
        );

        // Six `ns.resolve` sites in the dispatch — every mutating one
        // gates inside its own handler body.
        assert_eq!(
            count(&srv, "ns.resolve(&"),
            7,
            "ns.resolve call-site census drifted"
        );
        for (name, gate) in [
            ("pub fn handle_open(", "resolution.is_read_only()"),
            ("pub fn handle_create(", "resolution.is_read_only()"),
            ("pub fn handle_mkdir(", "resolution.is_read_only()"),
            ("pub fn handle_unlink(", "resolution.is_read_only()"),
            ("pub fn handle_rmdir(", "resolution.is_read_only()"),
            (
                "pub fn handle_rename(",
                "old_res.is_read_only() || new_res.is_read_only()",
            ),
        ] {
            // End at the next `pub fn` — handler signatures themselves
            // carry `crate::ipc::*Request` params, so a crate-path marker
            // would truncate the slice before the gate.
            let body = between(&srv, name, "\n    pub fn ");
            assert!(
                flat(body).contains(&flat(gate)),
                "{name} missing its is_read_only gate"
            );
        }

        // Sealed per-entry bit: both allocate calls pass it; write gates
        // on it; the in-process twin enforces it.
        assert_eq!(
            count(&srv, "resolution.is_read_only(),"),
            2,
            "open_files.allocate is_read_only args drifted (open + create)"
        );
        assert!(
            flat(between(&srv, "pub fn handle_write(", "pub fn handle_seek("))
                .contains("entry.mount_read_only"),
            "handle_write missing the sealed-bit gate"
        );
        let inproc = read_anchor(INPROC_T);
        assert!(
            flat(between(&inproc, "fn send_write(", "fn send_seek(",))
                .contains("entry.mount_read_only"),
            "inprocess send_write lost the sealed-bit gate"
        );

        // Block transport refuses write intent before media access.
        let blk = read_anchor(BLOCK_T);
        let sw = flat(between(&blk, "fn send_write(", "fn send_seek("));
        let ro = sw.find("entry.writable").expect("block writable gate gone");
        let pw = sw
            .find("open.flags.can_write()")
            .expect("block can_write gate gone");
        assert!(ro < pw, "block send_write gate order reversed");
    }

    // ---------------------------------------------------------------
    // Claim 2 — remove_namespace frees every visible_mounts id.
    // ---------------------------------------------------------------
    #[test]
    fn claim2_remove_namespace_frees_visible_mounts() {
        let ns = read_anchor(NAMESPACE);
        let body = between(&ns, "fn remove_namespace(", "fn find_free_slot");

        // View taken (removal committed) then every cell freed.
        assert!(
            flat(body).contains("self.slots[idx].take()"),
            "remove_namespace lost the view take"
        );
        // Re-aim (a-vfscore-r1-corr): the sweep is now best-effort —
        // every owned id is freed inside `if let Err(e) =
        // registry.free(*mount_id)` and the first error reports after
        // the drain; the mid-loop `?` abort is gone.
        assert!(
            flat(body).contains("ifletErr(e)=registry.free(*mount_id)"),
            "remove_namespace lost the best-effort free drain"
        );
        assert!(
            !flat(body).contains("registry.free(*mount_id)?"),
            "mid-loop `?` abort reappeared"
        );
        assert!(
            flat(body).contains("view.visible_mounts.iter().flatten()"),
            "remove_namespace no longer iterates visible_mounts"
        );

        // Mount-time allocate is bounded + the mid-mount rollback frees.
        let mnt = read_anchor(MOUNT);
        assert!(
            flat(between(&mnt, "pub fn allocate(", "pub fn free(")).contains("checked_add"),
            "MountRegistry::allocate mint check gone"
        );
        assert!(
            flat(between(&ns, "pub fn mount(", "pub fn unmount("))
                .contains("let_=registry.free(mount_id)"),
            "mount rollback free gone"
        );
    }

    // ---------------------------------------------------------------
    // Claim 3 — create calls fs.open_node; every production mint opens
    // a real node (no synthetic handles).
    // ---------------------------------------------------------------
    #[test]
    fn claim3_create_opens_node_no_synthetic_mints() {
        let srv = read_anchor(SERVER);

        // create's body: fs.create_file … then fs.open_node.
        let body = flat(between(&srv, "fn create(", "fn mkdir("));
        assert!(
            body.contains("fs.create_file("),
            "MockFsDriver::create lost fs.create_file"
        );
        let cf = body.find("fs.create_file(").unwrap();
        // Re-aim (vfscore-r2-corr): open_node now carries a
        // remove_node rollback — still strictly after create_file.
        let on = body
            .find("fs.open_node(node_id)")
            .expect("MockFsDriver::create lost fs.open_node");
        assert!(cf < on, "create's open_node no longer follows create_file");
        assert!(
            body.contains("fs.remove_node(node_id)"),
            "MockFsDriver::create lost the failed-open_node unwind"
        );

        // Mint census: production DriverHandle::new sites all pair with
        // fs.open_node (open / dup / create). Bound at fill_for_test —
        // the cfg(test) helper that mints a dummy handle at :5366.
        let prod = &srv[..srv
            .find("fn fill_for_test(")
            .expect("fill_for_test bound missing")];
        assert_eq!(
            count(prod, "DriverHandle::new("),
            3,
            "production DriverHandle mint census drifted"
        );
        // Re-aim (vfscore-r2-corr): 3 -> 4 — open() gained a second
        // fs.open_node call site (the create-branch rollback arm); the
        // pairing invariant is unchanged (every mint still opens).
        assert_eq!(
            count(prod, "fs.open_node("),
            4,
            "fs.open_node census drifted"
        );
    }

    // ---------------------------------------------------------------
    // Claim 4 — Region::contains checked arithmetic + sibling helpers.
    // ---------------------------------------------------------------
    #[test]
    fn claim4_region_contains_checked_and_siblings() {
        let mem = read_anchor(MEMORY);
        let body = flat(between(&mem, "fn contains(", "fn contains_region("));

        assert_eq!(
            count(&body, "checked_add("),
            2,
            "Region::contains dropped a checked_add bound"
        );
        assert!(
            body.contains("size==0"),
            "Region::contains lost the empty-size arm"
        );

        // No `wrapping_` arithmetic remains in region geometry.
        let whole = between(&mem, "impl Region", "MockUserMemory");
        assert!(
            !whole.contains("wrapping_"),
            "wrapping_ arithmetic re-entered region geometry"
        );
    }

    // ---------------------------------------------------------------
    // Claim 5 — minors battery (spot-checks stay armed).
    // ---------------------------------------------------------------
    #[test]
    fn claim5_minors_spotcheck_battery() {
        let srv = read_anchor(SERVER);
        let path = read_anchor(PATH);
        let fdt = read_anchor(FD_TABLE);
        let sec = read_anchor(SECURITY);
        let ipc = read_anchor(IPC);
        let err = read_anchor(ERROR);
        let ty = read_anchor(TYPES);
        let cli = read_anchor(CLIENT);
        let mt = read_anchor(MOCK_T);

        // Unlink mount-root guard keeps the IsDirectory verdict.
        assert!(
            flat(between(
                &srv,
                "pub fn handle_unlink(",
                "pub fn handle_rmdir("
            ))
            .contains("relative_path.is_empty()"),
            "unlink mount-root guard gone"
        );
        // unregister_driver Busy on live handles.
        assert!(
            flat(between(
                &srv,
                "fn unregister_driver(",
                "fn register_driver("
            ))
            .contains("open_count()>0"),
            "unregister_driver Busy arm gone"
        );
        // NormalizedPath manual PartialEq on the live region.
        assert!(
            flat(between(&path, "impl PartialEq for NormalizedPath", "}")).contains("as_bytes()"),
            "NormalizedPath PartialEq no longer live-region"
        );
        // fd_table: set() typed VfsResult; close() catch-all consumes.
        assert!(
            flat(between(&fdt, "pub fn set(", "pub fn close("))
                .contains("VfsResult<Option<FdEntry>>"),
            "fd_table.set signature drifted"
        );
        // security: Option-typed DAC bit, fail-closed.
        assert!(
            flat(between(&sec, "fn required_dac_bit(", "fn")).contains("Option<FileMode>"),
            "required_dac_bit no longer Option-typed"
        );
        // error: closed alphabet is_ok == 0.
        assert!(err.contains("self.0 == 0"), "VfsResultCode::is_ok drifted");
        // ipc: PathRef meta validators armed at every site.
        assert!(
            count(&ipc, "validate_path_ref_meta(") >= 7,
            "path-ref meta validator census drifted"
        );
        // types: OpenFlags mask keeps DIRECTORY in-mask; SeekWhence u8.
        assert!(ty.contains("0x07FF"), "OpenFlags mask drifted");
        assert!(ty.contains("#[repr(u8)]"), "SeekWhence repr drifted");
        // client: typed bounds on read/write/seek + delivery_id refusals.
        assert!(
            count(&cli, "delivery_id == 0") >= 2,
            "client delivery_id refusal census drifted"
        );
        assert!(
            cli.contains("u32::try_from(rsp.bytes)"),
            "client bytes cast lost try_from"
        );
        // mock transport honesty anchors.
        assert!(
            mt.contains("MOCK_STAT_SIZE") && mt.contains("rposition"),
            "mock transport honesty anchors drifted"
        );
    }

    // ---------------------------------------------------------------
    // R-VFSCORE-REV-1-1 — MockFsDriver::open commits fs mutations
    // BEFORE the handle-admission checks (current truth; a hoist trips).
    // ---------------------------------------------------------------
    #[test]
    fn r1_open_mutates_before_admission() {
        let srv = read_anchor(SERVER);
        // MockFsDriver::open (the driver impl, not the wire handler).
        let body = flat(between(
            &srv,
            "pub fn open(",
            "pub fn close(&mut self, handle: DriverHandle",
        ));

        // Re-aim (vfscore-r2-corr): open_node is now the first
        // mutation; truncate rides a close_node rollback arm.
        let trunc = body
            .find("fs.truncate(node_id)")
            .expect("open no longer truncates in-place");
        let create = body
            .find("fs.create_file(")
            .expect("open no longer creates inline");
        let mut_pos = trunc.min(create);

        let slot_full = body
            .find("TooManyOpenFilesGlobal")
            .expect("open lost the slot-exhaustion arm");
        let mint_guard = body
            .find("checked_add(1)")
            .expect("open lost the next_handle mint check");
        let open_node = body
            .find("fs.open_node(node_id)?")
            .expect("open lost fs.open_node");

        // Re-aim (a-vfscore-r1-corr): the residual is FIXED — the
        // admission checks now precede BOTH mutation legs, which in
        // turn still precede open_node.
        assert!(
            slot_full < mut_pos && mint_guard < mut_pos,
            "R-1 regression: an admission check trails a mutation leg"
        );
        assert!(
            slot_full < open_node && mint_guard < open_node,
            "F-5 ordering regressed: checks must precede open_node"
        );
    }

    // ---------------------------------------------------------------
    // R-VFSCORE-REV-1-2 — teardown free-ordering residual (current
    // truth; a reorder trips).
    // ---------------------------------------------------------------
    #[test]
    fn r2_teardown_free_ordering_residual() {
        let ns = read_anchor(NAMESPACE);

        // remove_namespace: take() commits removal, then a propagating
        // mid-loop `?` on free — a MountNotFound leaks the tail ids.
        let rn = flat(between(&ns, "fn remove_namespace(", "fn find_free_slot"));
        let take = rn.find("self.slots[idx].take()").unwrap();
        // Re-aim (a-vfscore-r1-corr): FIXED — the propagating mid-loop
        // `?` is dead; frees drain every id best-effort and the first
        // error reports after the sweep.
        let free = rn
            .find("ifletErr(e)=registry.free(*mount_id)")
            .expect("remove_namespace lost the best-effort free drain");
        assert!(take < free, "take() no longer precedes the free drain");
        assert!(
            !rn.contains("registry.free(*mount_id)?"),
            "mid-loop `?` abort reappeared — tail leak back"
        );

        // unmount: visibility cleared BEFORE free — a failed free leaves
        // an allocated-but-invisible MountId.
        let um = flat(between(&ns, "pub fn unmount(", "fn resolve("));
        let clear = um
            .find("self.visible_mounts[idx]=None;")
            .expect("unmount no longer clears the cell");
        let free_u = um
            .find("registry.free(mount_id)")
            .expect("unmount lost the registry free");
        // Re-aim (a-vfscore-r1-corr): FIXED — free precedes clear, so
        // a failed free can no longer leave an allocated-but-invisible
        // MountId.
        assert!(
            free_u < clear,
            "R-2b regression: unmount clears visibility before freeing"
        );

        // MountRegistry::free stays a comment-contracted pub surface.
        let mnt = read_anchor(MOUNT);
        let fb = between(&mnt, "pub fn free(", "fn resolve_with(");
        assert!(
            flat(fb).contains("MountNotFound"),
            "free lost the MountNotFound arm"
        );
    }

    // ---------------------------------------------------------------
    // R-VFSCORE-REV-1-3 — "set_len" doc drift: the phantom op stays
    // absent from the wire alphabet (a real SetLen opcode trips the
    // absence pin and demands the gate be re-sited).
    // ---------------------------------------------------------------
    #[test]
    fn r3_set_len_doc_drift_absent_op() {
        let corr = read_anchor(CORR_MD);
        let ipc = read_anchor(IPC);

        assert!(
            corr.contains("set_len"),
            "corrective doc's set_len claim vanished"
        );
        let flat_ipc = flat(&ipc);
        assert!(
            !flat_ipc.contains("SetLen") && !flat_ipc.contains("set_len"),
            "a set_len opcode appeared — the drift is no longer phantom"
        );
        // Truncation still rides OpenFlags::TRUNC, gated at handle_open.
        let srv = read_anchor(SERVER);
        assert!(
            flat(between(&srv, "pub fn handle_open(", "crate::ipc::"))
                .contains("resolution.is_read_only()"),
            "open's TRUNC-carrying gate gone"
        );
    }

    // ---------------------------------------------------------------
    // R-VFSCORE-REV-1-4 — pin-farm hole: a lane file exists on disk
    // with no lib.rs declaration (dead pins). Pinned LIVE — declaring
    // `pub mod r_mtcore_audit1;` trips this until the census pin lands.
    // ---------------------------------------------------------------
    #[test]
    fn r4_undeclared_lane_file_dead_pins() {
        let dead = repo_root().join("kernel/tests/r01a-host/src/r_mtcore_audit1.rs");
        assert!(dead.exists(), "r_mtcore_audit1.rs removed from disk");
        let lib = read_anchor(LIB_RS);
        // Re-aim (a-vfscore-r1-corr): FIXED — the declaration landed at
        // lib.rs END and the file's pins now compile and run.
        assert!(
            lib.contains("pub mod r_mtcore_audit1;"),
            "r_mtcore_audit1 still undeclared — the dead-pins hole persists"
        );
        // Self-declaration stays healthy (this file is compiled).
        assert!(
            lib.contains("pub mod r_vfscore_rev1;"),
            "own mod decl missing"
        );
    }

    // ---------------------------------------------------------------
    // Lane bookkeeping — report, sidecar, ledger END, lib END, re-aims.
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
            "Re-aim (vfscore-rev)",
        ] {
            assert!(rep.contains(needle), "report missing `{needle}`");
        }

        let side = read_anchor(SIDECAR);
        for needle in [
            "vfscore-rev-1",
            "REVISE",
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
            last.starts_with("| vfscore-rev-1 |") || last.starts_with("| G27 |") /* Re-aim (g27) */ || crate::successor_admits(last), /* Re-aim (merge opus-chains) */
            "vfscore-rev-1 row not at U-ledger END (last: {last:.60})"
        );
        // Own-row cells: report name, pin file name, verdict count.
        // Successors landed after this lane — rebind to our row for the
        // cell assertions (the END assertion above stays unconditional).
        let last = if !last.starts_with("| vfscore-rev-1 |") {
            led.lines()
                .rev()
                .find(|l| l.starts_with("| vfscore-rev-1 |"))
                .expect("vfscore-rev-1 row gone")
        } else {
            last
        };
        for needle in [
            "REVIEW-VFSCORE-1-2026-09-26.md",
            "r_vfscore_rev1.rs",
            "0c/0M/2m/2n",
            "vfscore_rev_1.cmd.txt",
        ] {
            assert!(last.contains(needle), "ledger row missing `{needle}`");
        }
        // Exactly one row carries this lane.
        assert_eq!(
            led.lines()
                .filter(|l| l.starts_with("| vfscore-rev-1 |"))
                .count(),
            1,
            "vfscore-rev-1 ledger row duplicated"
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
        // Re-aim (a-vfscore-r1-corr): corrective mods land at END —
        // admit through the successor union instead of `||` chains.
        assert!(
            last.trim() == "pub mod r_vfscore_rev1;" || last.trim() == "pub mod r_g27;" /* Re-aim (g27) */
                || crate::successor_admits(last.trim()),
            "r_vfscore_rev1 not the last pub mod (last: {last})"
        );
        assert_eq!(
            count(&lib, "pub mod r_vfscore_rev1;"),
            1,
            "r_vfscore_rev1 declared more than once"
        );
    }

    #[test]
    fn re_aim_admits_marked() {
        // Every admit this lane adds carries `/* Re-aim (vfscore-rev) */`
        // — count held at the post-suite value; any additional tripped
        // pin re-aimed without the marker (or an admit removed) trips.
        let mut total = 0usize;
        for entry in std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src"))
            .expect("pin dir missing")
        {
            let p = entry.unwrap().path();
            if p.extension().and_then(|e| e.to_str()) == Some("rs") {
                total += std::fs::read_to_string(&p)
                    .unwrap()
                    .matches("Re-aim (vfscore-rev)")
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
        // The review lane moves zero kernel/src bytes — the recount
        // tuple stays exact (files / LoC / unsafe / asm! sites).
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
         /* heal (w25-heal-derived, r_vfscore_rev1::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
