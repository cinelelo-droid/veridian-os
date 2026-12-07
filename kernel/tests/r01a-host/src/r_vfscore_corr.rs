//! Lane `a-vfscore-corr` — the corrective wave for audit-vfscore-1
//! (docs/audit-vfscore-1.md: 0c/4M/13m/3n on `crates/veridian-vfs-core`).
//! All twenty findings are CLOSED on the audit's prescribed shapes;
//! defended dispositions (verdict deltas, never skips) are recorded in
//! `docs/a-vfscore-corr.md`.
//!
//! Each pin binds the fix at its MECHANISM — trip-on-revert, never
//! presence-only:
//!   * F-1: `MountResolution.flags` plumbed AND consulted at every
//!     mutating dispatch + the sealed `OpenFileEntry.mount_read_only`
//!     write gate + the in-process twin's gate;
//!   * F-2: `registry.free(*mount_id)?` inside `remove_namespace` +
//!     the view-take ordering;
//!   * F-3: `fs.open_node(node_id)?` inside `MockFsDriver::create`;
//!   * F-4: `checked_add` on both `Region::contains` bounds;
//!   * F-5..F-20: ordering/PartialEq/strip_prefix/unregister-gate/
//!     duplicate-refusal/fd_table surface/fail-closed DAC/ipc census/
//!     closed is_ok/inprocess validate/kind-discriminating seek/mock
//!     honesty/block flags/client casts/types mask+repr+pad/id-mint
//!     parity/unlink root guard/doc table;
//!   * lane bookkeeping: report + sidecar + `| a-vfscore-corr |` at
//!     `## U-ledger` END + `pub mod r_vfscore_corr;` at lib.rs END +
//!     the re-aim marker census.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const REPORT_MD: &str = "docs/a-vfscore-corr.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a_vfscore_corr.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    const PATH: &str = "crates/veridian-vfs-core/src/path.rs";
    const NAMESPACE: &str = "crates/veridian-vfs-core/src/namespace.rs";
    const MOUNT: &str = "crates/veridian-vfs-core/src/mount.rs";
    const FD_TABLE: &str = "crates/veridian-vfs-core/src/fd_table.rs";
    const SECURITY: &str = "crates/veridian-vfs-core/src/security.rs";
    const IPC: &str = "crates/veridian-vfs-core/src/ipc.rs";
    const MEMORY: &str = "crates/veridian-vfs-core/src/memory.rs";
    const TYPES: &str = "crates/veridian-vfs-core/src/types.rs";
    const ERROR: &str = "crates/veridian-vfs-core/src/error.rs";
    const FS_MOCK: &str = "crates/veridian-vfs-core/src/fs_mock.rs";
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
    // MAJORS
    // ---------------------------------------------------------------

    /// (i) F-VFSCORE-1-1 — `MountResolution` carries `flags` and every
    /// mutating dispatch consults `is_read_only()`; the OFT seals the
    /// bit per-entry and `handle_write` gates on it; the in-process
    /// twin enforces the same sealed bit.
    #[test]
    fn f1_read_only_plumbed_and_gated() {
        let mount = read_anchor(MOUNT);
        assert!(
            mount.contains("pub flags: MountFlags,"),
            "MountResolution lost the flags field"
        );
        assert!(
            mount.contains("pub fn is_read_only(&self) -> bool"),
            "MountResolution lost is_read_only()"
        );

        let srv = read_anchor(SERVER);
        // Every mutating dispatch consults the resolution's flags.
        assert!(
            count(&srv, ".is_read_only()") >= 6,
            "mutating dispatches no longer all gate on is_read_only"
        );
        // OpenFileEntry seals the bit; write gates on it.
        assert!(srv.contains("mount_read_only"), "OFT lost mount_read_only");
        assert!(
            srv.contains("entry.mount_read_only"),
            "handle_write lost the sealed-bit gate"
        );
        // Rename gates BOTH arms.
        assert!(
            srv.contains("old_res.is_read_only() || new_res.is_read_only()"),
            "rename no longer gates both resolutions"
        );
        // The in-process twin cannot bypass the sealed bit.
        let inp = read_anchor(INPROC_T);
        let write_body = between(&inp, "fn send_write(", "fn send_");
        assert!(
            write_body.contains("entry.mount_read_only"),
            "inprocess send_write lost the read-only gate"
        );
    }

    /// (ii) F-VFSCORE-1-2 — `remove_namespace` frees every live
    /// `visible_mounts` MountId via `registry.free`; the view is
    /// `take()`n out first; the ownership rule is documented on `free`.
    #[test]
    fn f2_remove_namespace_frees_mounts() {
        let ns = read_anchor(NAMESPACE);
        let body = between(&ns, "pub fn remove_namespace(", "/// Find the first free");
        assert!(
            body.contains("self.slots[idx].take()"),
            "remove_namespace no longer takes the view"
        );
        assert!(
            body.contains("view.visible_mounts"),
            "remove_namespace no longer walks visible_mounts"
        );
        // Re-aim (a-vfscore-r1-corr): the free sweep is now
        // best-effort — `if let Err(e) = registry.free(*mount_id)`
        // drains every id; the `?`-abort shape is gone.
        assert!(
            body.contains("if let Err(e) = registry.free(*mount_id)"),
            "remove_namespace lost the best-effort mount-id drain"
        );
        assert!(
            !body.contains("registry.free(*mount_id)?"),
            "mid-loop `?` abort reappeared"
        );
        // Mint discipline: checked_add, never unwrap_or reuse.
        assert!(
            !ns.contains(".unwrap_or(self.next_namespace_id)"),
            "namespace id mint fell back to reuse"
        );
        // Ownership rule documented on MountRegistry::free.
        let mount = read_anchor(MOUNT);
        let free_doc = between(
            &mount,
            "/// Free the mount entry identified",
            "pub fn free(",
        );
        assert!(
            free_doc.contains("owned"),
            "MountRegistry::free lost the ownership rule"
        );
    }

    /// (iii) F-VFSCORE-1-3 — `MockFsDriver::create` mints a REAL handle:
    /// `fs.create_file` then `fs.open_node(node_id)?` before install.
    #[test]
    fn f3_create_opens_the_node() {
        let srv = read_anchor(SERVER);
        let create_body = between(&srv, "pub fn create(", "/// Create a new directory.");
        // Re-aim (vfscore-r2-corr): open_node now rides a rollback
        // arm (remove_node) — strictly stronger than a bare `?`.
        assert!(
            create_body.contains("fs.open_node(node_id)"),
            "MockFsDriver::create no longer calls fs.open_node"
        );
        assert!(
            create_body.contains("fs.remove_node(node_id)"),
            "MockFsDriver::create lost the failed-open_node unwind"
        );
        assert!(
            create_body.contains("fs.create_file("),
            "MockFsDriver::create lost the create call"
        );
        // open_node AFTER create_file — a node must exist to open.
        let cf = create_body.find("fs.create_file(").unwrap();
        let on = create_body.find("fs.open_node(node_id)").unwrap();
        assert!(cf < on, "open_node runs before create_file");
    }

    /// (iv) F-VFSCORE-1-4 — `Region::contains` is `checked_add` on both
    /// bounds and refuses (false) on overflow — never a panic.
    #[test]
    fn f4_region_contains_checked() {
        let mem = flat(&read_anchor(MEMORY));
        assert!(
            mem.contains("letSome(end)=addr.checked_add(sizeasu64)else{returnfalse;};"),
            "Region::contains lost the checked end bound"
        );
        assert!(
            mem.contains(
                "letSome(region_end)=self.ptr.checked_add(self.lenasu64)else{returnfalse;};"
            ),
            "Region::contains lost the checked region bound"
        );
        assert!(
            !between(
                &read_anchor(MEMORY),
                "fn contains(&self, addr: u64, size: u32)",
                "}\n}\n\n//"
            )
            .contains("wrapping_add"),
            "Region::contains still wraps"
        );
    }

    // ---------------------------------------------------------------
    // MINORS
    // ---------------------------------------------------------------

    /// (v) F-5 — `MockFsDriver::open` checks the slot floor AND the
    /// handle-mint exhaustion BEFORE `fs.open_node` — no refcount leak.
    #[test]
    fn f5_open_ordering_no_leak() {
        let srv = read_anchor(SERVER);
        let open_body = between(&srv, "pub fn open(", "/// Close a handle.");
        let slot_pos = open_body
            .find("TooManyOpenFiles")
            .expect("open lost the slot check");
        let mint_pos = open_body
            .find("checked_add(1)")
            .expect("open lost the checked mint");
        let on_pos = open_body
            .find("fs.open_node(node_id)?")
            .expect("open lost fs.open_node");
        assert!(
            slot_pos < on_pos && mint_pos < on_pos,
            "open() bumps the refcount before the early-out checks"
        );
    }

    /// (vi) F-6 — `NormalizedPath` equality is on the live `len`-bound
    /// bytes only (manual PartialEq), so `..`-residue can't defeat it.
    #[test]
    fn f6_normalized_path_eq_live_region() {
        let path = read_anchor(PATH);
        // The derive on the struct must not include PartialEq.
        assert!(
            path.contains("#[derive(Clone, Eq)]\npub struct NormalizedPath"),
            "NormalizedPath's derive row no longer excludes PartialEq"
        );
        assert!(
            path.contains("impl PartialEq for NormalizedPath"),
            "NormalizedPath lost the manual PartialEq"
        );
        let eq_body = between(&path, "impl PartialEq for NormalizedPath", "impl ");
        assert!(
            eq_body.contains("self.as_bytes() == other.as_bytes()"),
            "PartialEq no longer compares the live region"
        );
    }

    /// (vii) F-7 — `strip_prefix` is component-wise, never a byte
    /// slice off a relative prefix of an absolute path.
    #[test]
    fn f7_strip_prefix_component_wise() {
        let path = read_anchor(PATH);
        assert!(
            !path.contains("&self.as_bytes()[prefix.len()..]"),
            "strip_prefix still byte-slices"
        );
        let body = between(&path, "pub fn strip_prefix(", "///");
        assert!(
            body.contains("self.components().skip(skip)") || body.contains("components().skip("),
            "strip_prefix lost the component-wise skip"
        );
        assert!(
            body.contains("prefix.components().count()"),
            "strip_prefix lost the component count"
        );
    }

    /// (viii) F-8 — `unregister_driver` refuses while the provider has
    /// open handles (`Busy`).
    #[test]
    fn f8_unregister_driver_checks_live_handles() {
        let srv = read_anchor(SERVER);
        let body = between(
            &srv,
            "pub fn unregister_driver(",
            "/// Borrow a driver by id.",
        );
        assert!(
            body.contains("open_count() > 0"),
            "unregister_driver lost the live-handle check"
        );
        assert!(
            body.contains("VfsError::Busy"),
            "unregister_driver lost the Busy refusal"
        );
    }

    /// (ix) F-9 — duplicate mount points are refused
    /// `AlreadyExists` at BOTH mount entry points.
    #[test]
    fn f9_duplicate_mount_refused() {
        let mount = read_anchor(MOUNT);
        for (marker, end) in [
            ("pub fn mount(", "pub fn mount_at_free_slot("),
            ("pub fn mount_at_free_slot(", "pub fn find_by_mount_id("),
        ] {
            let body = between(&mount, marker, end);
            assert!(
                body.contains("e.mount_point == mount_point"),
                "{marker} lost the duplicate probe"
            );
            assert!(
                body.contains("VfsError::AlreadyExists"),
                "{marker} lost the AlreadyExists refusal"
            );
        }
    }

    /// (x) F-10 — `fd_table` surface: `set()` is `VfsResult`-typed and
    /// refuses `Busy` on Reserved/in-flight; `close()` consumes every
    /// entry-carrying state with a `_ => return None` tail.
    #[test]
    fn f10_fd_table_surface() {
        let fd = read_anchor(FD_TABLE);
        assert!(
            fd.contains("pub fn set(&mut self, fd: FileDescriptor, entry: FdEntry) -> VfsResult<Option<FdEntry>>"),
            "FdTable::set lost the VfsResult signature"
        );
        let set_body = between(
            &fd,
            "pub fn set(&mut self, fd: FileDescriptor, entry: FdEntry)",
            "/// Remove the entry at `fd`",
        );
        assert!(
            set_body.contains("VfsError::Busy"),
            "set() no longer refuses busy slots"
        );
        let close_body = between(
            &fd,
            "pub fn close(&mut self, fd: FileDescriptor) -> Option<FdEntry>",
            "/// Allocate the lowest",
        );
        assert!(
            close_body.contains("_ => return None,"),
            "close() lost the catch-all None tail"
        );
        assert!(
            close_body.contains("FdSlot::ClaimResolving"),
            "close() no longer consumes the resolving states"
        );
    }

    /// (xi) F-11 — `required_dac_bit` is `Option`-typed: meaningless
    /// op/kind combos return `None` (fail closed); the catch-all tail
    /// is gone; metadata rights are granted via real `check_access`.
    #[test]
    fn f11_dac_fail_closed() {
        let sec = read_anchor(SECURITY);
        let fsec = flat(&sec);
        assert!(
            sec.contains("-> Option<FileMode>"),
            "required_dac_bit lost the Option return"
        );
        assert!(
            fsec.contains("(AccessOperation::Traverse,false)=>None,"),
            "the fail-closed tail arm is missing"
        );
        // compute grants metadata rights through check_access itself.
        assert!(
            sec.contains("check_access(creds, node_sec, AccessOperation::ReadMetadata)"),
            "metadata grant bypasses check_access"
        );
        assert!(
            sec.contains("AccessOperation::WriteMetadata"),
            "write-metadata grant bypasses check_access"
        );
        // The documented-but-absent per-call DAC line is gone.
        assert!(
            !sec.contains("DAC for metadata is checked on each"),
            "doc-drift line still present"
        );
    }

    /// (xii) F-12 — ipc census: the dead RESERVED_MASK is gone; every
    /// PathRef-carrying request runs `path.validate()` +
    /// `validate_path_ref_meta`; `ReadDirResponse::validate`
    /// discriminates error/EOF/live-entry replies.
    #[test]
    fn f12_ipc_census_closed() {
        let ipc = read_anchor(IPC);
        assert!(
            !ipc.contains("VFS_FLAG_RESERVED_MASK"),
            "dead RESERVED_MASK still present"
        );
        assert!(
            ipc.contains("fn validate_eof(&self)"),
            "validate_eof arm missing"
        );
        assert!(
            ipc.contains("self.entry.validate_eof()?"),
            "readdir validate lost the EOF arm"
        );
        assert!(
            ipc.contains("self.entry.validate()?"),
            "readdir validate lost the live-entry arm"
        );
        assert!(
            count(&ipc, "crate::path::validate_path_ref_meta(") >= 7,
            "path-meta bound callers census drifted"
        );
        assert!(
            ipc.contains("self.path.validate()?"),
            "path.validate() skipped"
        );
    }

    /// (xiii) F-13 — `VfsResultCode::is_ok()` is the closed alphabet
    /// `self.0 == 0`: positive out-of-alphabet codes are errors.
    #[test]
    fn f13_result_code_closed() {
        let ferr = flat(&read_anchor(ERROR));
        assert!(
            ferr.contains("self.0==0"),
            "is_ok() is no longer the closed alphabet"
        );
        assert!(
            !ferr.contains("self.0>=0"),
            "is_ok() still accepts positive codes"
        );
    }

    /// (xiv) F-14 — inprocess send_read/send_write run
    /// `req.validate()` before trusting a field.
    #[test]
    fn f14_inprocess_validates() {
        let inp = read_anchor(INPROC_T);
        let read_body = between(&inp, "fn send_read(", "fn send_write(");
        let write_body = between(&inp, "fn send_write(", "fn send_");
        assert!(
            read_body.contains("req.validate()"),
            "send_read dropped req.validate()"
        );
        assert!(
            write_body.contains("req.validate()"),
            "send_write dropped req.validate()"
        );
        // And the validate precedes the buffer/handle consults.
        let v = read_body.find("req.validate()").unwrap();
        let b = read_body.find("validate_buffer_access").unwrap();
        assert!(v < b, "send_read validates after trusting the buffer");
    }

    /// (xv) F-15 — readdir refuses `offset` that doesn't fit u32 and
    /// seek discriminates File/Directory handle kinds with i128 math.
    #[test]
    fn f15_readdir_seek_bounds() {
        let srv = read_anchor(SERVER);
        assert!(
            srv.contains("u32::try_from(state.offset)"),
            "readdir lost the offset bound"
        );
        // The kind-discriminating i128 math lives in MockFsDriver::seek.
        let seek_body = between(&srv, "pub fn seek(", "pub fn readdir(");
        let fseek = flat(seek_body);
        assert!(fseek.contains("asi128"), "seek lost the i128 arithmetic");
        assert!(
            seek_body.contains("HandleKind::Directory") && seek_body.contains("HandleKind::File"),
            "seek lost the kind discrimination"
        );
    }

    /// (xvi) F-16 — mock honesty: unknown claim → NotFound, cancel
    /// checks source_pid, seek End anchors at MOCK_STAT_SIZE, readdir
    /// consumes the cursor (second call EOFs), ack matches the full
    /// record identity.
    #[test]
    fn f16_mock_transport_honest() {
        let mt = read_anchor(MOCK_T);
        // Impl markers carry ` {` so they skip the trait decls.
        let claim_body = between(
            &mt,
            "fn send_claim_handle(&mut self, req: &ClaimHandleRequest) -> ClaimHandleResponse {",
            "fn send_cancel_handle(&mut self",
        );
        assert!(
            claim_body.contains("if !has_record {") && claim_body.contains("VfsError::NotFound"),
            "claim_handle no longer refuses unknown delivery_id"
        );
        let cancel_body = between(
            &mt,
            "fn send_cancel_handle(&mut self, req: &CancelHandleRequest) -> CancelHandleResponse {",
            "fn send_observe_handle_move(",
        );
        assert!(
            cancel_body.contains("record.source_pid != req.header.pid"),
            "cancel_handle no longer checks the caller pid"
        );
        let seek_body = between(
            &mt,
            "fn send_seek(&mut self, req: &SeekRequest) -> SeekResponse {",
            "fn send_stat(",
        );
        assert!(
            seek_body.contains("MOCK_STAT_SIZE as i128") && seek_body.contains("as i128"),
            "seek lost the size-anchored i128 math"
        );
        let readdir_body = between(
            &mt,
            "fn send_readdir(&mut self, req: &ReadDirRequest) -> ReadDirResponse {",
            "fn send_create(",
        );
        assert!(
            readdir_body.contains("MOCK_READDIR_DONE"),
            "readdir lost the cursor-consumed EOF"
        );
        assert!(
            mt.contains("open_handles: [MockOpenHandle; MAX_MOCK_OPEN_HANDLES]")
                || mt.contains("[MockOpenHandle; MAX_MOCK_OPEN_HANDLES]"),
            "mock lost the real handle table"
        );
        // ack matches delivery_id AND source identity.
        let ack_body = between(
            &mt,
            "-> AcknowledgeHandleMoveResponse {",
            "fn send_acknowledge_handle_claim(",
        );
        assert!(
            ack_body.contains("source_pid") && ack_body.contains("source_handle"),
            "ack_handle_move lost the full-identity match"
        );
    }

    /// (xvii) F-17 — block `OpenFile` carries `flags` and `send_write`
    /// refuses a non-writable open (`PermissionDenied`) after the
    /// device `writable` check.
    #[test]
    fn f17_block_write_intent() {
        let bt = read_anchor(BLOCK_T);
        let of = between(&bt, "struct OpenFile {", "}");
        assert!(
            of.contains("flags: OpenFlags,"),
            "OpenFile lost the flags field"
        );
        let write_body = between(&bt, "fn send_write(", "fn send_");
        assert!(
            write_body.contains("!open.flags.can_write()"),
            "send_write lost the write-intent check"
        );
        assert!(
            write_body.contains("entry.writable"),
            "send_write lost the device writable check"
        );
        let w = write_body.find("entry.writable").unwrap();
        let c = write_body.find("!open.flags.can_write()").unwrap();
        assert!(w < c, "write-intent check precedes the device check");
    }

    /// (xviii) F-18 — client wire hygiene: bounded `rsp.bytes`,
    /// non-negative `rsp.offset`, validated `rsp.handle`, and the
    /// `delivery_id == 0` refusal living in client logic.
    #[test]
    fn f18_client_wire_hygiene() {
        let cli = read_anchor(CLIENT);
        assert_eq!(
            count(&cli, "u32::try_from(rsp.bytes)"),
            2,
            "read/write lost the bytes bound"
        );
        assert!(
            cli.contains("rsp.bytes > buffer.len as u64")
                || cli.contains("rsp.bytes > buffer.len()"),
            "read/write lost the buffer bound"
        );
        assert!(
            cli.contains("u64::try_from(rsp.offset)"),
            "seek lost the offset bound"
        );
        assert!(
            cli.contains("!rsp.handle.is_valid()"),
            "open lost handle validity"
        );
        // delivery_id==0 refused in the client, kept wire-valid.
        assert!(
            cli.contains("delivery_id == 0") || cli.contains("delivery_id.raw() == 0"),
            "client lost the delivery_id refusal"
        );
    }

    /// (xix) F-19 — types: `OpenFlags::from` mask covers DIRECTORY,
    /// `SeekWhence` carries `#[repr(u8)]`, `FileStat::validate` checks
    /// `reserved` AND `_pad`.
    #[test]
    fn f19_types_traps() {
        let ty = read_anchor(TYPES);
        assert!(
            ty.contains("Self(v & 0x07FF)"),
            "OpenFlags mask dropped DIRECTORY"
        );
        assert!(
            ty.contains("#[repr(u8)]\npub enum SeekWhence"),
            "SeekWhence lost #[repr(u8)]"
        );
        assert!(
            ty.contains("self._pad != [0; 7]"),
            "FileStat::validate lost the _pad check"
        );
        assert!(
            ty.contains("self.reserved != 0"),
            "FileStat::validate lost the reserved check"
        );
    }

    /// (xx) F-20 — id-mint parity (checked_add everywhere, no
    /// unwrap_or reuse / wrapping_add), unlink's mount-root typed
    /// refusal, and the fs_mock doc table matching the real bounds.
    #[test]
    fn f20_policy_drift() {
        let ns = read_anchor(NAMESPACE);
        let mount = read_anchor(MOUNT);
        assert!(
            !ns.contains(".unwrap_or(self.next_namespace_id)"),
            "namespace mint fell back to reuse"
        );
        assert!(!mount.contains("wrapping_add(1)"), "mount mint still wraps");
        assert!(
            mount.contains("checked_add(1)") || ns.contains("checked_add(1)"),
            "checked mint missing"
        );
        let srv = read_anchor(SERVER);
        let unlink = between(&srv, "pub fn handle_unlink(", "pub fn handle_");
        assert!(
            unlink.contains("relative_path.is_empty()"),
            "unlink lost the mount-root arm"
        );
        assert!(
            unlink.contains("VfsError::IsDirectory"),
            "unlink root lost the typed refusal"
        );
        let fm = read_anchor(FS_MOCK);
        assert!(
            fm.contains("VFS_MOCK_MAX_NODES") && fm.contains("VFS_MOCK_MAX_FILE_SIZE"),
            "fs_mock doc table dropped the real bounds"
        );
        // Swallowed close stays documented best-effort (disposition).
        assert!(
            srv.contains("let _ = driver.close(") || srv.contains("let _ = d.close("),
            "teardown close shape moved — disposition stale"
        );
    }

    // ---------------------------------------------------------------
    // LANE BOOKKEEPING
    // ---------------------------------------------------------------

    /// (xxi) Report + sidecar exist at the convention paths and carry
    /// the required content.
    #[test]
    fn report_and_sidecar_present() {
        assert!(
            anchor_path(REPORT_MD).exists(),
            "docs/a-vfscore-corr.md missing"
        );
        let report = read_anchor(REPORT_MD);
        for needle in [
            "a-vfscore-corr",
            "findings-closed",
            "F-VFSCORE-1-1",
            "F-VFSCORE-1-20",
            "disposition",
            "check-abi-freeze",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
        assert!(
            anchor_path(SIDECAR).exists(),
            "a_vfscore_corr.cmd.txt missing"
        );
        let sc = read_anchor(SIDECAR);
        for needle in [
            "a-vfscore-corr",
            "cargo test",
            "check-abi-freeze",
            "cargo check -p veridian-kernel",
        ] {
            assert!(sc.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// (xxii) `| a-vfscore-corr |` is the LAST row of `## U-ledger` and
    /// carries the contract cells.
    #[test]
    fn ledger_row_at_end() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| a-vfscore-corr |")
                || last.starts_with("| audit-vfscore-1 |")
                || last.starts_with("| rev-wave5 |")
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last), /* Re-aim (merge class-rrc) */
            "the last U-ledger row is not | a-vfscore-corr | or a successor: {last}"
        );
        // Own-row cells — only enforced when the row is this lane's.
        if let Some(own) = rows
            .iter()
            .chain(std::iter::once(&last))
            .find(|r| r.starts_with("| a-vfscore-corr |"))
        {
            for cell in [
                "a/vfscore-corr",
                "a-vfscore-corr:",
                "docs/a-vfscore-corr.md",
                "r_vfscore_corr",
                "a_vfscore_corr.cmd.txt",
            ] {
                assert!(
                    own.contains(cell),
                    "| a-vfscore-corr | row missing `{cell}`"
                );
            }
        }
    }

    /// (xxiii) `pub mod r_vfscore_corr;` is lib.rs's LAST mod decl
    /// (or a successor's).
    #[test]
    fn own_mod_at_lib_end() {
        let lib = read_anchor(LIB_RS);
        let last = lib
            .lines()
            .filter(|l| l.trim().starts_with("pub mod "))
            .last()
            .expect("no pub mod lines");
        assert!(
            last.trim() == "pub mod r_vfscore_corr;"
                || last.trim() == "pub mod r_vfscore_audit1;"
                || last.trim() == "pub mod r_wave5_rev;"
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.trim()== "pub mod r_pdpt_corr;" /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()) /* Re-aim (merge class-rrc) */ || last.trim() == "pub mod r_wave5_corr;" || last.trim() == "pub mod r_vfscore_rev1;" || last.trim() == "pub mod r_g27;", /* Re-aim (g27) */
            "the last lib.rs mod is not r_vfscore_corr or a successor (found: {last})"
        );
        assert_eq!(
            lib.lines()
                .filter(|l| l.trim() == "pub mod r_vfscore_corr;")
                .count(),
            1,
            "r_vfscore_corr declared more than once"
        );
    }

    /// (xxiv) Re-aim census — every audit anti-pin this lane tripped
    /// was rewritten to the fixed shape and marked
    /// `// Re-aim (a-vfscore-corr):`.
    #[test]
    fn re_aims_marked() {
        let audit = read_anchor("kernel/tests/r01a-host/src/r_vfscore_audit1.rs");
        let n = audit.matches("Re-aim (a-vfscore-corr)").count();
        assert!(
            n >= 20,
            "expected >= 20 Re-aim (a-vfscore-corr) markers in r_vfscore_audit1.rs, found {n}"
        );
    }

    /// (xxv) kernel/src recount — this lane moves ZERO kernel/src
    /// bytes: merged truth unchanged at 246 files.
    #[test]
    fn recount_cells_merged_truth() {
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
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — this lane moves zero kernel/src bytes"
         /* heal (w25-heal-derived, r_vfscore_corr::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
