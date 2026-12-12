# L4 — Linux boot (Task 4.1): exact stop points, 2026-12-10

Lane: `orch3/lane4-linuxboot`, worktree `/home/leonardo/wt/orch3-lane4`.
Base: `5eb7e7b75055fd71a5abf2e8cb93f2a86705855b` (origin/integration-next
and origin/orch3/lane4-linuxboot identical; merge in the lane worktree:
"Already up to date", no conflict). Evidence class for this round:
**none claimed** — no cargo build and no QEMU boot ran (see stop point 1).
This is a documentation-only change; CI tcg-smoke on the pushed SHA is
**CI-unverified** (no `gh` CLI on this host).

## Host facts observed

- `df -h /`: 24 GB free at lane start, then 1.9 GB and 1.8 GB free
  (98% used, 80 GB volume) once the parallel lane worktrees landed
  (each ~4.9 GB checkout under `/home/leonardo/wt/orch3-lane*`).
- `/dev/kvm`: `user:leonardo:rw-` ACL present (getfacl), so KVM is
  usable by this user despite no `kvm` group membership.
- CPU: AMD Ryzen 5 7500F; `/proc/cpuinfo` flags include `svm`, `npt`
  and `nrip_save` — the script's AMD vendor gate
  (`tools/run-qemu-linux-kvm.sh:144-148`) would pass with
  `-cpu host,+nx,+xsave,+svm,+npt,+nrip-save`.
- QEMU 8.2.2 present; `/usr/share/OVMF/OVMF_CODE_4M.fd` present;
  `llvm-objcopy` present in the rustup sysroot (script line 326-328).
- Missing host tools: `bison`, `flex` (all other build.sh prerequisites
  present: curl, tar, sha256sum, make, gcc, g++, bc, rsync, cpio,
  perl, unzip, file, python3).

## Exact stop points, in run order

1. **Disk gate (blocks everything).** Plano-v2 §0.6: below 5 GB free,
   stop builds and boots and report. Observed 1.8 GB free, so no cargo
   build and no QEMU boot was started in this round. Cleanup is the
   architect's (plano v1 §3 Passo 0); this lane deleted nothing.
2. **Linux payload absent.** The Linux-guest mode is
   `--linux-guest-carrier` (`tools/run-qemu-linux-kvm.sh:61-65`). Its
   builder dies before any cargo invocation when the payload pair is
   missing (`run-qemu-linux-kvm.sh:290-291`):
   `linux-guest payload missing under target/linux-guest — run
   tools/linux-guest/build.sh first`. Observed:
   `target/linux-guest/` does not exist in this worktree, and the group
   target `/home/leonardo/veridian-os/target-linux` does not exist yet.
3. **Payload build prerequisites.** `tools/linux-guest/build.sh:78-80`
   requires `bison` and `flex`, both missing on this host, so the
   payload build would die at the `need_cmd` loop before fetching.
   After that gate it fetches Buildroot 2026.08 from buildroot.org
   (`build.sh:86-94`, network required) and compiles ~30-60 min
   (`tools/linux-guest/README.md:75`). That payload build is L16's
   queue item in plano-v2 §4; L4 should consume its output, not
   duplicate it. Note `README.md:91-94` still says "no KVM … never
   claimed from this box" — stale on this host (ACL above contradicts
   it); the retired `--linux-guest-smoke` consumer it names
   (`README.md:20-26`) was replaced by `--linux-guest-carrier`.
4. **CARGO_TARGET_DIR plumbing mismatch.** The mandated group target
   is `/home/leonardo/veridian-os/target-linux`, but the script
   hardcodes repo-relative `target/...` artifact paths
   (`run-qemu-linux-kvm.sh:256`, `:270`, `:317-321`, `:331-336`,
   `:343-362`, and the ESP drive at `:508`). With `CARGO_TARGET_DIR`
   set to the group dir, cargo writes there while the script copies
   from `./target/...`, so the carrier build would fail at the first
   `cp`. Fix options for Task 4.2 (script is L4-owned per plano v1 §6):
   honour `${CARGO_TARGET_DIR:-$project_root/target}`, or symlink
   `./target` to the group dir for the run. Not done here: disk gate.
5. **QEMU slot wrapper not on this branch.** `tools/with-qemu-slot.sh`
   does not exist on `integration-next`/`orch3/lane4-linuxboot`; it
   exists only in the lane9 worktree (`orch3/lane9-ci`, unmerged).
   Invoking that copy by absolute path gives flock slot 2
   (`/tmp/veridian-qemu-2.lock`, its lines 36-42); it has no `RUN_ROOT`
   handling. L9 owns that file (plano v1 §6) — integration is the
   architect's, not L4's, so this lane does not copy or modify it.

## What was not run, and the exact next run when disk allows

No `--hypervisor-probe`, `--userland-kv-smoke` or
`--linux-guest-carrier` invocation happened, so there is no boot log
and no KVM-local or TCG-CI evidence for 4.1 yet. When ≥8 GB is free:

1. Install `bison flex` (or take the payload from L16).
2. Build the payload: `tools/linux-guest/build.sh` (30-60 min, network).
3. Resolve stop point 4 (script fix or `target` symlink to
   `/home/leonardo/veridian-os/target-linux`).
4. Run through slot 2, e.g.
   `tools/with-qemu-slot.sh 2 tools/run-qemu-linux-kvm.sh --linux-guest-carrier --run-timeout 300`
   with `CARGO_BUILD_JOBS=3` and the group `CARGO_TARGET_DIR`,
   capturing the full log (`target/phase11_7i-linux-guest-carrier-linux-kvm.log`,
   script line 543) and naming its last line as the stop point.
   `--hypervisor-probe` (script lines 545-546) is the cheaper
   diagnostic fallback if the carrier still stops pre-Linux.
