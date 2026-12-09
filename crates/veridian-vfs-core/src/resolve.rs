//! Host-testable path resolution used before `open`/`stat`.
//!
//! [`resolve_path_bytes`] is the single syntactic gate every path-based
//! client call must pass before any FD is allocated or any transport
//! request is sent: on fault it returns without observable side effects
//! (no FD, no IPC), so client FD counts and transport op counts are
//! unchanged.  On success it yields the [`NormalizedPath`] the server
//! will act on.
//!
//! # Contract (Lane 2 Wave-7, pinned by the tests below)
//!
//! Pure lexical resolution over byte slices — no filesystem, mount
//! table, namespace, or symlink lookup; no heap, no `unwrap`, no panic:
//!
//! - Empty input, or input that normalises to empty (`"."`, `"a/.."`),
//!   fails with [`VfsError::EmptyPath`].
//! - Input longer than [`VFS_MAX_PATH_LEN`], a component longer than
//!   [`VFS_MAX_COMPONENT_LEN`], or more than
//!   [`VFS_MAX_PATH_COMPONENTS`] components fails with
//!   [`VfsError::PathTooLong`].  Exactly-at-limit inputs pass.
//! - An embedded NUL byte fails with [`VfsError::NulInPath`].
//! - An embedded ASCII control character (`< 0x20`) fails with
//!   [`VfsError::ControlInPath`].
//! - `..` above the root **stays at the root and never escapes**:
//!   absolute paths clamp (`/..` → `/`, `/../a` → `/a`).
//! - A relative path that climbs above its base (`../a`, `..`) fails
//!   with [`VfsError::PathEscapesRoot`]: with no root to clamp to it
//!   would escape.
//! - `.` components vanish; a trailing `/.` resolves to the parent
//!   (`/a/b/.` → `/a/b`, `/.` → `/`).
//! - Doubled and trailing slashes are collapsed (`/a//b/` → `/a/b`);
//!   root `/` is preserved.
//!
//! `stat` takes an already-open FD rather than a path, so no
//! resolution applies to it; its failure-without-side-effects
//! invariant is pinned by the existing client tests.

#[cfg(test)]
extern crate std;

use crate::error::VfsResult;
use crate::path::{normalize_inner, NormalizedPath};

/// Resolve a raw path byte slice for `open` and friends.
///
/// Thin wrapper over the shared normalisation engine that maps each
/// [`crate::path`] fault to its own distinct [`VfsError`]: one error
/// per fault class.  Pure, panic-free, heap-free.
pub fn resolve_path_bytes(input: &[u8]) -> VfsResult<NormalizedPath> {
    normalize_inner(input).map_err(|fault| fault.to_resolve_error())
}

// ===========================================================================
// Host tests: Lane 2 Wave-7 path-resolution matrix.
// ===========================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    use crate::client::VfsClient;
    use crate::error::VfsError;
    use crate::mock_transport::{MockVfsTransport, VfsTransport};
    use crate::path::{VFS_MAX_COMPONENT_LEN, VFS_MAX_PATH_COMPONENTS, VFS_MAX_PATH_LEN};
    use crate::types::{FileMode, OpenFlags, ProcessId};

    // -- helpers -----------------------------------------------------------

    fn r(input: &[u8]) -> NormalizedPath {
        resolve_path_bytes(input).unwrap()
    }

    fn fault(input: &[u8]) -> VfsError {
        resolve_path_bytes(input).unwrap_err()
    }

    /// A `VFS_MAX_PATH_LEN + extra`-byte already-normal path: 17
    /// components (fifteen 255-byte plus 200-byte plus
    /// `(54 + extra)`-byte), every one within the component limits and
    /// the count far below the component-count limit, so only the
    /// total-length rule can fire.  `extra = 0` is exactly at the limit.
    fn total_len_path(extra: usize) -> Vec<u8> {
        let mut path = Vec::new();
        for _ in 0..15usize {
            path.push(b'/');
            path.extend(core::iter::repeat(b'a').take(255));
        }
        path.push(b'/');
        path.extend(core::iter::repeat(b'a').take(200));
        path.push(b'/');
        path.extend(core::iter::repeat(b'a').take(54 + extra));
        path
    }

    // -- success matrix ----------------------------------------------------

    #[test]
    fn test_resolve_root_preserved() {
        let p = r(b"/");
        assert!(p.is_root());
    }

    #[test]
    fn test_resolve_doubled_and_trailing_slashes_collapsed() {
        assert_eq!(r(b"/a//b///c/").as_bytes(), b"/a/b/c");
        assert_eq!(r(b"/////").as_bytes(), b"/");
    }

    #[test]
    fn test_resolve_trailing_dot_slash() {
        assert_eq!(r(b"/a/b/.").as_bytes(), b"/a/b");
        assert_eq!(r(b"/a/./b").as_bytes(), b"/a/b");
        assert!(r(b"/.").is_root());
        assert!(r(b"/./").is_root());
    }

    #[test]
    fn test_resolve_dotdot_clamps_at_root_never_escapes() {
        assert!(r(b"/..").is_root());
        assert_eq!(r(b"/../a").as_bytes(), b"/a");
        assert_eq!(r(b"/a/../../b").as_bytes(), b"/b");
        assert!(r(b"/../../..").is_root());
        assert_eq!(r(b"/a/b/../c").as_bytes(), b"/a/c");
    }

    #[test]
    fn test_resolve_exact_limit_passes() {
        let path = total_len_path(0);
        assert_eq!(path.len(), VFS_MAX_PATH_LEN);
        let p = r(&path);
        assert_eq!(p.len(), VFS_MAX_PATH_LEN);
        assert_eq!(p.as_bytes(), path.as_slice());
    }

    #[test]
    fn test_resolve_limit_plus_one_fails() {
        let path = total_len_path(1);
        assert_eq!(path.len(), VFS_MAX_PATH_LEN + 1);
        assert_eq!(fault(&path), VfsError::PathTooLong);
    }

    #[test]
    fn test_resolve_component_len_boundary() {
        let mut ok = b"/".to_vec();
        ok.extend(core::iter::repeat(b'a').take(VFS_MAX_COMPONENT_LEN));
        assert_eq!(r(&ok).as_bytes(), ok.as_slice());
        ok.push(b'a');
        assert_eq!(fault(&ok), VfsError::PathTooLong);
    }

    #[test]
    fn test_resolve_component_count_boundary() {
        let mut ok = b"/".to_vec();
        for _ in 0..VFS_MAX_PATH_COMPONENTS {
            ok.extend_from_slice(b"a/");
        }
        assert_eq!(r(&ok).components().count(), VFS_MAX_PATH_COMPONENTS);
        ok.extend_from_slice(b"a/");
        assert_eq!(fault(&ok), VfsError::PathTooLong);
    }

    // -- fault matrix: one DISTINCT error per class ------------------------

    #[test]
    fn test_resolve_empty_path() {
        assert_eq!(fault(b""), VfsError::EmptyPath);
        assert_eq!(fault(b"."), VfsError::EmptyPath);
        assert_eq!(fault(b"a/.."), VfsError::EmptyPath);
    }

    #[test]
    fn test_resolve_embedded_nul() {
        assert_eq!(fault(b"/a/\0/b"), VfsError::NulInPath);
        assert_eq!(fault(b"\0"), VfsError::NulInPath);
    }

    #[test]
    fn test_resolve_relative_escape_rejected() {
        assert_eq!(fault(b"../a"), VfsError::PathEscapesRoot);
        assert_eq!(fault(b".."), VfsError::PathEscapesRoot);
    }

    #[test]
    fn test_resolve_control_char_distinct() {
        // Every byte < 0x20 except NUL (0x00, pinned to NulInPath above)
        // is the control fault class: SOH, unit separator, TAB, ESC.
        assert_eq!(fault(b"/a/\x01/b"), VfsError::ControlInPath);
        assert_eq!(fault(b"/a/\x1f/b"), VfsError::ControlInPath);
        assert_eq!(fault(b"/a/\tb"), VfsError::ControlInPath);
        assert_eq!(fault(b"\x1b[31m"), VfsError::ControlInPath);
        assert_ne!(VfsError::ControlInPath, VfsError::InvalidPath);
        assert_eq!(
            VfsError::ControlInPath.to_result_code(),
            crate::error::VfsResultCode(-48)
        );
    }

    #[test]
    fn test_resolve_is_idempotent_including_root_clamp() {
        // Re-normalising a resolved path yields the same bytes, so a
        // server that re-normalises (in-process `read_path`) acts on
        // exactly what `open_bytes` resolved — for absolute root-clamp
        // cases and relative paths alike.  Invariant behind the pin:
        // output has no empty, `.`, or `..` components, no doubled or
        // trailing slash (except root `/`), and only bytes that already
        // passed the NUL/control scan within the length limits, so the
        // engine accepts it unchanged.
        let valid: &[&[u8]] = &[
            b"/",
            b"/////",
            b"/a//b///c/",
            b"/a/./b",
            b"/a/b/.",
            b"/.",
            b"/..",
            b"/../a",
            b"/a/../../b",
            b"/a/b/../c",
            b"/a/b/c",
            b"a/b/c",
            b"./a/b",
            b"a/b/..",
            b"a/b/c/../../d",
            b"hello.txt",
            b"/hello.txt",
        ];
        for input in valid {
            let once = r(input);
            let twice = r(once.as_bytes());
            assert_eq!(twice.as_bytes(), once.as_bytes(), "input {input:?}");
            let legacy = crate::path::normalize_path_bytes(once.as_bytes()).unwrap();
            assert_eq!(legacy.as_bytes(), once.as_bytes(), "input {input:?}");
        }
    }

    #[test]
    fn test_resolve_errors_are_distinct() {
        let errors = [
            VfsError::EmptyPath,
            VfsError::PathTooLong,
            VfsError::NulInPath,
            VfsError::PathEscapesRoot,
            VfsError::ControlInPath,
            VfsError::InvalidPath,
        ];
        for i in 0..errors.len() {
            for j in 0..errors.len() {
                assert_eq!(i == j, errors[i] == errors[j]);
                assert_eq!(i == j, errors[i].to_result_code() == errors[j].to_result_code());
            }
            assert!(VfsError::from_result_code(errors[i].to_result_code()) == Some(errors[i]));
        }
    }

    // -- zero observable allocation per rejected resolve -------------------

    /// Test transport that counts `open` requests and records the exact
    /// path bytes the client put on the wire; every rejected resolve
    /// must leave the count (and the client FD table) untouched.
    struct CountingTransport {
        inner: MockVfsTransport,
        open_calls: usize,
        last_open_path: Vec<u8>,
    }

    impl CountingTransport {
        fn new() -> Self {
            Self {
                inner: MockVfsTransport::new(),
                open_calls: 0,
                last_open_path: Vec::new(),
            }
        }
    }

    impl VfsTransport for CountingTransport {
        fn send_open(&mut self, req: &crate::ipc::OpenRequest) -> crate::ipc::OpenResponse {
            self.open_calls += 1;
            // `open`/`open_bytes` guarantee a valid ptr/len for the
            // duration of this synchronous call.
            let seen = unsafe {
                core::slice::from_raw_parts(req.path.ptr as *const u8, req.path.len as usize)
            };
            self.last_open_path = seen.to_vec();
            self.inner.send_open(req)
        }
        fn send_close(&mut self, req: &crate::ipc::CloseRequest) -> crate::ipc::CloseResponse {
            self.inner.send_close(req)
        }
        fn send_read(&mut self, req: &crate::ipc::ReadRequest) -> crate::ipc::ReadResponse {
            self.inner.send_read(req)
        }
        fn send_write(&mut self, req: &crate::ipc::WriteRequest) -> crate::ipc::WriteResponse {
            self.inner.send_write(req)
        }
        fn send_seek(&mut self, req: &crate::ipc::SeekRequest) -> crate::ipc::SeekResponse {
            self.inner.send_seek(req)
        }
        fn send_stat(&mut self, req: &crate::ipc::StatRequest) -> crate::ipc::StatResponse {
            self.inner.send_stat(req)
        }
        fn send_readdir(&mut self, req: &crate::ipc::ReadDirRequest) -> crate::ipc::ReadDirResponse {
            self.inner.send_readdir(req)
        }
        fn send_create(&mut self, req: &crate::ipc::CreateRequest) -> crate::ipc::CreateResponse {
            self.inner.send_create(req)
        }
        fn send_mkdir(&mut self, req: &crate::ipc::MkdirRequest) -> crate::ipc::MkdirResponse {
            self.inner.send_mkdir(req)
        }
        fn send_unlink(&mut self, req: &crate::ipc::UnlinkRequest) -> crate::ipc::UnlinkResponse {
            self.inner.send_unlink(req)
        }
        fn send_rmdir(&mut self, req: &crate::ipc::RmdirRequest) -> crate::ipc::RmdirResponse {
            self.inner.send_rmdir(req)
        }
        fn send_rename(&mut self, req: &crate::ipc::RenameRequest) -> crate::ipc::RenameResponse {
            self.inner.send_rename(req)
        }
        fn send_offer_handle(&mut self, req: &crate::ipc::OfferHandleRequest) -> crate::ipc::OfferHandleResponse {
            self.inner.send_offer_handle(req)
        }
        fn send_claim_handle(&mut self, req: &crate::ipc::ClaimHandleRequest) -> crate::ipc::ClaimHandleResponse {
            self.inner.send_claim_handle(req)
        }
        fn send_cancel_handle(&mut self, req: &crate::ipc::CancelHandleRequest) -> crate::ipc::CancelHandleResponse {
            self.inner.send_cancel_handle(req)
        }
        fn send_observe_handle_move(&mut self, req: &crate::ipc::ObserveHandleMoveRequest) -> crate::ipc::ObserveHandleMoveResponse {
            self.inner.send_observe_handle_move(req)
        }
        fn send_acknowledge_handle_move(&mut self, req: &crate::ipc::AcknowledgeHandleMoveRequest) -> crate::ipc::AcknowledgeHandleMoveResponse {
            self.inner.send_acknowledge_handle_move(req)
        }
        fn send_acknowledge_handle_claim(&mut self, req: &crate::ipc::AcknowledgeHandleClaimRequest) -> crate::ipc::AcknowledgeHandleClaimResponse {
            self.inner.send_acknowledge_handle_claim(req)
        }
    }

    fn open_client() -> VfsClient<CountingTransport> {
        VfsClient::new(ProcessId::new(1), CountingTransport::new())
    }

    #[test]
    fn test_rejected_resolve_allocates_nothing_observable() {
        let mut client = open_client();
        let bad: &[(&[u8], VfsError)] = &[
            (b"", VfsError::EmptyPath),
            (b".", VfsError::EmptyPath),
            (b"a/..", VfsError::EmptyPath),
            (b"/a/\0/b", VfsError::NulInPath),
            (b"/a/\x01/b", VfsError::ControlInPath),
            (b"/a/\x1f/b", VfsError::ControlInPath),
            (b"../a", VfsError::PathEscapesRoot),
            (b"..", VfsError::PathEscapesRoot),
        ];
        for (input, expect) in bad {
            let before_fds = client.open_fd_count();
            let before_calls = client.transport_mut().open_calls;
            let err = client.open_bytes(input, OpenFlags::READ, FileMode::empty()).unwrap_err();
            assert_eq!(err, *expect);
            assert_eq!(client.open_fd_count(), before_fds);
            assert_eq!(client.transport_mut().open_calls, before_calls);
        }
        // Overlong rejection allocates nothing either.
        let long = total_len_path(1);
        let before_fds = client.open_fd_count();
        let before_calls = client.transport_mut().open_calls;
        assert_eq!(
            client.open_bytes(&long, OpenFlags::READ, FileMode::empty()).unwrap_err(),
            VfsError::PathTooLong
        );
        assert_eq!(client.open_fd_count(), before_fds);
        assert_eq!(client.transport_mut().open_calls, before_calls);
        // No fault leaked state: the client still opens valid paths.
        let fd = client.open_bytes(b"/a/b", OpenFlags::READ, FileMode::empty()).unwrap();
        assert!(fd.is_valid());
        assert_eq!(client.open_fd_count(), 1);
        assert_eq!(client.transport_mut().open_calls, 1);
    }

    #[test]
    fn test_open_bytes_sends_resolved_path_not_original_slice() {
        // The server must see the canonical resolved bytes, never the
        // caller's original messy slice (root-clamp cases included).
        let cases: &[(&[u8], &[u8])] = &[
            (b"/a//b/../b", b"/a/b"),
            (b"/../a", b"/a"),
            (b"//a/./b/", b"/a/b"),
            (b"/a/../../b", b"/b"),
            (b"/////", b"/"),
            (b"/..", b"/"),
            (b"./hello.txt", b"hello.txt"),
            (b"a/b/../c", b"a/c"),
        ];
        for (input, expect_wire) in cases {
            let mut client = open_client();
            let fd = client.open_bytes(input, OpenFlags::READ, FileMode::empty()).unwrap();
            assert!(fd.is_valid());
            assert_eq!(client.transport_mut().last_open_path.as_slice(), *expect_wire, "input {input:?}");
            assert_eq!(client.transport_mut().open_calls, 1);
        }
    }
    // -- Lane 8 Wave-3 escape-attempt matrix (fresh verification of ------
    // -- the root-clamp contract on the integrated tip) -------------------
    //
    // Threat model: an attacker-controlled path must never resolve to a
    // location above its base. Absolute inputs clamp at `/`; relative
    // inputs that climb above their base are rejected. Encoded forms
    // (`%2e%2e`, `%2f`, backslash, overlong UTF-8 slash bytes) are NOT
    // separators or dots to this engine — there is no decoding layer in
    // the crate — so they survive as literal component bytes. Each
    // accepted output is additionally pinned to the invariant that no
    // emitted component is `.` or `..`.

    fn assert_no_dot_components(p: &NormalizedPath) {
        for comp in p.components() {
            assert_ne!(comp.as_bytes(), b".");
            assert_ne!(comp.as_bytes(), b"..");
        }
    }

    #[test]
    fn test_escape_absolute_dotdot_clamps_at_root() {
        for (input, expect) in [
            (b"/.." as &[u8], b"/" as &[u8]),
            (b"/../../..", b"/"),
            (b"/../a", b"/a"),
            (b"/a/b/../../..", b"/"),
            (b"//..//a", b"/a"),
            (b"/./../../a", b"/a"),
            (b"/a/./b/../../c", b"/c"),
            (b"/a/../../../b", b"/b"),
        ] {
            let p = r(input);
            assert_eq!(p.as_bytes(), expect, "input {input:?}");
            assert_no_dot_components(&p);
        }
        assert!(r(b"/..").is_root());
        assert!(r(b"/a/b/../../..").is_root());
    }

    #[test]
    fn test_escape_relative_dotdot_above_base_rejected() {
        for input in [
            b".." as &[u8],
            b"../a",
            b"../",
            b"..//a",
            b"../../etc/passwd",
            b"a/../../b",
            b"a/../..",
            b"./../a",
            b"a/b/../../../c",
            b"a/./../../b",
        ] {
            assert_eq!(
                fault(input),
                VfsError::PathEscapesRoot,
                "input {input:?}"
            );
        }
    }

    #[test]
    fn test_escape_relative_within_base_accepted_or_empty() {
        let p = r(b"a/../b");
        assert_eq!(p.as_bytes(), b"b");
        assert_no_dot_components(&p);
        // Climbing exactly to the base (not above it) normalises empty:
        // EmptyPath, never an escape and never a clamped absolute root.
        assert_eq!(fault(b"a/.."), VfsError::EmptyPath);
        assert_eq!(fault(b"a/b/../.."), VfsError::EmptyPath);
        assert_eq!(fault(b"./a/.."), VfsError::EmptyPath);
    }

    #[test]
    fn test_escape_dot_lookalike_components_are_plain_names() {
        for (input, expect) in [
            (b"/.../a" as &[u8], b"/.../a" as &[u8]),
            (b"/..a/b", b"/..a/b"),
            (b"/a../b", b"/a../b"),
            (b"/.a/b", b"/.a/b"),
            (b"/.. /a", b"/.. /a"),
            (b".../a", b".../a"),
        ] {
            let p = r(input);
            assert_eq!(p.as_bytes(), expect, "input {input:?}");
            assert_no_dot_components(&p);
        }
        // `..a` is a plain name a later `..` legitimately pops.
        assert_eq!(r(b"/..a/../b").as_bytes(), b"/b");
    }

    #[test]
    fn test_escape_encoded_separators_stay_literal() {
        // No percent-decoding exists in this crate: `%2e`/`%2f` bytes are
        // ordinary component bytes, so encoded traversal cannot form a
        // `..` component or a `/` separator here. Safe iff no downstream
        // consumer decodes — the server re-runs this same engine on the
        // raw bytes (see server.rs handlers), so the contract holds
        // end to end as long as decoding is never added downstream.
        for (input, expect) in [
            (b"/%2e%2e/a" as &[u8], b"/%2e%2e/a" as &[u8]),
            (b"/..%2fetc", b"/..%2fetc"),
            (b"/%2e%2e%2fetc", b"/%2e%2e%2fetc"),
            (b"%2e%2e/%2e%2e/etc", b"%2e%2e/%2e%2e/etc"),
            (b"..%2f..%2fetc", b"..%2f..%2fetc"),
            (b"%2fetc%2fpasswd", b"%2fetc%2fpasswd"),
        ] {
            let p = r(input);
            assert_eq!(p.as_bytes(), expect, "input {input:?}");
            assert_no_dot_components(&p);
        }
    }

    #[test]
    fn test_escape_backslash_and_overlong_slash_stay_literal() {
        // Backslash is not a separator byte to this engine, and the
        // overlong UTF-8 slash bytes 0xC0 0xAF are not `/` (0x2F): both
        // stay inside a single literal component. A real `/` still
        // splits, and a real `..` still pops exactly its own component.
        for (input, expect) in [
            (b"..\\..\\etc" as &[u8], b"..\\..\\etc" as &[u8]),
            (b"a\\..\\b", b"a\\..\\b"),
            (b"/a\\../b", b"/a\\../b"),
            (b"/a\xc0\xaf../b", b"/a\xc0\xaf../b"),
        ] {
            let p = r(input);
            assert_eq!(p.as_bytes(), expect, "input {input:?}");
            assert_no_dot_components(&p);
        }
        assert_eq!(r(b"/a\xc0\xafb/../c").as_bytes(), b"/c");
    }

    #[test]
    fn test_escape_control_bytes_rejected_before_climb() {
        // The control scan runs before component walking, so a control
        // byte anywhere rejects even in a path that would otherwise
        // clamp or escape. Resolve view maps Control to the distinct
        // ControlInPath code (Lane 2 Wave-4, -48); the legacy
        // normalize_path_bytes view still maps it to InvalidPath.
        assert_eq!(fault(b"/a\t/../b"), VfsError::ControlInPath);
        assert_eq!(fault(b"/a\x01/b"), VfsError::ControlInPath);
        assert_eq!(fault(b"../a\x01"), VfsError::ControlInPath);
    }
}
