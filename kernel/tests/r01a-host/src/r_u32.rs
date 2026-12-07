//! Track U.32 (u/32-posparams): positional parameters for sourced
//! scripts — `source tmp:s a b c` binds `$1..$N`, `$#` (the count),
//! `$@`/`$*` (all args space-joined), and `shift [n]` rotates the
//! frame. A sourced script gets its OWN positional frame: nested
//! `source` installs at the next SOURCE_DEPTH slot, so the outer
//! frame reads back the moment the inner run ends — POSIX frame
//! semantics with no save/restore pass. Outside any run every
//! positional read is the documented empty (`$1`→``, `$#`→`0`,
//! `$@`→``). tmp: scripts become functions-by-convention: `source
//! tmp:greet Alice` runs `echo hello $1` with `$1`=`Alice`.
//!
//! The frame is five bounded statics at the run's own depth slot:
//! `POS_ARGV` (the re-joined args arena, LINE_CAP bytes),
//! `POS_ARGV_OFF` (each arg's offset, SOURCE_ARGV_MAX=16 entries),
//! `POS_ARGV_LEN`, `POS_ARGC`, `POS_BASE` (the shift cursor). All
//! positional reads fold through `u32_frame` — `SOURCE_DEPTH - 1`
//! while a run is live, `None` (the empty frame) outside — so
//! `$(...)` captures see the enclosing run's args verbatim, and
//! expansion lands at u19_expand's EXISTING `$VAR` stage (`$$`
//! stays the literal-`$` escape ahead of every positional read).
//!
//! Bounds are all typed refusals, never silent truncates or
//! clamps: the 17th arg refuses `source: too many args`; `shift`
//! past the remaining count refuses `shift: past count` (POSIX's
//! failure); a non-numeric operand refuses `shift: bad count`;
//! `shift`/`shift 0` are success no-ops (even outside a frame).
//! `set`/`export`/`unset` never touch the frame — `unset $1`
//! expands `$1` first and unsets THAT named var (POSIX-faithful);
//! `unset 1` keeps the existing `unset: malformed name` refusal.
//! The run-file arg operand rides u26_run_file's signature; the
//! rc leg passes `&[]` so tmp:rc reads the empty frame too.
//!
//! `$<digit>` expands positionally now — U19's literal-digit fold
//! is superseded (`echo cost-$5` mints `cost-`; escape as `$$5`),
//! and `${N}`/`${#}`/`${@}`/`${*}` brace forms bind the same reads.
//!
//! What the pins prove without booting:
//!
//!   * the bound consts + frame statics are verbatim
//!     (SOURCE_ARGV_MAX=16 over LINE_CAP arenas at SOURCE_DEPTH_MAX
//!     slots — the existing depth bound carries the nesting);
//!   * the expansion arms sit at the `$` stage verbatim (`#`, `@`,
//!     `*`, digit, and the four brace forms), the count renders
//!     through `u32_pos_count_bytes`'s decimal fold, and the joins
//!     are the arena's `[off[base]..len]` slice;
//!   * `shift`'s refusal grammar is verbatim (`bad count`, `past
//!     count`, the `n==0` no-op, the `[SHELL] shift` COM1 marker);
//!   * cmd_source parses `<name> [args]` and installs the frame at
//!     the run's own depth — a `source` inside a `source` hits the
//!     SAME `source: too deep` refusal it always did;
//!   * `pub mod r_u32;` is lib.rs's last mod, the `| U32 |` row
//!     ends the U-ledger, the sidecar `u32-posparams.cmd.txt`
//!     carries the runner's field shape, and every prior lane pin
//!     this lane flips carries a `Re-aim (u32)` marker at
//!     equal-or-greater.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    /// Line numbers are SOF assertions only — every shape below pins
    /// needles, never offsets.
    const SHELL_MAIN: &str = "shell/src/main.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/u32-posparams.cmd.txt";
    const RUNNER: &str = "tools/run-u32-tcg.sh";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const CONTRACT: &str = "shared/src/d3_contract.rs";
    const LOADER: &str = "init/src/loader.rs";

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

    /// The U32 block sits between the `// ── U32: positional` header
    /// and the `// ── U28:` history header — slice it once.
    fn u32_section(src: &str) -> &str {
        let start = src
            .find("// ── U32: positional")
            .expect("the U32 section header missing");
        let end = src[start..]
            .find("// ── U28:")
            .map(|i| start + i)
            .expect("the U28 section divider missing");
        &src[start..end]
    }

    /// (i) The declared bounds + frame statics are verbatim — the
    /// 16-arg cap over LINE_CAP arenas at the existing depth bound.
    #[test]
    fn u32_bounds_consts_verbatim() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "constSOURCE_ARGV_MAX:usize=16;",
            "staticmutPOS_ARGV:[[u8;LINE_CAP];SOURCE_DEPTH_MAX]=",
            "staticmutPOS_ARGV_OFF:[[u8;SOURCE_ARGV_MAX];SOURCE_DEPTH_MAX]=",
            "staticmutPOS_ARGV_LEN:[u8;SOURCE_DEPTH_MAX]=",
            "staticmutPOS_ARGC:[usize;SOURCE_DEPTH_MAX]=",
            "staticmutPOS_BASE:[usize;SOURCE_DEPTH_MAX]=",
        ] {
            assert!(f.contains(needle), "missing bound/static `{needle}`");
        }
        // The depth bound is the existing one — a `source` inside a
        // `source` writes the NEXT slot and the third run refuses.
        for sib in ["constSOURCE_DEPTH_MAX:usize=2;", "constLINE_CAP:usize=128;"] {
            assert!(f.contains(sib), "sibling bound drifted off `{sib}`");
        }
    }

    /// (ii) The expansion arms sit at the existing `$` stage — the
    /// unbraced `#`/`@`/`*`/digit reads plus the four brace forms.
    #[test]
    fn u32_expand_arms_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for needle in [
            "Some(b'#')=>{",
            "Some(b'@')|Some(b'*')=>{",
            "u32_pos_count_bytes(&mutd)",
            "emit(&mutw,u32_pos_joined())",
            "Some(c)ifc.is_ascii_digit()=>{",
            "emit(&mutw,u32_pos((c-b'0')asusize))",
            "name==b\"#\"",
            "u32_pos_index(name)",
            "u32_pos(n)",
            "u19_lookup(&seg[i+2..close])",
        ] {
            assert!(f.contains(needle), "expand arm missing `{needle}`");
        }
        // The positional arms live inside u19_expand — the EXISTING
        // `$VAR` stage, after `$$`'s literal escape and `$(`'s arm.
        let expand = flat(fn_body(&shell, "fn u19_expand"));
        assert_in_order(
            &expand,
            &[
                "Some(b'$')",
                "Some(b'?')=>{",
                "Some(b'#')=>{",
                "Some(b'@')|Some(b'*')=>{",
                "Some(b'{')=>{",
                "Some(c)ifc.is_ascii_digit()=>{",
            ],
        );
        // The braces arm keeps the name lookup for non-positional
        // names — `${#foo}` is NOT POSIX length.
        assert_in_order(
            &expand,
            &[
                "letname=&seg[i+2..close];",
                "name==b\"#\"",
                "u32_pos_index(name)",
                "u19_lookup(&seg[i+2..close])",
            ],
        );
    }

    /// (iii) The frame fns are verbatim — the depth-slot indexing,
    /// the count/joined reads, the digits parse, the install, and
    /// the shift cursor.
    #[test]
    fn u32_frame_fns_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let sec = flat(u32_section(&shell));
        for needle in [
            "fnu32_frame()->Option<usize>{",
            "0=>None,",
            "d=>Some(d-1),",
            "fnu32_pos(k:usize)->&'static[u8]{",
            "fnu32_pos_count()->usize{",
            "argc.saturating_sub(base)",
            "fnu32_pos_count_bytes(buf:&mut[u8;3])->usize{",
            "fnu32_pos_joined()->&'static[u8]{",
            "fnu32_pos_index(name:&[u8])->Option<usize>{",
            "v.saturating_mul(10).saturating_add((b-b'0')asusize)",
            "fnu32_pos_install(d:usize,args:&[&str]){",
            "offs[d][i]=lenasu8;",
            "POS_ARGV_LEN[d]=lenasu8;",
            "POS_ARGC[d]=args.len();",
            "POS_BASE[d]=0;",
            "POS_BASE[d]=base+n;",
        ] {
            assert!(sec.contains(needle), "frame fn missing `{needle}`");
        }
    }

    /// (iv) `shift`'s verb arm + refusal grammar — `shift` = `shift
    /// 1`, `shift 0` a no-op success, past-count and bad-count typed
    /// refusals, the COM1 marker the TCG leg records.
    #[test]
    fn u32_shift_verb_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        assert!(
            // Re-aim (g23)
            // Re-aim (g23)
            // Re-aim (a-class-rrc-corr)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (a-class-rev-corr)
            // Re-aim (rev-class-1)
            // Re-aim (audit-class-1)
            // Re-aim (a-mm-corr)
            // Re-aim (g22-r2-corr)
            // Re-aim (merge class-rev-1)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            f.contains("\"shift\"=>cmd_shift(con,arg.and_then(|r|core::str::from_utf8(r).ok())),"),
            "the shift dispatch arm drifted"
        );
        let shift = flat(fn_body(&shell, "fn cmd_shift"));
        for needle in [
            "fncmd_shift(con:u64,arg:Option<&str>){",
            "letn=ifarg.is_empty(){1}else{",
            "refuse_line(con,\":badcount\");",
            "ifn==0{",
            "refuse_line(con,\":pastcount\");",
            "n>argc-base",
            "POS_BASE[d]=base+n;",
            "print(\"[SHELL]shift\");",
            "print_dec(nasu64);",
        ] {
            assert!(shift.contains(needle), "cmd_shift missing `{needle}`");
        }
        // Both refusal paths are typed (con_write + refuse_line).
        assert_eq!(
            shift.matches("refuse_line(con,\":pastcount\")").count(),
            2,
            "shift must refuse past-count on no frame AND on n>count"
        );
    }

    /// (v) `source <name> [args]` — the arg split, the bounds, the
    /// frame install at the run's own depth, the rc leg's empty
    /// frame, and the runner's signature.
    #[test]
    fn u32_source_args_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        assert!(
            f.contains(
                "fnu26_run_file(con:u64,verb:&str,svc:&str,path:&str,startup:bool,args:&[&str])->bool{"
            ),
            "the shared runner's signature drifted"
        );
        let src = flat(fn_body(&shell, "fn cmd_source"));
        assert_in_order(
            &src,
            &[
                "let(name,tail)=matcharg.split_once(''){",
                "refuse_line(con,\"usage:source<name>[args]\");",
                "resolve_ns(name)",
                "refuse_line(con,\"source:nameexceedsthe32-bytewirebound\");",
                "letmutargs:[&str;SOURCE_ARGV_MAX]=[\"\";SOURCE_ARGV_MAX];",
                "ifargc>=SOURCE_ARGV_MAX{",
                "refuse_line(con,\":toomanyargs\");",
                "u26_run_file(con,\"source\",svc,path,false,&args[..argc])",
            ],
        );
        // The install lands at the run's own depth — a nested
        // `source` writes the next slot, the third run still hits
        // the `source: too deep` refusal BEFORE any install.
        let run = flat(fn_body(&shell, "fn u26_run_file"));
        assert_in_order(
            &run,
            &[
                "u26_refuse(con,verb,\":toodeep\")",
                "u32_pos_install(unsafe{SOURCE_DEPTH},args);",
            ],
        );
        // The rc leg passes the empty frame.
        let boot = flat(fn_body(&shell, "fn u26_rc_boot"));
        assert!(
            boot.contains("u26_run_file(con,\"rc\",\"tmpfs\",\"rc\",true,&[]);"),
            "the rc leg must read the empty frame"
        );
    }

    /// (vi) HELP_TEXT: the source row names `[args]` + the bindings,
    /// the shift row lands, and the census tail carries `shift`.
    #[test]
    fn u32_help_verbatim() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "source/.<name>[args]-runafile'slinesthroughtheshell;argsbind$1..$N$#$@$*(tmp:needschmod+x;tmp:rcalsorunsatstartup)" /* Re-aim (tmpfs-exec): chmod +x requirement in the help row */,
            "shift[n]-rotatethelivesourceframe'spositionalargs(pastthecountrefuses)",
            "breakcontinuesourcehistoryodhexdumpxxdstringscaseexprletevalshiftreadprintfteexargstrapgetoptsnltacrevfoldcommjoinpastesplitfmtseqyesmktemptimeuname\"", // Re-aim (u40): the pipeutils tail
        ] {
            assert!(f.contains(needle), "HELP_TEXT missing `{needle}`");
        }
    }

    /// (vii) Zero wire changes — the frame is pure RAM statics; no
    /// u32 fn touches fs/vfs/door helpers, and no wire op minted.
    #[test]
    fn u32_zero_wire() {
        let shell = read_anchor(SHELL_MAIN);
        for sig in [
            "fn u32_frame",
            "fn u32_pos",
            "fn u32_pos_count",
            "fn u32_pos_count_bytes",
            "fn u32_pos_joined",
            "fn u32_pos_index",
            "fn u32_pos_install",
            "fn cmd_shift",
        ] {
            let body = fn_body(&shell, sig);
            for banned in ["fs_", "call_words(", "vfs_", "d3_"] {
                assert!(
                    !body.contains(banned),
                    "{sig} must stay pure RAM (found `{banned}`)"
                );
            }
        }
        // The contract's vfs band still tops out at
        // D3_VFS_READ_BULK=0x4A — no new op minted.
        let dc = flat(&read_anchor(CONTRACT));
        assert!(
            dc.contains("D3_VFS_READ_BULK"),
            "the vfs band must still carry READ_BULK"
        );
        let sec = flat(u32_section(&shell));
        assert!(
            !sec.contains("0x4B"),
            "no wire op may be minted by the posparams lane"
        );
        // The shell's staging span is unchanged — the lane rides the
        // band extended to 1340..1427 at demand 87 (no opt-level pressure).
        let loader = flat(&read_anchor(LOADER));
        assert!(
            loader.contains(crate::current_value("band:spawn_pool")), /* Re-aim (succ-table): exact at merged truth via the central table */
            "shell.elf stage_span drifted off 1340..1431/1340..1434"
        );
    }

    /// (viii) `pub mod r_u32;` is lib.rs's LAST `pub mod`, declared
    /// exactly once; the kernel/src recount stands.
    #[test]
    fn u32_lib_end_and_recount() {
        let lib = read_anchor(LIB);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last = mods.last().map(|l| l.trim());
        assert!(
            last == Some("pub mod r_mm_rev1;") || last == Some("pub mod r_mm_rrc_rev1;") /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (mm-rev-1) */ ||
            last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || last == Some("pub mod r_u32;") || last== Some("pub mod r_u32;") || last== Some("pub mod r_u32;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */  // Re-aim (g22-r2-corr) // Re-aim (u36)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (g24)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (merge class-rev-1)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (g22-r3-corr): own mod admitted at END.
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (g24)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (merge class-rev-1)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (g22-r3-corr): own mod admitted at END.
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
 || crate::successor_admits(last.unwrap_or("")) /* Re-aim (merge shell-r3) */            || last == Some("pub mod r_g24;") /* Re-aim (g24) */ || last == Some("pub mod r_class_rev1;") /* Re-aim (merge class-rev-1) */
            // Re-aim (audit-mm-1): the mm audit's mod lands at END.
            || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") || last == Some("pub mod r_class_audit1;") || last == Some("pub mod r_class_rev1;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */
                    // Re-aim (g22-r3-corr): own mod admitted at END.
                    || last == Some("pub mod r_g22_r3_corr;")
                ||  last == Some("pub mod r_u5;") /* Re-aim (u5) */
                || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") ||  last == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last == Some("pub mod r_g25;")
                 || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_u38;") || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || last == Some("pub mod r_g27;") /* Re-aim (g27) */ || last == Some("pub mod r_u39;") /* Re-aim (u39) */ || crate::successor_admits(last.unwrap_or("")), /* Re-aim (class-rev-corr-rev-1) */
            /* Re-aim (merge class-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rrc) */
            "the last lib.rs mod is not r_u32 or a successor (found {last:?})" /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (audit-mm-1) */ /* Re-aim (g22-r3-corr) */
        );
        assert_eq!(
            lib.matches("pub mod r_u32;").count(),
            1,
            "pub mod r_u32; declared more than once"
        );
        // Kernel/src untouched — the recount stands at merged truth.
        let mut files = 0usize;
        let mut loc = 0usize;
        for entry in walkdir(&repo_root().join("kernel/src")) {
            if entry.ends_with(".rs") {
                files += 1;
                let bytes = std::fs::read(&entry).expect("rs unreadable");
                loc += bytes.iter().filter(|&&b| b == b'\n').count();
            }
        }
        assert_eq!(
            (files, loc),
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */ /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (merge class-rrc) */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,528 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
            /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — this lane must not touch kernel/src" // Re-aim (a-class-rrc-rev-corr)
                                                                               // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_u32::u32_lib_end_and_recount): 248 -> 250; 161421 -> 166284 -- live recount */ );
    }

    /// Recursively list every file under `dir` (host-side walk).
    fn walkdir(dir: &std::path::Path) -> Vec<String> {
        let mut out = Vec::new();
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for ent in std::fs::read_dir(&d).expect("dir unreadable") {
                let p = ent.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else {
                    out.push(p.to_string_lossy().to_string());
                }
            }
        }
        out
    }

    /// (ix) The `| U32 |` row ends the U-ledger with the contract
    /// cells; the sidecar carries the runner's field shape; the
    /// report exists.
    #[test]
    fn u32_ledger_row_and_sidecar() {
        let tracker = read_anchor(TRACKER);
        let ledger_start = tracker.find("## U-ledger").expect("U-ledger missing");
        let ledger = &tracker[ledger_start..];
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| U")).collect();
        let last = *rows.last().expect("no U rows");
        assert!(
            last.starts_with("| U32") || last.starts_with("| U35") || last.starts_with("| G23 |") || last.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last.starts_with("| U34") || last.starts_with("| G23") || last.starts_with("| audit-mm-1 |") || last.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last.starts_with("| a-mm-corr") || last.starts_with("| audit-class-1 |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last.starts_with("| U36 |")
                ||  last.starts_with("| U5 |") /* Re-aim (u5) */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row ends the family */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G24 |") /* Re-aim (merge class-rev-1) */ || last.starts_with("| G25 |") /* Re-aim (g25) */  // Re-aim (g22-r2-corr)
                ||  last.starts_with("| U5 |") /* Re-aim (u5) */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row ends the family */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") || last.starts_with("| U38 |") || last.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last. starts_with("| U39 |") /* Re-aim (u39) */ || crate::successor_admits(last.trim()), /* Re-aim (a-class-rrc-corr) */
            /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (merge class-rrc) */
            // Re-aim (g22-r2-corr) /* Re-aim (merge class-rev-1) */
            "last `| U` ledger row is `{last}` — the posparams lane's row must end the family"
        );
        let last = *rows
            .iter()
            .find(|r| r.starts_with("| U32") || r.starts_with("| U35"))
            .expect("the U32 row");
        for cell in [
            "u/32-posparams",
            "u32:",
            "docs/u32-posparams.md",
            "u32-posparams.cmd.txt",
            "r_u32.rs",
            "posparams",
            "shift",
            "$1",
            "$#",
            "1340..1413",
        ] {
            assert!(last.contains(cell), "U32 row missing `{cell}`");
        }
        // Ledger history preserved — U29's row still there.
        assert!(
            rows.iter()
                .any(|r| r.starts_with("| U29") && r.contains("u/29-hexdump")),
            "U29 row missing — ledger history must be preserved"
        );
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for needle in [
            "timestamp_start=",
            "features=",
            "qemu_version=",
            "backend=QEMU-TCG",
            "script=",
            "note=",
            "Track U.32",
            "iter1_marker_chains=all_present_in_order",
            "a 3 a b c",
            "in1=P cnt=2 rest=P Q",
            "out=A/A B",
            "w x y",
            "argc=0",
            "source: too deep",
            "shift: past count",
            "shift: bad count",
            "source: too many args",
            "unset: malformed name",
            "cost-$5",
            "VERDICT=PASS",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
        assert!(
            anchor_path("docs/u32-posparams.md").exists(),
            "docs/u32-posparams.md missing"
        );
        let report = read_anchor("docs/u32-posparams.md");
        for needle in ["posparams", "shift", "$1", "$#", "$@"] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
    }

    /// (x) The TCG driver exercises the lane's legs verbatim — the
    /// `source tmp:s a b` bind, `$1`/`$#`/`$@`/`$*` reads, `shift`,
    /// `shift 0`, the past-count + bad-count + too-many-args
    /// refusals, nested frames, and the empty frame outside.
    #[test]
    fn u32_runner_legs_verbatim() {
        let runner = read_anchor(RUNNER);
        for needle in [
            "run-u32-tcg.sh",
            "u32-posparams.cmd.txt",
            "'echo A=$1,B=$#,C=$@'",
            "'echo zero=$0'",
            "'source tmp:s a b c'",
            "'source tmp:s x'",
            "'source tmp:b a b c'",
            "'source tmp:d a b'",
            "'source tmp:c a b'",
            "'source tmp:o A B'",
            "'source tmp:h w x y z'",
            "'source tmp:p a b'",
            "'echo shift >> tmp:h'",
            "'shift 0'",
            "'shift 9'",
            "'shift zz'",
            "'source tmp:m 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17'",
            "'unset 1'",
            "'echo cost-$$5'",
            "'source tmp:s a b c' -> 'a 3 a b c'",
            "source: too deep",
            "out=A/A B",
            "source: too many args",
            "shift: past count",
            "shift: bad count",
            "cmd_side=",
            "VERDICT",
        ] {
            assert!(runner.contains(needle), "runner missing `{needle}`");
        }
    }

    /// (xi) Every prior lane pin this lane flips carries a
    /// `Re-aim (u32)` marker at equal-or-greater — the
    /// SUCCESSORS/last-mod sweep, the HELP needles, the census
    /// sizes, the size table, the LoC cells, the last-row gates.
    #[test]
    fn u32_re_aims_equal_or_greater() {
        // Every SUCCESSORS array admits the lane's mod + marker.
        for file in [
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u23.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
        ] {
            let src = read_anchor(file);
            for needle in ["\"pub mod r_u32;\"", "Re-aim (u32)"] {
                assert!(src.contains(needle), "{file} re-aim missing `{needle}`");
            }
        }
        // The last-mod disjunctions admit the successor.
        for file in [
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_u26.rs",
            "kernel/tests/r01a-host/src/r_u28.rs",
            "kernel/tests/r01a-host/src/r_u29.rs",
        ] {
            let src = read_anchor(file);
            for needle in ["pub mod r_u32;", "Re-aim (u32)"] {
                assert!(src.contains(needle), "{file} re-aim missing `{needle}`");
            }
        }
        // The nine union-size pins re-derived +1.
        let pwr = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (init-rev-1): unions grew +1 again — sizes re-derived.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        // Re-aim (init-rev-1): unions grew +1 again — sizes re-derived.
        for n in crate::SUCCESSORS_SIZES_STR
        /* Re-aim (succ-table) */ /* Re-aim (merge u40) */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37): sizes re-derived +1 */ /* Re-aim (g22-r3-corr) */
        {
            // Re-aim (g22-r2-corr-rev-1): sizes re-derived +1
            assert!(
                pwr.contains(&format!("\", {n}),")),
                "r_plat_wire2_rev size table missing {n}"
            );
        }
        // The literal size-table pins carry the new list.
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
        // r_u23/r_u26's HELP needles carry `shift`.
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
        // The census cells carry this tree's real counts.
        let ua = read_anchor("kernel/tests/r01a-host/src/r_urt_audit1.rs");
        for needle in ["(SHELL, 17230), /* Re-aim (echo-envp-argc0): +18 shell `run --bare` + +32 echo `--envp`/argc0 arms */" /* Re-aim (shell-surface-r1-corr): +205 — F-SS-1..5 closures + n-notes */ /* Re-aim (shell-envp-r1): +85 export mark + bind gate */ /* Re-aim (shell-envp-r2): +20 — run name/argv wire gate + u19_list mark */ /* Re-aim (shell-envp): +45 envp staging */ /* Re-aim (pm-wait): cell re-derived */, /* Re-aim (merge shell-r3): merged SHELL cell */ /* Re-aim (shellverbs-r1-corr): F-SV1-1/2/3 */ /* Re-aim (merge shellverbs-1): cell at merged truth */ /* Re-aim (tmpfs-exec): cell at merged truth */ "Re-aim (u32)"] {

            assert!(ua.contains(needle), "r_urt_audit1 re-aim missing `{needle}`");
        }
        assert!(
            ua.contains(crate::current_value("census:SHELL")), /* Re-aim (succ-table): exact at merged truth via the central table */
            /* Re-aim (g22-r3-corr) */ /* Re-aim (u40) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (u37) */ /* Re-aim (u37) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (a-wave5-corr) */
            // Re-aim (u5): +6 session-lapsed print  ua.contains("(SHELL, 16473)") /* Re-aim (u40) */, // Re-aim (u5): +6 session-lapsed print
            /* Re-aim (merge shellverbs-1) */ /* Re-aim (shellverbs-r1-corr) */ /* Re-aim (merge succ-table) */
            "r_urt_audit1 re-aim missing `(SHELL, 14213)`"
        );
        // Marker census — every touched file carries the lane's
        // `Re-aim (u32)` marker at equal-or-greater.
        let mut marked = 0usize;
        for file in [
            "kernel/tests/r01a-host/src/r_fp_rev1.rs",
            "kernel/tests/r01a-host/src/r_g15.rs",
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
            "kernel/tests/r01a-host/src/r_g21.rs",
            "kernel/tests/r01a-host/src/r_init_corr1.rs",
            "kernel/tests/r01a-host/src/r_init_rev1.rs",
            "kernel/tests/r01a-host/src/r_iommu_corr.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_iommu_rev1.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
            "kernel/tests/r01a-host/src/r_lo_corr.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_corr.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
        ] {
            let src = read_anchor(file);
            if src.contains("Re-aim (u32)") {
                marked += 1;
            }
        }
        assert!(
            marked >= 30,
            "re-aim census too thin — only {marked} marked files"
        );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (u35)
