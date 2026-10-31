# r29-dq — DQ-29-1: TCG SVM capability probe (this box, QEMU 6.2.0)

Step 29.3, lane `p29/c-vmm`. Probe executed **this lane on this box**
(`devin-box`, Intel Xeon Platinum 8559C — `vmx` host flag, `/dev/kvm`
present but Intel-only; no `svm` anywhere in `/proc/cpuinfo`). Evidence
class for every line below: **T** (emulated TCG probe of what the
hypervisor *advertises*), never hardware truth.

## Method

```text
qemu-system-x86_64 -accel tcg -machine q35 -qmp stdio -display none
  {"execute":"qmp_capabilities"}
  {"execute":"query-cpu-model-expansion","arguments":{"type":"static","model":{"name":"qemu64"}}}
  {"execute":"query-cpu-model-expansion","arguments":{"type":"static","model":{"name":"EPYC"}}}
  {"execute":"query-cpu-model-expansion","arguments":{"type":"static","model":{"name":"max"}}}
  {"execute":"quit"}
```

Raw wire transcripts (untruncated):

* `qmp-probe-commands.txt` — the commands sent, verbatim.
* `qmp-cpu-model-expansion.jsonl` — the full QMP replies, verbatim.
* `qmp-qemu64-svm-npt-expansion.jsonl` — expansion of the pinned
  profile model `qemu64,+svm,+npt`, verbatim.

## Verbatim answer (QEMU 6.2.0, Debian 1:6.2+dfsg-2ubuntu6.31)

`query-cpu-model-expansion` static expansion under `-accel tcg`:

| model | svm | npt | nrip-save | vmx | svm-lock | decodeassists | flushbyasid | vmcb-clean | v-vmsave-vmload | vgif |
|---|---|---|---|---|---|---|---|---|---|---|
| `qemu64` | true | **false** | **false** | false | false | false | false | false | false | false |
| `EPYC` | true | true | **true** | false | false | false | false | false | false | false |
| `max` | true | true | **false** | false | false | false | false | false | false | true |
| `qemu64` + `{svm:true,npt:true}` (the pinned profile CPU) | true | true | **false** | false | false | false | false | false | false | false |

`-cpu qemu64,+svm,+npt` is **accepted** under TCG (the expansion above
was produced by `-cpu qemu64,+svm,+npt -machine q35 -accel tcg` and
handshook QMP cleanly; `vendor=AuthenticAMD`, `family=15`).

Notes on the verbatim record vs the planning lane's pre-run summary:

* The planning lane recorded `svm=true, npt=true, nrip-save=false,
  vmx=false`. That tuple is verbatim true for `max` and for
  `qemu64,+svm,+npt`; bare `qemu64` has `npt=false` (NPT is only
  present via the `+npt` override — the TCG profile must pass it
  explicitly).
* **EPYC anomaly (recorded, not actioned):** the `EPYC` expansion
  advertises `nrip-save=true` under TCG 6.2.0. Whether TCG's SVM exit
  paths actually fill `next_rip` correctly for the intercept set was
  NOT probed and is out of scope — the standing rulings (P29-R5/R6) pin
  TCG to the refusal leg regardless, and the K legs are architected for
  the AMD nested-KVM box. This is a fidelity note for the re-reviewer,
  not a reclassification.

## Answer to DQ-29-1

TCG on this box advertises `svm`+`npt` to guests but **not**
`nrip-save` on the pinned profile CPU (`qemu64,+svm,+npt`; also `max`).
The kernel's standing ruling refuses SVM guests without NRIPS
(`svm.rs` `MissingCapability("nrips")`, no byte-advance fallback).

**Ring-3 `vmrun` runtime evidence is class K** (AMD nested-KVM box —
provisioning is user-owned). TCG carries the **fail-closed refusal leg
only** (P29-R5). No shadow-paging/instruction-decode fallback is
scheduled (P29-R6).
