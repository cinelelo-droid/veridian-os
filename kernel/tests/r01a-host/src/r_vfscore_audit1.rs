//! Lane `audit/vfscore-1` (r_vfscore_audit1): the 33rd external
//! adversarial cycle — the FIRST dedicated cycle on
//! `crates/veridian-vfs-core` (45,574 LoC / 16 files): the shared VFS
//! spine under tmpfs, vfs_server, blk and every file-touching client —
//! `path.rs` canonicalisation, `namespace.rs`/`mount.rs` resolution +
//! provider routing, `fd_table.rs`, `security.rs`, `ipc.rs` wire
//! messages, `memory.rs` mock user memory, `block_transport` /
//! `inprocess_transport` / `mock_transport`, `fs_mock.rs`, and the
//! `server.rs`/`client.rs` serve+consume pair. The leaf bounds verified
//! clean in audit-vfs-1 all call INTO this crate — this cycle hunts the
//! classes where the spine is looser than the leaves above it.
//!
//! Verdict `findings-filed` — **0c/4M/13m/3n**. Audit lanes fix nothing
//! outside their own pins file; the finding pins stand on the offending
//! shapes verbatim so a fix (or a drift) flips them.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audit-vfscore-1.md`, names the
//!     audited tree `bc9f9239`, carries the mandated sections
//!     (engagement/adversary/method/verdict, surfaces table, findings
//!     F-VFSCORE-1-1..20, class cross-check, verified-conformant,
//!     reproductions, pins, gates) and files the honest verdict
//!     `0c/4M/13m/3n`;
//!   * the crate's bound literals hold verbatim
//!     (VFS_MAX_PATH_LEN=4096 / COMPONENTS=128 / COMPONENT_LEN=255,
//!     MAX_FD_COUNT=64, VFS_MAX_MOUNTS=32 / VFS_MAX_GLOBAL_MOUNTS=64,
//!     VFS_DIRENT_NAME_MAX=64, VFS_MOCK_* = 16/8/128/256/64/8,
//!     VFS_MAX_HANDLE_DELIVERIES=128, VFS_MAX_PAYLOAD_SIZE=65536,
//!     VfsOpcode alphabet 1..=18 complete);
//!   * the conformant anchors hold — rights narrowing
//!     `granted_rights.contains(requested_rights)` on all three
//!     delegation sites, `checked_add(1).ok_or(InternalError)` mint
//!     discipline, `reclaim_node`'s `open_count == 0` precondition,
//!     request-level `payload_size <= 65536` on every wire validate;
//!   * **F-VFSCORE-1-1..20** stand on their offending shapes verbatim:
//!     `MountResolution`'s exact 3-field set (flags dropped), the
//!     `remove_namespace` body with no `free(`, `MockFsDriver::create`
//!     with no `open_node`, `Region::contains`' `wrapping_add` pair,
//!     `open`'s refcount-before-slot order, the `{len,buf}` derived
//!     `PartialEq` + `..`-residue, `strip_prefix`'s byte-slice,
//!     `unregister_driver` with no open-handle check, strict
//!     `comp_count > best_count` first-wins ties, `set()`'s
//!     None-on-busy, `required_dac_bit`'s catch-all, the ipc
//!     sentinels/pad gaps, `is_ok() = self.0 >= 0`, inprocess's
//!     missing `req.validate()` on read/write, `state.offset as u32`,
//!     the mock's claim/cancel fallthroughs, block's flagless
//!     `OpenFile`, client's `as` casts, `OpenFlags::from`'s 0x3FF
//!     mask, the three id-mint policies;
//!   * the `| audit-vfscore-1 |` row is the last row of `## U-ledger`,
//!     the sidecar exists at the convention path, and
//!     `pub mod r_vfscore_audit1;` is lib.rs's last decl.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audit-vfscore-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit_vfscore_1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    const CRATE_DIR: &str = "crates/veridian-vfs-core/src";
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
        let start = src.find(from).unwrap_or_else(|| panic!("marker `{from}` missing"));
        let rest = &src[start + from.len()..];
        let end = rest.find(to).unwrap_or_else(|| panic!("marker `{to}` missing"));
        &rest[..end]
    }

    fn u_ledger() -> String {
        let doc = read_anchor(TRACK_U);
        let pos = doc
            .lines()
            .position(|l| l.trim() == "## U-ledger")
            .expect("## U-ledger heading missing");
        doc.lines().skip(pos + 1).collect::<Vec<_>>().join("\n")
    }

    /// (i) The report exists at the convention path, names the audited
    /// tree, carries the mandated sections + all 20 finding blocks, and
    /// files the honest verdict counts.
    #[test]
    fn report_present_with_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "bc9f9239",
            "findings-filed",
            "0c/4M/13m/3n",
            "audit/vfscore-1",
            "F-VFSCORE-1-1",
            "F-VFSCORE-1-9",
            "F-VFSCORE-1-13",
            "F-VFSCORE-1-20",
            "MountResolution",
            "visible_mounts",
            "wrapping_add",
            "Surfaces table",
            "Verified CONFORMANT",
            "Reproduction notes",
            "## ",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
        // All 20 finding blocks present.
        for n in 1..=20 {
            let needle = format!("F-VFSCORE-1-{n} ");
            assert!(report.contains(&needle), "report missing `{needle}`");
        }
    }

    /// (ii) `| audit-vfscore-1 |` is the last `|` row of `## U-ledger`
    /// and the sidecar carries the run fields.
    #[test]
    fn ledger_row_at_end_and_sidecar() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| audit-vfscore-1 |") /* Re-aim (wave5-rev) */ || last.starts_with("| rev-wave5 |"),
            "the last U-ledger row is not audit-vfscore-1: {last}"
        );
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE: bc9f9239",
            "BRANCH: audit/vfscore-1",
            "COMMITS:",
            "SCOPE:",
            "VERDICT: findings-filed",
            "0c/4M/13m/3n",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// (iii) `pub mod r_vfscore_audit1;` is lib.rs's last `pub mod`.
    #[test]
    fn own_mod_at_lib_end() {
        let lib = read_anchor(LIB_RS);
        let last = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .expect("no pub mod lines");
        assert!(
            last.trim() == "pub mod r_vfscore_audit1;" /* Re-aim (wave5-rev) */ || last.trim() == "pub mod r_wave5_rev;",
            "the last lib.rs mod is not r_vfscore_audit1"
        );
    }

    /// (iv) The crate's bound literals hold verbatim.
    #[test]
    fn bound_literals_hold() {
        let path = read_anchor(PATH);
        for needle in [
            "pub const VFS_MAX_PATH_LEN: usize = 4096;",
            "pub const VFS_MAX_PATH_COMPONENTS: usize = 128;",
            "pub const VFS_MAX_COMPONENT_LEN: usize = 255;",
        ] {
            assert!(path.contains(needle), "path.rs bound missing `{needle}`");
        }
        let fd = read_anchor(FD_TABLE);
        assert!(fd.contains("pub const MAX_FD_COUNT: usize = 64;"));
        let mount = read_anchor(MOUNT);
        assert!(mount.contains("pub const VFS_MAX_MOUNTS: usize = 32;"));
        assert!(mount.contains("pub const VFS_MAX_GLOBAL_MOUNTS: usize = 64;"));
        let ipc = read_anchor(IPC);
        assert!(ipc.contains("pub const VFS_DIRENT_NAME_MAX: usize = 64;"));
        assert!(ipc.contains("pub const VFS_MAX_PAYLOAD_SIZE: u32 = 65536;"));
        let fs = read_anchor(FS_MOCK);
        for needle in [
            "pub const VFS_MOCK_MAX_NODES: usize = 16;",
            "pub const VFS_MOCK_MAX_FILE_DATA: usize = 8;",
            "pub const VFS_MOCK_MAX_OPEN_FILES: usize = 128;",
            "pub const VFS_MOCK_MAX_FILE_SIZE: usize = 256;",
            "pub const VFS_MOCK_MAX_NAME_LEN: usize = 64;",
            "pub const VFS_MOCK_MAX_DIR_ENTRIES: usize = 8;",
        ] {
            assert!(fs.contains(needle), "fs_mock bound missing `{needle}`");
        }
        let sec = read_anchor(SECURITY);
        assert!(sec.contains("const VFS_MAX_HANDLE_DELIVERIES: usize = 128;"));
        // Opcode alphabet 1..=18 complete in from_raw.
        assert!(ipc.contains("18 => Some(Self::AcknowledgeHandleClaim),"));
    }

    /// (v) F-VFSCORE-1-1 — `MountResolution` keeps exactly its 3-field
    /// shape (`{mount_id, driver_id, suffix}` — no flags) while
    /// `MountFlags::READ_ONLY` is minted and stored on `MountEntry`.
    #[test]
    fn f1_read_only_flag_dropped_at_resolution() {
        let mount = read_anchor(MOUNT);
        assert!(mount.contains("pub const READ_ONLY: Self = Self(0x0000_0001);"));
        // The resolution record carries only mount_id/driver_id/suffix.
        let block = between(&mount, "pub struct MountResolution {", "}\n");
        for field in [
            "pub mount_id: MountId,",
            "pub driver_id: FsDriverId,",
            "pub suffix: NormalizedPath,",
        ] {
            assert!(block.contains(field), "MountResolution missing `{field}`");
        }
        assert!(
            !block.contains("flags"),
            "MountResolution grew a flags field — re-check F-VFSCORE-1-1"
        );
    }

    /// (vi) F-VFSCORE-1-2 — `remove_namespace` frees nothing; the
    /// namespace's `visible_mounts` MountIds leak in MountRegistry.
    /// Plus F-20's silent non-bump mint.
    #[test]
    fn f2_remove_namespace_leaks_registry_slots() {
        let ns = read_anchor(NAMESPACE);
        let body = between(&ns, "pub fn remove_namespace(", "/// Find the first free slot index.");
        assert!(body.contains("self.slots[idx] = None;"));
        assert!(
            !body.contains("free("),
            "remove_namespace now frees mounts — re-check F-VFSCORE-1-2"
        );
        // F-20: silent non-bump on id wrap (policy divergence).
        assert!(ns.contains(".unwrap_or(self.next_namespace_id)"));
        // The view-level remove_mount does free — the leak is
        // specifically the table-level remove.
        assert!(ns.contains("let _ = registry.free(mount_id);"));
    }

    /// (vii) F-VFSCORE-1-3 — `MockFsDriver::create` mints the handle
    /// with no `fs.open_node` — `open`/`duplicate_handle` both call it.
    #[test]
    fn f3_create_never_open_node() {
        let srv = read_anchor(SERVER);
        let create_body = between(&srv, "pub fn create(", "/// Create a new directory.");
        assert!(create_body.contains("fs.create_file(path, mode, b\"\", owner, group)?"));
        assert!(
            !create_body.contains("open_node"),
            "create now calls open_node — re-check F-VFSCORE-1-3"
        );
        // Siblings that DO call it — the divergence pins.
        let open_body = between(&srv, "pub fn open(", "/// Close a handle.");
        assert!(open_body.contains("fs.open_node(node_id)?;"));
        let dup_body = between(&srv, "pub fn duplicate_handle(", "/// Create a new file explicitly");
        assert!(dup_body.contains("fs.open_node(s_node_id)?;"));
    }

    /// (viii) F-VFSCORE-1-4 — `Region::contains` wraps on both bounds.
    #[test]
    fn f4_region_contains_wraps() {
        let mem = read_anchor(MEMORY);
        let fmem = flat(&mem);
        assert!(fmem.contains("letend=addr.wrapping_add(sizeasu64);"));
        assert!(fmem.contains("letregion_end=self.ptr.wrapping_add(self.lenasu64);"));
        assert!(fmem.contains("addr>=self.ptr&&end<=region_end"));
        // The downstream index sites that panic post-wrap.
        assert!(mem.contains("let offset = (path.ptr - region.ptr) as usize;"));
        assert!(mem.contains("let offset = (addr - region.ptr) as usize;"));
    }

    /// (ix) F-VFSCORE-1-5 — `MockFsDriver::open` bumps `open_count`
    /// before the free-slot check (leaks on TooManyOpenFilesGlobal);
    /// `duplicate_handle` orders slot→add→open_node.
    #[test]
    fn f5_open_node_before_slot_check() {
        let srv = read_anchor(SERVER);
        let open_body = between(&srv, "pub fn open(", "/// Close a handle.");
        let open_node_pos = open_body
            .find("fs.open_node(node_id)?;")
            .expect("open lost its open_node");
        let slot_pos = open_body
            .find("ok_or(VfsError::TooManyOpenFilesGlobal)?")
            .expect("open lost its slot check");
        assert!(
            open_node_pos < slot_pos,
            "open_node moved after the slot check — re-check F-VFSCORE-1-5"
        );
        // duplicate_handle's correct order (slot before open_node).
        let dup_body = between(&srv, "pub fn duplicate_handle(", "/// Create a new file explicitly");
        let dup_slot = dup_body.find("ok_or(VfsError::TooManyOpenFilesGlobal)?").unwrap();
        let dup_open = dup_body.find("fs.open_node(s_node_id)?;").unwrap();
        assert!(dup_slot < dup_open, "duplicate_handle ordering drifted");
    }

    /// (x) F-VFSCORE-1-6 — derived PartialEq on `{buf, len}` plus the
    /// arithmetic-only `..` rewind; the live miss is fs_mock::rename's
    /// self-rename shortcut falling into AlreadyExists.
    #[test]
    fn f6_path_eq_stale_tail_live_at_rename() {
        let path = read_anchor(PATH);
        // The derived eq over the whole padded buffer.
        let decl = between(&path, "/// Created by [`normalize_path_bytes`].", "pub struct NormalizedPath");
        assert!(decl.contains("PartialEq"), "NormalizedPath lost derived PartialEq");
        // `..` rewind moves a cursor, never clears bytes.
        assert!(path.contains("out_pos = comp_starts[comp_count as usize];"));
        let fs = read_anchor(FS_MOCK);
        let rename_body = between(
            &fs,
            "pub fn rename(",
            "    // ===================================================================",
        );
        assert!(rename_body.contains("if old_path == new_path {"));
        assert!(rename_body.contains("return Ok(());"));
        assert!(rename_body.contains("if self.lookup(new_path).is_ok() {"));
        assert!(rename_body.contains("return Err(VfsError::AlreadyExists);"));
    }

    /// (xi) F-VFSCORE-1-7 — `strip_prefix`: component-wise starts_with,
    /// byte-slice result.
    #[test]
    fn f7_strip_prefix_byte_slice() {
        let path = read_anchor(PATH);
        assert!(path.contains("if !self.starts_with(prefix) {"));
        assert!(path.contains("let suffix = &self.as_bytes()[prefix.len()..];"));
    }

    /// (xii) F-VFSCORE-1-8 — `unregister_driver` releases the fs with no
    /// open-handle check.
    #[test]
    fn f8_unregister_driver_no_open_check() {
        let srv = read_anchor(SERVER);
        let body = between(&srv, "pub fn unregister_driver(", "/// Borrow a driver by id.");
        assert!(body.contains("self.drivers[idx] = None;"));
        assert!(body.contains("pool.release(idx);"));
        assert!(
            !body.contains("open") && !body.contains("handle"),
            "unregister_driver grew an open-handle check — re-check F-8"
        );
    }

    /// (xiii) F-VFSCORE-1-9 — first-wins strict-tie resolution on both
    /// paths; dangling MountIds skipped but counted.
    #[test]
    fn f9_mount_stacking_and_dangling_ids() {
        let mount = read_anchor(MOUNT);
        // Both resolvers pick first-wins on equal component counts.
        assert!(mount.contains("Some((_, best_count, _)) if comp_count > best_count"));
        assert!(mount.contains("Some((best_count, _)) if comp_count > best_count"));
        // resolve_with skips a dangling registry id silently.
        let rw = between(&mount, "pub fn resolve_with(", "best.map(|(_, entry)|");
        assert!(rw.contains("None => continue,"));
        // Neither mount entry point checks for an existing mount_point.
        for needle in ["pub fn mount(", "pub fn mount_at_free_slot("] {
            assert!(mount.contains(needle), "mount entry missing `{needle}`");
        }
        let m_body = between(&mount, "pub fn mount(", "pub fn mount_at_free_slot(");
        // The slot's AlreadyExists is an occupied-slot refusal — no
        // existing entry's mount_point is ever compared.
        assert!(m_body.contains("self.slots[index].is_some()"));
        assert!(
            !m_body.contains("starts_with") && !m_body.contains("mount_point =="),
            "mount() grew a duplicate-mount-point check — re-check F-9"
        );
    }

    /// (xiv) F-VFSCORE-1-10 — fd_table surface: `set()` silent-drops on
    /// busy/Reserved; `len()` counts 6 states; `iter`/`get`/`close` see 2.
    #[test]
    fn f10_fd_table_surface_hazards() {
        let fd = read_anchor(FD_TABLE);
        let set_body = between(&fd, "pub fn set(&mut self, fd: FileDescriptor, entry: FdEntry)", "/// Remove the entry at `fd`");
        assert!(set_body.contains("FdSlot::Reserved => None,"));
        assert!(set_body.contains("FdSlot::MoveResolving { .. }"));
        let len_body = between(&fd, "pub fn len(&self) -> usize", "#[cfg(test)]");
        for needle in [
            "FdSlot::Occupied(_)",
            "FdSlot::CopyOfferUncertain { .. }",
            "FdSlot::MoveOfferUncertain { .. }",
            "FdSlot::MovePending { .. }",
            "FdSlot::MoveResolving { .. }",
            "FdSlot::ClaimResolving { .. }",
        ] {
            assert!(len_body.contains(needle), "len() census missing `{needle}`");
        }
        let get_body = between(&fd, "pub fn get(&self, fd: FileDescriptor) -> Option<FdEntry>", "/// Associate a full `FdEntry`");
        assert!(get_body.contains("FdSlot::Occupied(entry) | FdSlot::CopyOfferUncertain { entry, .. }"));
        let close_body = between(&fd, "pub fn close(&mut self, fd: FileDescriptor) -> Option<FdEntry>", "/// Allocate the lowest available FD");
        assert!(close_body.contains("FdSlot::Occupied(entry) =>"));
        assert!(close_body.contains("_ => None,"));
    }

    /// (xv) F-VFSCORE-1-11 — `required_dac_bit` catch-all tail maps
    /// meaningless combos to OWNER_READ; metadata rights grant on
    /// capability alone; `checked_add(0)` dead check nearby.
    #[test]
    fn f11_dac_catchall_and_metadata_sealing() {
        let sec = read_anchor(SECURITY);
        let fsec = flat(&sec);
        // Catch-all tail of required_dac_bit.
        assert!(fsec.contains("(AccessOperation::RemoveDirectory,false)=>OWNER_READ,}"));
        // Metadata rights granted purely on capability.
        assert!(sec.contains("if creds.has_right(VfsRights::READ_METADATA) {"));
        assert!(sec.contains("if creds.has_right(VfsRights::WRITE_METADATA) {"));
        // The doc comment promising per-call DAC that doesn't exist.
        assert!(sec.contains("DAC for metadata is checked on each"));
        // Dead checked_add(0).
        assert!(sec.contains("checked_add(0)"));
    }

    /// (xvi) F-VFSCORE-1-12 — ipc census: dead RESERVED_MASK, identical
    /// dirent validates, claim/cancel don't reject delivery_id==0, and
    /// the path-meta bound helper has no production caller.
    #[test]
    fn f12_ipc_census_gaps() {
        let ipc = read_anchor(IPC);
        assert!(ipc.contains("pub const VFS_FLAG_RESERVED_MASK: u32 = 0xFFFF_0000;"));
        assert!(ipc.contains("pub fn validate_eof(&self) -> VfsResult<()> {"));
        // The has_entry==1 arm calls entry.validate() — which is
        // identical to validate_eof (name_len>=1 never enforced).
        assert!(ipc.contains("if self.has_entry == 1 {"));
        assert!(ipc.contains("self.entry.validate()?;"));
        // Claim/Cancel request validates lack the delivery_id==0 refusal
        // that Observe/AckMove/AckClaim all have.
        let claim = between(&ipc, "impl ClaimHandleRequest", "impl ClaimHandleResponse");
        assert!(!claim.contains("delivery_id == 0"), "claim grew the sentinel check");
        let cancel = between(&ipc, "impl CancelHandleRequest", "impl CancelHandleResponse");
        assert!(!cancel.contains("delivery_id == 0"), "cancel grew the sentinel check");
        let observe = between(&ipc, "impl ObserveHandleMoveRequest", "impl ObserveHandleMoveResponse");
        assert!(observe.contains("self.delivery_id == 0 || self.source_handle == 0"));
        let path = read_anchor(PATH);
        assert!(path.contains("pub fn validate_path_ref_meta(path: PathRef)"));
        // Request validates call path.validate() (flags only) — never
        // the meta bound.
        assert!(ipc.contains("self.path.validate()?;"));
    }

    /// (xvii) F-VFSCORE-1-13 — `is_ok() = self.0 >= 0`: positive
    /// out-of-alphabet result codes are silent successes; the reply
    /// validator only rejects the error side.
    #[test]
    fn f13_result_code_open_positive() {
        let err = read_anchor(ERROR);
        let ferr = flat(&err);
        assert!(ferr.contains("self.0>=0"), "is_ok() no longer `>= 0`");
        let ipc = read_anchor(IPC);
        assert!(ipc.contains(
            "if self.result.is_err() && VfsError::from_result_code(self.result).is_none()"
        ));
    }

    /// (xviii) F-VFSCORE-1-14 — inprocess `send_read`/`send_write`
    /// implement the ops inline: no `req.validate()` anywhere in either
    /// body (every sibling op routes through `handle_*` which validates).
    #[test]
    fn f14_inprocess_read_write_skip_validate() {
        let inp = read_anchor(INPROC_T);
        let read_body = between(&inp, "fn send_read(", "fn send_write(");
        assert!(!read_body.contains("req.validate()"), "send_read grew validate");
        assert!(!read_body.contains("handle_read"), "send_read now routes to handle_read");
        let write_body = between(&inp, "fn send_write(", "fn send_seek(");
        assert!(!write_body.contains("req.validate()"), "send_write grew validate");
        assert!(!write_body.contains("handle_write"), "send_write now routes to handle_write");
        // The sibling ops DO route through handle_*.
        assert!(inp.contains("self.server.handle_readdir(req)"));
        assert!(inp.contains("self.server.handle_open(req,"));
    }

    /// (xix) F-VFSCORE-1-15 — `readdir` truncates `state.offset as u32`;
    /// `seek` has no kind check; the parity counterpoint is block's
    /// i128 clamp.
    #[test]
    fn f15_readdir_truncation_and_seek_parity() {
        let srv = read_anchor(SERVER);
        let rd = between(&srv, "pub fn readdir(", "/// Duplicate an existing driver handle");
        assert!(rd.contains("let index = state.offset as u32;"));
        let seek = between(&srv, "pub fn seek(", "/// Return [`FileStat`]");
        assert!(seek.contains("SeekWhence::Cur => current_offset.wrapping_add(offset)"));
        assert!(seek.contains("size.wrapping_add(offset)"));
        assert!(!seek.contains("kind"), "seek grew a kind check — re-check F-15");
        // Block's divergent clamp policy on the same op.
        let bt = read_anchor(BLOCK_T);
        assert!(bt.contains("new_offset.clamp(0, entry.byte_len.min(i64::MAX as u64) as i128)"));
    }

    /// (xx) F-VFSCORE-1-16 — mock transport dishonesty: unknown
    /// delivery_id claims succeed, cancel never checks the caller pid,
    /// End seek ignores file size, one shared current_offset.
    #[test]
    fn f16_mock_transport_dishonesty() {
        let mt = read_anchor(MOCK_T);
        // Claim mints a fresh handle even when no record matched.
        assert!(mt.contains("if !has_record || allocated_for_claim {"));
        assert!(mt.contains("self.next_handle += 1;"));
        let cancel = between(
            &mt,
            "fn send_cancel_handle(&mut self, req: &CancelHandleRequest) -> CancelHandleResponse {",
            "fn send_observe_handle_move(",
        );
        assert!(cancel.contains("record.delivery_id == req.delivery_id"));
        assert!(
            !cancel.contains("source_pid"),
            "mock cancel grew a pid check — re-check F-16"
        );
        // `End => req.offset` treats End as Set.
        assert!(mt.contains("crate::types::SeekWhence::End => req.offset,"));
        // Single shared offset for all handles.
        assert!(mt.contains("current_offset: i64"));
    }

    /// (xxi) F-VFSCORE-1-17 — block transport's `OpenFile` carries no
    /// flags; `send_write` never checks write intent.
    #[test]
    fn f17_block_write_no_intent() {
        let bt = read_anchor(BLOCK_T);
        let of = between(&bt, "struct OpenFile {", "}");
        assert!(of.contains("handle: VfsHandle,"));
        assert!(of.contains("owner: ProcessId,"));
        assert!(of.contains("entry: u8,"));
        assert!(of.contains("offset: u64,"));
        assert!(!of.contains("flags"), "OpenFile grew a flags field — re-check F-17");
        let sw = between(&bt, "fn send_write(", "fn send_seek(");
        assert!(sw.contains("if !entry.writable {"));
        assert!(!sw.contains("can_write"), "send_write grew an intent check");
    }

    /// (xxii) F-VFSCORE-1-18 — client wire hygiene: the two `as u32`
    /// truncations, the `as u64` sign-flip, no `handle.is_valid()`
    /// before allocate, and `delivery_id==0` errors without restoring.
    #[test]
    fn f18_client_wire_hygiene() {
        let cli = read_anchor(CLIENT);
        assert_eq!(count(&cli, "Ok(rsp.bytes as u32)"), 2);
        assert!(cli.contains("Ok(rsp.offset as u64)"));
        let open_body = between(&cli, "pub fn open(", "// -- close");
        assert!(open_body.contains("match self.fd_table.allocate(handle, flags, mode)"));
        assert!(
            !open_body.contains("handle.is_valid"),
            "open grew a handle validity check"
        );
        assert!(cli.contains("if rsp.delivery_id == 0 {"));
        // check_reply_identity pins: abi/rid/pid/opcode all verified.
        let cri = between(&cli, "fn check_reply_identity(", "fn decode_open_flags");
        assert!(cri.contains("is_supported_abi_version(reply.abi_version)"));
        assert!(cri.contains("reply.request_id != expected_rid"));
        assert!(cri.contains("reply.pid != self.pid"));
        assert!(cri.contains("reply.opcode != expected_opcode.raw()"));
    }

    /// (xxiii) F-VFSCORE-1-19 — types.rs latent traps: the `0x03FF`
    /// mask drops DIRECTORY(0x400); SeekWhence has no `#[repr]`;
    /// FileStat::validate ignores `_pad`.
    #[test]
    fn f19_types_latent_traps() {
        let ty = read_anchor(TYPES);
        assert!(ty.contains("Self(v & 0x03FF)"));
        assert!(ty.contains("pub const DIRECTORY: Self = Self(0x0400);"));
        // SeekWhence: derive line followed by bare `pub enum` — no repr.
        let sw = between(&ty, "// SeekWhence", "pub enum SeekWhence");
        assert!(!sw.contains("#[repr"), "SeekWhence grew a repr — re-check F-19");
        let fstat = between(
            &ty,
            "/// Validate reserved fields (`reserved` must be zero).",
            "impl fmt::Display for FileStat",
        );
        assert!(fstat.contains("self.reserved != 0"));
        assert!(!fstat.contains("_pad"), "FileStat::validate grew a _pad check");
        // decode_open_flags' KNOWN_FLAGS includes DIRECTORY — the two
        // flag alphabets diverge by construction.
        let cli = read_anchor(CLIENT);
        assert!(cli.contains("| OpenFlags::DIRECTORY.raw();"));
    }

    /// (xxiv) F-VFSCORE-1-20 — policy drift + misc: three id-mint
    /// policies; unlink missing the mount-root guard; stale fs_mock doc
    /// table; swallowed close.
    #[test]
    fn f20_policy_drift_and_misc() {
        let ns = read_anchor(NAMESPACE);
        assert!(ns.contains(".unwrap_or(self.next_namespace_id)"));
        let mount = read_anchor(MOUNT);
        assert!(mount.contains("wrapping_add(1)"));
        let srv = read_anchor(SERVER);
        // rmdir has the mount-root Busy guard; unlink's body doesn't.
        assert!(srv.contains("return self.mk_err_rmdir(req, VfsError::Busy);"));
        let unlink = between(&srv, "pub fn handle_unlink(", "/// Handle an `OP_RMDIR` request.");
        assert!(
            !unlink.contains("relative_path.is_empty()"),
            "unlink grew the mount-root guard — re-check F-20"
        );
        let fs = read_anchor(FS_MOCK);
        // Stale doc table: claims 64/16/128/4096/64/16.
        assert!(fs.contains("| `VFS_MOCK_MAX_NODES`         | 64     |"));
        assert!(fs.contains("| `VFS_MOCK_MAX_FILE_SIZE`     | 4096   |"));
        // Swallowed driver close.
        assert!(srv.contains("let _ = driver.close("));
    }

    /// (xxv) Conformant anchors — rights narrowing on all three
    /// delegation sites, fail-closed id mints, reclaim precondition,
    /// per-request payload bound, opcode alphabet.
    #[test]
    fn conformant_anchors() {
        let srv = read_anchor(SERVER);
        // Rights narrowing: source's granted ⊇ requested.
        assert!(
            count(&srv, ".granted_rights.contains(requested_rights)") >= 3,
            "rights narrowing census drifted"
        );
        // Fail-closed id mints (checked_add→InternalError) all over.
        assert!(
            count(&srv, "checked_add(1)") >= 8,
            "id-mint discipline drifted"
        );
        assert!(count(&srv, "ok_or(VfsError::InternalError)") >= 8);
        let fs = read_anchor(FS_MOCK);
        // Reclaim only when link_count==0 && open_count==0.
        assert!(fs.contains("open_count == 0"));
        let ipc = read_anchor(IPC);
        // Every validate gates payload_size ≤ 65536 via header.validate.
        assert!(
            count(&ipc, "self.header.payload_size != Self::payload_size()") >= 30,
            "payload_size census drifted"
        );
        let ty = read_anchor(TYPES);
        assert!(ty.contains("pub const INVALID: Self = Self(0);"));
    }

    /// (xxvi) The crate directory holds exactly the 16 audited files.
    #[test]
    fn coverage_census_16_files() {
        let dir = repo_root().join(CRATE_DIR);
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .expect("vfs-core src dir unreadable")
            .filter_map(|e| {
                let n = e.ok()?.file_name().to_string_lossy().to_string();
                n.ends_with(".rs").then_some(n)
            })
            .collect();
        names.sort();
        assert_eq!(
            names,
            vec![
                "block_transport.rs",
                "client.rs",
                "error.rs",
                "fd_table.rs",
                "fs_mock.rs",
                "inprocess_transport.rs",
                "ipc.rs",
                "lib.rs",
                "memory.rs",
                "mock_transport.rs",
                "mount.rs",
                "namespace.rs",
                "path.rs",
                "security.rs",
                "server.rs",
                "types.rs",
            ],
            "vfs-core file census drifted"
        );
    }
}
