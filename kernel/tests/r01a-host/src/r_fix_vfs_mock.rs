//! FIX leg -- lane `w25-vfs-mock` (branched off
//! `origin/wave1/integration` tip `fe41b3c0f`): the static audit
//! ledger (docs/tracku/AUDIT_FINDINGS.md) assigned this lane four
//! P2 contract defects in `crates/veridian-vfs-core` (package
//! `veridian-vfs-proto` -- the dispatch's `-p veridian-vfs-core` is
//! shorthand for the crate DIRECTORY, the same shorthand class as
//! `-p kernel` -> `veridian-kernel`). All four close under one
//! discipline: a refused operation leaves the observed state
//! untouched, and path/mount boundaries keep their POSIX identity.
//!
//!  F-VFS-1 (P2, `fs_mock.rs` `rename`): `check_dir_has_room(
//!      new_parent_id)` ran BEFORE the source entry was removed,
//!      even when old_parent == new_parent -- a rename inside a
//!      full directory failed although the entry count never
//!      grows. FIX: `old_parent_id` is read before the capacity
//!      gate and the gate fires only when `old_parent_id !=
//!      new_parent_id` (same-dir rename replaces its own entry:
//!      net delta zero). Collision (`AlreadyExists`) and integrity
//!      (directory-into-itself) checks are untouched.
//!  F-VFS-2 (P2, `fs_mock.rs` `write_data`): the function ran
//!      `alloc_data_slot` + stamped `node.data_idx` BEFORE the
//!      `end > VFS_MOCK_MAX_FILE_SIZE` refusal -- a refused write
//!      leaked the reserved slot. FIX: the full range is
//!      validated before any allocation, so `FileTooLarge` leaves
//!      node state and the data-slot pool unchanged (the pin's
//!      behavioral drive asserts whole-fs equality).
//!  F-VFS-3 (P2, `server.rs` `handle_rename`): the cross-device
//!      check compared `old_res.driver_id != new_res.driver_id`
//!      only, so two distinct mounts on the same driver passed
//!      and rename crossed the mount boundary. CONTRACT RULING
//!      (integrator): the mount is the unit of isolation -- the
//!      gate now compares `mount_id`; identical driver ids no
//!      longer admit a cross-mount rename.
//!  F-VFS-4 (P2, `server.rs` `handle_open` + `path.rs`
//!      `normalize_path_bytes`): normalization strips trailing
//!      slashes, and `handle_open` used only the normalized form
//!      -- `/dados/ficheiro/` opened a regular file although the
//!      trailing slash demands directory semantics. FIX:
//!      `requires_directory` is read off the RAW bytes before
//!      normalization (`path_bytes.last() == Some(&b'/')`) and
//!      enforced post-resolution: an existing non-directory
//!      answers `NotDirectory` (ENOTDIR class), and a trailing-
//!      slash open that would fall into the CREATE arm answers
//!      `NotFound` (ENOENT class -- open(2) cannot create a
//!      directory). No-trailing-slash paths are byte-for-byte
//!      unchanged.
//!
//! Evidence: textual pins bind each fix at its mechanism on the
//! frozen lane-tip blob (`git show LANE_HEAD:<path>`); four
//! behavioral pins drive the real public API through a generated
//! scratch crate that path-depends on `crates/veridian-vfs-core`
//! (built outside the repo tree so the workspace build-std config
//! does not apply) -- the same crate's own `mod tests` fixture
//! shapes (setup_server / np() / create_dir+create_file) mirrored.
//! Crate delta = fs_mock.rs::rename + write_data,
//! server.rs::handle_rename + handle_open ONLY (pinned by
//! fix_scope_cited_functions_only). Lane doc
//! `docs/tracku/W25_VFS_MOCK.md`; sidecar
//! `kernel/logs/solo-integration/w25-vfs-mock.cmd.txt`; gate
//! receipts `kernel/logs/w25-vfs-mock/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;
    use std::sync::OnceLock;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_vfs_mock.rs";
    /// The lane's own content head -- pins diff the literal lane
    /// window `BASE..LANE_HEAD`, never a moving HEAD. Frozen by the
    /// lane's pin-only anchor commit.
    const LANE_HEAD: &str = "f36dd8cc4be87aa8a7f3b0029f54c9e264c4e7bb";
    const BASE: &str = "fe41b3c0f9125693dcbe70d6cc35260e2a3a6973";
    const FS_MOCK: &str = "crates/veridian-vfs-core/src/fs_mock.rs";
    const SERVER_RS: &str = "crates/veridian-vfs-core/src/server.rs";
    const PATH_RS: &str = "crates/veridian-vfs-core/src/path.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_VFS_MOCK.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-vfs-mock.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/w25-vfs-mock/";

    /// Whitespace-collapsed text -- the flat-needle idiom the
    /// sibling pins use.
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// Byte offset of `needle` inside `text`.
    fn pos(text: &str, needle: &str) -> usize {
        text.find(needle).expect("needle missing")
    }

    /// Slice `src` between two verbatim markers (inclusive of neither).
    fn between<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
        let start = pos(src, from);
        let rest = &src[start + from.len()..];
        let end = pos(rest, to);
        &rest[..end]
    }

    /// Occurrences of `needle` in `hay`.
    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// The LANE-TIP blob for `path` -- window-measuring pins read the
    /// lane's own file, never the merged tree.
    fn lane_file(path: &str) -> String {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD to the content commit before running"
        );
        git(&["show", &format!("{LANE_HEAD}:{path}")])
    }

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>` --
    /// the lane window is literal, per contract.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD to the content commit before running"
        );
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// Added-line ranges (1-based, in the NEW file) for `path` over
    /// the lane window, parsed from `git diff -U0` hunk headers.
    fn added_ranges(base: &str, path: &str) -> Vec<(usize, usize)> {
        let diff = git(&["diff", "-U0", &format!("{base}..{LANE_HEAD}"), "--", path]);
        let mut ranges = Vec::new();
        for l in diff.lines() {
            if let Some(rest) = l.strip_prefix("@@") {
                let plus = rest.split('+').nth(1).unwrap_or("");
                let plus = plus.split(' ').next().unwrap_or("");
                let mut it = plus.split(',');
                let start: usize = it.next().unwrap_or("0").parse().unwrap_or(0);
                let len: usize = it.next().unwrap_or("1").parse().unwrap_or(0);
                if len > 0 {
                    ranges.push((start, start + len - 1));
                }
            }
        }
        ranges
    }

    /// Body line ranges (1-based, LANE-TIP file) of each cited
    /// function signature: from the `    pub fn <sig>` line to the
    /// next line that is exactly `    }` (the file's own 4-column
    /// method close).
    fn fn_windows(lane_src: &str, sigs: &[&str]) -> Vec<(usize, usize)> {
        let mut windows = Vec::new();
        for sig in sigs {
            let start = lane_src
                .lines()
                .position(|l| l.contains(sig))
                .unwrap_or_else(|| panic!("signature `{sig}` missing on lane tip"))
                + 1;
            let end = lane_src
                .lines()
                .skip(start)
                .position(|l| l.trim_end() == "    }")
                .map(|i| start + i + 1)
                .unwrap_or_else(|| panic!("`{sig}` body never closes at 4-col `}}`"));
            windows.push((start, end));
        }
        windows
    }

    /// The lane row text in TRACK-U (`| <lane> | ...`), or "".
    fn tracker_row<'a>(ledger: &'a str, lane: &str) -> &'a str {
        ledger
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    // ---------------------------------------------------------------
    // Host-behavioral drive -- the real veridian-vfs-proto crate.
    // ---------------------------------------------------------------
    //
    // The lane's grant confines crate edits to the cited functions, so
    // the behavioral fixtures cannot live in the crate's own `mod
    // tests` -- they drive the public API from a generated scratch
    // crate under `std::env::temp_dir()` instead. The scratch dir sits
    // OUTSIDE the repo on purpose: the workspace's
    // `.cargo/config.toml` pins `build-std = ["core", "alloc",
    // "compiler_builtins"]`, under which a host `cargo test`/`cargo
    // run` builds `core` twice (duplicate lang item E0152) -- a /tmp
    // manifest dir never sees that config. The path dependency still
    // compiles the lane's real sources.

    /// Scratch-crate manifest; `__CRATE__` binds the lane worktree's
    /// crate directory.
    const HARNESS_TOML: &str = r#"[package]
name = "w25vfs-mock-harness"
version = "0.1.0"
edition = "2021"

[workspace]

[dependencies]
veridian-vfs-proto = { path = "__CRATE__" }
"#;

    /// Scenario source -- mirrors the crate's own `mod tests`
    /// fixtures (setup_server / np / create_dir+create_file), driving
    /// only public items. Each case prints `<name>=<result>` lines the
    /// pins assert on; an unexpected path exits non-zero.
    const HARNESS_RS: &str = r##"use veridian_vfs_proto::error::VfsError;
use veridian_vfs_proto::fs_mock::{
    InMemoryMockFs, VFS_MOCK_MAX_DIR_ENTRIES, VFS_MOCK_MAX_FILE_DATA, VFS_MOCK_MAX_FILE_SIZE,
};
use veridian_vfs_proto::ipc::{OpenRequest, RenameRequest, VfsMessageHeader, VfsOpcode};
use veridian_vfs_proto::mount::MountFlags;
use veridian_vfs_proto::namespace::NamespaceFlags;
use veridian_vfs_proto::path::{normalize_path_bytes, NormalizedPath};
use veridian_vfs_proto::security::{VfsCredentials, SYSTEM_GROUP_ID, SYSTEM_PRINCIPAL_ID};
use veridian_vfs_proto::server::{MockFsDriver, VfsServer};
use veridian_vfs_proto::types::{FileMode, OpenFlags, PathRef, ProcessId};
use veridian_vfs_proto::{FsDriverId, VfsRights};

fn np(s: &str) -> NormalizedPath {
    normalize_path_bytes(s.as_bytes()).unwrap()
}

/// F-VFS-1: rename inside a FULL directory must succeed (net entry
/// delta zero) while a cross-dir rename INTO a full directory still
/// answers NoSpace.
fn rename_same_dir() {
    let mut fs = InMemoryMockFs::new();
    fs.create_dir(
        &np("/d"),
        FileMode::new_directory(0o755),
        SYSTEM_PRINCIPAL_ID,
        SYSTEM_GROUP_ID,
    )
    .unwrap();
    fs.create_dir(
        &np("/e"),
        FileMode::new_directory(0o755),
        SYSTEM_PRINCIPAL_ID,
        SYSTEM_GROUP_ID,
    )
    .unwrap();
    for i in 0..VFS_MOCK_MAX_DIR_ENTRIES {
        // Empty initial data keeps the data-slot pool out of the
        // fixture -- the capacity under test is the directory's
        // 8-entry child list, not the shared data pool.
        fs.create_file(
            &np(&format!("/d/f{i}")),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
    }
    fs.create_file(
        &np("/e/x"),
        FileMode::new_regular(0o644),
        b"",
        SYSTEM_PRINCIPAL_ID,
        SYSTEM_GROUP_ID,
    )
    .unwrap();

    // Same-dir rename at capacity: the fix admits it.
    let same = match fs.rename(&np("/d/f0"), &np("/d/g0")) {
        Ok(()) => "OK".to_string(),
        Err(e) => format!("{e:?}"),
    };
    let moved_ok = !fs.exists(&np("/d/f0")) && fs.exists(&np("/d/g0"));
    println!("SAME_DIR={same} MOVED={moved_ok}");

    // Cross-dir rename INTO the full dir still refuses NoSpace.
    let full = match fs.rename(&np("/e/x"), &np("/d/y")) {
        Ok(()) => "OK".to_string(),
        Err(e) => format!("{e:?}"),
    };
    println!("FULL_TARGET={full}");
}

/// F-VFS-2: a FileTooLarge write leaves node state AND the data-slot
/// pool untouched -- asserted as whole-fs equality (PartialEq covers
/// nodes + data_slots).
fn write_refused() {
    let mut fs = InMemoryMockFs::new();
    let id = fs
        .create_file(
            &np("/f"),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
    let fresh = fs.clone();
    let big = [0u8; VFS_MOCK_MAX_FILE_SIZE + 1];
    let refused = match fs.write_data(id, 0, &big) {
        Ok(n) => format!("WROTE {n}"),
        Err(e) => format!("{e:?}"),
    };
    let idx = fs.get_node(id).unwrap().data_idx;
    println!(
        "REFUSED={refused} UNCHANGED={} DATA_IDX={idx} SENTINEL={}",
        fs == fresh,
        VFS_MOCK_MAX_FILE_DATA
    );

    // A slot that was already associated stays put: refuse an
    // oversize write onto a file that already holds data.
    fs.write_data(id, 0, b"hi").unwrap();
    let holding = fs.clone();
    let refused2 = match fs.write_data(id, (VFS_MOCK_MAX_FILE_SIZE - 4) as u64, &[7u8; 16]) {
        Ok(n) => format!("WROTE {n}"),
        Err(e) => format!("{e:?}"),
    };
    println!("REFUSED2={refused2} UNCHANGED2={}", fs == holding);
}

fn server_fixture() -> (VfsServer, ProcessId, veridian_vfs_proto::namespace::NamespaceId) {
    let mut srv = VfsServer::new();
    let pid = ProcessId::new(1);
    let ns_id = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
    srv.bind_process_to_namespace(pid, ns_id).unwrap();
    srv.register_driver(FsDriverId(10), MockFsDriver::new())
        .unwrap();
    srv.bind_process_credentials(
        pid,
        VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
    )
    .unwrap();
    (srv, pid, ns_id)
}

fn rename_req(pid: ProcessId, rid: u64) -> RenameRequest {
    RenameRequest {
        header: VfsMessageHeader::new(VfsOpcode::Rename, rid, pid, RenameRequest::payload_size()),
        old_path: PathRef::new(0x1000, 9),
        new_path: PathRef::new(0x1100, 9),
        flags: 0,
        _pad: [0; 4],
    }
}

fn open_req(pid: ProcessId, rid: u64, len: u32, flags: OpenFlags) -> OpenRequest {
    OpenRequest {
        header: VfsMessageHeader::new(VfsOpcode::Open, rid, pid, OpenRequest::payload_size()),
        path: PathRef::new(0x1000, len),
        flags,
        mode: FileMode::new_regular(0o644),
        _pad: [0; 2],
    }
}

/// F-VFS-3: two mounts on ONE driver are still a boundary -- rename
/// across them answers CrossDevice; a same-mount rename proceeds.
fn cross_mount() {
    let (mut srv, pid, ns_id) = server_fixture();
    srv.mount_in_namespace(ns_id, np("/m1"), FsDriverId(10), MountFlags::empty())
        .unwrap();
    srv.mount_in_namespace(ns_id, np("/m2"), FsDriverId(10), MountFlags::empty())
        .unwrap();
    {
        let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
        fs.create_dir(
            &np("/sub"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.create_file(
            &np("/sub/f"),
            FileMode::new_regular(0o644),
            b"x",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
    }
    let cross = srv.handle_rename(&rename_req(pid, 1), b"/m1/sub/f", b"/m2/sub/f");
    println!("CROSS_MOUNT={:?}", cross.header.result);
    let same = srv.handle_rename(&rename_req(pid, 2), b"/m1/sub/f", b"/m1/sub/g");
    println!("SAME_MOUNT={:?}", same.header.result);
}

/// F-VFS-4: a raw trailing slash demands a directory target --
/// file + slash answers NotDirectory, dir + slash + DIRECTORY flag
/// opens cleanly, and a trailing-slash CREATE on a missing name
/// answers NotFound (open(2) cannot create a directory).
fn trailing_slash() {
    let (mut srv, pid, _ns_id) = server_fixture();
    srv.mount_in_namespace(_ns_id, np("/"), FsDriverId(10), MountFlags::empty())
        .unwrap();
    {
        let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
        fs.create_dir(
            &np("/d"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.create_file(
            &np("/f"),
            FileMode::new_regular(0o644),
            b"x",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
    }
    let slash_file = srv.handle_open(&open_req(pid, 1, 3, OpenFlags::RDONLY), b"/f/");
    println!("SLASH_FILE={:?}", slash_file.header.result);
    let slash_dir = srv.handle_open(
        &open_req(pid, 2, 3, OpenFlags::RDONLY | OpenFlags::DIRECTORY),
        b"/d/",
    );
    println!("SLASH_DIR={:?}", slash_dir.header.result);
    let plain_file = srv.handle_open(&open_req(pid, 3, 2, OpenFlags::RDONLY), b"/f");
    println!("PLAIN_FILE={:?}", plain_file.header.result);
    let slash_create = srv.handle_open(
        &open_req(pid, 4, 6, OpenFlags::RDWR | OpenFlags::CREATE),
        b"/nope/",
    );
    println!("SLASH_CREATE={:?}", slash_create.header.result);
}

fn main() {
    let case = std::env::args().nth(1).expect("case arg");
    match case.as_str() {
        "rename" => rename_same_dir(),
        "write" => write_refused(),
        "mount" => cross_mount(),
        "slash" => trailing_slash(),
        other => {
            eprintln!("unknown case {other}");
            std::process::exit(2);
        }
    }
    // Silence unused-import warnings in cases that need fewer items.
    let _ = VfsError::NotFound;
}
"##;

    /// Materialize + build the scratch harness once per suite run;
    /// returns the harness dir. Serialized under TEST_LOCK because
    /// cargo locks the shared target dir.
    fn harness_dir() -> &'static std::path::PathBuf {
        static DIR: OnceLock<std::path::PathBuf> = OnceLock::new();
        DIR.get_or_init(|| {
            let dir = std::env::temp_dir().join("w25-vfs-mock-harness");
            let src_dir = dir.join("src");
            std::fs::create_dir_all(&src_dir).unwrap();
            let toml = HARNESS_TOML.replace(
                "__CRATE__",
                &repo_root()
                    .join("crates/veridian-vfs-core")
                    .to_string_lossy(),
            );
            std::fs::write(dir.join("Cargo.toml"), toml).unwrap();
            std::fs::write(src_dir.join("main.rs"), HARNESS_RS).unwrap();
            let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let build = Command::new("cargo")
                .args(["build", "--quiet"])
                .current_dir(&dir)
                .env("RUSTUP_TOOLCHAIN", "nightly-2026-09-02")
                .env("CARGO_TARGET_DIR", dir.join("target"))
                .output()
                .expect("cargo build runs");
            assert!(
                build.status.success(),
                "vfs harness failed to build: {}",
                String::from_utf8_lossy(&build.stderr)
            );
            dir
        })
    }

    /// `cargo run -- <case>` on the built harness; stdout.
    fn vfs_case(case: &str) -> String {
        let dir = harness_dir();
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let run = Command::new("cargo")
            .args(["run", "--quiet", "--", case])
            .current_dir(dir.as_path())
            .env("RUSTUP_TOOLCHAIN", "nightly-2026-09-02")
            .env("CARGO_TARGET_DIR", dir.join("target"))
            .env("RUST_MIN_STACK", "33554432")
            .output()
            .expect("cargo run works");
        assert!(
            run.status.success(),
            "harness case {case} failed: {}",
            String::from_utf8_lossy(&run.stderr)
        );
        String::from_utf8(run.stdout).unwrap()
    }

    // ---------------------------------------------------------------
    // F-VFS-1 -- same-parent rename skips the capacity gate.
    // ---------------------------------------------------------------

    /// The room check fires only when the destination dir actually
    /// grows: `old_parent_id` is read BEFORE `check_dir_has_room`,
    /// and the check sits inside an `old_parent_id != new_parent_id`
    /// guard. Collision/integrity checks stay ahead of it.
    #[test]
    fn f_vfs_1_capacity_gate_scoped_to_growth() {
        let lane = lane_file(FS_MOCK);
        let body = between(&lane, "pub fn rename(", "fn alloc_node(");
        let read_old = pos(body, "let old_parent_id");
        let room = pos(body, "self.check_dir_has_room(new_parent_id)?;");
        assert!(
            read_old < room,
            "old_parent_id must be recorded before the room check"
        );
        assert!(
            body.contains("if old_parent_id != new_parent_id"),
            "the room check lost its same-parent guard"
        );
        // The guard wraps the check, nothing else: the line after the
        // check closes the guard block.
        let flat_body = flat(body);
        assert!(
            flat_body.contains(
                "ifold_parent_id!=new_parent_id{self.check_dir_has_room(new_parent_id)?;}"
            ),
            "guard no longer wraps exactly the room check"
        );
        // Integrity checks intact: root refusal, same-path no-op,
        // dir-into-itself refusal, AlreadyExists -- all precede the gate.
        for needle in [
            "old_path.is_root() || new_path.is_root()",
            "if old_path == new_path",
            "new_path.starts_with(old_path)",
            "Err(VfsError::AlreadyExists)",
        ] {
            assert!(body.contains(needle), "rename lost `{needle}`");
            assert!(pos(body, needle) < room, "`{needle}` moved past the gate");
        }
        // add_child still links the moved node under the new parent.
        assert!(body.contains("self.add_child(new_parent_id, old_id)?"));
    }

    /// Behavioral: /d at VFS_MOCK_MAX_DIR_ENTRIES capacity, rename
    /// f0 -> g0 inside /d succeeds and moves the entry; a cross-dir
    /// rename into the still-full /d answers NoSpace.
    #[test]
    fn f_vfs_1_drive_same_dir_rename_at_capacity() {
        let out = vfs_case("rename");
        assert!(
            out.contains("SAME_DIR=OK MOVED=true"),
            "same-dir rename at capacity refused: {out}"
        );
        assert!(
            out.contains("FULL_TARGET=NoSpace"),
            "rename into a full dir must still answer NoSpace: {out}"
        );
    }

    // ---------------------------------------------------------------
    // F-VFS-2 -- range check precedes allocation.
    // ---------------------------------------------------------------

    /// `write_data` computes `end` and refuses FileTooLarge BEFORE
    /// `alloc_data_slot` runs: on the refused path the node keeps
    /// `data_idx >= NO_DATA_SLOT` and the pool is untouched. The
    /// IsDirectory precedence is preserved (the node-kind check still
    /// runs first).
    #[test]
    fn f_vfs_2_range_check_before_alloc() {
        let lane = lane_file(FS_MOCK);
        let body = between(&lane, "pub fn write_data(", "pub fn append_data(");
        let kind_check = pos(body, "Err(VfsError::IsDirectory)");
        let range_check = pos(body, "if end > VFS_MOCK_MAX_FILE_SIZE as u64");
        let alloc = pos(body, "self.alloc_data_slot(id)?");
        assert!(
            kind_check < range_check && range_check < alloc,
            "order must be kind-check -> range-check -> alloc"
        );
        assert!(
            body.contains("return Err(VfsError::FileTooLarge);"),
            "FileTooLarge refusal missing"
        );
        // The stamp `node.data_idx = slot_idx` only runs after the
        // range check (inside the needs_alloc arm).
        let stamp = pos(body, "node.data_idx = slot_idx;");
        assert!(
            range_check < stamp,
            "data_idx must not be stamped before the range check"
        );
    }

    /// Behavioral: a 257-byte write at offset 0 onto a slotless file
    /// answers FileTooLarge and leaves the WHOLE fs unchanged (nodes +
    /// data-slot pool), `data_idx` still at the NO_DATA_SLOT sentinel;
    /// an oversize write onto a file already holding data likewise
    /// leaves the fs untouched.
    #[test]
    fn f_vfs_2_drive_refused_write_leaves_pool_unchanged() {
        let out = vfs_case("write");
        assert!(
            out.contains("REFUSED=FileTooLarge UNCHANGED=true DATA_IDX=8 SENTINEL=8"),
            "refused write leaked state: {out}"
        );
        assert!(
            out.contains("REFUSED2=FileTooLarge UNCHANGED2=true"),
            "oversize write onto a holding file mutated state: {out}"
        );
    }

    // ---------------------------------------------------------------
    // F-VFS-3 -- mount identity, not driver identity.
    // ---------------------------------------------------------------

    /// `handle_rename` gates on `old_res.mount_id != new_res.mount_id`
    /// and no longer consults driver_id for the boundary check.
    #[test]
    fn f_vfs_3_mount_identity_gates_rename() {
        let lane = lane_file(SERVER_RS);
        let body = between(&lane, "pub fn handle_rename(", "fn mk_err_open(");
        assert!(
            body.contains("if old_res.mount_id != new_res.mount_id"),
            "the cross-mount gate lost mount_id identity"
        );
        assert!(
            body.contains("return self.mk_err_rename(req, VfsError::CrossDevice);"),
            "CrossDevice refusal missing"
        );
        assert!(
            !body.contains("old_res.driver_id != new_res.driver_id"),
            "driver identity still stands in for the mount boundary"
        );
        // Both read-only arms still gate the mutation.
        assert!(body.contains("old_res.is_read_only() || new_res.is_read_only()"));
    }

    /// Behavioral: /m1 + /m2 mounted on ONE driver -- /m1/sub/f ->
    /// /m2/sub/f answers CrossDevice while /m1/sub/f -> /m1/sub/g
    /// proceeds.
    #[test]
    fn f_vfs_3_drive_cross_mount_same_driver_refused() {
        let out = vfs_case("mount");
        assert!(
            out.contains("CROSS_MOUNT=VfsResultCode(-40)"),
            "cross-mount rename on one driver not refused: {out}"
        );
        assert!(
            out.contains("SAME_MOUNT=VfsResultCode(0)"),
            "same-mount rename regressed: {out}"
        );
    }

    // ---------------------------------------------------------------
    // F-VFS-4 -- requires_directory carried through normalization.
    // ---------------------------------------------------------------

    /// `handle_open` reads the trailing slash off the RAW bytes before
    /// `normalize_path_bytes` strips it, then enforces it
    /// post-resolution: an existing non-directory answers NotDirectory
    /// and the CREATE arm answers NotFound. `normalize_path_bytes`
    /// itself still strips trailing slashes (contract preserved).
    #[test]
    fn f_vfs_4_requires_directory_carried() {
        let lane = lane_file(SERVER_RS);
        let body = between(&lane, "pub fn handle_open(", "pub fn handle_close(");
        let detect = pos(
            body,
            "let requires_directory = path_bytes.last() == Some(&b'/');",
        );
        let normalize = pos(body, "normalize_path_bytes(path_bytes)");
        assert!(
            detect < normalize,
            "requires_directory must be read before normalization"
        );
        let enotdir = pos(
            body,
            "return self.mk_err_open(req, VfsError::NotDirectory);",
        );
        let create_arm = pos(body, "} else if req.flags.is_create()");
        let enoent = pos(body, "return self.mk_err_open(req, VfsError::NotFound);");
        assert!(normalize < enotdir, "ENOTDIR check must run post-resolve");
        assert!(
            create_arm < enoent && enoent < pos(body, "let parent = match rel.parent()"),
            "the NotFound refusal must sit inside the CREATE arm"
        );
        // The check consults the resolved node's kind.
        assert!(
            body.contains("resolved_is_dir"),
            "the directory proof is not consulted"
        );
        // Normalization contract preserved (path.rs untouched by the
        // fix): trailing slashes still strip.
        let path_src = lane_file(PATH_RS);
        assert!(
            path_src.contains("Trailing slashes are removed"),
            "normalize_path_bytes lost the trailing-slash contract"
        );
    }

    /// Behavioral: /f/ -> NotDirectory, /d/ with DIRECTORY -> ok,
    /// /f without slash -> ok (regression control), /nope/ + CREATE
    /// -> NotFound.
    #[test]
    fn f_vfs_4_drive_trailing_slash_enforces_directory() {
        let out = vfs_case("slash");
        assert!(
            out.contains("SLASH_FILE=VfsResultCode(-4)"),
            "file + trailing slash must answer NotDirectory: {out}"
        );
        assert!(
            out.contains("SLASH_DIR=VfsResultCode(0)"),
            "dir + trailing slash + DIRECTORY must open: {out}"
        );
        assert!(
            out.contains("PLAIN_FILE=VfsResultCode(0)"),
            "no-slash open regressed: {out}"
        );
        assert!(
            out.contains("SLASH_CREATE=VfsResultCode(-1)"),
            "trailing-slash create must answer NotFound: {out}"
        );
    }

    // ---------------------------------------------------------------
    // Scope + bookkeeping.
    // ---------------------------------------------------------------

    /// The lane delta is confined to the declared surfaces, and every
    /// added line inside the crate lands inside one of the four cited
    /// functions (rename, write_data, handle_rename, handle_open) --
    /// computed on the LANE-TIP files, not the merged tree.
    #[test]
    fn fix_scope_cited_functions_only() {
        // No kernel/src-adjacent production bytes at all.
        let ksrc = diff_names(BASE, &["kernel/src", "shared", "libveridian", "init/src"]);
        assert!(
            ksrc.is_empty(),
            "kernel-src bytes touched outside the crate grant: {ksrc:?}"
        );
        let declared = [
            FS_MOCK,
            SERVER_RS,
            TRACKER,
            LIB_RS,
            SELF_RS,
            LANE_DOC,
            SIDECAR,
            ".gitignore",
        ];
        for f in diff_names(BASE, &["."]) {
            if f.starts_with(EVID_DIR) {
                continue;
            }
            assert!(
                declared.contains(&f.as_str()),
                "undeclared file in the lane delta: {f}"
            );
        }
        // Crate added lines confined to the cited function windows.
        for (path, sigs) in [
            (
                FS_MOCK,
                vec!["pub fn rename(", "pub fn write_data("] as Vec<&str>,
            ),
            (
                SERVER_RS,
                vec!["pub fn handle_rename(", "pub fn handle_open("],
            ),
        ] {
            let windows = fn_windows(&lane_file(path), &sigs);
            for (lo, hi) in added_ranges(BASE, path) {
                assert!(
                    windows.iter().any(|(s, e)| *s <= lo && hi <= *e),
                    "{path}: added lines {lo}..{hi} outside the cited functions"
                );
            }
        }
    }

    /// The lane's own bookkeeping: TRACK-U END row, lib.rs x3
    /// admits (sorted MODS + pair-adjacent ROWS + END decl),
    /// lane doc + sidecar authored, .gitignore negations,
    /// US-ASCII on authored surfaces.
    #[test]
    fn fix_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-vfs-mock |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = tracker_row(&ledger, "w25-vfs-mock");
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_vfs_mock;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_fix_vfs_mock;"), "lane decl absent");
        assert!(lib.contains("\"r_fix_vfs_mock\""), "MODS admit");
        assert!(lib.contains("\"| w25-vfs-mock |\""), "ROWS admit");
        // MODS seat: the r_fix_* run seats each new fix pin at the
        // run's end -- "r_fix_vmm_destroy" < "r_fix_vfs_mock" < "r_fp1".
        let mine = line_idx(&lib, "\"r_fix_vfs_mock\"");
        let prev = line_idx(&lib, "\"r_fix_vmm_destroy\"");
        let next = line_idx(&lib, "\"r_fp1\"");
        assert!(prev < mine && mine < next, "MODS insert out of the fix run");
        // Sorted ROWS seat: "| corr-w25-vfs-links |" <
        // "| w25-vfs-mock |" < "| w25-vmm-atomicity |".
        let my_row = line_idx(&lib, "\"| w25-vfs-mock |\"");
        let prev_row = line_idx(&lib, "\"| corr-w25-vfs-links |\"");
        let next_row = line_idx(&lib, "\"| w25-vmm-atomicity |\"");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted"
        );
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let doc = read_anchor(LANE_DOC);
        for id in ["F-VFS-1", "F-VFS-2", "F-VFS-3", "F-VFS-4", "w25-vfs-mock"] {
            assert!(doc.contains(id), "lane doc missing {id}");
        }
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_fix_vfs_mock") || l.contains("w25-vfs-mock"))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
        let ignore = std::fs::read_to_string(repo_root().join(".gitignore")).unwrap();
        for needle in [
            "!kernel/logs/w25-vfs-mock/**/*.log",
            "!kernel/logs/w25-vfs-mock/**/*.txt",
            "!kernel/logs/solo-integration/w25-vfs-mock.cmd.txt",
        ] {
            assert!(ignore.contains(needle), ".gitignore missing {needle}");
        }
    }
}
