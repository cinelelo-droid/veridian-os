# VeridianOS

> **Alpha / research artifact — private publication.** VeridianOS is under active
> development and is not production-ready.

## Phase status

R-2 remains in progress. This repository publishes the complete local branch and
tag topology, including sealed checkpoints; a published ref is not a claim of
production readiness or hardware validation.

## Publication seals

- `refs/seals/r02b-i3b-head` → `4d69764b517be78eac1305c93c4fa8737abf8f5a`
- `refs/seals/r02b-i3ar2-evidence` → `552c5e7dcd6f4e88de99d3313360ad5a4e56df1f`

## How to verify

The repository is private. With GitHub access, clone a mirror and resolve the
sealed refs:

```bash
git clone --mirror git@github.com:leo7martins/veridian-os.git /tmp/v-veridian-os.git
git --git-dir=/tmp/v-veridian-os.git rev-parse refs/seals/r02b-i3b-head
git --git-dir=/tmp/v-veridian-os.git rev-parse refs/seals/r02b-i3ar2-evidence
```

All branch and tag refs are retained; verification must not require a force-push
or history rewrite.

## License

MIT OR Apache-2.0; see [LICENSE](LICENSE).
