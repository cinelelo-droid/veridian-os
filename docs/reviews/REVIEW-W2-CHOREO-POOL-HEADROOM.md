# REVIEW-W2-CHOREO-POOL-HEADROOM — hostile independent review of lane `w2-choreo-pool-headroom`

Date: 2026-09-29. Branch `rev/w2-choreo-pool-headroom` off
`feat/w2-choreo-pool-headroom` (head `ce76f2a0`, PR #41, base
`wave1/integration`). Review lane — findings filed, no code fixed
(pin file + this report + ledger row + sidecar only). Read-only on
production files and on the lane's own files.

Lane under review: `feat/w2-choreo-pool-headroom` — the ptvblk
`free=0` wedge fix. Claims: (i) `DriverDomainSpec.untyped_source` +
`retype_*_from` variants route the whole bootcheck-domain budget
(spawn machinery, slot-1 grant mint, doorbell, RPC door) onto the
reserved FRAME untyped (slot 23, order-10, 4 MiB) while nine other
DRIVER_DOMAINS specs + PM keep `CPTR_BOOTSTRAP_UNTYPED`; (ii) the wedge
hid three deeper defects — `cap_present` leaked scratch slot 47, the
anchor `cnode_move` was refused outright (custody anchors
non-delegable, R0.8 §6), and SYS_DEVICE_CLAIM is SystemManager-only
(§2.4) so bootcheck's Minimal root gets CLAIM_INVALID — repaired by
revoking the scratch cap, deleting the move-leg, and serving the two
custody verbs (`CHOREO_RPC_OP_CLAIM`/`OP_REVOKE`) from an init-side
`choreo_rpc_thread` behind a WRITE-only endpoint minted at literal 52;
(iii) VBLK serial-marker bind fixed in the runner; (iv) no ABI drift.

Verdict: **REVISE** — `0c/1M/1m/5n` (0 critical / 1 major / 1 minor /
5 notes).

The fix's mechanism is sound and the evidence is honest: same runner,
same fixture, same parameters on both sides of the fix; the wedge
sidecar carries `broken` chains + the free=0 FATAL verbatim, and the
post-fix cell carries the full ordered choreo chain 3/3. Every attack
surface in the brief was grepped at source. The lane is not guilty of
fabrication or partial fix. What it is guilty of: minting an unscoped
SystemManager-authority oracle into a claims-free Minimal domain —
a door that proxies exactly the power §2.4 withholds, with no
argument validation — plus a length-unchecked IPC dispatch and five
bookkeeping nits.

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|-------------------------------------------|------------------|
| F-W2-CHOREO-POOL-HEADROOM-1 | **major** | `init/src/loader.rs:4143-4157` (`choreo_rpc_thread` dispatch), mint at `:4091-4098`, ops at `:3935-3936` | **The custody door is an unscoped SystemManager oracle.** The server executes `device_claim(out.words[1..5])` and `cnode_revoke(out.words[1])` verbatim against init's root — zero argument validation, no caller binding (badge 0), no per-op scoping. Consequences reachable by any holder of the WRITE mint at bootcheck-root slot 52: (a) `OP_REVOKE(1)` revokes the bootstrap-untyped cap — `cdt.revoke` deletes the slot cap plus every descendant system-wide (all spawn-machinery caps); `OP_REVOKE(250/260/270/…)` destroys any domain's root CNode; `OP_REVOKE(23)` kills the frame pool and the door's own machinery; `OP_REVOKE(53)` kills the server TCB itself. (b) `OP_CLAIM` with arbitrary `packed_target`/`target_cnode`/`base_slot`/`access`/`anchor_slot` issues SYS_DEVICE_CLAIM under the SystemManager profile — the claims-free Minimal domain can claim ANY device/authority record into ANY registered cspace root (e.g., inject a window into vmm's root that vmm never requested) and deposit BROKER_FACING anchors at arbitrary init-root slots. That is strictly more authority than a claims-bearing domain holds (those are confined to their own window/base_slot), and it is precisely the authority §2.4's profile gate exists to withhold from this domain — preserved only in the letter while the door proxies it wholesale. This violates the lane's own doctrine (loader.rs's door-8 comment: census "enforced by rights, not by unexercised restraint"). | Server-side scoping: validate each verb's args against the declared choreo set — `OP_REVOKE` restricted to anchor-band slots of DRIVER_DOMAINS specs (`spec.anchor_base..+spec.requests.len()` + reclaim slots); `OP_CLAIM` restricted to declared request tuples (packed_target ∈ spec requests, target_cnode_cptr ∈ spec cnode_slots, anchor_slot inside that spec's band, base_slot within its claim span). Expected-red pin `defect_m_w2cph1_unscoped_custody_oracle` asserts the bare forwarding arms are gone and stays red on this head. |
| F-W2-CHOREO-POOL-HEADROOM-2 | **minor** | `init/src/loader.rs:4143-4150` | **The dispatch never consults `RecvOutput.length`.** `OP_CLAIM` reads `out.words[1..5]` and `OP_REVOKE` reads `out.words[1]` unconditionally; a message with `length < 6`/`length < 2` executes the verb over stale buffer words from the previous receive (or zeros on the first). Combined with F-1 this is another unscoped-input path; standalone it is a robustness hole any endpoint holder can trip by accident. | Require `out.length >= 6` for CLAIM and `>= 2` for REVOKE (or pin the protocol to a fixed word count and reject mismatches). Expected-red pin `defect_m_w2cph2_rpc_length_unchecked`. |
| F-W2-CHOREO-POOL-HEADROOM-3 | note | `init/src/loader.rs:4089-4106` | **Partial custody-door provisioning leaks a live unserved endpoint.** The chain `retype_endpoint → mint → retype_tcb → tcb_create → configure → start` bails with FATAL mid-way — e.g., if `tcb_create` fails after the mint lands, a live WRITE endpoint stays in bootcheck's root with no server behind it. Today unreachable (the doorbell is only copied+signaled after full success, so the choreo never starts and nothing CALLs it), but the cap outlives the failure — if the mint order or call sites change, a stray CALL wedges that thread forever. | Unwind in reverse on failure (delete the minted endpoint before returning), or reorder so the endpoint mint lands last after the server is confirmed running. |
| F-W2-CHOREO-POOL-HEADROOM-4 | note | `bootcheck/src/choreo.rs:~216` (`ChoreoSpec` doc comment) | **Stale spec-mirror documentation.** The comment still reads "`anchor_base` the first anchor this root now holds (the sweep moves `anchor_base..+requests.len()` across at the same numbers)" — the move-leg was deleted; anchors never land in bootcheck's root now and resolve in init's root under the RPC door. The comment describes the removed mechanism and will mislead the next reader of the mirror. | Re-word: anchors stay init-side; `anchor_base` names init-root slots the RPC revoke targets. |
| F-W2-CHOREO-POOL-HEADROOM-5 | note | `kernel/tests/r01a-host/src/r_slot_498.rs:80` | **The sub-500 occupancy census is stale.** The "complete" init-root census lists `(51, 52, "registry endpoint")` then `(200, 234, …)` — slots 52 (choreo RPC endpoint) and 53 (door TCB) are now occupied but unrecorded. A future slot allocator consulting the census can collide with the door. | Re-aim the census table to include `(52, 54, "choreo RPC endpoint + door TCB")`. |
| F-W2-CHOREO-POOL-HEADROOM-6 | note | `init/src/loader.rs:3928-3936` + `bootcheck/src/choreo.rs` local consts | **Door literals duplicated per-root instead of shared.** `CHOREO_RPC_SLOT=52`/`CHOREO_RPC_TCB=53`/`OP_CLAIM=1`/`OP_REVOKE=2` exist as local consts in loader.rs and again in choreo.rs (`BOOTCHECK_CHOREO_RPC_SLOT`/`CHOREO_RPC_OP_*`), while the established convention for cross-root door literals is a shared `slot_layout` row (`BOOTCHECK_CHOREO_DOORBELL_SLOT`, `BOOTCHECK_REGISTRY_ENDPOINT_SLOT`). Duplicated literals across roots are a drift hazard — a future renumber can split the pair silently. | Move the shared literals to `slot_layout` (amendment row, as the doorbell did) or at minimum cross-reference both definitions in comments. |
| F-W2-CHOREO-POOL-HEADROOM-7 | note | `init/src/loader.rs:4113-4118` comment + `docs/tracku/W2_CHOREO_POOL_HEADROOM.md` | **"§2.4 preserved by construction" is technically true but incomplete.** The SYS_DEVICE_CLAIM profile gate is unchanged (verified — `space.rs` still requires `root_profile(caller)==SystemManager` and the RPC thread runs under init's root, so every claim still executes inside the profile). But the door is a *new init↔bootcheck wire protocol* that delegates the gated authority to a Minimal-profile caller — a SystemManager proxy, with F-1's missing scoping making the delegation total. The boundary doc (R0_14) has no row for the RPC door. The lane's "none" boundary claim is accurate only in the narrowest reading. | Amend the boundary record to name the door + its delegation semantics, and tighten the doc claim once F-1's scoping lands. |

## Axis dispositions (verified, not findings)

1. **The wedge record is verbatim, not reconstructed.**
   `kernel/logs/tcg-dma-unmap/r38-2-pttcg.cmd.txt` carries
   `iter{1,2,3}_marker_chains=broken` + `iter{1,2,3}_INITPT_marker_missing=[init-pt] choreo up`, and each `r{iter}.log` carries the literal `[init-choreo] FATAL: doorbell retype failed` — the same committed cell the impl cites, not a re-enactment.
2. **Same scenario, honestly compared.** Post-fix
   `kernel/logs/tcg-dma-unmap-w2/` runs the identical runner
   (`tools/run-r38-2-tcg.sh`), fixture (`init_features=ptvblk`),
   `intremap=1`, `smp=1`, `repeat=3`, QEMU-TCG — parameter-for-parameter
   identical to the wedge cell; `iter{1,2,3}_marker_chains=present_in_order`
   + `exit_status=0`. Iteration exit_status=124 in BOTH sidecars is the
   harness's kill-on-timeout convention, consistent across cells.
3. **The post-fix chain is real and ordered.** `r38-2-pttcg.r1.log`
   carries the full sequence the wedge made unreachable —
   `[init-pt] choreo thread started` → `choreo up` → `anchor revoked` →
   `re-claim gen=` → `choreography complete` — byte-offset-ordered,
   re-derived in this review, with `FATAL: doorbell retype failed` and
   `CLAIM_INVALID` absent in all three iterations.
4. **The VBLK marker-bind repair is honest.** The runner's merged
   needle `"[loader] device claim failed reason=DEVICE_CLAIMED; spawn denied"`
   matches the emitted log line verbatim (r1.log:500) — a strict-> bind
   repair for the inline `reason=` print, not a loosened assertion.
5. **"No ABI drift" verifies under the freeze's scope.** `bash
   tools/check-abi-freeze.sh` rc=0, `conformance/abi-freeze-1.0.manifest.txt`
   names no CHOREO_RPC/untyped_source rows, `slot_layout.rs` carries no
   new shared literal — the door's literals are per-root local consts
   (see F-6 on the drift hazard this creates). The claim is TRUE.
6. **Pool routing is total — no residual bootstrap draw.** Inside
   `spawn_driver_domain` every retype names `spec.untyped_source`
   (`retype_tcb_from`, `retype_cnode_from_into`, `retype_frame_4k_from_into`,
   `retype_notification_from` ×2) plus the slot-1 grant mint
   `cnode_mint(spec.untyped_source, spec.cnode_slot, 1, …)`; inside
   `deliver_bootcheck_choreo` the doorbell, RPC endpoint, and door TCB
   all name the passed `untyped_source` and no `CPTR_BOOTSTRAP_UNTYPED`
   appears in the body. Reserve-pool decl count = 1 (bootcheck);
   shared-pool decl count = 9 + PM_DOMAIN_SPEC. A latent `free=0` arm
   does not survive — the reserve pool's watermark can only be consumed
   by the bootcheck domain's own budget, and its machinery retypes land
   before the domain floods run.
7. **FRAME_UNTYPED reservation semantics intact.** Init-side consumers
   of slot 23: the pre-existing bootcheck mint (`main.rs:76`) and now
   the bootcheck spec's retypes — no other init consumer draws it; the
   kernel only inserts the cap (`space.rs:2224`). The pool's "dedicated
   RAM Untyped for frame-heavy validation paths" purpose is exactly
   what it now serves. Other domains' bootstrap-pool posture is
   byte-identical — no regression.
8. **`cap_present` revoke is the right op on all paths.** Kernel
   `SYS_CNODE_REVOKE` → `revoke_cap_in_slot` → `cdt.revoke` deletes the
   slot's cap plus CDT descendants; the scratch cap (a copy with no
   children) is emptied deterministically, and the `present=false` path
   plants nothing. Every probe after the fix sees an empty scratch.
9. **Custody model is now architecturally consistent.** The move-leg
   was correctly deleted — `Authority` custody anchors are
   non-delegable (R0.8 §6). The RPC door executes the verbs in init's
   context where the same literal slots resolve (one-literal-two-roots):
   `spec.cnode_slot` resolves the same domain CNode in both roots,
   `anchor_base` bands (400/408/416/445) live init-side. The drain-band
   carve-out is correct — `SYS_CNODE_REVOKE` runs
   `drain_pending_reclaim_via_thread` before slot resolution, so local
   revokes on the empty drain slots still flush pending reclaim.
10. **Door provisioning ordering is safe.** The RPC endpoint/mint/TCB
    chain completes BEFORE the doorbell is copied and signaled — a
    pending program's first leg can never hit an unserved door (see
    F-3 for the residual partial-failure nit).
11. **Server binding is SystemManager by construction.** `tcb_create`
    binds the caller's cspace_root/vspace_root — `choreo_rpc_thread`
    runs inside init's root; the WRITE mint into bootcheck is
    send-only (it cannot receive), op dispatch is closed (`_ => u64::MAX`).
    The *protocol* is sound; the *authority scope* is the defect (F-1/F-2).
12. **Host suite baseline: green.** `6942 passed; 0 failed` at impl head
    `ce76f2a0` re-run on this machine; the only new reds introduced by
    this lane are the two expected-red defect pins.
13. **Integration nit (not an impl defect):** PR #41 shows "Merge
    conflict detected" vs `wave1/integration` — this review branch
    inherits it; flagged for the integrator.

## Conventions

Pins at `kernel/tests/r01a-host/src/r_rev_w2_choreo_pool_headroom.rs`
(8 tests: 5 verified-good pins + 2 expected-red defect pins +
bookkeeping). `pub mod r_rev_w2_choreo_pool_headroom;` at lib.rs END;
MODS/ROWS sorted admits; TRACK-U `| rev-w2-choreo-pool-headroom |`
END row (census 452→453, re-aims batched across the 28 files pinning
the count); sidecar
`kernel/logs/solo-integration/rev-w2-choreo-pool-headroom.cmd.txt`
carries verbatim gate tails. Zero production bytes touched.
