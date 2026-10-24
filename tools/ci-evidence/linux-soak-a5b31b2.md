# Lane A4 — gate flakiness soak (round 4)
Worktree: /workspace/veridian/wt/laneA4, branch hark/gate-soak from origin/integration/native-alpha a5b31b212.
Runner: /workspace/work/laneA4/soak.sh (sequential; logs /workspace/work/laneA4/runs/<run>/, progress runs/progress.txt)

## Soak on a5b31b212 (unfixed) — DONE 01:22–01:48
- default scripted-shell max smp4: 1/3 PASS (d0, d2 FAIL 11/13 — registry never answers)
- max smp1: PASS; qemu64 smp4: PASS; storage-d2 x2 PASS; storage PASS; virtio-net x2 PASS
- extra: default console-markers max smp4 PASS (doesn't need registry); 8 diag boots -> 1 more repro (diag8)
- Combined smp4 registry-wedge rate on a5b31b212: 3/13 boots.

## RCA (real SMP kernel bug, not TCG timing)
- Repro diag8 + `stallwatch dump`: [WATCHDOG] t7 "registry" st=4 (BlockedOnReceive) pb=- nb=- on=- dl=0, frame rax=2 (SYS_RECV), rdi=1
  -> parked in its FIRST receive with NO endpoint-queue link and no wake edge; 0 "[registry] Received" lines in 480 s.
- Cause: kernel/src/syscall/mod.rs SYS_CALL slowpath, `Some(SendResult::Delivered { .. })` fallback arm (~l.4104 on a5b31b212):
  receiver pushed itself (other CPU) between the drain loop's empty pop_recv and `ep.send`; send() pop_recv'd (UNLINKED) it;
  the arm took + discarded the receipt and `continue 'rendezvous` -> empty queue -> re-send queued caller as sender -> timeout.
  Receiver lost forever. Comment claimed "the validated pop path re-pops it" but nothing relinked it.
- Fix (kernel, ~6 lines): relink via existing strict `requeue_ipc_receiver` before retry. NOTE: outside the brief's
  "userland/init or script timing" fix scope -> committed separately for orchestrator decision.

## Fix verification — in progress (runs/progress-fix.txt)
