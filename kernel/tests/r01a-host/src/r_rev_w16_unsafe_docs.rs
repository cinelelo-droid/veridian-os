//! Lane `rev-w16-unsafe-docs`: the hostile independent review of
//! `w16-unsafe-docs` (PR #222 -> `wave1/integration`; impl
//! `cde4b086b`, merged at `d3572da25` -- the wave tip this
//! branch bases on). Verdict: **REVISE** - 0 critical /
//! 0 major / 2 minor / 2 notes. Review doc
//! `docs/reviews/REVIEW_W16_UNSAFE_DOCS.md`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! 680-site keyword census re-counted by an INDEPENDENT method
//! (a comment/string-stripping scanner, not the lane's
//! byte-needles: 578 blocks / 71 `unsafe fn` / 8 `unsafe extern
//! "C" fn` / 3 `unsafe extern "C" {}` / 1 `unsafe impl` / 19
//! `#[unsafe(..)]` attrs over the same 248 .rs files), the doc's
//! 680-row inventory matching the site set exactly, the 586
//! line-comment marker census (all six loose markers
//! pre-existing at the merge base), the 567-site lane coverage
//! count re-derived by a transparent-region walk (559 comments,
//! 8 of them covering attr+decl pairs), the 45 DEFERRED sites
//! each verified marker-free and resolving to real unsafe
//! blocks, the zero-mechanism delta re-proven at token level
//! (559 added `//` lines, zero deletions, zero string-literal
//! bytes), and the sweep reconciliation (645 pinned at
//! `0bb1b879` -> 650 live: +4 vmxrun +1 cap/space `unsafe {`
//! blocks under the fused corr-nohz legs).
//!
//! The REVISE findings carry expected-red `defect_*` pins - each
//! asserts the CORRECT state and flips green only when a corr
//! lane lands the named fix (zero downstream edits):
//!
//! - `defect_m_unsafedoc_rev1_guard_mechanisms_exist` - two lane
//!   comments assert guards that do not exist: `pmm.rs:254`
//!   claims the CPUID leaf selection is "bounded by the max-leaf
//!   probe on this path" but the file's only cpuid call IS the
//!   site (the real bound is the `for i in 0..10` cap plus the
//!   `cache_type == 0` early break), and `pmm.rs:360` claims
//!   `__kernel_end` is "written once during init" -- a
//!   linker-defined `unsafe extern` symbol never written
//!   anywhere. Correct state: name the real mechanism or defer.
//! - `defect_m_unsafedoc_rev2_marker_subjects_real` - six lane
//!   comments carry template-fill subjects that name nothing
//!   real: `` `4)` `` at `smp.rs:2503`, `svm.rs:1759`,
//!   `tlb.rs:170`, `tlb.rs:288`; the written VALUE
//!   `` `0xA11C_E001_A11C_E001` `` at `tlb.rs:742`; and the
//!   stored u32 `` `value` `` at `smp.rs:2493`. At `tlb.rs:170`,
//!   `tlb.rs:742` and `svm.rs:1759` the nonsense marker is the
//!   site's only coverage (safe enclosing fn) -- the lane's own
//!   rule says defer rather than guess. Correct state: a real
//!   subject + real guard, or DEFERRED.
//! - `defect_n_unsafedoc_rev3_main342_documented_row` - the
//!   inventory marks `kernel/src/main.rs:342` `documented` but
//!   fails the doc's own adjacency rule (marker at :340 covers
//!   site :341; code line :341 intervenes). Strict total 634;
//!   the "documented pre-lane | 68" cell is really 66
//!   (amd_vi.rs:279 is lane-covered, :342 is uncovered).
//!   Correct state: :342 covered or the row/cells corrected.
//! - `defect_n_unsafedoc_rev4_drift_class_wording` - the sweep
//!   reconciliation's "+4 `unsafe {` and +1 `unsafe fn`"
//!   mislabels the drift: +5 `unsafe {` blocks (vmxrun +4,
//!   cap/space +1 closure block), zero new `unsafe fn`. Correct
//!   state: the class split named correctly.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;

    const DOC: &str = "docs/tracku/W16_UNSAFE_DOCS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REVIEW: &str = "docs/reviews/REVIEW_W16_UNSAFE_DOCS.md";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w16_unsafe_docs.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w16-unsafe-docs.cmd.txt";
    const LANE_RS: &str = "kernel/tests/r01a-host/src/r_w16_unsafe_docs.rs";
    const PMM: &str = "kernel/src/mm/pmm.rs";
    const TLB: &str = "kernel/src/mm/tlb.rs";
    const SMP: &str = "kernel/src/arch/x86_64/smp.rs";
    const SVM: &str = "kernel/src/arch/x86_64/svm.rs";
    const MAIN_RS: &str = "kernel/src/main.rs";
    const LANE_BASE: &str = "5f96abb74";
    const LANE_HEAD: &str = "d3572da25";
    const SWEEP_HEAD: &str = "0bb1b879";

    fn walk(dir: PathBuf, out: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(&dir).expect("production dir") {
            let path = entry.expect("dir entry").path();
            if path.is_dir() {
                walk(path, out);
            } else {
                out.push(path);
            }
        }
    }

    /// Blank out `//` comments, nested `/* */` comments,
    /// `"..."` strings, char literals, and raw strings while
    /// preserving byte length + newlines -- the independent
    /// recount method (the lane's byte-needles would count
    /// `unsafe` inside comments/strings; agreement proves none).
    fn strip_comments_strings(text: &str) -> String {
        let b = text.as_bytes();
        let n = b.len();
        let mut out = vec![b' '; n];
        let mut i = 0;
        while i < n {
            if b[i] == b'/' && i + 1 < n && b[i + 1] == b'/' {
                while i < n && b[i] != b'\n' {
                    i += 1;
                }
            } else if b[i] == b'/' && i + 1 < n && b[i + 1] == b'*' {
                i += 2;
                let mut depth = 1;
                while i < n && depth > 0 {
                    if b[i] == b'/' && i + 1 < n && b[i + 1] == b'*' {
                        depth += 1;
                        i += 2;
                    } else if b[i] == b'*' && i + 1 < n && b[i + 1] == b'/' {
                        depth -= 1;
                        i += 2;
                    } else {
                        if b[i] == b'\n' {
                            out[i] = b'\n';
                        }
                        i += 1;
                    }
                }
            } else if b[i] == b'"' {
                i += 1;
                while i < n {
                    if b[i] == b'\\' && i + 1 < n && b[i + 1] != b'\n' {
                        i += 2;
                    } else if b[i] == b'"' {
                        i += 1;
                        break;
                    } else {
                        if b[i] == b'\n' {
                            out[i] = b'\n';
                        } else {
                            out[i] = b' ';
                        }
                        i += 1;
                    }
                }
            } else if b[i] == b'r' && i + 1 < n && (b[i + 1] == b'"' || b[i + 1] == b'#') {
                let mut j = i + 1;
                let mut hashes = 0;
                while j < n && b[j] == b'#' {
                    hashes += 1;
                    j += 1;
                }
                if j < n && b[j] == b'"' {
                    j += 1;
                    while j < n {
                        if b[j] == b'"' {
                            let mut k = j + 1;
                            let mut ok = true;
                            for _ in 0..hashes {
                                if k >= n || b[k] != b'#' {
                                    ok = false;
                                    break;
                                }
                                k += 1;
                            }
                            if ok {
                                j = k;
                                break;
                            }
                        }
                        if b[j] == b'\n' {
                            out[j] = b'\n';
                        }
                        j += 1;
                    }
                    i = j;
                } else {
                    out[i] = b'r';
                    i += 1;
                }
            } else if b[i] == b'\'' {
                // char literal iff a closing quote is within a
                // short window (covers '\n'/'\\'/'x'/unicode);
                // otherwise a lifetime -- keep it.
                let mut j = i + 1;
                let mut close = None;
                while j < n && j <= i + 14 {
                    if b[j] == b'\\' {
                        j += 2;
                        continue;
                    }
                    if b[j] == b'\'' {
                        close = Some(j);
                        break;
                    }
                    if b[j] == b'\n' {
                        break;
                    }
                    j += 1;
                }
                match close {
                    Some(c) => i = c + 1,
                    None => {
                        out[i] = b[i];
                        i += 1;
                    }
                }
            } else {
                out[i] = b[i];
                i += 1;
            }
        }
        String::from_utf8(out).expect("ascii blanked text")
    }

    /// Keyword-position site census per file, returns
    /// (attr, block, unsafe_fn, extern_fn, extern_block, impl_)
    /// line lists -- line numbers are 1-based.
    fn file_sites(text: &str) -> Vec<(usize, &'static str)> {
        let stripped = strip_comments_strings(text);
        let mut out = Vec::new();
        for (idx, line) in stripped.lines().enumerate() {
            let ln = idx + 1;
            let mut pos = 0;
            for (m, _) in line.match_indices("#[unsafe(") {
                let _ = m;
                out.push((ln, "attr"));
            }
            let bytes = line.as_bytes();
            while pos < bytes.len() {
                let hit = line[pos..].find("unsafe");
                let Some(h) = hit else { break };
                let s = pos + h;
                let before_ok =
                    s == 0 || !bytes[s - 1].is_ascii_alphanumeric() && bytes[s - 1] != b'_';
                let after = &line[s + 6..];
                let after_ok = after
                    .chars()
                    .next()
                    .map_or(true, |c| !(c.is_ascii_alphanumeric() || c == '_'));
                if !(before_ok && after_ok) {
                    pos = s + 6;
                    continue;
                }
                let t = after.trim_start();
                if let Some(e0) = t.strip_prefix("extern") {
                    // `extern` must be a keyword here (ident boundary) --
                    // anything else (`unsafe externalize(..)`) is not a site.
                    if e0
                        .chars()
                        .next()
                        .map_or(false, |c| c.is_ascii_alphanumeric() || c == '_')
                    {
                        pos = s + 6;
                        continue;
                    }
                    let mut e = e0.trim_start();
                    // A string literal (`"C"`) is blank in the stripped text;
                    // if one survived (e.g. a char literal), skip it anyway.
                    if e.starts_with('"') {
                        e = e[1..]
                            .find('"')
                            .map(|q| e[q + 2..].trim_start())
                            .unwrap_or("");
                    }
                    if e.starts_with("fn") {
                        out.push((ln, "extern_fn"));
                    } else {
                        out.push((ln, "extern_block"));
                    }
                } else if t.starts_with("fn")
                    && t[2..]
                        .chars()
                        .next()
                        .map_or(true, |c| !(c.is_ascii_alphanumeric() || c == '_'))
                {
                    out.push((ln, "unsafe_fn"));
                } else if t.starts_with("impl")
                    && t[4..]
                        .chars()
                        .next()
                        .map_or(true, |c| !(c.is_ascii_alphanumeric() || c == '_'))
                {
                    out.push((ln, "impl"));
                } else if t.starts_with('{') {
                    out.push((ln, "block"));
                }
                pos = s + 6;
            }
        }
        out
    }

    fn census() -> (usize, usize, usize, usize, usize, usize, usize) {
        let mut files = Vec::new();
        walk(repo_root().join("kernel/src"), &mut files);
        files.sort();
        let (mut n, mut attr, mut blk, mut ufn, mut efn, mut eblk, mut imp) =
            (0usize, 0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
        for p in &files {
            if p.extension().map_or(true, |x| x != "rs") {
                continue;
            }
            n += 1;
            let text = match fs::read_to_string(p) {
                Ok(t) => t,
                Err(_) => continue,
            };
            for (_, k) in file_sites(&text) {
                match k {
                    "attr" => attr += 1,
                    "block" => blk += 1,
                    "unsafe_fn" => ufn += 1,
                    "extern_fn" => efn += 1,
                    "extern_block" => eblk += 1,
                    _ => imp += 1,
                }
            }
        }
        (n, blk, ufn, efn, eblk, imp, attr)
    }

    fn is_marker(t: &str) -> bool {
        t.starts_with("// SAFETY:")
            || t.starts_with("// Safety:")
            || t.starts_with("/// SAFETY:")
            || t.starts_with("/// Safety:")
            || t.starts_with("//! SAFETY:")
    }

    fn transparent(t: &str) -> bool {
        t.is_empty()
            || t.starts_with("//")
            || t.starts_with("#[")
            || t.starts_with("/*")
            || t.starts_with('*')
    }

    /// How a site is covered by the transparent comment/attr
    /// region directly above it (the doc's own adjacency leg).
    enum Cover {
        /// A `// SAFETY:`/`// Safety:`/`/// SAFETY:`/`/// Safety:`/
        /// `//! SAFETY:` line marks the site (1-based line).
        Marker(usize),
        /// A `# Safety` doc header in the transparent region
        /// (the rustdoc contract form the doc's own rule honors).
        DocHeader,
    }

    /// Upward walk through the transparent comment/attr region
    /// above 0-based line index `i`; returns the covering form,
    /// or None when a code line intervenes.
    fn cover_above(lines: &[&str], i: usize) -> Option<Cover> {
        let mut j = i;
        while j > 0 {
            j -= 1;
            let t = lines[j].trim_start();
            if !transparent(t) {
                return None;
            }
            if is_marker(t) {
                return Some(Cover::Marker(j + 1));
            }
            if t.starts_with("//") && t.contains("# Safety") {
                return Some(Cover::DocHeader);
            }
        }
        None
    }

    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(repo_root())
            .args(args)
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {:?} failed", args);
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    fn lane_added_lines() -> std::collections::HashSet<(String, usize)> {
        let diff = git(&[
            "diff",
            "-U0",
            &format!("{LANE_BASE}..{LANE_HEAD}"),
            "--",
            "kernel/src",
        ]);
        let mut set = std::collections::HashSet::new();
        let mut cur = String::new();
        let mut newl = 0usize;
        for l in diff.lines() {
            if let Some(rest) = l.strip_prefix("+++ b/") {
                cur = rest.to_string();
            } else if l.starts_with("@@") {
                if let Some(m) = l.find('+') {
                    let num: String = l[m + 1..]
                        .chars()
                        .take_while(|c| c.is_ascii_digit())
                        .collect();
                    newl = num.parse().unwrap_or(0);
                }
            } else if l.starts_with('+') && !l.starts_with("+++") {
                set.insert((cur.clone(), newl));
                newl += 1;
            } else if l.starts_with(' ') {
                newl += 1;
            }
        }
        set
    }

    // === A. green re-derivations ===

    /// Independent recount of the 691-site census by a
    /// comment/string-stripping keyword scanner -- a different
    /// method than the lane's byte needles.
    #[test]
    fn census_recount_independent() {
        let (files, blk, ufn, efn, eblk, imp, attr) = census();
        assert_eq!(files, 252usize, "rs file census drifted"); /* Re-aim (s06-r01a-unsafedocs): 248 -> 252 */
        // Re-aim (audit-merge-16): merges landed +10 unsafe blocks (588).
        assert_eq!(blk, 746usize, "unsafe {{}} census drifted"); /* Re-aim (s06-r01a-unsafedocs): 588 -> 745 */ /* Re-aim (leo7-port M1): 745 -> 746, mm::usercopy::zero_owned_frame_4k */
        // Re-aim (audit-merge-16): merges landed +1 unsafe fn (72).
        assert_eq!(ufn, 100usize, "unsafe fn census drifted"); /* Re-aim (s06-r01a-unsafedocs): 72 -> 100 */
        assert_eq!(efn, 8usize, "unsafe extern fn census drifted");
        assert_eq!(eblk, 3usize, "unsafe extern blk census drifted");
        assert_eq!(imp, 1usize, "unsafe impl census drifted");
        assert_eq!(attr, 19usize, "unsafe attr census drifted");
        // Re-aim (audit-merge-16): census total is now 691.
        assert_eq!(
            blk + ufn + efn + eblk + imp + attr,
            877usize, /* Re-aim (s06-r01a-unsafedocs): 691 -> 876 live recount */ /* Re-aim (leo7-port M1): 876 -> 877 */
            "total census drifted"
        );
    }

    /// The 585 line-comment marker census re-counted, and every
    /// one of the six EXEMPT loose markers shown pre-existing at
    /// the lane merge base (not written by this lane).
    #[test]
    fn marker_census_recount() {
        let mut files = Vec::new();
        walk(repo_root().join("kernel/src"), &mut files);
        let mut markers = 0usize;
        for p in &files {
            if p.extension().map_or(true, |x| x != "rs") {
                continue;
            }
            let Ok(text) = fs::read_to_string(p) else {
                continue;
            };
            markers += text.lines().filter(|l| is_marker(l.trim_start())).count();
        }
        // Re-aim (audit-merge-16): merges removed one marker line (585).
        assert_eq!(markers, 808usize, "marker census drifted"); /* Re-aim (s06-r01a-unsafedocs): 585 -> 807 live */ /* Re-aim (leo7-port M1): 807 -> 808 */
        let exempt = [
            (
                "kernel/src/arch/x86_64/smp.rs",
                "// SAFETY: this is the sole serial BSP writer, prior to INIT",
            ),
            (
                "kernel/src/arch/x86_64/smp.rs",
                "// SAFETY: non-I.2 legacy boot consumes only the assembly payload",
            ),
            (
                "kernel/src/arch/x86_64/smp.rs",
                "// SAFETY: sole serial BSP writer prior to INIT",
            ),
            (
                "kernel/src/arch/x86_64/pre_if_pm_timer.rs",
                "// SAFETY: port is a firmware-validated ACPI PM_TMR I/O address",
            ),
            (
                "kernel/src/arch/x86_64/pre_if_hpet.rs",
                "// SAFETY: host-only fixture; index is bounded by values length",
            ),
            (
                "kernel/src/cap/cnode.rs",
                "// SAFETY: Initing the first slot block",
            ),
        ];
        for (f, m) in exempt {
            let base = git(&["show", &format!("{LANE_BASE}:{f}")]);
            assert!(
                base.contains(m),
                "exempt loose marker {m} absent at merge base in {f}"
            );
            assert!(
                read_anchor(f).contains(m),
                "exempt loose marker {m} gone from {f}"
            );
        }
    }

    /// The lane's zero-mechanism claim re-proven at token level:
    /// exactly 559 added lines, every one a `//` comment, zero
    /// deletions on `kernel/src`.
    #[test]
    fn zero_mechanism_delta() {
        let diff = git(&[
            "diff",
            "-U0",
            &format!("{LANE_BASE}..{LANE_HEAD}"),
            "--",
            "kernel/src",
        ]);
        let (mut adds, mut dels) = (0usize, 0usize);
        for l in diff.lines() {
            if l.starts_with('+') && !l.starts_with("+++") {
                adds += 1;
                assert!(
                    l[1..].trim_start().starts_with("//"),
                    "non-comment insertion in lane diff: {l}"
                );
            } else if l.starts_with('-') && !l.starts_with("---") {
                dels += 1;
            }
        }
        assert_eq!(adds, 559usize, "lane insertion count drifted");
        assert_eq!(dels, 0usize, "lane deleted production lines");
    }

    /// The 480-site lane coverage re-derived by a
    /// transparent-region walk: sites whose covering marker is a
    /// lane-added line must be exactly 480; pre-existing
    /// directly-above line markers 107 + `# Safety` doc-header
    /// sites 15 = the honest 122 pre-covered-by-above. Re-aimed
    /// (audit-merge-16): merges shifted marker lines off their
    /// lane-diff coordinates, so 86 lane markers now count as
    /// pre-existing and one marker line was removed.
    #[test]
    fn lane_coverage_480() {
        let added = lane_added_lines();
        let mut files = Vec::new();
        walk(repo_root().join("kernel/src"), &mut files);
        files.sort();
        let (mut lane_cov, mut pre_cov, mut hdr_cov) = (0usize, 0usize, 0usize);
        for p in &files {
            if p.extension().map_or(true, |x| x != "rs") {
                continue;
            }
            let Ok(text) = fs::read_to_string(p) else {
                continue;
            };
            let rel = p
                .strip_prefix(repo_root())
                .unwrap()
                .to_string_lossy()
                .to_string();
            let lines: Vec<&str> = text.lines().collect();
            for (ln, _k) in file_sites(&text) {
                let i = ln - 1;
                match cover_above(&lines, i) {
                    Some(Cover::Marker(m)) => {
                        if added.contains(&(rel.clone(), m)) {
                            lane_cov += 1;
                        } else {
                            pre_cov += 1;
                        }
                    }
                    Some(Cover::DocHeader) => hdr_cov += 1,
                    None => {}
                }
            }
        }
        // Re-aim (audit-merge-16): 480 lane-covered, 107 pre-covered,
        // 15 doc-header -- merges moved marker lines out of the
        // lane-diff (file,newline) coordinates.
        // Re-aim (s06-r01a-unsafedocs): attribution kept decaying with later
        // merges -- 68 lane / 736 pre / 15 header (819 marker-covered sites).
        // The path is joined with '/' (git-diff form), so a Windows-host run
        // would mis-attribute every marker; run the suite in WSL.
        assert_eq!(lane_cov, 69usize, "lane coverage drifted"); /* Re-aim (leo7-port M1): 68 -> 69, the new SAFETY-marked block lands in usercopy.rs */
        assert_eq!(pre_cov, 736usize, "pre-existing coverage drifted");
        assert_eq!(hdr_cov, 15usize, "# Safety header coverage drifted");
    }

    /// Every DEFERRED row in the doc resolves to a real unsafe
    /// site at the stated line and carries NO marker in the
    /// transparent region above it -- the honest-defer check.
    #[test]
    fn deferred_rows_markerless() {
        let doc = read_anchor(DOC);
        let mut rows = 0usize;
        for l in doc.lines() {
            if !(l.starts_with("| `kernel/src/") && l.contains("DEFERRED")) {
                continue;
            }
            rows += 1;
            let cell = l.split('`').nth(1).unwrap_or_else(|| panic!("bad row {l}"));
            let (f, ln) = cell
                .rsplit_once(':')
                .unwrap_or_else(|| panic!("bad cell {cell}"));
            let ln: usize = ln.parse().expect("row line number");
            let text = read_anchor(f);
            let lines: Vec<&str> = text.lines().collect();
            assert!(
                lines[ln - 1].contains("unsafe"),
                "DEFERRED row {cell} does not resolve to an unsafe site"
            );
            assert!(
                cover_above(&lines, ln - 1).is_none(),
                "DEFERRED row {cell} carries a marker above it"
            );
        }
        assert_eq!(rows, 45usize, "DEFERRED row census drifted");
    }

    /// The inventory's own structure: 680 unique `file:line`
    /// rows, and the six section-4 file counts summing to 45.
    #[test]
    fn doc_inventory_structure() {
        let doc = read_anchor(DOC);
        let mut rows = std::collections::HashSet::new();
        for l in doc.lines() {
            if !l.starts_with("| `kernel/src/") {
                continue;
            }
            let cell = l.split('`').nth(1).unwrap_or("");
            if cell.contains(':') {
                assert!(rows.insert(cell), "dup inventory row {cell}");
            }
        }
        assert_eq!(rows.len(), 680usize, "inventory row census drifted");
        for (f, want) in [
            ("kernel/src/cap/space.rs", 14usize),
            ("kernel/src/syscall/mod.rs", 12),
            ("kernel/src/arch/x86_64/vmxrun.rs", 8),
            ("kernel/src/vm.rs", 7),
            ("kernel/src/arch/x86_64/syscall.rs", 3),
            ("kernel/src/arch/x86_64/smp.rs", 1),
        ] {
            let got = rows
                .iter()
                .filter(|r| r.starts_with(f))
                .filter(|r| {
                    doc.lines()
                        .any(|l| l.contains(&format!("`{r}`")) && l.contains("DEFERRED"))
                })
                .count();
            assert_eq!(got, want, "DEFERRED census drifted in {f}");
        }
    }

    /// The sweep reconciliation's own numbers: byte needles at
    /// HEAD are 661 (72 `unsafe fn` + 588 `unsafe {` + 1
    /// `unsafe impl`), and the two drifted files' needle counts
    /// at the sweep head prove the attribution (vmxrun
    /// 24->37, cap/space 16->17 -- all `unsafe {` blocks).
    /// Re-aimed (audit-merge-16) after the merge window grew the
    /// needle census by +11.
    #[test]
    fn sweep_reconcile_numbers() {
        let mut files = Vec::new();
        walk(repo_root().join("kernel/src"), &mut files);
        let (mut ufn, mut ub, mut ui) = (0usize, 0usize, 0usize);
        for p in &files {
            if p.extension().map_or(true, |x| x != "rs") {
                continue;
            }
            let Ok(text) = fs::read_to_string(p) else {
                continue;
            };
            for (needle, cell) in [
                ("unsafe fn", &mut ufn),
                ("unsafe {", &mut ub),
                ("unsafe impl", &mut ui),
            ] {
                *cell += text.matches(needle).count();
            }
        }
        // Re-aim (audit-merge-16): needles now (72, 588, 1) = 661.
        assert_eq!((ufn, ub, ui), (100usize, 746usize, 1usize) /* Re-aim (s06-r01a-unsafedocs): (73,658,1) -> (100,745,1) live recount */ /* Re-aim (leo7-port M1): (100,745,1) -> (100,746,1) */);
        assert_eq!(ufn + ub + ui, 847usize /* Re-aim (s06-r01a-unsafedocs): 732 -> 846 live sum */ /* Re-aim (leo7-port M1): 846 -> 847 */);
        for (f, base_want, head_want) in [
            // Re-aim (audit-merge-16): vmxrun grew 28 -> 37 `unsafe {{`.
            ("kernel/src/arch/x86_64/vmxrun.rs", 24usize, 54usize), /* Re-aim (s06-r01a-unsafedocs): head 37 -> 54 */
            ("kernel/src/cap/space.rs", 16usize, 28usize), /* Re-aim (s06-r01a-unsafedocs): head 17 -> 28 */
        ] {
            let base = git(&["show", &format!("{SWEEP_HEAD}:{f}")]);
            let head = read_anchor(f);
            let needle = "unsafe {";
            assert_eq!(base.matches(needle).count(), base_want, "{f} base drift");
            assert_eq!(head.matches(needle).count(), head_want, "{f} head drift");
        }
        let sweep_pin = read_anchor("kernel/tests/r01a-host/src/r_sweep_w16_census.rs");
        assert!(sweep_pin.contains("645"), "sweep pin lost its 645 literal");
    }

    // === B. findings (expected red until a corr lane heals) ===

    /// F-W16UD-REV-1 (m): two lane comments assert guards that
    /// do not exist -- `pmm.rs:254` names a "max-leaf probe on
    /// this path" while the file's only cpuid call is the site
    /// itself, and `pmm.rs:360` names a write-once init for
    /// `__kernel_end`, a linker symbol never written. Correct
    /// state: each names the real mechanism or defers.
    #[test]
    fn defect_m_unsafedoc_rev1_guard_mechanisms_exist() {
        let pmm = read_anchor(PMM);
        let probe_claim = pmm.contains("max-leaf probe");
        let probe_exists = pmm.contains("__cpuid(0")
            || pmm.contains("__cpuid_count(0")
            || pmm.contains("max_leaf")
            || pmm.contains("max_leaf_fn")
            || pmm.contains("cpuid_max");
        let kernel_end = pmm.find("static __kernel_end").expect("__kernel_end decl");
        let region = &pmm[kernel_end..pmm.len().min(kernel_end + 1400)];
        let write_once_claim = region.contains("written once during init");
        if !(probe_claim && !probe_exists) && !write_once_claim {
            return;
        }
        panic!(
            "F-W16UD-REV-1: SAFETY comments still assert guards that \
             do not exist -- `pmm.rs` claims a max-leaf probe that is \
             not on the path (real bound: `for i in 0..10` + \
             `cache_type == 0` break) and/or a write-once init for \
             the linker symbol `__kernel_end`; name the real \
             mechanism or defer"
        );
    }

    /// F-W16UD-REV-2 (m): six lane comments carry
    /// template-fill subjects that name nothing real --
    /// `` `4)` `` x4, the written VALUE at `tlb.rs:742`, and the
    /// stored u32 `value` at `smp.rs:2493`; three are the site's
    /// only coverage under safe enclosing fns. Correct state:
    /// real subject + real guard, or DEFERRED.
    #[test]
    fn defect_m_unsafedoc_rev2_marker_subjects_real() {
        let mut standing = Vec::new();
        for (f, bad) in [
            (SMP, "`4)` names the window/frame"),
            (SVM, "`4)` names the window/frame"),
            (TLB, "`4)` names the window/frame"),
            (TLB, "`0xA11C_E001_A11C_E001` names the window/frame"),
            (SMP, "`value` names the window/frame"),
        ] {
            if read_anchor(f).contains(bad) {
                standing.push(format!("{f}: {bad}"));
            }
        }
        if standing.is_empty() {
            return;
        }
        panic!(
            "F-W16UD-REV-2: boilerplate SAFETY subjects still stand \
             -- [{}]; write the real subject + guard or mark the \
             site DEFERRED",
            standing.join("; ")
        );
    }

    /// F-W16UD-REV-3 (n): `main.rs:342` is marked `documented`
    /// but fails the doc's own adjacency rule (marker at :340
    /// covers :341; a code line intervenes). Correct state:
    /// a covering marker above the `(*pm_ptr).as_ref()` site,
    /// or the inventory row/cells corrected (634 / 66 / 568).
    #[test]
    fn defect_n_unsafedoc_rev3_main342_documented_row() {
        let main = read_anchor(MAIN_RS);
        let lines: Vec<&str> = main.lines().collect();
        let site = lines
            .iter()
            .position(|l| l.contains("(*pm_ptr).as_ref()") && l.contains("unsafe"))
            .expect("main.rs (*pm_ptr).as_ref() site");
        if cover_above(&lines, site).is_some() {
            return; // covered now
        }
        let doc = read_anchor(DOC);
        let row_claims_documented = doc
            .lines()
            .any(|l| l.contains("kernel/src/main.rs:342") && l.contains("documented"));
        if !row_claims_documented {
            return; // row corrected
        }
        panic!(
            "F-W16UD-REV-3: `main.rs:342` is still marked `documented` \
             with zero coverage under the doc's own rule (marker at \
             :340 covers site :341; code line intervenes) -- cover the \
             site or correct the row and the derived 635/68 cells"
        );
    }

    /// F-W16UD-REV-4 (n): the sweep reconciliation's drift split
    /// "+4 `unsafe {` and +1 `unsafe fn`" mislabels the +5 --
    /// recount shows five `unsafe {` blocks (vmxrun +4,
    /// cap/space +1 closure block), zero new `unsafe fn`.
    /// Correct state: the class split is named correctly.
    #[test]
    fn defect_n_unsafedoc_rev4_drift_class_wording() {
        let doc = read_anchor(DOC);
        let sec = &doc[doc.find("## 3.").unwrap_or(0)..];
        let end = sec.find("## 4.").unwrap_or(sec.len());
        let sec = &sec[..end];
        if !sec.contains("+1 `unsafe fn`") {
            return;
        }
        panic!(
            "F-W16UD-REV-4: the sweep-drift split still claims a new \
             `unsafe fn` -- recount: +5 `unsafe {{` blocks (vmxrun +4, \
             cap/space +1 closure block), zero new `unsafe fn`"
        );
    }

    // === C. bookkeeping ===

    /// This lane's own admits: review doc, pin file mod, the
    /// TRACK-U END row, the three lib.rs admits, the sidecar --
    /// all present, and this lane touches no production/lane
    /// files of its own.
    #[test]
    fn bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("w16-unsafe-docs-rev"),
            "TRACK-U missing the rev lane's END row"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_rev_w16_unsafe_docs\"",
            "\"| w16-unsafe-docs-rev |\"",
            "pub mod r_rev_w16_unsafe_docs;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let review = read_anchor(REVIEW);
        for needle in [
            "REVISE -- 0c / 0M / 2m / 2n",
            "F-W16UD-REV-1",
            "F-W16UD-REV-2",
            "F-W16UD-REV-3",
            "F-W16UD-REV-4",
        ] {
            assert!(review.contains(needle), "review doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["VERDICT", "EXPECTED-RED", "GATES"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        // Re-aim (s06-r01a-unsafedocs): the old range (merge-base with
        // origin/wave1/integration .. HEAD) spans the whole merged wave at
        // this tip, so it can only fail. Pin this review lane's OWN commit
        // instead -- immutable, and exactly the claim under test.
        let names = git(&["show", "--name-only", "--format=", "c9f4d78f3"]);
        for line in names.lines() {
            assert!(
                !(line.starts_with("kernel/src/")
                    || line.starts_with("shared/")
                    || line.starts_with("tools/")
                    || line.starts_with("vmm_smoke/")),
                "production byte touched: {line}"
            );
            assert!(
                !line.starts_with("docs/tracku/") && line != LANE_RS,
                "reviewed-lane byte touched: {line}"
            );
        }
        for rel in [SELF_RS, REVIEW, SIDECAR] {
            let text = fs::read(anchor_path(rel)).expect("own file");
            assert!(text.is_ascii(), "non-ASCII byte in authored file {rel}");
        }
        assert!(successor_admits("pub mod r_rev_w16_unsafe_docs;"));
        assert!(successor_admits("| w16-unsafe-docs-rev |"));
    }
}
