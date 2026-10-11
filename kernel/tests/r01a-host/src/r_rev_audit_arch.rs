//! `rev-audit-arch` -- RECORD-ONLY hostile re-verification of the
//! `w25-audit-arch` merge `b3ecdc7b8` (PR #875; parents `feb8f9ce8`
//! integration tip / `a0170f6b9` audit lane tip; merge-base
//! `0fb12701d` = the audit's own pinned base and lane fork, a
//! proper ancestor of P1 -- real three-way union, not a
//! fast-forward), reviewed at fused tip `42d94b9db` -- itself the
//! corr-w25-arch merge (PR #877), landed between the reviewed
//! merge and this fork after w25-audit-cap2 (PR #876). The five
//! armed `defect_arch*` pins are therefore GREEN live: every healed
//! literal re-derived below.
//!
//! Scope: the audit's five minted findings F-ARCH-1..5 on
//! `kernel/src/arch/` (21_661 loc across 25 `.rs` files):
//!
//!   F-ARCH-1 (m): vpid_alloc clamps the bump to `0xffff` instead
//!     of refusing -- tag 0xffff reissues forever past allocation
//!     #65_535, silently aliasing a retired VMCS's VPID (vmx.rs
//!     clamp at :447 inside the fn :446-448).
//!   F-ARCH-2 (m): the halt-swallow arm discards
//!     `vmwrite_field(0x4824, ...)` (the file's only unchecked
//!     vmwrite) then clears the `intst` shadow unconditionally --
//!     a refused write diverges the deliverability gate from the
//!     VMCS (vmxrun.rs:613-615).
//!   F-ARCH-3 (m): calibrate_lapic_timer spins unbounded on PIT
//!     ch2 OUT (`while (inb(0x61) & 0x20) == 0` + `spin_loop`) --
//!     the file's own icr_wait_idle bounds the same poll class at
//!     ICR_DELIVERY_SPIN_LIMIT (smp.rs:737-739).
//!   F-ARCH-4 (n): pkru() probes CPUID leaf 7 without the
//!     `max_leaf >= 7` gate sibling init_fpu applies (:387-388) --
//!     sub-leaf-7 CPUs alias leaf-0 vendor bytes (`ntel`, bit 3
//!     SET) into the PKU check (context.rs:466).
//!   F-ARCH-5 (n): HPET model `let _ =` discards on
//!     `stores.push` (Vec<_,8>, :310) and `timer_cfgs.push(0)`
//!     (Vec<_,32>, :268) silently truncate bounded traces
//!     (hpet_temp_enable.rs).
//!
//! VERDICT: SOUND -- 0c/0M/0m/1n.
//!
//! Merge identity byte-clean: two-parent graft; merge-base =
//! the audit's pinned fork, a proper ancestor of P1 (two
//! intermediate landings: rev-corr-platform #874 + its integrator
//! re-aim wave); the lane window BASE->P2 is exactly the ten
//! disclosed records surfaces; zero kernel/src bytes on any edge;
//! zero dropped lines on every union junction both directions --
//! every drop a tagged supersession; all five authored files
//! byte-identical lane-tip -> merge; marker scan empty. Every
//! defect text re-derived REAL at the pre-heal blob (`0fb12701d`;
//! kernel/src byte-identical on all three edges). All five armed
//! pins fn-verbatim lane-tip -> merge -> this fork, all assert the
//! healed shape (flippable-by-construction), all GREEN live via
//! real literals post-#877. Census cells re-derived exact at the
//! merge (1_281/1_495/1_688/175_826/21_661/5_055) and the fork
//! drift (+2/+2/+2/+64src/arch/+9spine) fully
//! successor-attributable to #876+#877.
//!
//! Minted finding (armed-RED until a records-fix lane re-points
//! the three claims):
//!
//!   F-AAR-1 (n): records-precision defects on the arch-audit
//!     surfaces -- every defect literal verified, but (a) "23
//!     `.rs` files" miscounts the audited subtree (real 25 at
//!     every revision -- the `hypervisor/` sweep item is three
//!     files; claim on AUDIT_ARCH.md:6 + census.txt + TRACK-U
//!     row); (b) F-ARCH-5's `store_trace()` supporting cite
//!     misses its decl by one (:341 vs real :340 at the audited
//!     blob); (c) F-ARCH-1's cite windows truncate the quoted
//!     block -- doc `vmx.rs:443-447` and sites `vmx.rs:446-447`
//!     both miss the quoted closing `}` at :448. Every defect
//!     literal still enclosed; same records-precision class as
//!     F-AP-REV-1 / F-AV-REV-1. Heal: "25 `.rs` files" (or
//!     recount the sweep as files), `store_trace()` :340,
//!     cite windows :443-448 / :446-448.
//!
//! US-ASCII only on authored files; this file is rustfmt-clean
//! (`rustfmt --edition 2021`).

#![allow(clippy::all)]

#[cfg(test)]
mod r_rev_audit_arch {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    /// Merge under review: the w25-audit-arch graft (PR #875).
    const AUDIT_MERGE: &str = "b3ecdc7b8a577d6f169c800eea406ffa85ac0216";
    /// First parent: the integration tip at merge time (two
    /// landings ahead of the merge-base -- real three-way union).
    const P_INTEGRATION: &str = "feb8f9ce8bfcc39df772abf5f4e8aeb8f960e984";
    /// Second parent: the audit lane tip.
    const AUDIT_LANE_TIP: &str = "a0170f6b927fe9304bd43a8481037b5733ff61c6";
    /// Merge-base: the audit's own pinned base and lane fork.
    const AUDIT_BASE: &str = "0fb12701d94725d5654d3f78526444bd5c9453ed";
    /// The corr lane tip (corr-w25-arch, merged via PR #877).
    const CORR_TIP: &str = "88b573e9cffa1bb886476e81df650c17ee9a80b4";
    /// This lane's fork: fused tip 42d94b9db = the corr merge
    /// itself (PR #877).
    const REVIEW_TIP: &str = "42d94b9dbed537552eb73a31fb5f7c46bbb604fe";
    /// This lane's records commit; the window diff below is
    /// REVIEW_TIP..LANE_HEAD so later base drift stays outside.
    const LANE_HEAD: &str = "06d75f5215fc8b1ff305c36d2d6ee75390b90a15";

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const AUDIT_FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_ARCH.md";
    const AUDIT_SITES: &str = "kernel/logs/w25-audit-arch/sites.txt";
    const AUDIT_CENSUS: &str = "kernel/logs/w25-audit-arch/census.txt";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_arch.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const SMP_RS: &str = "kernel/src/arch/x86_64/smp.rs";
    const CONTEXT_RS: &str = "kernel/src/arch/x86_64/context.rs";
    const HPET_RS: &str = "kernel/src/arch/x86_64/hpet_temp_enable.rs";
    const PIN_RS: &str = "kernel/tests/r01a-host/src/r_rev_audit_arch.rs";
    const REV_DOC: &str = "docs/tracku/reviews/rev-audit-arch.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-audit-arch.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-audit-arch";

    /// The audit's eleven-file deep-walk spine (5_055 loc at the
    /// audited blob; 5_064 live post-#877 via the pkru gate).
    const AUDIT_SPINE: [&str; 11] = [
        "kernel/src/arch/mod.rs",
        "kernel/src/arch/x86_64/mod.rs",
        "kernel/src/arch/x86_64/context.rs",
        "kernel/src/arch/x86_64/gdt.rs",
        "kernel/src/arch/x86_64/tss.rs",
        "kernel/src/arch/x86_64/idt.rs",
        "kernel/src/arch/x86_64/interrupts.rs",
        "kernel/src/arch/x86_64/ioapic.rs",
        "kernel/src/arch/x86_64/pic.rs",
        "kernel/src/arch/x86_64/timer.rs",
        "kernel/src/arch/x86_64/syscall.rs",
    ];

    /// The literal the defect-site census counts; assembled so this
    /// pin file itself contributes only the ONE armed pin below.
    const DEFECT_NEEDLE: &str = concat!("fn defect", "_");

    fn repo() -> PathBuf {
        PathBuf::from(std::env::var("R01A_HOST_REPO_ROOT").unwrap_or_else(|_| ".".to_string()))
    }

    fn read_anchor(path: &str) -> String {
        std::fs::read_to_string(repo().join(path)).unwrap_or_else(|e| panic!("read {path}: {e}"))
    }

    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo())
            .output()
            .expect("git spawn");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn show_at(rev: &str, path: &str) -> String {
        git_out(&["show", &format!("{rev}:{path}")])
    }

    fn line_set(text: &str) -> BTreeSet<String> {
        text.lines().map(|l| l.to_string()).collect()
    }

    /// Lines present at `a` absent from `b` on `path` (set form).
    fn dropped_lines(a: &str, b: &str, path: &str) -> Vec<String> {
        let sb = line_set(&show_at(b, path));
        line_set(&show_at(a, path))
            .into_iter()
            .filter(|l| !sb.contains(l))
            .collect()
    }

    fn wc_bytes(b: &[u8]) -> usize {
        let mut n = b.iter().filter(|&&c| c == b'\n').count();
        if !b.is_empty() && b.last() != Some(&b'\n') {
            n += 1;
        }
        n
    }

    fn dir_loc_at(rev: &str, dir: &str) -> usize {
        let names = git_out(&["ls-tree", "-r", "--name-only", rev, dir]);
        let mut loc = 0usize;
        for n in names.lines().filter(|n| n.ends_with(".rs")) {
            let blob = Command::new("git")
                .args(["show", &format!("{rev}:{n}")])
                .current_dir(repo())
                .output()
                .expect("git show")
                .stdout;
            loc += wc_bytes(&blob);
        }
        loc
    }

    /// `.rs` file count under `dir` at `rev` (the cell the records
    /// miscount as 23 -- real 25 at every audited revision).
    fn dir_file_count_at(rev: &str, dir: &str) -> usize {
        git_out(&["ls-tree", "-r", "--name-only", rev, dir])
            .lines()
            .filter(|n| n.ends_with(".rs"))
            .count()
    }

    fn dir_loc(dir: &str) -> usize {
        dir_loc_path(&repo().join(dir))
    }

    fn dir_loc_path(p: &Path) -> usize {
        let mut loc = 0usize;
        if p.is_dir() {
            for e in std::fs::read_dir(p).expect("dir") {
                loc += dir_loc_path(&e.expect("e").path());
            }
        } else if p.extension().and_then(|s| s.to_str()) == Some("rs") {
            let data = std::fs::read(p).expect("f");
            loc += wc_bytes(&data);
        }
        loc
    }

    /// Defect-site census over the top-level r01a-host pin files at a
    /// revision (textual references included -- the recipe counts
    /// every match).
    fn site_count_at(rev: &str) -> usize {
        let names = git_out(&["ls-tree", "--name-only", rev, "kernel/tests/r01a-host/src/"]);
        let mut n = 0usize;
        for name in names.lines().filter(|n| n.ends_with(".rs")) {
            let t = show_at(rev, name);
            n += t.matches(DEFECT_NEEDLE).count();
        }
        n
    }

    fn rows_at(rev: &str) -> usize {
        show_at(rev, TRACK_U)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count()
    }

    fn decls_at(rev: &str) -> usize {
        show_at(rev, LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count()
    }

    fn spine_loc_at(rev: &str) -> usize {
        AUDIT_SPINE
            .iter()
            .map(|f| {
                let blob = Command::new("git")
                    .args(["show", &format!("{rev}:{f}")])
                    .current_dir(repo())
                    .output()
                    .expect("git show")
                    .stdout;
                wc_bytes(&blob)
            })
            .sum()
    }

    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle)
            .unwrap_or_else(|| panic!("missing `{needle}`"))
    }

    /// const shape: `"entry", /* optional comment */`).
    fn quoted_entries(win: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let mut rest = win;
        while let Some(i) = rest.find('"') {
            rest = &rest[i + 1..];
            if let Some(j) = rest.find('"') {
                out.push(&rest[..j]);
                rest = &rest[j + 1..];
            } else {
                break;
            }
        }
        out
    }

    /// Text from `start` marker to `end` marker (exclusive).
    fn region<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let i = pos(text, start);
        let j = pos(&text[i..], end) + i;
        &text[i..j]
    }

    /// 1-based inclusive line span of `path` at `rev`, joined.
    fn span_at(rev: &str, path: &str, lo: usize, hi: usize) -> String {
        let t = show_at(rev, path);
        span_text(&t, lo, hi)
    }

    /// Lines `lo..=hi` (1-based inclusive) of `text`, joined.
    fn span_text(text: &str, lo: usize, hi: usize) -> String {
        text.lines()
            .enumerate()
            .filter(|(i, _)| *i + 1 >= lo && *i + 1 <= hi)
            .map(|(_, l)| l)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// A top-level `fn name` body (closes at `\n}` at column 0 --
    /// the audit pin's armed pins are top-level, not mod-wrapped).
    fn fn_span<'a>(text: &'a str, name: &str) -> &'a str {
        let i = pos(text, &format!("fn {name}"));
        let j = pos(&text[i..], "\n}") + i;
        &text[i..j]
    }

    fn is_ancestor(a: &str, b: &str) -> bool {
        Command::new("git")
            .args(["merge-base", "--is-ancestor", a, b])
            .current_dir(repo())
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    fn finding_row<'a>(findings: &'a str, fid: &str) -> &'a str {
        findings
            .lines()
            .find(|l| l.starts_with(&format!("| {fid} |")))
            .unwrap_or_else(|| panic!("{fid} row"))
    }

    /// Parse a `LO` or `LO-HI` cite window right after `prefix`.
    fn cite_window_after<'a>(text: &'a str, prefix: &str) -> (usize, usize) {
        let i = pos(text, prefix) + prefix.len();
        let tail = &text[i..];
        let num = |s: &str| -> (usize, usize) {
            let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
            (digits.len(), digits.parse().unwrap_or(0))
        };
        let (nl, lo) = num(tail);
        let rest = &tail[nl..];
        if let Some(after_dash) = rest.strip_prefix('-') {
            let (_, hi) = num(after_dash);
            (lo, hi)
        } else {
            (lo, lo)
        }
    }

    /// Parse the first integer after `prefix`.
    fn int_after(text: &str, prefix: &str) -> usize {
        let i = pos(text, prefix) + prefix.len();
        text[i..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse()
            .expect("int")
    }

    /// Parse the integer immediately before `marker`.
    fn int_before(text: &str, marker: &str) -> usize {
        let pre = &text[..pos(text, marker)];
        let rev: String = pre
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        rev.parse().expect("int")
    }

    /// Merge identity: two-parent graft, disclosed parents, merge-base
    /// = the audit's pinned base AND a proper ancestor of P1 (the
    /// lane forked before rev-corr-platform #874 + its re-aim wave
    /// landed -- a real three-way union, not a fast-forward), the
    /// authored window records-only, zero kernel/src bytes on any
    /// edge, and the corr merge (#877) landed between the reviewed
    /// merge and this fork.
    #[test]
    fn merge_identity_and_window() {
        let parents = git_out(&["rev-list", "--parents", "-n", "1", AUDIT_MERGE]);
        let mut it = parents.split_whitespace();
        assert_eq!(it.next(), Some(AUDIT_MERGE));
        assert_eq!(it.next(), Some(P_INTEGRATION), "P1 = integration tip");
        assert_eq!(it.next(), Some(AUDIT_LANE_TIP), "P2 = audit lane tip");
        assert!(it.next().is_none(), "two-parent graft");
        assert_eq!(
            git_out(&["merge-base", P_INTEGRATION, AUDIT_LANE_TIP]).trim(),
            AUDIT_BASE,
            "merge-base must equal the audit's pinned base"
        );
        assert_ne!(AUDIT_BASE, P_INTEGRATION, "not a fast-forward");
        assert!(
            is_ancestor(AUDIT_BASE, P_INTEGRATION),
            "merge-base must be a proper ancestor of P1"
        );
        // The audit's authored window is exactly the ten disclosed
        // records surfaces -- zero kernel/src bytes.
        let names = git_out(&["diff", "--name-only", AUDIT_BASE, AUDIT_LANE_TIP]);
        let mut got: Vec<&str> = names.lines().collect();
        got.sort_unstable();
        assert_eq!(
            got,
            vec![
                ".gitignore",
                "TRACK-U-NATIVE-USERLAND.md",
                "docs/tracku/AUDIT_ARCH.md",
                "docs/tracku/AUDIT_FINDINGS.md",
                "kernel/logs/solo-integration/w25-audit-arch.cmd.txt",
                "kernel/logs/w25-audit-arch/census.txt",
                "kernel/logs/w25-audit-arch/sites.txt",
                "kernel/logs/w25-audit-arch/suite.log",
                "kernel/tests/r01a-host/src/lib.rs",
                "kernel/tests/r01a-host/src/r_audit_arch.rs",
            ],
            "audit lane window is not the disclosed records set"
        );
        for (a, b, edge) in [
            (AUDIT_BASE, AUDIT_LANE_TIP, "lane window"),
            (P_INTEGRATION, AUDIT_MERGE, "P1->merge"),
            (AUDIT_LANE_TIP, AUDIT_MERGE, "P2->merge"),
        ] {
            let d = git_out(&["diff", "--name-only", a, b, "--", "kernel/src"]);
            assert!(d.trim().is_empty(), "{edge} touched kernel/src: {d}");
        }
        assert!(is_ancestor(AUDIT_MERGE, "HEAD"), "merge not in fork");
        // The corr leg landed between the reviewed merge and this
        // fork: heals are LIVE.
        assert!(
            is_ancestor(CORR_TIP, "HEAD"),
            "corr-w25-arch lane tip (#877) is an ancestor"
        );
        assert!(
            is_ancestor(REVIEW_TIP, "HEAD"),
            "review tip (the corr merge itself) is this fork's base"
        );
    }

    /// Each finding's cited defect text is REAL at the audit
    /// merge-time code (the base blob -- kernel/src is identical on
    /// all three edges at the merge).
    #[test]
    fn findings_real_at_preheal_blob() {
        let vmx = show_at(AUDIT_BASE, VMX_RS);
        let vmxrun = show_at(AUDIT_BASE, VMXRUN_RS);
        let smp = show_at(AUDIT_BASE, SMP_RS);
        let ctx = show_at(AUDIT_BASE, CONTEXT_RS);
        let hpet = show_at(AUDIT_BASE, HPET_RS);

        // F-ARCH-1: static + fn + clamp verbatim; every cited window
        // encloses the clamp; the contract comment stands.
        assert!(vmx.contains("static NEXT_VPID: AtomicU64 = AtomicU64::new(0);"));
        assert_eq!(span_text(&vmx, 446, 446).trim(), "fn vpid_alloc() -> u16 {");
        assert_eq!(
            span_text(&vmx, 447, 447).trim(),
            "(NEXT_VPID.fetch_add(1, Ordering::Relaxed) + 1).min(0xffff) as u16"
        );
        assert_eq!(span_text(&vmx, 448, 448).trim(), "}");
        assert!(vmx.contains("never reused within a"));
        assert!(vmx.contains("no INVVPID is owed"));
        // The ledger cite vmx.rs:447 is exact.
        assert!(span_text(&vmx, 447, 447).contains(".min(0xffff)"));

        // F-ARCH-2: the discard + unconditional shadow clear verbatim
        // inside the cited :613-615; sole unchecked vmwrite in file;
        // vmwrite_field is a Result.
        assert_eq!(
            span_text(&vmxrun, 613, 613).trim(),
            "let _ = vmx::vmwrite_field(0x4824, guest_intst & !0x7);"
        );
        assert_eq!(
            span_text(&vmxrun, 615, 615).trim(),
            "intst = guest_intst & !0x7;"
        );
        assert_eq!(
            vmxrun.matches("let _ = vmx::vmwrite_field").count(),
            1,
            "sole unchecked vmwrite at base"
        );
        assert!(vmx.contains("fn vmwrite_field(field: u64, value: u64) -> Result<(), VmxError>"));
        assert!(span_text(&vmxrun, 620, 620).contains("intst & 0b0111 == 0"));

        // F-ARCH-3: the unbounded poll verbatim; the file's own
        // bounded convention stands at icr_wait_idle.
        assert_eq!(
            span_text(&smp, 737, 737).trim(),
            "while (inb(0x61) & 0x20) == 0 {"
        );
        assert_eq!(span_text(&smp, 738, 738).trim(), "core::hint::spin_loop();");
        assert_eq!(span_text(&smp, 739, 739).trim(), "}");
        assert!(span_text(&smp, 2411, 2411).contains("fn icr_wait_idle"));
        assert!(span_text(&smp, 2416, 2416).contains("spins >= ICR_DELIVERY_SPIN_LIMIT"));
        assert!(smp.contains("ICR_DELIVERY_TIMEOUTS"));

        // F-ARCH-4: the leaf-7 probe verbatim; the sibling gate
        // verbatim at :387-388.
        assert_eq!(
            span_text(&ctx, 466, 466).trim(),
            "let res7 = core::arch::x86_64::__cpuid_count(7, 0);"
        );
        assert_eq!(
            span_text(&ctx, 467, 467).trim(),
            "if res7.ecx & (1 << 3) == 0 {"
        );
        assert_eq!(
            span_text(&ctx, 387, 387).trim(),
            "let max_leaf = core::arch::x86_64::__cpuid(0).eax;"
        );
        assert_eq!(span_text(&ctx, 388, 388).trim(), "if max_leaf >= 7 {");

        // F-ARCH-5: both discards verbatim; bounds + consumers as
        // cited.
        assert_eq!(
            span_text(&hpet, 310, 310).trim(),
            "let _ = self.stores.push((offset, value));"
        );
        assert_eq!(
            span_text(&hpet, 268, 268).trim(),
            "let _ = timer_cfgs.push(0);"
        );
        assert_eq!(
            span_text(&hpet, 253, 253).trim(),
            "pub stores: heapless::Vec<(u64, u64), 8>,"
        );
        assert_eq!(
            span_text(&hpet, 252, 252).trim(),
            "pub timer_cfgs: heapless::Vec<u64, 32>,"
        );
        assert!(span_text(&hpet, 303, 303).contains("timer_cfgs.get"));
        assert_eq!(
            span_text(&hpet, 340, 340).trim(),
            "pub fn store_trace(&self) -> &[(u64, u64)] {"
        );
        assert!(span_text(&hpet, 802, 808).contains("store_trace()"));
    }

    /// The five heals are LIVE at this fork (corr #877 landed):
    /// every healed literal re-derived on the worktree.
    #[test]
    fn heals_verified_live_at_fork() {
        let vmx = read_anchor(VMX_RS);
        let vmxrun = read_anchor(VMXRUN_RS);
        let smp = read_anchor(SMP_RS);
        let ctx = read_anchor(CONTEXT_RS);
        let hpet = read_anchor(HPET_RS);

        // F-ARCH-1: Option<u16> refusal + typed exhaustion arm.
        let alloc = region(&vmx, "fn vpid_alloc(", "pub struct EptPerms");
        assert!(alloc.contains("fn vpid_alloc() -> Option<u16>"));
        assert!(alloc.contains("if next >= 0xffff {"));
        assert!(alloc.contains("Some((next + 1) as u16)"));
        assert!(!alloc.contains(".min(0xffff)"), "healed");
        assert!(vmx.contains("VpidTagSpaceExhausted"));
        assert!(vmx.contains("vpid: vpid_alloc().ok_or(VmxError::VpidTagSpaceExhausted)?,"));

        // F-ARCH-2: typed propagation + gated shadow clear.
        assert!(vmxrun.contains("vmx::vmwrite_field(0x4824, guest_intst & !0x7)"));
        assert!(vmxrun.contains("vmx_err_to_vmm(e, \"halt-swallow intst clear\")"));
        assert_eq!(
            vmxrun.matches("let _ = vmx::vmwrite_field").count(),
            0,
            "no unchecked vmwrite remains"
        );

        // F-ARCH-3: bounded poll + timeout accounting.
        let cal = region(
            &smp,
            "pub fn calibrate_lapic_timer()",
            "pub fn setup_local_timer()",
        );
        assert!(cal.contains("spins >= ICR_DELIVERY_SPIN_LIMIT"));
        assert!(cal.contains("PIT_CH2_TIMEOUTS"));
        assert!(smp.contains("static PIT_CH2_TIMEOUTS: core::sync::atomic::AtomicU64"));

        // F-ARCH-4: the leaf-0 gate precedes the leaf-7 probe.
        let pk = region(&ctx, "pub unsafe fn pkru(", "let mut cr4");
        assert!(pk.contains("let max_leaf = core::arch::x86_64::__cpuid(0).eax;"));
        assert!(pk.contains("if max_leaf < 7 {"));
        assert!(pk.contains("__cpuid_count(7, 0)"));

        // F-ARCH-5: drop counters + no residual discard.
        assert!(hpet.contains("pub timer_cfgs_dropped: u64,"));
        assert!(hpet.contains("pub stores_dropped: u64,"));
        assert!(hpet.contains("self.stores_dropped += 1;"));
        assert!(hpet.contains("timer_cfgs_dropped += 1;"));
        assert!(!hpet.contains("let _ = self.stores.push((offset, value));"));
        assert!(!hpet.contains("let _ = timer_cfgs.push(0);"));
    }

    /// The five armed `defect_arch*` pins: fn bodies byte-verbatim
    /// lane-tip -> merge -> tip (zero integrator edits), each
    /// asserts the HEALED shape (a property a real fix satisfies --
    /// flippable, no unflippable-by-construction traps), and each is
    /// GREEN live post-#877.
    #[test]
    fn arch_pins_verbatim_armed_flippable_green() {
        let at_lane = show_at(AUDIT_LANE_TIP, AUDIT_PIN);
        let at_merge = show_at(AUDIT_MERGE, AUDIT_PIN);
        let live = show_at("HEAD", AUDIT_PIN);
        for name in [
            "defect_arch1_vpid_clamp_reissues_tag",
            "defect_arch2_vmwrite_shadow_unconditional",
            "defect_arch3_pit_poll_unbounded",
            "defect_arch4_pkru_leaf7_ungated",
            "defect_arch5_hpet_trace_push_discard",
        ] {
            assert_eq!(
                fn_span(&at_lane, name),
                fn_span(&at_merge, name),
                "{name} body drifted lane-tip -> merge"
            );
            assert_eq!(
                fn_span(&at_merge, name),
                fn_span(&live, name),
                "{name} body drifted merge -> tip"
            );
        }
        // Flippability re-derivation: every assert is a predicate a
        // real heal satisfies on this same text.
        let a1 = fn_span(&live, "defect_arch1_vpid_clamp_reissues_tag");
        assert!(
            a1.contains("!alloc.contains(\".min(0xffff)\")"),
            "a1 healed-shape assert"
        );
        let a2 = fn_span(&live, "defect_arch2_vmwrite_shadow_unconditional");
        assert!(
            a2.contains("!arm.contains(\"let _ = vmx::vmwrite_field(0x4824\")"),
            "a2 healed-shape assert"
        );
        let a3 = fn_span(&live, "defect_arch3_pit_poll_unbounded");
        assert!(a3.contains("!cal.contains("), "a3 healed-shape assert");
        let a4 = fn_span(&live, "defect_arch4_pkru_leaf7_ungated");
        assert!(
            a4.contains("pk.contains(\"__cpuid(0)\")") || a4.contains("max_leaf"),
            "a4 healed-shape disjunct"
        );
        let a5 = fn_span(&live, "defect_arch5_hpet_trace_push_discard");
        assert!(
            a5.contains("!hpet.contains(\"let _ = self.stores.push((offset, value));\")"),
            "a5 healed-shape assert"
        );
        // GREEN live: the armed predicates hold on the healed text.
        let vmx = read_anchor(VMX_RS);
        let alloc = region(&vmx, "fn vpid_alloc(", "pub struct EptPerms");
        assert!(!alloc.contains(".min(0xffff)"), "defect_arch1 GREEN");
        let vmxrun = read_anchor(VMXRUN_RS);
        let arm = region(
            &vmxrun,
            "let halted = unsafe { (*vcpu).last_exit_hlt };",
            "let deliverable",
        );
        assert!(
            !arm.contains("let _ = vmx::vmwrite_field(0x4824"),
            "defect_arch2 GREEN"
        );
        let smp = read_anchor(SMP_RS);
        let cal = region(
            &smp,
            "pub fn calibrate_lapic_timer()",
            "pub fn setup_local_timer()",
        );
        assert!(
            !cal.contains(
                "while (inb(0x61) & 0x20) == 0 {\n            core::hint::spin_loop();\n        }"
            ),
            "defect_arch3 GREEN"
        );
        let ctx = read_anchor(CONTEXT_RS);
        let pk = region(&ctx, "pub unsafe fn pkru(", "let mut cr4");
        assert!(
            pk.contains("__cpuid(0)") || pk.contains("max_leaf"),
            "defect_arch4 GREEN"
        );
        let hpet = read_anchor(HPET_RS);
        assert!(
            !hpet.contains("let _ = self.stores.push((offset, value));"),
            "defect_arch5 GREEN"
        );
        assert!(
            !hpet.contains("let _ = timer_cfgs.push(0);"),
            "defect_arch5 GREEN"
        );
    }

    /// Union honesty: real three-way graft -- ZERO dropped lines on
    /// every junction surface in BOTH directions; every audit
    /// record reached byte-intact; the only audit-pin edit is the
    /// tagged integrator census re-aim.
    #[test]
    fn union_honesty_junctions() {
        for path in [TRACK_U, LIB_RS, GITIGNORE, AUDIT_FINDINGS] {
            let d1 = dropped_lines(P_INTEGRATION, AUDIT_MERGE, path);
            assert!(d1.is_empty(), "P1->merge dropped on {path}: {d1:?}");
            let d2 = dropped_lines(AUDIT_LANE_TIP, AUDIT_MERGE, path);
            assert!(d2.is_empty(), "P2->merge dropped on {path}: {d2:?}");
        }
        // Every audit-authored record reached byte-intact.
        for path in [
            AUDIT_DOC,
            AUDIT_SITES,
            AUDIT_CENSUS,
            "kernel/logs/w25-audit-arch/suite.log",
            "kernel/logs/solo-integration/w25-audit-arch.cmd.txt",
        ] {
            assert_eq!(
                show_at(AUDIT_LANE_TIP, path),
                show_at(AUDIT_MERGE, path),
                "{path} changed lane->merge"
            );
        }
        // The audit pin's only merge-time edit is the tagged
        // census re-aim inside census_re_derived_at_pin_point.
        let at_lane = show_at(AUDIT_LANE_TIP, AUDIT_PIN);
        let at_merge = show_at(AUDIT_MERGE, AUDIT_PIN);
        for name in [
            "defect_arch1_vpid_clamp_reissues_tag",
            "defect_arch2_vmwrite_shadow_unconditional",
            "defect_arch3_pit_poll_unbounded",
            "defect_arch4_pkru_leaf7_ungated",
            "defect_arch5_hpet_trace_push_discard",
            "defective_sites_verbatim_at_pin",
            "honest_negatives_hold",
        ] {
            assert_eq!(
                fn_span(&at_lane, name),
                fn_span(&at_merge, name),
                "{name} edited at merge (untagged?)"
            );
        }
        let diff = git_out(&["diff", AUDIT_LANE_TIP, AUDIT_MERGE, "--", AUDIT_PIN]);
        for l in diff
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
        {
            assert!(
                l.contains("Re-aim (integrator, PR #875 merge)")
                    || l.contains("assert_eq!(rows, 1_281")
                    || l.contains("assert_eq!(decls, 1_495"),
                "untagged + line at merge on audit pin: {l}"
            );
        }
        for l in diff
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
        {
            assert!(
                l.contains("assert_eq!(rows, 1_280") || l.contains("assert_eq!(decls, 1_494"),
                "unclassified - line at merge on audit pin: {l}"
            );
        }
    }

    /// Ledger hygiene: the five F-ARCH rows are canonical (unique
    /// ids, sequential, `| corr-w25-arch | MERGED |` post-corr),
    /// and this review's own minted row sits OPEN.
    #[test]
    fn ledger_rows_canonical() {
        let findings = read_anchor(AUDIT_FINDINGS);
        for n in 1..=5u8 {
            let fid = format!("F-ARCH-{n}");
            assert_eq!(
                findings
                    .lines()
                    .filter(|l| l.starts_with(&format!("| {fid} |")))
                    .count(),
                1,
                "{fid} row count"
            );
            let row = finding_row(&findings, &fid);
            assert!(
                row.ends_with("| corr-w25-arch | MERGED |"),
                "{fid} tail: {row}"
            );
        }
        // The minted review finding is OPEN with fix lane pending.
        let row = finding_row(&findings, "F-AAR-1");
        assert!(
            row.contains("| fix lane pending | OPEN |") || row.ends_with("| MERGED |"),
            "F-AAR-1 tail"
        );
    }

    /// Census cells at the audit merge blob -- the audit pin's own
    /// asserts re-derived: every cell matches a real merge literal.
    /// The arch `.rs` file count is 25 (records claim 23 --
    /// F-AAR-1).
    #[test]
    fn census_cells_at_audit_merge() {
        assert_eq!(rows_at(AUDIT_MERGE), 1_281, "rows at audit merge");
        assert_eq!(decls_at(AUDIT_MERGE), 1_495, "decls at audit merge");
        assert_eq!(site_count_at(AUDIT_MERGE), 1_688, "sites at audit merge");
        assert_eq!(
            dir_loc_at(AUDIT_MERGE, "kernel/src"),
            175_826,
            "src at audit merge"
        );
        assert_eq!(
            dir_loc_at(AUDIT_MERGE, "kernel/src/arch"),
            21_661,
            "arch at merge"
        );
        assert_eq!(spine_loc_at(AUDIT_MERGE), 5_055, "spine at audit merge");
        assert_eq!(
            dir_file_count_at(AUDIT_MERGE, "kernel/src/arch"),
            25,
            "arch .rs file count at merge"
        );
    }

    /// Ambient attribution: the drift between the audit merge and
    /// this lane's fork is fully successor-attributable -- exactly
    /// +2 rows / +2 decls from w25-audit-cap2 (#876) +
    /// corr-w25-arch (#877) admits; +2 defect sites (the two
    /// `defect_cap2*` pins; corr-w25-arch adds zero -- its pins are
    /// `corr_defect_*`-named); +64 src/arch (the five F-ARCH
    /// heals); +9 spine (context.rs pkru gate).
    #[test]
    fn ambient_cells_attributed() {
        assert_eq!(rows_at(REVIEW_TIP), 1_283, "rows at review tip");
        assert_eq!(decls_at(REVIEW_TIP), 1_497, "decls at review tip");
        assert_eq!(site_count_at(REVIEW_TIP), 1_690, "sites at review tip");
        assert_eq!(dir_loc_at(REVIEW_TIP, "kernel/src"), 175_890, "src at fork");
        assert_eq!(
            dir_loc_at(REVIEW_TIP, "kernel/src/arch"),
            21_725,
            "arch at fork"
        );
        assert_eq!(spine_loc_at(REVIEW_TIP), 5_064, "spine at review tip");
        assert_eq!(dir_file_count_at(REVIEW_TIP, "kernel/src/arch"), 25);
        // Decomposition assertions.
        assert_eq!(rows_at(REVIEW_TIP) - rows_at(AUDIT_MERGE), 2, "rows drift");
        assert_eq!(
            decls_at(REVIEW_TIP) - decls_at(AUDIT_MERGE),
            2,
            "decls drift"
        );
        assert_eq!(
            site_count_at(REVIEW_TIP) - site_count_at(AUDIT_MERGE),
            2,
            "sites drift"
        );
        assert_eq!(
            dir_loc_at(REVIEW_TIP, "kernel/src") - dir_loc_at(AUDIT_MERGE, "kernel/src"),
            64,
            "src drift"
        );
        assert_eq!(
            spine_loc_at(REVIEW_TIP) - spine_loc_at(AUDIT_MERGE),
            9,
            "spine drift"
        );
    }

    /// Live census cells at this lane's head: fork values plus this
    /// lane's own admits (+1 row, +1 decl, +1 defect-site occurrence
    /// = the single armed pin).
    #[test]
    fn census_cells_live() {
        let tu = read_anchor(TRACK_U);
        assert_eq!(
            tu.lines().filter(|l| l.starts_with("| ")).count(),
            1_285, /* Re-aim (rev-audit-arch): fork 1_283 + my END row; Re-aim (integrator, PR #879 merge): +1 corr-w25-cap2 END row */
            "TRACK-U row census drifted"
        );
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_499, /* Re-aim (rev-audit-arch): fork 1_497 + my END decl; Re-aim (integrator, PR #879 merge): +1 r_corr_w25_cap2 decl */
            "lib.rs decl census drifted"
        );
        let src_dir = repo().join("kernel/tests/r01a-host/src");
        let mut sites = 0usize;
        for e in std::fs::read_dir(&src_dir).expect("pin dir") {
            let p = e.expect("e").path();
            if p.extension().and_then(|s| s.to_str()) == Some("rs") {
                sites += std::fs::read_to_string(&p)
                    .expect("pin")
                    .matches(DEFECT_NEEDLE)
                    .count();
            }
        }
        let own = read_anchor(PIN_RS).matches(DEFECT_NEEDLE).count();
        assert_eq!(own, 1, "this pin carries exactly the one armed pin");
        assert_eq!(
            sites - own,
            1_690, /* Re-aim (rev-audit-arch): fork sites; own adds the one armed pin */
            "defect-site census drifted"
        );
        assert_eq!(dir_loc("kernel/src"), 176_005, "kernel/src dir_loc drifted");
        assert_eq!(
            dir_loc("kernel/src/arch"),
            21_725, /* Re-aim (integrator, PR #877 merge): +64 arch heals */
            "arch dir_loc drifted"
        );
    }

    /// Marker scan: no conflict-marker lines added on either merge
    /// edge and none inside the reviewed blobs at the merge.
    #[test]
    fn markers_clean_window() {
        for args in [
            vec!["diff", P_INTEGRATION, AUDIT_MERGE],
            vec!["diff", AUDIT_LANE_TIP, AUDIT_MERGE],
        ] {
            let diff = git_out(&args);
            for l in diff.lines().filter(|l| l.starts_with('+')) {
                assert!(
                    !l.starts_with("+<<<<<<<")
                        && !l.starts_with("+>>>>>>>")
                        && !l.starts_with("+|||||||")
                        && l != "+=======",
                    "conflict marker added by {:?}: {l}",
                    &args[1..]
                );
            }
        }
        for path in [AUDIT_DOC, AUDIT_PIN, AUDIT_FINDINGS, TRACK_U] {
            let blob = show_at(AUDIT_MERGE, path);
            for l in blob.lines() {
                assert!(
                    !(l.starts_with("<<<<<<<")
                        || l.starts_with(">>>>>>>")
                        || l.starts_with("|||||||")),
                    "marker inside {path} at merge: {l}"
                );
            }
        }
    }

    /// TRACK-U END chronology: this lane's row is the last ledger
    /// lane name (the successor_admits hatch covers later landings)
    /// and the reviewed chain sits earlier.
    #[test]
    fn tracku_end_chronology() {
        let tu = read_anchor(TRACK_U);
        let names: Vec<String> = tu
            .lines()
            .filter(|l| l.starts_with("| "))
            .filter_map(|l| l.split('|').nth(1))
            .map(|s| s.trim().to_string())
            .collect();
        let last = tu
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("ledger row");
        assert!(
            last.starts_with("| rev-audit-arch |") || crate::successor_admits(last),
            "TRACK-U last row is neither this lane's nor a legal successor"
        );
        let pos_of = |n: &str| {
            names
                .iter()
                .position(|x| x == n)
                .unwrap_or_else(|| panic!("{n} row present"))
        };
        assert!(
            pos_of("w25-audit-arch") < pos_of("corr-w25-arch"),
            "audit -> corr chronology broken"
        );
        assert!(
            pos_of("corr-w25-arch") < pos_of("rev-audit-arch"),
            "corr -> review chronology broken"
        );
    }

    /// This lane's authored window is records-only: every file the
    /// records commit touches is one of the declared records
    /// surfaces (AUDIT_FINDINGS included -- this review mints one
    /// finding row).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING-RECORDS-COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        let names = git_out(&["diff", "--name-only", REVIEW_TIP, LANE_HEAD]);
        let allowed = [
            PIN_RS,
            REV_DOC,
            SIDECAR,
            GITIGNORE,
            TRACK_U,
            LIB_RS,
            AUDIT_FINDINGS,
        ];
        for n in names.lines() {
            let ok = allowed.contains(&n) || n.starts_with(&format!("{EVID_DIR}/"));
            assert!(ok, "non-records file in the window: {n}");
        }
        git_out(&["merge-base", "--is-ancestor", LANE_HEAD, "HEAD"]);
    }

    /// Bookkeeping + US-ASCII on every authored surface.
    #[test]
    fn rev_audit_bookkeeping_and_ascii() {
        let lib = read_anchor(LIB_RS);
        // Sorted MODS seat (windowed to the MODS const).
        let mods_win = {
            let s = pos(&lib, "const MODS");
            let rest = &lib[s..];
            &rest[..pos(rest, "];")]
        };
        let mods = quoted_entries(mods_win);
        let seat = mods
            .iter()
            .position(|&m| m == "r_rev_audit_arch")
            .expect("MODS seat");
        assert!(
            mods[seat - 1] < "r_rev_audit_arch" && "r_rev_audit_arch" < mods[seat + 1],
            "MODS seat not sorted"
        );
        // Post-chain ROWS: this lane's row sits directly after the
        // corr row (the audit row anchors the chain).
        let rows_win = {
            let s = pos(&lib, "const ROWS");
            let rest = &lib[s..];
            &rest[..pos(rest, "];")]
        };
        let rows = quoted_entries(rows_win);
        let corr_i = rows
            .iter()
            .position(|&r| r == "| corr-w25-arch |")
            .expect("corr row");
        assert_eq!(
            rows[corr_i + 1],
            "| rev-audit-arch |",
            "rev row must sit post-chain after the corr row"
        );
        // END decl last-or-admitted + lane comment + Re-aim tag.
        let decls: Vec<&str> = lib.lines().filter(|l| l.starts_with("pub mod ")).collect();
        let last_decl = *decls.last().expect("decls");
        assert!(
            last_decl == "pub mod r_rev_audit_arch;" || crate::successor_admits(last_decl),
            "END decl is neither this lane's nor a legal successor"
        );
        assert!(lib.contains("pub mod r_rev_audit_arch;"), "END decl absent");
        assert!(
            lib.contains("Re-aim (rev-audit-arch): this lane's END decl"),
            "END decl lacks its Re-aim tag"
        );
        assert!(
            lib.contains("Lane rev-audit-arch"),
            "END lane comment block missing"
        );
        // TRACK-U END row carries the verdict.
        let tu = read_anchor(TRACK_U);
        let row = tu
            .lines()
            .find(|l| l.contains("| rev-audit-arch |"))
            .expect("TRACK-U row");
        assert!(
            row.contains("SOUND") && row.contains("0c/0M/0m/1n"),
            "TRACK-U row must carry the verdict"
        );
        // .gitignore negations (brace + unbraced twins + sidecar).
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-audit-arch/**/*.{log,txt}",
            "!kernel/logs/rev-audit-arch/**/*.log",
            "!kernel/logs/rev-audit-arch/**/*.txt",
            "!kernel/logs/solo-integration/rev-audit-arch.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        // The minted finding row: F-AAR-1 inside this review's own
        // findings section.
        let findings = read_anchor(AUDIT_FINDINGS);
        assert!(
            findings.contains("### rev-audit-arch findings"),
            "findings section missing"
        );
        // Rev doc carries the verdict.
        let doc = read_anchor(REV_DOC);
        assert!(
            doc.contains("SOUND -- 0c/0M/0m/1n"),
            "rev doc must carry the verdict line"
        );
        // Sidecar exists.
        assert!(repo().join(SIDECAR).is_file(), "sidecar must exist");
        // US-ASCII on authored surfaces: whole-file for this lane's
        // own artifacts; authored-line scope on shared surfaces.
        for path in [PIN_RS, REV_DOC, SIDECAR] {
            assert!(
                read_anchor(path).is_ascii(),
                "{path} carries non-ASCII bytes"
            );
        }
        for path in [TRACK_U, LIB_RS, GITIGNORE, AUDIT_FINDINGS] {
            for l in read_anchor(path)
                .lines()
                .filter(|l| l.contains("rev-audit-arch") || l.contains("F-AAR"))
            {
                assert!(l.is_ascii(), "{path} authored line non-ASCII: {l}");
            }
        }
        // The END-decl lane comment block spans lines the name
        // filter misses; check its whole window.
        let lib_txt = read_anchor(LIB_RS);
        let cstart = pos(&lib_txt, "// Lane rev-audit-arch:");
        let cend = pos(&lib_txt[cstart..], "pub mod r_rev_audit_arch;") + cstart;
        assert!(
            lib_txt[cstart..cend].is_ascii(),
            "END lane comment non-ASCII"
        );
    }

    /// ARMED-RED defect pin for F-AAR-1 (stays red until a
    /// records-fix lane re-points the three claims): the arch-audit
    /// records' `.rs`-file count must equal the real recursive count
    /// at the audited blob (25), the F-ARCH-5 `store_trace()` cite
    /// must name the decl's real line (:340 at the audited blob),
    /// and the F-ARCH-1 cite windows must enclose every line of the
    /// block they quote (the closing `}` at :448).
    #[test]
    fn defect_n_aar1_arch_records_precision() {
        let real = dir_file_count_at(AUDIT_BASE, "kernel/src/arch");
        assert_eq!(real, 25, "arch .rs count at base (sanity)");

        // (a) every surface that claims the file count must agree
        //     with the real count.
        let doc = read_anchor(AUDIT_DOC);
        let claim_doc = int_after(&doc, "loc across ");
        assert_eq!(
            claim_doc, real,
            "AUDIT_ARCH.md claims {claim_doc} `.rs` files; real {real} -- F-AAR-1(a) stands"
        );
        let census = read_anchor(AUDIT_CENSUS);
        let claim_census = int_before(&census, " .rs files under kernel/src/arch/");
        assert_eq!(
            claim_census, real,
            "census.txt claims {claim_census} `.rs` files; real {real} -- F-AAR-1(a) stands"
        );
        let tu = read_anchor(TRACK_U);
        let arch_row = tu
            .lines()
            .find(|l| l.starts_with("| w25-audit-arch |"))
            .expect("audit row");
        let claim_row = int_after(arch_row, "loc across ");
        assert_eq!(
            claim_row, real,
            "TRACK-U claims {claim_row} `.rs` files; real {real} -- F-AAR-1(a) stands"
        );

        // (b) F-ARCH-5's `store_trace()` cite must name the decl
        //     line on the audited blob.
        let hpet = show_at(AUDIT_BASE, HPET_RS);
        let sec5 = region(&doc, "### F-ARCH-5", "## Census");
        let (lo5, _hi5) = cite_window_after(sec5, "store_trace()` (:");
        assert!(
            span_text(&hpet, lo5, lo5).contains("pub fn store_trace"),
            "store_trace() cite :{lo5} misses the decl (:340) -- F-AAR-1(b) stands"
        );

        // (c) the F-ARCH-1 cite windows must enclose the quoted
        //     block's closing `}` (:448 at the audited blob).
        let vmx = show_at(AUDIT_BASE, VMX_RS);
        assert_eq!(span_text(&vmx, 448, 448).trim(), "}", "block end sanity");
        let sec1 = region(&doc, "### F-ARCH-1", "### F-ARCH-2");
        let (lo1, hi1) = cite_window_after(sec1, "vmx.rs:");
        assert!(
            lo1 <= 448 && 448 <= hi1,
            "doc cite vmx.rs:{lo1}-{hi1} misses the quoted `}}` (:448) -- F-AAR-1(c) stands"
        );
        let sites = read_anchor(AUDIT_SITES);
        let ssec = region(&sites, "F-ARCH-1", "F-ARCH-2");
        let (lo2, hi2) = cite_window_after(ssec, "vmx.rs:");
        assert!(
            lo2 <= 448 && 448 <= hi2,
            "sites cite vmx.rs:{lo2}-{hi2} misses the quoted `}}` (:448) -- F-AAR-1(c) stands"
        );
    }

    /// The abi-freeze gate as observed at this lane's head: green or
    /// the disclosed stale-manifest class confined to record shapes;
    /// the verbatim tail lands in the sidecar evidence.
    #[test]
    fn abi_freeze_gate_observed() {
        let out = Command::new("bash")
            .arg("tools/check-abi-freeze.sh")
            .current_dir(repo())
            .output();
        match out {
            Ok(o) => {
                let txt = String::from_utf8_lossy(&o.stdout).into_owned()
                    + &String::from_utf8_lossy(&o.stderr);
                assert!(
                    o.status.success() || txt.contains("drifted row"),
                    "abi-freeze gate: {txt}"
                );
            }
            Err(e) => panic!("abi-freeze spawn: {e}"),
        }
    }
}
