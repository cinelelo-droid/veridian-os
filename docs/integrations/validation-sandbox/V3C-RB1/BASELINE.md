# V3C-RB1 baseline

RB1 starts from the externally captured clean RB0.R2 checkpoint `4991c6943a2ba44c094924352b29ec0d39933318` on branch `validation-plane-b-rb0`. The RB0 worktree remains a separate, clean worktree and is not edited by RB1.

- RB1 branch: `validation-plane-b-rb1`
- RB1 base: `4991c6943a2ba44c094924352b29ec0d39933318`
- Functional delta: `0`
- Allowed paths: `docs/integrations/validation-sandbox/V3C/**` and `docs/integrations/validation-sandbox/V3C-RB1/**`
- Prohibited functional paths: Cargo, crates, kernel, bootloader, init, shared, libveridian, tests, VFS/V8/hardening and RB0 evidence.
- Superseded source snapshot hash: `8d060b6cf55a5b3667b54a3beb0b086466e2e76d2941906a31dc96a281e9aaf6`.
- Fresh source-bound RB1 surface hash: `36bcc756cb60811b647060e2f74b12b4cbc7503ed9f556a39886b0c97f0c7b82`.
- Fresh derived surface hash: `6e615a091140caea8ae19c824c1480fd97c97ce379d5590c4793c269155c2108`.

RB1 does not implement `RealVfsAdapter`, D3, D4, a validation-model import, tests, fault instrumentation, mutation campaigns, CLI, ABI checks, V8, kernel, transport or hardening.
