# REVIEW-INTERNAL-PHASE42 — the R0.14 phase exit gate

Internal adversarial + fidelity review — PLAN-PHASE42.md :107's six
verbatim axes. Review-lane discipline: report + pins + ledger row +
sidecar — never a fix. Anchors pinned at `hoplite/parion-f1e092d0` head
`681237db` ("merge p42/6-tails"). In-flight lanes recorded, never
touched: **G12** (`userland_rt/`, `shell/`, `user/ask/`,
`conformance/assist/`), **a-g1-corr** (`assistant/`, `userland_rt/`).

Method: every evidence pointer re-opened FRESH at `681237db` — the
cited doc/log/commit re-read, the cited claim checked against what is
there; never the table's own prose. Mechanical resolvers: every
`path :: needle` cite parsed and re-resolved verbatim; every
`file:line` re-opened; every commit SHA `git cat-file`'d; every
log's marker text matched; every claimed count re-run by the same
lexical commands.

## Per-axis verdicts

| axis | verdict | evidence |
| --- | --- | --- |
| (i) gate-audit re-derived | PASS | 13 milestone rows + 23 sub-rows re-derived; 30/30 roadmap line-range cites resolve; every evidence file present (75/75 paths); ~80 cited SHAs resolve; matrix stats internally consistent (395 = 38T+10H+267g+15HV+63n+2nvt) and independently re-counted (79 rows × 5 cols = 395 cells, 15 H-verified tags); svm.rs=1602 / vmx.rs=1608 / r41-k=3883 / manifest=1014 lines all exact; pin counts ×11/×12/×14/×12/×11/×10/×5 match the ledger claims. Two fidelity nits filed (F-42rev-1/2 — anchor staleness, never a verdict break). |
| (ii) `tools/release.sh --verify` | PASS | Own second build `--out target/release-42rev` from pinned inputs: build 22m40s, verify clean-rebuild 22m31s (total wall-clock 45m11s, 04:06:13→04:51:24Z). Manifest reproduced byte-identical — 25/25 artefact sha lines, all input pins identical; full verbatim in §verify. vs r42-3's committed manifest record (@9a5b7ee8): 21/25 identical, 4 differ (user-ask.elf, shell.elf, assistant.elf + initramfs.tar transitively) — fully accounted: `assistant/shell/user-ask` mains landed +1072 LoC between 9a5b7ee8..681237db (u13 + g-assist-1 landings); source-honest advancement, the manifest's `source_commit` names it. The 25-line sha set is recorded verbatim in the sidecar. |
| (iii) boundary lists fidelity | PASS | 157/157 `path :: needle` needles resolve across 36 files (4 parser-artifact misses were file-existence cites in prose, all files present); S-1..S-6 supported cells all rest on committed logs with verbatim markers; G-1..G-15 every cell names class + park/owner verbatim; R-1..R-6 normative cites resolve; disjointness holds by distinct subjects (emulated-VT-d supported vs real-VT-d gated); §4.3 carried ⊆ gated verified row-by-row — all 31 audit §5 rows land (the one combined s5.1-ir/XCPU-7/LAST_SWITCHED_OUT/≤4-CPU row splits to four §4.3 rows, all covered); live carries' subjects appear verbatim inside their named G-cells. |
| (iv) roadmap exit tested literally | PASS | Cell-by-cell sweep across the five phase docs for pointerless verifiable claims: every checked cell carries a pointer or resolves structurally — §3.2's two prose evidence cells carry `(:97–105)`/`(:106–118)` roadmap cites; direction §3 venue table complete (7 rows: 6 audit carries + m-38-2); "49 nodes (48 huge + 1 store)" corroborated verbatim at `ai-g8-hugepage.cmd.txt:76`; the runner's feature triple identical across `run-userland-tcg.sh`/`release.sh`/`RELEASE-1.0.md`; TCB headline counts re-run exactly (248 / 140,584 / 556 / 132; VMX 82/17, SVM 40/6). |
| (v) evasion hunt | PASS | Roster: no skipped sub-rows — audit's 23 rows cover all 24 roadmap `## R0.*` sub-headings + the unheaded deferred-phase section (R0.1B.4). Over-read: none — S-cells all scoped under-emulation/TCG, gated real-VT-d never claimed by S-4. Prose-pins: none — asserting pins are functional tests in-tree. Unverifiable logs: none — all supported cells rest on committed logs with markers verified; the HYPERVISOR_STATE-quoted historical K-box logs (`output.log`/`linux-run2.log`) rest on nothing in-tree but are relayed "historical evidence only" + A-42-1-2 disclosed — never load-bearing. Pending-signoff leakage: none — marker intact at :1090–1098, "Never a closed claim unearned", zero R0.14-CLOSED claims in doc body. Two notes filed (F-42rev-3/4 — unresolvable disclosed-history SHAs). |
| (vi) reproduction pass | PASS | ~80 cited SHAs re-resolved (2 fail as disclosed recorded-history — F-42rev-3/4); every TCG chain marker + cell pointer re-resolved from committed logs; TCB counts + split re-derived exactly; the release manifest's own pins re-derived — artefact sha set byte-identical on the second build (§verify), input pins identical, `sha256sum -c` clean. Zero failed-to-reproduce. |

## Findings

| id | severity | cell | what | reproduction |
| --- | --- | --- | --- | --- |
| **F-42rev-1** | m | gate audit §4 evidence column | Twelve `file:line` anchors stale at cited line across five rows — relayed verbatim from `KERNEL_INVARIANTS` without re-aim (the drift is the source doc's own anchors, written before `space.rs`'s Phase-19–39 growth): CAP-001 `capability.rs:282`→:318 `created_cap_rights`, `:410`→:449 `mint`; CAP-002 `cdt.rs:135`→:163 `revoke`, `:204`→:232 `is_valid_at`, `space.rs:3260`→:6517/:7800 `revoke_cap_in_slot`, `:4455`→:8184 `reclaim_pass`, `:5267`→:9188 `orphan_sweep`, `:4356`→:8057 `destroy_cspace`; CAP-003 `cap_usable` `:918`→:1474 (space.rs); MM-001 `create_new_vspace:749`→:931 (vmm.rs); DMA-001 `space.rs:1912/2019`→:3968/:4090 `dma_domain_map`/`unmap`. The same rows' `elf.rs:54–84` + dispatch `:4439+` cites DO resolve; every named symbol + every asserting pin series resolves — the invariant check itself re-derives. | `grep -n 'fn created_cap_rights' kernel/src/cap/capability.rs` → :318 vs :282; `grep -n 'fn orphan_sweep\|fn reclaim_pass\|fn destroy_cspace\|fn revoke_cap_in_slot' kernel/src/cap/space.rs` → :9188/:8184/:8057/:6517 vs :5267/:4455/:4356/:3260; `grep -n 'fn cap_usable\|fn insert_cap_slot' kernel/src/cap/space.rs` → :1474/:1479 vs :918/:948; `grep -n 'fn dma_domain_map' kernel/src/cap/space.rs` → :3968 vs :1912. |
| **F-42rev-2** | m | gate audit §3.1 R0.7 evidence | `kernel/src/arch/x86_64/intel_vtd.rs:108–189` — wrong directory; the file lives at `kernel/src/iommu/intel_vtd.rs` (never at the arch path — not even at audit head `2b04972b`). The cited range's content verified (prepare `programmed=false` + RMRR deny-list + `program_blocked_unit` cfg-gated `iommu-program`, `confirm_te` check :198); the audit relayed `IOMMU_STATE` :30's relative cite and prefixed the wrong dir. | `ls kernel/src/arch/x86_64/intel_vtd.rs` → absent; `git show 2b04972b:kernel/src/arch/x86_64/intel_vtd.rs` → absent there too; `sed -n '108,189p' kernel/src/iommu/intel_vtd.rs` → the claimed machinery. |
| **F-42rev-3** | n | direction §1 provenance | "the boundary doc landed `9a366987`, pushed `d05f766e`" — `d05f766e` does not resolve (not an object, not any ref) — the lane's pre-rebase push hash, superseded by `9a366987` (which IS the pushed+merged commit, `bb45b734`'s second parent). The sentence already names the correct landed SHA; nothing load-bearing. Same stale hash echoes in `r42-5-direction.cmd.txt:7` (sidecar verbatim-history, convention-covered). | `git cat-file -t d05f766e` → fails; `git cat-file -t 9a366987` → commit. |
| **F-42rev-4** | n | r42-3 sidecar :2 | Earlier-run source SHA `60965148` does not resolve (the lane's own rebase pruned it); the sidecar itself discloses "the two earlier runs at `672dcc5d` and `60965148` are recorded history" (`672dcc5d` resolves; `60965148` does not). Load-bearing `source_commit=9a5b7ee8` resolves. Disclosed verbatim-history per the sidecar convention — filed for the reproduction ledger's completeness. | `git cat-file -t 60965148` → fails; `git cat-file -t 672dcc5d` / `9a5b7ee8` → commit. |

Distribution: **0 critical / 0 major / 2 minor / 2 notes.**

Minor dispositions (SOUND-class): F-42rev-1/2 are evidence-anchor
fidelity nits in the audit's relayed cites — every named symbol and
pin series resolves; a corrective lane re-aims the stale anchors or
accepts the recorded drift (the r41-rev drift convention). F-42rev-3/4
are disclosed recorded-history in their own texts.

## The `--verify` re-run verbatim

Own second build from the pinned inputs (`--out target/release-42rev`), then `--verify` (clean rebuild — buildroot `output/` wiped, never rides the incremental cache). Full log `kernel/logs/r42-rev/build-verify.log` (RUN_RC/VERIFY_RC markers embedded).

```
cmd=tools/release.sh --out target/release-42rev   (attempt 1 died [ERROR] bison not found
     at 04:02:51Z — the Buildroot leg's declared host deps missing on this box;
     installed bison 2:3.8.2 + flex 2.6.4 this lane, restarted clean)
R42REV_BUILD_START=2026-09-23T04:06:13Z epoch=1790136373
[RELEASE] out=…/target/release-42rev mode=build commit=681237db9a6d103b498e25202322eb9bad117fac dirty=no
…
[RELEASE] manifest declares 18 members
[RELEASE] esp staged: BOOTX64.EFI kernel.bin init.elf initramfs.tar (17 members; PE stamps normalized)
[RELEASE] d1.img staged (assistant=1)
[RELEASE] vmm_smoke.elf staged
buildroot=2026.08 kernel=7.1.13 sha256=87aaca4164ea9d5c8085854953018263f7963f07c22e73a2a2185cc98c581c34
[RELEASE] MANIFEST.sha256: 25 artefacts + input-pins header
[RELEASE] self-check: sha256sum -c clean
R42REV_BUILD_RC=0 at 2026-09-23T04:28:53Z epoch=1790137733     # build wall-clock 22m40s

cmd=tools/release.sh --verify --out target/release-42rev
R42REV_VERIFY_START=2026-09-23T04:28:53Z epoch=1790137733
[RELEASE] out=…/target/release-42rev.verify mode=verify commit=681237db9a6d103b498e25202322eb9bad117fac dirty=yes
…
buildroot=2026.08 kernel=7.1.13 sha256=87aaca4164ea9d5c8085854953018263f7963f07c22e73a2a2185cc98c581c34
[RELEASE] MANIFEST.sha256: 25 artefacts + input-pins header
[RELEASE] self-check: sha256sum -c clean
[VERIFY] reference=/home/ubuntu/repos/veridian-os/target/release-42rev/MANIFEST.sha256
[VERIFY] rebuilt  =/home/ubuntu/repos/veridian-os/target/release-42rev.verify/MANIFEST.sha256
[VERIFY] artefacts: byte-identical across the rebuild (25 lines)
[VERIFY] input pins: identical (toolchain/lockfile/ovmf/qemu/buildroot/features)
[VERIFY] note: source moved between the builds (commit 681237db9a6d103b498e25202322eb9bad117fac->681237db9a6d103b498e25202322eb9bad117fac, dirty no->yes) — artefact comparison above stands on its own
[VERIFY] PASS — manifest reproduced byte-identical on the pinned inputs (25 artefacts)
R42REV_VERIFY_RC=0 at 2026-09-23T04:51:24Z epoch=1790139084     # verify wall-clock 22m31s; total 45m11s
```

The `dirty no→yes` note is the tool's own honesty verbatim — the build's dirty eval ran at 04:06:13 before this lane's deliverable files materialized on disk (04:10+); the verify leg's ran after. The artefact sha set is unaffected (docs/tests/logs aren't release inputs). vs the committed manifest record (r42-3 sidecar verbatim, `source_commit=9a5b7ee8`): 21/25 artefact lines identical; the 4 diffs (`user-ask.elf`, `shell.elf`, `assistant.elf`, `initramfs.tar`) map 1:1 to landed source between 9a5b7ee8..681237db (`assistant/src/main.rs` +374, `shell/src/main.rs` +573, `user/ask/src/main.rs` +161; initramfs.tar carries the userland set transitively) — expected advancement, named by `source_commit`. The full 25-line sha set from this lane's build is embedded verbatim in `r42-rev.cmd.txt`. |

## Coverage

Cells re-derived: **13 milestone rows + 23 named sub-rows + 14
invariant rows + 31 carry rows + 6 supported + 15 gated + 6 refused +
7 direction venue rows + 25 manifest artefacts = 140 cells**; every
`path :: needle` cite (157 needles / 36 files), every `file:line`
anchor (~60), every roadmap line-range cite (30/30), every SHA
(~80, 2 disclosed-unresolvable), every numeric claim (TCB counts,
matrix split, pin counts, member count, line counts) re-run
mechanically. Sample notation per cell: the milestone row's verdict
against the re-opened evidence; the carry row's disposition against
its park location; the supported cell's marker text against the
committed log.

In-flight lanes recorded at `681237db` (never touched): G12, a-g1-corr.

## Reproduction ledger

Zero failed-to-reproduce across the phase's artefacts except the two
disclosed unresolvable SHAs (F-42rev-3/4 — each's context names the
superseding SHA verbatim). Every cited TCG chain re-resolved from
committed logs (marker chains `present_in_order`/`all_present_in_order`,
verdict lines, refusal codes). Every cell pointer resolves. Release
manifest pins: see §verify.

## Verdict

Verdict: SOUND

**SOUND** — all six axes PASS: the gate-audit table re-derived independently (axis i), `--verify` byte-identical on a second build (ii), boundary lists faithful + disjoint + carry ⊆ gated (iii), the literal roadmap exit holds cell-by-cell (iv), the evasion hunt found no skipped row, over-read, prose-pin, unverifiable supported cell, or leaked claim (v), zero failed-to-reproduce (vi). Findings 0 critical / 0 major / 2 minor / 2 notes — all fidelity nits or disclosed recorded-history, none load-bearing on a verdict. The minors' anchors are cited for a corrective pass; no discharge matrix required.

*Review lane — report + pins + ledger row + sidecar only; zero code
changes beyond the pin file. The architect produces the tag; this lane
produces the taggable state.*
