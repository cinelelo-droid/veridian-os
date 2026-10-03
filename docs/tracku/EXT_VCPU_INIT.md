# ext-vcpu-init -- target delivery contract

Base: 9c098e0c1981b9cde0919d279a9e9fc1861169a7. Branch: feat/ext-vcpu-init.

The approved row 94 SYS_VM_VCPU_INIT is additive to row 93. Its register map,
authority, refusal codes, BSP policy, WaitSipi fence and SIPI-release phase are
normative in docs/ring0/VM_VCPU_INIT_CONTRACT.md. The new phase occupies RDX in
the new row; no existing signature changes. The section 13 amendment records
the changed const twins, dispatch body/arms/members and freeze doc hash.

The clear and all guard branches are extracted live by r_ext_vcpu_init.rs.
The two-vCPU, lock, lifecycle and register-bank products extend the prior
engines. Concrete counts and carrier bounds will be filled from their logs.
No claim of AP userspace or a complete architectural register reset is made.
Prior lane evidence and defect assertions are preserved.
