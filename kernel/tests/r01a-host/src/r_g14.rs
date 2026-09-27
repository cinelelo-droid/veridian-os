//! Track G.14 (ai/g14-meminject): the assistant memory's READ half —
//! the `[memory]` block auto-injected into every turn's PROMPT
//! bytes, bounded. G12 landed the `assist_mem_<slug>` write arm;
//! the gap it left is that the model never SEES its memories —
//! recall needed an explicit `cat` turn. This lane closes it
//! client-side: before a turn's PROMPT goes on the wire, the shared
//! `assist_turn` composes `preamble + [memory] + history + turn`
//! where the block renders each `assist_mem_<slug>`'s bytes as
//! `<slug>: <text>` lines in census order.
//!
//! Zero wire: the block rides inside ordinary PROMPT bytes, opaque
//! to the contract — the same posture as G13's few-shot. R-AI-4
//! intact: the assistant domain gains no awareness; the census +
//! pulls are the CALLING client's own tmpfs door (the same surface
//! `ls`/`cat`/`write` already use). Honest bound stands: injection
//! is not liveness — TOOL_LIVE stays whatever the model earns.
//!
//! Pins: the verbatim block format + bounds (`MEM_INJECT_FILE_MAX`
//! =192 slice, `+? more` trunc; `MEM_INJECT_TOTAL_MAX`=384 block,
//! oldest-first whole-line drops), the injection site anchor (the
//! block lands before turn content inside `assist_turn`), the
//! eviction ordering (history pays the prompt bound first, memory
//! drops oldest-first after — `MEM_INJECT_EVICT`), the single-drain
//! census reuse, the ledger row at END, and the sidecar fields.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const CONTRACT: &str = "shared/src/assist_contract.rs";
    const URT: &str = "userland_rt/src/toolcall.rs";
    const USER_ASK: &str = "user/ask/src/main.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const ASSESSMENT: &str = "AI-PILLAR-ASSESSMENT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/g14.cmd.txt";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn assert_in_order(hay: &str, markers: &[&str]) {
        let mut prev = 0usize;
        for m in markers {
            let idx = hay[prev..]
                .find(m)
                .map(|i| prev + i)
                .unwrap_or_else(|| panic!("{m} not found"));
            assert!(idx >= prev, "{m} out of order");
            prev = idx + m.len();
        }
    }

    /// (i) The block format + named bounds, verbatim in the shared
    /// grammar module: `<slug>: <text>` lines under `[memory]\n …
    /// [/memory]\n`, the 192B per-file slice with the `+? more`
    /// trunc mark, the 384B whole-block bound.
    #[test]
    fn inject_format_and_bounds_verbatim() {
        let f = flat(&read_anchor(TOOLCALL));
        for m in [
            "MEM_INJECT_FILE_MAX:usize=192",
            "MEM_INJECT_TOTAL_MAX:usize=384",
            "MEM_BLOCK_OPEN:&[u8]=b\"[memory]\\n\"",
            "MEM_BLOCK_CLOSE:&[u8]=b\"[/memory]\\n\"",
            "MEM_INJECT_TRUNC:&[u8]=b\"+?more\"",
            "fnpush_mem_line(",
            "fncompose_prompt(",
        ] {
            assert!(f.contains(m), "assist_toolcall missing `{m}`");
        }
    }

    /// (ii) The injection site anchor: `assist_turn` composes the
    /// prompt bytes BEFORE the wire send — `inject_compose` runs
    /// ahead of the `ASSIST_OP_PROMPT` pack inside the one shared
    /// turn path every client (shell ask/tool legs, the ask demo,
    /// tool-loop t-splices) goes through.
    #[test]
    fn inject_site_before_turn_content() {
        let u = flat(&read_anchor(URT));
        assert_in_order(
            &u,
            &[
                "inject_compose(&mutcomposed",
                "w[0]=ac::ASSIST_OP_PROMPT",
            ],
        );
        // The composed bytes bound the stage verbatim — the block is
        // prepend-position inside `out`, not appended at the tail.
        let f = flat(&read_anchor(TOOLCALL));
        assert_in_order(
            &f,
            &[
                "MEM_BLOCK_OPEN",
                "push_slice(out,n,hist)",
                "push_slice(out,n,turn)",
            ],
        );
        // The ask demo rides the same shared path — its turns carry
        // the block too (the refactored ask_turn is a thin caller).
        let a = flat(&read_anchor(USER_ASK));
        assert!(
            a.contains("toolcall::assist_turn(ep,sid,text,emit,&mutsink)"),
            "ask_turn is not the shared assist_turn path"
        );
    }

    /// (iii) The eviction ordering verbatim: the block's own 384B
    /// bound drops whole lines oldest-first; the prompt bound pays
    /// `history` first (whole `\n`-records — the domain's eviction
    /// convention mirrored), and memory lines drop only after —
    /// `mem_dropped` counts them for the MEM_INJECT_EVICT marker.
    #[test]
    fn eviction_ordering() {
        let f = flat(&read_anchor(TOOLCALL));
        assert_in_order(
            &f,
            &[
                "whileblk>MEM_INJECT_TOTAL_MAX",
                "//Thepromptbound:`history`paysfirst",
                "//Historycan'tpayfurther—memorydrops",
            ],
        );
        // Drops are whole-line — never half-slugs: the drop step is
        // `first += 1` over the census-ordered lines.
        assert!(
            f.contains("first+=1;mem_dropped+=1;"),
            "the drop step is not a whole-line oldest-first drop"
        );
    }

    /// (iv) Census reuse — ONE bounded LS drain serves both the
    /// write arm's census and the inject leg's name collection:
    /// `mem_drain` is the single drain; `mem_census` is its
    /// name-free delegate; `mem_collect` calls it once per compose.
    #[test]
    fn census_single_drain() {
        let u = flat(&read_anchor(URT));
        assert!(
            u.contains("fnmem_drain(ep:u64,name:&str,names:&mut[[u64;4]]"),
            "the shared drain signature drifted"
        );
        for m in [
            "mem_drain(ep,name,&mut[])",
            "mem_drain(ep,\"\",&mutnames)",
        ] {
            assert!(u.contains(m), "toolcall missing drain call `{m}`");
        }
        // Inside mem_drain itself the LS call site is singular —
        // the drain IS the one bounded pull.
        let at = u.find("fnmem_drain(").expect("mem_drain missing");
        let body = &u[at..(at + 2800).min(u.len())];
        assert_eq!(
            body.matches("d3::D3_VFS_LS").count(),
            1,
            "mem_drain does not run exactly one LS pull"
        );
    }

    /// (v) The TCG markers — the leg evidence reads: `mem_inject=<0|1>
    /// inject_bytes=<n>` every turn, `MEM_INJECT_EVICT` only when a
    /// bound actually evicted, and the honest per-leg faults
    /// (`MEM_FAIL`/`MEM_SKIP`) never silently swallowed.
    #[test]
    fn inject_markers() {
        let u = flat(&read_anchor(URT));
        for m in [
            "mem_inject=",
            "inject_bytes=",
            "MEM_INJECT_EVICTfiles=",
            "MEM_SKIP",
            "MEM_FAILcensus=",
        ] {
            assert!(u.contains(m), "toolcall missing marker `{m}`");
        }
    }

    /// (vi) Zero wire + claims-free domain (R-AI-4): the contract
    /// learned no inject op or field; the assistant source names no
    /// memory machinery — the block is client-side text assembly
    /// riding ordinary PROMPT bytes.
    #[test]
    fn zero_wire_and_claims_free() {
        let c = flat(&read_anchor(CONTRACT));
        for m in ["MEM_INJECT", "mem_inject", "[memory]", "compose_prompt"] {
            assert!(!c.contains(m), "the wire grew `{m}`");
        }
        let a = flat(&read_anchor(ASSISTANT));
        for m in ["assist_mem_", "[memory]", "mem_collect", "inject_compose"] {
            assert!(!a.contains(m), "the domain grew awareness `{m}`");
        }
    }

    /// (vii) The lane's row sits at the END of `## G-ledger` after
    /// `| G13 |` carrying the inject bounds + the marker evidence;
    /// successor-lane rows (audit / G / corrective) may follow it.
    #[test]
    fn ledger_row_at_end() {
        let ledger = read_anchor(ASSESSMENT)
            .split("## G-ledger")
            .nth(1)
            .expect("## G-ledger missing")
            .to_string();
        assert_in_order(&ledger, &["| G13 |", "| G14 "]);
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |") )
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        // G14's row holds its position; successor lanes (audit-llm-1
        // appended at END, then any `| G` / `| a-` corrective) may
        // follow it — the merge-fix convention re-aims the tail pin
        // instead of blocking the next lane's row.
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| G14 |") )
            .expect("the G14 ledger row is gone");
        let row = rows[pos];
        for needle in [
            "ai/g14-meminject",
            "ai g14:",
            "mem_inject",
            "g14.cmd.txt",
        ] {
            assert!(row.contains(needle), "G14 row missing `{needle}`");
        }
        let next_row = rows.get(pos + 1).copied();
        assert!(
            next_row.is_none()
                || next_row.unwrap().starts_with("| audit-") || next_row.unwrap().starts_with("| G23 |") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */  || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ ||  next_row.unwrap().starts_with("| g22-r2-corr |") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */  || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ || next_row.unwrap().starts_with("| U36 |") /* Re-aim (g23) */ || next_row.unwrap().starts_with("| plat-") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */  // Re-aim (g22-r2-corr)  // Re-aim (u36) || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g26) */  // Re-aim (g22-r2-corr)  // Re-aim (u36) /* Re-aim (g27) */ 
                || next_row.unwrap().starts_with("| G") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                || next_row.unwrap().starts_with("| a-") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                // Re-aim (init-rev-1): the init review lane lands at END.
                                || next_row.unwrap().starts_with("| init-rev-1 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                                // Re-aim (g22): the script lane lands at END.
                                                                || next_row.unwrap().starts_with("| g22 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                || next_row.unwrap().starts_with("| U30 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| g22-rev-1 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| g22-r1-corr |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| U33 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| U31 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| init-r1-corr |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */  || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ || next_row.unwrap().starts_with("| U34 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */  || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ || next_row.unwrap().starts_with("| init-r1-corr |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| U35 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |")  /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ ,
            "an unexpected G-ledger row follows G14: {next_row:?}"
        );
    }

    /// (viii) The sidecar exists at the convention path carrying the
    /// runner/verdict/crosscheck fields plus the lane's own evidence
    /// fields (the inject verdicts + the evict marker + the legs).
    #[test]
    fn sidecar_fields() {
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let s = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "tools/run-g14-tcg.sh",
            "BASE:",
            "BRANCH: ai/g14-meminject",
            "SCOPE:",
            "VERDICT:",
            "GATES:",
            "mem_inject",
            "inject_bytes=",
            "MEM_INJECT_EVICT",
            "marker_chains=",
            "script=",
        ] {
            assert!(s.contains(needle), "sidecar missing `{needle}`");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
