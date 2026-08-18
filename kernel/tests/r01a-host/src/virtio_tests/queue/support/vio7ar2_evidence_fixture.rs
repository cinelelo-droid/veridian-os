//! VIO-7A-R2 complete evidence fixture builder (LOCKED — do not alter after relock).
//!
//! This module builds a fully valid, verifier-passing evidence pack inside a
//! temporary git repository.  It is shared by the locked regression tests
//! (`vio7a_r2_format_event_debug`) and the integrity tests
//! (`vio7a_r2_verifier_integrity`).
//!
//! ## Commit-binding architecture (no amend)
//!
//!   CODE_HEAD:  commit source/test files only; evidence is written
//!               afterwards with the known CODE_HEAD embedded in every
//!               `git_head:` field — no circularity, no amend.
//!
//!   EVIDENCE_HEAD: `git add` all evidence including SUMMARY.txt, then
//!                  commit on top of CODE_HEAD.  SUMMARY is tracked.
//!
//!   FINAL_HEAD:   add `evidence-verifier-final-head.txt` only.

use std::path::PathBuf;
use std::process::Command;

/// Compute SHA-256 of byte slice, returning lowercase hex string.
pub fn sha256_str(data: &[u8]) -> String {
    use std::io::Write as _;
    let mut command = if cfg!(windows) {
        let mut c = Command::new("wsl.exe");
        c.arg("sha256sum");
        c
    } else {
        Command::new("sha256sum")
    };
    let mut child = command
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(data).unwrap();
    let out = child.wait_with_output().unwrap();
    let s = String::from_utf8_lossy(&out.stdout);
    s.split_whitespace().next().unwrap_or("").to_string()
}

/// Resolve the workspace root from CARGO_MANIFEST_DIR (crates/virtio-queue).
pub fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// Result of [`Vio7ar2EvidenceFixture::build_full_pack`].
pub struct CodeHeadPack {
    #[allow(dead_code)]
    pub code_head: String,
    #[allow(dead_code)]
    pub seal: String,
}

/// Result of [`Vio7ar2EvidenceFixture::build_and_commit_evidence`].
pub struct EvidenceHeadPack {
    #[allow(dead_code)]
    pub code_head: String,
    pub evidence_head: String,
    #[allow(dead_code)]
    pub seal: String,
}

/// A temporary git repository pre-populated with a complete VIO-7A-R2
/// evidence pack that satisfies every mandatory requirement of the
/// hardened three-mode verifier.
pub struct Vio7ar2EvidenceFixture {
    pub dir: PathBuf,
    pub ev_dir: PathBuf,
}

impl Drop for Vio7ar2EvidenceFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Vio7ar2EvidenceFixture {
    /// Create an empty temp repo.
    pub fn new(label: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("vio7ar2_fix_{label}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ev_dir = dir.join("evidence").join("VIO-7A-R2");
        std::fs::create_dir_all(&ev_dir).unwrap();

        for cmd in &[
            &["git", "init"][..],
            &["git", "config", "user.name", "VIO-7A-R2 Fixture"][..],
            &["git", "config", "user.email", "fixture@vio7ar2.local"][..],
        ] {
            let out = Command::new(cmd[0])
                .args(&cmd[1..])
                .current_dir(&dir)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "git {:?}: {}",
                cmd,
                String::from_utf8_lossy(&out.stderr)
            );
        }
        Vio7ar2EvidenceFixture { dir, ev_dir }
    }

    // ── filesystem helpers ───────────────────────────────────────────────

    pub fn write(&self, rel: &str, content: &str) {
        let path = self.dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&path, content).unwrap();
    }

    pub fn write_bytes(&self, rel: &str, data: &[u8]) {
        let path = self.dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&path, data).unwrap();
    }

    // ── git helpers ──────────────────────────────────────────────────────

    pub fn git_add_all(&self) {
        let out = Command::new("git")
            .args(["add", "-A"])
            .current_dir(&self.dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git add: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    pub fn git_commit(&self, msg: &str) -> String {
        let out = Command::new("git")
            .args(["commit", "-m", msg])
            .current_dir(&self.dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git commit: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let hash_out = Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(&self.dir)
            .output()
            .unwrap();
        String::from_utf8_lossy(&hash_out.stdout).trim().to_string()
    }

    pub fn git_status_porcelain(&self) -> String {
        let out = Command::new("git")
            .args(["status", "--porcelain"])
            .current_dir(&self.dir)
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// Check whether a path is tracked by git.
    pub fn git_ls_files_contains(&self, path: &str) -> bool {
        let out = Command::new("git")
            .args(["ls-files", "--error-unmatch", path])
            .current_dir(&self.dir)
            .output()
            .ok()
            .map(|o| o.status.success())
            .unwrap_or(false);
        out
    }

    /// Return the content of a tracked file at HEAD.
    pub fn git_show_head(&self, path: &str) -> String {
        let out = Command::new("git")
            .args(["show", &format!("HEAD:{path}")])
            .current_dir(&self.dir)
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    // ── verifier invocation ──────────────────────────────────────────────

    pub fn verify(&self, args: &[&str]) -> (bool, String) {
        let root = workspace_root();
        let (program, extra_args): (&str, Vec<String>) = if cfg!(windows) {
            (
                "powershell",
                vec![
                    "-NoLogo".into(),
                    "-NoProfile".into(),
                    "-ExecutionPolicy".into(),
                    "Bypass".into(),
                    "-File".into(),
                    root.join("scripts/verify-evidence-vio7ar2.ps1")
                        .to_str()
                        .unwrap()
                        .into(),
                ],
            )
        } else {
            (
                "bash",
                vec![root
                    .join("scripts/verify-evidence-vio7ar2.sh")
                    .to_str()
                    .unwrap()
                    .into()],
            )
        };
        let mut cmd = Command::new(program);
        cmd.args(extra_args);
        for a in args {
            cmd.arg(a);
        }
        cmd.current_dir(&self.dir);
        let out = cmd.output().unwrap();
        let combined = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        (out.status.success(), combined)
    }

    // ── content seal ─────────────────────────────────────────────────────

    pub fn compute_seal(&self) -> String {
        let script = format!(
            r#"
DIR="{}"
SEAL_TMP=$(mktemp)
EXCLUDE=(SUMMARY.txt evidence-verifier-code-head.txt evidence-verifier-final-head.txt)
while IFS= read -r -d '' fpath; do
    rel="${{fpath#$DIR/}}"
    skip=false
    for excl in "${{EXCLUDE[@]}}"; do
        [[ "$rel" == "$excl" ]] && skip=true && break
    done
    $skip && continue
    h=$(sha256sum "$fpath" | awk '{{print $1}}')
    printf '%s\t%s\n' "$rel" "$h" >> "$SEAL_TMP"
done < <(find "$DIR" -type f -print0)
LC_ALL=C sort -k1,1 "$SEAL_TMP" -o "$SEAL_TMP"
sha256sum "$SEAL_TMP" | awk '{{print $1}}'
rm -f "$SEAL_TMP"
"#,
            "evidence/VIO-7A-R2"
        );
        let out = Command::new("bash")
            .arg("-c")
            .arg(&script)
            .current_dir(&self.dir)
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// Write SUMMARY.txt with CODE_HEAD and a freshly computed seal.
    pub fn finalize_summary(&self, code_head: &str) {
        let seal = self.compute_seal();
        self.write(
            "evidence/VIO-7A-R2/SUMMARY.txt",
            &format!(
                "VIO-7A-R2 closeout SUMMARY\nCODE_HEAD: {code_head}\nEVIDENCE_CONTENT_SEAL: {seal}\n"
            ),
        );
    }

    // ── the evidence builder ─────────────────────────────────────────────

    /// Build a **complete** evidence pack on disk with the given `code_head`
    /// embedded directly in all `git_head:` fields.  No placeholder rewriting,
    /// no amend — the CODE_HEAD is already known when this is called.
    pub fn build_complete_evidence(
        &self,
        locked_test_path: &str,
        locked_test_hash: &str,
        fixture_helper_path: &str,
        fixture_helper_hash: &str,
        code_head: &str,
    ) {
        let ed = "evidence/VIO-7A-R2";
        let cmd = "cargo test";
        let wd = "/tmp/vio7ar2";

        let gate = |_name: &str, command: &str| -> String {
            format!(
                "exit_code: 0\ncommand: {command}\nworking_directory: {wd}\ngit_head: {code_head}\nstdout: ok\nstderr:\n"
            )
        };
        let gt = |name: &str| gate(name, cmd);

        // baseline + negative-baseline
        self.write(
            &format!("{ed}/baseline.txt"),
            &gate("baseline.txt", "cargo test --workspace"),
        );
        // Mandatory complete negative-baseline bundle (no legacy format):
        // all binding fields plus literal stdout/stderr blocks with
        // recognized compiler-diagnostic markers.
        self.write(
            &format!("{ed}/negative-baseline.txt"),
            &format!(
                "baseline_head: f8a389556661ed803fac5aff8a4db61aff16eac4\n\
                 locked_test_path: {locked_test_path}\n\
                 locked_test_sha256: {locked_test_hash}\n\
                 fixture_helper_path: {fixture_helper_path}\n\
                 fixture_helper_sha256: {fixture_helper_hash}\n\
                 manifest_locked_test_sha256: {locked_test_hash}\n\
                 manifest_fixture_sha256: {fixture_helper_hash}\n\
                 working_directory: {wd}\n\
                 command: cargo test -p virtio-queue --test vio7a_r2_format_event_debug\n\
                 exit_code: 101\n\
                 stdout_begin:\n\
                 stdout_end:\n\
                 stderr_begin:\n\
                 error[E0599]: synthetic fixture compiler diagnostic\n\
                 error: could not compile `virtio-queue`\n\
                 stderr_end:\n"
            ),
        );

        // locked manifest
        self.write(
            &format!("{ed}/VIO7AR2_LOCKED_TESTS.sha256"),
            &format!("{locked_test_hash}  {locked_test_path}\n{fixture_helper_hash}  {fixture_helper_path}\n"),
        );

        // standard gate transcripts
        for name in &[
            "fmt.txt",
            "check.txt",
            "test.txt",
            "clippy.txt",
            "git-diff-check.txt",
            "audit-source.txt",
            "cargo-tree.txt",
            "cargo-metadata.txt",
            "core-ndf.txt",
            "queue-ndf.txt",
            "device-ndf.txt",
            "core-alloc.txt",
            "queue-alloc.txt",
            "core-doc.txt",
            "queue-doc.txt",
            "device-doc.txt",
            "mock-doc.txt",
            "fuzz-support-doc.txt",
            "mock-check.txt",
            "mock-test.txt",
            "mock-all-features.txt",
            "test-support-check.txt",
            "test-support-test.txt",
            "fuzz-support-check.txt",
            "fuzz-support-test.txt",
            "feature-matrix.txt",
            "wsl-posix-gate.txt",
        ] {
            self.write(&format!("{ed}/{name}"), &gt(name));
        }

        // packed property files (need mandatory=true, input-driven counters)
        for (name, counters) in &[
            ("packed-acceptance.txt", ""),
            (
                "packed-properties.txt",
                "direct_counter: 5\nindirect_counter: 3\n",
            ),
            (
                "packed-position-properties.txt",
                "direct_counter: 5\nindirect_counter: 3\n",
            ),
            (
                "packed-layout-properties.txt",
                "direct_counter: 5\nindirect_counter: 3\n",
            ),
            (
                "packed-flags-properties.txt",
                "direct_counter: 5\nindirect_counter: 3\n",
            ),
            (
                "packed-direct-properties.txt",
                "direct_counter: 5\nindirect_counter: 3\n",
            ),
            (
                "packed-indirect-properties.txt",
                "direct_counter: 5\nindirect_counter: 3\n",
            ),
        ] {
            self.write(
                &format!("{ed}/{name}"),
                &format!("{}{counters}mandatory=true\n", gt(name)),
            );
        }

        // campaign transcripts
        self.write(
            &format!("{ed}/campaign-release.txt"),
            &format!(
                "{}inputs: 2500\noperations: 120\n",
                gt("campaign-release.txt")
            ),
        );
        self.write(
            &format!("{ed}/campaign-determinism.txt"),
            &format!(
                "{}determinism ok\nmatching stream hash: abc123\nmatching coverage hash: def456\n",
                gt("campaign-determinism.txt")
            ),
        );

        // split regression
        self.write(
            &format!("{ed}/split-regression.txt"),
            &format!(
                "{}manifest_ok: true\nVIO-6R5 read-only exit_code: 0\n",
                gt("split-regression.txt")
            ),
        );

        // R2 runtime proofs
        for name in &[
            "mixed-format-runtime.txt",
            "split-format-acquire.txt",
            "split-format-notification.txt",
            "split-format-reset.txt",
            "packed-format-poll.txt",
            "event-bool-bypass.txt",
            "event-queue-size.txt",
            "debug-gpa-redaction.txt",
        ] {
            self.write(&format!("{ed}/{name}"), &gt(name));
        }

        // split regression baseline (real file + real hash)
        let split_content = "// VIO-7A-R2 split regression baseline fixture\n";
        let split_hash = sha256_str(split_content.as_bytes());
        self.write("dummy_split_regression.rs", split_content);
        self.write(
            &format!("{ed}/SPLIT_REGRESSION_BASELINE.sha256"),
            &format!("dummy_split_regression.rs  {split_hash}\n"),
        );

        // minimizer
        self.write_bytes(
            &format!("{ed}/minimizer/original.bin"),
            b"original-content-for-minimizer",
        );
        self.write_bytes(&format!("{ed}/minimizer/minimized.bin"), b"mini");
        self.write_bytes(&format!("{ed}/minimizer/empty.bin"), b"");

        let orig_hash = sha256_str(b"original-content-for-minimizer");
        let mini_hash = sha256_str(b"mini");
        let empty_hash = sha256_str(b"");
        let fake_src_hash = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        self.write(
            &format!("{ed}/minimizer-real.txt"),
            &format!(
                "target: virtio-queue\nexit_code: 0\ncommand: cargo test\nworking_directory: {wd}\ngit_head: {code_head}\nfailure_class: timeout\noriginal_path: /tmp/original.bin\noriginal_sha256: {orig_hash}\noriginal_size: 30\nminimized_path: /tmp/minimized.bin\nminimized_sha256: {mini_hash}\nminimized_size: 4\nempty_path: /tmp/empty.bin\nempty_sha256: {empty_hash}\nempty_result: does-not-reproduce\nsource_hash_before: {fake_src_hash}\nsource_hash_after: {fake_src_hash}\nrestore_exit_code: 0\ngit_diff_exit_code: 0\n"
            ),
        );

        // mutation results
        self.write(
            &format!("{ed}/mutation_results.txt"),
            "survived: 0\ninvalid: 0\nnot_applied: 0\nenvironmental_failure: 0\nsemantic_killed: 20\nharness_killed: 8\nguard_killed: 2\ntotal: 30\n",
        );

        // mutation transcripts (30 files)
        std::fs::create_dir_all(self.ev_dir.join("mutation-transcripts")).unwrap();
        let fake_hash = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        for i in 1..=20 {
            let id = format!("S{i:02}");
            self.write(&format!("{ed}/mutation-transcripts/{id}.txt"), &format!(
                "mutation_id: {id}\nclassification: SEMANTIC_KILL\nsource_path: crates/virtio-queue/src/lib.rs\nsource_hash_before: {fake_hash}\nsource_hash_after: {fake_hash}\ncompile_exit_code: 0\ntest_exit_code: 1\nkill_reason: test failure for {id}\nrestore_exit_code: 0\ngit_diff_exit_code: 0\ngit_status: clean\n"
            ));
        }
        for i in 1..=8 {
            let id = format!("H{i:02}");
            self.write(&format!("{ed}/mutation-transcripts/{id}.txt"), &format!(
                "mutation_id: {id}\nclassification: HARNESS_KILL\nsource_path: crates/virtio-queue/src/ring.rs\nsource_hash_before: {fake_hash}\nsource_hash_after: {fake_hash}\ncompile_exit_code: 0\ntest_exit_code: 1\nkill_reason: harness failure for {id}\nrestore_exit_code: 0\ngit_diff_exit_code: 0\ngit_status: clean\n"
            ));
        }
        for i in 1..=2 {
            let id = format!("G{i:02}");
            self.write(&format!("{ed}/mutation-transcripts/{id}.txt"), &format!(
                "mutation_id: {id}\nclassification: GUARD_KILL\nsource_path: crates/virtio-queue/src/packed/event.rs\nsource_hash_before: {fake_hash}\nsource_hash_after: {fake_hash}\ncompile_exit_code: 0\ntest_exit_code: 1\nkill_reason: guard failure for {id}\nrestore_exit_code: 0\ngit_diff_exit_code: 0\ngit_status: clean\n"
            ));
        }

        // mutation summaries
        let sem_ids: Vec<String> = (1..=20).map(|i| format!("S{i:02}")).collect();
        let har_ids: Vec<String> = (1..=8).map(|i| format!("H{i:02}")).collect();
        let grd_ids: Vec<String> = (1..=2).map(|i| format!("G{i:02}")).collect();
        self.write(
            &format!("{ed}/semantic-mutation-summary.txt"),
            &format!("SEMANTIC_KILL mutations:\n{}\n", sem_ids.join("\n")),
        );
        self.write(
            &format!("{ed}/harness-mutation-summary.txt"),
            &format!("HARNESS_KILL mutations:\n{}\n", har_ids.join("\n")),
        );
        self.write(
            &format!("{ed}/guard-mutation-summary.txt"),
            &format!("GUARD_KILL mutations:\n{}\n", grd_ids.join("\n")),
        );

        // placeholder SUMMARY (overwritten by finalize_summary)
        self.write(
            &format!("{ed}/SUMMARY.txt"),
            "VIO-7A-R2 closeout SUMMARY\nCODE_HEAD: pending\nEVIDENCE_CONTENT_SEAL: pending\n",
        );
    }

    // ── workflow methods ─────────────────────────────────────────────────

    /// **CODE_HEAD / FULL mode.**
    ///
    /// 1. Commit source + locked test files only → CODE_HEAD.
    /// 2. Write evidence on disk with the known CODE_HEAD (no amend, no circularity).
    /// 3. Finalize SUMMARY with seal.
    ///
    /// Evidence remains **uncommitted**.  FULL mode does not require a clean
    /// worktree — it only requires `git rev-parse HEAD == CODE_HEAD`.
    pub fn build_full_pack(
        &self,
        locked_test_path: &str,
        locked_test_hash: &str,
        fixture_helper_path: &str,
        fixture_helper_hash: &str,
    ) -> CodeHeadPack {
        // Write source + locked test files
        self.write("src/lib.rs", "// VIO-7A-R2 source\npub fn dummy() {}\n");
        self.git_add_all();
        let code_head = self.git_commit("CODE_HEAD: source and locked test files");

        // Write evidence with the real CODE_HEAD (no placeholders)
        self.build_complete_evidence(
            locked_test_path,
            locked_test_hash,
            fixture_helper_path,
            fixture_helper_hash,
            &code_head,
        );

        self.finalize_summary(&code_head);
        let seal = self.compute_seal();
        CodeHeadPack { code_head, seal }
    }

    /// **EVIDENCE_HEAD / READ-ONLY mode.**
    ///
    /// 1. Calls [`build_full_pack`] → CODE_HEAD with uncommitted evidence.
    /// 2. Asserts FULL verifier passes.
    /// 3. `git add` all evidence including SUMMARY → commit EVIDENCE_HEAD.
    /// 4. Asserts worktree clean, SUMMARY tracked, READ-ONLY passes.
    pub fn build_and_commit_evidence(
        &self,
        locked_test_path: &str,
        locked_test_hash: &str,
        fixture_helper_path: &str,
        fixture_helper_hash: &str,
    ) -> EvidenceHeadPack {
        let pack = self.build_full_pack(
            locked_test_path,
            locked_test_hash,
            fixture_helper_path,
            fixture_helper_hash,
        );

        // Verify FULL passes on CODE_HEAD with uncommitted evidence
        let (ok, stdout) = self.verify(&["evidence/VIO-7A-R2"]);
        assert!(ok, "FULL must pass before EVIDENCE_HEAD commit: {stdout}");

        // Commit evidence pack (includes SUMMARY.txt — no .gitignore)
        self.git_add_all();
        let evidence_head = self.git_commit("EVIDENCE_HEAD: add complete evidence pack");

        // Worktree must be clean
        assert!(
            self.git_status_porcelain().is_empty(),
            "worktree must be clean after EVIDENCE_HEAD commit"
        );

        // SUMMARY must be tracked in EVIDENCE_HEAD
        assert!(
            self.git_ls_files_contains("evidence/VIO-7A-R2/SUMMARY.txt"),
            "SUMMARY.txt must be tracked in EVIDENCE_HEAD"
        );

        // `git show HEAD:SUMMARY.txt` must match worktree byte-exact
        let head_summary = self.git_show_head("evidence/VIO-7A-R2/SUMMARY.txt");
        let wt_summary =
            std::fs::read_to_string(self.dir.join("evidence/VIO-7A-R2/SUMMARY.txt")).unwrap();
        assert_eq!(
            head_summary, wt_summary,
            "git show HEAD:SUMMARY.txt must match worktree"
        );

        EvidenceHeadPack {
            code_head: pack.code_head,
            evidence_head,
            seal: pack.seal,
        }
    }
}
