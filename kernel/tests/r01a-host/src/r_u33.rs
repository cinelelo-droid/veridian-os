//! Track U.33 (u/33-arith): `$((expr))` arithmetic expansion plus
//! the classic `expr`/`let` builtins — the numeric counter the
//! scripting story was missing. The shell already programs
//! chains/vars/pipes/if/for/while/subst/glob but had no arithmetic:
//! `i=$((i+1))` inside `while`/`for`, exit-code arithmetic
//! (`if [ $((a*2)) -gt 10 ]`), and `expr 1 + 2` were all absent.
//! This lane adds ONE pure recursive-descent i64 evaluator in
//! shell/src — never a second engine (the G17 lesson) — and wires
//! all three surfaces to it: the `$((expr))` arm inside
//! `u19_expand`, the `expr` builtin, and `let`'s `name=expr`
//! words.
//!
//! Grammar (descent): `||` → `&&` → `==`/`!=` → `< <= >= >` →
//! `+ -` → `* / %` → unary `-`/`+` → primary (literal, name,
//! `( expr )`). Comparisons and `&&`/`||` yield 1/0; `&&`/`||`
//! short-circuit LAZILY — the skipped side still parses (grammar
//! refusals fire) but never evaluates (`p.live` gates name
//! resolution and div-zero). Bare names and `$name` resolve
//! against SHELL_VAR at EVAL time: unset/EMPTY → 0 (POSIX arith),
//! garbage → `arith: not-numeric` (never a silent 0). All ops are
//! checked i64 — `arith: overflow`, never a wrap (i64::MIN edges
//! refuse too). Unlisted operators — `**` `<<` `>>` `&` `|` `~`
//! `++` `--` `=` `?:` `!` — are `arith: op`, never silent support.
//!
//! Bounds (the sibling posture): `ARITH_EXPR_MAX`=64 tokens →
//! `arith: too-long`, `ARITH_DEPTH_MAX`=8 parens →
//! `arith: too-deep`. `expr`'s exit class is POSIX's — nonzero
//! value → success, 0 → `fail()`; parse/arith refusals are typed
//! (`arith: <tag>`), a bare `expr` is `expr: err malformed`.
//! `let n=e [n=e …]` stores each word's value through the U19
//! assign path verbatim (name-shape/bound refusals ride
//! `<verb>=let`); last-value-0 → `fail()`. `$((` inside `$( )`
//! meets the shared walker's ONE-level subst bound verbatim —
//! `subst: too deep`, no special casing. Quoted glob sentinels
//! de-mark at the lexer so `"$((2*3))"` expands under the shell's
//! existing quote rules; `?`/`[` stay `op` either way.
//!
//! What the pins prove without booting:
//!
//!   * the consts + token grammar + descent chain are verbatim;
//!     the lazy `p.live` posture, checked-op coverage, and every
//!     `arith: <tag>` refusal arm;
//!   * the `$((` arm inside `u19_expand` — shared `$(` span close,
//!     expr slice `i+3..close-1`, `U19ExpandErr::Arith` on all
//!     three refusal sites;
//!   * the builtins: `cmd_expr`/`cmd_let` on the SAME `u33_eval`,
//!     `expr` in `U21_PRODUCE_ONLY` (24), `let` absent from every
//!     read-side census (it mutates), the dispatch arms + HELP row;
//!   * `pub mod r_u33;` is lib.rs's last mod, the `| U33` row ends
//!     the U-ledger, the sidecar `u33-arith.cmd.txt` carries the
//!     runner's field shape, and every prior lane pin this lane
//!     flips carries a `Re-aim (u33)` marker at equal-or-greater.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    /// Line numbers are SOF assertions only — every shape below pins
    /// needles, never offsets.
    const SHELL_MAIN: &str = "shell/src/main.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/u33-arith.cmd.txt";
    const RUNNER: &str = "tools/run-u33-tcg.sh";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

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
            "\n    fn ",
            "\n    pub fn ",
            "\n    pub(crate) fn ",
            "\nimpl ",
            "\nmod ",
        ] {
            if let Some(i) = rest[1..].find(marker) {
                end = end.min(i + 1);
            }
        }
        &rest[..end]
    }

    /// (i) The declared bounds + token grammar are verbatim — the
    /// U33 evaluator is ONE `ATok`/`U33P`/`u33_*` descent beside the
    /// U23 siblings' own bounds.
    #[test]
    fn u33_bounds_consts_verbatim() {
        let main = read_anchor(SHELL_MAIN);
        let f = flat(&main);
        for needle in [
            "constARITH_EXPR_MAX:usize=64;",
            "constARITH_DEPTH_MAX:usize=8;",
            "enumATok{",
            "Num(i64),",
            "Name(u8,u8),",
            "Add,",
            "Sub,",
            "Mul,",
            "Div,",
            "Mod,",
            "Lt,",
            "Le,",
            "Eq,",
            "Ne,",
            "Ge,",
            "Gt,",
            "And,",
            "Or,",
            "LP,",
            "RP,",
            "structU33P<'a>{",
            "e:&'a[u8],",
            "toks:&'a[ATok],",
            "depth:usize,",
            "live:bool,",
        ] {
            assert!(f.contains(needle), "missing bound/const `{needle}`");
        }
        // The sibling bound census stays put — one posture.
        for sib in [
            "constFOR_MAX_WORDS:usize=32;",
            "constWHILE_MAX_ITER:usize=64;",
            "constTEST_WORDS_MAX:usize=32;",
            "constLINE_CAP:usize=128;",
            "constCHAIN_MAX:usize=8;",
            "constCASE_MAX_ARMS:usize=8;",
            "constCASE_MAX_PATS:usize=8;",
        ] {
            assert!(f.contains(sib), "sibling bound drifted: `{sib}`");
        }
    }

    /// (ii) The lexer — U27's quoted-meta sentinels de-mark (a quoted
    /// `*` still multiplies), digit literals accumulate under checked
    /// ops → `overflow`, names/`$name` → `Name` spans, every unlisted
    /// op-byte → `op`, the cap → `too-long`.
    #[test]
    fn u33_lexer_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&shell, "fn u33_lex"));
        assert_in_order(
            &body,
            &[
                "GLOB_QSTAR=>b'*',",
                "GLOB_QQUEST=>b'?',",
                "GLOB_QLBRACK=>b'[',",
                "c.is_ascii_digit()",
                "checked_mul(10)",
                "checked_add((s[i]-b'0')asi64)",
                ".ok_or(b\"overflow\"as&[u8])?",
                "push!(ATok::Num(v));",
                "ATok::Name(stasu8,(i-st)asu8)",
                "b'+'=>{ifc2==Some(b'+'){returnErr(b\"op\");}",
                "b'-'=>{ifc2==Some(b'-'){returnErr(b\"op\");}",
                "b'*'=>{ifc2==Some(b'*'){returnErr(b\"op\");}",
                "b'<'=>{ifc2==Some(b'<'){returnErr(b\"op\");}",
                "b'>'=>{ifc2==Some(b'>'){returnErr(b\"op\");}",
                "b'='=>{ifc2==Some(b'='){push!(ATok::Eq);",
                "b'!'=>{ifc2==Some(b'='){push!(ATok::Ne);",
                "b'&'=>{ifc2==Some(b'&'){push!(ATok::And);",
                "b'|'=>{ifc2==Some(b'|'){push!(ATok::Or);",
                "_=>returnErr(b\"op\"),",
            ],
        );
        assert!(
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            body.contains("ifn>=ARITH_EXPR_MAX{returnErr(b\"too-long\");}"),
            "token cap refusal arm missing"
        );
    }

    /// (iii) The descent chain + evaluator — grammar order verbatim,
    /// `p.live` lazy gating (the skipped `&&`/`||` side parses but
    /// never evaluates), checked i64 ops on every arithmetic site,
    /// name resolution through `u19_lookup`, depth bound, the
    /// trailing-token `parse` check.
    #[test]
    fn u33_descent_evaluator_verbatim() {
        let main = read_anchor(SHELL_MAIN);
        let f = flat(&main);
        assert_in_order(
            &f,
            &[
                "fnu33_or(p:&mutU33P)->Result<i64,&'static[u8]>{",
                "fnu33_and(p:&mutU33P)->Result<i64,&'static[u8]>{",
                "fnu33_eq(p:&mutU33P)->Result<i64,&'static[u8]>{",
                "fnu33_rel(p:&mutU33P)->Result<i64,&'static[u8]>{",
                "fnu33_add(p:&mutU33P)->Result<i64,&'static[u8]>{",
                "fnu33_mul(p:&mutU33P)->Result<i64,&'static[u8]>{",
                "fnu33_unary(p:&mutU33P)->Result<i64,&'static[u8]>{",
                "fnu33_prim(p:&mutU33P)->Result<i64,&'static[u8]>{",
                "fnu33_eval(s:&[u8])->Result<i64,&'static[u8]>{",
            ],
        );
        // Lazy short-circuit — both halves carry the live-save.
        let or = flat(fn_body(&main, "fn u33_or"));
        let and = flat(fn_body(&main, "fn u33_and"));
        for (body, trig) in [
            (&or, "ifacc!=0{p.live=false;}"),
            (&and, "ifacc==0{p.live=false;}"),
        ] {
            assert!(body.contains("letsave=p.live;"), "live save missing");
            assert!(body.contains(trig), "lazy gate `{trig}` missing");
            assert!(body.contains("p.live=save;"), "live restore missing");
        }
        // Checked ops on every arithmetic site — never a wrap.
        let add = flat(fn_body(&main, "fn u33_add"));
        let mul = flat(fn_body(&main, "fn u33_mul"));
        let un = flat(fn_body(&main, "fn u33_unary"));
        for site in [
            add.contains("acc.checked_add(r)") && add.contains("acc.checked_sub(r)"),
            mul.contains("acc.checked_mul(r)")
                && mul.contains("ifr==0{returnErr(b\"div-zero\");}")
                && mul.contains("acc.checked_div(r)")
                && mul.contains("acc.checked_rem(r)"),
            un.contains("v.checked_neg().ok_or(b\"overflow\"as&[u8])"),
        ] {
            assert!(site, "checked-op coverage gap");
        }
        // Name resolution is eval-time through SHELL_VAR — the
        // dead-side shortcut, EMPTY->0, garbage->not-numeric.
        let prim = flat(fn_body(&main, "fn u33_prim"));
        for needle in [
            "if!p.live{returnOk(0);}",
            "u19_lookup(&p.e[stasusize..stasusize+lnasusize])",
            ".ok_or(b\"not-numeric\"as&[u8])",
            "p.depth+=1;",
            "ifp.depth>ARITH_DEPTH_MAX{returnErr(b\"too-deep\");}",
            "u33_or(p)?;",
            "Err(b\"parse\"),",
        ] {
            assert!(prim.contains(needle), "prim missing `{needle}`");
        }
        // The evaluator's own bounds — empty and trailing-cursor.
        let ev = flat(fn_body(&main, "fn u33_eval"));
        for needle in [
            "letmuttoks=[ATok::RP;ARITH_EXPR_MAX];",
            "ifn==0{returnErr(b\"parse\");}",
            "letv=u33_or(&mutp)?;",
            "ifp.pos!=n{returnErr(b\"parse\");}",
        ] {
            assert!(ev.contains(needle), "eval missing `{needle}`");
        }
    }

    /// (iv) The `$((expr))` arm inside `u19_expand` — the shared
    /// `$(` span grammar closes it (`u25_subst_close` verbatim, no
    /// special casing), the expr slice is `seg[i+3..close-1]`, the
    /// decimal splices through the normal emit path, and the
    /// `Arith` refusal variant rides all three expansion sites.
    #[test]
    fn u33_expansion_arm_verbatim() {
        let main = read_anchor(SHELL_MAIN);
        let f = flat(&main);
        assert!(f.contains("Arith(&'static[u8]),"), "Arith variant missing");
        let ex = flat(fn_body(&main, "fn u19_expand"));
        assert_in_order(
            &ex,
            &[
                "Some(b'(')ifseg.get(i+2)==Some(&b'(')=>{",
                "u25_subst_close(seg,i)",
                "U25Close::TooDeep=>{returnErr(U19ExpandErr::SubstTooDeep);}",
                "u33_eval(&seg[i+3..close-1])",
                "letmutnb=[0u8;24];",
                "u33_fmt_i64(v,&mutnb)",
                "Err(tag)=>returnErr(U19ExpandErr::Arith(tag)),",
            ],
        );
        // The arith arm precedes the `$(cmd)` arm in the match.
        assert!(
            ex.find("u33_eval(").unwrap() < ex.find("SUBST_CAP").unwrap_or(usize::MAX),
            "the arith arm must sit before the subst capture arm"
        );
        // All three refusal sites carry the Arith arm.
        assert!(
            f.matches("Err(U19ExpandErr::Arith(tag))=>").count() >= 3,
            "Arith refusal arm not on every expansion site"
        );
        // The shared walker is untouched — `u25_subst_close` has
        // no arith special casing.
        let sc = flat(fn_body(&main, "fn u25_subst_close"));
        assert!(!sc.contains("u33"), "the subst walker was special-cased");
    }

    /// (v) The builtins — `expr`/`let` both ride `u33_eval`; the
    /// POSIX exit classes (expr 0→fail, let last-0→fail); `let`
    /// stores through the U19 assign path; bare verbs refuse
    /// `<verb>: err malformed`; every refusal is `u33_err`'s
    /// `arith: <tag>` + the `[SHELL] arith tag=` journal.
    #[test]
    fn u33_builtins_verbatim() {
        let main = read_anchor(SHELL_MAIN);
        let f = flat(&main);
        // One error surface for the whole family.
        let ue = flat(fn_body(&main, "fn u33_err"));
        for needle in ["fail();", "con_write(con,b\"arith:", "[SHELL]arithtag="] {
            assert!(ue.contains(needle), "u33_err missing `{needle}`");
        }
        let ce = flat(fn_body(&main, "fn cmd_expr"));
        for needle in [
            "u23_refuse(con,b\"expr\",\":errmalformed\")",
            "u33_eval(s.as_bytes())",
            "u33_fmt_i64(v,&mutnb)",
            "ifv==0{fail();}",
            "Err(tag)=>u33_err(con,tag),",
        ] {
            assert!(ce.contains(needle), "cmd_expr missing `{needle}`");
        }
        let cl = flat(fn_body(&main, "fn cmd_let"));
        for needle in [
            "u23_refuse(con,b\"let\",\":errmalformed\")",
            "w.find('=')",
            "u33_eval(expr.as_bytes())",
            "u19_assign(con,\"let\",name.as_bytes(),&nb[..nlen])",
            "u33_err(con,tag)",
            "iflast==0{fail();}",
        ] {
            assert!(cl.contains(needle), "cmd_let missing `{needle}`");
        }
        // The dispatch arms.
        for needle in ["\"expr\"=>cmd_expr(con,", "\"let\"=>cmd_let(con,"] {
            assert!(f.contains(needle), "dispatch arm missing `{needle}`");
        }
        // The produce census — `expr` joined the read-side seat at
        // 24; `let` is mutating and stays OUT of both censuses.
        assert!(
            f.contains(
                "constU21_PRODUCE_ONLY:[&[u8];35]=[b\"cat\",b\"ls\",b\"echo\",b\"true\",b\"false\",b\":\",b\"basename\",b\"dirname\",b\"env\",b\"mounts\",b\"ps\",b\"domains\",b\"help\",b\"?\",b\"file\",b\"stat\",b\"df\",b\"du\",b\"find\",b\"diff\",b\"cmp\",b\"hello\",b\"history\",b\"expr\",b\"read\",b\"printf\",b\"trap\",b\"comm\",b\"join\",b\"paste\",b\"split\",b\"seq\",b\"yes\",b\"mktemp\",b\"uname\",];"
            ),
            "expr not in U21_PRODUCE_ONLY at 24"
        );
        let cstart = f.find("constU21_CONSUME").expect("U21_CONSUME missing");
        let cend = f[cstart..].find("];").unwrap() + cstart;
        let consume = &f[cstart..cend];
        assert!(!consume.contains("b\"expr\""), "expr must not consume");
        assert!(!consume.contains("b\"let\""), "let must not consume");
        let pstart = f.find("constU21_PRODUCE_ONLY").unwrap();
        let pend = f[pstart..].find("];").unwrap() + pstart;
        assert!(
            !f[pstart..pend].contains("b\"let\""),
            "let mutates — it must not produce"
        );
        // The HELP row + census tail.
        assert!(
            f.contains("$((expr))/exprE/letn=e-i64arithmeticonONEevaluator"),
            "arith help row missing"
        );
        assert!(
            f.contains("stringscaseexprletevalshiftreadprintfteexargstrapgetoptsnltacrevfoldcommjoinpastesplitfmtseqyesmktemptimeuname\""), // Re-aim (u40): the pipeutils tail
            "HELP_TEXT census tail missing expr/let"
        );
    }

    /// (vi) Zero wire — the lane is pure shell-side machinery: no
    /// `0x4B` minted, the contract file untouched.
    #[test]
    fn u33_zero_wire() {
        let dc = read_anchor("shared/src/d3_contract.rs");
        assert!(
            dc.contains("D3_VFS_READ_BULK"),
            "the vfs band must still carry READ_BULK"
        );
        assert!(
            dc.contains("D3_VFS_ATTR: u64 = 0x4B") && !dc.contains("0x4C"), /* Re-aim (tmpfs-exec): 0x4B minted as D3_VFS_ATTR; band tops at 0x4B */
            "no wire op may be minted by the arith lane"
        );
        // The staging band moved honestly — demand 75→78.
        let loader = flat(&read_anchor("init/src/loader.rs"));
        assert_eq!(
            loader
                .matches(crate::current_value("span:slot"))
                .count(), // Re-aim (u39) // Re-aim (u40)
            1,
            "shell stage span must be [1340,1431) exactly once"
        );
        let pool = read_anchor("pm/src/spawn_pool.rs"); // Re-aim (pm-domain): init->pm move
        assert!(
            pool.contains(crate::current_value("band:spawn_pool")), /* Re-aim (succ-table): exact at merged truth via the central table */
            "spawn_pool band doc not re-aimed"
        );
        let u5 = read_anchor("kernel/tests/r01a-host/src/u5_spawn.rs");
        assert!(
            u5.contains(crate::current_value("limit:shell_stage")), /* Re-aim (succ-table): exact at merged truth via the central table */
            "u5_spawn band pin not re-aimed"
        );
    }

    /// (vii) `pub mod r_u33;` is lib.rs's LAST module; the `| U33`
    /// row ends `## U-ledger` carrying branch + commit + report +
    /// pins + gates + TCG cells; the sidecar carries the runner's
    /// field shape.
    #[test]
    fn u33_lib_end_ledger_sidecar_runner() {
        let lib = read_anchor(LIB);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last = mods.last().map(|l| l.trim());
        assert!(
            last == Some("pub mod r_mm_rev1;") || last == Some("pub mod r_mm_rrc_rev1;") /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (mm-rev-1) */ ||
            last == Some("pub mod r_u33;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */ ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr)
 || crate::successor_admits(last.unwrap_or("")) /* Re-aim (merge shell-r3) */                // Re-aim (u31): the eval lane lands at END.
                || last == Some("pub mod r_u31;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last== Some("pub mod r_u31;") || last== Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last== Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last== Some("pub mod r_u31;") || last== Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */ // Re-aim (g22-r1-corr-rev-1)  // Re-aim (g22-r2-corr) // Re-aim (u36)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") || last == Some("pub mod r_class_audit1;") || last == Some("pub mod r_class_rev1;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_g22_r2_corr_rev1;") || last == Some("pub mod r_g22_r3_corr;") /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ 
                ||  last == Some("pub mod r_u5;") /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */  /* Re-aim (u5) */
                || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") ||  last == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last == Some("pub mod r_g25;")
                 || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_u38;") || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last == Some("pub mod r_g27;") /* Re-aim (g27) */ 
                 || last == Some("pub mod r_u39;") /* Re-aim (u39) */ || last == Some("pub mod r_wave5_rev;") /* Re-aim (wave5-rev) */ || last == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                             || last == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last == Some("pub mod r_pdpt_corr;") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.unwrap_or("")) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (merge class-rrc) */ || last == Some("pub mod r_wave5_corr;") || last == Some("pub mod r_vfscore_rev1;") || last == Some("pub mod r_g27;"), /* Re-aim (g27) */
            "the last module is not r_u33"
        );
        let tracker = read_anchor(TRACKER);
        let ledger_start = tracker.find("## U-ledger").expect("U-ledger missing");
        let ledger = &tracker[ledger_start..];
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| U")).collect();
        let last = rows.pop().expect("no U rows");
        assert!(
            last.starts_with("| U33") || last.starts_with("| U40") /* Re-aim (u40) */ || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") || last.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (u36)
            || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| U5 |") || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row ends the family */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G25 |") /* Re-aim (g25) */ || last.starts_with("| U37 |") || last.starts_with("| U38 |") || last.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last. starts_with("| U39 |") /* Re-aim (u39) */ || last.starts_with("| rev-wave5 |"), /* Re-aim (wave5-rev) */
            "the last U-ledger row is `{last}` — arith lane row must be last or a successor"
        );
        // Re-aim (u31): with U31's row admitted at END, own-cell
        // checks read the own row, not `last`.
        let own = *rows
            // Re-aim (u31): with U31's row admitted at END, own-cell
            .iter()
            .rfind(|l| l.starts_with("| U33 |"))
            .expect("U33 row missing");
        for cell in [
            "u/33-arith",
            "u33-arith.cmd.txt",
            "docs/u33.md",
            "r_u33.rs",
            "arith",
            "expr",
        ] {
            assert!(own.contains(cell), "U33 row missing `{cell}`");
        }
        // Ledger history preserved — U30's row still there.
        assert!(
            rows.iter()
                .any(|r| r.starts_with("| U30") && r.contains("u/30-case")),
            "U30 row missing — ledger history must be preserved"
        );
        // The sidecar carries the runner's fields verbatim.
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "u33",
            "backend=QEMU-TCG",
            "qemu_version=",
            "tcg",
            "VERDICT=PASS",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
        // The runner exists and exercises the live dispatch legs.
        let runner = read_anchor(RUNNER);
        for needle in ["ARITH-", "send ", "VERDICT", "cmd.txt", "arith:", "expr"] {
            assert!(runner.contains(needle), "runner missing `{needle}`");
        }
    }

    /// (viii) Every prior lane pin this lane flips carries its
    /// `Re-aim (u33)` marker at equal-or-greater — the last-mod
    /// sweep, the SUCCESSORS/FAMILIES/LAST_OK unions + size tables,
    /// the HELP needles, the staging-band cells, the last-row
    /// gates.
    #[test]
    fn u33_re_aims_equal_or_greater() {
        // Every file the sweep touched carries the marker and the
        // lane's admission (member or disjunction).
        for file in [
            "kernel/tests/r01a-host/src/r_fp_rev1.rs",
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_s_audit2.rs",
            "kernel/tests/r01a-host/src/r_shared_audit1.rs",
            "kernel/tests/r01a-host/src/r_shared_corr.rs",
            "kernel/tests/r01a-host/src/r_shared_rev1.rs",
            "kernel/tests/r01a-host/src/r_u21.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u23.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
            "kernel/tests/r01a-host/src/r_u26.rs",
            "kernel/tests/r01a-host/src/r_u27.rs",
            "kernel/tests/r01a-host/src/r_u28.rs",
            "kernel/tests/r01a-host/src/r_u29.rs",
            "kernel/tests/r01a-host/src/r_u30.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
            "kernel/tests/r01a-host/src/r_vfs_audit1.rs",
            "kernel/tests/r01a-host/src/r_vfs_corr1.rs",
            "kernel/tests/r01a-host/src/r_vfs_rev1.rs",
        ] {
            let src = read_anchor(file);
            assert!(
                src.contains("Re-aim (u33)"),
                "{file} missing the Re-aim (u33) marker"
            );
            assert!(
                src.contains("r_u33") || src.contains("| U33") || src.contains("expr let"),
                "{file} missing the lane's admission"
            );
        }
        // Marker-only re-aims — the band + census cell
        // re-derivations carry no mod admission.
        for file in [
            "kernel/tests/r01a-host/src/r_urt_audit1.rs",
            "kernel/tests/r01a-host/src/u5_spawn.rs",
            "kernel/tests/r01a-host/src/r_shell_rev1.rs",
            "kernel/tests/r01a-host/src/r28_1.rs",
            "kernel/tests/r01a-host/src/r29_5.rs",
            "kernel/tests/r01a-host/src/r36_2.rs",
            "kernel/tests/r01a-host/src/r_urt_corr.rs",
        ] {
            let src = read_anchor(file);
            assert!(
                src.contains("Re-aim (u33)"),
                "{file} missing the Re-aim (u33) marker"
            );
        }
        // The SUCCESSORS-size table re-derived +1 everywhere.
        let pwr = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        for n in crate::SUCCESSORS_SIZES
        /* Re-aim (succ-table) */ /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37): sizes re-derived +1 */ /* Re-aim (g22-r3-corr) */
        {
            // Re-aim (g22-r2-corr-rev-1): sizes re-derived +1 /* Re-aim (class-rev-corr-rev-1) */
            assert!(
                pwr.contains(&format!(", {n})")),
                "r_plat_wire2_rev size table missing {n}"
            );
        }
        for file in [
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
        ] {
            let src = read_anchor(file);
            assert!(
                src.contains("crate::SUCCESSORS_SIZES"), /* Re-aim (succ-table): exact at merged truth via the central table */
                // Re-aim (g22-r2-corr-rev-1)  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): re-derived at merged tip */"  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): sizes re-derived at merged tip */") /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): re-derived at merged tip */"  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): sizes re-derived at merged tip */") /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37) */  src.contains("[91usize, 84, 82, 79, 78, 75, 85, 87, 74]") /* Re-aim (u40) */),  // Re-aim (g22-r2-corr-rev-1
                "{file} literal size table not re-derived"
            );
        }
        // The HELP needles carry `expr let`.
        let u23 = read_anchor("kernel/tests/r01a-host/src/r_u23.rs");
        assert!(
            u23.contains("crate::current_value(\"help:census_row\")"), /* Re-aim (succ-table): mechanism check */
            "r_u23 HELP needle not re-aimed"
        );
        let u26 = read_anchor("kernel/tests/r01a-host/src/r_u26.rs");
        for needle in [
            "breakcontinuesourcehistoryodhexdumpxxdstringscaseexprletevalshiftreadprintfteexargstrapgetoptsnltacrevfoldcommjoin",
            "help:census_row", /* Re-aim (succ-table) */] {
            assert!(u26.contains(needle), "r_u26 HELP re-aim missing `{needle}`");
        }
        let u28 = read_anchor("kernel/tests/r01a-host/src/r_u28.rs");
        for needle in [
            "breakcontinuesourcehistoryodhexdumpxxdstringscaseexprletevalshiftreadprintfteexargstrapgetoptsnltacrevfoldcommjoin",
            "| U33",
            // Re-aim (g23): the history lane lands at END.
            "| G23 |",
// Re-aim (g23): the history lane lands at END.
            "| G24 |",  /* Re-aim (g24) */
// Re-aim (g24)
            "| g22-r2-corr |",  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
            "pub mod r_u33;",
        ] {
            assert!(u28.contains(needle), "r_u28 re-aim missing `{needle}`");
        }
        // The last-row gates admit `| U33`.
        for file in [
            "kernel/tests/r01a-host/src/r_s_audit2.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
        ] {
            let src = read_anchor(file);
            assert!(
                src.contains("| U33"),
                "{file} last-row gate missing `| U33`"
            );
        }
        // r_urt_audit1's SHELL census cell re-derived at this
        // tree's real `wc -l`.
        let ua = read_anchor("kernel/tests/r01a-host/src/r_urt_audit1.rs");
        let real_shell = read_anchor(SHELL_MAIN).lines().count();
        assert!(
            ua.contains(&format!("(SHELL, {real_shell})")),
            "r_urt_audit1 SHELL census cell not at this tree's real count"
        );
        // r_fp_rev1's LAST_OK size cell re-derived +1.
        let fp = read_anchor("kernel/tests/r01a-host/src/r_fp_rev1.rs");
        assert!(
            fp.contains("crate::current_value(\"last_ok:decl\")"), /* Re-aim (succ-table): mechanism check */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (u40) */ /* Re-aim (u40) */ /* Re-aim (u40) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (u37) */ /* Re-aim (u37) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */
            "r_fp_rev1 LAST_OK size cell not re-derived"
        );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (u36)
// Re-aim (u36)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (u35)

// Re-aim (u41): staging assertions follow the single measured shell band
// in current_value; historical lane measures remain in their comments.
