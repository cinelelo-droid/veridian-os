# L5 bridge map (Task 5.1) — WIP launch proof

Status: WIP, lane `orch3/lane5-bridge`, base `origin/integration-next`
`5eb7e7b75`. Round 1: map the bridge path in integration-next
(`alpha/l5-linux-bridge` work) and its real consumer; diagram with
`file:line` per hop. Investigation in progress; this commit is the
first-push launch proof only.

Disk note: host free space fell below 5 GB during setup (2.0 GB at
sparse-worktree creation); no cargo build and no QEMU boot will run
under that threshold (plano-v2 s0.6). This lane is in a sparse
worktree (40 MB) because a full worktree needs about 4.9 GB and the
full checkout failed with `unable to write file` on large kernel logs.
