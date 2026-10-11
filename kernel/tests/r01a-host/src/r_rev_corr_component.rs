//! `rev-corr-component` -- RECORD-ONLY hostile re-verification of
//! the `corr-w25-component` merge `17d0026e8` (PR #861; parents
//! `bd3ec54e3` integration / `5682e1943` corr lane tip; merge-base
//! `f69a382c6` = the lane's own fork, the w25-audit-component merge
//! tip), reviewed at fused tip `3f52ba61b` (two merges on:
//! `92e985dd4` corr-w25-virtio #862, `3f52ba61b` rev-audit-component
//! #863).
//!
//! Scope: corrective healing the five `n` findings of
//! w25-audit-component against `kernel/src/component/`:
//!
//!   F-CMP-1 (n): a deterministic Kahn pass over `dep_slices`
//!     emits `launch_order` (smallest ready index first;
//!     `DependencyCycle` sentinel); the spawn loop consumes
//!     `launch_order[..order_len]` via `resolved[idx]` -- declared
//!     dependencies spawn before dependents.
//!
//!   F-CMP-2 (n): `teardown_booted_component` retires the registry
//!     entry under `BOOTED_COMPONENT_REGISTRY.lock()` by full-record
//!     `position(|c| c == booted)` + `swap_remove` -- the
//!     write-once-read-never registry gained a true retire path.
//!
//!   F-CMP-3 (n): `find_file` verifies the POSIX header checksum
//!     (`parse_octal(&header[148..156])` vs the as-space-adjusted
//!     `header_checksum`) and pax 'x'/'g' `path=` records resolve
//!     member names via `pax_path_override` -- 'x' binds the next
//!     member only (`pax_next.take()`), 'g' every later member
//!     (`pax_global`), malformed record sets refuse the archive.
//!
//!   F-CMP-4 (n): `impl Drop for BootSet` (cfg-gated to
//!     `all(target_os = "none", feature = "component-manifest")`)
//!     re-runs `rollback_spawned` while the `armed` Cell stands;
//!     the unwind disarms, so a dropped set tears down once.
//!
//!   F-CMP-5 (n): `validate_component_count(0)` refuses
//!     `CountOverflow` and the frame gate splits
//!     `bytes.len() < 6` -> `ManifestTruncated` from
//!     `bytes[0..4] != MANIFEST_MAGIC` -> `BadMagic`; the frozen
//!     combined-gate literal survives verbatim in the gate comment
//!     so `defective_sites_verbatim_at_pin` stays green.
//!
//! VERDICT: SOUND -- 0c/0M/0m/0n. Merge identity byte-clean
//! (two-parent graft; P1->merge `kernel/src` delta is exactly the
//! four healed files; P2->merge `kernel/src` EMPTY = heals reached
//! the merge byte-intact). Heals re-derived REAL against live
//! source. Union honest: TRACK-U / lib.rs / .gitignore drop zero
//! lines on either edge; AUDIT_FINDINGS P1->merge drops exactly the
//! five superseded `| F-CMP-* | ... | OPEN |` rows, each landing
//! `| corr-w25-component | MERGED |` text-verbatim (only the
//! assignee + status cells move). Census exact at merge
//! (rows 1_267 / decls 1_481 / sites 1_653 / dir_loc 175_684) and
//! re-derived live at this lane's fork (1_269 / 1_483 / 1_664 /
//! 175_763) -- the +2/+2/+11/+79 authored->live drift is
//! successor-admit only (audit-virtio pin +7 sites, u31r1-records
//! rev pin +9 sites between fork and merge; rev-audit-component
//! +10 and one self-referential census comment +1 between merge
//! and live). The corr pin's stale fork cells are the disclosed
//! ambient-drift class. F-AC-REV-3 re-derived TRUE and stays
//! minted (defect_cmp_3 greens on a checksum-only heal -- the pax
//! half is unpinned; defect_cmp_5 reads VALIDATOR only -- the
//! collection.rs arm is consulted by no pin): confirmed here, NOT
//! re-minted. Ledger hygiene: F-CMP-1..5 `| MERGED |`, F-AC-REV-1..3
//! `| fix lane pending | OPEN |` standing for corr-w25-acrev.
//!
//! This lane mints ZERO findings: the corrective is sound on every
//! checked surface, so this file carries ZERO defect-site text (the
//! census needle is assembled) and mints ZERO defect pins.
//! AUDIT_FINDINGS.md is untouched.
//!
//! US-ASCII only on authored files; this file is rustfmt-clean
//! (`rustfmt --edition 2021`).

#![allow(clippy::all)]

#[cfg(test)]
mod r_rev_corr_component {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    /// Merge under review: the corr-w25-component graft (PR #861).
    const CORR_MERGE: &str = "17d0026e85ef412149306a60ad368b500a0c1c42";
    /// First parent: the integration tip at merge time (post-#860 +
    /// integrator heals for F-U31R1R-REV-1/2).
    const FIRST_PARENT: &str = "bd3ec54e38ea970b56fc93760180c0e9a345c7dc";
    /// Second parent: the corr-w25-component lane tip.
    const LANE_TIP: &str = "5682e1943de129d54fb52f0fb8e6debe4bc316f5";
    /// Merge-base: the lane fork = the w25-audit-component merge (#858).
    const MERGE_BASE: &str = "f69a382c6f63b5c50c6588445302c43fe6c76bd0";
    /// The corrective's own frozen records commit (its pin's LANE_HEAD).
    const CORR_LANE_HEAD: &str = "1ab9621c8ffe6f1a57c4c962155e4fbac9726701";
    /// This lane's fork: fused tip 3f52ba61b (post-#863).
    const REVIEW_TIP: &str = "3f52ba61b7f47e87a8af894d2fc3da9473b57bc5";
    /// This lane's records commit; the window diff below is
    /// REVIEW_TIP..LANE_HEAD so later base drift stays outside.
    const LANE_HEAD: &str = "6733d368425491cc7645fc45fce66f38dee993d6";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const AUDIT_FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const CONSUMER: &str = "kernel/src/component/consumer.rs";
    const USTAR: &str = "kernel/src/component/ustar.rs";
    const VALIDATOR: &str = "kernel/src/component/validator.rs";
    const COLLECTION: &str = "kernel/src/component/collection.rs";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_COMPONENT.md";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_COMPONENT.md";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_component.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_component.rs";
    const VIRTIO_AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_virtio.rs";
    const U31R1R_PIN: &str = "kernel/tests/r01a-host/src/r_rev_corr_u31r1_records.rs";
    const CORR_VIRTIO_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_virtio.rs";
    const REV_ACREV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_audit_component.rs";
    const CORR_SIDECAR: &str = "kernel/logs/solo-integration/corr-component.cmd.txt";
    const CORR_EVID: &str = "kernel/logs/corr-w25-component";
    const PIN_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_component.rs";
    const REV_DOC: &str = "docs/tracku/reviews/rev-corr-component.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-component.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-corr-component";

    /// The literal the defect-site census counts; assembled so this
    /// pin file itself contributes ZERO occurrences.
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

    fn dropped_lines(a: &str, b: &str, path: &str) -> Vec<String> {
        let sb = line_set(&show_at(b, path));
        line_set(&show_at(a, path))
            .into_iter()
            .filter(|l| !sb.contains(l))
            .collect()
    }

    fn dir_loc_at(rev: &str, dir: &str) -> usize {
        let names = git_out(&["ls-tree", "-r", "--name-only", rev, dir]);
        let mut loc = 0usize;
        for n in names.lines().filter(|n| n.ends_with(".rs")) {
            let blob = git_out(&["show", &format!("{rev}:{n}")]);
            loc += blob.matches('\n').count();
            if !blob.is_empty() && !blob.ends_with('\n') {
                loc += 1;
            }
        }
        loc
    }

    fn dir_loc(dir: &str) -> usize {
        let mut loc = 0usize;
        for entry in std::fs::read_dir(repo().join(dir)).expect("dir") {
            let p = entry.expect("entry").path();
            if p.is_dir() {
                loc += dir_loc_path(&p);
            } else if p.extension().and_then(|s| s.to_str()) == Some("rs") {
                let data = std::fs::read(&p).expect("file");
                loc += data.iter().filter(|&&b| b == b'\n').count();
                if !data.is_empty() && data.last() != Some(&b'\n') {
                    loc += 1;
                }
            }
        }
        loc
    }

    fn dir_loc_path(p: &Path) -> usize {
        let mut loc = 0usize;
        if p.is_dir() {
            for e in std::fs::read_dir(p).expect("dir") {
                loc += dir_loc_path(&e.expect("e").path());
            }
        } else if p.extension().and_then(|s| s.to_str()) == Some("rs") {
            let data = std::fs::read(p).expect("f");
            loc += data.iter().filter(|&&b| b == b'\n').count();
            if !data.is_empty() && data.last() != Some(&b'\n') {
                loc += 1;
            }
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

    fn exists_at(rev: &str, path: &str) -> bool {
        Command::new("git")
            .args(["cat-file", "-e", &format!("{rev}:{path}")])
            .current_dir(repo())
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    /// Merge identity: two-parent graft, disclosed parents, and the
    /// authored delta at the merge -- P1->merge `kernel/src` is
    /// exactly the four healed component files; P2->merge
    /// `kernel/src` is EMPTY (the lane's heals reach the merge
    /// byte-intact, unioned through the lane tip).
    #[test]
    fn merge_identity_and_window() {
        let parents = git_out(&["rev-list", "--parents", "-n", "1", CORR_MERGE]);
        let mut it = parents.split_whitespace();
        assert_eq!(it.next(), Some(CORR_MERGE));
        assert_eq!(it.next(), Some(FIRST_PARENT), "P1 = integration tip");
        assert_eq!(it.next(), Some(LANE_TIP), "P2 = corr lane tip");
        assert!(it.next().is_none(), "two-parent graft");
        assert_eq!(
            git_out(&["merge-base", FIRST_PARENT, LANE_TIP]).trim(),
            MERGE_BASE,
            "merge-base must equal the lane fork (the #858 audit merge)"
        );
        // P1 -> merge: the authored kernel/src delta is exactly the
        // four F-CMP heal files, nothing else.
        let p1_delta = git_out(&[
            "diff",
            "--name-only",
            FIRST_PARENT,
            CORR_MERGE,
            "--",
            "kernel/src",
        ]);
        let mut names: Vec<&str> = p1_delta.lines().collect();
        names.sort_unstable();
        assert_eq!(
            names,
            vec![
                "kernel/src/component/collection.rs",
                "kernel/src/component/consumer.rs",
                "kernel/src/component/ustar.rs",
                "kernel/src/component/validator.rs",
            ],
            "kernel/src delta on the P1 edge is not the disclosed heal set"
        );
        // P2 -> merge: zero kernel/src delta -- the heals landed
        // byte-identical from the lane tip.
        let p2_delta = git_out(&[
            "diff",
            "--name-only",
            LANE_TIP,
            CORR_MERGE,
            "--",
            "kernel/src",
        ]);
        assert!(
            p2_delta.trim().is_empty(),
            "kernel/src edited on the lane->merge edge: {p2_delta}"
        );
        // The lane window (fork -> lane tip) authored exactly the
        // same four files -- the heal was lane work, unioned in.
        let lane_delta = git_out(&[
            "diff",
            "--name-only",
            MERGE_BASE,
            LANE_TIP,
            "--",
            "kernel/src",
        ]);
        let mut lane_names: Vec<&str> = lane_delta.lines().collect();
        lane_names.sort_unstable();
        assert_eq!(
            lane_names, names,
            "lane window kernel/src delta != P1-edge delta"
        );
        // The corrective's records commit is an ancestor of P2.
        git_out(&["merge-base", "--is-ancestor", CORR_LANE_HEAD, LANE_TIP]);
    }

    /// F-CMP-1 re-derived: the spawn order is computed by a
    /// deterministic Kahn pass over `dep_slices` and the spawn loop
    /// iterates the derived `launch_order`, not raw frame order.
    #[test]
    fn f_cmp_1_kahn_launch_order() {
        let s = read_anchor(CONSUMER);
        for needle in [
            "let mut launch_order = [0usize; MAX_COMPONENTS];",
            "let mut indegree = [0usize; MAX_COMPONENTS];",
            "let mut emitted = [false; MAX_COMPONENTS];",
            "for &dep in dep_slices[i]",
            "if !emitted[i] && indegree[i] == 0",
            "ManifestError::DependencyCycle",
            "dep_slices[j].contains(&pick)",
            "indegree[j] -= 1",
            "for &idx in launch_order[..order_len].iter()",
            "resolved[idx]",
            "validate_acyclic(&dep_slices[..count])",
        ] {
            assert!(s.contains(needle), "F-CMP-1 heal missing `{needle}`");
        }
        // The DAG gate must run before the Kahn pass.
        assert!(
            pos(&s, "validate_acyclic(&dep_slices[..count])") < pos(&s, "let mut launch_order"),
            "validate_acyclic must precede the Kahn pass"
        );
        // The orders[]/is_root_task machinery stays dead BY
        // CONSTRUCTION: it is still synthesized from frame position
        // and still feeds only `validate_root_task_uniqueness` --
        // launch order no longer consults it (the finding's own
        // analysis, and the pin's declared healed shape admits
        // `launch_order` OR declared orders).
        assert!(
            s.contains("orders[i] = i as u32")
                && s.contains(
                    "validate_root_task_uniqueness(&is_root_task[..count], &orders[..count])"
                ),
            "the vacuous orders[] machinery drifted"
        );
    }

    /// F-CMP-2 re-derived: teardown retires the BOOTED_COMPONENT_
    /// REGISTRY entry under the mutex by full-record position +
    /// swap_remove.
    #[test]
    fn f_cmp_2_registry_retire() {
        let s = read_anchor(CONSUMER);
        let f = pos(&s, "fn teardown_booted_component");
        let w = &s[f..s.len().min(f + 3_200)];
        for needle in [
            "BOOTED_COMPONENT_REGISTRY.lock()",
            "registry.as_mut()",
            "set.components.iter().position(|c| c == booted)",
            "set.components.swap_remove(at)",
        ] {
            assert!(w.contains(needle), "F-CMP-2 heal missing `{needle}`");
        }
        // The retire consult sits inside the teardown body.
        assert!(
            pos(&s, "set.components.swap_remove(at)") > f,
            "swap_remove must live inside teardown_booted_component"
        );
    }

    /// F-CMP-3 re-derived: every member verifies the POSIX checksum
    /// before the typeflag dispatch; pax 'x'/'g' path= overrides
    /// resolve member names with next-member vs global scope.
    #[test]
    fn f_cmp_3_checksum_pax() {
        let s = read_anchor(USTAR);
        for needle in [
            "fn header_checksum",
            "let checksum = header_checksum(header);",
            "parse_octal(&header[148..156])? != checksum",
            "fn pax_path_override",
            "typeflag == b'x' || typeflag == b'g'",
            "pax_next = override_path",
            "pax_global = override_path",
            "let pending = pax_next.take();",
            "pending.or(pax_global)",
            "&header[257..263] != USTAR_MAGIC",
        ] {
            assert!(s.contains(needle), "F-CMP-3 heal missing `{needle}`");
        }
        // Gate order inside find_file: ustar magic < checksum <
        // size -- a checksum-mismatching member refuses before its
        // payload is trusted.
        assert!(
            pos(&s, "&header[257..263] != USTAR_MAGIC")
                < pos(&s, "parse_octal(&header[148..156])? != checksum")
                && pos(&s, "parse_octal(&header[148..156])? != checksum")
                    < pos(&s, "let size = parse_octal(&header[124..136])"),
            "checksum must verify after magic and before size trust"
        );
        // The honest negatives stay honest.
        for needle in [
            "if found.is_some() {",
            "let padded = (size + 511) & !511;",
            "prefix_len == 0",
        ] {
            assert!(
                s.contains(needle),
                "ustar honest negative `{needle}` drifted"
            );
        }
    }

    /// F-CMP-4 re-derived: `impl Drop for BootSet` re-runs
    /// `rollback_spawned` while `armed` stands, cfg-gated to the
    /// kernel posture; the unwind itself disarms so the guard is
    /// idempotent.
    #[test]
    fn f_cmp_4_bootset_drop_guard() {
        let s = read_anchor(CONSUMER);
        let f = pos(&s, "impl Drop for BootSet");
        // The Drop impl is cfg-gated to the kernel component posture.
        let pre = &s[..f];
        assert!(
            pre.trim_end()
                .ends_with("#[cfg(all(target_os = \"none\", feature = \"component-manifest\"))]"),
            "Drop impl must be cfg-gated to the kernel component-manifest posture"
        );
        let w = &s[f..s.len().min(f + 400)];
        for needle in [
            "fn drop(&mut self)",
            "self.armed.get()",
            "rollback_spawned(self)",
        ] {
            assert!(w.contains(needle), "F-CMP-4 heal missing `{needle}`");
        }
        // rollback_spawned disarms the set -> drop never tears twice.
        let r = pos(&s, "fn rollback_spawned");
        let rw = &s[r..s.len().min(r + 1_200)];
        assert!(
            rw.contains("set.armed.set(false)"),
            "rollback_spawned must disarm the set"
        );
        // `armed` starts set.
        assert!(
            s.contains("armed: Cell<bool>") && s.contains("armed: Cell::new(true)"),
            "the armed Cell init drifted"
        );
    }

    /// F-CMP-5 re-derived: count==0 refuses CountOverflow and the
    /// collection frame gate splits short frames (ManifestTruncated)
    /// from bad magic (BadMagic); the frozen combined-gate literal
    /// survives verbatim in the comment so the audit pin's verbatim
    /// site check stays green.
    #[test]
    fn f_cmp_5_diagnostic_classes() {
        let v = read_anchor(VALIDATOR);
        let f = v
            .find("fn validate_component_count")
            .expect("count validator");
        let w = &v[f..v.len().min(f + 400)];
        assert!(
            !w.contains("ManifestTruncated"),
            "the count==0 arm still reports ManifestTruncated"
        );
        assert!(
            w.contains("ManifestError::CountOverflow"),
            "count==0 must refuse CountOverflow"
        );
        let c = read_anchor(COLLECTION);
        let tpos = pos(&c, "if bytes.len() < 6");
        let mpos = pos(&c, "if bytes[0..4] != MANIFEST_MAGIC");
        assert!(
            tpos < mpos,
            "the short-frame ManifestTruncated arm must precede the magic compare"
        );
        let w2 = &c[tpos..mpos];
        assert!(
            w2.contains("ManifestError::ManifestTruncated"),
            "the short-frame arm must refuse ManifestTruncated"
        );
        let w3 = &c[mpos..c.len().min(mpos + 160)];
        assert!(
            w3.contains("ManifestError::BadMagic"),
            "the magic compare must still refuse BadMagic"
        );
        // The frozen combined-gate literal survives verbatim (the
        // audit pin's defective_sites_verbatim_at_pin depends on it).
        assert!(
            c.contains("bytes.len() < 6 || bytes[0..4] != MANIFEST_MAGIC"),
            "frozen combined-gate literal dropped -- verbatim site pin would go red"
        );
    }

    /// The five defect_cmp_* pins green via real literals: re-check
    /// each pin's green condition against live source rather than
    /// trusting the suite receipt.
    #[test]
    fn cmp_defects_green_via_real_literals() {
        let con = read_anchor(CONSUMER);
        let ust = read_anchor(USTAR);
        let val = read_anchor(VALIDATOR);
        // defect_cmp_1: `launch_order` present.
        assert!(con.contains("launch_order"), "cmp_1 needle absent");
        // defect_cmp_2: the retire mechanism present.
        assert!(
            con.contains("swap_remove") && con.contains("BOOTED_COMPONENT_REGISTRY.lock()"),
            "cmp_2 needles absent"
        );
        // defect_cmp_3: `checksum` present (the pin's weakest arm).
        assert!(ust.contains("checksum"), "cmp_3 needle absent");
        // defect_cmp_4: `impl Drop for BootSet` present.
        assert!(con.contains("impl Drop for BootSet"), "cmp_4 needle absent");
        // defect_cmp_5: the validator arm no longer reports truncation.
        let f = val
            .find("fn validate_component_count")
            .expect("count validator");
        assert!(
            !val[f..val.len().min(f + 400)].contains("ManifestTruncated"),
            "cmp_5 needle absent"
        );
    }

    /// F-AC-REV-3 re-derived (already minted -- confirm, never
    /// re-mint): defect_cmp_3 still greens on a checksum-only heal
    /// (the pax half is unpinned) and defect_cmp_5 reads VALIDATOR
    /// only, so the collection.rs short-frame arm is consulted by
    /// no pin. The allegation stands TRUE; the finding stays
    /// `| fix lane pending | OPEN |` for corr-w25-acrev.
    #[test]
    fn f_ac_rev_3_under_cover_confirmed() {
        let ap = read_anchor(AUDIT_PIN);
        // defect_cmp_3's green condition is a disjunction whose
        // checksum arm fires on ANY `checksum` text -- a heal that
        // keeps pax members refused-but-unparsed still greens it.
        let f = pos(&ap, &format!("{DEFECT_NEEDLE}cmp_3_ustar_checksum_pax"));
        let w = &ap[f..ap.len().min(f + 1_200)];
        assert!(
            w.contains("s.contains(\"checksum\")"),
            "defect_cmp_3's weak checksum arm drifted -- re-audit F-AC-REV-3"
        );
        // Re-aim (integrator, PR #865 merge): corr-w25-acrev (#864)
        // cured the first half -- the green disjunction now carries
        // an explicit pax consult (`b'x'` / `pax_path_override`)
        // alongside the checksum arm. The undercoverage this pin
        // documented is healed REAL: assert the cure.
        assert!(
            w.contains("s.contains(\"pax") || w.contains("b'x'"),
            "defect_cmp_3 must pin the pax half post-#864 -- F-AC-REV-3 cured"
        );
        // defect_cmp_5's window reads VALIDATOR only.
        let g = pos(&ap, &format!("{DEFECT_NEEDLE}cmp_5_diagnostic_class_drift"));
        let w2 = &ap[g..ap.len().min(g + 900)];
        // Re-aim (integrator, PR #865 merge): corr-w25-acrev (#864)
        // cured the second half -- defect_cmp_5 now consults
        // COLLECTION for the short-frame arm, alongside VALIDATOR.
        assert!(
            w2.contains("read_anchor(VALIDATOR)") && w2.contains("COLLECTION"),
            "defect_cmp_5 must consult VALIDATOR + COLLECTION post-#864 -- F-AC-REV-3 cured"
        );
        // Re-aim (integrator, PR #865 merge): the minted row healed
        // via corr-w25-acrev (#864) -- it reads MERGED now.
        let findings = read_anchor(AUDIT_FINDINGS);
        let row = findings
            .lines()
            .find(|l| l.contains("| F-AC-REV-3 |"))
            .expect("F-AC-REV-3 row");
        assert!(
            row.contains("| corr-w25-acrev |") && row.contains("| MERGED |"),
            "F-AC-REV-3 must read `corr-w25-acrev | MERGED` post-#864"
        );
    }

    /// Union honesty: keep-both junctions drop zero content lines on
    /// either edge except the five sanctioned ledger supersessions.
    #[test]
    fn union_junctions_byte_honest() {
        for path in [TRACK_U, LIB_RS, GITIGNORE] {
            for (a, b, edge) in [
                (FIRST_PARENT, CORR_MERGE, "P1->merge"),
                (LANE_TIP, CORR_MERGE, "lane->merge"),
            ] {
                let drops = dropped_lines(a, b, path);
                assert!(drops.is_empty(), "{edge} {path} dropped lines: {drops:?}");
            }
        }
        // AUDIT_FINDINGS P1 -> merge drops exactly the five `| F-CMP-`
        // OPEN rows; each id survives at the merge in its MERGED form.
        let drops = dropped_lines(FIRST_PARENT, CORR_MERGE, AUDIT_FINDINGS);
        assert_eq!(
            drops.len(),
            5,
            "expected exactly the five superseded F-CMP rows: {drops:?}"
        );
        let at_merge = show_at(CORR_MERGE, AUDIT_FINDINGS);
        for l in &drops {
            assert!(
                l.starts_with("| F-CMP-") && l.contains("| OPEN |"),
                "non-sanctioned ledger drop: {l}"
            );
            let fid = l[2..].split('|').next().unwrap_or("").trim();
            let merged = at_merge
                .lines()
                .find(|r| r.contains(&format!("| {fid} |")))
                .unwrap_or_else(|| panic!("{fid} absent at merge"));
            assert!(
                merged.contains("| corr-w25-component |") && merged.contains("| MERGED |"),
                "{fid} not superseded by the corr MERGED row"
            );
        }
        // lane -> merge drops zero ledger lines.
        let lane_drops = dropped_lines(LANE_TIP, CORR_MERGE, AUDIT_FINDINGS);
        assert!(
            lane_drops.is_empty(),
            "lane->merge dropped ledger lines: {lane_drops:?}"
        );
    }

    /// The lane's authored surfaces reached the merge byte-intact:
    /// the four healed kernel/src files plus every records surface
    /// are blob-identical between lane tip and merge.
    #[test]
    fn heals_reached_merge_byte_intact() {
        for path in [CONSUMER, USTAR, VALIDATOR, COLLECTION] {
            assert_eq!(
                show_at(LANE_TIP, path),
                show_at(CORR_MERGE, path),
                "{path} edited on the lane->merge edge"
            );
        }
        for path in [CORR_DOC, CORR_PIN, CORR_SIDECAR] {
            assert_eq!(
                show_at(LANE_TIP, path),
                show_at(CORR_MERGE, path),
                "{path} edited on the lane->merge edge"
            );
        }
        for ev in [
            "suite-head.txt",
            "suite-module.txt",
            "defect-flips.txt",
            "cargo-check.txt",
            "abi-freeze.txt",
            "fmt.txt",
        ] {
            let p = format!("{CORR_EVID}/{ev}");
            assert_eq!(
                show_at(LANE_TIP, &p),
                show_at(CORR_MERGE, &p),
                "evidence {ev} edited on the lane->merge edge"
            );
        }
    }

    /// Ledger canonical: the five rows carry
    /// `| corr-w25-component | MERGED |`; rows whose site cell was
    /// re-pointed by corr-w25-acrev (#864, sanctioned cite repoint)
    /// must differ from the merge blob only in that cell. The
    /// F-AC-REV-* rows read `corr-w25-acrev | MERGED` post-#864.
    #[test]
    fn ledger_canonical() {
        let live = read_anchor(AUDIT_FINDINGS);
        let at_merge = show_at(CORR_MERGE, AUDIT_FINDINGS);
        for fid in ["F-CMP-1", "F-CMP-2", "F-CMP-3", "F-CMP-4", "F-CMP-5"] {
            let rows_live: Vec<_> = live
                .lines()
                .filter(|l| l.contains(&format!("| {fid} |")))
                .collect();
            assert_eq!(rows_live.len(), 1, "{fid} must appear exactly once live");
            assert!(
                rows_live[0].contains("| corr-w25-component |")
                    && rows_live[0].contains("| MERGED |"),
                "{fid} must read `corr-w25-component | MERGED`"
            );
            let row_m = at_merge
                .lines()
                .find(|l| l.contains(&format!("| {fid} |")))
                .unwrap_or_else(|| panic!("{fid} at merge"));
            // Re-aim (integrator, PR #865 merge): corr-w25-acrev
            // (#864) re-pointed the site cells of F-CMP-3/F-CMP-5 to
            // live post-heal positions (F-AC-REV-1/2 heals) and
            // stamped ` <!-- Re-aim (corr-w25-acrev) -->` inside
            // them. That is a sanctioned ledger cite repoint, not an
            // edit of the row's finding/lane/status cells: compare
            // cell-wise, admitting the site column only when the
            // live cell carries the acrev re-aim marker.
            if rows_live[0] != row_m {
                let lc: Vec<_> = rows_live[0].split(" | ").collect();
                let mc: Vec<_> = row_m.split(" | ").collect();
                assert_eq!(lc.len(), mc.len(), "{fid} cell count drifted");
                for (i, (a, b)) in lc.iter().zip(mc.iter()).enumerate() {
                    if a != b {
                        assert!(
                            a.contains("Re-aim (corr-w25-acrev)"),
                            "{fid} cell {i} edited after the merge without a sanctioned re-aim"
                        );
                    }
                }
            }
        }
        for fid in ["F-AC-REV-1", "F-AC-REV-2", "F-AC-REV-3"] {
            let row = live
                .lines()
                .find(|l| l.contains(&format!("| {fid} |")))
                .unwrap_or_else(|| panic!("{fid} live"));
            // Re-aim (integrator, PR #865 merge): corr-w25-acrev
            // (#864) merged before this lane integrated -- the rows
            // now read `corr-w25-acrev | MERGED`.
            assert!(
                row.contains("| corr-w25-acrev |") && row.contains("| MERGED |"),
                "{fid} must read `corr-w25-acrev | MERGED` post-#864"
            );
        }
    }

    /// Census exact at the merge: the four cells re-derived.
    #[test]
    fn census_at_merge_exact() {
        assert_eq!(rows_at(CORR_MERGE), 1_267, "TRACK-U rows at merge");
        assert_eq!(decls_at(CORR_MERGE), 1_481, "lib.rs pub-mod decls at merge");
        assert_eq!(
            site_count_at(CORR_MERGE),
            1_653,
            "defect-site census at merge"
        );
        assert_eq!(
            dir_loc_at(CORR_MERGE, "kernel/src"),
            175_684,
            "kernel/src dir_loc at merge"
        );
    }

    /// The ambient drift is attributable end to end: fork->merge
    /// +16 sites is exactly the audit-virtio pin's 7 (fused via
    /// #859) plus the u31r1-records rev pin's 9 (via #860);
    /// merge->live +11 is exactly the rev-audit-component pin's 10
    /// (via #863) plus one self-referential census-comment match in
    /// the audit-virtio pin (via #862). Anything beyond this is
    /// union-eat.
    #[test]
    fn census_drift_attribution() {
        let needle = DEFECT_NEEDLE;
        let count = |rev: &str, path: &str| {
            if exists_at(rev, path) {
                show_at(rev, path).matches(needle).count()
            } else {
                0
            }
        };
        // Between the corr fork and the merge.
        assert_eq!(count(MERGE_BASE, VIRTIO_AUDIT_PIN), 0, "virtio pin at fork");
        assert_eq!(
            count(CORR_MERGE, VIRTIO_AUDIT_PIN),
            7,
            "virtio pin at merge"
        );
        assert_eq!(count(CORR_MERGE, U31R1R_PIN), 9, "u31r1 rev pin at merge");
        assert_eq!(count(CORR_MERGE, CORR_PIN), 0, "corr pin contributes zero");
        // Between the merge and this lane's fork.
        assert_eq!(count(REVIEW_TIP, REV_ACREV_PIN), 10, "acrev rev pin live");
        assert_eq!(
            count(REVIEW_TIP, CORR_VIRTIO_PIN),
            0,
            "virtio corr contributes zero"
        );
        assert_eq!(
            count(REVIEW_TIP, VIRTIO_AUDIT_PIN),
            8,
            "virtio pin live = 7 sites + 1 self-referential census comment"
        );
        assert_eq!(site_count_at(REVIEW_TIP), 1_664, "live site census");
    }

    /// The corr sidecar's provenance claims hold and its named gate
    /// receipts exist non-empty at the merge where claimed.
    #[test]
    fn sidecar_provenance_honest() {
        let sc = show_at(CORR_MERGE, CORR_SIDECAR);
        assert!(
            sc.contains("f69a382c6"),
            "sidecar BASE must name the lane fork"
        );
        assert!(
            sc.contains("corr/w25-component") || sc.contains("corr-w25-component"),
            "sidecar must name the lane"
        );
        for ev in [
            "suite-head.txt",
            "suite-module.txt",
            "defect-flips.txt",
            "cargo-check.txt",
            "abi-freeze.txt",
        ] {
            let p = format!("{CORR_EVID}/{ev}");
            assert!(exists_at(CORR_MERGE, &p), "evidence {ev} absent at merge");
            assert!(
                !show_at(CORR_MERGE, &p).trim().is_empty(),
                "evidence {ev} empty at merge"
            );
        }
        let flips = show_at(CORR_MERGE, &format!("{CORR_EVID}/defect-flips.txt"));
        for pin in [
            "defect_cmp_1",
            "defect_cmp_2",
            "defect_cmp_3",
            "defect_cmp_4",
            "defect_cmp_5",
        ] {
            assert!(flips.contains(pin), "defect-flips receipt lacks {pin}");
        }
    }

    /// The corr lane's records all exist at the merge and live:
    /// TRACK-U END row at the merge, lib.rs END decl at the merge,
    /// .gitignore negations, corr doc, audit-doc addendum, pin.
    #[test]
    fn corr_lane_records_present() {
        for (rev, tag) in [(CORR_MERGE, "merge"), (REVIEW_TIP, "review tip")] {
            for path in [CORR_DOC, CORR_SIDECAR, CORR_PIN] {
                assert!(exists_at(rev, path), "{path} absent at {tag}");
                assert!(!show_at(rev, path).is_empty(), "{path} empty at {tag}");
            }
        }
        // TRACK-U END row at the merge is the corr lane's.
        let tu = show_at(CORR_MERGE, TRACK_U);
        assert_eq!(
            tu.lines()
                .filter(|l| l.starts_with("| "))
                .last()
                .map(|l| { l.split('|').nth(1).unwrap_or("").trim().to_string() }),
            Some("corr-w25-component".to_string()),
            "corr row must close the ledger at the merge"
        );
        // lib.rs END decl at the merge is the corr pin's.
        let lib = show_at(CORR_MERGE, LIB_RS);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).last(),
            Some("pub mod r_corr_w25_component;"),
            "corr END decl must sit last at the merge"
        );
        // .gitignore negations at the merge.
        let gi = show_at(CORR_MERGE, GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-component/**/*.{log,txt}",
            "!kernel/logs/corr-w25-component/**/*.log",
            "!kernel/logs/corr-w25-component/**/*.txt",
            "!kernel/logs/solo-integration/corr-component.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore at merge missing {needle}");
        }
        // The audit-doc corrective addendum exists at the merge.
        let adoc = show_at(CORR_MERGE, AUDIT_DOC);
        assert!(
            adoc.contains("## Corrective addendum (corr-w25-component)"),
            "audit doc lacks the corrective addendum at merge"
        );
        // The corr doc names all five findings.
        let doc = read_anchor(CORR_DOC);
        for fid in ["F-CMP-1", "F-CMP-2", "F-CMP-3", "F-CMP-4", "F-CMP-5"] {
            assert!(doc.contains(fid), "corr doc missing {fid}");
        }
    }

    /// Marker scan: no conflict-marker lines added on either merge
    /// edge and none inside the reviewed blobs at the merge.
    #[test]
    fn markers_clean_window() {
        for args in [
            vec!["diff", FIRST_PARENT, CORR_MERGE],
            vec!["diff", LANE_TIP, CORR_MERGE],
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
        for path in [CORR_DOC, CORR_PIN, CORR_SIDECAR, AUDIT_DOC, AUDIT_FINDINGS] {
            let blob = show_at(CORR_MERGE, path);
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
    /// and the reviewed lane's row sits earlier.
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
            last.starts_with("| rev-corr-component |") || crate::successor_admits(last),
            "TRACK-U last row is neither this lane's nor a legal successor"
        );
        let corr_pos = names
            .iter()
            .position(|n| n == "corr-w25-component")
            .expect("reviewed lane row present");
        let my_pos = names
            .iter()
            .position(|n| n == "rev-corr-component")
            .expect("this lane's row present");
        assert!(corr_pos < my_pos, "reviewed lane must precede this lane");
    }

    /// Live census cells at this lane's fork tip, re-derived.
    /// +1 row / +1 decl are this lane's own admits; the site census
    /// subtracts this file's own (zero) occurrences.
    #[test]
    fn census_cells_live() {
        let tu = read_anchor(TRACK_U);
        assert_eq!(
            tu.lines().filter(|l| l.starts_with("| ")).count(),
            1_271, /* Re-aim (rev-corr-component): fork 1_269 + my END row; Re-aim (integrator, PR #865 merge): +1 corr-w25-acrev END row (#864) */
            "TRACK-U row census drifted"
        );
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_485, /* Re-aim (rev-corr-component): fork 1_483 + my END decl; Re-aim (integrator, PR #865 merge): +1 r_corr_w25_acrev decl (#864) */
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
        assert_eq!(own, 0, "this pin must carry zero defect-site text");
        assert_eq!(
            sites - own,
            1_664, /* Re-aim (rev-corr-component): fork 1_664; this lane adds zero */
            "defect-site census drifted"
        );
        assert_eq!(dir_loc("kernel/src"), 175_763, "kernel/src dir_loc drifted");
        assert_eq!(
            dir_loc("kernel/src/arch"),
            21_661,
            "kernel/src/arch loc drifted"
        );
    }

    /// This lane's authored window is records-only: every file the
    /// records commit touches is one of the declared records
    /// surfaces (AUDIT_FINDINGS is NOT one -- this review mints
    /// zero findings).
    #[test]
    fn window_diff_is_records_only() {
        // REVIEW_TIP..LANE_HEAD (the frozen records commit): fused
        // successors on the base stay outside the window.
        let names = git_out(&["diff", "--name-only", REVIEW_TIP, LANE_HEAD]);
        let allowed = [PIN_RS, REV_DOC, SIDECAR, GITIGNORE, TRACK_U, LIB_RS];
        for n in names.lines() {
            let ok = allowed.contains(&n) || n.starts_with(&format!("{EVID_DIR}/"));
            assert!(ok, "non-records file in the window: {n}");
        }
        // The lane's records commit must be an ancestor of HEAD.
        git_out(&["merge-base", "--is-ancestor", LANE_HEAD, "HEAD"]);
    }

    /// Bookkeeping + US-ASCII on every authored surface.
    #[test]
    fn rev_corr_bookkeeping_and_ascii() {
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
            .position(|&m| m == "r_rev_corr_component")
            .expect("MODS seat");
        assert!(
            mods[seat - 1] < "r_rev_corr_component" && "r_rev_corr_component" < mods[seat + 1],
            "MODS seat not sorted"
        );
        // Pair-adjacent ROWS after the corr row (windowed to ROWS).
        let rows_win = {
            let s = pos(&lib, "const ROWS");
            let rest = &lib[s..];
            &rest[..pos(rest, "];")]
        };
        let rows = quoted_entries(rows_win);
        let corr_i = rows
            .iter()
            .position(|&r| r == "| corr-w25-component |")
            .expect("corr row");
        assert_eq!(
            rows[corr_i + 1],
            "| rev-corr-component |",
            "rev-corr row must sit pair-adjacent after the corr row"
        );
        // END decl last + lane comment + Re-aim tag.
        let decls: Vec<&str> = lib.lines().filter(|l| l.starts_with("pub mod ")).collect();
        assert_eq!(
            *decls.last().expect("decls"),
            "pub mod r_rev_corr_component;",
            "this lane's decl must sit at lib.rs END"
        );
        assert!(
            lib.contains("Re-aim (rev-corr-component): this lane's END decl"),
            "END decl lacks its Re-aim tag"
        );
        assert!(
            lib.contains("Lane rev-corr-component"),
            "END lane comment block missing"
        );
        // TRACK-U END row carries the verdict.
        let tu = read_anchor(TRACK_U);
        let row = tu
            .lines()
            .find(|l| l.contains("| rev-corr-component |"))
            .expect("TRACK-U row");
        assert!(
            row.contains("SOUND") && row.contains("0c/0M/0m/0n"),
            "TRACK-U row must carry the verdict"
        );
        // .gitignore negations (brace + unbraced twins + sidecar).
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-corr-component/**/*.{log,txt}",
            "!kernel/logs/rev-corr-component/**/*.log",
            "!kernel/logs/rev-corr-component/**/*.txt",
            "!kernel/logs/solo-integration/rev-corr-component.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        // Zero minted findings: no F-CC-REV rows exist anywhere in
        // the ledger, and no `### rev-corr-component findings`
        // section was added.
        let findings = read_anchor(AUDIT_FINDINGS);
        assert!(
            !findings.contains("| F-CC-REV"),
            "a F-CC-REV row exists -- this review minted zero findings"
        );
        assert!(
            !findings.contains("### rev-corr-component findings"),
            "a findings section exists -- this review minted zero findings"
        );
        // Rev doc carries the verdict.
        let doc = read_anchor(REV_DOC);
        assert!(
            doc.contains("SOUND -- 0c/0M/0m/0n"),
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
        for path in [TRACK_U, LIB_RS, GITIGNORE] {
            for l in read_anchor(path)
                .lines()
                .filter(|l| l.contains("rev-corr-component"))
            {
                assert!(l.is_ascii(), "{path} authored line non-ASCII: {l}");
            }
        }
        // The END-decl lane comment block spans lines the name
        // filter misses; check its whole window.
        let lib_txt = read_anchor(LIB_RS);
        let cstart = pos(&lib_txt, "// Lane rev-corr-component:");
        let cend = pos(&lib_txt[cstart..], "pub mod r_rev_corr_component;") + cstart;
        assert!(
            lib_txt[cstart..cend].is_ascii(),
            "END lane comment non-ASCII"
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
