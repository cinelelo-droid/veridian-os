# Handoff to Lane 9 — two gate fixes from Lane 8's SEC-02 verification

Patch: `scratch/l8/handoff-l9/l9-gate-cwd-and-token-guard.patch` (84 lines,
applies to `tools/ci-boot-smoke.ps1` as it stands at 721eb46e4, i.e. with the
`-ProjectRoot` parameter already present).

The gate remains yours. Nothing here is a fork; take, rewrite or reject the
two changes on their merits. Both were forced by a wrong result I published and
then had to retract, so they are regression-hardening, not style.

## 1. `Invoke-Build` must run in `$ProjectRoot` (correctness bug)

`Invoke-Main` opens `Push-Location $ProjectRoot` around the git stamp and pops
it before the build, while `Invoke-Cargo` inherits the *process* CWD. Net
effect when the gate is launched from anywhere other than the tree under test:

* cargo builds the caller's workspace (wrong source, wrong `.cargo/config.toml`),
* `Stage-Image` then reads `$ProjectRoot/target` and copies whatever another
  lane last left there,
* the shipped image is a mixture of two trees and proves nothing.

That is exactly how I first "observed" `[init] ERROR: unowned declared-window
retype minted a cap!`: the booted kernel contained **0** copies of
`refusal-gate F-L7-SEC02-1` because it came from my pre-fix worktree.

Fix: rename the body to `Invoke-BuildInRoot` and wrap it:

```powershell
function Invoke-Build($members, [string]$buildLog) {
    Push-Location $ProjectRoot
    try { return Invoke-BuildInRoot $members $buildLog }
    finally { Pop-Location }
}
```

## 2. `-RequireKernelToken` — attribute the image before any marker claim

New optional parameter (default empty = current behaviour):

```powershell
[string[]]$RequireKernelToken = @()
```

After `Stage-Image`, before QEMU, each token is counted byte-exactly in
`EFI/veridian/kernel.bin` (`Get-ImageTokenCount`: read bytes, map 1:1 through
Latin-1/28591 — a UTF-8 round trip would mangle arbitrary load sections). A
zero count is `Exit-Harness`, and every count is written to the sidecar as
`required_kernel_token[<token>]=<n>`.

Validated standalone against a real image built from the integration tree:

```
present : 2      # 'refusal-gate F-L7-SEC02-1'
bogus   : 0      # 'refusal-gate F-XX-NOSUCH-9'
missing : -1     # unreadable path
```

Usage for the SEC-02 boot:

```
-RequireKernelToken "refusal-gate F-L7-SEC02-1"
```

A boot that cannot prove which kernel it booted is not evidence; this makes
the proof mechanical instead of a matter of my memory of what I built.

## Not changed, on purpose

* The registry line `[REG] reply-failure tolerated: FAIL` stays a **known-red**
  and is **not** exempted here. Lane 8's earlier recommendation (split
  `timed_out=0` into `SKIP (budget)`, exempt the token) is a separate policy
  decision for you and the Chief; silencing it inside the gate would be the
  wrong place to settle it.
* `-ProjectRoot` itself (Lane 8's earlier addition) is unchanged.
