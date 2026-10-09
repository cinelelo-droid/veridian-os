# CORR-W25-FIX-VSPACE-UCV -- corrective leg for rev-w25-fix-vspace-ucv

Lane `corr-w25-fix-vspace-ucv`, branch `corr/w25-fix-vspace-ucv`,
PR base `wave1/integration`. Forked at the review's own merge
`bae339c7d` (PR #714 -- the review merge lands on the dash chain
`wave1-integration`; the remote's slash ref `wave1/integration` sits
at `1f5e79d42` without the merges, so the PR merge-base is the slash
tip while the authored lane window is `bae339c7d..LANE_HEAD`).

Review doc: `docs/tracku/reviews/w25-fix-vspace-ucv.md` (verdict
REVISE -- 0C/0M/3m/2nn). Defect pins:
`kernel/tests/r01a-host/src/r_rev_w25_fix_vspace_ucv.rs` -- four of
the five expected-red pins flip green under this lane;
`defect_m_vu_rev2` was already green at base (the TRACK-U conflict
markers were healed integrator-side on the merge-#710 union, before
this lane branched).

Corr pin module:
`kernel/tests/r01a-host/src/r_corr_w25_fix_vspace_ucv.rs` (8 tests).
Sidecar:
`kernel/logs/solo-integration/corr-w25-fix-vspace-ucv.cmd.txt`;
gate logs `kernel/logs/corr-w25-fix-vspace-ucv/`.

## F-VU-REV-1 (m) -- bind completing inside the scan -> destroy gap

Mechanism. `SYS_TCB_DELETE` scans the THREADS table lock-free (a bind
that has fully committed already fails the scan and the door refuses
destroy). `SYS_TCB_CONFIGURE` marks `VSPACE_BIND_PENDING` inside its
own `CAP_SPACE` consult hold, commits `tcb.vspace_root` under
`THREADS[i]` (outside CAP), then unmarks. `destroy_vspace` consults
the mark inside its `CAP_SPACE -> PAGE_TABLE_EDIT_LOCK` hold -- but
only binds in flight AT that instant are seen. A bind whose mark,
commit, and unmark ALL landed inside the gap between the door's scan
and destroy's consult minted a bound ref nobody could refuse.

Lock graph (enumerated before choosing the heal):

- `CAP_SPACE` is the outermost rung (destroy, free_frame_object, the
  configure door).
- `PAGE_TABLE_EDIT_LOCK` is established leafward of CAP.
- `VSPACE_BIND_PENDING` is leafmost under CAP.
- `THREADS[i]` is the leaf rung under CAP -- `CAP -> THREADS` is
  already established by `configure_user_thread` and the IPC-buffer
  gate's `any_ipc_buffer_binding` walk; configure drops the slot lock
  before taking CAP, so no `THREADS -> CAP/EDIT/BIND_PENDING` inverse
  exists anywhere.
- The heal adds `CAP -> EDIT -> THREADS[i]` (a read edge) -- THREADS
  stays leafward of everything; the graph stays acyclic.

Heal (dispatch option (b)). Inside `destroy_vspace`, after the
bind-pending consult and before the tombstone, a binder rescan walks
`THREADS[0..MAX_THREADS]` via `with_tcb_mut` and refuses
(`"vspace still has live binders"`) when any slot satisfies
`vspace_root == root && vspace_generation == generation && !tcb.dying`.

Ordering argument: the mark covers [mark .. unmark] around the commit.
A bind fully inside the door's gap has unmark < destroy's consult
(else the consult would have refused); hence commit < consult <
rescan, and the slot-lock-serialized rescan read observes the minted
binding. A commit after the rescan still carries its mark, which the
consult already refused. Every interleaving now refuses.

`!tcb.dying` is load-bearing: `reap_exited_thread` re-drives
`destroy_vspace` while its own dying incumbent still occupies the
slot, so counting dying bindings would deadlock every normal reap.

Option (a) (a destroy-intent flag consulted in the configure
completion path) was rejected on scope: the commit lands inside
`configure_user_thread` in `kernel/src/sched/scheduler.rs`, outside
the granted surface. Option (b) closes the window inside
`kernel/src/mm/vmm.rs` with no scheduler or cap-space edits.

## F-VU-REV-3 (m) -- table_at_mut coverage claim false as written

The doc asserted every caller runs under `PAGE_TABLE_EDIT_LOCK`
"taken by ... or the ecam.rs caller of the `*_no_flush` twins". In
fact `map_page_no_flush`/`unmap_page_no_flush` take no lock and are
reached under `VMM.lock()` by amd_vi.rs:581, intel_vtd.rs:1764 and
mm/mod.rs:176/181/336 (direct-map setup + LAPIC/IOAPIC/HPET/IOMMU
MMIO windows). The mechanism is sound -- kernel-PML4 writers
serialize on `VMM.lock()`, process-tree writers on EDIT, and the two
holds never touch one tree -- but the claim was false.

Heal (doc honesty, per dispatch): the doc now enumerates the true
per-class contract -- EDIT inside `map_page`/`map_huge_page`/
`map_gigantic_page`/`unmap_page`/`unmap_page_expect`/
`reprotect_page_expect` for process trees; `VMM.lock()` callers of
the `*_no_flush` twins for the kernel PML4 -- and states the
same-table disjointness invariant a future caller must keep. The
API is unchanged (no internal EDIT hold added to the twins). Audited:
no `new_for_kernel` + EDIT path exists, so no cross-hold same-table
gap to report.

## F-VU-REV-4 (n) -- door-path `.expect` residue in create_new_vspace

Three `.expect("...Direct map overflow")` sites survived on the
checked_add arms of `create_new_vspace` (new-PML4 zero arm, plus the
kernel-PML4/new-PML4 pair feeding the copy loop). Unreachable with
real PMM phys but still panics on a user-reachable door.

Heal (the F-SYS2-4 shape): both arms are `let ... else` checked
paths now. The new-PML4 arm returns the frame via a raw
`PMM.lock().free(new_pml4_phys, 0)` and `return None` (the frame is
not yet a registered table tree, so no reclaim walk applies -- and a
wrapped direct-map address would make any walk itself unreachable).
The kernel-PML4 arm rolls back via
`reclaim_unregistered_vspace(new_pml4_phys)` + `return None`, the
same shape the telemetry arm already used. Zero `.expect`/`.unwrap`
in the span; no user-triggerable kernel panic remains.

## F-VU-REV-5 (n) -- torn triple across a disarm+rearm straddle

`usercopy_redirect_target` Acquires `recover_rip` once, then the
bounds pair; a disarm+rearm straddle between the reads can tear the
triple (bounds from one armed incarnation, recover from another).

Heal: a seq-lock confirm. After the bounds pair and inside the armed
branch, `usercopy_recover_rip` is re-loaded (Acquire); a mismatch
`continue`s past the slot (the record changed across the read pair),
and `return Some(recover_rip)` only rides a confirm match. Because
the writer publishes bounds BEFORE recover (release), a confirm
match proves the bounds belong to the same incarnation the returned
rip does. The atomic cell, the GS offsets, and the all-4-CPU scan
stand untouched (the `offset_of!` pins hold).

## Discipline kept

- Zero edits to the frozen review pin file; zero edits to the review
  doc's findings -- the append-only `## Corrective addendum
  (corr-w25-fix-vspace-ucv)` section closes the report.
- kernel/src delta is exactly the three defect sites: `mm/vmm.rs`,
  `syscall/mod.rs` (the destroy arm's comment), and
  `arch/x86_64/interrupts.rs`. Grant-vs-actual delta, disclosed: the
  dispatch listed `mm/usercopy.rs` for REV-5, but the reader lives
  in `arch/x86_64/interrupts.rs` (which the ucv-aliasing lane's own
  grant already covered); usercopy.rs needed no bytes.
- No scheduler.rs or cap-space bytes: REV-1's option (b) keeps the
  heal inside the grant.
- TRACK-U +1 END row `| corr-w25-fix-vspace-ucv |`; lib.rs x3 (END
  decl + sorted MODS + pair-adjacent ROWS); .gitignore negations for
  `kernel/logs/corr-w25-fix-vspace-ucv/` + the solo sidecar;
  evidence under `kernel/logs/corr-w25-fix-vspace-ucv/`.

## Gates

- Module filter `r_rev_w25_fix_vspace_ucv`: 15/15 green (all four
  defect pins flipped; F-VU-REV-2's pin was green at base).
- Own module `r_corr_w25_fix_vspace_ucv`: 8/8 green.
- Serial gate (verbatim tails in the sidecar):
  `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=/tmp/cargo-corrvu cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- paired base/head
  runs; head-only reds classified vs `docs/tracku/AMBIENT_RED.md`.
- `cargo check -p veridian-kernel --target x86_64-unknown-none` x4
  profiles (default, virtio, bringup-self-tests, iommu-program).
- `bash tools/check-abi-freeze.sh`; `rustfmt --edition 2021` on the
  lane's own files; authored surfaces US-ASCII.
