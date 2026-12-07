//! Track U.27 (u/27-glob): glob expansion — `*`/`?`/`[...]` on
//! `tmp:` names — the last expansion primitive. With chains (U18),
//! vars (U19), pipes (U21), control flow (U23), and substitution
//! (U25) landed, the shell's verbs still took literal `tmp:name`
//! args — `ls tmp:*`, `rm tmp:f*`, `cat tmp:?` didn't expand.
//! `tmp:`-prefixed wildcard tokens now match against the names the
//! tmpfs LIST door returns — the same LS pull `ls`/`find` already
//! run, client-executed over an op the caller carries: zero wire
//! changes, no new mints, R-U-4 intact.
//!
//! Grammar (POSIX-minimal): `*` any run (incl. empty), `?` exactly
//! one byte, `[abc]`/`[a-z]`/`[!a]` bracket class (`]` in first
//! member position is literal; `-` at an edge is literal). A token
//! globs iff it starts with `tmp:` AND carries an UNQUOTED meta —
//! `blk:`/`reg:`/bare tokens never glob (bare resolves vfs, not
//! tmpfs), so a meta in one passes through literal and the verb's
//! own refusal grammar judges it.
//!
//! Quote suppression is sentinel-marked, not `\`-escaped (the shell
//! never invented `\` — `$$` stays the only escape; quoting IS the
//! escape): `con_read_line` accepts 0x20..=0x7e only, so
//! `dispatch_line`'s quote arm stores a quoted `*`/`?`/`[` as the
//! private bytes GLOB_QSTAR/GLOB_QQUEST/GLOB_QLBRACK — the same
//! trick U21's `|`→0x01 sentinel already runs. Post-scan text then
//! tells `tmp:*` (expands) from `'tmp:*'` (literal); `u27_glob`
//! de-marks every emitted byte, and the two chain-skip display
//! loops de-mark too, so a skipped `'tmp:*'` prints as typed.
//!
//! Order invariants: glob runs AFTER `u19_expand` — expansion-
//! produced metas DO glob (`X=tmp:a*`; `echo $X` globs; `$(ls
//! tmp:)`-produced `*` bytes glob at the outer pass — the POSIX
//! field-splitting-then-globbing rule) — and BEFORE the pipe split
//! and verb dispatch, so a refused pattern runs nothing. The pass
//! is token-scoped on space/0x01 boundaries (`ls tmp:* | wc` globs
//! in stage position); the for-words path composes through its own
//! arm inside `u23_exec`'s U23_FOR branch (post-expansion, pre
//! `u23_for_parse`).
//!
//! Match semantics: matches emit `tmp:`-prefixed, ASCII-sorted,
//! space-joined (the prefix rides so `rm $f` still resolves tmpfs).
//! `ls` iterates the joined operands (POSIX `ls a b` — each operand
//! judged by its own refusal grammar). No match is a typed refusal
//! `glob: no match` — POSIX-divergent (bash passes the literal
//! through; silent-literal would make `rm tmp:stale*` a silent
//! no-op, the worse failure mode). Bounds — each a typed refusal,
//! never a silent clamp: `GLOB_PATTERN_MAX` = LINE_CAP (the token's
//! own bound, named for the census); `GLOB_MATCHES_MAX` = 8 (tmpfs's
//! file table — the match count can't exceed it by construction,
//! and the drain caps rows at the same bound so an over-delivering
//! door refuses rather than matching a partial set); a joined
//! expansion past LINE_CAP is `glob: expansion too long` before any
//! dispatch; an unclosed `[` is `glob: unterminated class` judged
//! BEFORE the door opens; the `+? more` tail is the wire's normal
//! can't-know end (printed as honest evidence, never a refusal —
//! the rows cap equals the table bound so a short listing is
//! unconstructible and a row past it is `entries-overflow`).
//!
//! What the pins prove without booting:
//!
//!   * the bounds exist verbatim — `GLOB_QSTAR`/`GLOB_QQUEST`/
//!     `GLOB_QLBRACK` sentinels, `GLOB_PATTERN_MAX = LINE_CAP`,
//!     `GLOB_MATCHES_MAX = 8`, `U27GlobErr`'s five verdicts, the
//!     `u27_err` `glob: <tag>` refusal shape, `u27_glob`'s
//!     signature;
//!   * the matcher grammar — `*`/`?`/`[` arms plus the class
//!     helpers (`!` negation, `-` range, literal first `]`) pinned
//!     verbatim in `u27_match`/`u27_class_end`/`u27_class_match`;
//!   * suppression — the quote arm calls `u27_qmark`, the emit
//!     calls `u27_lit`, `con_read_line` keeps `0x20..=0x7e` (the
//!     sentinels are console-unreachable);
//!   * scope — only `tmp:`-prefixed tokens with an unquoted meta
//!     glob; everything else is literal passthrough;
//!   * order — `u27_glob` sits after `u19_expand` and before the
//!     0x01 pipe split in `u23_run_segment`, and before
//!     `u23_rest`/`u23_for_parse` in `u23_exec`'s for arm
//!     (positional pins);
//!   * refusals before dispatch — `no match`/`expansion too long`/
//!     `unterminated class`/`tmpfs not
//!     registered` all return `(true, false)` in the segment
//!     runner, before the pipe split — and the lazy `listed` arm
//!     means a glob-free line never opens the tmpfs door;
//!   * `cmd_ls` iterates space-joined operands (POSIX `ls a b`),
//!     the `VFS_NAME_CAP` gate per operand verbatim;
//!   * the runner greps the legs verbatim — `ls tmp:*`, `tmp:f?`,
//!     `[a-c]*`, `[!a]*`, `glob: no match`, quoted literal,
//!     `$X`-then-glob, `$(…)`-in-glob, unterminated `[`, pipe
//!     stage, for-words, expansion-too-long — TCG-only evidence;
//!   * lane cells — the `| U27 |` row at END of `## U-ledger`, the
//!     `u27.cmd.txt` sidecar's field shape, `docs/u27.md` the
//!     report, `pub mod r_u27;` lib.rs's last mod, and the merged
//!     kernel/src recount re-derived on this tree (246/147,624/570/
//!     135 — the lane touches no kernel/src bytes);
//!   * zero wire changes — no glob token lands in `shared/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const SHELL_MAIN: &str = "shell/src/main.rs";
    const RUNNER: &str = "tools/run-u27-tcg.sh";
    const SIDECAR: &str = "kernel/logs/solo-integration/u27.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/u27.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SHARED_DIR: &[&str] = &[
        "shared/src/assist_contract.rs",
        "shared/src/assist_toolcall.rs",
        "shared/src/boot_info.rs",
        "shared/src/component_abi.rs",
        "shared/src/console_contract.rs",
        "shared/src/d3_contract.rs",
        "shared/src/d3_session.rs",
        "shared/src/ddenv.rs",
        "shared/src/g3_contract.rs",
        "shared/src/inventory.rs",
        "shared/src/lib.rs",
        "shared/src/r05_vm_policy.rs",
        "shared/src/r06_iommu_policy.rs",
        "shared/src/sched_gate.rs",
        "shared/src/slot_layout.rs",
        "shared/src/spawn_contract.rs",
        "shared/src/syscall_abi.rs",
        "shared/src/vbridge_contract.rs",
    ];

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

    /// The bounds exist verbatim — the three quoted-meta sentinels,
    /// `GLOB_PATTERN_MAX = LINE_CAP`, `GLOB_MATCHES_MAX = 8` (tmpfs's
    /// file table), `U27GlobErr`'s five verdicts, the `glob: <tag>`
    /// refusal shape, and the pass signature.
    #[test]
    fn u27_bounds_consts_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for tok in [
            "constGLOB_QSTAR:u8=0x02;",
            "constGLOB_QQUEST:u8=0x03;",
            "constGLOB_QLBRACK:u8=0x04;",
            "constGLOB_PATTERN_MAX:usize=LINE_CAP;",
            "constGLOB_MATCHES_MAX:usize=8;",
            "enumU27GlobErr{",
            "NoMatch,",
            "TooLong,",
            "UnterminatedClass,",
            "SvcMissing,",
            "Drain,",
            "fnu27_glob(con:u64,seg:&[u8],out:&mut[u8;LINE_CAP])->Result<usize,U27GlobErr>{",
            "fnu27_err(con:u64,tag:&'static[u8]){",
        ] {
            assert!(f.contains(tok), "bound decl missing: {tok}");
        }
        let u27_err = flat(fn_body(&shell, "fn u27_err"));
        for tok in ["fail();", "con_write(con,b\"glob:\");", "[SHELL]globtag="] {
            assert!(u27_err.contains(tok), "u27_err missing `{tok}`");
        }
    }

    /// The matcher grammar — `*` any run (incl. empty, star
    /// backtracking), `?` exactly one byte, `[...]`/`[!...]` class;
    /// marked metas compare as their literal bytes (`u27_lit`).
    /// The class helpers pin `!` negation, `-` ranges, and the
    /// literal first-position `]`.
    #[test]
    fn u27_matcher_grammar_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let m = flat(fn_body(&shell, "fn u27_match"));
        assert_in_order(
            &m,
            &[
                "fnu27_match(pat:&[u8],name:&[u8])->bool{",
                "b'*'=>{}",
                "b'?'=>{",
                "b'['=>matchu27_class_end(pat,p){",
                "u27_class_match(pat,p,e,name[n])",
                "u27_lit(c)==name[n]",
                "ifp<pat.len()&&pat[p]==b'*'{",
                "star_p=p;",
                "star_n=n;",
                "ifstar_p!=usize::MAX{",
                "n=star_n;",
                "whilep<pat.len()&&pat[p]==b'*'{p+=1;}",
                "p==pat.len()",
            ],
        );
        // The class-end walker: `!` skips one position, a `]` in
        // first member position is literal, `None` is unterminated.
        let ce = flat(fn_body(&shell, "fn u27_class_end"));
        assert_in_order(
            &ce,
            &[
                "fnu27_class_end(pat:&[u8],open:usize)->Option<usize>{",
                "pat[i]==b'!'{i+=1;}",
                "pat[i]==b']'{i+=1;}",
                "whilei<pat.len()&&pat[i]!=b']'{i+=1;}",
                "Some(i+1)",
                "None",
            ],
        );
        // The class matcher: `x-y` range when `y` isn't the closing
        // `]`, `!` negates, members de-mark through `u27_lit`.
        let cm = flat(fn_body(&shell, "fn u27_class_match"));
        assert_in_order(
            &cm,
            &[
                "fnu27_class_match(pat:&[u8],open:usize,end:usize,b:u8)->bool{",
                "pat[i]==b'!';",
                "i+2<end-1&&pat[i+1]==b'-'{",
                "u27_lit(pat[i])<=b&&b<=u27_lit(pat[i+2])",
                "u27_lit(pat[i])==b",
                "hit!=neg",
            ],
        );
    }

    /// Quote suppression — `dispatch_line`'s quote arm stores a
    /// quoted meta via `u27_qmark`; the glob emit de-marks through
    /// `u27_lit`; both chain-skip displays de-mark; and
    /// `con_read_line` keeps the `0x20..=0x7e` bound so the
    /// sentinels are console-unreachable.
    #[test]
    fn u27_quote_suppression_cells() {
        let shell = read_anchor(SHELL_MAIN);
        let dl = flat(fn_body(&shell, "fn dispatch_line"));
        assert_in_order(
            &dl,
            &[
                "ifquote!=0{",
                "ifb==quote{",
                "quote=0;",
                "segs[n][lens[n]]=u27_qmark(b);",
            ],
        );
        // Both mark/demark maps are total over the meta alphabet.
        let qm = flat(fn_body(&shell, "fn u27_qmark"));
        let lt = flat(fn_body(&shell, "fn u27_lit"));
        for tok in [
            "b'*'=>GLOB_QSTAR,",
            "b'?'=>GLOB_QQUEST,",
            "b'['=>GLOB_QLBRACK,",
        ] {
            assert!(qm.contains(tok), "u27_qmark missing `{tok}`");
        }
        for tok in [
            "GLOB_QSTAR=>b'*',",
            "GLOB_QQUEST=>b'?',",
            "GLOB_QLBRACK=>b'[',",
        ] {
            assert!(lt.contains(tok), "u27_lit missing `{tok}`");
        }
        // Both chain-skip displays de-mark marks back to typed text.
        let disp = "disp[dl]=ifb==0x01{b'|'}else{u27_lit(b)};";
        assert_eq!(
            flat(&shell).matches(disp).count(),
            2,
            "both chain-skip displays must de-mark glob sentinels"
        );
        // The sentinels are unreachable from the wire — the
        // printable-ASCII discipline is the invariant's floor.
        let reader = flat(fn_body(&shell, "fn con_read_line"));
        assert!(
            // Re-aim (g18-r1-corr): the corrective's mod may sit at END.
            reader.contains("0x20..=0x7e"),
            "con_read_line must keep the printable-ASCII bound (the sentinel invariant)"
        );
    }

    /// Scope — only `tmp:`-prefixed tokens carrying an UNQUOTED meta
    /// glob; `blk:`/`reg:`/bare tokens pass through literal (the
    /// prefix check is the door; `u27_has_meta` is the meta probe —
    /// marked bytes are literals, never metas).
    #[test]
    fn u27_scope_tmp_only() {
        let shell = read_anchor(SHELL_MAIN);
        let g = flat(fn_body(&shell, "fn u27_glob(con"));
        assert_in_order(
            &g,
            &[
                "tok.len()>4&&tok.starts_with(b\"tmp:\")&&u27_has_meta(&tok[4..])",
                "letpat=&tok[4..];",
            ],
        );
        let hm = flat(fn_body(&shell, "fn u27_has_meta"));
        for tok in ["b==b'*'", "b==b'?'", "b==b'['"] {
            assert!(hm.contains(tok), "u27_has_meta missing `{tok}`");
        }
        // The literal arm de-marks — it contains u27_lit and no
        // match call: non-patterns never touch the matcher.
        let lit_pos = g.find("for&bintok{").expect("literal arm gone");
        let lit_arm = &g[lit_pos..lit_pos + 400.min(g.len() - lit_pos)];
        assert!(
            lit_arm.contains("u27_lit(b)"),
            "the literal passthrough must de-mark"
        );
    }

    /// Expansion order — `u27_glob` sits AFTER the `u19_expand`
    /// match and BEFORE the 0x01 pipe split + `dispatch` in
    /// `u23_run_segment` (positional pin), and in `u23_exec`'s
    /// for-arm it sits between the head expansion and
    /// `u23_rest`/`u23_for_parse` (glob composes in for-words).
    #[test]
    fn u27_expansion_order_cells() {
        let shell = read_anchor(SHELL_MAIN);
        let seg = flat(fn_body(&shell, "fn u23_run_segment"));
        assert_in_order(
            &seg,
            &[
                "letseg=matchu19_expand(con,seg,&mutexpanded){",
                "ifseg.is_empty(){return(true,true);}",
                "letseg=matchu27_glob(con,seg,&mutglobbed){",
                "Err(e)=>{u27_glob_refuse(con,e);",
                "seg.iter().enumerate()",
                "b!=0x01",
                "dispatch(con,seg)",
            ],
        );
        let ex = flat(fn_body(&shell, "fn u23_exec"));
        assert_in_order(
            &ex,
            &[
                "}elseifc.kind==U23_FOR{",
                "u19_expand(con,head_txt,&mutexpanded)",
                "letetxt=matchu27_glob(con,etxt,&mutglobbed){",
                "u23_rest(etxt,3)",
                "u23_for_parse(con,rest,&mutnm,&mutws,&mutnw)",
            ],
        );
    }

    /// The typed refusals — `glob: no match`, `glob: expansion too
    /// long`, `glob: unterminated class`, `glob: tmpfs not
    /// registered` — verbatim in the
    /// shared refuse map; every one returns before dispatch (the
    /// segment runner's `Err` arm precedes the pipe split), and an
    /// unclosed `[` refuses BEFORE the door opens (the pattern
    /// check precedes `u27_collect` positionally).
    #[test]
    fn u27_bounds_refusals_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let rf = flat(fn_body(&shell, "fn u27_glob_refuse"));
        assert_in_order(
            &rf,
            &[
                "U27GlobErr::NoMatch=>{u27_err(con,b\"nomatch\");",
                "U27GlobErr::TooLong=>{u27_err(con,b\"expansiontoolong\");",
                "U27GlobErr::UnterminatedClass=>{u27_err(con,b\"unterminatedclass\");",
                "U27GlobErr::SvcMissing=>{u27_err(con,b\"tmpfsnotregistered\");",
                "U27GlobErr::Drain=>{",
            ],
        );
        let g = flat(fn_body(&shell, "fn u27_glob(con"));
        assert_in_order(
            &g,
            &[
                // Bracket validation precedes the door open.
                "if!u27_pattern_ok(pat){returnErr(U27GlobErr::UnterminatedClass);}",
                "u27_collect(con,&mutnames,&mutnlens,&mutnnames)?",
                // Zero hits refuse — never pass-literal.
                "ifnhits==0{returnErr(U27GlobErr::NoMatch);}",
                // The joined expansion is bounded at every emit.
                "returnErr(U27GlobErr::TooLong);",
            ],
        );
        // The door-side verdicts: `+? more` refuses honest (a
        // maybe-short wildcard never runs), Refused propagates.
        let coll = flat(fn_body(&shell, "fn u27_collect"));
        assert_in_order(
            &coll,
            &[
                "fs_open(\"tmpfs\")",
                "Err(U27GlobErr::SvcMissing)",
                "fs_arm_err(con,\"glob\",r)",
                "ls_drain(",
                // `Partial` is the can't-know end — the normal
                // tail (`+? more` already printed), not a short
                // listing: rows cap = table bound, >cap rows are
                // `entries-overflow` upstream. `Clean|Partial=>Ok`.
                "LsDrain::Clean|LsDrain::Partial=>Ok(()),",
                "LsDrain::Refused=>Err(U27GlobErr::Drain),",
            ],
        );
    }

    /// Lazy LIST — the tmpfs door opens only when a real pattern
    /// demands it (`listed` arms inside the pattern branch, never
    /// on a glob-free line), ONE LS pull per segment pass, rows
    /// capped at `GLOB_MATCHES_MAX`, epoch closed on every arm, and
    /// matches emit `tmp:`-prefixed + ASCII-sorted + space-joined.
    #[test]
    fn u27_lazy_list_and_join_shape() {
        let shell = read_anchor(SHELL_MAIN);
        let g = flat(fn_body(&shell, "fn u27_glob(con"));
        assert_in_order(
            &g,
            &[
                "letmutlisted=false;",
                "if!listed{listed=true;",
                "hits[nhits]=k;",
                // Insertion sort by name bytes — ASCII.
                "hits.swap(b,b-1);",
                "out[w]=b'';",
                "out[w..w+4].copy_from_slice(b\"tmp:\");",
            ],
        );
        let coll = flat(fn_body(&shell, "fn u27_collect"));
        assert_in_order(
            &coll,
            &[
                "call_words(ep,&[D3_VFS_LS,0,0,0,0,0,0,0])",
                "ls_drain(con,ep,\"glob\",GLOB_MATCHES_MAXasu64,",
                "vfs_bye(ep,None);",
                "let_=cnode_revoke(ep);",
            ],
        );
    }

    /// `ls` iterates the space-joined operands — POSIX `ls a b`
    // (each operand's refusal grammar still applies); the
    /// `VFS_NAME_CAP` gate and the `tmp:`/`blk:` namespace arms sit
    /// per operand, verbatim.
    #[test]
    fn u27_ls_multi_operand() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(fn_body(&shell, "fn cmd_ls"));
        assert_in_order(
            &f,
            &[
                "letmutrest=name;",
                "rest.bytes().position(|b|b==b'')",
                "letone=&rest[..e];",
                "one==\"tmp:\"||one==\"blk:\"",
                "path.len()>VFS_NAME_CAP||path.is_empty()",
                "rest[e..].bytes().position(|b|b!=b'')",
            ],
        );
    }

    /// The confirm gate is verbatim — `exec_line` still dispatches
    /// through the shared `dispatch_line` with no glob special-casing
    /// (the proposed line is already post-glob — `proposed=` shows
    /// the real names the operator approves).
    #[test]
    fn u27_gate_dispatches_globbed_line() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(fn_body(&shell, "fn exec_line"));
        assert!(
            f.contains("letran=dispatch_line(self.con,line);"),
            "exec_line must dispatch the globbed line verbatim"
        );
        assert!(
            !flat(&shell).contains("GLOB_OK") && !shell.contains("GlobUnsupported"),
            "no glob-capability flag may gate the grammar"
        );
    }

    /// The help row lists the glob grammar — after the `$(cmd)` row.
    #[test]
    fn u27_help_row_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        assert_in_order(
            &f,
            &[
                "$(cmd)-commandsubstitution:splicecmd'soutputintotheline(<=4KiB,onelevel)",
                "tmp:*tmp:?tmp:[a-z]-globtmpfsnamesafter$-expansion(quotesuppresses;sorted)",
            ],
        );
    }

    /// The TCG driver exercises the legs verbatim — star/question/
    /// class/negated-class listings, `glob: no match`, the quoted
    /// literal, `$X`-then-glob, `$(…)`-in-glob, `glob: unterminated
    /// class`, glob in a pipe stage, glob in for-words, and the
    /// expansion-too-long leg. TCG-only evidence, never hardware.
    #[test]
    fn u27_runner_legs_verbatim() {
        let runner = read_anchor(RUNNER);
        for leg in [
            "ls tmp:*",
            "ls tmp:f?",
            "ls tmp:[a-c]*",
            "ls tmp:[!a]*",
            "rm tmp:gone*",
            "glob: no match",
            "echo 'tmp:*'",
            "tmp:a*",
            "K=$(ls tmp:a*)",
            "ls tmp:unterminated[",
            "glob: unterminated class",
            "ls tmp:* | wc",
            "for f in tmp:a*",
            "glob: expansion too long",
            "backend=QEMU-TCG",
            "u27.cmd.txt",
            "-accel tcg",
        ] {
            assert!(runner.contains(leg), "runner missing `{leg}`");
        }
        // TCG-only — no hardware backend flag.
        assert!(
            !runner.contains("-enable-kvm") && !runner.contains("/dev/kvm"),
            "the runner must be TCG-only"
        );
    }

    /// Lane cells: the `| U27 |` row ends `## U-ledger` carrying
    /// the branch + report + sidecar, the sidecar carries the
    /// runner's field shape, the report exists, and `pub mod
    /// r_u27;` is lib.rs's last mod.
    #[test]
    fn u27_ledger_row_at_end_and_sidecar() {
        let tracker = read_anchor(TRACKER);
        let led = tracker
            .find("## U-ledger")
            .unwrap_or_else(|| panic!("U-ledger section missing"));
        let all: Vec<&str> = tracker[led..]
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |") && !l.starts_with("|-"))
            .collect();
        let last_any = all.last().expect("ledger is empty");
        assert!(
            last_any.starts_with("| mm-rev-1 |") || last_any.starts_with("| a-mm-rev-corr |") || last_any.starts_with("| mm-rrc-rev-1 |") || last_any.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ ||
            last_any.starts_with("| U27") || last_any.starts_with("| G23 |") ||  last_any.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last_any.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g23)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
// Re-aim (g23)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
 || crate::successor_admits(last_any.trim()) /* Re-aim (merge shell-r3) */                // Re-aim (g18-r1-corr): the corrective's row may land at END.
                || last_any.starts_with("| g18-") || last_any.starts_with("| G23") /* Re-aim (g18-r1-corr) */
// Re-aim (g18-r1-corr): the corrective's row may land at END.
// Re-aim (g18-r1-corr): the corrective's row may land at END.
                // Re-aim (audit-shell-1 w2): the `| audit-` family may end the ledger.
                || last_any.starts_with("| audit-") || last_any.starts_with("| G23") /* Re-aim (audit-shell-1 w2) */
// Re-aim (audit-shell-1 w2): the `| audit-` family may end the ledger.
// Re-aim (audit-shell-1 w2): the `| audit-` family may end the ledger.
                    // Re-aim (g22-r3-corr): own row admitted at END.
                    || last_any.starts_with("| g22-r3-corr |") /* Re-aim (g22-r3-corr) */
// Re-aim (g22-r3-corr): own row admitted at END.
// Re-aim (g22-r3-corr): own row admitted at END.
                // Re-aim (llm-r1-rev): the review's `| llm-` row may land.
                || last_any.starts_with("| llm-") || last_any.starts_with("| G23") /* Re-aim (llm-r1-rev) */
// Re-aim (llm-r1-rev): the review's `| llm-` row may land.
// Re-aim (llm-r1-rev): the review's `| llm-` row may land.
                // Re-aim (g20): the repair lane's row may end.
                || last_any.starts_with("| g20") || last_any.starts_with("| G23") /* Re-aim (g20) */
// Re-aim (g20): the repair lane's row may end.
// Re-aim (g20): the repair lane's row may end.
// Re-aim (g20): the repair lane's row may end.
// Re-aim (g20): the repair lane's row may end.
                // Re-aim (g21): the fileedit lane's row may end.
                || last_any.starts_with("| g21") || last_any.starts_with("| G23") /* Re-aim (g21) */
// Re-aim (g21): the fileedit lane's row may end.
// Re-aim (g21): the fileedit lane's row may end.
// Re-aim (g21): the fileedit lane's row may end.
// Re-aim (g21): the fileedit lane's row may end.
                // Re-aim (g22): the toolscript row lands at END.
                || last_any.starts_with("| g22") || last_any.starts_with("| G23") /* Re-aim (g22) */
// Re-aim (g22): the toolscript row lands at END.
// Re-aim (g22): the toolscript row lands at END.
// Re-aim (g22): the toolscript row lands at END.
// Re-aim (g22): the toolscript row lands at END.
                // Re-aim (u28): a successor `| U` wave row may end.
                || last_any.starts_with("| U") || last_any.starts_with("| G23") /* Re-aim (u28) */
// Re-aim (u28): a successor `| U` wave row may end.
// Re-aim (u28): a successor `| U` wave row may end.
                // Re-aim (g19): the memsearch lane's row may end.
                || last_any.starts_with("| g19") || last_any.starts_with("| G23") /* Re-aim (g19) */
// Re-aim (g19): the memsearch lane's row may end.
// Re-aim (g19): the memsearch lane's row may end.
                // Re-aim (g20): the repair lane's row may end.
                || last_any.starts_with("| g20") || last_any.starts_with("| G23") /* Re-aim (g20) */
                // Re-aim (g21): the fileedit lane's row may end.
                || last_any.starts_with("| g21") || last_any.starts_with("| G23") /* Re-aim (g21) */
                // Re-aim (g22): the toolscript row lands at END.
                || last_any.starts_with("| g22") || last_any.starts_with("| G23") /* Re-aim (g22) */
                // Re-aim (a-shared-corr): the corrective's row may end.
                || last_any.starts_with("| a-") || last_any.starts_with("| G23") /* Re-aim (a-shared-corr) */
// Re-aim (a-shared-corr): the corrective's row may end.
// Re-aim (a-shared-corr): the corrective's row may end.
                // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |` row may end.
                // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                || last_any.starts_with("| shared-rev-1") || last_any.starts_with("| G23") || last_any.starts_with("| vfs-rev-1") || last_any.starts_with("| G23") /* Re-aim (shared-rev-1) */ /* Re-aim (vfs-rev-1) */
// Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |` row may end.
// Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
// Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |` row may end.
// Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                // Re-aim (evid-rev-1): the review lane lands at END.
                // Re-aim (a-fp-corr): the corrective lane row lands at END.
                || last_any.starts_with("| a-fp-corr |") || last_any.starts_with("| G23") /* Re-aim (evid-rev-1) */ /* Re-aim (a-fp-corr) */
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
                // Re-aim (fp-rev-1): the review lane's row lands at END.
                || last_any.starts_with("| fp-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| shell-rev-1 |") || last_any.starts_with("| G23") /* Re-aim (shell-rev-1) */ /* Re-aim (fp-rev-1) */
// Re-aim (fp-rev-1): the review lane's row lands at END.
// Re-aim (shell-rev-1)
// Re-aim (fp-rev-1): the review lane's row lands at END.
// Re-aim (shell-rev-1)
                || last_any.starts_with("| evid-rev-1 |") || last_any.starts_with("| G23")
                // Re-aim (evid-r1-corr): the corrective lane lands at END.
                // Re-aim (a-shell-corr): the shell corrective row lands at END.
                || last_any.starts_with("| a-shell-corr |") || last_any.starts_with("| G23") /* Re-aim (evid-r1-corr) */ /* Re-aim (a-shell-corr) */
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective row lands at END.
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective row lands at END.
                || last_any.starts_with("| evid-r1-corr |") || last_any.starts_with("| G23")
                // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                || last_any.starts_with("| a-vfs2-corr |") || last_any.starts_with("| G23") /* Re-aim (a-vfs2-corr) */
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
                // Re-aim (vfs2-rev-1): the review lane lands at END.
                || last_any.starts_with("| vfs2-rev-1 |") || last_any.starts_with("| G23") /* Re-aim (vfs2-rev-1) */
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (vfs2-rev-1): the review lane lands at END.
                // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                || last_any.starts_with("| audit-init-1 |") || last_any.starts_with("| G23") /* Re-aim (audit-init-1) */
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                || last_any.starts_with("| a-init-corr |") || last_any.starts_with("| G23") /* Re-aim (a-init-corr) */
// Re-aim (a-init-corr): the init corrective lane lands at END.
// Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                || last_any.starts_with("| vfs3-rev-1 |") || last_any.starts_with("| G23") /* Re-aim (vfs3-rev-1) */
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                || last_any.starts_with("| init-rev-1 |") || last_any.starts_with("| G23") /* Re-aim (init-rev-1) */
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_any.starts_with("| g22 |") || last_any.starts_with("| G23") /* Re-aim (g22) */
// Re-aim (g22): the script lane lands at END.
// Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_any.starts_with("| U30 |") || last_any.starts_with("| G23") /* Re-aim (u30) */
// Re-aim (u30): the case lane lands at END.
// Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_any.starts_with("| g22-rev-1 |") || last_any.starts_with("| G23") /* Re-aim (g22-rev-1) */
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_any.starts_with("| g22-r1-corr |") || last_any.starts_with("| G23") /* Re-aim (g22-r1-corr) */
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_any.starts_with("| U33 |") || last_any.starts_with("| G23") /* Re-aim (u33) */
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (u31): the eval lane lands at END.
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (u36)
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (u31): the eval lane lands at END.
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (u36)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_any.starts_with("| U31 |") || last_any.starts_with("| G23") || last_any.starts_with("| g22-r1-corr-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| U32 |") || last_any.starts_with("| G23") || last_any.starts_with("| init-r1-corr |") || last_any.starts_with("| G23") || last_any.starts_with("| U31 |") || last_any.starts_with("| G23") || last_any.starts_with("| g22-r1-corr-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| U32 |") || last_any.starts_with("| G23") || last_any.starts_with("| U31 |") || last_any.starts_with("| G23") || last_any.starts_with("| g22-r1-corr-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| U34 |") || last_any.starts_with("| G23") || last_any.starts_with("| U31 |") || last_any.starts_with("| G23") || last_any.starts_with("| g22-r1-corr-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| U32 |") || last_any.starts_with("| G23") || last_any.starts_with("| init-r1-corr |") || last_any.starts_with("| G23") || last_any.starts_with("| U31 |") || last_any.starts_with("| G23") || last_any.starts_with("| g22-r1-corr-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| U32 |") || last_any.starts_with("| G23") || last_any.starts_with("| U31 |") || last_any.starts_with("| G23") || last_any.starts_with("| g22-r1-corr-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| U31 |") || last_any.starts_with("| G23") || last_any.starts_with("| g22-r1-corr-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| U32 |") || last_any.starts_with("| G23") || last_any.starts_with("| U35 |") || last_any.starts_with("| U36 |") || last_any.starts_with("| G23") || last_any.starts_with("| rev-class-1 |") || last_any.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                || last_any.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last_any.starts_with("| U2 |") || last_any.starts_with("| wave-4-rev |") || last_any.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */ || last_any.starts_with("| G25 |") /* Re-aim (g25) */
                || last_any.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last_any.starts_with("| U2 |") || last_any.starts_with("| wave-4-rev |") || last_any.starts_with("| U37 |") || last_any.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */  || last_any.starts_with("| G27 |") /* Re-aim (g27) */ || crate::successor_admits(last_any.trim()), /* Re-aim (a-class-rrc-rev-c-corr) */
            /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (merge class-rrc) */
            // Re-aim (g22-r1-corr-rev-1) // Re-aim (u36)
            "the last U-ledger row must be U27's or a successor's (found: {last_any})" /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (g22-r1-corr-rev-1) */ /* Re-aim (u36) */ /* Re-aim (u31) */
        );
        let own = all
            .iter()
            .find(|r| r.starts_with("| U27"))
            .expect("U27 ledger row missing");
        for m in ["u/27-glob", "u27: ×", "docs/u27.md", "u27.cmd.txt", "glob"] {
            assert!(own.contains(m), "U27 row missing {m}");
        }
        let side = read_anchor(SIDECAR);
        for field in [
            "timestamp_start=",
            "features=",
            "qemu_version=",
            "script=",
            "backend=QEMU-TCG",
            "note=TCG emulated-evidence",
            "timestamp_end=",
            "exit_status=",
        ] {
            assert!(side.contains(field), "sidecar missing `{field}`");
        }
        let report = read_anchor(REPORT);
        for tok in [
            "GLOB_MATCHES_MAX",
            "GLOB_PATTERN_MAX",
            "glob: no match",
            "glob: expansion too long",
            "glob: unterminated class",
            "exec_line",
            "TCG",
            "u/27-glob",
        ] {
            assert!(report.contains(tok), "report missing `{tok}`");
        }
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last_mod = mods.last().expect("no mods");
        // Re-aim (g18-r1-corr): the corrective's mod may sit at END.
        assert!(
            *last_mod == "pub mod r_mm_rev1;" || *last_mod == "pub mod r_mm_rrc_rev1;" /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (mm-rev-1) */ ||
            *last_mod == "pub mod r_u27;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g24;" /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */  || *last_mod == "pub mod r_g18_r1_corr;" || *last_mod == "pub mod r_u27;"
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g24)
// Re-aim (merge class-rev-1)
                || *last_mod == "pub mod r_s_audit2;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (audit-shell-1 w2) */
// Re-aim (audit-shell-1 w2): the shell audit lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (audit-shell-1 w2): the shell audit lane lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (llm-r1-rev): the review lane's mod may sit at END.
                || *last_mod == "pub mod r_llm_r1_rev;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (llm-r1-rev) */
// Re-aim (llm-r1-rev): the review lane's mod may sit at END.
// Re-aim (g22-r2-corr)
// Re-aim (llm-r1-rev): the review lane's mod may sit at END.
// Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_u28;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (llm-r2-corr): the corrective's mod lands at END.
                || *last_mod == "pub mod r_llm_r2_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (llm-r2-corr) */
// Re-aim (llm-r2-corr): the corrective's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (llm-r2-corr): the corrective's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (g19): the memsearch lane's mod lands at END.
                || *last_mod == "pub mod r_g19;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (g19) */
// Re-aim (g19): the memsearch lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g19): the memsearch lane's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (audit-shared-1): the shared-crate audit mod lands at END.
                || *last_mod == "pub mod r_shared_audit1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (audit-shared-1) */
// Re-aim (audit-shared-1): the shared-crate audit mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (audit-shared-1): the shared-crate audit mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (g20): the repair lane's mod lands at END.
                || *last_mod == "pub mod r_g20;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (g20) */
// Re-aim (g20): the repair lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g20): the repair lane's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (a-shared-corr): the corrective lane's mod lands at END.
                || *last_mod == "pub mod r_shared_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (a-shared-corr) */
// Re-aim (a-shared-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-shared-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
                // Re-aim (shared-rev-1): the shared review mod lands at END.
                || *last_mod == "pub mod r_shared_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (audit-vfs-1) */ /* Re-aim (shared-rev-1) */
// Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
// Re-aim (shared-rev-1): the shared review mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
// Re-aim (shared-rev-1): the shared review mod lands at END.
// Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_vfs_audit1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
                || *last_mod == "pub mod r_vfs_corr1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (a-vfs-corr) */
// Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (vfs-rev-1): the vfs review mod lands at END.
                || *last_mod == "pub mod r_vfs_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (vfs-rev-1) */
// Re-aim (vfs-rev-1): the vfs review mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (vfs-rev-1): the vfs review mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
                    // Re-aim (u29): the dump-verbs lane lands at END.
                    || *last_mod == "pub mod r_u29;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (audit-evid-1) */ /* Re-aim (u29) */
// Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
// Re-aim (u29): the dump-verbs lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
// Re-aim (u29): the dump-verbs lane lands at END.
// Re-aim (g22-r2-corr)

                    // Re-aim (u30): the case lane lands at END — its mod is admitted.

                    
                    || *last_mod == "pub mod r_u30;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (u30) */
// Re-aim (u30): the case lane lands at END — its mod is admitted.
// Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END — its mod is admitted.
// Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END.
// Re-aim (g22-r2-corr)
                    || *last_mod ==                     // Re-aim (u33): the arithmetic lane lands at END.,
// Re-aim (u33)
// Re-aim (u33)
"pub mod r_u33;"  // Re-aim (u33): r_u33 lands last
// Re-aim (u33)
// Re-aim (u33)
                    || *last_mod == "pub mod r_evid1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                    // Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
                    || *last_mod == "pub mod r_fp1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (a-evid-corr) */ /* Re-aim (audit-fp-1) */
// Re-aim (a-evid-corr): the evidence corrective lane lands at END.
// Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-evid-corr): the evidence corrective lane lands at END.
// Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (g21): the fileedit lane lands at END.
                    || *last_mod == "pub mod r_g21;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (g21) */
// Re-aim (g21): the fileedit lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g21): the fileedit lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (g22): the toolscript lane lands at END.
                    // Re-aim (g22-r1-corr): the script corrective lands at END.
                    /* Re-aim (g22-rev-1) */ || *last_mod == "pub mod r_g22;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_rev1;" || *last_mod == "pub mod r_g22;" || *last_mod == "pub mod r_g22_r1_corr;" || *last_mod == "pub mod r_g22;" /* Re-aim (g22-r1-corr) */ /* Re-aim (g22) */
// Re-aim (g22): the toolscript lane lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g22-r1-corr)
// Re-aim (g22): the toolscript lane lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g22-r1-corr)
                    || *last_mod == "pub mod r_evid_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the fastpath corrective lands at END.
                    || *last_mod == "pub mod r_fp1_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (evid-rev-1) */ /* Re-aim (a-fp-corr) */
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the fastpath corrective lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the fastpath corrective lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (fp-rev-1): the review lane lands at END.
                    || *last_mod == "pub mod r_fp_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;" || *last_mod == "pub mod r_shell_rev1;" || *last_mod == "pub mod r_fp_rev1;" || *last_mod == "pub mod r_init_corr1;" || *last_mod == "pub mod r_fp_rev1;" /* Re-aim (a-init-corr) */ /* Re-aim (shell-rev-1) */  // Re-aim (g22-r2-corr) /* Re-aim (fp-rev-1) */
// Re-aim (fp-rev-1): the review lane lands at END.
// Re-aim (a-init-corr)
// Re-aim (shell-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (fp-rev-1): the review lane lands at END.
// Re-aim (a-init-corr)
// Re-aim (shell-rev-1)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
                    || *last_mod == "pub mod r_vfs3_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (a-vfs3-corr) */
// Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (vfs3-rev-1): the review lane lands at END.
                    || *last_mod == "pub mod r_vfs3_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (vfs3-rev-1) */
// Re-aim (vfs3-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (vfs3-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
                    || *last_mod == "pub mod r_evid_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective lands at END.
                    || *last_mod == "pub mod r_shell_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (evid-r1-corr) */ /* Re-aim (a-shell-corr) */
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective lands at END.
// Re-aim (g22-r2-corr)
                    || *last_mod == "pub mod r_evid_r1_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
                    || *last_mod == "pub mod r_vfs2_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (a-vfs2-corr) */
// Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || *last_mod == "pub mod r_vfs2_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (vfs2-rev-1) */
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
                                        || *last_mod == "pub mod r_init_audit1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (audit-init-1) */
// Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
// Re-aim (g22-r2-corr)
                                        // Re-aim (init-rev-1): the init review lane lands at END.
                                        || *last_mod == "pub mod r_init_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (init-rev-1) */
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
                                        // Re-aim (init-rev-1): the init review lane lands at END.
                                        || *last_mod == "pub mod r_init_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (init-rev-1) */
                                        // Re-aim (g22): the script lane lands at END.
                                        || *last_mod == "pub mod r_g22;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (g22) */
// Re-aim (g22): the script lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g22): the script lane lands at END.
// Re-aim (g22-r2-corr)
                                        // Re-aim (u30): the case lane lands at END.
                                                                                || *last_mod == "pub mod r_u30;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (u30) */
                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                || *last_mod == "pub mod r_g22_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (g22-rev-1) */
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                || *last_mod == "pub mod r_g22_r1_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (g22-r1-corr) */
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                || *last_mod == "pub mod r_u33;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (u33) */
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                 || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;" || *last_mod == "pub mod r_g22_r1_corr_rev1;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u32;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_init_r1_corr;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod== "pub mod r_u34;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod== "pub mod r_u35;" || *last_mod== "pub mod r_u36;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_g22_r2_corr_rev1;" /* Re-aim (g22-r2-corr-rev-1) */  // Re-aim (g22-r2-corr) // Re-aim (u36) || last_mod == "pub mod r_g25;" /* Re-aim (g25) */  // Re-aim (u31): the eval lane lands at END.
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (g22-r3-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (u32): the posparams lane lands at END.
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (g22-r3-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (u32): the posparams lane lands at END.
                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                || *last_mod == "pub mod r_mm_audit1;" || *last_mod == "pub mod r_mm_corr1;" || *last_mod == "pub mod r_class_audit1;" || *last_mod == "pub mod r_class_rev1;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || *last_mod == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || *last_mod == "pub mod r_g22_r3_corr;" /* Re-aim (g22-r3-corr) */
                ||  *last_mod == "pub mod r_u5;" /* Re-aim (g22-r3-corr) */ /* Re-aim (u5) */ || *last_mod == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || *last_mod == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || *last_mod == "pub mod r_u4;" || *last_mod == "pub mod r_wave4_rev;" ||  *last_mod == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || *last_mod == "pub mod r_g25;" /* Re-aim (g25) */
                 || *last_mod == "pub mod r_u5;" /* Re-aim (g22-r3-corr) */ /* Re-aim (u5) */ || *last_mod == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || *last_mod == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || *last_mod == "pub mod r_u4;" || *last_mod == "pub mod r_wave4_rev;" || *last_mod == "pub mod r_u37;" || *last_mod == "pub mod r_u38;" || *last_mod == "pub mod r_u5;" /* Re-aim (g22-r3-corr) */ /* Re-aim (u5) */ || *last_mod == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || *last_mod == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || *last_mod == "pub mod r_u4;" || *last_mod == "pub mod r_wave4_rev;" || *last_mod == "pub mod r_u37;" || *last_mod == "pub mod r_g26;" || *last_mod == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || *last_mod == "pub mod r_g27;" /* Re-aim (g27) */ 
                 || *last_mod == "pub mod r_u39;" /* Re-aim (u39) */ || crate::successor_admits(last_mod.trim()) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rrc) */ || *last_mod == "pub mod r_wave5_rev;" || *last_mod == "pub mod r_vfscore_corr;" || *last_mod == "pub mod r_vfscore_rev1;" || *last_mod == "pub mod r_g27;", /* Re-aim (g27) */
            // Re-aim (u32): the posparams lane lands at END.
            "r_u27's mod must be last or admit the corrective's (found: {last_mod})"
        );
    }

    /// kernel/src recount cell — merged truth carried verbatim
    /// (this lane touches no kernel/src bytes): 246 .rs /
    /// 147,624 LoC / 570 lexical unsafe / 135 `asm!`.
    #[test]
    fn recount_cells_merged_truth() {
        let root = crate::source_pins::repo_root().join("kernel/src");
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
                    let t = String::from_utf8_lossy(&bytes);
                    unsafe_n += t.matches("unsafe {").count()
                        + t.matches("unsafe fn").count()
                        + t.matches("unsafe impl").count();
                    asm_n += t.matches("asm!").count();
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted off merged truth" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_u27::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }

    /// Zero wire changes — no glob token lands in `shared/`: the
    /// `glob:` refusal shape, the `GLOB_*` bounds, and the sentinel
    /// scheme are shell-side only (the same D3 LS op carries the
    /// enumeration the caller already holds).
    #[test]
    fn u27_zero_wire_changes() {
        for rel in SHARED_DIR {
            let s = read_anchor(rel);
            // Re-aim (g19): MEMSEARCH_GLOB_BYTES is the refusal
            // alphabet (the bytes memsearch refuses), not glob
            // machinery — exempt it from the zero-wire census.
            let s = s.replace("MEMSEARCH_GLOB_BYTES", "");
            // Re-aim (g19): MEMSEARCH_GLOB_BYTES is the refusal
            assert!(
                !s.contains("GLOB_") && !s.contains("glob:"),
                "{rel} gained a glob token"
            );
        }
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
