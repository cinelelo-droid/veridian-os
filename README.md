# VeridianOS

> **Alpha / research artifact — private publication.** VeridianOS is under active
> development and is not production-ready.

## Branch navigation

[Branch guide and complete catalog](docs/branches/README.md):
**199 retained branches**, **1646 archived branch tips** and the 62 open PRs
with their dependencies. The guide separates integration lines, pending work,
recovered local snapshots and historical archives, and explains how to restore
an archived branch.

## Phase status

R-2 remains in progress. Active branches and archived checkpoints are indexed in
the branch guide. A published ref is not a claim of production readiness or
hardware validation.

## Historical publication seals

- `refs/seals/r02b-i3b-head` → `4d69764b517be78eac1305c93c4fa8737abf8f5a`
- `refs/seals/r02b-i3ar2-evidence` → `552c5e7dcd6f4e88de99d3313360ad5a4e56df1f`

## How to verify

The repository is private. With GitHub access, clone a mirror and verify the
historical commit IDs. The seal names above identify earlier publication records;
this GitHub remote does not advertise a `refs/seals/*` namespace:

```bash
git clone --mirror https://github.com/cinelelo-droid/veridian-os.git /tmp/v-veridian-os.git
git --git-dir=/tmp/v-veridian-os.git rev-parse 4d69764b517be78eac1305c93c4fa8737abf8f5a^{commit}
git --git-dir=/tmp/v-veridian-os.git rev-parse 552c5e7dcd6f4e88de99d3313360ad5a4e56df1f^{commit}
```

Historical branch tips are retained as annotated `archive/2026-10-31/*` tags.
The branch guide maps every original branch name to its retained branch or archive
tag, preserving the original commit IDs and history.

## License

MIT OR Apache-2.0; see [LICENSE](LICENSE).
