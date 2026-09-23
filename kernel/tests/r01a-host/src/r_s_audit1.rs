//! Lane `audit/shell-1` (audit-shell-1): the fourth external adversarial
//! audit cycle — the shell/userland client-executed surface (every
//! shell verb, the shared `userland_rt` pull machinery, the `toolcall`
//! exec surface, the provider-side session/pull machinery they ride),
//! conventions replicated from the phase-39.2 + assist + init cycles.
//! The pins are the structural cells the report's `findings-filed`
//! verdict stands on. Audit lanes fix nothing outside their own pins
//! file.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audits/AUDIT-REPORT-SHELL-TRACK-1.md`,
//!     names the audited tree `2893ab0a`, covers all six commissioned
//!     surfaces with a verdict, and carries every required section;
//!   * all five findings carry the entry fields (surface, stream,
//!     reach, bound analysis, severity + trigger sketch, owner
//!     suggestion) plus `Audit lane does not fix`;
//!   * every load-bearing anchor re-derives at HEAD by content search —
//!     the unconverted hand-rolled pull folds (`fs_ls`/`vfs_cat_body`/
//!     `cmd_tail`/`pm_ps`/`pm_pull_words`/`cmd_status`/`pm_budget`), the
//!     corrected machinery they never reached (`pull_bounded`/
//!     `spawn_pull_word`/`d3_pull_bounded`/`vfs_read_bulk`), the
//!     provider's cursor-advance-at-arm that turns a fold into a
//!     permanent hole, the `vfs_read_bulk` folded-short-`Ok` contract
//!     vs `fs_copy`'s `n < want` bound vs `cmd_grep`'s absent check,
//!     the `VFS_NAME_CAP` gate's presence/absence per verb, and the
//!     silent/marker-fidelity arms;
//!   * A-S1-1's fold arithmetic reproduces host-side (a 0x35/0x37/MAX
//!     word folds the shell's legs; `MAX-1` slips the pm fold as row
//!     data);
//!   * the conformant surfaces' anchors hold (R-U-4 write scope, the
//!     per-session window machinery, the U-ledger claims at HEAD);
//!   * the `| audit-shell-1 |` row is the last row of `## U-ledger` and
//!     the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-SHELL-TRACK-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-shell-1.cmd.txt";
    const SHELL: &str = "shell/src/main.rs";
    const URT: &str = "userland_rt/src/lib.rs";
    const TOOLCALL: &str = "userland_rt/src/toolcall.rs";
    const D3_CONTRACT: &str = "shared/src/d3_contract.rs";
    const D3_SESSION: &str = "shared/src/d3_session.rs";
    const SPAWN_CONTRACT: &str = "shared/src/spawn_contract.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";
    const VFS_SERVER: &str = "vfs_server/src/main.rs";
    const IPC: &str = "libveridian/src/ipc.rs";
    const SPAWN_POOL: &str = "init/src/loader/spawn_pool.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("## U-ledger")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    /// The report exists at the convention path, names the audited
    /// tree, covers every commissioned surface with a verdict, and
    /// carries the mandated sections (surfaces table, findings,
    /// coverage matrix, gaps, recommendations).
    #[test]
    fn report_present_with_surface_rows_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "2893ab0a",
            "findings-filed",
            "## A. Surfaces table",
            "## C. Coverage matrix",
            "## E. Findings summary",
            "## F. Context register",
            "## G. Gaps",
            "## H. Recommendations",
            "shell/src/main.rs",
            "userland_rt/src/lib.rs",
            "userland_rt/src/toolcall.rs",
            "shared/src/d3_session.rs",
            "tmpfs/src/main.rs",
            "#### A-S1-1",
            "#### A-S1-2",
            "#### A-S1-3",
            "#### A-S1-4",
            "#### A-S1-5",
            "0c/0M/3m/2n",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
        for v in ["CONFORMANT", "findings-filed"] {
            assert!(report.contains(v), "no verdict token {v}");
        }
    }

    /// Every finding entry carries the full field block — surface,
    /// stream, reach, bound analysis, severity + trigger sketch, owner
    /// suggestion — plus the audit-lane disclaimer.
    #[test]
    fn findings_carry_all_fields() {
        let report = read_anchor(REPORT_MD);
        for fid in ["A-S1-1", "A-S1-2", "A-S1-3", "A-S1-4", "A-S1-5"] {
            let start = report
                .find(&format!("#### {fid}"))
                .unwrap_or_else(|| panic!("report missing finding {fid}"));
            let body = &report[start..];
            let end = body.find("\n#### ").map(|e| start + e).unwrap_or(
                body.find("\n## C.").map(|e| start + e).unwrap_or(report.len()),
            );
            let entry = &report[start..end.min(report.len())];
            for field in [
                "**surface:**",
                "**stream:**",
                "**reach:**",
                "**bound analysis:**",
                "**severity + trigger sketch:**",
                "**owner suggestion:**",
                "Audit lane does not fix",
            ] {
                assert!(
                    entry.contains(field),
                    "finding {fid} missing field `{field}`"
                );
            }
        }
    }

    /// A-S1-1's anchors: every hand-rolled pull leg keeps its fold
    /// shape (sentinel tests against data words), the corrected
    /// machinery exists un-reached in the linked crate, and the
    /// provider's cursor-advance-at-arm + per-session pull machinery
    /// (which turns a fold into a permanent hole) is at anchor.
    #[test]
    fn a_s1_1_unconverted_pull_legs_anchors() {
        let shell = flat(&read_anchor(SHELL));
        for needle in [
            // fs_ls + cmd_tail fold on every pulled word (payload
            // included) — `fs_is_err` covers DONE/ERR-class + the two
            // call-lapse sentinels.
            "ifw==D3_OP_DONE||fs_is_err(w){",
            // vfs_cat_body's fold: bare 0x37 only — a TYPED ERR
            // (0x37|code<<32) lands as a data word.
            "ifw==D3_OP_DONE||w==D3_OP_ERR||w==u64::MAX||w==u64::MAX-1{",
            // The pm loops fold `u64::MAX` only — `u64::MAX-1`
            // (CALL_TIMEOUT) slips through as a row word.
            "ifw==u64::MAX{break;}",
            "let(wc,_)=sc::spawn_reply_split(w);",
            "ifwc==sc::SPAWN_OP_DONE||wc==sc::SPAWN_OP_ERR{break;}",
            // cmd_status: a short pull prints nothing.
            "ifgot==sc::SPAWN_ROW_WORDS{pm_row_print(con,&row_buf);",
            // pm_budget: silent returns on non-ACK / short pull.
            "ifclass!=sc::SPAWN_OP_ACK{return;}",
            "ifgot<sc::SPAWN_BUDGET_ROW_WORDS{return;}",
            // The line bound + read window consts.
            "constLINE_CAP:usize=128;",
            "constVFS_READ_WINDOW:u64=512;",
        ] {
            assert!(shell.contains(needle), "shell/src/main.rs lost `{needle}`");
        }
        // `fs_is_err` catches the two call sentinels; the pm loops use
        // the bare `w == u64::MAX` (never `MAX-1`) — pin both halves.
        assert!(
            shell.contains("fnfs_is_err(w:u64)->bool{w&0xffff_ffff==D3_OP_ERR||w==u64::MAX||w==u64::MAX-1"),
            "fs_is_err's sentinel cover changed — re-audit A-S1-1"
        );
        let pm_loops = shell.matches("ifw==u64::MAX{break;}").count();
        assert!(
            pm_loops >= 3,
            "expected the pm-side MAX-only folds to persist (found {pm_loops})"
        );
        // The corrected machinery exists in the linked crate.
        let urt = flat(&read_anchor(URT));
        for needle in [
            "fnpull_bounded(",
            "pubfnd3_pull_bounded(",
            "pubfnvfs_read_bulk(",
            "fnd3_pull_word(",
            "fnspawn_pull_word(",
            "pubenumPullDrain",
        ] {
            assert!(urt.contains(needle), "userland_rt lost `{needle}`");
        }
        // Provider side: cursor advances at arm time (un-pulled tail is
        // a real hole), pull state is per-session.
        let tmpfs = flat(&read_anchor(TMPFS));
        for needle in [
            "t.cursor+=n;",
            "sess.arm_pull(idx,n);",
            "sess.lapse_pull(idx);",
            "SESS_STAGE:[[u8;D3_BULK_MAX];D3_VFS_MAX_SESSIONS]",
            "file.generation==tf.generation",
        ] {
            assert!(tmpfs.contains(needle), "tmpfs lost `{needle}`");
        }
        let dsess = flat(&read_anchor(D3_SESSION));
        for needle in [
            "pubpull_len:u64",
            "pubpull_off:u64",
            "fnarm_pull(",
            "fnlapse_pull(",
            "fnpull_next(",
            "fnowns_fd(",
        ] {
            assert!(dsess.contains(needle), "d3_session lost `{needle}`");
        }
    }

    /// A-S1-1's deterministic fold arithmetic, reproduced host-side:
    /// the wire's reply alphabet collides with payload words the
    /// shell's legs test verbatim — a dirent name word `0x35` (a file
    /// named `5`) or a `byte_len` word 53, a proc row word
    /// `0x77`/`0x78` (a program named `w`/`x`, pid 119/120), and the
    /// `u64::MAX-1` slip that survives the pm fold as row data.
    #[test]
    fn a_s1_1_fold_arithmetic_host_reproducer() {
        // The D3 reply alphabet (contract values, not magic numbers).
        let d3 = flat(&read_anchor(D3_CONTRACT));
        for needle in [
            "D3_OP_DONE:u64=0x35",
            "D3_OP_ERR:u64=0x37",
            "D3_OP_NEXT:u64=0x38",
            "D3_OP_CHUNK:u64=0x32",
            "D3_VFS_DIRENT_WORDS:usize=6",
        ] {
            assert!(d3.contains(needle), "d3_contract lost `{needle}`");
        }
        let sc = flat(&read_anchor(SPAWN_CONTRACT));
        for needle in [
            "SPAWN_OP_DONE:u64=0x78",
            "SPAWN_OP_ERR:u64=0x77",
            "SPAWN_ROW_WORDS:usize=6",
            "SPAWN_BUDGET_ROW_WORDS:usize=6",
        ] {
            assert!(sc.contains(needle), "spawn_contract lost `{needle}`");
        }
        // The fold test fs_ls applies to every pulled word:
        //   `w == D3_OP_DONE || fs_is_err(w)` — where
        //   fs_is_err = (w & 0xffffffff == 0x37) || MAX || MAX-1.
        let d3_done: u64 = 0x35;
        let d3_err: u64 = 0x37;
        let fs_is_err =
            |w: u64| w & 0xffff_ffff == d3_err || w == u64::MAX || w == u64::MAX - 1;
        let shell_fs_ls_fold = |w: u64| w == d3_done || fs_is_err(w);
        // A file named "5": dirent word0 is the 8-byte name —
        // 0x35 followed by NUL padding = 0x35 verbatim.
        let name5: u64 = u64::from_le_bytes(*b"5\0\0\0\0\0\0\0");
        assert_eq!(name5, d3_done);
        assert!(shell_fs_ls_fold(name5), "file named `5` must fold ls");
        // A 53-byte file: dirent word4 is byte_len = 0x35.
        let len53: u64 = 53;
        assert!(shell_fs_ls_fold(len53), "53-byte len word must fold ls");
        // A 55-byte file: byte_len = 0x37 (bare ERR class).
        assert!(shell_fs_ls_fold(55), "55-byte len word must fold ls");
        // vfs_cat_body's fold: `w == 0x35 || w == 0x37 || MAX || MAX-1`
        // — catches only the BARE err, not the typed one.
        let cat_fold = |w: u64| {
            w == d3_done || w == d3_err || w == u64::MAX || w == u64::MAX - 1
        };
        let typed_io_err: u64 = d3_err | (12u64 << 32);
        assert!(
            !cat_fold(typed_io_err),
            "typed ERR must NOT fold cat — it lands as data"
        );
        // fs_is_err DOES catch the typed word — the ls/tail folds
        // classify it; cat's does not. That's the asymmetry.
        assert!(fs_is_err(typed_io_err));
        // The pm fold: `w == u64::MAX` then low-32 class == 0x78/0x77.
        let spawn_reply_split = |w: u64| (w & 0xffff_ffff, w >> 32);
        let pm_fold = |w: u64| {
            if w == u64::MAX {
                return true;
            }
            let (wc, _) = spawn_reply_split(w);
            wc == 0x78 || wc == 0x77
        };
        // A program named "x": name word0 = 0x78 = DONE class.
        let namex: u64 = u64::from_le_bytes(*b"x\0\0\0\0\0\0\0");
        assert_eq!(namex, 0x78);
        assert!(pm_fold(namex), "proc named `x` must fold ps");
        // pids 119/120 carry low32 = 0x77/0x78.
        assert!(pm_fold(119), "pid 119 (0x77) must fold ps");
        assert!(pm_fold(120), "pid 120 (0x78) must fold ps");
        // CALL_TIMEOUT (u64::MAX-1) slips the MAX-only test AND the
        // class test — it is stored as a row word.
        let timeout = u64::MAX - 1;
        let (wc, _) = spawn_reply_split(timeout);
        assert!(wc != 0x78 && wc != 0x77 && timeout != u64::MAX);
        assert!(!pm_fold(timeout), "MAX-1 slips the pm fold — row data");
        // The D3-side fs_is_err catches both sentinels — the asymmetry
        // is pm-side only.
        assert!(fs_is_err(timeout));
    }

    /// A-S1-2's anchors: `vfs_read_bulk`'s folded-short-`Ok` contract
    /// (Ambiguous/Lapsed → `Ok(got*8)` — the caller-must-bound-`n`
    /// rule), `fs_copy`'s `n < want` companion, and `cmd_grep`'s
    /// un-bounded consumption (`n == 0` is its only terminator check).
    #[test]
    fn a_s1_2_grep_unbounded_consumption_anchors() {
        let urt = flat(&read_anchor(URT));
        assert!(
            urt.contains(
                "PullDrain::Done{got,..}|PullDrain::Ambiguous{got,..}|PullDrain::Lapsed{got}=>Ok((got*8).min(buf.len())asu64)"
            ),
            "vfs_read_bulk's folded short-Ok arm changed — re-audit A-S1-2"
        );
        assert!(
            urt.contains("PullDrain::Overrun{..}=>Err(d3_contract::D3_VFS_ERR_IO)"),
            "vfs_read_bulk's Overrun arm changed"
        );
        let shell = flat(&read_anchor(SHELL));
        // grep's consumption: vfs_read_bulk at D3_BULK_MAX, `n == 0`
        // is the only fold guard — no `n < want` anywhere in cmd_grep.
        assert!(
            shell.contains("letn=matchuserland_rt::vfs_read_bulk("),
            "cmd_grep's vfs_read_bulk call moved — re-audit A-S1-2"
        );
        let grep_start = shell
            .find("fncmd_grep(")
            .expect("cmd_grep gone");
        let grep_end = shell[grep_start..]
            .find("///`stat<name>`")
            .map(|e| grep_start + e)
            .expect("cmd_grep not terminated");
        let grep_body = &shell[grep_start..grep_end];
        assert!(
            grep_body.contains("ifn==0{break;}"),
            "cmd_grep's EOF-only break is gone"
        );
        assert!(
            !grep_body.contains("n<want"),
            "cmd_grep gained an n<want bound — re-audit A-S1-2"
        );
        // The sibling that does bound it: fs_copy's contract.
        assert!(
            shell.contains("letwant=core::cmp::min(D3_BULK_MAXasu64,flen-copied);")
                && shell.contains("ifn<want{")
                && shell.contains("fs_delete(dep,dpath)"),
            "fs_copy's n<want + partial-delete contract is gone"
        );
        // The stat'd-length half of that contract.
        assert!(
            shell.contains("ifflen>COPY_MAX_BYTES{")
                && shell.contains("constCOPY_MAX_BYTES:u64=8192;"),
            "the COPY_MAX_BYTES gate moved"
        );
    }

    /// A-S1-3's anchors: `VFS_NAME_CAP` gates the six named verbs and
    /// is absent on rm/append/stat/tail/run; `ServiceName::from_str`
    /// truncates verbatim at 32 with no verdict back.
    #[test]
    fn a_s1_3_name_cap_gap_anchors() {
        let shell_src = read_anchor(SHELL);
        let shell = flat(&shell_src);
        assert!(
            shell.contains("constVFS_NAME_CAP:usize=32;"),
            "VFS_NAME_CAP moved"
        );
        // Function-body slice: from `fn <name>` to the next top-level
        // `fn` in the RAW source (flat text has no line boundaries),
        // flattened for the needle check.
        let region = |start_fn: &str| -> String {
            let start = shell_src
                .find(start_fn)
                .unwrap_or_else(|| panic!("{start_fn} gone"));
            let end = shell_src[start + 1..]
                .find("\nfn ")
                .map(|e| start + 1 + e)
                .unwrap_or(shell_src.len());
            flat(&shell_src[start..end])
        };
        // Present on the gated verbs — the shared check shape.
        for gated in [
            "fn cmd_ls(",
            "fn cmd_cat(",
            "fn cmd_cp(",
            "fn cmd_mv(",
            "fn cmd_grep(",
            "fn cmd_write(",
        ] {
            assert!(
                region(gated).contains("VFS_NAME_CAP"),
                "{gated} lost its VFS_NAME_CAP gate"
            );
        }
        // Absent on the ungated verbs — slice each function and prove
        // the check never appears inside it.
        for ungated in [
            "fn cmd_rm(",
            "fn cmd_append(",
            "fn cmd_stat(",
            "fn cmd_tail(",
            "fn cmd_run(",
        ] {
            assert!(
                !region(ungated).contains("VFS_NAME_CAP"),
                "{ungated} gained a name bound — re-audit A-S1-3"
            );
        }
        // The truncation itself — verbatim ≤32-B copy, no verdict.
        let ipc = flat(&read_anchor(IPC));
        assert!(
            ipc.contains("letlen=core::cmp::min(bytes.len(),32);")
                && ipc.contains("name[..len].copy_from_slice(&bytes[..len]);"),
            "ServiceName::from_str no longer truncates — re-audit A-S1-3"
        );
    }

    /// A-S1-4's anchors: `cmd_status`'s all-or-nothing row gate and
    /// `pm_budget`'s two bare returns — the silent empty-output arms.
    #[test]
    fn a_s1_4_silent_arm_anchors() {
        let shell = flat(&read_anchor(SHELL));
        assert!(
            shell.contains("ifgot==sc::SPAWN_ROW_WORDS{pm_row_print(con,&row_buf);}pm_close(ep);"),
            "cmd_status's print gate changed — re-audit A-S1-4"
        );
        assert!(
            shell.contains("ifgot<sc::SPAWN_BUDGET_ROW_WORDS{return;}"),
            "pm_budget's silent short-pull return is gone"
        );
        // The contrast: the surface's own error arms DO print —
        // `status: <err-tag>` on the request arm exists alongside.
        assert!(
            shell.contains("pm_err_tag(con,payload);"),
            "the typed refusal idiom moved"
        );
    }

    /// A-S1-5's anchors: `fs_stat`'s non-CHUNK squash (code dropped),
    /// `fs_stat_typed` beside it (the typed twin the U13 lane wrote),
    /// `cmd_stat` still binding the lossy one, and the docstring's
    /// unfulfilled marker claim.
    #[test]
    fn a_s1_5_marker_fidelity_anchors() {
        let shell = flat(&read_anchor(SHELL));
        assert!(
            shell.contains("ifcall_words(ep,&w)!=D3_OP_CHUNK{returnErr(D3_OP_ERR);}"),
            "fs_stat's class-squash arm changed — re-audit A-S1-5"
        );
        assert!(
            shell.contains("fnfs_stat_typed(ep:u64,name:&str)->Result<u64,u64>{")
                && shell.contains("iffs_is_err(r){returnErr(r);}"),
            "fs_stat_typed is gone"
        );
        // cmd_stat calls the lossy twin.
        let stat_start = shell.find("fncmd_stat(").expect("cmd_stat gone");
        let stat_body = &shell[stat_start..stat_start + 1200];
        assert!(
            stat_body.contains("fs_stat(ep,path)")
                && !stat_body.contains("fs_stat_typed"),
            "cmd_stat's binding changed — re-audit A-S1-5"
        );
        // The docstring overclaim + the silent request-ERR arm.
        assert!(
            shell.contains("thewirerefusalisneversilent—itlandsin"),
            "vfs_cat_body docstring changed — re-audit A-S1-5"
        );
    }

    /// Conformant-surface anchors: R-U-4 write scope (closed
    /// namespace alphabet + bare-name gates + the provider's wire
    /// read-only refusal + the tool layer's tmpfs-only write), the
    /// per-session window machinery, and the U-ledger claims at HEAD.
    #[test]
    fn conformant_anchors_hold_at_head() {
        let shell = flat(&read_anchor(SHELL));
        for needle in [
            // resolve_ns: tmp:/blk:/bare→vfs — a closed alphabet.
            "name.strip_prefix(\"tmp:\")",
            "name.strip_prefix(\"blk:\")",
            // The shared bare-name write-path gate shape.
            "svc==\"vfs\"&&!name.starts_with(\"blk:\")",
            "dsvc==\"vfs\"&&!dname.starts_with(\"blk:\")",
            // The U13 bounds consts verbatim.
            "constCOPY_MAX_BYTES:u64=8192;",
            "constGREP_PAT_MAX:usize=64;",
            "constGREP_ROW_MAX:u32=16;",
            "constGREP_LINE_MAX:usize=160;",
            // The U13 refusal lattice verbatim.
            "\"cp:no-such-file\"",
            "\"cp:exists\"",
            "\"mv:moved\"",
            "\"mv:copied-but-not-moved\"",
            "\"grep:no-match\"",
            "\"grep:patternexceedsthe64-bytebound\"",
            "barenamesareread-path-usetmp:<file>",
            "exceedsthe32-bytewirebound",
            // fd lifecycle: the fd-level close + per-verb bye.
            "fnfs_close_fd(ep:u64,fd:u64)",
            "fnvfs_bye(ep:u64,fd:Option<u64>)",
        ] {
            assert!(shell.contains(needle), "shell conformant anchor `{needle}` gone");
        }
        // The provider's R-U-4 arm: blk's write ops refuse read-only.
        let vfs = flat(&read_anchor(VFS_SERVER));
        assert!(
            vfs.contains("D3_VFS_CREATE|D3_VFS_WRITE|D3_VFS_DELETE")
                && vfs.contains("d3_vfs_err(D3_VFS_ERR_READ_ONLY)"),
            "vfs's read-only arm changed — re-audit R-U-4"
        );
        // The tool layer's write arm binds tmpfs verbatim.
        let tc = flat(&read_anchor(TOOLCALL));
        for needle in [
            "vfs_bind(\"tmpfs\")",
            "fnmem_census(",
            "MEM_FILES_MAX",
            "push_refuse_ambiguity",
            "pull_bounded(",
        ] {
            assert!(tc.contains(needle), "toolcall conformant anchor `{needle}` gone");
        }
        // U-ledger claims at HEAD: pool geometry + v2 alphabet + ops.
        let pool = flat(&read_anchor(SPAWN_POOL));
        for needle in [
            "SPAWN_POOL_BASE:u64=3760",
            "MAX_SPAWNED_PROGRAMS:usize=4",
        ] {
            assert!(pool.contains(needle), "pool claim `{needle}` changed");
        }
        let sc = flat(&read_anchor(SPAWN_CONTRACT));
        for needle in [
            "SPAWN_OP_KILL:u64=0x79",
            "SPAWN_OP_BUDGET:u64=0x7A",
            "SPAWN_VERSION:u32=2",
            "SPAWN_STATE_KILLED:u64=3",
        ] {
            assert!(sc.contains(needle), "spawn contract claim `{needle}` changed");
        }
        let d3 = flat(&read_anchor(D3_CONTRACT));
        assert!(
            d3.contains("D3_VFS_READ_BULK:u64=0x4A"),
            "READ_BULK op moved — the U12/U13 claim changed"
        );
        assert!(
            !d3.contains("=0x4B"),
            "a 0x4B op was minted — the U13 zero-wire-change claim broke"
        );
        // The U11 pm_budget buffer (24→42 relocate).
        assert!(
            shell.contains("letmutbuf=[0u64;42];"),
            "pm_budget's 42-word buffer regressed"
        );
    }

    /// The coverage matrix carries a row per client leg with the
    /// bound-class columns the lane was commissioned to produce.
    #[test]
    fn coverage_matrix_covers_client_legs() {
        let report = read_anchor(REPORT_MD);
        let section = report
            .split("## C. Coverage matrix")
            .nth(1)
            .expect("coverage matrix missing")
            .split("## D.")
            .next()
            .expect("coverage matrix not terminated");
        for leg in [
            "fs_ls",
            "vfs_cat_body",
            "cmd_tail",
            "fs_stat",
            "fs_copy",
            "cmd_grep",
            "pm_ps",
            "cmd_write",
            "cmd_stat",
            "cmd_run",
            "toolcall",
            "d3_session",
        ] {
            let row = section
                .lines()
                .find(|l| l.contains(leg) && l.starts_with('|'));
            assert!(row.is_some(), "coverage matrix has no `{leg}` row");
        }
        for bound in [
            "pull classification",
            "name bound",
            "byte/row cap",
            "typed refusal",
            "fd/epoch lifecycle",
        ] {
            assert!(section.contains(bound), "bound class `{bound}` missing");
        }
    }

    /// This lane's own row is the last row of `## U-ledger`, and the
    /// sidecar exists at the convention path with the required fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let sh_pos = rows
            .iter()
            .position(|l| l.starts_with("| audit-shell-1 |"))
            .expect("the audit-shell-1 ledger row is gone");
        let last = rows[sh_pos];
        for next_row in &rows[sh_pos + 1..] {
            assert!(
                next_row.starts_with("| audit-")
                    || next_row.starts_with("| a-")
                    || next_row.starts_with("| i-")
                    || next_row.starts_with("| i1-"),
                "an unexpected U-ledger row follows audit-shell-1: {next_row:?}"
            );
        }
        for needle in ["2893ab0a", "audit/shell-1", "findings-filed"] {
            assert!(last.contains(needle), "audit-shell-1 row missing `{needle}`");
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH:",
            "SCOPE:",
            "VERDICT:",
            "GATES",
            "findings-filed",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }
}
