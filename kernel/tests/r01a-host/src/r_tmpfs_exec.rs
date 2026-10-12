//! `r_tmpfs_exec` — lane `feat/tmpfs-exec` (tmpfs-exec): Track-U
//! Wave B ruling 5 — a tmpfs file executes only when its record
//! carries an explicit execute permission, granted by an authorized
//! principal. There is no ELF/program-image loader on tmpfs (the pm's
//! `op_run` resolves `user-*.elf` out of the still-mapped initramfs;
//! B2's spawn-from-tmpfs is planned, not landed), so the live
//! exec-from-tmpfs surface the ruling gates is the shell's script
//! runner (`u26_run_file`: `source`/`.` + the boot `tmp:rc` leg).
//!
//! Wire (d3_contract.rs, §8 additive contract-internal amendment):
//! `D3_VFS_ATTR` `0x4B` — `[op, name0..3, set_mask, attrs]`;
//! `set_mask == 0` queries; the ACK payload carries the file's
//! post-op attrs. `D3_VFS_ATTR_EXEC` `1` / `D3_VFS_ATTR_KNOWN`
//! bound the attr alphabet (a bit outside KNOWN is `malformed`).
//! `D3_VFS_ERR_PERMISSION` `13` — the write leg refuses a kernel-
//! badged (spawned-program) caller: exec is a boot-class grant, not
//! an implication of write authority.
//!
//! Provider (tmpfs): `TFile.attrs` mints `0` at CREATE — including
//! the truncate-recreate arm, so nobody swaps content under an
//! already-granted bit (refuse-unknown default). The ATTR serve arm
//! refuses short-arg/malformed-name/unknown-bit `malformed`, badged
//! write `permission` (checked BEFORE the name lookup — no existence
//! oracle for badged writers), miss `not-found`.
//!
//! Gate (shell): `u26_run_file` on `svc == "tmpfs"` queries ATTR
//! between STAT and OPEN; a file without the bit refuses
//! `source: not executable` (typed, no panic); a refused query is
//! `verb: err <tag>`. `blk:` sourcing is ungated — the ruling scopes
//! the write-capable provider and the read-only boot image carries
//! no attr surface. `chmod +x|-x tmp:<name>` is the grant verb.
//!
//! `| tmpfs-exec |` is the `## U-ledger` END row and
//! `kernel/logs/solo-integration/tmpfs-exec.cmd.txt` holds the
//! verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const CONTRACT: &str = "shared/src/d3_contract.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";
    const SHELL: &str = "shell/src/main.rs";
    const ABI_DOC: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const DOC: &str = "docs/tracku/TMPFS-EXEC.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/tmpfs-exec.cmd.txt";

    /// Assert every token appears in `body` in order (r27_5 idiom).
    fn assert_in_order(body: &str, order: &[&str]) {
        let mut pos = 0usize;
        for token in order {
            let found = body[pos..]
                .find(token)
                .unwrap_or_else(|| panic!("{token} missing after offset {pos}"));
            pos += found + token.len();
        }
    }

    /// Slice a tmpfs `match op` arm: from the arm head to the next
    /// arm or the match's close (arms sit at 8-space indent).
    fn arm_body<'a>(src: &'a str, arm: &str) -> &'a str {
        let start = src
            .find(arm)
            .unwrap_or_else(|| panic!("missing arm `{arm}`"));
        let rest = &src[start..];
        let end = ["\n        D3_", "\n        _ =>", "\n    }\n"]
            .iter()
            .filter_map(|m| rest[1..].find(m).map(|i| i + 1))
            .min()
            .unwrap_or(rest.len());
        &rest[..end]
    }

    /// Slice from `sig`'s occurrence to the next item boundary
    /// (r27_7/r28_7 idiom).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("missing `{sig}`"));
        let rest = &src[start..];
        let mut end = rest.len();
        for marker in [
            "\nfn ",
            "\npub fn ",
            "\npub(crate) fn ",
            "\nunsafe fn ",
            "\npub unsafe fn ",
            "\npub extern ",
            "\nimpl ",
            "\nmod ",
            "\nstatic ",
            "\nconst ",
        ] {
            if let Some(i) = rest[1..].find(marker) {
                end = end.min(i + 1);
            }
        }
        &rest[..end]
    }

    /// The wire alphabet: `D3_VFS_ATTR` `0x4B` is the band's top op,
    /// the attr alphabet is fail-closed under `D3_VFS_ATTR_KNOWN`,
    /// and `D3_VFS_ERR_PERMISSION` `13` adjoins the err tail.
    #[test]
    fn contract_surface() {
        let c = read_anchor(CONTRACT);
        for needle in [
            "pub const D3_VFS_ATTR: u64 = 0x4B;",
            "pub const D3_VFS_ATTR_EXEC: u64 = 1;",
            "pub const D3_VFS_ATTR_KNOWN: u64 = D3_VFS_ATTR_EXEC;",
            "pub const D3_VFS_ERR_PERMISSION: u64 = 13;",
            "[op, name0..name3, set_mask, attrs]",
        ] {
            assert!(c.contains(needle), "d3_contract.rs missing `{needle}`");
        }
        // The op doc (above the decl) records the refusal lattice +
        // the badge rule.
        let doc_start = c
            .find("/// Client → provider: words `[op, name0..name3, set_mask, attrs]`")
            .expect("ATTR doc opener missing");
        let doc_end = c
            .find("pub const D3_VFS_ATTR_EXEC")
            .expect("ATTR_EXEC decl missing");
        let op_doc = &c[doc_start..doc_end];
        for needle in ["`permission`", "`malformed`", "`not-found`", "badge"] {
            assert!(op_doc.contains(needle), "ATTR doc missing `{needle}`");
        }
        // Re-aim (u46): approved exec/binary/metadata extensions preserve ATTR.
        assert!(
            c.contains("D3_VFS_EXEC_OPEN: u64 = 0x4C")
                && c.contains("D3_VFS_EXEC_READ: u64 = 0x4D")
                && c.contains("D3_VFS_FSTAT: u64 = 0x51")
                && c.contains("D3_VFS_LS_TAGGED: u64 = 0x52")
                && c.contains("D3_VFS_STAT_TAGGED: u64 = 0x53"),
            "approved D3 extensions no longer preserve the declared op values"
        );
        assert!(read_anchor("docs/ring0/decisions/ADR-0018-NATIVE-METADATA-SNAPSHOTS.md")
            .contains("section 13 additive wire amendment"));
    }

    /// The record + mint discipline: `attrs` on `TFile`, `0` in
    /// `EMPTY_FILE`, and BOTH CREATE arms re-mint `attrs = 0` — the
    /// truncate-recreate arm included, so no write ever inherits an
    /// exec grant (the refuse-unknown default, pinned in source).
    #[test]
    fn tmpfs_record_mints_zero_attrs() {
        let t = read_anchor(TMPFS);
        for needle in [
            "attrs: u64,",
            "attrs: 0,\n    generation: 0,", // EMPTY_FILE row
        ] {
            assert!(t.contains(needle), "tmpfs missing `{needle}`");
        }
        // Every mint site clears attrs — fresh-claim AND
        // truncate-recreate. Two sites exactly (the TFile literal is
        // gone; CREATE field-writes twice).
        let mints = t.matches("files[f].attrs = 0;").count()
            + t.matches("files[i].attrs = 0;").count()
            + t.matches("attrs: 0,").count();
        assert!(
            mints >= 3,
            "tmpfs must clear attrs at every mint site (EMPTY_FILE + both CREATE arms), found {mints}"
        );
        // WRITE never touches attrs — write ≠ exec.
        let write = arm_body(&t, "D3_VFS_WRITE => {");
        assert!(
            !write.contains("attrs"),
            "D3_VFS_WRITE mutates attrs — write-implies-exec"
        );
    }

    /// The ATTR serve arm's refusal lattice, in order: short-args →
    /// malformed name → unknown attr bits → badge permission →
    /// not-found → apply. The permission check precedes the name
    /// lookup (no existence oracle for badged writers).
    #[test]
    fn tmpfs_attr_arm_refusal_lattice() {
        let t = read_anchor(TMPFS);
        // The declared-length guard rides the match-guard ladder, in
        // place ahead of the arm body (F-VFS-1-1 shape).
        let ladder = "D3_VFS_ATTR if out[2] < 7 => short_args(op),";
        let ladder_at = t.find(ladder).expect("ATTR short-args guard missing");
        let arm_at = t.find("D3_VFS_ATTR => {").expect("ATTR arm missing");
        assert!(
            ladder_at < arm_at,
            "the short-args guard must precede the ATTR arm"
        );
        let arm = arm_body(&t, "D3_VFS_ATTR => {");
        assert_in_order(
            arm,
            &[
                "d3_wire_name_ok(&name)",
                "D3_VFS_ERR_MALFORMED",
                "& !D3_VFS_ATTR_KNOWN != 0",
                "out[9] != 0 && out[3] != 0",
                "D3_VFS_ERR_PERMISSION",
                "file_index(&name[..name_len(&name)])",
                "files[f].attrs =",
                "d3_vfs_val(D3_OP_ACK, files[f].attrs)",
                "D3_VFS_ERR_NOT_FOUND",
            ],
        );
    }

    /// The shell gate: `u26_run_file` refuses a tmpfs file without
    /// `D3_VFS_ATTR_EXEC` — `source: not executable` — scoped to the
    /// tmpfs provider (blk: stays ungated), positioned between the
    /// is-dir refusal and the OPEN (never after content is consumed).
    #[test]
    fn shell_exec_gate() {
        let s = read_anchor(SHELL);
        let run = fn_body(&s, "fn u26_run_file(");
        assert_in_order(
            run,
            &[
                "D3_VFS_TYPE_DIR",
                "svc == \"tmpfs\"",
                "fs_attr(ep, path, 0, 0)",
                "attrs & D3_VFS_ATTR_EXEC != 0",
                "\": not executable\"",
                "fs_open_name(ep, path)",
            ],
        );
        // The refusal is typed, not a panic.
        assert!(
            !run.contains("panic!") && !run.contains("unwrap()"),
            "u26_run_file exec gate panics/unwraps"
        );
        // err code 13 decodes to `permission`.
        assert!(
            s.contains("13 => b\"permission\","),
            "fs_err_tag missing code-13 permission tag"
        );
    }

    /// The grant verb: `chmod` dispatches to `cmd_chmod`, which writes
    /// `D3_VFS_ATTR_EXEC` through `fs_attr` (set_mask=EXEC) and gates
    /// `blk:` client-side; `fs_attr` sends the `[ATTR, name, mask,
    /// attrs]` wire shape.
    #[test]
    fn shell_chmod_verb() {
        let s = read_anchor(SHELL);
        assert!(
            s.contains("\"chmod\" => cmd_chmod("),
            "dispatch table missing chmod arm"
        );
        let verb = fn_body(&s, "fn cmd_chmod(");
        for needle in [
            "\"+x\" => true",
            "\"-x\" => false",
            "u14_write_gate(con, \"chmod\", name)",
            "svc != \"tmpfs\"",
            "fs_attr(ep, path, D3_VFS_ATTR_EXEC",
        ] {
            assert!(verb.contains(needle), "cmd_chmod missing `{needle}`");
        }
        let leg = fn_body(&s, "fn fs_attr(");
        for needle in ["w[0] = D3_VFS_ATTR", "w[5] = set_mask", "w[6] = attrs"] {
            assert!(leg.contains(needle), "fs_attr missing `{needle}`");
        }
        // help lists the verb.
        assert!(s.contains("chmod +x|-x tmp:<name>"), "help missing chmod");
    }

    /// The wire-surface bookkeeping: §7 row text re-aimed to the
    /// extended band, §13 carries the amendment row, and the rebaked
    /// manifest enumerates the new consts.
    #[test]
    fn abi_amendment_recorded() {
        let doc = read_anchor(ABI_DOC);
        for needle in [
            "ops 0x40\u{2013}0x4B",
            "1..=13",
            "tmpfs-exec (Track-U Wave B ruling 5)",
            "D3_VFS_ERR_PERMISSION",
        ] {
            assert!(doc.contains(needle), "ABI-FREEZE-1.0.md missing `{needle}`");
        }
        let m = read_anchor(MANIFEST);
        for needle in [
            "D3_VFS_ATTR: u64 = 0x4B",
            "D3_VFS_ATTR_EXEC: u64 = 1",
            "D3_VFS_ERR_PERMISSION: u64 = 13",
            "tmpfs-exec",
        ] {
            assert!(m.contains(needle), "manifest missing `{needle}`");
        }
    }

    /// The decision doc records the actual gate site and the chosen
    /// policy — refuse-unknown default, boot-class grant via the
    /// kernel-stamped badge, blk: posture, and the B2 consumer note.
    #[test]
    fn decision_doc_binds_policy() {
        let d = read_anchor(DOC);
        for needle in [
            "tmpfs-exec",
            "ruling 5",
            "u26_run_file",
            "badge",
            "refuse-unknown",
            "blk:",
            "chmod",
            "not executable",
        ] {
            assert!(d.contains(needle), "TMPFS-EXEC.md missing `{needle}`");
        }
    }

    /// The lane's own bookkeeping: sidecar, ledger END row, lib.rs
    /// END decl, successor_admits MODS/ROWS.
    #[test]
    fn bookkeeping_and_ledger() {
        let sidecar = read_anchor(SIDECAR);
        for needle in ["VERDICT:", "test result: ok", "tmpfs-exec"] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
        let tracker = read_anchor(TRACKER);
        // Re-aim (merge spawn-runv): later lanes append below; presence is the
        // invariant, last-ness belongs to the newest row.
        assert!(
            tracker.contains("| tmpfs-exec |"),
            "tmpfs-exec is missing from the ledger"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("no mod decls");
        assert!(
            last_mod.trim() == "pub mod r_tmpfs_exec;" || crate::successor_admits(last_mod.trim()),
            "lib.rs END decl is neither r_tmpfs_exec nor a later admitted lane"
        );
        assert!(
            successor_admits("pub mod r_tmpfs_exec;"),
            "MODS missing self"
        );
        assert!(successor_admits("| tmpfs-exec |"), "ROWS missing self");
    }
}
