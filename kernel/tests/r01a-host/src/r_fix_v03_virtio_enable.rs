//! W25-V03-VIRTIO-ENABLE lane -- the kernel-src grant closing audit
//! finding V-03 (docs/tracku/AUDIT_FINDINGS.md
//! `w25-v03-virtio-enable | IN-LANE`), the w25-vmx-ept fix-lane
//! precedent:
//!
//!   V-03 (P3, armed queue under an Err return) --
//!     `mmio::setup_queue` wrote queue_enable = 1 (common offset 28)
//!     BEFORE reading queue_notify_off (offset 30). Every earlier
//!     partial write is inert only while enable == 0; once the
//!     enable write landed, an Err return on the read left the
//!     hardware queue armed under a failed setup -- with no armed
//!     record referencing it. The Err arm now issues a best-effort
//!     enable = 0 write before propagating; that write can itself
//!     fail on a dead BAR, so the residual (a possibly-armed queue)
//!     is documented in-source and covered by the caller's own
//!     teardown write to the same register (kernel/src/syscall/
//!     mod.rs, the F-VIRT-REV-1-3 arm).
//!
//! Scope: kernel/src bytes limited to virtio/transport.rs inside
//! setup_queue -- the dispatch's grant. Everything else is
//! records/test-domain: this pin file, lib.rs x3 admits, TRACK-U
//! END row, lane doc, sidecar, .gitignore negations, gate evidence
//! under kernel/logs/w25-v03-virtio-enable/.
//!
//! Lane doc `docs/tracku/W25_V03_VIRTIO_ENABLE.md`; sidecar
//! `kernel/logs/solo-integration/w25-v03-virtio-enable.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_v03_virtio_enable.rs";
    /// The lane's own content head -- pins diff the literal lane
    /// window `BASE..LANE_HEAD`, never a moving HEAD.
    const LANE_HEAD: &str = "PENDING_UNTIL_CONTENT_COMMIT";
    const BASE: &str = "e9059b8fe";
    const TRANSPORT_RS: &str = "kernel/src/virtio/transport.rs";
    const SYSCALL_RS: &str = "kernel/src/syscall/mod.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_V03_VIRTIO_ENABLE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-v03-virtio-enable.cmd.txt";
    const MARK: &str = "v03-virtio-enable";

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

    /// `needle`'s brace-balanced body inside `text` (handles nested
    /// fn bodies -- the `\n}\n` idiom undershoots inside impls).
    fn body(text: &str, needle: &str) -> String {
        let start = text
            .find(needle)
            .unwrap_or_else(|| panic!("{needle} missing"));
        let brace = start + text[start..].find('{').unwrap();
        let mut depth = 0;
        for (i, c) in text[brace..].char_indices() {
            if c == '{' {
                depth += 1;
            } else if c == '}' {
                depth -= 1;
                if depth == 0 {
                    return text[start..brace + i + 1].into();
                }
            }
        }
        panic!("unclosed body for {needle}")
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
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

    /// `git diff --name-only BASE..LANE_HEAD -- <paths...>` -- the
    /// lane window is literal, per contract.
    fn diff_names(paths: &[&str]) -> Vec<String> {
        assert_ne!(LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT");
        let range = format!("{BASE}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    // === V-03: an Err after the enable write disarms the queue.

    /// The enable write lands BEFORE the notify_off read; on the
    /// read's Err arm a best-effort enable = 0 write runs BEFORE the
    /// error propagates -- the queue no longer stays armed under a
    /// failed setup.
    #[test]
    fn v03_err_arm_disarms_before_propagating() {
        let tr = read_anchor(TRANSPORT_RS);
        let sq = body(&tr, "pub fn setup_queue(");
        let enable = pos(
            &sq,
            "write_bar16(bar_base, common_offset + 28, 1, bar_len)?",
        );
        let read = pos(&sq, "read_bar16(bar_base, common_offset + 30, bar_len)");
        let err_arm = pos(&sq, "Err(e) => {");
        let disarm = pos(&sq, "write_bar16(bar_base, common_offset + 28, 0, bar_len)");
        let ret = sq.rfind("Err(e)").expect("the Err arm returns Err");
        assert!(
            enable < read && read < err_arm && err_arm < disarm && disarm < ret,
            "ordering wrong: enable -> read -> Err arm -> disarm -> Err"
        );
        // Best-effort: the disarm's own failure (dead BAR) is
        // swallowed -- it can never mask the read error.
        assert!(
            sq.contains("let _ = write_bar16(bar_base, common_offset + 28, 0, bar_len);"),
            "the disarm write is not best-effort"
        );
    }

    /// The setup writes all stay `?`-gated BEFORE the enable write --
    /// a failure before enable leaves enable == 0 and every partial
    /// write inert. The enable write is still the last `?` operation
    /// and the disarm is the only best-effort write in the function.
    #[test]
    fn v03_pre_enable_writes_inert_ordering() {
        let tr = read_anchor(TRANSPORT_RS);
        let sq = body(&tr, "pub fn setup_queue(");
        let sel = pos(
            &sq,
            "write_bar16(bar_base, common_offset + 22, queue_idx, bar_len)?",
        );
        let size = pos(
            &sq,
            "write_bar16(bar_base, common_offset + 24, queue_size, bar_len)?",
        );
        let desc = pos(
            &sq,
            "write_bar64(bar_base, common_offset + 32, desc_iova, bar_len)?",
        );
        let avail = pos(
            &sq,
            "write_bar64(bar_base, common_offset + 40, avail_iova, bar_len)?",
        );
        let used = pos(
            &sq,
            "write_bar64(bar_base, common_offset + 48, used_iova, bar_len)?",
        );
        let enable = pos(
            &sq,
            "write_bar16(bar_base, common_offset + 28, 1, bar_len)?",
        );
        assert!(
            sel < size && size < desc && desc < avail && avail < used && used < enable,
            "the setup program order changed"
        );
        assert_eq!(
            sq.matches("write_bar16(").count(),
            2,
            "a bar16 write wandered outside enable + disarm"
        );
        assert_eq!(
            sq.matches("write_bar64(").count(),
            3,
            "a bar64 write wandered"
        );
        assert_eq!(
            sq.matches("read_bar16(").count(),
            1,
            "a second read appeared"
        );
        assert_eq!(
            sq.matches("let _ =").count(),
            1,
            "more than the disarm went best-effort"
        );
        // The enable write stays the last `?`-gated op: the read's
        // match and the disarm arm propagate nothing through `?`.
        let post = &sq[enable + "write_bar16(bar_base, common_offset + 28, 1, bar_len)?".len()..];
        assert!(
            !post.contains('?'),
            "a `?`-propagating op moved past the enable write"
        );
    }

    /// Success path unchanged: the read's Ok value is the return.
    #[test]
    fn v03_success_path_unchanged() {
        let tr = read_anchor(TRANSPORT_RS);
        let sq = body(&tr, "pub fn setup_queue(");
        assert!(
            sq.contains("-> Result<u16, TransportError>"),
            "setup_queue signature changed"
        );
        assert!(
            sq.contains("match read_bar16(bar_base, common_offset + 30, bar_len) {"),
            "the notify_off read is not the consumed tail"
        );
        assert!(
            sq.contains("Ok(queue_notify_off) => Ok(queue_notify_off)"),
            "the success path lost the verbatim notify_off return"
        );
    }

    /// The in-source doc names the finding and the residual class:
    /// the disarm write itself may fail on a dead BAR, and the
    /// caller's teardown covers what a failed disarm leaves.
    #[test]
    fn v03_residual_class_documented() {
        let tr = read_anchor(TRANSPORT_RS);
        let sq = body(&tr, "pub fn setup_queue(");
        for needle in ["V-03", "best-effort", "dead BAR", "enable == 0", "teardown"] {
            assert!(sq.contains(needle), "setup_queue doc missing `{needle}`");
        }
    }

    /// The caller's Err arm still carries the same enable = 0
    /// teardown write and drops the armed record (F-VIRT-REV-1-3) --
    /// it is the documented cover for a disarm that fails on a dead
    /// BAR.
    #[test]
    fn v03_caller_teardown_covers_residue() {
        let sc = read_anchor(SYSCALL_RS);
        let call = pos(&sc, "crate::virtio::transport::mmio::setup_queue(");
        let epilogue = pos(&sc[call..], "setup_queue_epilogue(") + call;
        let arm = &sc[call..epilogue];
        let err = pos(arm, "Err(_) => {");
        let err_block = &arm[err..(err + 1500).min(arm.len())];
        assert!(
            err_block.contains("common.offset + 28,"),
            "the caller's enable = 0 teardown write moved"
        );
        assert!(
            err_block.contains("queue_armed = false"),
            "the caller stopped dropping the armed record"
        );
    }

    // === Lane bookkeeping: scope guard, TRACK-U END row, lib.rs x3
    //        admits, lane doc + sidecar, authored surfaces US-ASCII.

    /// kernel/src bytes are limited to the granted surface; zero
    /// production bytes elsewhere; every authored file sits on
    /// declared surfaces.
    #[test]
    fn fix_scope_defect_sites_only() {
        let mut ksrc = diff_names(&["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            vec![TRANSPORT_RS.to_string()],
            "kernel/src delta beyond the granted surface: {ksrc:?}"
        );
        // Zero production bytes outside kernel/src.
        for dir in [
            "shared",
            "libveridian",
            "init",
            "pm",
            "tools",
            "vmm_smoke",
            "crates",
            "bootloader",
        ] {
            let names = diff_names(&[dir]);
            assert!(names.is_empty(), "lane authored {dir} bytes: {names:?}");
        }
        // The TRACKER delta adds only this lane's END row.
        let range = format!("{BASE}..{LANE_HEAD}");
        for l in git(&["diff", "-U0", range.as_str(), "--", TRACKER]).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("TRACKER delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| w25-v03-virtio-enable |"),
                        "TRACKER delta touched another row: {b:?}"
                    );
                }
            }
        }
        // Everything authored sits on declared surfaces.
        let declared = [
            TRANSPORT_RS,
            TRACKER,
            LIB_RS,
            SELF_RS,
            LANE_DOC,
            SIDECAR,
            ".gitignore",
        ];
        for f in diff_names(&["."]) {
            if f.starts_with("kernel/logs/w25-v03-virtio-enable/") {
                continue;
            }
            assert!(
                declared.contains(&f.as_str()),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    #[test]
    fn fix_bookkeeping() {
        assert_ne!(LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT");
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-v03-virtio-enable |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = tracker_row(&ledger, "w25-v03-virtio-enable");
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_v03_virtio_enable;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_fix_v03_virtio_enable;"),
            "lane decl absent"
        );
        assert!(lib.contains("\"r_fix_v03_virtio_enable\""), "MODS admit");
        assert!(lib.contains("\"| w25-v03-virtio-enable |\""), "ROWS admit");
        // Sorted MODS seat: "r_fix_sched_idle" < "r_fix_v03_virtio_enable"
        // < "r_fix_vmx_ept".
        let mine = line_idx(&lib, "\"r_fix_v03_virtio_enable\"");
        let prev = line_idx(&lib, "\"r_fix_sched_idle\"");
        let next = line_idx(&lib, "\"r_fix_vmx_ept\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Sorted ROWS seat: "| corr-w25-userfaultfd |" <
        // "| w25-v03-virtio-enable |" < "| w25-vcpu-inject |".
        let my_row = line_idx(&lib, "\"| w25-v03-virtio-enable |\"");
        let prev_row = line_idx(&lib, "\"| corr-w25-userfaultfd |\"");
        let next_row = line_idx(&lib, "\"| w25-vcpu-inject |\"");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted"
        );
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let doc = read_anchor(LANE_DOC);
        for id in ["V-03", MARK] {
            assert!(doc.contains(id), "lane doc missing {id}");
        }
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_fix_v03_virtio_enable") || l.contains(MARK))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
    }
}
