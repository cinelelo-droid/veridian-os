# V3C-RB1 pinned source provenance

All source facts are read with `git show`/`git rev-parse` from exact objects.

| source | commit | tree | repository |
|---|---|---|---|
| integrated live VFS | `7d459be6b6fc12d21cf55dab697d3dff1cd805b2` | `20c84b899021a1fe411042448a983d9cd7c53382` | `C:/Users/leo1l/.gemini/antigravity/scratch/veridian-os-vfs-integration-worktree` |
| canonical Validation | `e2cf8307c5d952d06d2a2f751511cf4a827b1779` | `bee39ea1090e8a99272ee48f8da1ff1030185b54` | `C:/Users/leo1l/veridian-authoritative-provenance/validation-e2cf8307` |
| canonical VFS freeze cross-check | `c04034e238a4b1acb800988eaacff9fd91543059` | `3a350c5bd48b3025d849ce2c6793c30bebeafbb3` | `C:/Users/leo1l/veridian-vfs-proto-sandbox` |

The freeze tree is a byte-identity cross-check for the canonical 17-file VFS crate. It does not replace the integrated target for target paths, symbols or line spans. Replace refs are absent and graft files are absent in all three repositories. The generators fail if any pinned commit, tree, blob, owner, signature or source span cannot be resolved.

The old `8d060b6c...` hash is retained only in migration/decision evidence, never as an active source authority.
