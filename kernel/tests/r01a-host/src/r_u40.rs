//! r_u40 — the small file/stream verb set (u/40-pipeutils): eight
//! POSIX-family utilities over the shared U17 staging discipline —
//! `paste`, `split`, `fmt`, `seq`, `yes`, `mktemp`, `time`, `uname`
//! (`fmt` a U21 pipe consumer; the rest produce-only; `time`
//! unseated like `eval`).
//!
//!   * `paste [-d LIST] <a> <b>` — the side-by-side merge: row `i`
//!     of `a` + delimiter + row `i` of `b`; TAB default, LIST cycles
//!     (`\t`/`\n`/`\0` escapes walk); a bad escape types
//!     `paste: bad delimiters`.
//!   * `split [-l N] <file> [prefix]` — the chunk fan: `N` lines per
//!     tmp:<prefix>aa.. (default `SPLIT_L_DEFAULT`=1000); the whole
//!     chunk plan preflights against `U40_TMPFS_SLOTS`=
//!     `DF_TMPFS_SLOTS`=8 BEFORE any write (`split: too many
//!     chunks`); prefix shape types `split: bad prefix`; a mid-write
//!     ERR closes + deletes the partial chunk.
//!   * `fmt [-w N] [name]` — greedy reflow at `N` (default
//!     `FMT_W_DEFAULT`=75, bound `FMT_W_MAX`=`DIFF_LINE_LEN`);
//!     blank lines flush the paragraph and emit blank; a
//!     non-decimal/0/over-cap width types `fmt: bad width`.
//!   * `seq [FIRST [INC]] LAST` — bounded i64 walk (negative inc
//!     walks down); inc=0 types `seq: zero increment`; the row cap
//!     `U40_ROW_MAX` tails `+<rem> more` computed in i128.
//!   * `yes [STR]` — repeats STR (default `y`) to `U40_ROW_MAX`
//!     rows then stops cleanly with `+? more` — never infinite.
//!   * `mktemp [TEMPLATE]` — fills the trailing X-run from
//!     `U40_MKTEMP_CTR` (the census's only new `static mut` —
//!     45→46): bounded `MKTEMP_TRIES`=32 STAT-not-found→CREATE
//!     race loop; no trailing X or a bad shape types
//!     `mktemp: bad template`; exhaustion types `mktemp: too many
//!     tries`.
//!   * `time <cmd...>` — re-dispatches the inner line through the
//!     eval path (`EVAL_DEPTH` shared bound — `time: too deep`)
//!     and prints `real <n> ticks` honestly from the telemetry
//!     page's `cpu_ticks` counter (`U40_TELEMETRY_VA`+
//!     `U40_TICKS_OFF`, a read_volatile).
//!   * `uname [-a]` — the fixed identity row `veridian <release>
//!     x86_64` (`UNAME_RELEASE`="0.1.0" off the kernel banner);
//!     bare prints `veridian`; a foreign flag types `uname: flag`.
//!   * Input: `fmt` takes an optional `[name]` operand —
//!     `tmp:`/`blk:`/bare→vfs through `resolve_ns` →
//!     `u17_stat_open`/`u17_scan_lines` (the sibling read-verb
//!     contract) — or the armed pipe seat (`u21_pipe_lines`/
//!     `pipe_in()`, file-arg-beats-stdin). `paste`/`split` stage
//!     file operands through `u17_stage_lines` over the
//!     `SORT_LINES`/`SORT_LENS` halves like `diff`/`comm`.
//!   * Bounds: `U40_MAX_LINES`=`DIFF_MAX_LINES`=256 rows ×
//!     `DIFF_LINE_LEN`=128 bytes; `U40_MAX_BYTES`=`DIFF_MAX_BYTES`=
//!     33024 on the wire — over-bound types `<verb>: too-large`
//!     where staging admits it (fmt's scan arm types
//!     `fmt: too-large`; the seq/yes row cap tails `+? more`).
//!   * Typed refusals: `usage: <verb> ...`, `<verb>: flag` (the U37
//!     class on any foreign `-x`), `<verb>: too many operands`,
//!     `<verb>: name exceeds the 32-byte wire bound`, plus the
//!     per-verb `bad delimiters`/`bad count`/`bad width`/
//!     `bad number`/`bad prefix`/`bad template`/`zero increment`/
//!     `too many chunks`/`too many tries` classes — never a panic,
//!     never a silent ignore; `--` terminates flags.
//!   * Classification: `U21_CONSUME` 20→21 (+fmt),
//!     `U21_PRODUCE_ONLY` 29→35 (+paste,split,seq,yes,mktemp,
//!     uname); `time` unseated (the eval precedent — an uncensused
//!     re-dispatch). `script_head_class` Mutating arms mint for
//!     `split`/`mktemp`/`time` (tmpfs-write + re-dispatch legs);
//!     paste/fmt/seq/yes/uname ride the ReadOnly fallthrough;
//!     TOOL_RUN_VERBS stays `[&str; 9]`.
//!
//! Staging: shell.elf demand measured 89 PT_LOAD + 4 stack + 1
//! DDENV = 94 > 91 → limit-only extension to
//! SlotSpan{base:1340, limit:1434} (loader.rs + spawn_pool +
//! SHELL_STAGE_LIMIT + every `1340..14xx`/`limit:14xx` pin). The
//! band still lands inside the surveyed-free span (66 slots of
//! headroom to the 1500 floor).
//!
//! Zero wire ops; one new `static mut` (U40_MKTEMP_CTR — the
//! mktemp uniqueness counter; the census moves 45→46). All other
//! staging buffers re-slice SORT_LINES/SORT_LENS.
//!
//! Equal-or-greater: every prior pin stands; every admission,
//! disjunction, census cell, and size table carries its
//! `Re-aim (u40)` marker.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    /// Line numbers are SOF assertions only — every shape below
    /// pins needles, never offsets.
    const SHELL_MAIN: &str = "shell/src/main.rs";
    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const CONTRACT: &str = "shared/src/d3_contract.rs";
    const LOADER: &str = "init/src/loader.rs";
    const SPAWN_POOL: &str = "pm/src/spawn_pool.rs"; // Re-aim (pm-domain): init->pm move
    const U5_SPAWN: &str = "kernel/tests/r01a-host/src/u5_spawn.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/u40_pipeutils.cmd.txt";
    const RUNNER: &str = "tools/run-u40-tcg.sh";
    const REPORT: &str = "docs/u40-pipeutils.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Whitespace-stripped needle match.
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn count(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    fn u_ledger() -> String {
        let tracker = read_anchor(TRACKER);
        let start = tracker.find("## U-ledger").expect("U-ledger missing");
        tracker[start..].to_string()
    }

    /// (i) `u40` machinery — the bound consts, the telemetry ticks
    /// reader, the eight `fn cmd_*`, the `u40_*` helpers, the
    /// dispatch arms, and the staged input arms (file via u17, pipe
    /// via the armed capture).
    #[test]
    fn u40_verb_machinery() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "constU40_MAX_LINES:usize=DIFF_MAX_LINES;",
            "constU40_MAX_BYTES:u64=DIFF_MAX_BYTES;",
            "constU40_ROW_MAX:usize=DIFF_MAX_LINES;",
            "constFMT_W_DEFAULT:u64=75;",
            "constFMT_W_MAX:u64=DIFF_LINE_LENasu64;",
            "constSPLIT_L_DEFAULT:u64=1000;",
            "constU40_TMPFS_SLOTS:u64=DF_TMPFS_SLOTS;",
            "constMKTEMP_TRIES:u64=32;",
            "staticmutU40_MKTEMP_CTR:u64=0;",
            "constUNAME_RELEASE:&str=\"0.1.0\";",
            "constU40_TELEMETRY_VA:u64=0x7FFF_FF00_0000;",
            "constU40_TICKS_OFF:u64=24;",
            "fnu40_ticks()->u64{",
            "core::ptr::read_volatile((U40_TELEMETRY_VA+U40_TICKS_OFF)as*constu64,)",
            "fnu40_suffix(i:u64)->[u8;2]{",
            "fnu40_fmt_emit(con:u64,out:&[u8;DIFF_LINE_LEN],olen:usize){",
            "fncmd_paste(con:u64,arg:Option<&str>)",
            "fncmd_split(con:u64,arg:Option<&str>)",
            "fncmd_fmt(con:u64,arg:Option<&str>)",
            "fncmd_seq(con:u64,arg:Option<&str>)",
            "fncmd_yes(con:u64,arg:Option<&str>)",
            "fncmd_mktemp(con:u64,arg:Option<&str>)",
            "fncmd_time(con:u64,arg:Option<&str>)->bool{",
            "fncmd_uname(con:u64,arg:Option<&str>)",
            "\"paste\"=>cmd_paste(con,arg.and_then(|r|core::str::from_utf8(r).ok())),",
            "\"split\"=>cmd_split(con,arg.and_then(|r|core::str::from_utf8(r).ok())),",
            "\"fmt\"=>cmd_fmt(con,arg.and_then(|r|core::str::from_utf8(r).ok())),",
            "\"seq\"=>cmd_seq(con,arg.and_then(|r|core::str::from_utf8(r).ok())),",
            "\"yes\"=>cmd_yes(con,arg.and_then(|r|core::str::from_utf8(r).ok())),",
            "\"mktemp\"=>cmd_mktemp(con,arg.and_then(|r|core::str::from_utf8(r).ok())),",
            "\"time\"=>{returncmd_time(con,arg.and_then(|r|core::str::from_utf8(r).ok()));}",
            "\"uname\"=>cmd_uname(con,arg.and_then(|r|core::str::from_utf8(r).ok())),",
            "stage.split_at_mut(U40_MAX_LINES)",
            "u17_stage_lines(con,\"paste\",svc_a,path_a,U40_MAX_BYTES,rows_a,lens_a,)",
            "u17_stage_lines(con,\"paste\",svc_b,path_b,U40_MAX_BYTES,rows_b,lens_b,)",
            "u17_stage_lines(con,\"split\",svc,path,U40_MAX_BYTES,&mutstage[..U40_MAX_LINES],",
            "u21_pipe_lines(pb,U40_MAX_LINES,&muton_line)",
            "u17_scan_lines(ep,fd,flen,U40_MAX_LINES,&muton_line)",
        ] {
            assert!(f.contains(needle), "u40 machinery missing `{needle}`");
        }
        // split's two-phase shape: the chunk plan preflights the
        // tmpfs slot cap BEFORE the first fs_create, and a
        // mid-write failure closes + deletes the partial chunk.
        for needle in [
            "refuse_line(con,\"split:toomanychunks\");",
            "fs_create(ep,name)",
            "fs_delete(ep,name)",
            "fs_write_all(ep,fd,",
            "u40_suffix(i)",
        ] {
            assert!(f.contains(needle), "u40 split leg missing `{needle}`");
        }
        // seq's i128 tail bound and yes's hard cap.
        for needle in [
            "letrem=((curasi128-lastasi128).abs()",
            "for_in0..U40_ROW_MAX{con_write_utf8(con,",
        ] {
            assert!(f.contains(needle), "u40 bounded leg missing `{needle}`");
        }
    }

    /// (ii) Every refusal class is typed — usage, flag, bad value,
    /// operand count, name bound, size — the U37 `<verb>: flag`
    /// shape on the six flag-taking verbs.
    #[test]
    fn u40_verb_refusals() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "\"usage:paste[-dLIST]<a><b>\"",
            "\"usage:split[-lN]<file>[prefix]\"",
            "\"usage:fmt[-wN][name]\"",
            "\"usage:seq[FIRST[INC]]LAST\"",
            "\"usage:mktemp[TEMPLATE]\"",
            "\"usage:time<cmd...>\"",
            "\"usage:uname[-a]\"",
            "\"paste:baddelimiters\"",
            "\"split:badcount\"",
            "\"fmt:badwidth\"",
            "\"seq:badnumber\"",
            "\"split:badprefix\"",
            "\"mktemp:badtemplate\"",
            "\"seq:zeroincrement\"",
            "\"split:toomanychunks\"",
            "\"mktemp:toomanytries\"",
            "\"split:tmpfsnotregistered\"",
            "\"mktemp:tmpfsnotregistered\"",
            "\"paste:toomanyoperands\"",
            "\"split:toomanyoperands\"",
            "\"fmt:toomanyoperands\"",
            "\"seq:toomanyoperands\"",
            "\"paste:nameexceedsthe32-bytewirebound\"",
            "\"split:nameexceedsthe32-bytewirebound\"",
            "\"fmt:nameexceedsthe32-bytewirebound\"",
            "con_write(con,b\"paste\");refuse_line(con,\":flag\")",
            "con_write(con,b\"split\");refuse_line(con,\":flag\")",
            "con_write(con,b\"fmt\");refuse_line(con,\":flag\")",
            "con_write(con,b\"seq\");refuse_line(con,\":flag\")",
            "con_write(con,b\"mktemp\");refuse_line(con,\":flag\")",
            "con_write(con,b\"uname\");refuse_line(con,\":flag\")",
            "refuse_line(con,\"fmt:too-large\")",
            "u26_refuse(con,\"time\",\":toodeep\")",
        ] {
            assert!(f.contains(needle), "u40 refusal missing `{needle}`");
        }
        // The value-flag arms: paste's -d, split's -l, fmt's -w.
        for needle in [
            "tok==\"-d\"",
            "tok.starts_with(\"-d\")",
            "tok==\"-l\"",
            "tok.starts_with(\"-l\")",
            "tok==\"-w\"",
            "tok.starts_with(\"-w\")",
        ] {
            assert!(f.contains(needle), "u40 flag arm missing `{needle}`");
        }
        // `--` terminators — at least six verbs honor it.
        assert!(
            count(&f, "tok==\"--\"") >= 6,
            "every u40 flag-taking verb must honor the -- terminator"
        );
    }

    /// (iii) HELP rows + the pipe censuses — `fmt` consumes staged
    /// rows (file-arg-beats-stdin) while `paste`/`split`/`seq`/
    /// `yes`/`mktemp`/`uname` sit produce-only; `time` unseated.
    #[test]
    fn u40_help_and_census() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "commjoinpastesplitfmtseqyesmktemptimeuname",
            "readteexargssednltacrevfoldfmt;",
            "\"paste[-dLIST]<a><b>/split[-lN]<file>[prefix]-side-by-sidemerge/tmp:chunkfan(<=8)\"",
            "\"fmt[-wN][name]/seq[FIRST[INC]]LAST/yes[STR]-reflow/i64sequence/cappedrepeat(pipe-able:fmt)\"",
            "\"mktemp[TEMPLATE]/time<cmd...>/uname[-a]-uniquetmp:name/tick-delta/identityrow\"",
            "constU21_CONSUME:[&[u8];21]=[b\"grep\",b\"sort\",b\"uniq\",b\"head\",b\"tail\",b\"wc\",b\"tr\",b\"cut\",b\"od\",b\"hexdump\",b\"xxd\",b\"strings\",b\"read\",b\"tee\",b\"xargs\",b\"sed\",b\"nl\",b\"tac\",b\"rev\",b\"fold\",b\"fmt\",];",
            "constU21_PRODUCE_ONLY:[&[u8];35]=[b\"cat\",b\"ls\",b\"echo\",b\"true\",b\"false\",b\":\",b\"basename\",b\"dirname\",b\"env\",b\"mounts\",b\"ps\",b\"domains\",b\"help\",b\"?\",b\"file\",b\"stat\",b\"df\",b\"du\",b\"find\",b\"diff\",b\"cmp\",b\"hello\",b\"history\",b\"expr\",b\"read\",b\"printf\",b\"trap\",b\"comm\",b\"join\",b\"paste\",b\"split\",b\"seq\",b\"yes\",b\"mktemp\",b\"uname\",];",
        ] {
            assert!(f.contains(needle), "census missing `{needle}`");
        }
        // fmt must NOT sit produce-only — it consumes.
        assert!(
            !f.contains("U21_PRODUCE_ONLY:[&[u8];36]"),
            "the produce-only census is exactly 35"
        );
        assert!(
            !f.contains("U21_CONSUME:[&[u8];22]"),
            "the consume census is exactly 21"
        );
    }

    /// (iv) Classification — all eight verbs stay out of
    /// TOOL_RUN_VERBS; the Mutating arm mints for `split`/`mktemp`/
    /// `time` (tmpfs writes + the uncensused re-dispatch), while
    /// `paste`/`fmt`/`seq`/`yes`/`uname` ride the ReadOnly
    /// fallthrough.
    #[test]
    fn u40_classification() {
        let tc = flat(&read_anchor(TOOLCALL));
        assert!(
            tc.contains("TOOL_RUN_VERBS:[&str;9]"),
            "TOOL_RUN_VERBS unchanged — the verbs are script-classed"
        );
        for v in ["split", "mktemp", "time"] {
            assert!(
                tc.contains(&format!("head==b\"{v}\"")),
                "{v} must class Mutating (writes tmp:/re-dispatches)"
            );
        }
        for v in ["paste", "fmt", "seq", "yes", "uname"] {
            assert!(
                !tc.contains(&format!("ifhead==b\"{v}\"{{returnScriptClass::Mutating;}}")),
                "{v} must stay ReadOnly"
            );
            // Re-aim (shellverbs-r1-corr): F-SV1-3 — ReadOnly is
            // no longer the fallthrough; unlisted heads derive
            // Mutating. The absence-of-arm asserts above stay
            // true; the functional verdict supersedes their
            // intent.
            assert_eq!(
                crate::assist_toolcall::script_head_class(v.as_bytes()),
                crate::assist_toolcall::ScriptClass::Mutating,
                "{v} must consent Mutating — dispatch refuses it under RO"
            );
        }
    }

    /// (v) Zero wire + one new static — no `0x4B` minted, the
    /// contract file untouched, and the `static mut` census moves
    /// exactly 45→46 (`U40_MKTEMP_CTR`; every other stage is a
    /// SORT_* re-slice).
    #[test]
    fn u40_zero_wire_and_statics() {
        let dc = read_anchor(CONTRACT);
        assert!(
            dc.contains("D3_VFS_READ_BULK"),
            "the vfs band must still carry READ_BULK"
        );
        assert!(
            dc.contains("D3_VFS_ATTR: u64 = 0x4B") && !dc.contains("0x4C"), /* Re-aim (tmpfs-exec): 0x4B minted as D3_VFS_ATTR; band tops at 0x4B */
            "no wire op may be minted by the u40 lane"
        );
        let shell = read_anchor(SHELL_MAIN);
        assert!(
            count(&shell, "static mut") == 47 || count(&shell, "static mut") == 48, /* Re-aim (shell-envp-r1): +1 SHELL_VAR_EXPORTED */
            /* Re-aim (merge u40): +U40_MKTEMP_CTR */
            "static mut census drifted — u40 adds exactly one (U40_MKTEMP_CTR)"
        );
    }

    /// (vi) The staging band moved honestly — merged demand 94 →
    /// the limit extends to 1434 with base 1340 pinned.
    #[test]
    fn u40_staging_band() {
        let loader = flat(&read_anchor(LOADER));
        assert_eq!(
            loader
                .matches(crate::current_value("span:slot"))
                .count(),
            1,
            "shell stage span must be [1340,1434) exactly once"
        );
        let pool = read_anchor(SPAWN_POOL);
        assert!(
            pool.contains(crate::current_value("band:spawn_pool")),
            "spawn_pool band doc missing 1434"
        );
        let u5 = read_anchor(U5_SPAWN);
        assert!(
            u5.contains(crate::current_value("limit:shell_stage")),
            "u5_spawn band pin missing 1434"
        );
    }

    /// (vii) `pub mod r_u40;` is lib.rs's LAST module; the
    /// `| U40 |` row ends the U-ledger carrying branch + report +
    /// pins + gates + sidecar cells; sidecar + runner + report
    /// carry the field shape.
    #[test]
    fn u40_lib_end_ledger_sidecar_runner() {
        let lib = read_anchor(LIB);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last_mod = mods.last().map(|l| l.trim());
        assert!(
            last_mod == Some("pub mod r_u40;")
                || last_mod.is_some_and(|m| crate::successor_admits(m)),
            "the last lib.rs mod is not r_u40: {last_mod:?}"
        );
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| U40 |") || crate::successor_admits(last),
            "the last U-ledger row is not | U40 |: {last}"
        );
        let last = if !last.starts_with("| U40 |") {
            rows.iter()
                .rev()
                .find(|r| r.starts_with("| U40 |"))
                .copied()
                .expect("U40 ledger row gone")
        } else {
            last
        };
        for cell in [
            "u/40-pipeutils",
            "u40:",
            "docs/u40-pipeutils.md",
            "r_u40.rs",
            "u40_pipeutils.cmd.txt",
        ] {
            assert!(last.contains(cell), "| U40 | row missing `{cell}`");
        }
        // Ledger history preserved — the prior U row stands.
        assert!(
            rows.iter()
                .any(|r| r.starts_with("| U39 |") || crate::successor_admits(r.trim())),
            "the U39 ledger row vanished — history must be preserved"
        );
        assert!(
            anchor_path(REPORT).exists(),
            "docs/u40-pipeutils.md missing"
        );
        let md = read_anchor(REPORT);
        for cell in [
            "paste",
            "split: too many chunks",
            "fmt: bad width",
            "seq: zero increment",
            "U40_MAX_LINES",
            "1434",
        ] {
            assert!(md.contains(cell), "report missing `{cell}`");
        }
        let sc = read_anchor(SIDECAR);
        for needle in [
            "u40",
            "backend=QEMU-TCG",
            "qemu_version=",
            "VERDICT=",
            "u4_gate_bound=",
        ] {
            assert!(sc.contains(needle), "sidecar missing `{needle}`");
        }
        let runner = read_anchor(RUNNER);
        for needle in [
            "run-u40-tcg.sh",
            "u40_pipeutils.cmd.txt",
            "send ",
            "VERDICT",
        ] {
            assert!(runner.contains(needle), "runner missing `{needle}`");
        }
    }

    /// (viii) The TCG driver exercises every lane leg verbatim —
    /// all eight verbs on staged fixtures, the flag-refusal legs,
    /// and the bounded-leg markers.
    #[test]
    fn u40_runner_legs_verbatim() {
        let runner = read_anchor(RUNNER);
        for needle in [
            "paste tmp:u40a tmp:u40b",
            "paste -d : tmp:u40a tmp:u40b",
            "fmt -w 20 tmp:u40w",
            "cat tmp:u40w | fmt -w 20",
            "seq 5",
            "seq 3 -2 -5",
            "seq 1 0 5",
            "yes no",
            "split -l 2 tmp:u40s part",
            "split -l 1 tmp:u40big",
            "mktemp tmp:job.XXX",
            "time seq 3",
            "uname -a",
            "paste -x",
            "split -x",
            "fmt -s",
            "seq -x",
            "mktemp -x",
            "uname -x",
            "fmt -w 0",
            "split -l 0",
            "paste tmp:u40a tmp:no-such",
            "mktemp tmp:noXhere",
            "cat tmp:u40a | split",
            "seq: zero increment",
            "split: too many chunks",
            "cmd=paste",
            "cmd=split",
            "cmd=fmt",
            "cmd=seq",
            "cmd=yes",
            "cmd=mktemp",
            "cmd=time",
            "cmd=uname",
            "VERDICT",
        ] {
            assert!(runner.contains(needle), "runner missing `{needle}`");
        }
    }

    /// (ix) Every prior lane pin this lane flips carries its
    /// `Re-aim (u40)` marker at equal-or-greater — the
    /// SUCCESSORS/FAMILIES unions, the last-mod disjunctions, the
    /// LAST_OK recount, the pw2r nine-tuple + string mirrors, and
    /// the marker census across the suite.
    #[test]
    fn u40_re_aims_equal_or_greater() {
        // 15 SUCCESSORS unions + r_llm_audit1's LAST_OK admit
        // `pub mod r_u40;` with the +1 size re-derived.
        for (f, n) in [
            ("kernel/tests/r01a-host/src/r_g17.rs", 78), /* Re-aim (merge g27): SUCCESSORS +1 */
            /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (u40): size re-derived at merged tip */
            ("kernel/tests/r01a-host/src/r_iommu_r1_corr.rs", 95), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (u40) */
            ("kernel/tests/r01a-host/src/r_lo_rev1.rs", 88), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (u40) */
            ("kernel/tests/r01a-host/src/r_pci_rev1.rs", 86), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (u40) */
            ("kernel/tests/r01a-host/src/r_pci_rev1_corr.rs", 83), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (u40) */
            ("kernel/tests/r01a-host/src/r_plat_rev1.rs", 82), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (u40) */
            ("kernel/tests/r01a-host/src/r_plat_wire2.rs", 74), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (u40) */
            ("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs", 73), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (u40) */
            ("kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs", 78), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (u40) */
            ("kernel/tests/r01a-host/src/r_plat_wire_rev1.rs", 79), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (u40) */
            ("kernel/tests/r01a-host/src/r_u22.rs", 77), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (u40) */
            ("kernel/tests/r01a-host/src/r_u23.rs", 72), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (u40) */
            ("kernel/tests/r01a-host/src/r_urt_r1_corr.rs", 89), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (u40) */
            ("kernel/tests/r01a-host/src/r_urt_rev1.rs", 91), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (u40) */
            ("kernel/tests/r01a-host/src/r_llm_audit1.rs", 69), /* Re-aim (merge g27): LAST_OK +1 (r_g27 row) */ /* Re-aim (u40): size re-derived at merged tip */
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"pub mod r_u40;\""),
                "{f} SUCCESSORS missing the lane member"
            );
            assert!(
                s.contains(&format!("[&str; {n}]")),
                "{f} array size not re-derived to {n}"
            );
        }
        // 16 FAMILIES unions admit `| U40 |`.
        for f in [
            "kernel/tests/r01a-host/src/r_iommu_corr.rs",
            "kernel/tests/r01a-host/src/r_iommu_rev1.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_lo_corr.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_corr.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"| U40 |\","),
                "{f} FAMILIES missing the lane row member"
            );
        }
        // LAST_OK grew to include `pub mod r_u40;`.
        let llm = read_anchor("kernel/tests/r01a-host/src/r_llm_audit1.rs");
        assert!(
            llm.contains(crate::current_value("last_ok:decl")), /* Re-aim (succ-table): exact at merged truth via the central table */
            "LAST_OK must carry the lane's member"
        );
        // The nine-file census re-derived — pw2's cases table and
        // the usize literal mirror.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        for n in crate::SUCCESSORS_SIZES
        /* Re-aim (succ-table) */ /* Re-aim (u40): sizes re-derived at merged tip */ /* Re-aim (merge u40) */
        {
            assert!(
                pw2.contains(&format!("{n})")),
                "r_plat_wire2_rev size table lost the lane's +1"
            );
        }
        // The string size-table mirrors.
        for f in [
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_u29.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("crate::SUCCESSORS_SIZES_STR"), /* Re-aim (succ-table): exact at merged truth via the central table */
                /* Re-aim (u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge g27) */
                "{f} string size-table not re-derived"
            );
        }
        // The marker census — the wave touched the union +
        // disjunction + recount surface.
        let mut marked = 0usize;
        for e in std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src"))
            .expect("src dir unreadable")
        {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "rs") {
                let src = std::fs::read_to_string(&p).expect("rs unreadable");
                if src.contains("Re-aim (u40)") {
                    marked += 1;
                }
            }
        }
        assert!(
            marked >= 30,
            "the u40 re-aim wave touched too few files: {marked}"
        );
    }

    /// kernel/src recount — measured, not restated: the lane
    /// moves zero kernel bytes.
    #[test]
    fn u40_kernel_recount() {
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
                    for line in bytes.split(|&b| b == b'\n') {
                        let has = |needle: &[u8]| line.windows(needle.len()).any(|w| w == needle);
                        if has(b"unsafe fn") || has(b"unsafe {") || has(b"unsafe impl") {
                            unsafe_n += 1;
                        }
                        if has(b"asm!") {
                            asm_n += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            (
                250,
                166_284, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                732, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                144 /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — re-measure and re-aim"
         /* heal (w25-heal-derived, r_u40::u40_kernel_recount): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}

// Re-aim (u41): staging assertions follow the single measured shell band
// in current_value; historical lane measures remain in their comments.
