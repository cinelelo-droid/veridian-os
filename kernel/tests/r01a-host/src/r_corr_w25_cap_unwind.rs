//! r_corr_w25_cap_unwind -- lane corr-w25-cap-unwind (branch
//! devin/1791670500-w25-corr-cap-unwind): the production corrective
//! healing F-SB2-5 (n) -- the three post-mint refusal arms of
//! `CapabilitySpace::interrupt_msi_bind` in `kernel/src/cap/space.rs`
//! (`msi_insert` Err, `insert_derived_cap` Err, `ownership::bind_cap`
//! Err) freed `route.vector` unconditionally after `if
//! !release_msi_route(&route) { serial residue }`. The heal keeps the
//! residue log verbatim and moves `crate::syscall::msi_vector_free(vector)`
//! under the release `else`: `true` frees, `false` (owner-mismatch OR
//! unprogram/IEC-failure) retains the stale route's reserved vector
//! fail-closed. Frozen BASE `a31b80b39e7a3d80f65b352caf2df994f93df392`
//! (origin/wave1-integration tip carrying the loader-residues merge).
//! Depends on audit PR #850 (`w25-audit-cap-unwind`): F-SB2-5 stays
//! OPEN in the ledger until the integrator flips it at merge; F-SD-6
//! stays MERGED; F-SB2-4 is the separate abi.rs finding (PR #846);
//! the program-time IEC cross-seam (`:5491` free on `msi_bind_route`
//! Err vs `iommu/mod` :1289..1296 band-only free) stays outside.
//!
//!   * `mod tests` -- per-arm healed-shape re-derivation (`} else {`
//!     + free inside the else on comment-stripped arm scopes), the
//!     frozen scope pin (BASE..CONTENT_HEAD confined to cap/space.rs
//!     + own pin/doc/lib admits, git exit status gated) plus a live
//!     tip->HEAD kernel/src assertion, bookkeeping/records admits,
//!     and live census cells.
//!   * `mod extracted` -- executable source-extracted unwind-suffix
//!     transcription: each arm's authored suffix is extracted from
//!     cap/space.rs and parity-checked needle-by-needle (drift refuses
//!     the test), then a 1:1 transcription executes under adapters --
//!     the release verdict is a controlled parameter (host has no
//!     natural IEC-false hook; no new IOMMU test hook, no fake-
//!     hardware claim), the free leg calls the REAL allocator, and an
//!     event trace records the serial emission + the returned Err
//!     token. Three false-retention witnesses + three true-release
//!     controls. NOT a production-caller or SMP run.
//!   * `mod reachability` -- real-caller true-release refusal tests
//!     carried over from the audit pin: CDT exhaustion reaches arm 2
//!     and binding-table capacity reaches arm 3 through the actual
//!     `interrupt_msi_bind` door; `true` release returns the vector
//!     to the allocator. These exercise the native callers' true leg
//!     only -- they do not prove the false leg.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use std::process::Command;

    const DOC: &str = "docs/tracku/CORR_W25_CAP_UNWIND.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_cap_unwind.rs";
    const CAP_SPACE: &str = "kernel/src/cap/space.rs";
    const BASE: &str = "a31b80b39e7a3d80f65b352caf2df994f93df392";
    /// Frozen end of the lane's authored content window: the commit
    /// carrying production + pin + doc. The records commit that fills
    /// this constant rides above it and is not counted as content.
    const CONTENT_HEAD: &str = "884b225c302fba668bf8dfb9ea040f99a4c4f8e0";
    /// Integration tip the live scope arm measures from (advanced past
    /// BASE by foreign merges -- re-aimed at each union; BASE/CONTENT_HEAD
    /// stay the frozen historical window).
    const CURRENT_TIP: &str = "123a2ebdc63a2041b7500227395bd96f1ba1f415";

    /// Comment-stripped code: `//` line comments removed line-wise so
    /// prose can never satisfy a needle.
    fn strip_comments(code: &str) -> String {
        code.lines()
            .map(|l| l.split("//").next().unwrap_or(""))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The REAL `interrupt_msi_bind` scope -- the door impl takes
    /// `root_cnode` while the non-virtio stub takes `_root_cnode`;
    /// anchoring on the non-underscore parameter name keeps the two
    /// bodies distinct. The scope runs to `unwind_msi_route`.
    fn msi_bind_scope() -> String {
        let s = read_anchor(CAP_SPACE);
        let f = s
            .find("pub(crate) fn interrupt_msi_bind(\n        &mut self,\n        root_cnode")
            .expect("interrupt_msi_bind signature drifted");
        let tail = &s[f..];
        let end = tail
            .find("fn unwind_msi_route")
            .expect("unwind_msi_route boundary drifted");
        tail[..end].to_string()
    }

    /// One arm's scope, sliced from a start marker to the closing
    /// `return Err(..)` of that arm.
    fn arm_scope<'a>(scope: &'a str, start_marker: &str, end_marker: &str) -> &'a str {
        let p = scope
            .find(start_marker)
            .unwrap_or_else(|| panic!("arm start drifted: {start_marker}"));
        let tail = &scope[p..];
        let e = tail
            .find(end_marker)
            .unwrap_or_else(|| panic!("arm end drifted: {end_marker}"));
        &tail[..e + end_marker.len()]
    }

    const ARM1_START: &str = "if let Err(err) = msi_insert {";
    const ARM1_END: &str = "return Err(err);";
    const ARM2_START: &str =
        "Err(err) => {\n                    Self::unwind_msi_route(vector, claim_key);";
    const ARM2_END: &str = "return Err(MsiBindError::CapPlumbing(err));";
    const ARM3_START: &str =
        "if ownership::bind_cap(installed.cdt_node, installed.cdt_gen, device, bound_gen)";
    const ARM3_END: &str =
        "return Err(MsiBindError::CapPlumbing(\"MSI bind claim linkage failed\"));";

    fn arms() -> [(String, String); 3] {
        let scope = msi_bind_scope();
        [
            (
                arm_scope(&scope, ARM1_START, ARM1_END).to_string(),
                "msi_insert".to_string(),
            ),
            (
                arm_scope(&scope, ARM2_START, ARM2_END).to_string(),
                "insert_derived_cap".to_string(),
            ),
            (
                arm_scope(&scope, ARM3_START, ARM3_END).to_string(),
                "bind_cap".to_string(),
            ),
        ]
    }

    /// F-SB2-5 healed shape (green defect flip): each arm gates
    /// `msi_vector_free(vector)` inside the `else` of the release
    /// `if` -- `true` frees, `false` retains. Asserted per arm on the
    /// comment-stripped scope.
    #[test]
    fn corr_arms_healed() {
        for (arm, name) in arms() {
            let s = strip_comments(&arm);
            let free_at = s
                .find("msi_vector_free(vector)")
                .unwrap_or_else(|| panic!("{name} arm: free drifted"));
            let else_at = s[..free_at].rfind("} else {");
            let rel = s.find("release_msi_route(&route)").expect("release call");
            let gated = else_at.map(|e| rel < e && e < free_at).unwrap_or(false);
            assert!(
                gated,
                "F-SB2-5 heal regressed: the {name} arm must free the vector only under the release else"
            );
        }
    }

    /// The lane's content window BASE..CONTENT_HEAD stays confined to
    /// `kernel/src/cap/space.rs` + own pin/doc/lib admits (frozen
    /// literal CONTENT_HEAD so later foreign merges can't trip the
    /// allowlist; git exit status checked before parsing). A second
    /// LIVE assertion pins tip..HEAD kernel/src to exactly
    /// `cap/space.rs` -- current actual head scope, not only the
    /// historical content window. CURRENT_TIP re-aims each merge.
    #[test]
    fn corr_scope_confined_to_cap_space_and_records() {
        assert_ne!(CONTENT_HEAD, "PENDING_CONTENT_HEAD", "scope pin unbound");
        let out = Command::new("git")
            .args(["diff", "--name-only", &format!("{BASE}..{CONTENT_HEAD}")])
            .current_dir(repo_root())
            .output()
            .expect("git diff");
        assert!(
            out.status.success(),
            "git diff failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let files: Vec<String> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|l| l.to_string())
            .collect();
        let allowed = |f: &str| -> bool {
            f == CAP_SPACE || f == DOC || f == LIB || f == SELF_RS || f == TRACKER || f == GITIGNORE
        };
        assert!(
            !files.is_empty(),
            "frozen window empty -- CONTENT_HEAD must name the lane's content commit"
        );
        for f in &files {
            assert!(allowed(f), "scope window carries non-scope file {f}");
        }
        let live = Command::new("git")
            .args([
                "diff",
                "--name-only",
                &format!("{CURRENT_TIP}..HEAD"),
                "--",
                "kernel/src",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff live");
        assert!(live.status.success(), "live git diff failed");
        let kfiles: Vec<String> = String::from_utf8_lossy(&live.stdout)
            .lines()
            .map(|l| l.to_string())
            .collect();
        assert_eq!(
            kfiles,
            vec![CAP_SPACE.to_string()],
            "live kernel/src scope drifted: {kfiles:?}"
        );
    }

    /// lib.rs admits (sorted MODS seat between `r_corr_w25_cap_prctl`
    /// and `r_corr_w25_chroot_pivot`, sorted ROWS seat between
    /// `| corr-w25-blk-write-path |` and `| corr-w25-epoll |`, END
    /// decl), TRACK-U END row, .gitignore negations, US-ASCII self.
    #[test]
    fn lib_and_records_admits() {
        let l = read_anchor(LIB);
        let mods = l.find("const MODS").expect("MODS");
        let m = &l[mods..];
        let a = m
            .find("\"r_corr_w25_cap_prctl\"")
            .expect("sorted predecessor");
        let b = m
            .find("\"r_corr_w25_chroot_pivot\"")
            .expect("sorted successor");
        let mine = m.find("\"r_corr_w25_cap_unwind\"").expect("MODS seat");
        assert!(a < mine && mine < b, "MODS seat unsorted");
        let rows = l.find("const ROWS").expect("ROWS");
        let r = &l[rows..];
        let ra = r
            .find("\"| corr-w25-blk-write-path |\"")
            .expect("ROWS predecessor");
        let rb = r.find("\"| corr-w25-epoll |\"").expect("ROWS successor");
        let rm = r.find("\"| corr-w25-cap-unwind |\"").expect("ROWS seat");
        assert!(ra < rm && rm < rb, "ROWS seat unsorted");
        assert!(
            l.contains("pub mod r_corr_w25_cap_unwind;"),
            "END decl missing"
        );
        let t = read_anchor(TRACKER);
        assert!(
            t.contains("| corr-w25-cap-unwind |"),
            "TRACK-U END row missing"
        );
        let g = read_anchor(GITIGNORE);
        assert!(
            g.contains("!kernel/logs/corr-cap-unwind/"),
            ".gitignore negation missing"
        );
        assert!(
            g.contains("!kernel/logs/solo-integration/corr-cap-unwind.cmd.txt"),
            ".gitignore sidecar negation missing"
        );
        let me = read_anchor(SELF_RS);
        assert!(!me.is_empty(), "self unreadable");
        assert!(
            me.is_ascii(),
            "own pin must stay US-ASCII (no smart dashes/box chars)"
        );
        let d = read_anchor(DOC);
        for needle in [
            "corr-w25-cap-unwind",
            "a31b80b39",
            "F-SB2-5",
            "release_msi_route",
            "else",
            "## Gates",
        ] {
            assert!(d.contains(needle), "corr doc missing {needle}");
        }
    }

    /// Live census cells -- the recount the TRACK-U row and the doc
    /// advertise; drift flips this pin red (each merge re-aims).
    #[test]
    fn census_cells_live() {
        let t = read_anchor(TRACKER);
        let rows = t.matches("\n| ").count() + usize::from(t.starts_with("| "));
        let l = read_anchor(LIB);
        let decls = l.matches("pub mod ").count();
        let sites = {
            let mut count = 0u64;
            let mut stack = vec![repo_root().join("kernel/tests/r01a-host/src")];
            while let Some(d) = stack.pop() {
                for e in std::fs::read_dir(&d).expect("dir") {
                    let p = e.expect("dirent").path();
                    if p.is_dir() {
                        stack.push(p);
                    } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                        let bytes = std::fs::read(&p).unwrap_or_default();
                        let text = String::from_utf8_lossy(&bytes);
                        count += text.matches("fn defect_").count() as u64;
                    }
                }
            }
            count
        };
        /* Re-aim (corr-w25-cap-unwind) merge-123a2ebdc: live recount at merged tip */
        assert_eq!(rows, 1_294, "TRACK-U rows drifted");
        assert_eq!(decls, 1_541, "lib decls drifted");
        assert_eq!(sites, 1_710, "defect sites drifted");
    }
}

#[cfg(test)]
mod extracted {
    //! Source-decoded contract proxy for the three unwind-suffix
    //! witnesses. Each arm's authored suffix (release verdict ->
    //! residue log on `false` / vector free policy -> returned Err)
    //! is extracted verbatim from `cap/space.rs`, parity-checked, and
    //! -- the honest part -- its FREE POLICY is DECODED from the
    //! extracted bytes themselves: `decode_policy` compares the
    //! ENTIRE comment-stripped, whitespace-normalized suffix against
    //! exactly two complete templates (the gated `} else { free }`
    //! heal and the unconditional `} free` defect shape -- single
    //! release/serial/free, exact braces, authored return marker);
    //! anything else, including an extra trailing free, refuses to
    //! decode rather than passing vacuously). `run_suffix` then
    //! executes the DECODED policy under a controlled release-verdict
    //! parameter -- the free leg runs the REAL `MSI_VECTORS` allocator
    //! so retention/free is observable, the serial emission lands on
    //! an event trace carrying the exact authored literal, and the
    //! returned token mirrors the arm's authored `return Err(..)`.
    //! On unhealed source the false witnesses decode `Ungated`,
    //! execute the real free, and fail on `is_allocated` -- a true
    //! negative-behaviour witness, not a "heal absent" lexical bail.
    //! Labeled precisely: a source-decoded contract proxy under
    //! adapters -- NOT a production-caller run, NOT a dynamic
    //! IEC/unprogram run, NOT hardware.
    use crate::source_pins::read_anchor;
    use crate::syscall::{
        msi_vector_alloc, msi_vector_allocated_count, msi_vector_free, msi_vector_is_allocated,
        MSI_VECTOR_BASE, MSI_VECTOR_TOP,
    };
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const CAP_SPACE: &str = "kernel/src/cap/space.rs";
    /// The residue literal every arm emits on a `false` release --
    /// verbatim from production; both the parity check and the trace
    /// assert name it.
    const RESIDUE: &str = "[CAP] msi unwind residue: route release miss at vector={vector}";

    fn strip_comments(code: &str) -> String {
        code.lines()
            .map(|l| l.split("//").next().unwrap_or(""))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn msi_bind_scope() -> String {
        let s = read_anchor(CAP_SPACE);
        let f = s
            .find("pub(crate) fn interrupt_msi_bind(\n        &mut self,\n        root_cnode")
            .expect("interrupt_msi_bind signature drifted");
        let tail = &s[f..];
        let end = tail
            .find("fn unwind_msi_route")
            .expect("unwind_msi_route boundary drifted");
        tail[..end].to_string()
    }

    /// The arm's authored suffix: everything from the release `if`
    /// through the arm's closing `return Err(..)` -- the executable
    /// region the witnesses transcribe.
    fn arm_suffix(start_marker: &str, end_marker: &str) -> String {
        let scope = msi_bind_scope();
        let p = scope
            .find(start_marker)
            .unwrap_or_else(|| panic!("arm start drifted: {start_marker}"));
        let tail = &scope[p..];
        let rel = tail
            .find("if !crate::iommu::release_msi_route(&route) {")
            .expect("arm lost its release gate");
        let tail = &tail[rel..];
        let e = tail
            .find(end_marker)
            .unwrap_or_else(|| panic!("arm end drifted: {end_marker}"));
        tail[..e + end_marker.len()].to_string()
    }

    const ARM1_START: &str = "if let Err(err) = msi_insert {";
    const ARM1_END: &str = "return Err(err);";
    const ARM2_START: &str =
        "Err(err) => {\n                    Self::unwind_msi_route(vector, claim_key);";
    const ARM2_END: &str = "return Err(MsiBindError::CapPlumbing(err));";
    const ARM3_START: &str =
        "if ownership::bind_cap(installed.cdt_node, installed.cdt_gen, device, bound_gen)";
    const ARM3_END: &str =
        "return Err(MsiBindError::CapPlumbing(\"MSI bind claim linkage failed\"));";

    /// The returned-Err token the authored arm produces -- mirrors
    /// the arm's `return Err(..)` expression one to one.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Ret {
        /// Arm 1: `return Err(err);` -- the `msi_insert` error itself.
        PlainErr,
        /// Arm 2: `return Err(MsiBindError::CapPlumbing(err));`.
        CapPlumbingInner,
        /// Arm 3: `return Err(MsiBindError::CapPlumbing("MSI bind claim linkage failed"));`.
        CapPlumbingClaimLink,
    }

    /// Observable trace: the serial emission (with the authored
    /// literal) and the real allocator free.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Ev {
        Serial(&'static str),
        FreeVector(u16),
    }

    /// Free policy decoded from the arm's own extracted bytes.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Policy {
        /// `} else { msi_vector_free(vector); }` -- the F-SB2-5 heal:
        /// the free is gated on `release == true`.
        Gated,
        /// `} msi_vector_free(vector);` -- the defect shape: the free
        /// sits after the residue `if` block and fires unconditionally.
        Ungated,
    }

    /// Decode the free policy from the extracted suffix bytes. STRICT
    /// over the WHOLE suffix: after comment-stripping and
    /// whitespace-normalizing, the extracted text must equal EXACTLY
    /// one of the two complete templates below -- a single release
    /// call, the single residue literal, exact braces, a single
    /// vector free, and the arm's own normalized return marker. An
    /// extra free anywhere (e.g. gated shape PLUS a trailing
    /// unconditional `msi_vector_free`), a moved free, a drifted
    /// return, or any foreign line refuses to decode rather than
    /// passing vacuously.
    fn decode_policy(suffix: &str, ret_tail: &str) -> Policy {
        let flat = strip_comments(suffix)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        const REL: &str = "if !crate::iommu::release_msi_route(&route) {";
        const FREE: &str = "crate::syscall::msi_vector_free(vector);";
        const SER: &str =
            "crate::serial_println!( \"[CAP] msi unwind residue: route release miss at vector={vector}\" );";
        let gated = format!("{REL} {SER} }} else {{ {FREE} }} {ret_tail}");
        let ungated = format!("{REL} {SER} }} {FREE} {ret_tail}");
        if flat == gated {
            Policy::Gated
        } else if flat == ungated {
            Policy::Ungated
        } else {
            panic!(
                "unrecognized arm suffix shape -- refusing to decode \
                 (expected exactly the gated or unconditional template: \
                 single release/serial/free, exact braces, authored \
                 return marker)"
            )
        }
    }

    /// Drift strictness: a gated-looking suffix carrying an EXTRA
    /// unconditional free after the closing `else` -- the residual
    /// F-SB2-5 shape masked under a heal prefix -- must REFUSE to
    /// decode instead of passing as `Gated`. Runs outside
    /// HARNESS_TEST_LOCK (pure text ops).
    #[test]
    #[should_panic(expected = "unrecognized arm suffix shape")]
    fn decode_extra_unconditional_free_refused() {
        let fake = "if !crate::iommu::release_msi_route(&route) {
             crate::serial_println!( \"[CAP] msi unwind residue: route release miss at vector={vector}\" );
             } else {
             crate::syscall::msi_vector_free(vector);
             }
             crate::syscall::msi_vector_free(vector);
             return Err(err);";
        let _ = decode_policy(fake, "return Err(err);");
    }

    /// Executes the policy DECODED from the extracted suffix under the
    /// controlled release-verdict parameter:
    ///   `if !released { <serial literal> }` fires in both templates;
    ///   `Gated` frees only on `released`, `Ungated` frees always.
    /// The free leg runs the real allocator; the caller's authored
    /// Err token is returned verbatim.
    fn run_suffix(policy: Policy, ret: Ret, released: bool, vector: u16, ev: &mut Vec<Ev>) -> Ret {
        if !released {
            ev.push(Ev::Serial(RESIDUE));
        }
        let do_free = match policy {
            Policy::Gated => released,
            Policy::Ungated => true,
        };
        if do_free {
            msi_vector_free(vector);
            ev.push(Ev::FreeVector(vector));
        }
        ret
    }

    /// Parity shared by every witness: the extracted suffix carries
    /// the release call, the vector free, and the arm's own return
    /// expression.
    fn parity_common(suffix: &str, ret_marker: &str) {
        let s = strip_comments(suffix);
        assert!(
            s.contains("crate::iommu::release_msi_route(&route)"),
            "suffix lost the release call"
        );
        assert!(
            s.contains("crate::syscall::msi_vector_free(vector);"),
            "suffix lost the vector free"
        );
        assert!(
            s.contains(ret_marker),
            "suffix return expression drifted: {ret_marker}"
        );
    }

    /// True-release control: the transcription frees the vector via
    /// the real allocator, emits no residue, and returns the arm's
    /// authored Err token. Green on healed AND on unhealed source --
    /// the unconditional-free shape also freed on the true leg, so
    /// this control isolates the false leg as the delta.
    fn witness_true(start: &str, end: &str, ret_marker: &str, ret: Ret) {
        // Extraction + parity run outside the lock (pure text ops);
        // only the allocator exercise takes it, so a parity panic on
        // drifted source can never poison the suite.
        let suffix = arm_suffix(start, end);
        parity_common(&suffix, ret_marker);
        // Decode the free policy from the extracted bytes -- the
        // witness then EXECUTES whatever the source actually says.
        let policy = decode_policy(&suffix, ret_marker);
        let _g = TEST_LOCK.lock().expect("HARNESS_TEST_LOCK poisoned");
        // Reset the shared pool: earlier foreign suite tests leave the
        // allocator partially consumed (same convention as MsiFixture
        // -- msi_vector_free is idempotent over the whole range).
        for v in MSI_VECTOR_BASE..MSI_VECTOR_TOP {
            msi_vector_free(v);
        }
        let vector = msi_vector_alloc().expect("allocator must yield a vector");
        let before = msi_vector_allocated_count();
        let mut ev = Vec::new();
        let r = run_suffix(policy, ret, true, vector, &mut ev);
        let still_allocated = msi_vector_is_allocated(vector);
        let after = msi_vector_allocated_count();
        msi_vector_free(vector);
        drop(_g);
        // Assert only after the guard is released: a failing verdict
        // must never poison HARNESS_TEST_LOCK for the other tests.
        assert!(
            !still_allocated,
            "true release must return the vector to the allocator"
        );
        assert_eq!(
            after,
            before - 1,
            "true release must decrement the allocation count"
        );
        assert_eq!(ev, vec![Ev::FreeVector(vector)], "no residue on true");
        assert_eq!(r, ret, "the arm's authored Err token must survive");
    }

    /// False-release witness: the suffix is extracted and its free
    /// policy DECODED from the source bytes (both the gated heal and
    /// the unconditional defect shape decode; drift refuses), then
    /// `run_suffix` executes the decoded policy against the real
    /// allocator. On healed source the vector is retained fail-closed
    /// and the residue literal fires exactly once; on the unhealed
    /// unconditional-free source the decoded `Ungated` policy still
    /// executes the REAL free, so `is_allocated` fails on the RETAIN
    /// assertion below -- the defect's observable behaviour, not a
    /// lexical "heal absent" bail. The returned Err token must
    /// survive either way.
    fn witness_false(start: &str, end: &str, ret_marker: &str, ret: Ret) {
        // Extraction, parity, and decode run outside the lock (pure
        // text ops); a drift panic can never poison the suite.
        let suffix = arm_suffix(start, end);
        parity_common(&suffix, ret_marker);
        let policy = decode_policy(&suffix, ret_marker);
        let _g = TEST_LOCK.lock().expect("HARNESS_TEST_LOCK poisoned");
        for v in MSI_VECTOR_BASE..MSI_VECTOR_TOP {
            msi_vector_free(v);
        }
        let vector = msi_vector_alloc().expect("allocator must yield a vector");
        let before = msi_vector_allocated_count();
        let mut ev = Vec::new();
        let r = run_suffix(policy, ret, false, vector, &mut ev);
        let still_allocated = msi_vector_is_allocated(vector);
        let after = msi_vector_allocated_count();
        msi_vector_free(vector);
        drop(_g);
        // Assert only after the guard is released: on the unhealed
        // unconditional-free source the decoded `Ungated` policy has
        // already executed the real free -- these assertions fail on
        // the OBSERVED behaviour, never on "heal absent" text, and the
        // panic cannot poison the lock for the surviving controls.
        assert!(
            still_allocated,
            "false release must RETAIN the stale route's vector fail-closed"
        );
        assert_eq!(
            after, before,
            "false release must not touch the allocation count"
        );
        assert_eq!(
            ev,
            vec![Ev::Serial(RESIDUE)],
            "the residue log must fire exactly once with the authored literal"
        );
        assert_eq!(r, ret, "the arm's authored Err token must survive");
    }

    #[test]
    fn unwind_arm1_insert_true_frees() {
        witness_true(ARM1_START, ARM1_END, "return Err(err);", Ret::PlainErr);
    }

    #[test]
    fn unwind_arm1_insert_false_retains() {
        witness_false(ARM1_START, ARM1_END, "return Err(err);", Ret::PlainErr);
    }

    #[test]
    fn unwind_arm2_insert_derived_cap_true_frees() {
        witness_true(
            ARM2_START,
            ARM2_END,
            "return Err(MsiBindError::CapPlumbing(err));",
            Ret::CapPlumbingInner,
        );
    }

    #[test]
    fn unwind_arm2_insert_derived_cap_false_retains() {
        witness_false(
            ARM2_START,
            ARM2_END,
            "return Err(MsiBindError::CapPlumbing(err));",
            Ret::CapPlumbingInner,
        );
    }

    #[test]
    fn unwind_arm3_bind_cap_true_frees() {
        witness_true(
            ARM3_START,
            ARM3_END,
            "return Err(MsiBindError::CapPlumbing(\"MSI bind claim linkage failed\"));",
            Ret::CapPlumbingClaimLink,
        );
    }

    #[test]
    fn unwind_arm3_bind_cap_false_retains() {
        witness_false(
            ARM3_START,
            ARM3_END,
            "return Err(MsiBindError::CapPlumbing(\"MSI bind claim linkage failed\"));",
            Ret::CapPlumbingClaimLink,
        );
    }
}

#[cfg(test)]
mod reachability {
    //! Real-caller true-release refusal tests carried over from the
    //! audit pin (w25-audit-cap-unwind), unchanged: prove arms 2 and 3
    //! are REACHED by an actual `interrupt_msi_bind` caller on host
    //! and that a `true` release verdict frees the vector (the correct
    //! arm behaviour both before and after the F-SB2-5 heal). The
    //! fixtures reset the surfaces they touch (ownership, claim tree,
    //! registry, orphan queue, MSI vector pool, CDT, iommu manager,
    //! door MCFG) under `HARNESS_TEST_LOCK`; `BOOT_INFO` is re-seeded
    //! by `setup_usable_ram` and left installed (the sibling harness
    //! convention -- no pre-existing value exists to restore).
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE};
    use crate::iommu::{IommuBackendKind, IommuUnit};
    use crate::mm::address::PhysAddr;
    use crate::pci::device::Bdf;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        DeviceId, DeviceTree, DeviceType, IommuIrState, PciMsiCapabilityEvidence, PlatformDevice,
    };
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::ownership::{self, ClaimRecordState};
    use crate::syscall::{
        msi_vector_allocated_count, msi_vector_is_allocated, BOUND_INTERRUPTS, MSI_VECTOR_BASE,
        MSI_VECTOR_TOP, ORPHANED_MSI_ROUTES,
    };
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const MSI_BDF: (u8, u8, u8) = (0, 5, 0);
    const BASE_SLOT: u64 = 10;
    const NOTIF_SLOT: u64 = 40;
    const OUT_SLOT: u64 = 44;
    const ANCHOR_SLOT: u64 = 60;
    const TARGET_CPTR: u64 = 70;
    const ECAM_BASE: u64 = 0xE000_0000;

    fn pci_bdf((bus, device, function): (u8, u8, u8)) -> PciBdf {
        PciBdf::new(0, bus, device, function).expect("pci bdf")
    }

    fn kernel_bdf((bus, device, function): (u8, u8, u8)) -> Bdf {
        Bdf {
            segment: 0,
            bus,
            device,
            function,
        }
    }

    fn dev(bdf: (u8, u8, u8)) -> DeviceId {
        DeviceId::Pci(pci_bdf(bdf))
    }

    fn claim_target(bdf: (u8, u8, u8)) -> u64 {
        ((bdf.0 as u64) << 16) | ((bdf.1 as u64) << 11) | ((bdf.2 as u64) << 8)
    }

    const MSI_EVIDENCE: PciMsiCapabilityEvidence = PciMsiCapabilityEvidence {
        msi_offset: Some(0x50),
        msix_offset: Some(0xB0),
        list_malformed: false,
    };

    fn msi_tree() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(
            PlatformDevice::new(
                dev(MSI_BDF),
                DeviceType::Generic(0),
                DeviceCapabilities::from_bits(0),
                InterruptSource::PciMsiX {
                    bdf: pci_bdf(MSI_BDF),
                    table_entry: 0,
                },
            )
            .try_with_msi_capability(MSI_EVIDENCE)
            .unwrap(),
        )
        .unwrap();
        Box::leak(Box::new(tree))
    }

    fn install_covering_unit(band_base: u32, band_entries: u32) {
        crate::iommu::test_reset_iommu_manager();
        let mut unit = IommuUnit::new(IommuBackendKind::IntelVtd, 0, 0xFED9_0000, false);
        unit.add_scope_device(kernel_bdf(MSI_BDF));
        unit.ir = IommuIrState::enabled(&[0x28, 0x30, 0x38, 0x40]).expect("ir state");
        unit.tables.intel_ir = Some(crate::iommu::tables::IntelIrTable {
            base: PhysAddr::new(0xDEAD_0000),
            size_sel: 7,
        });
        unit.irte_band = crate::iommu::intel_ir::IrteBand::new(band_base, band_entries);
        crate::iommu::test_install_iommu_unit(unit);
    }

    fn install_door_mcfg() {
        let entries = heapless::Vec::from_slice(&[crate::acpi::mcfg::McfgEntry {
            base_address: ECAM_BASE,
            segment_group: 0,
            start_bus: 0,
            end_bus: 0xff,
        }])
        .expect("one mcfg entry");
        crate::pci::ecam::install_door_mcfg(&crate::acpi::mcfg::McfgTable { entries });
    }

    /// Resets the surfaces this pin touches, on entry and exit:
    /// ownership, claim device tree, registry, orphan queue, the real
    /// MSI vector pool, CDT, iommu manager, and the door MCFG.
    /// Honest limit: `BOOT_INFO` is re-seeded per `claim_space` and
    /// left installed on drop (the sibling harness convention -- no
    /// pre-existing value exists to restore under this suite).
    struct MsiFixture;
    impl MsiFixture {
        fn setup() -> Self {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = Some(msi_tree());
            *BOUND_INTERRUPTS.lock() = [const { None }; 16];
            ORPHANED_MSI_ROUTES.lock().clear();
            for vector in MSI_VECTOR_BASE..MSI_VECTOR_TOP {
                crate::syscall::msi_vector_free(vector);
            }
            crate::iommu::test_reset_iommu_manager();
            CDT.lock().init(2048);
            install_door_mcfg();
            MsiFixture
        }
    }
    impl Drop for MsiFixture {
        fn drop(&mut self) {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = None;
            *BOUND_INTERRUPTS.lock() = [const { None }; 16];
            ORPHANED_MSI_ROUTES.lock().clear();
            for vector in MSI_VECTOR_BASE..MSI_VECTOR_TOP {
                crate::syscall::msi_vector_free(vector);
            }
            crate::iommu::test_reset_iommu_manager();
            crate::pci::ecam::reset_door_mcfg();
            CDT.lock().init(2048);
        }
    }

    fn setup_usable_ram() {
        unsafe {
            crate::BOOT_INFO = None;
        }
        let info = Box::new(crate::BootInfo {
            memory_map: crate::MemoryMap::empty(),
            framebuffer: None,
        });
        let info: &'static mut crate::BootInfo = Box::leak(info);
        info.memory_map.add_region(crate::MemoryRegion {
            start: 0xA0_0000,
            size: 0x20_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe {
            crate::BOOT_INFO = Some(info);
        }
    }

    fn claim_space() -> (Box<CapabilitySpace>, Capability, u64) {
        setup_usable_ram();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(8).expect("root CNode");
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root handle");
        space
            .register_root_profile(root_handle, RootCspaceProfile::SystemManager)
            .expect("profile registers");
        let caller_cap = Capability::for_object(CapType::CNode, CapRights::ALL, root_handle);
        space
            .test_insert_cap(root, 0, caller_cap.clone())
            .expect("root self cap");
        let target = space.test_create_cnode(8).expect("target CNode");
        let target_handle = space
            .test_handle_for(CapType::CNode, target)
            .expect("target handle");
        space
            .register_root_profile(target_handle, RootCspaceProfile::Minimal)
            .expect("target profile");
        space
            .test_insert_cap(
                root,
                TARGET_CPTR as usize,
                Capability::for_object(CapType::CNode, CapRights::ALL, target_handle),
            )
            .expect("target cap in caller root");
        (space, caller_cap, target)
    }

    /// Reach arm 2 (`insert_derived_cap` Err): exhaust the CDT before
    /// the bind so `derive_cdt_node` returns Err after the route is
    /// minted -- no CDT-capacity preflight exists upstream. Asserts
    /// the bind reports `CapPlumbing`, the unwind's true release
    /// freed the vector, and no binding leaks into BOUND_INTERRUPTS.
    #[test]
    fn reach_insert_derived_cap_cdt_exhaustion() {
        let _g = TEST_LOCK.lock().expect("HARNESS_TEST_LOCK poisoned");
        let _f = MsiFixture::setup();
        let (mut space, caller_cap, target) = claim_space();
        install_covering_unit(0xC0, 0x100);
        let claim_gen = space
            .device_claim(
                &caller_cap,
                claim_target(MSI_BDF),
                TARGET_CPTR,
                BASE_SLOT,
                0,
                ANCHOR_SLOT,
            )
            .expect("claim succeeds");
        assert_eq!(
            ownership::claim_state(&dev(MSI_BDF)),
            Some(ClaimRecordState::Live)
        );
        space
            .test_create_notification(target, NOTIF_SLOT as usize)
            .expect("notification install");
        let target_handle = space
            .test_handle_for(CapType::CNode, target)
            .expect("target handle");
        // Exhaust the CDT: root nodes consume the pool until
        // alloc_node returns None; the bind's own derive then fails.
        let mut filled = 0usize;
        while CDT.lock().create_root().is_some() {
            filled += 1;
        }
        assert!(filled > 0, "CDT exhaustion produced no roots");
        assert!(CDT.lock().create_root().is_none(), "CDT must be full");
        let before = msi_vector_allocated_count();
        let err = space
            .interrupt_msi_bind(target_handle, BASE_SLOT, 0, NOTIF_SLOT, 0xABCD, OUT_SLOT)
            .expect_err("bind must refuse on exhausted CDT");
        assert!(
            matches!(err, crate::cap::space::MsiBindError::CapPlumbing(_)),
            "arm 2 must surface CapPlumbing, got {err:?}"
        );
        assert_eq!(
            msi_vector_allocated_count(),
            before,
            "true release inside arm 2 must return the vector to the allocator"
        );
        assert!(
            BOUND_INTERRUPTS.lock().iter().all(|e| e.is_none()),
            "arm 2 unwind must not leak a registry binding"
        );
        drop(_f);
        drop(_g);
        let _ = claim_gen;
    }

    /// Reach arm 3 (`ownership::bind_cap` Err): fill the binding
    /// table to `MAX_DEVICE_BINDINGS` (256) with distinct cdt_node
    /// tuples -- an exact duplicate cannot collide with the freshly
    /// stamped handler -- so `DeviceCapacityExceeded` fires after the
    /// cap is installed. Asserts the arm's true release frees the
    /// vector and the installed edge + registry entry are unwound.
    #[test]
    fn reach_bind_cap_capacity_exceeded() {
        let _g = TEST_LOCK.lock().expect("HARNESS_TEST_LOCK poisoned");
        let _f = MsiFixture::setup();
        let (mut space, caller_cap, target) = claim_space();
        install_covering_unit(0xC0, 0x100);
        space
            .device_claim(
                &caller_cap,
                claim_target(MSI_BDF),
                TARGET_CPTR,
                BASE_SLOT,
                0,
                ANCHOR_SLOT,
            )
            .expect("claim succeeds");
        space
            .test_create_notification(target, NOTIF_SLOT as usize)
            .expect("notification install");
        let target_handle = space
            .test_handle_for(CapType::CNode, target)
            .expect("target handle");
        // Fill the binding table to refusal: the claim install path
        // already consumed some slots, so fill until the first
        // DeviceCapacityExceeded -- the residual capacity is asserted
        // rather than assumed.
        let filler_dev = dev((0, 6, 0));
        let mut filled = 0usize;
        loop {
            match ownership::bind_cap(
                1_000_000 + filled as u32,
                1,
                filler_dev,
                0xFFFF_0000 + filled as u32,
            ) {
                Ok(()) => filled += 1,
                Err(_) => break,
            }
        }
        assert!(
            filled < ownership::MAX_DEVICE_BINDINGS,
            "claim install must leave at least one binding slot taken -- filled={filled}"
        );
        let before = msi_vector_allocated_count();
        let err = space
            .interrupt_msi_bind(target_handle, BASE_SLOT, 0, NOTIF_SLOT, 0xABCD, OUT_SLOT)
            .expect_err("bind must refuse on full binding table");
        assert!(
            matches!(err, crate::cap::space::MsiBindError::CapPlumbing(_)),
            "arm 3 must surface CapPlumbing, got {err:?}"
        );
        assert_eq!(
            msi_vector_allocated_count(),
            before,
            "true release inside arm 3 must return the vector to the allocator"
        );
        assert!(
            BOUND_INTERRUPTS.lock().iter().all(|e| e.is_none()),
            "arm 3 unwind must not leak a registry binding"
        );
        drop(_f);
        drop(_g);
    }
}
