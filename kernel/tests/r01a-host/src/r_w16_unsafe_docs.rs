//! Lane `w16-unsafe-docs` pins -- closes REVIEW-REVISAO1's **m-3** debt
//! class: the kernel's `unsafe` surface had no systematic SAFETY-comment
//! inventory. The lane enumerates every `unsafe` site in `kernel/src`
//! (680 keyword-position sites), writes `// SAFETY:` justifications at
//! the 567 sites whose invariant is mechanically derivable from the
//! adjacent code, and marks the remaining 45 DEFERRED in
//! `docs/tracku/W16_UNSAFE_DOCS.md` -- a wrong SAFETY comment is worse
//! than none. Zero mechanism changes: every `kernel/src` diff byte is a
//! comment line.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::path::PathBuf;

    const DOC: &str = "docs/tracku/W16_UNSAFE_DOCS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/w16-unsafe-docs.cmd.txt";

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

    /// Byte-needle census over kernel/src -- UTF-16 tolerant the same
    /// way the sweep census is (kernel/src/test.rs is UTF-16 and
    /// contributes zero hits). Returns (files, `unsafe fn`,
    /// `unsafe extern "C" fn`, `unsafe extern "C" {`, `unsafe {`,
    /// `unsafe impl`, `#[unsafe(`).
    fn unsafe_site_census() -> (usize, usize, usize, usize, usize, usize, usize) {
        let mut files = Vec::new();
        walk(repo_root().join("kernel/src"), &mut files);
        let (mut n, mut ufn, mut uefn, mut ueb, mut ub, mut ui, mut ua) =
            (0usize, 0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
        for p in &files {
            if p.extension().map_or(true, |x| x != "rs") {
                continue;
            }
            n += 1;
            let text = fs::read(p).expect("rs unreadable");
            for (needle, cell) in [
                (b"unsafe fn".as_slice(), &mut ufn),
                (b"unsafe extern \"C\" fn".as_slice(), &mut uefn),
                (b"unsafe extern \"C\" {".as_slice(), &mut ueb),
                (b"unsafe {".as_slice(), &mut ub),
                (b"unsafe impl".as_slice(), &mut ui),
                (b"#[unsafe(".as_slice(), &mut ua),
            ] {
                *cell += text.windows(needle.len()).filter(|w| *w == needle).count();
            }
        }
        (n, ufn, uefn, ueb, ub, ui, ua)
    }

    /// The keyword-position census this lane's doc commits: 680 sites
    /// = 578 `unsafe {}` + 71 `unsafe fn` + 8 `unsafe extern "C" fn` +
    /// 3 `unsafe extern "C" {}` + 1 `unsafe impl` + 19 `#[unsafe(...)]`
    /// attrs over 248 files. The sweep cell's byte needles
    /// (`unsafe fn`+`unsafe {`+`unsafe impl` = 650 at this base) are a
    /// strict subset -- the divergence story lives in the doc's §3.
    #[test]
    fn unsafe_site_census_at_lane_truth() {
        let (files, ufn, uefn, ueb, ub, ui, ua) = unsafe_site_census();
        assert_eq!(
            (files, ufn, uefn, ueb, ub, ui, ua),
            (248usize, 72usize, 8usize, 3usize, 588usize, 1usize, 19usize),
            "kernel/src unsafe census drifted from the lane census"
        );
        // Re-aim (merge audit-16): +1 unsafe fn and +10 unsafe {} blocks
        // landed markerless through the pf/producer merges -> 691 total.
        assert_eq!(ufn + uefn + ueb + ub + ui + ua, 691, "site total drifted");
    }

    /// The documented/undocumented split plus the pattern the lane
    /// commits to: every `// SAFETY:`/`// Safety:` line comment in
    /// kernel/src is followed -- through blank, comment, or attribute
    /// lines only -- by a line carrying an `unsafe` keyword position
    /// (`unsafe fn` / `unsafe {` / `unsafe extern` / `unsafe impl` /
    /// `#[unsafe(` -- attribute lines count, since `#[unsafe(...)]`
    /// is itself a site). The only loose markers are six pre-existing
    /// ones this lane did not write: four inside unsafe-block spans and
    /// two block-level preambles, each pinned by file + marker text so
    /// the set stays exact under line drift.
    #[test]
    fn safety_markers_cite_adjacent_unsafe() {
        const EXEMPT: &[(&str, &str)] = &[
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
        let mut files = Vec::new();
        walk(repo_root().join("kernel/src"), &mut files);
        files.sort();
        let mut markers = 0usize;
        let mut loose: Vec<String> = Vec::new();
        for p in &files {
            if p.extension().map_or(true, |x| x != "rs") {
                continue;
            }
            let rel = p
                .strip_prefix(repo_root())
                .unwrap()
                .to_string_lossy()
                .to_string();
            let text = match fs::read_to_string(p) {
                Ok(t) => t,
                Err(_) => continue, // UTF-16 file -- no SAFETY needles
            };
            let lines: Vec<&str> = text.lines().collect();
            for (i, l) in lines.iter().enumerate() {
                let t = l.trim_start();
                if !t.starts_with("// SAFETY:")
                    && !t.starts_with("// Safety:")
                    && !t.starts_with("/// SAFETY:")
                    && !t.starts_with("/// Safety:")
                {
                    continue;
                }
                markers += 1;
                let mut j = i + 1;
                let mut ok = false;
                while j < lines.len() {
                    let s = lines[j].trim_start();
                    if s.contains("#[unsafe(") {
                        ok = true;
                        break;
                    }
                    if s.is_empty() || s.starts_with("//") || s.starts_with("#[") {
                        j += 1;
                        continue;
                    }
                    ok = s.contains("unsafe fn")
                        || s.contains("unsafe {")
                        || s.contains("unsafe extern")
                        || s.contains("unsafe impl")
                        || s.contains("#[unsafe(")
                        || s.starts_with("unsafe ");
                    break;
                }
                if !ok {
                    if EXEMPT.iter().any(|(f, m)| rel == *f && t.starts_with(m)) {
                        continue;
                    }
                    loose.push(format!("{rel}:{} {t}", i + 1));
                }
            }
        }
        // Re-aim (merge audit-16): merges net -1 marker line -> 585.
        assert_eq!(markers, 585usize, "SAFETY marker census drifted");
        assert!(
            loose.is_empty(),
            "SAFETY comment without an adjacent unsafe site: {loose:?}"
        );
    }

    /// The lane doc: inventory table rows, DEFERRED rows, and the
    /// debt-class summary cells.
    #[test]
    fn unsafe_docs_doc_cells() {
        let doc = read_anchor(DOC);
        let rows = doc
            .lines()
            .filter(|l| {
                l.starts_with("| `kernel/src/")
                    && l.ends_with('|')
                    && l.split('|').nth(1).map_or(false, |cell| cell.contains(':'))
            })
            .count();
        assert_eq!(rows, 680, "inventory row census drifted");
        let deferred = doc.lines().filter(|l| l.contains("| DEFERRED -- ")).count();
        assert_eq!(deferred, 45, "DEFERRED census drifted");
        for needle in [
            "**total sites** | **680**",
            /* Re-aim (corr-w16-unsafe-docs): F-W16UD-REV-3 -- the pre-lane
               cell was really 66, not 68 (amd_vi:279 is lane-covered via
               its enclosing-fn contract; main.rs:342 is uncovered). */
            "documented pre-lane | 66",
            /* Re-aim (corr-w16-unsafe-docs): F-W16UD-REV-3 -- lane-covered
               is 567 marker-adjacent + amd_vi:279 via lane contract = 568. */
            "documented by this lane's `// SAFETY:` comments | 568",
            /* Re-aim (corr-w16-unsafe-docs): F-W16UD-REV-3 -- strict
               adjacency total is 634 (66 + 568), 1 site uncovered. */
            "**documented total** | **634**",
            "DEFERRED | 45",
            "Reconciliation vs the sweep census cell (645)",
        ] {
            assert!(doc.contains(needle), "doc missing {needle}");
        }
    }

    /// Lane bookkeeping: TRACK-U END row, lib.rs END decl + both sorted
    /// admits, the lane doc + sidecar exist, and no lane-identifying
    /// marker ever reached a production or wire-surface source.
    #[test]
    fn unsafe_docs_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| w16-unsafe-docs |") || successor_admits(last_row),
            "the w16-unsafe-docs row is not at END"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_w16_unsafe_docs;" || successor_admits(last_mod),
            "the r_w16_unsafe_docs decl is not at END"
        );
        assert!(
            lib.contains("pub mod r_w16_unsafe_docs;"),
            "END decl missing"
        );
        assert!(
            successor_admits("pub mod r_w16_unsafe_docs;"),
            "MODS admit missing"
        );
        assert!(
            successor_admits("| w16-unsafe-docs |"),
            "ROWS admit missing"
        );
        for path in [DOC, SIDECAR] {
            assert!(anchor_path(path).is_file(), "missing {path}");
        }
        // Zero wire-surface bytes: no lane marker inside production trees.
        for dir in [
            "kernel/src",
            "shared/src",
            "init/src",
            "bootloader/src",
            "vmm_smoke/src",
        ] {
            let mut files = Vec::new();
            walk(repo_root().join(dir), &mut files);
            for path in &files {
                let body = std::fs::read_to_string(path).unwrap_or_default();
                for tag in ["w16-unsafe-docs", "w16_unsafe_docs", "W16_UNSAFE_DOCS"] {
                    assert!(
                        !body.contains(tag),
                        "lane marker {tag} inside wire-surface file {path:?}"
                    );
                }
            }
        }
    }
}
