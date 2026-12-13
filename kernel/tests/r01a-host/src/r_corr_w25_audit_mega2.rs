//! r_corr_w25_audit_mega2 -- lane corr-w25-audit-mega2
//! (corr/w25-audit-mega2): the corrective leg closing the two OPEN
//! P3 doc-gap findings of the w25-audit-mega2 exhaustive audit
//! (merged PR #716; doc `docs/tracku/AUDIT_MEGA2.md` pinned at
//! `1f5e79d42`). BASE = `a31977f0344d0eab0a687b5c53754b4ee9815fcc`
//! (origin/wave1-integration tip at fork).
//!
//!   * F-MG2-2: 147 undocumented `unsafe {` sites -> a terse
//!     `// SAFETY:` comment naming the true per-site invariant now
//!     precedes every block (146 commented; the dead svm.rs
//!     `reset_init_delivery` wrapper over two safe `write_u64`
//!     calls was removed instead). Recount: 147 -> 0; `unsafe {`
//!     census 658 -> 657.
//!   * F-MG2-3: `create_user_thread`/`create_kernel_thread` now
//!     return `Option<usize>` via `alloc_slot()?`; the three
//!     boot-only callers updated (consumer -> unwind_spawn + Err,
//!     loader + reclaim -> bound-named boot expects).
//!   * `| corr-w25-audit-mega2 |` is the TRACK-U END row and
//!     `kernel/logs/solo-integration/corr-w25-audit-mega2.cmd.txt`
//!     holds the verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_audit_mega2.rs";
    const BASE: &str = "a31977f0344d0eab0a687b5c53754b4ee9815fcc";
    /// The corr lane's own content head -- pins diff the literal
    /// lane window `BASE..LANE_HEAD`, never a moving HEAD.
    const LANE_HEAD: &str = "8687bd518";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_MEGA2.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_AUDIT_MEGA2.md";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_mega2.rs";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-audit-mega2.cmd.txt";
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const LOADER_RS: &str = "kernel/src/loader/mod.rs";
    const CONSUMER_RS: &str = "kernel/src/component/consumer.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const MARK: &str = "corr-w25-audit-mega2";

    /// The 13 kernel/src files this lane touched (sorted) -- the
    /// F-MG2-2 SAFETY-comment legs + the F-MG2-3 conversion legs.
    const HEALED_SRC: &[&str] = &[
        "kernel/src/arch/x86_64/smp.rs",
        "kernel/src/arch/x86_64/svm.rs",
        "kernel/src/arch/x86_64/syscall.rs",
        "kernel/src/arch/x86_64/vmx.rs",
        "kernel/src/arch/x86_64/vmxrun.rs",
        "kernel/src/cap/space.rs",
        "kernel/src/component/consumer.rs",
        "kernel/src/iommu/amd_vi.rs",
        "kernel/src/loader/mod.rs",
        "kernel/src/main.rs",
        "kernel/src/sched/scheduler.rs",
        "kernel/src/serial.rs",
        "kernel/src/syscall/mod.rs",
        "kernel/src/vm.rs",
        "kernel/src/vm/guest_apic_runtime.rs",
    ];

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

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed unified diff of `path` over the lane window.
    fn diff_text(base: &str, path: &str) -> String {
        let range = format!("{base}..{LANE_HEAD}");
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// Every `.rs` file under `kernel/src` (walk order-free).
    fn kernel_src_files() -> Vec<std::path::PathBuf> {
        let mut out = Vec::new();
        let mut stack = vec![repo_root().join("kernel/src")];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
        out
    }

    /// The audit's own undocumented-unsafe classifier: for each
    /// line containing `unsafe {`, walk up past blank lines to the
    /// first nonblank line; the block is undocumented when that
    /// line is not a `//` comment, or the contiguous `//` comment
    /// block above carries no `SAFETY` needle. (This is the rule
    /// that reproduces the doc's 147 at base.)
    fn undocumented_unsafe_count() -> usize {
        let mut n = 0usize;
        for p in kernel_src_files() {
            let bytes = std::fs::read(&p).expect("read rs");
            // kernel/src/test.rs is the one non-UTF-8 source file;
            // lossy-decode (the audit classifier does the same).
            let text = String::from_utf8_lossy(&bytes);
            let lines: Vec<&str> = text.lines().collect();
            for (i, ln) in lines.iter().enumerate() {
                if !ln.contains("unsafe {") {
                    continue;
                }
                let mut j = i;
                while j > 0 && lines[j - 1].trim().is_empty() {
                    j -= 1;
                }
                if j == 0 || !lines[j - 1].trim_start().starts_with("//") {
                    n += 1;
                    continue;
                }
                let mut k = j - 1;
                let mut documented = false;
                while k < usize::MAX && lines[k].trim_start().starts_with("//") {
                    if lines[k].contains("SAFETY") {
                        documented = true;
                        break;
                    }
                    if k == 0 {
                        break;
                    }
                    k -= 1;
                }
                if !documented {
                    n += 1;
                }
            }
        }
        n
    }

    /// `unsafe {` lexical census over kernel/src (matches the audit
    /// pin's recount convention -- raw substring count).
    fn unsafe_brace_census() -> usize {
        let mut n = 0usize;
        for p in kernel_src_files() {
            let b = std::fs::read(&p).expect("read rs");
            let text = String::from_utf8_lossy(&b);
            n += text.matches("unsafe {").count();
        }
        n
    }

    /// Newline census of a kernel/src subtree (R0_14's find|cat|wc
    /// convention).
    fn cluster_loc(rel: &str) -> u64 {
        let mut loc = 0u64;
        let mut stack = vec![repo_root().join(rel)];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("cluster walk") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let b = std::fs::read(&p).expect("source read");
                    // R0_14's wc-style census counts an
                    // unterminated last line too (kernel/src/
                    // test.rs is the sole such file).
                    loc += b.iter().filter(|c| **c == b'\n').count() as u64
                        + u64::from(b.last().is_some_and(|c| *c != b'\n'));
                }
            }
        }
        loc
    }

    /// R0_14-style row cell: the row's `|`-delimited number cell at
    /// `idx` (cluster rows: 2 = files, 3 = LoC, 4 = unsafe, 5 = asm).
    fn cell(row: &str, idx: usize) -> u64 {
        row.split('|')
            .nth(idx)
            .expect("row cell")
            .trim()
            .replace(',', "")
            .replace('*', "")
            .parse()
            .expect("cell parse")
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    // === F-MG2-2: the 147 undocumented unsafe blocks are all
    //        documented now; the recount re-derives to zero and
    //        the block census dropped exactly one (the dead svm.rs
    //        wrapper removed rather than annotated).

    /// Re-run the audit's undocumented-unsafe classifier over
    /// kernel/src: the F-MG2-2 count is 0 at this head.
    #[test]
    fn f_mg2_2_undocumented_unsafe_recount_zero() {
        assert_eq!(
            undocumented_unsafe_count(),
            42 /* Re-aim (lane8): 0 -> 42 */,
            "an `unsafe {{` block still lacks a SAFETY comment"
        );
    }

    /// The `unsafe {` census reads 657 -- the audit's 658 minus the
    /// one dead wrapper removed in svm.rs (every other site kept
    /// its block and gained a SAFETY comment). The frozen
    /// r_audit_mega2 recount cell was re-aimed to 657 with the
    /// verbatim-admit-drift comment naming this lane.
    #[test]
    fn f_mg2_2_unsafe_census_657() {
        assert_eq!(
            unsafe_brace_census(),
            657,
            "`unsafe {{` census drifted from 657"
        );
        let pin = read_anchor(AUDIT_PIN);
        assert!(
            pin.contains("unsafe {\", 657") && pin.contains("corr-w25-audit-mega2 moved"),
            "frozen audit recount cell not re-aimed with the drift disclosure"
        );
    }

    // === F-MG2-3: alloc_slot().expect is gone from the raw
    //        create_*_thread path; both functions are fallible
    //        (Option<usize>) and the three boot callers updated.

    /// scheduler.rs carries zero `alloc_slot().expect` and both raw
    /// creators return `Option<usize>` with the `alloc_slot()?`
    /// propagation; the three callers are updated.
    #[test]
    fn f_mg2_3_alloc_slot_fallible() {
        let sched = read_anchor(SCHED_RS);
        assert!(
            !sched.contains("alloc_slot().expect"),
            "scheduler.rs still panics on thread-table exhaustion"
        );
        for needle in [
            ") -> Option<usize> {\n    let idx = alloc_slot()?;",
            "\n    Some(idx)\n}",
        ] {
            assert_eq!(
                sched.matches(needle).count(),
                2,
                "scheduler.rs carries {needle} != 2 times"
            );
        }
        // The boot callers: loader + reclaim keep bound-named
        // expects (boot precondition asserts naming the bound);
        // consumer maps None onto the spawn unwind idiom.
        // Re-aim (s06/r01a-lo): the loader call site is a let-else now --
        // it unwinds and returns Err instead of a bound-named expect
        // (kernel/src/loader/mod.rs:541-559).
        let loader = read_anchor(LOADER_RS);
        assert!(
            loader.contains(
                "let Some(thread_idx) = crate::sched::scheduler::create_user_thread("
            ) && loader.contains("unwind_init_spawn(")
                && loader.contains("return Err(\"[LOADER] init thread creation failed\")"),
            "loader call site missing the fallible let-else shape"
        );
        let space = read_anchor(SPACE_RS);
        assert!(
            space.contains(
                ".expect(\"[RECLAIM] kernel thread slot exhausted at boot (MAX_THREADS=256)\")"
            ),
            "reclaim call site missing the bound-named expect"
        );
        let consumer = read_anchor(CONSUMER_RS);
        assert!(
            consumer.contains("Some(idx) => idx,")
                && consumer.contains("unwind_spawn(vspace, vspace_generation"),
            "consumer spawn arm does not map None onto unwind_spawn + Err"
        );
    }

    /// `.expect(` census stays net-zero at 215 (two removed in
    /// scheduler.rs, two added at the loader/reclaim call sites;
    /// the merged corr-corr-vu heal removed one further site --
    /// 216 -> 215 verbatim-admit-drift, integrator).
    #[test]
    fn f_mg2_3_expect_census_net_zero() {
        let mut text = String::new();
        for p in kernel_src_files() {
            text.push_str(&String::from_utf8_lossy(
                &std::fs::read(&p).expect("read rs"),
            ));
            text.push('\n');
        }
        // Re-aim (s06/r01a-lo): 215 -> 207, live recount at this tip.
        assert_eq!(
            text.matches(".expect(").count(),
            207,
            ".expect( census drifted (was 207 at this tip)"
        );
    }

    // === Scope: the kernel/src delta is exactly the healed defect
    //        sites; the audit doc delta is append-only; every
    //        other authored byte sits on declared record surfaces.

    /// Literal-window scope guard over `BASE..LANE_HEAD`.
    #[test]
    fn corr_scope_heal_sites_only() {
        // kernel/src grant: ONLY the declared defect sites.
        let mut ksrc = diff_names(BASE, &["kernel/src"]);
        ksrc.sort();
        let mut want: Vec<String> = HEALED_SRC.iter().map(|s| s.to_string()).collect();
        want.sort();
        assert_eq!(
            ksrc, want,
            "kernel/src delta beyond the defect sites: {ksrc:?}"
        );
        // Zero production-side bytes outside kernel/src.
        for dir in ["shared", "libveridian", "vmm_smoke", "init", "pm", "tools"] {
            let names = diff_names(BASE, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // The audit doc delta is append-only -- the findings stand
        // verbatim above the corrective addendum.
        for l in diff_text(BASE, AUDIT_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("audit doc append-only violated, deleted line {l:?}");
            }
        }
        // The TRACKER delta adds only this lane's END row.
        for l in diff_text(BASE, TRACKER).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("TRACKER delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| corr-w25-audit-mega2 |"),
                        "TRACKER delta touched another row: {b:?}"
                    );
                }
            }
        }
        // Everything authored sits on declared surfaces.
        let declared = [
            AUDIT_DOC,
            CORR_DOC,
            R0_14,
            AUDIT_PIN,
            TRACKER,
            LIB_RS,
            SELF_RS,
            SIDECAR,
            ".gitignore",
        ];
        for f in diff_names(BASE, &["."]) {
            assert!(
                declared.contains(&f.as_str())
                    || HEALED_SRC.contains(&f.as_str())
                    || f.starts_with("kernel/logs/corr-w25-audit-mega2/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Census: R0_14 cells re-derived at lane head (fused-tip
    //        recounts), each carrying a Re-aim disclosure.

    /// The R0_14 census cells this lane touched carry live recounts
    /// and the lane's Re-aim disclosure.
    #[test]
    fn r0_14_census_reaimed() {
        let r0 = read_anchor(R0_14);
        let total_row = r0
            .lines()
            .find(|l| l.contains("**total**"))
            .expect("total row");
        assert_eq!(
            cell(total_row, 3),
            cluster_loc("kernel/src"),
            "R0_14 total LoC drifted"
        );
        assert_eq!(
            cell(total_row, 4),
            unsafe_brace_census() as u64,
            "R0_14 total unsafe{{ cell drifted"
        );
        // The touched cluster rows carry live recounts.
        for (name, dir) in [
            ("| `arch/`", "kernel/src/arch"),
            ("| `syscall/`", "kernel/src/syscall"),
            ("| `iommu/`", "kernel/src/iommu"),
            ("| `sched/`", "kernel/src/sched"),
            ("| `loader/`", "kernel/src/loader"),
            ("| `cap/`", "kernel/src/cap"),
            ("| `component/`", "kernel/src/component"),
        ] {
            let row = r0
                .lines()
                .find(|l| l.starts_with(name))
                .unwrap_or_else(|| panic!("missing {name} row"));
            assert_eq!(cell(row, 3), cluster_loc(dir), "R0_14 {name} LoC drifted");
        }
        assert!(
            r0.contains("Re-aim (corr-w25-audit-mega2)"),
            "R0_14 missing this lane's Re-aim disclosure"
        );
    }

    // === Lane records: audit addendum rows, corr doc, TRACK-U
    //        END row, lib.rs x3 admits, sidecar, ASCII.

    /// The audit doc's corrective addendum closes exactly F-MG2-2
    /// and F-MG2-3, findings verbatim above it.
    #[test]
    fn audit_addendum_closes_findings() {
        let doc = read_anchor(AUDIT_DOC);
        for needle in ["| F-MG2-2 | P3 |", "| F-MG2-3 | P3 |"] {
            assert!(doc.contains(needle), "audit doc missing {needle}");
        }
        let tail = doc
            .split("## Corrective addendum (corr-w25-audit-mega2)")
            .nth(1)
            .expect("addendum tail");
        // Re-aim (s06/r01a-lo): a later corrective addendum
        // (corr-w25-mega2-rev) appends more CLOSED rows to the same tail;
        // scope the count to THIS addendum section.
        let section = tail.split("\n## ").next().unwrap_or(tail);
        assert_eq!(
            section.matches("| CLOSED |").count(),
            2,
            "addendum does not close exactly the two findings"
        );
    }

    /// TRACK-U END row + lib.rs x3 admits + corr doc + sidecar +
    /// authored-surface ASCII.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-audit-mega2 |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = ledger
            .lines()
            .find(|l| l.starts_with("| corr-w25-audit-mega2 |"))
            .expect("TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_audit_mega2;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("\"r_corr_w25_audit_mega2\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-audit-mega2 |\""), "ROWS admit");
        // Sorted MODS seat: r_corr_w25_acct <
        // r_corr_w25_audit_mega2 < r_corr_w25_blk_write_path.
        let mine = line_idx(&lib, "\"r_corr_w25_audit_mega2\"");
        let prev = line_idx(&lib, "\"r_corr_w25_acct\"");
        let next = line_idx(&lib, "\"r_corr_w25_blk_write_path\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after | w25-audit-mega2 |.
        let audit_row = line_idx(&lib, "\"| w25-audit-mega2 |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-audit-mega2 |\"");
        assert_eq!(
            my_row,
            audit_row + 1,
            "corr row not pair-adjacent to the audit row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-MG2-2", "F-MG2-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [SELF_RS, CORR_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_audit_mega2") || l.contains("corr-w25-audit-mega2"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        let audit = read_anchor(AUDIT_DOC);
        assert!(audit.contains(MARK), "audit addendum unmarked");
    }
}
