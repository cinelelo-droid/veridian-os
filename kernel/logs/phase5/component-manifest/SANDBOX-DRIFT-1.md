# SANDBOX-DRIFT-1 Report — C4 Component Manifest

**Campaign:** C4 — Component Manifest
**Sandbox:** `component-manifest-sandbox` at `C:\Users\leo1l\veridian-component-manifest-sandbox`
**Sealed commit:** `5d3c1a46e034f3c3dd56b0ce53b228edd023d382`
**Sandbox HEAD:** `12d9ae2d7aa909108631aae9fcd3fc144eded8cf` (branch `main`)
**Drift:** +1 commit ahead of seal (SANDBOX-DRIFT-1)
**Date:** 2026-08-29

## R4 Inspection

Per rule R4, I inspected the +1 commit that the sandbox HEAD is ahead of its seal.

### Drift commit

```
commit 12d9ae2d7aa909108631aae9fcd3fc144eded8cf
Author:     Veridian Sandbox <sandbox@veridian.local>
AuthorDate: Fri Aug 28 19:20:12 2026 +0100
Commit:     Veridian Sandbox <sandbox@veridian.local>
CommitDate: Fri Aug 28 19:20:12 2026 +0100

    docs: add private publication status and verification metadata
```

### Files changed

```
 README.md | 22 ++++++++++++++++++++++
 1 file changed, 22 insertions(+)
```

### Diff

```diff
diff --git a/README.md b/README.md
index 772157d..b7b7698 100644
--- a/README.md
+++ b/README.md
@@ -1,5 +1,27 @@
 # veridian-component-manifest-sandbox

+> **Alpha / research artifact — private publication.** This independent sandbox
+> is ready for architectural review and is not a production installer or
+> capability authority.
+
+## Publication status and seal
+
+CM-0 through CM-8 are closed in this checkout. The pinned publication commit is
+`5d3c1a46e034f3c3dd56b0ce53b228edd023d382` on `main`; acceptance evidence is
+kept under `evidence/`.
+
+## How to verify
+
+With GitHub access to this private repository:
+
+```bash
+git clone --mirror git@github.com:leo7martins/veridian-component-manifest-sandbox.git /tmp/v-veridian-component-manifest-sandbox.git
+git --git-dir=/tmp/v-veridian-component-manifest-sandbox.git rev-parse refs/heads/main
+```
+
+The command must resolve to the pinned commit without force-pushes or history
+rewrites.
+
 Independent sandbox for the VeridianOS **component manifest** model.
```

## Classification

**EVIDENCE-ONLY.** The drift commit `12d9ae2d` changes only `README.md` (+22 lines,
0 deletions). The added content is documentation: publication status, seal
reference, and verification instructions. **No source code, no Cargo.toml, no
Cargo.lock, no test files, no build scripts are modified.**

## Decision

Per R4, I do **NOT** adopt the drift commit. My worktree branches from the sealed
commit `5d3c1a46`, not from the drift HEAD `12d9ae2d`. The drift commit contains no
code I need; it is purely metadata about the sandbox's publication status.

## Verification commands (reproducible)

```bash
cd /mnt/c/Users/leo1l/veridian-component-manifest-sandbox
env GIT_DISCOVERY_ACROSS_FILESYSTEM=1 git rev-parse HEAD
# 12d9ae2d7aa909108631aae9fcd3fc144eded8cf

env GIT_DISCOVERY_ACROSS_FILESYSTEM=1 git rev-parse --verify 5d3c1a46
# 5d3c1a46e034f3c3dd56b0ce53b228edd023d382

env GIT_DISCOVERY_ACROSS_FILESYSTEM=1 git rev-list --count 5d3c1a46..HEAD
# 1

env GIT_DISCOVERY_ACROSS_FILESYSTEM=1 git log --oneline 5d3c1a46..HEAD
# 12d9ae2 docs: add private publication status and verification metadata

env GIT_DISCOVERY_ACROSS_FILESYSTEM=1 git show --stat 12d9ae2d
# README.md | 22 ++++++++++++++++++++++
# 1 file changed, 22 insertions(+)
```
