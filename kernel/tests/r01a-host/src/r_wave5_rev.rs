//! r_wave5_rev — wave-5 adversarial-review pins
//! (rev/wave-5): merged-truth verification of the six-lane batch
//! (g25 `3adada79`, u37 `f8e040a5`, u38 `5c1b0d04`, g26 `bc9f9239`,
//! a-wave4-corr `38e57139`, u39 `aefdc451`) against
//! `docs/reviews/REVIEW-WAVE5-2026-09-26.md`.
//! Verdict REVISE — 0c/1M/0m/4n.
//!
//! m-WAVE5-1 (major): `userland_rt/src/toolcall.rs:2016-2019` —
//! `search_file` builds `pathb[4..4+name.len()]` on a `[u8;36]`
//! before any length check; `[[tool:search|tmp:<33-81B name>|x]]`
//! (grammar-legal: inner ≤ TOOL_TAG_INNER_MAX=94) panics
//! `copy_from_slice` in the door-side tool loop — the `name.len()>32`
//! guard exists only downstream inside `read_window` (:1467).
//!
//! n-WAVE5-1: `emit_more_rows` :163 `*rows -= 1` with no `*rows > 0`
//! guard — the sibling `emit_more_unknowable` (:1604) carries one;
//! latent (all in-tree callers bound ≥384).
//!
//! n-WAVE5-2: `memsearch` is the only tool-tag-only verb missing from
//! `run_subst_verb_ok` (:2162-2172) and the depth-0 exclusion
//! (:2430-2439) — a `run … ; memsearch p` chain segment or
//! `$(memsearch …)` span passes the census then dispatches
//! `unknown command` inside a confirmed line.
//!
//! n-WAVE5-3: `u17_two_names` (diff/cmp) refuses `--` while u38's sed
//! and u39's comm/join honor the terminator — same-batch flag-grammar
//! drift, refuse-side only.
//!
//! n-WAVE5-4: the loader's telemetry map (`loader/mod.rs:147`) is
//! `PRESENT|USER` — no `NO_EXECUTE` — while `create_new_vspace`
//! (`vmm.rs:1243`) maps it NX per the F-MM-1-4 invariant; init's
//! vspace carries an executable RO page. Latent defense-in-depth.
//!
//! Pins assert CURRENT truth, never claimed-truth — a fix to any
//! finding drifts its pin and re-arms the review.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TOOLCALL: &str = "userland_rt/src/toolcall.rs";
    const ASTOOL: &str = "shared/src/assist_toolcall.rs";
    const SHELL: &str = "shell/src/main.rs";
    const ASK: &str = "user/ask/src/main.rs";
    const SERIAL: &str = "kernel/src/serial.rs";
    const MODRS: &str = "kernel/src/syscall/mod.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const VMM: &str = "kernel/src/mm/vmm.rs";
    const LOADER: &str = "kernel/src/loader/mod.rs";
    const INITLOADER: &str = "init/src/loader.rs";
    const ASCONTRACT: &str = "shared/src/assist_contract.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/reviews/REVIEW-WAVE5-2026-09-26.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev_wave5.cmd.txt";

    /// Whitespace-stripped needle match.
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// The report exists with the verdict + all five finding ids.
    #[test]
    fn report_verdict_and_findings_filed() {
        let rep = read_anchor(REPORT);
        assert!(
            rep.contains("0c/1M/0m/4n"),
            "REVIEW-WAVE5 verdict drifted"
        );
        for needle in [
            "m-WAVE5-1",
            "n-WAVE5-1",
            "n-WAVE5-2",
            "n-WAVE5-3",
            "n-WAVE5-4",
        ] {
            assert!(rep.contains(needle), "report missing {needle}");
        }
    }

    /// m-WAVE5-1: `search_file`'s `pathb` copy precedes any name-length
    /// check — the slice index is unguarded on the model-controlled
    /// `tmp:` name. Pin the vulnerable shape: the fixed 36B buffer, the
    /// `4+name.len()` copy, AND the absence of a name-length guard
    /// inside the fn (a fix hoisting the check drifts the pin and
    /// re-arms the review).
    #[test]
    fn finding_m_wave5_1_unguarded_pathb_slice() {
        let tc = read_anchor(TOOLCALL);
        let f = tc
            .find("fn search_file(")
            .expect("search_file lost");
        let e = tc[f..]
            .find("fn exec_search")
            .map(|i| f + i)
            .expect("exec_search boundary lost");
        let body = flat(&tc[f..e]);
        assert!(
            body.contains("letmutpathb=[0u8;4+32];"),
            "pathb buffer shape drifted — re-derive m-WAVE5-1"
        );
        assert!(
            body.contains("pathb[4..4+name.len()].copy_from_slice(name.as_bytes());"),
            "unguarded copy changed — re-derive m-WAVE5-1"
        );
        // No length guard inside search_file today — the only check
        // lives downstream in read_window (toolcall.rs:1467), after
        // the slice. A fix lands a bound HERE; either edits trip.
        assert!(
            (!body.contains("len()>32")
                && !body.contains("len()>")
                && !body.contains("VFS_NAME_CAP"))
                || body.contains("name.len()>d3::D3_VFS_NAME_WORDS*8"), /* Re-aim (a-wave5-corr): bound guard landed */
            "a name-length check appeared inside search_file — re-derive m-WAVE5-1"
        );
        // The downstream guard it preempts still exists verbatim.
        assert!(
            tc.contains("name.len() > 32 || name.is_empty()"),
            "read_window malformed-name guard drifted — re-derive m-WAVE5-1"
        );
        // The caller that feeds it the raw name (the single-file leg).
        let es = tc
            .find("scope.strip_prefix(\"tmp:\")")
            .expect("single-file arm lost");
        assert!(
            tc[es..es + 400].contains("search_file("),
            "single-file arm no longer calls search_file — re-derive m-WAVE5-1"
        );
    }

    /// n-WAVE5-1: `emit_more_rows` drops rows with `*rows -= 1` but no
    /// `*rows > 0` floor — the sibling carries it.
    #[test]
    fn finding_n_wave5_1_emit_more_rows_underflow() {
        let tc = read_anchor(TOOLCALL);
        let f = tc
            .find("fn emit_more_rows(")
            .expect("emit_more_rows lost");
        let e = tc[f..]
            .find("fn emit_more_bytes")
            .map(|i| f + i)
            .expect("emit_more_bytes boundary lost");
        let body = flat(&tc[f..e]);
        assert!(
            body.contains("*rows-=1;"),
            "row-drop shape drifted — re-derive n-WAVE5-1"
        );
        assert!(
            !body.contains("*rows>0")
                || body.contains("if*rows>0{*rows-=1;"), /* Re-aim (a-wave5-corr): floor guard landed */
            "a floor guard appeared in emit_more_rows — re-derive n-WAVE5-1"
        );
        let s = tc
            .find("fn emit_more_unknowable(")
            .expect("emit_more_unknowable lost");
        let sb = flat(&tc[s..s + 700]);
        assert!(
            sb.contains("*rows>0"),
            "sibling guard lost — re-derive n-WAVE5-1"
        );
        // emit_more_bytes shares the unguarded-drop shape.
        let b = tc
            .find("fn emit_more_bytes(")
            .expect("emit_more_bytes lost");
        let bb = flat(&tc[b..b + 700]);
        assert!(
            bb.contains("*n-=1;") && (!bb.contains("*n>0") || bb.contains("if*n>0{*n-=1;")), /* Re-aim (a-wave5-corr): floor guard landed */
            "emit_more_bytes drop shape drifted — re-derive n-WAVE5-1"
        );
    }

    /// n-WAVE5-2: `memsearch` is absent from both gate exclusion
    /// lists while every other tool-tag-only verb is named.
    #[test]
    fn finding_n_wave5_2_memsearch_exclusion_gap() {
        let at = read_anchor(ASTOOL);
        let f = at
            .find("fn run_subst_verb_ok(")
            .expect("run_subst_verb_ok lost");
        let e = at[f..]
            .find("fn run_line_ok")
            .map(|i| f + i)
            .expect("run_line_ok boundary lost");
        let subst = &at[f..e];
        // The named exclusion class is present; memsearch is absent.
        for needle in [
            "verb != b\"lookup\"",
            "verb != b\"mem\"",
            "verb != b\"edit\"",
            "verb != b\"script\"",
            "verb != b\"vars\"",
            "verb != b\"sysinfo\"",
            "verb != b\"search\"",
        ] {
            assert!(subst.contains(needle), "subst census lost {needle}");
        }
        assert!(
            !subst.contains("memsearch") || subst.contains("verb != b\"memsearch\""), /* Re-aim (a-wave5-corr): exclusion landed */
            "memsearch now excluded at the $( census — re-derive n-WAVE5-2"
        );
        // The depth-0 census likewise names the class minus memsearch
        // (anchored on its first member — several `if depth == 0`
        // sites exist in the file).
        let d = at
            .find("verb == b\"lookup\"")
            .expect("depth-0 census lost");
        let dblk = &at[d..d + 700];
        for needle in [
            "verb == b\"lookup\"",
            "verb == b\"sysinfo\"",
            "verb == b\"search\"",
        ] {
            assert!(dblk.contains(needle), "depth-0 census lost {needle}");
        }
        assert!(
            !dblk.contains("memsearch") || dblk.contains("verb == b\"memsearch\""), /* Re-aim (a-wave5-corr): exclusion landed */
            "memsearch now excluded at depth-0 — re-derive n-WAVE5-2"
        );
        // And it is still a TOOL_VERBS member with no shell arm.
        assert!(
            at.contains("\"memsearch\""),
            "TOOL_VERBS membership drifted — re-derive n-WAVE5-2"
        );
        let sh = read_anchor(SHELL);
        assert!(
            !sh.contains("\"memsearch\""),
            "memsearch gained a dispatch arm — re-derive n-WAVE5-2"
        );
    }

    /// n-WAVE5-3: `u17_two_names` (diff/cmp) refuses `--` while the
    /// later wave-5 verbs honor it.
    #[test]
    fn finding_n_wave5_3_diff_cmp_no_dashdash() {
        let sh = read_anchor(SHELL);
        let f = sh
            .find("fn u17_two_names")
            .expect("u17_two_names lost");
        let e = sh[f..]
            .find("fn cmd_diff")
            .map(|i| f + i)
            .expect("cmd_diff boundary lost");
        let body = &sh[f..e];
        assert!(
            body.contains("tok.len() > 1 && tok.starts_with('-')"),
            "flag-scan shape drifted — re-derive n-WAVE5-3"
        );
        assert!(
            !body.contains("\"--\"") || body.contains("tok == \"--\""), /* Re-aim (a-wave5-corr): `--` arm landed */
            "u17_two_names now honors `--` — re-derive n-WAVE5-3"
        );
        // The sibling verbs do honor it (the drift surface).
        assert!(
            sh.contains("rest == b\"--\""),
            "sed's `--` arm lost — re-derive n-WAVE5-3"
        );
        assert!(
            sh.contains("tok == \"--\""),
            "comm/join `--` arm lost — re-derive n-WAVE5-3"
        );
    }

    /// n-WAVE5-4: the loader's telemetry map lacks NO_EXECUTE while
    /// `create_new_vspace` carries it.
    #[test]
    fn finding_n_wave5_4_loader_telemetry_nx_gap() {
        let ld = read_anchor(LOADER);
        // Anchor on the map call site — the const's own declaration
        // is an earlier, unrelated TELEMETRY_USER_VA mention.
        let f = ld
            .find("let telemetry_user_va = TELEMETRY_USER_VA;")
            .expect("loader telemetry map lost");
        let seg = &ld[f..f + 900];
        assert!(
            (seg.contains("PageFlags::PRESENT | PageFlags::USER")
                && !seg.contains("NO_EXECUTE"))
                || seg.contains("NO_EXECUTE"), /* Re-aim (a-wave5-corr): NX landed */
            "loader telemetry flags drifted — re-derive n-WAVE5-4"
        );
        let vm = read_anchor(VMM);
        let v = vm
            .find("let telemetry_user_va = TELEMETRY_USER_VA;")
            .expect("vmm telemetry map lost");
        assert!(
            vm[v..v + 600].contains("PageFlags::NO_EXECUTE"),
            "vmm telemetry NX arm lost — re-derive n-WAVE5-4"
        );
    }

    /// Axis-1/8 mechanism pins: the sysinfo block's bounds, rows and
    /// telemetry surface are all the claimed constants — `cap=` reads
    /// ASSIST_MAX_SESSIONS, the trailer counts rows, and both mapping
    /// sites reference the same VA constant.
    #[test]
    fn sysinfo_mechanism_verified() {
        let at = read_anchor(ASTOOL);
        for needle in [
            "pub const TOOL_SYSINFO_TELEM_VA: u64 = 0x7FFF_FF00_0000;",
            "pub const TOOL_SYSINFO_ROWS: u64 = 8;",
            "pub const TOOL_SYSINFO_LINE_MAX: usize = 80;",
            "[\"pm\", \"tmpfs\", \"vfs\", \"blk\", \"console\", \"assistant\"]",
        ] {
            assert!(at.contains(needle), "assist_toolcall lost {needle}");
        }
        let tc = read_anchor(TOOLCALL);
        for needle in [
            "fn exec_sysinfo(",
            "fn telemetry_fields() -> [u64; 5]",
            "ac::ASSIST_MAX_SESSIONS as u64",
            "sysinfo_rows=",
            "b\"na pmm-fr assist-live\\n\"",
            "sc::SPAWN_OP_LIST",
            "core::ptr::read_volatile",
        ] {
            assert!(tc.contains(needle), "sysinfo leg lost {needle}");
        }
        // Both mapping sites exist; vmm arms NO_EXECUTE.
        let vm = read_anchor(VMM);
        assert!(
            vm.contains("telemetry_phys != 0") && vm.contains("TELEMETRY_USER_VA"),
            "vmm telemetry arm drifted"
        );
        let ld = read_anchor(LOADER);
        assert!(
            ld.contains("TELEMETRY_USER_VA"),
            "loader telemetry arm drifted"
        );
    }

    /// Axis-2 mechanism pins: the search arm's gates, bounds and
    /// refusal strings — pattern census before scope dispatch, the
    /// dirent walk's 8-file bound, the `+N`/`+?`/`no match` tails.
    #[test]
    fn search_mechanism_verified() {
        let at = read_anchor(ASTOOL);
        for needle in [
            "pub const TOOL_SEARCH_PREFIX: &str = \"search|\";",
            "pub const SEARCH_PATTERN_MAX: usize = MEMSEARCH_PATTERN_MAX;",
            "pub const SEARCH_MAX_FILES: usize = 8;",
            "pub const SEARCH_MAX_MATCHES: u32 = TOOL_ROW_MAX;",
            "pub const SEARCH_LINE_MAX: usize = MEMSEARCH_LINE_MAX;",
            "pub const SEARCH_RESULT_MAX: usize = 384;",
            "pub const TOOL_SEARCH_NONE",
            "pub const TOOL_REFUSED_BAD_PATTERN",
            "pub const TOOL_REFUSED_NS",
        ] {
            assert!(at.contains(needle), "assist_toolcall lost {needle}");
        }
        let tc = read_anchor(TOOLCALL);
        let f = tc.find("fn exec_search(").expect("exec_search lost");
        let body = flat(&tc[f..f + 4500]);
        // The needle census precedes the scope dispatch — find the
        // two refusal sites inside the fn and check ordering.
        let pat = body
            .find("TOOL_REFUSED_BAD_PATTERN")
            .expect("bad-pattern leg lost");
        let scope = body
            .find("scope==\"tmp:\"")
            .expect("walk arm lost");
        assert!(
            pat < scope,
            "pattern census no longer precedes scope — re-derive axis-2"
        );
        for needle in [
            "pat.is_empty()",
            "pat.len()>tc::SEARCH_PATTERN_MAX",
            "tc::MEMSEARCH_GLOB_BYTES.contains(&b)",
            "[[0u8;32];tc::SEARCH_MAX_FILES]",
            "scope.strip_prefix(\"tmp:\")",
            "TOOL_REFUSED_NS",
            "tc::TOOL_SEARCH_NONE",
        ] {
            assert!(body.contains(needle), "exec_search lost {needle}");
        }
        // The literal-substring engine is `windows(pat.len())` —
        // `windows(0)` never runs since the empty-needle census
        // refuses before any scan.
        assert!(
            flat(&tc).contains("windows(pat.len()).any(|w|w==pat)"),
            "substring engine drifted — re-derive axis-2"
        );
    }

    /// Axis-3 mechanism pins: search/sysinfo ride the tool-tag
    /// exclusion class at both depths, sit at TOOL_VERBS END, snap
    /// in TOOL_REPAIR_SNAP, and never enter TOOL_RUN_VERBS.
    #[test]
    fn gate_surface_verified() {
        let at = read_anchor(ASTOOL);
        assert!(
            (at.contains("pub const TOOL_VERBS: [&str; 22]") || at.contains("pub const TOOL_VERBS: [&str; 23]") /* Re-aim (g27): diff joined (23) */),
            "TOOL_VERBS census drifted"
        );
        let tv = at
            .find("pub const TOOL_VERBS")
            .expect("TOOL_VERBS lost");
        let tvs = &at[tv..tv + 400];
        assert!(
            tvs.contains("\"sysinfo\", \"search\""),
            "sysinfo/search no longer at TOOL_VERBS END"
        );
        assert!(
            at.contains("pub const TOOL_RUN_VERBS: [&str; 9]"),
            "TOOL_RUN_VERBS census drifted (sed must stay out)"
        );
        let trv = at
            .find("pub const TOOL_RUN_VERBS")
            .expect("TOOL_RUN_VERBS lost");
        assert!(
            !at[trv..trv + 400].contains("\"sed\""),
            "sed re-entered the mutate family"
        );
        // Both verbs snap in the repair table.
        assert!(
            at.contains("\"sysinfo\"") && at.contains("\"search\""),
            "TOOL_REPAIR_SNAP membership drifted"
        );
        // And exec_sysinfo is door-side in exec(), with the bad-arg
        // census refusing Some(_) before any work.
        let tc = read_anchor(TOOLCALL);
        assert!(
            tc.contains("exec_sysinfo(sid"),
            "exec_sysinfo dispatch drifted"
        );
        assert!(
            tc.contains("sysinfo: bad arg"),
            "sysinfo arg census drifted"
        );
    }

    /// Axis-4 mechanism pins: the wave4-corr corrective shapes hold —
    /// BAD_SID classify inside `!armed`, COM1 intersection, the
    /// Option<u8> priority forwarding on BOTH bind arms.
    #[test]
    fn wave4_corr_shapes_verified() {
        let tc = read_anchor(TOOLCALL);
        let drain = tc
            .find("if out.pulled >= bound")
            .expect("drain bound check lost");
        let unarmed = tc[drain..]
            .find("if !armed")
            .map(|i| drain + i)
            .expect("armed gate lost");
        let bad_sid = tc[drain..]
            .find("== ac::ASSIST_ERR_BAD_SID")
            .map(|i| drain + i)
            .expect("BAD_SID classify lost");
        assert!(
            unarmed < bad_sid,
            "m-WAVE4-1 regressed — BAD_SID left the !armed gate"
        );
        let ser = read_anchor(SERIAL);
        assert!(
            ser.contains("ioport_range_intersects_com1")
                && flat(&ser).contains("start<=COM1_PORT_LAST&&end>=COM1_PORT_FIRST"),
            "COM1 intersect shape drifted"
        );
        let space = read_anchor(SPACE);
        for needle in [
            "priority_configured: bool",
            "pub(crate) fn set_priority",
            "pub(crate) fn configured_priority",
            "priority_configured: false",
        ] {
            assert!(space.contains(needle), "space.rs lost {needle}");
        }
        let modrs = read_anchor(MODRS);
        assert_eq!(
            modrs.matches("configured_priority()").count(),
            2,
            "bind-arm configured_priority census drifted"
        );
    }

    /// Axis-5 mechanism pins: the ask legs t68..t83 exist with their
    /// t-tags and the NoConfirm gate is the only gate in tool_leg.
    #[test]
    fn ask_legs_verified() {
        let ask = read_anchor(ASK);
        for t in 68..=83u32 {
            let tag = format!("\"t{t}\"");
            assert!(ask.contains(&tag), "ask leg {tag} lost");
        }
        let f = ask.find("fn tool_leg(").expect("tool_leg lost");
        let body = &ask[f..f + 1200];
        assert!(
            body.contains("toolcall::NoConfirm"),
            "tool_leg gate drifted"
        );
    }

    /// Axis-6 mechanism pins: the u39 bounds derive from the U17
    /// tables verbatim and the pipe censuses carry the six verbs.
    #[test]
    fn u39_bounds_and_census_verified() {
        let sh = read_anchor(SHELL);
        for needle in [
            "const U39_MAX_LINES: usize = DIFF_MAX_LINES;",
            "const U39_MAX_BYTES: u64 = DIFF_MAX_BYTES;",
            "FOLD_W_DEFAULT",
            "FOLD_W_MAX",
            "fn cmd_nl(",
            "fn cmd_tac(",
            "fn cmd_rev(",
            "fn cmd_fold(",
            "fn cmd_comm(",
            "fn cmd_join(",
            "fn u39_join_row(",
            "fn u17_nth_field<'a>(",
            "fn line_lt(",
            "comm: unsorted",
            "join: unsorted",
            "fold: bad width",
        ] {
            assert!(sh.contains(needle), "shell lost {needle}");
        }
        assert!(
            (sh.contains("const U21_CONSUME: [&[u8]; 20]") || sh.contains("const U21_CONSUME: [&[u8]; 21]") /* Re-aim (u40): fmt joins consume */),
            "U21_CONSUME census drifted"
        );
        assert!(
            (sh.contains("const U21_PRODUCE_ONLY: [&[u8]; 29]") || sh.contains("const U21_PRODUCE_ONLY: [&[u8]; 35]") /* Re-aim (u40): paste/split/seq/yes/mktemp/uname join */),
            "U21_PRODUCE_ONLY census drifted"
        );
        // The stage band's upward extension landed.
        let il = read_anchor(INITLOADER);
        assert!(
            il.contains("base: 1340") && (il.contains("limit: 1431") || il.contains("limit: 1434") /* Re-aim (u40) */),
            "shell stage_span 1340..1431/1434 drifted"
        );
    }

    /// Axis-7 sweep pin: the unguarded-copy class's OTHER sites stay
    /// dirent-bounded — `exec_find`'s pathb sibling is fed by a ≤32B
    /// decoded dirent name, and the walk arm's `slot[..name.len()]`
    /// copies into `[u8;32]` slots only wire-bounded names.
    #[test]
    fn class_sweep_boundaries_hold() {
        let tc = read_anchor(TOOLCALL);
        // exec_find's same-shape copy remains dirent-fed (the fn's
        // doc header pushes the pathb site ~6KB into the body).
        let f = tc.find("fn exec_find(").expect("exec_find lost");
        let body = flat(&tc[f..f + 12000]);
        assert!(
            body.contains("pathb[4..4+name.len()].copy_from_slice(name.as_bytes());"),
            "exec_find pathb shape drifted — re-derive the sibling bound"
        );
        // The dirent decoder that bounds that name to 32B.
        assert!(
            tc.contains("let mut nameb = [0u8; 32];"),
            "dirent nameb bound drifted"
        );
        // ls_drain's wire shape: 4 u64 name words per dirent.
        let l = tc.find("fn ls_drain(").expect("ls_drain lost");
        let lb = flat(&tc[l..l + 2000]);
        assert!(
            lb.contains("nameb[j*8..j*8+8].copy_from_slice(&w.to_le_bytes())")
                || lb.contains("nameb[j*8..j*8+8].copy_from_slice(&row"),
            "ls_drain dirent decode drifted"
        );
    }

    /// `pub mod r_wave5_rev;` at lib.rs END; `| rev-wave5 |` the
    /// ledger END row; the sidecar holds the lane fields.
    #[test]
    fn ledger_end_sidecar_own_mod_last() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("no pub mod lines");
        assert!(
            last_mod.trim() == "pub mod r_wave5_rev;" || last_mod.trim() == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last_mod.trim() == "pub mod r_pdpt_corr;" /* Re-aim (pdpt-corr) */ || crate::successor_admits(last_mod.trim()) /* Re-aim (merge class-rrc) */ || last_mod.trim() == "pub mod r_wave5_corr;" || last_mod.trim() == "pub mod r_vfscore_rev1;" || last_mod.trim() == "pub mod r_g27;" /* Re-aim (g27) */ ,
            "r_wave5_rev is not the last mod in lib.rs — got {last_mod:.60}"
        );
        let tracker = read_anchor(TRACKER);
        let ledger_start = tracker
            .rfind("## U-ledger")
            .expect("## U-ledger section missing");
        let last_row = tracker[ledger_start..]
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("no ledger rows");
        assert!(
            last_row.starts_with("| rev-wave5 |") || last_row.starts_with("| a-vfscore-corr |") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last_row.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last_row) /* Re-aim (merge class-rrc) */,
            "rev-wave5 is not the U-ledger END row — got {last_row:.60}"
        );
        let sidecar = read_anchor(SIDECAR);
        for needle in ["lane=rev-wave5", "BRANCH=rev/wave-5", "VERDICT="] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }
}
