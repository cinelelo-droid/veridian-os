# Docs map

Two levels: what a stranger reads first (user-facing) vs the normative
and internal corpus the lanes produce and consume. One line per entry —
what it is and who it's for.

## User-facing

- [U71_NATIVE_WORKBENCH.md](U71_NATIVE_WORKBENCH.md) — Oficina nativa: quinze grupos de implementação, ferramentas para documentos, inspeção de ficheiros e cálculo, com reserva de expansão medida.
- [U72 — Espaços, perfis, recuperação, tabelas e comparação](U72_DESKTOP_SUITE.md) — Living native desktop guide.

- [QUICKSTART.md](QUICKSTART.md) — the TCG boot path verbatim:
  prerequisites, the one-command run, expected output, the honesty
  boundary. For anyone booting the system.
- [USERLAND.md](USERLAND.md) — the native userland surface: the
  service domains, the shell commands, the spawnable programs. For
  anyone driving the booted session.
- [tracku/U41_PROCESS_CONTROL.md](tracku/U41_PROCESS_CONTROL.md) -
  native background jobs, bounded wait/timeout, sleep and scheduler
  uptime, with the implementation's measured validation boundary.
- [tracku/U44_BINARY_INSTALL.md](tracku/U44_BINARY_INSTALL.md) - native binary
  transfer, exclusive creation and explicit RAM installation.
- [tracku/U45_NATIVE_PROGRAM_IO.md](tracku/U45_NATIVE_PROGRAM_IO.md) - native
  terminal output, bounded file-stream SDK and cat/cksum programs.
- [tracku/U46_NATIVE_DIRECTORY_API.md](tracku/U46_NATIVE_DIRECTORY_API.md) -
  tagged directory/metadata snapshots and native ls/stat programs.
- [tracku/U47_NATIVE_FILE_CREATION.md](tracku/U47_NATIVE_FILE_CREATION.md) -
  exclusive RAM-file writer, named handles and native genfile program.
- [tracku/U48_NATIVE_FILE_REMOVAL.md](tracku/U48_NATIVE_FILE_REMOVAL.md) -
  canonical RAM-file removal, storage reuse and native rm program.
- [tracku/U52_CONTINUOUS_PROGRAM_LAUNCH.md](tracku/U52_CONTINUOUS_PROGRAM_LAUNCH.md) -
- [Native graphical console](tracku/U53_GRAPHICAL_CONSOLE.md) — graphical terminal, PS/2 keyboard and functional shortcuts (U53; evidence-scoped).
- [Native desktop design](tracku/U54_DESKTOP_DESIGN.md) — pastel desktop, smooth typefaces and keyboard dock (U54; evidence-scoped).
- [Extending the native desktop](tracku/U55_DESKTOP_EXTENSIONS.md) — themes, shared components, layout and action catalog; F5 switches appearance (U55; evidence-scoped).
- [Native desktop workspace](tracku/U59_DESKTOP_WORKSPACE.md) — graphical process monitor, preferences, help and retained application state (U59; evidence-scoped).
- [Native file reader](tracku/U58_NATIVE_FILE_READER.md) — real text/binary contents, bounded preview, keyboard navigation and return to the list (U58; evidence-scoped).
- [Native file browser](tracku/U57_NATIVE_FILES.md) — graphical disk/RAM snapshots, selection and refresh with retained terminal input (U57; evidence-scoped).
- [Native pointer and clicks](tracku/U56_NATIVE_POINTER.md) — mouse movement, shared dock actions and theme clicks (U56; evidence-scoped).
  keep launching programs in one boot while preserving live tasks and collected results.
- [tracku/U51_NATIVE_BLOCK_BOOT.md](tracku/U51_NATIVE_BLOCK_BOOT.md) -
  native block boot, binary-safe sector reads and disk-to-RAM program installation.
- [tracku/U50_SCHEDULER_TIMER_PROGRESS.md](tracku/U50_SCHEDULER_TIMER_PROGRESS.md) -
  preserve pending one-shot deadlines and restore native process progress.
- [tracku/U49_BOUNDED_PROGRAM_LAUNCH.md](tracku/U49_BOUNDED_PROGRAM_LAUNCH.md) -
  bounded native launch staging and explicit unconfirmed-process outcomes.
- [tracku/U43_TMPFS_PROGRAMS.md](tracku/U43_TMPFS_PROGRAMS.md) - native
  ELF execution from RAM with explicit permission and stable binary reads.
- [tracku/U42_ELASTIC_TMPFS.md](tracku/U42_ELASTIC_TMPFS.md) - native
  RAM files sharing a bounded arena, large-file copy, typed no-space
  and page reuse, with host/build evidence and the emulation boundary.
- [PUBLICATION-1.md](PUBLICATION-1.md) — the 1.0 publication ledger:
  what the publication contains and what it does not claim. For readers
  of the release.
- [ring0/R0_14_BOUNDARY_1.0.md](ring0/R0_14_BOUNDARY_1.0.md) — the 1.0
  contract: supported / gated / refused, verbatim. For anyone asking
  "what does this thing claim to do."
- [../CONTRIBUTING.md](../CONTRIBUTING.md) — the honest newcomer path:
  build, run, honesty doctrine, lane mechanics, repo map. For anyone
  changing the tree.
- [phase-11_5-linux-guest-payload.md](phase-11_5-linux-guest-payload.md)
  — the Linux-guest payload experiment record. For readers tracing the
  K-class gated legs.
- [../.github/ISSUE_TEMPLATE/bug_report.yml](../.github/ISSUE_TEMPLATE/bug_report.yml)
  — the bug-report issue form: environment, the TCG leg verbatim,
  expected/actual. For anyone filing a defect.
- [../.github/ISSUE_TEMPLATE/feature_request.yml](../.github/ISSUE_TEMPLATE/feature_request.yml)
  — the feature-request form: the proposal rides a named venue
  (roadmap phase, 1.x direction row, gated leg, amendment). For anyone
  proposing work.
- [../.github/PULL_REQUEST_TEMPLATE.md](../.github/PULL_REQUEST_TEMPLATE.md)
  — the PR gate checklist: summary / evidence / boundary check /
  carries. For anyone opening a PR.
- [../CHANGELOG.md](../CHANGELOG.md) — the `r0_14-kernel-1.0` release
  notes: highlights, supported/gated/refused from the boundary doc,
  known limitations, the amendment policy. For readers of the release.
- [SECURITY.md](SECURITY.md) — the security policy: scope, what counts
  as a security issue, what's out of scope, how to report, the audit
  lineage. For anyone reporting a vulnerability.
- [GOVERNANCE.md](GOVERNANCE.md) — how a finding becomes a fix: the
  audit → corrective → review pipeline, the defect-evidence pin
  lifecycle, the merge convention, the §8 amendment gate. For anyone
  filing or routing a defect.
- [../.github/ISSUE_TEMPLATE/finding.yml](../.github/ISSUE_TEMPLATE/finding.yml)
  — the audit-style finding form: surface, anchor, reproducer, impact,
  severity. For anyone filing a routable defect.
- [../.github/ISSUE_TEMPLATE/improvement.yml](../.github/ISSUE_TEMPLATE/improvement.yml)
  — the improvement form: a value-add on an evidenced surface, with the
  directions-compliance checklist (which R-/P- rules it touches). For
  anyone proposing hardening.

## Normative / internal

- [ring0/README.md](ring0/README.md) — the R0.0 baseline index
  (pt-BR): document responsibilities + "when to update" rules. For
  lane owners touching ring-0 contracts.
- `ring0/` — the normative corpus (~53 docs): ABI_FREEZE, BOUNDARY,
  TCB_STATEMENT, THREAT_MODEL, KERNEL_INVARIANTS, the R0_2B_*/R0_1*
  contract family, plus `decisions/` (ADR-0001…0012). For lanes that
  own the contract they cite.
- [ring0/ABI-FREEZE-1.0.md](ring0/ABI-FREEZE-1.0.md) — the frozen
  74-row ABI: rows, wire-structure verdicts, the §13 amendment gate.
  For anyone touching `shared/` or a door.
- [audits/README.md](audits/README.md) — the audits index: every
  `AUDIT-REPORT-*` in cycle order (date / surface / verdict / majors),
  with the `findings-filed` vs `clean` tally pinned. `audits/` itself
  holds the reports, the commissioning briefs, and the
  `REVIEW-INTERNAL-*` re-verification records. For reviewers and
  corrective lanes.
- `../PLAN-PHASE*.md`, `../TRACK-U-NATIVE-USERLAND.md`,
  `../AI-PILLAR-ASSESSMENT.md` — phase plans + track ledgers: the
  lane discipline, ledgers, gates. For lane owners.
- `../kernel/docs/` — ARCH-DECISION records, VBRIDGE-CONTRACT,
  phase docs, hardening/. For kernel-internal archaeology.
- `../kernel/logs/solo-integration/` — lane sidecars + evidence logs.
  For reviewers re-deriving a lane's claims.
- `../kernel/tests/r01a-host/` — the host pin suite's own tree. For
  pin authors.

## Pinned vs living

**Authored-artifact pinned surfaces** — frozen at a versioned milestone;
changes ride an amendment/record gate, not an edit:

- `ring0/ABI-FREEZE-1.0.md` — the freeze record; wire drift without a
  §13 amendment row or a new `decisions/` file is rejected by
  `tools/check-abi-freeze.sh`.
- `ring0/R0_14_BOUNDARY_1.0.md`, `ring0/R0_14_TCB_STATEMENT.md`,
  `ring0/R0_14_DIRECTION_1.X.md`, `ring0/R0_14_GATE_AUDIT.md` — the
  1.0 surface; the contract the boundary names.
- `ring0/R0_13_PLATFORM_MATRIX.md` — the published posture matrix.

**Living state docs** — revised whenever the privileged responsibility,
evidence, or referenced contract moves; they carry the
"Atualizar quando a responsabilidade privilegiada…" tail convention
(the update-rule epigraph from the R0.0 index):

- `ring0/HYPERVISOR_STATE.md` — VMX/SVM state, per-backend.
- `ring0/IOMMU_STATE.md` — AMD-Vi/VT-d/DMA limits + maps.
- `ring0/README.md` itself — the index's own responsibility table.

If a doc is not on this list, treat it as a lane record: true at the
commit it names, not a standing contract.

- [U60 native documents](U60_NATIVE_DOCUMENTS.md) — Notes, exclusive RAM save, import, search/sort and confirmed removal.

- [U61 editor tools](U61_EDITOR_WORKBENCH.md) — selection, undo/redo, clipboard and document search.

- [U62 global launcher](U62_GLOBAL_LAUNCHER.md) — searchable apps/actions, recent switching and preserved input.

- [U63 desktop session](U63_DESKTOP_SESSION.md) — view lifecycle, overview and real operation notifications.

- [U64 document workbench](U64_DOCUMENT_WORKBENCH.md) — multiple documents, shared history budget and per-document save ownership.
- [U65 composição incremental](U65_INCREMENTAL_COMPOSITOR.md) — regiões limitadas, atualização seletiva do editor e provas de equivalência visual.
- [U66 interação com o rato](U66_POINTER_WORKBENCH.md) — seleção por arrasto, barras comuns e cancelamento ordenado de gestos.

- [Native productivity tools: terminal history, Notes replacement and file copies](U67_NATIVE_PRODUCTIVITY.md).

- [Native desktop toolkit: Terminal search, editor navigation, file properties and accessibility](U68_DESKTOP_TOOLKIT.md).
- [U69 — Desktop expansion](U69_DESKTOP_EXPANSION.md): calculator, text tools, Terminal capture, file places and accent choices.
- [U70 — Desktop workflows](U70_DESKTOP_WORKFLOWS.md): input backpressure, file navigation history, Notes structure/tasks, calculator memory and searchable Help.

- [U75: ferramentas criativas e de dados](U75_CREATIVE_DATA_TOOLS.md) — desenho PBM, contactos, folha calculada, transformacoes e SHA-256; living, evidence-scoped.
- [U76: gráficos e fluxos de documentos](U76_DOCUMENT_WORKFLOWS.md) — gráficos, padrões, variáveis, relatórios e frequências; living, evidence-scoped.

- [U77 — Centro de comandos e gestao de documentos](U77_DESKTOP_COMMAND_CENTRE.md) — pesquisa, colecoes, ajuda contextual, notas, historico e atualizacao parcial.

- [U78 — Portal do ambiente](U78_DESKTOP_PORTAL.md) — inicio, pesquisa da sessao, atalhos, notificacoes e navegacao entre aplicacoes.

- [U79 — Ficheiros e operacoes](U79_FILE_WORKFLOWS.md) — abrir com, biblioteca documental, copias de notas e ficheiros, fila de operacoes.
