//! CORRECTIVE leg -- lane `corr-w25-quotactl` closing the
//! three findings of the hostile review `rev-w25-quotactl`
//! (verdict REVISE -- 1C/1M/0m/1nn, report
//! `docs/tracku/reviews/w25-quotactl.md`; the review merged
//! at `64ffe46f6` + the integrator heal `b42d9948b` onto
//! `origin/wave1/integration`; this lane branched off the
//! tip `a742a967d` carrying both). The three
//! `defect_F_w25qc_rev{1,2,3}_*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_quotactl.rs` assert
//! the corrected states; the closures land with zero edits
//! to the review pin file and zero edits to the review
//! doc's findings (an append-only `## Corrective addendum
//! (corr-w25-quotactl)` section closes the report).
//!
//! Findings + closures:
//!  F-W25QC-REV-1 (critical) -- the grafted `stage_span`
//!      3888..4094 under-provisioned the merged-tip union
//!      demand 209 (188 PT_LOAD + 20 stack + DDENV) and no
//!      legal 20-page arming fit the 208-slot fence window.
//!      CLOSED upstream: the integrator healed it at the
//!      merge -- `domain_stack_pages("vmm_smoke.elf")` arms
//!      18 pages and `limit:` armed to 4096, so demand 207
//!      (188+18+1) fits 3888..4096. This lane VERIFIES the
//!      healed state live (the defect pin's own arithmetic)
//!      and authors zero loader bytes.
//!  F-W25QC-REV-2 (major) -- `w25qc_nextdqblk` nested
//!      `w25qc_dqblk b` so `dqb_id` landed at offset 72 --
//!      four bytes past the kernel's 72-byte if_nextdqblk
//!      write; the gnx `id=` evidence read never-written
//!      slack. CLOSED: the struct is the flat uapi
//!      `if_nextdqblk` shape (8 x u64 + `dqb_valid` +
//!      `dqb_id` = 72 bytes, `dqb_id` at offset 68), so the
//!      persona's `v_gnx`/`id=` verdict now observes the
//!      kernel's returned id.
//!  F-W25QC-REV-3 (nit) -- stale "16-page" provision prose
//!      survived the sibling re-aims in
//!      `r_corr_w22_blk_persist.rs`. CLOSED upstream: the
//!      integrator's ext-cfgspace fence re-aim removed both
//!      flagged strings; this lane VERIFIES their absence.
//!
//! Scope: record surfaces + the single sanctioned
//! `tools/linux-guest/src/w25-quotactl-uart.h` struct
//! flatten (one real tools production byte -- the persona
//! wire-struct header; init.c compiles unchanged against
//! it). ZERO kernel/src/shared/libveridian/pm/vmm_smoke/
//! init committed bytes; wire + carrier evidence
//! untouched.
//!
//! Corr doc `docs/tracku/CORR_W25_QUOTACTL.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-quotactl.cmd.txt`;
//! paired suite + gate logs `kernel/logs/corr-w25-quotactl/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_quotactl.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_quotactl.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-quotactl.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_QUOTACTL.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-quotactl.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const UART_H: &str = "tools/linux-guest/src/w25-quotactl-uart.h";
    const INIT_C: &str = "tools/linux-guest/src/w25-quotactl-init.c";
    const LOADER_RS: &str = "init/src/loader.rs";
    const CORR_W22_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w22_blk_persist.rs";
    const UAPI_QUOTA_H: &str = "/usr/include/linux/quota.h";
    const MARK: &str = "corr-w25-quotactl";
    /// `git merge-base HEAD origin/wave1/integration` at merge
    /// time: the integration tip this lane lands on (mempolicy
    /// landed mid-flight).
    /* Re-aim (integrator, w25-mempolicy union): merge-base a742a967d -> 0db9fce9b */
    const MERGE_BASE: &str = "686bc6b02eae6b69a51d6acd95427deadbd7def6" /* heal (integrator, merge-base-drift): b1cec22c6 -> 686bc6b02 -- correct const, stale anchor: several merges landed while the heal lane was in flight; re-anchored to the live merge-base at this union fuse (P1 686bc6b02). Prior heals: 0db9fce9b -> b1cec22c6 (w25-heal-mechanical, AMBIENT_RED L977) */;
    /// heal (integrator, structural): the authorship
    /// windows below are frozen to this lane's union
    /// merge frame (BASE_SHA = merge P1, MERGE_SHA = own
    /// merge commit `a393c5df3`) -- the live merge-base
    /// window the pins opened with only ever names this
    /// lane's delta inside its own merge, so every later
    /// union landing falsified the footprint checks
    /// (same conversion r_corr_w25_close_range already
    /// carries). The live `base == MERGE_BASE` check
    /// still guards tip drift.
    const BASE_SHA: &str = "0db9fce9b7946e9b7b6fe0997225369c78542072";
    const MERGE_SHA: &str = "a393c5df3b77347f9f4c9ffde76593a2612bdc42";

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// `git merge-base HEAD origin/wave1/integration`.
    fn merge_base() -> String {
        let out = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs");
        assert!(out.status.success(), "merge-base failed");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// `git diff --name-only <base>..HEAD -- <paths...>`;
    /// a `a..b` string is used verbatim (the union-pinned
    /// lane window). heal (integrator): verbatim-range arm
    /// added for the frozen BASE_SHA..MERGE_SHA window.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = if base.contains("..") {
            base.to_string()
        } else {
            format!("{base}..HEAD")
        };
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    /// `git diff <base>..HEAD -- <path>` (full text); a
    /// `a..b` string is used verbatim (frozen lane window).
    fn diff_text(base: &str, path: &str) -> String {
        let range = if base.contains("..") {
            base.to_string()
        } else {
            format!("{base}..HEAD")
        };
        let out = Command::new("git")
            .args(["diff", range.as_str(), "--", path])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// Changed-payload lines of a diff (`+`/`-` lines, no
    /// `+++`/`---` headers).
    fn diff_payload(diff: &str, sign: char) -> Vec<String> {
        diff.lines()
            .filter(|l| l.starts_with(sign) && !l.starts_with(&format!("{sign}{sign}{sign}")))
            .map(|l| l[1..].to_string())
            .collect()
    }

    /// `key: N` u64 field inside a short window (the rev
    /// pin's own parse shape).
    fn parse_field(win: &str, key: &str) -> u64 {
        let at = win.find(key).unwrap_or(0) + key.len();
        win[at..]
            .trim_start()
            .split(|c: char| c == ',' || c == ' ' || c == '}')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The named `struct w25qc_*` decl text of the door
    /// header (`struct X { ... };`).
    fn uart_struct<'a>(uart: &'a str, name: &str) -> &'a str {
        let at = uart
            .find(&format!("struct {name} {{"))
            .unwrap_or_else(|| panic!("uart.h missing struct {name}"));
        let tail = &uart[at..];
        let end = tail.find("\n};").expect("struct end") + 3;
        &tail[..end]
    }

    /// The member (type, name) pairs of a simple C struct
    /// decl -- `unsigned long long`/`unsigned int`/`__u64`/
    /// `__u32` members only, the wire-struct shapes.
    fn c_members(decl: &str) -> Vec<(String, String)> {
        let open = decl.find('{').expect("struct open") + 1;
        let close = decl.rfind('}').expect("struct close");
        decl[open..close]
            .split(';')
            .filter_map(|m| {
                let toks: Vec<&str> = m.split_whitespace().collect();
                match toks.len() {
                    2 => Some((toks[0].to_string(), toks[1].to_string())),
                    3 => Some((format!("{} {}", toks[0], toks[1]), toks[2].to_string())),
                    4 => Some((
                        format!("{} {} {}", toks[0], toks[1], toks[2]),
                        toks[3].to_string(),
                    )),
                    _ => None,
                }
            })
            .collect()
    }

    // === F-W25QC-REV-1 (critical): the integrator's armed
    //        state at tip satisfies the demand inside the
    //        fence -- verified live, zero loader bytes

    /// Re-derived AT TIP (the integrator healed this at the
    /// merge; the lane authors no loader bytes): the
    /// vmm_smoke spec's armed `stage_span` base/limit and the
    /// `domain_stack_pages` arm parse live out of the
    /// committed loader.rs, and `base + (188 PT_LOAD +
    /// stack + 1 DDENV) <= limit <= 4096` holds -- the
    /// defect pin's own arithmetic, now green: base 3888 +
    /// demand 207 (188 + 18 + 1) <= limit 4096 <= fence
    /// 4096 (the INIT_ROOT_SLOTS window).
    #[test]
    fn corr_rev1_stage_span_healed_at_tip() {
        let loader = read_anchor(LOADER_RS);
        let elf_pos = loader
            .find("elf_name: \"vmm_smoke.elf\"")
            .expect("vmm_smoke spec");
        let spec_tail = &loader[elf_pos..];
        let span_pos = spec_tail
            .find("stage_span: SlotSpan {")
            .expect("vmm_smoke stage_span");
        let span = &spec_tail[span_pos..span_pos + 400];
        let base = parse_field(span, "base: ");
        let limit = parse_field(span, "limit: ");
        let arm = loader
            .find("if spec.elf_name == \"vmm_smoke.elf\"")
            .expect("vmm_smoke stack arm");
        let arm_tail = &loader[arm..arm + 120];
        let stack: u64 = arm_tail
            .split('{')
            .nth(1)
            .and_then(|t| t.split('\n').nth(1))
            .and_then(|t| t.trim().parse().ok())
            .expect("stack arm value");
        assert_eq!(stack, 18, "vmm_smoke stack arm must be 18 at tip");
        const MEASURED_PT_LOAD: u64 = 188; // the review's
                                           // merged-tip measure
        const FENCE: u64 = 4096; // INIT_ROOT_SLOTS
        let demand = MEASURED_PT_LOAD + stack + 1;
        assert_eq!(demand, 207, "tip demand must be 207");
        assert!(
            base + demand <= limit && limit <= FENCE,
            "armed span {base}..{limit} cannot stage demand {demand} inside fence {FENCE}"
        );
        // The heal is integrator-owned: this lane authored
        // zero init/src bytes.
        let base_sha = merge_base();
        assert!(
            diff_names(&base_sha, &["init"]).is_empty(),
            "corr lane authored init bytes"
        );
    }

    // === F-W25QC-REV-2 (major): w25qc_nextdqblk is the flat
    //        uapi if_nextdqblk shape -- the lane's own heal

    /// Re-derived: the door header's `w25qc_nextdqblk`
    /// declares the uapi `if_nextdqblk` member run verbatim
    /// -- eight `unsigned long long` dqblk fields then
    /// `unsigned int dqb_valid;` then `unsigned int dqb_id;`
    /// -- so `dqb_valid` sits at offset 64 and `dqb_id` at
    /// offset 68 inside the kernel's 72-byte write, and no
    /// nested `b` member remains. The layout arithmetic is
    /// re-computed from the decl (8-aligned u64s, 4-byte
    /// u32s), the member list is diffed field-for-field
    /// against this box's installed uapi header
    /// (`/usr/include/linux/quota.h`'s `if_nextdqblk`), a
    /// compile-time probe asserts the real offsets, and the
    /// persona's gnx consumer still reads `ndq.dqb_id` after
    /// pre-zeroing the whole struct.
    #[test]
    fn corr_rev2_nextdqblk_flat_uapi_layout() {
        let uart = read_anchor(UART_H);
        // The defect pin's own FIXED needle: `dqb_valid;`
        // immediately followed by `unsigned int dqb_id`.
        let has_flat = uart.match_indices("dqb_valid;").any(|(i, _)| {
            let tail = &uart[i + "dqb_valid;".len()..i + "dqb_valid;".len() + 60];
            tail.trim_start().starts_with("unsigned int dqb_id")
                || tail.trim_start().starts_with("__u32 dqb_id")
        });
        assert!(
            has_flat,
            "w25qc_nextdqblk lacks the flat dqb_valid/dqb_id tail"
        );
        assert!(
            !uart.contains("struct w25qc_dqblk b;"),
            "the nested `b` member still places dqb_id at offset 72"
        );
        // The decl's member run: 8 x u64 + 2 x u32, names in
        // uapi order.
        let decl = uart_struct(&uart, "w25qc_nextdqblk");
        let members = c_members(decl);
        let names: Vec<&str> = members.iter().map(|(_, n)| n.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "dqb_bhardlimit",
                "dqb_bsoftlimit",
                "dqb_curspace",
                "dqb_ihardlimit",
                "dqb_isoftlimit",
                "dqb_curinodes",
                "dqb_btime",
                "dqb_itime",
                "dqb_valid",
                "dqb_id",
            ],
            "w25qc_nextdqblk member run drifted off the uapi shape"
        );
        // The layout arithmetic re-derived from the decl:
        // u64 slots at 0..64, u32 dqb_valid at 64, u32
        // dqb_id at 68, size 72 (8-aligned tail).
        let mut off = 0u64;
        let mut align = 1u64;
        for (ty, _) in &members {
            let (a, sz) = match ty.as_str() {
                "unsigned long long" | "__u64" => (8u64, 8u64),
                "unsigned int" | "__u32" => (4u64, 4u64),
                other => panic!("unexpected member type {other}"),
            };
            align = align.max(a);
            off = off.div_ceil(a) * a + sz;
        }
        let size = off.div_ceil(align) * align;
        assert_eq!(size, 72, "w25qc_nextdqblk must be 72 bytes");
        // Parity against the installed uapi header: identical
        // member names in order for if_nextdqblk.
        let uapi = std::fs::read_to_string(UAPI_QUOTA_H).expect("uapi quota.h readable");
        let uapi_decl = uart_struct(&uapi, "if_nextdqblk");
        let uapi_names: Vec<String> = c_members(uapi_decl)
            .iter()
            .map(|(_, n)| n.clone())
            .collect();
        let flat_names: Vec<String> = members.iter().map(|(_, n)| n.clone()).collect();
        assert_eq!(
            flat_names, uapi_names,
            "w25qc_nextdqblk must mirror if_nextdqblk field-for-field"
        );
        // The compile-time probe: the committed decl's real
        // offsets vs the real uapi struct.
        let probe = format!(
            "#include <stddef.h>\n#include <stdio.h>\n#include <linux/quota.h>\n{decl}\n\
             int main(void) {{\n\
             \x20   if (sizeof(struct w25qc_nextdqblk) != sizeof(struct if_nextdqblk)) return 1;\n\
             \x20   if (sizeof(struct w25qc_nextdqblk) != 72) return 2;\n\
             \x20   if (offsetof(struct w25qc_nextdqblk, dqb_valid) != offsetof(struct if_nextdqblk, dqb_valid)) return 3;\n\
             \x20   if (offsetof(struct w25qc_nextdqblk, dqb_id) != offsetof(struct if_nextdqblk, dqb_id)) return 4;\n\
             \x20   if (offsetof(struct w25qc_nextdqblk, dqb_id) != 68) return 5;\n\
             \x20   puts(\"72/64/68 parity\");\n\
             \x20   return 0;\n\
             }}\n"
        );
        let dir = std::env::temp_dir();
        let src = dir.join(format!("w25qc_layout_{}.c", std::process::id()));
        let bin = dir.join(format!("w25qc_layout_{}", std::process::id()));
        std::fs::write(&src, probe).expect("probe writes");
        let cc = Command::new("gcc")
            .args(["-o"])
            .arg(&bin)
            .arg(&src)
            .output()
            .expect("gcc runs");
        assert!(cc.status.success(), "layout probe failed to compile");
        let run = Command::new(&bin).output().expect("probe runs");
        assert!(
            run.status.success(),
            "layout probe asserts: {:?}",
            String::from_utf8_lossy(&run.stdout)
        );
        // The gnx consumer: init.c still reads `ndq.dqb_id`
        // (now offset 68, inside the kernel's 72-byte write)
        // and pre-zeroes the whole struct before the call.
        let init = read_anchor(INIT_C);
        assert!(init.contains("static struct w25qc_nextdqblk ndq;"));
        assert!(init.contains("v_gnx = (r == 0 && ndq.dqb_id == 0)"));
        assert!(init.contains("sizeof ndq / 4"));
    }

    // === F-W25QC-REV-3 (nit): the stale 16-page provision
    //        prose is gone -- integrator-healed at merge,
    //        verified at tip

    /// Re-derived AT TIP: `r_corr_w22_blk_persist.rs` no
    /// longer carries either flagged string -- neither the
    /// `16 * 4096` literal the pin doc named nor the
    /// "leg lost the 16-page budget" panic -- while the
    /// integrator's ext-cfgspace re-aim provenance on the
    /// live 18-page provision survives.
    #[test]
    fn corr_rev3_stale_16page_prose_healed() {
        let pin = read_anchor(CORR_W22_PIN);
        assert!(
            !pin.contains("16 * 4096` literal"),
            "pin doc still names the 16 * 4096 literal"
        );
        assert!(
            !pin.contains("leg lost the 16-page budget"),
            "panic message still reads 16-page budget"
        );
        assert!(
            pin.contains("Re-aim (integrator, ext-cfgspace union)"),
            "the integrator re-aim provenance must survive"
        );
        // This lane authored zero bytes on that frozen pin.
        let base_sha = merge_base();
        assert!(
            diff_names(&base_sha, &[CORR_W22_PIN]).is_empty(),
            "corr lane edited r_corr_w22_blk_persist.rs"
        );
    }

    // === The defect pins + finding ids are intact

    /// The three `defect_F_w25qc_revN_*` pin names exist
    /// verbatim in the review pin file with their FIXED
    /// asserts unedited, the three finding ids exist in the
    /// review doc, and the append-only corrective addendum
    /// marks every finding CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_F_w25qc_rev1_stage_span_demand",
            "defect_F_w25qc_rev2_nextdqblk_layout",
            "defect_F_w25qc_rev3_stale_16page_prose",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        // The defect_* assertions themselves were never
        // edited -- the FIXED asserts remain verbatim.
        for fixed in [
            "const MEASURED_PT_LOAD: u64 = 188;",
            "base + (MEASURED_PT_LOAD + stack + 1) <= limit && limit <= FENCE",
            "uart.match_indices(\"dqb_valid;\")",
            "!uart.contains(\"struct w25qc_dqblk b;\")",
            "!pin.contains(\"16 * 4096` literal\")",
            "!pin.contains(\"leg lost the 16-page budget\")",
        ] {
            assert!(rev.contains(fixed), "FIXED assert edited: {fixed}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in ["F-W25QC-REV-1", "F-W25QC-REV-2", "F-W25QC-REV-3"] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-quotactl)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            3,
            "the addendum must close exactly the three findings"
        );
    }

    // === Scope guard: only the declared surfaces

    /// The lane delta over `origin/wave1/integration` is
    /// exactly the declared set: zero kernel/src/shared/
    /// libveridian/pm/vmm_smoke/init bytes; the `tools`
    /// delta is exactly the sanctioned uart.h struct flatten
    /// (its diff's every changed line stays inside the
    /// `struct w25qc_nextdqblk` decl); TRACKER touches only
    /// the w25-quotactl rows; the review doc is append-only.
    #[test]
    fn corr_scope_declared_surfaces() {
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        assert_eq!(
            base, MERGE_BASE,
            "merge-base drifted off the lane's pinned base sha"
        );
        let window = format!("{BASE_SHA}..{MERGE_SHA}");
        let base = window.as_str();
        for scope in [
            "kernel/src",
            "shared",
            "libveridian",
            "pm",
            "vmm_smoke",
            "init",
        ] {
            let names = diff_names(&base, &[scope]);
            assert!(
                names.is_empty(),
                "corr lane authored bytes in {scope}: {names:?}"
            );
        }
        assert_eq!(
            diff_names(&base, &["tools"]),
            vec![UART_H.to_string()],
            "tools delta must be exactly the sanctioned uart.h flatten"
        );
        // The full delta is the declared record surface +
        // this pin + the lane's own evidence dir, nothing
        // else.
        let declared = [
            GITIGNORE, TRACKER, CORR_DOC, REVIEW_DOC, SIDECAR, LIB_RS, SELF_RS, UART_H,
        ];
        for f in diff_names(&base, &[]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-quotactl/"),
                "undeclared file in the lane delta: {f}"
            );
        }
        // The uart.h diff is the one struct flatten: the
        // removed payload is the nested member line, the
        // added payload is the flat member run -- nothing
        // outside the `struct w25qc_nextdqblk` block.
        let uart_diff = diff_text(&base, UART_H);
        let removed = diff_payload(&uart_diff, '-');
        assert_eq!(
            removed,
            vec!["    struct w25qc_dqblk b;",],
            "uart.h heal must remove exactly the nested member"
        );
        let added = diff_payload(&uart_diff, '+');
        assert_eq!(
            added
                .iter()
                .filter(|l| l.trim_start().starts_with("unsigned "))
                .count(),
            9,
            "the flat decl adds 8 u64 + dqb_valid (dqb_id is unchanged context)"
        );
        assert!(
            added.iter().all(|l| {
                let t = l.trim();
                t == "struct w25qc_nextdqblk {"
                    || t == "};"
                    || t.starts_with("unsigned long long dqb_")
                    || t.starts_with("unsigned int dqb_")
            }),
            "uart.h heal added bytes outside the flat decl"
        );
        // TRACKER touched only the w25-quotactl rows.
        let tr_diff = diff_text(&base, TRACKER);
        for sign in ['+', '-'] {
            for line in diff_payload(&tr_diff, sign) {
                assert!(
                    line.starts_with("| corr-w25-quotactl"),
                    "TRACKER delta outside the corr row: {line}"
                );
            }
        }
        // The review doc is append-only.
        let rv_diff = diff_text(&base, REVIEW_DOC);
        assert!(
            diff_payload(&rv_diff, '-').is_empty(),
            "review doc is not append-only"
        );
        // And the frozen pin files were never edited.
        assert!(
            diff_names(&base, &["kernel/tests/r01a-host/src"])
                .iter()
                .all(|f| f == SELF_RS || f == LIB_RS),
            "corr lane edited a pin file other than its own"
        );
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + sorted ROWS + END decl, corr doc,
    /// sidecar, review addendum marker, US-ASCII authored
    /// files + authored lines, and the `.gitignore`
    /// negations for the lane's gate/suite logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-quotactl |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-quotactl |"));
        assert!(
            tracker_row(&ledger, "corr-w25-quotactl").is_ascii(),
            "the corr ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_quotactl;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_quotactl;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_quotactl\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-quotactl |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25QC-REV-1", "F-W25QC-REV-2", "F-W25QC-REV-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // US-ASCII: every wholly-authored file is ASCII, and
        // every authored *line* the lane adds to a shared
        // file is ASCII.
        for path in [SELF_RS, CORR_DOC, SIDECAR, UART_H] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let window = format!("{BASE_SHA}..{MERGE_SHA}");
        let base = window.as_str();
        for path in [TRACKER, LIB_RS, GITIGNORE, REVIEW_DOC] {
            for line in diff_payload(&diff_text(&base, path), '+') {
                assert!(line.is_ascii(), "non-ASCII authored line in {path}");
            }
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired suite + gate logs land under
        // kernel/logs/corr-w25-quotactl/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-quotactl/**/*.log",
            "!kernel/logs/corr-w25-quotactl/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        let _ = repo_root();
    }
}
