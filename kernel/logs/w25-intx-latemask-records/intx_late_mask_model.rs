// intx_late_mask_model.rs -- READ-ONLY model of the post-reap caller-side
// INTx mask window on veridian-os tip 42d94b9dbed537552eb73a31fb5f7c46bbb604fe.
//
// MANUAL source-linked leaf semantics -- hand-transcribed from tip source
// reads (NOT mechanically extracted, NOT native-executed source):
//
//   * BOUND_INTERRUPTS  -> Vec<Option<Bound>>   (abi.rs:935 struct fields kept:
//      irq, notification liveness, claim, handler-liveness, msi)
//   * IOAPIC            -> IoApicModel          (substituted state: masked +
//      programmed per RTE index; NOT the real MMIO device. Mask/unmask keep
//      the real call shape and arity.)
//   * reap_dead_bound_interrupts -> snapshot -> liveness consult ->
//      IRQ-atomic evict sweep -> returns freed irq lines (abi.rs:1506-1530+)
//   * door caller leg  -> `for dead_irq in evicted { ioapic::mask(dead_irq) }`
//      running outside CAP and outside BOUND (mod.rs:3991/5018/8536/8945)
//   * SYS_INTERRUPT_BIND -> dedupe + insert + program(masked=true) inside one
//      IRQ-atomic BOUND hold (mod.rs:5060-5134), under the caller's CAP hold
//   * SYS_IRQ_ACK INTx arm -> consult snapshot (IRQ-atomic) -> authority gate
//      -> ioapic::unmask outside the hold (mod.rs:6711-6837)
//   * drain dead-notification leg -> IRQ-atomic evict sweep (irq + cdt
//      node/gen + msi in predicate, class2-r3) -> `if evicted` ioapic::mask
//      outside both holds (abi.rs:1348-1413)
//   * unbind_irq_lines_for_claim -> evict sweep -> mask loop OUTSIDE BOUND
//      but INSIDE the caller's CAP hold (abi.rs:1420-1483 via
//      cap/space.rs kill_claim_edges) -> bind cannot interpose: CAP-serialized.
//
// Explicit constraints (pre-validated, no wider claim):
//   * Interleavings are projected sequences of thread-context actors, not a
//     parallel scheduler: sufficient because the window lives between two
//     sequential statements in ONE caller (reap-return -> mask loop), and a
//     second thread (any syscall door, the preemptive reclaim thread) can run
//     its own door bodies in the gap on the same CPU.
//   * No syscall dispatch, no SMP vector, no hardware/TCG/MMIO: the model
//     shows the lock-scope shape the source documents, nothing else.
//   * The heal is NOT encoded as proof: the model carries a `heal_armed`
//     switch that only models the proposed 'mask-if-still-unbound under the
//     same BOUND+IF0 hold' shape to check it would close the window -- the
//     defect demonstration does not depend on it.

const MAX_IRQ_LINE: u16 = 24;

#[derive(Clone, Debug)]
struct Bound {
    irq: u16,
    notification_live: bool,
    claim: Option<(u32, u32)>,
    handler_live: Option<bool>, // None = in-flight mint window
    msi: Option<u32>,           // Some(vector) = MSI binding (no RTE)
}

#[derive(Default)]
struct IoApicModel {
    masked: [bool; MAX_IRQ_LINE as usize],
    programmed: [bool; MAX_IRQ_LINE as usize],
}
impl IoApicModel {
    fn mask(&mut self, irq: u16) {
        self.masked[irq as usize] = true;
    }
    fn unmask(&mut self, irq: u16) {
        self.masked[irq as usize] = false;
    }
    fn program(&mut self, irq: u16, masked: bool) {
        self.programmed[irq as usize] = true;
        self.masked[irq as usize] = masked;
    }
}

struct Sys {
    registry: Vec<Option<Bound>>,
    ioapic: IoApicModel,
    cap_held: bool, // caller-side CAP_SPACE hold surrogate (lease flag)
    heal_armed: bool,
}

impl Sys {
    fn new() -> Self {
        Sys {
            registry: (0..16).map(|_| None).collect(),
            ioapic: IoApicModel::default(),
            cap_held: false,
            heal_armed: false,
        }
    }

    // abi.rs:1506 reap_dead_bound_interrupts -- removal-direction only.
    // Returns the freed irq lines; masking stays with the caller.
    fn reap_dead_bound_interrupts(&mut self) -> Vec<u16> {
        // snapshot (IRQ-atomic take of BOUND)
        let snapshot: Vec<Bound> = self.registry.iter().flatten().cloned().collect();
        let mut evicted = Vec::new();
        for bound in snapshot {
            let notification_live = bound.notification_live; // cap_still_live consult (CAP internally, free fn)
            let handler_dead = bound.handler_live == Some(false);
            if notification_live && !handler_dead {
                continue;
            }
            // IRQ-atomic evict sweep: match on irq + notification edge only
            // (abi.rs:1541-1546 -- msi NOT in this predicate).
            for slot in self.registry.iter_mut() {
                let same = slot.as_ref().map_or(false, |e| {
                    e.irq == bound.irq
                        && e.notification_live == bound.notification_live
                });
                if same {
                    *slot = None;
                    evicted.push(bound.irq);
                    if bound.msi.is_some() {
                        // route release inside the sweep (in-BOUND) -- MSI only
                    }
                }
            }
        }
        evicted
    }

    // The four door caller legs (mod.rs:3991/5018/8536/8945), verbatim shape:
    // mask each line the reap returned. Runs outside CAP and outside BOUND.
    // `interleave` lets the model scheduler park the caller between
    // reap-return and each mask -- THE window under study.
    fn caller_mask_leg(&mut self, evicted: &[u16], interleave: &mut dyn FnMut(&mut Sys)) {
        for (i, dead_irq) in evicted.iter().enumerate() {
            let _ = i;
            interleave(self); // <-- arbitrary thread-context gap, IF=1
            if self.heal_armed {
                // proposed (NOT source): mask only if the line is still
                // unbound, under the same IRQ-atomic consult.
                let still_unbound = !self.registry.iter().flatten().any(|b| b.irq == *dead_irq);
                if still_unbound {
                    self.ioapic.mask(*dead_irq);
                }
            } else {
                self.ioapic.mask(*dead_irq);
            }
        }
    }

    // SYS_INTERRUPT_BIND (mod.rs:5040+): caller takes CAP, then dedupe +
    // insert + program(masked) inside one IRQ-atomic BOUND hold.
    fn bind(&mut self, irq: u16, notification_live: bool) -> Result<(), &'static str> {
        assert!(!self.cap_held, "BIND takes CAP_SPACE: cannot interpose inside another CAP hold");
        self.cap_held = true;
        if self.registry.iter().flatten().any(|b| b.irq == irq) {
            self.cap_held = false;
            return Err("already bound");
        }
        for slot in self.registry.iter_mut() {
            if slot.is_none() {
                *slot = Some(Bound {
                    irq,
                    notification_live,
                    claim: None,
                    handler_live: Some(true),
                    msi: None,
                });
                break;
            }
        }
        // configure_irq_shaped(irq, vector, masked=true, shape) inside the hold
        self.ioapic.program(irq, true);
        self.cap_held = false;
        Ok(())
    }

    // SYS_IRQ_ACK INTx arm (mod.rs:6711-6837): IRQ-atomic consult snapshot,
    // authority gate (irq_ack_allowed policy preserved abstractly), then
    // ioapic::unmask OUTSIDE the BOUND hold (and outside CAP today).
    fn ack(&mut self, irq: u16, cap_is_live_authority: bool) -> Result<(), &'static str> {
        let bound = self
            .registry
            .iter()
            .flatten()
            .find(|b| b.irq == irq)
            .cloned();
        let Some(bound) = bound else { return Err("not bound") };
        let _ = bound;
        if !cap_is_live_authority {
            return Err("authority refused");
        }
        self.ioapic.unmask(irq);
        Ok(())
    }

    // abi.rs:1348-1413 drain dead-notification leg -- IRQ-atomic evict
    // sweep carrying (irq, cdt node/gen, msi) in the predicate (class2-r3),
    // `if evicted` gate, then mask outside CAP and outside BOUND.
    fn drain_dead_notification_leg(&mut self, entry: Bound, interleave: &mut dyn FnMut(&mut Sys)) {
        let mut evicted = false;
        for slot in self.registry.iter_mut() {
            let same = slot.as_ref().map_or(false, |reg| {
                reg.irq == entry.irq
                    && reg.notification_live == entry.notification_live
                    && reg.msi == entry.msi
            });
            if same {
                *slot = None;
                evicted = true;
            }
        }
        interleave(self); // gap between the dropped hold and the mask
        if evicted && entry.msi.is_none() {
            self.ioapic.mask(entry.irq);
        }
    }

    // abi.rs:1420-1483 unbind_irq_lines_for_claim -- evict sweep then mask
    // loop OUTSIDE BOUND but INSIDE the caller's CAP hold (kill_claim_edges
    // under the CAP-held revoke cascade, cap/space.rs:13885).
    fn unbind_irq_lines_for_claim(&mut self, device: u32, gen: u32) -> Vec<u16> {
        assert!(self.cap_held, "unbind-for-claim runs only under the caller's CAP hold");
        let mut evicted = Vec::new();
        // evict sweep (IRQ-atomic BOUND hold, dropped before the mask loop)
        for slot in self.registry.iter_mut() {
            if slot.as_ref().map_or(false, |b| b.claim == Some((device, gen))) {
                if let Some(bound) = slot.take() {
                    evicted.push(bound);
                }
            }
        }
        let mut lines = Vec::new();
        for bound in evicted {
            if bound.msi.is_none() {
                self.ioapic.mask(bound.irq); // outside BOUND, inside CAP
            }
            lines.push(bound.irq);
        }
        lines
    }
}

fn main() {
    let irq = 9u16;

    // ---- Scenario A (harm): evict A -> rebind B -> ACK B -> stale mask ----
    let mut s = Sys::new();
    // A is bound on irq9; its notification dies (revocation elsewhere).
    s.registry[0] = Some(Bound {
        irq,
        notification_live: false,
        claim: None,
        handler_live: Some(true),
        msi: None,
    });
    s.ioapic.program(irq, true); // A's line programmed masked at its own bind

    let evicted = s.reap_dead_bound_interrupts();
    assert_eq!(evicted, vec![irq]);
    // The caller's mask leg parks between reap-return and mask:
    s.caller_mask_leg(&evicted, &mut |sys| {
        // Thread B runs its own doors in the gap (preemptive, same CPU):
        sys.bind(irq, true).expect("rebind succeeds: slot free");
        sys.ack(irq, true).expect("ack unmasks the live new binding");
    });
    println!(
        "[A] harm interleave: masked[{}]={} (live binding B masked by stale caller leg)",
        irq, s.ioapic.masked[irq as usize]
    );
    assert!(
        s.ioapic.masked[irq as usize],
        "A: stale caller mask landed on the re-minted live binding"
    );

    // ---- Scenario B (control order): evict -> mask -> rebind -> ack -------
    let mut s = Sys::new();
    s.registry[0] = Some(Bound {
        irq,
        notification_live: false,
        claim: None,
        handler_live: Some(true),
        msi: None,
    });
    s.ioapic.program(irq, true);
    let evicted = s.reap_dead_bound_interrupts();
    s.caller_mask_leg(&evicted, &mut |_| {}); // no interposition
    s.bind(irq, true).unwrap();
    s.ack(irq, true).unwrap();
    println!(
        "[B] control order: masked[{}]={} (mask before rebind is harmless)",
        irq, s.ioapic.masked[irq as usize]
    );
    assert!(!s.ioapic.masked[irq as usize], "B: control must stay unmasked");

    // ---- Scenario C (drain dead-notif leg, same class) ---------------------
    let mut s = Sys::new();
    let a = Bound {
        irq,
        notification_live: false,
        claim: None,
        handler_live: Some(true),
        msi: None,
    };
    s.registry[0] = Some(a.clone());
    s.ioapic.program(irq, true);
    s.drain_dead_notification_leg(a, &mut |sys| {
        sys.bind(irq, true).unwrap();
        sys.ack(irq, true).unwrap();
    });
    println!(
        "[C] drain leg: masked[{}]={} (same stale-mask window via the `if evicted` path)",
        irq, s.ioapic.masked[irq as usize]
    );
    assert!(s.ioapic.masked[irq as usize], "C: drain-leg mask lands on B");

    // ---- Scenario D (claim-unbind leg is NOT racy) -------------------------
    let mut s = Sys::new();
    s.cap_held = true; // sweeper's CAP hold covers evict + mask
    s.registry[0] = Some(Bound {
        irq,
        notification_live: true,
        claim: Some((7, 1)),
        handler_live: Some(true),
        msi: None,
    });
    s.ioapic.program(irq, true);
    let lines = s.unbind_irq_lines_for_claim(7, 1);
    assert_eq!(lines, vec![irq]);
    // A bind inside the hold is impossible (assert in bind()); after the
    // hold drops the line is already masked -- correct order by the lease.
    s.cap_held = false;
    s.bind(irq, true).unwrap();
    s.ack(irq, true).unwrap();
    println!(
        "[D] claim-unbind: masked[{}]={} after rebind+ack (CAP-serialized, not racy)",
        irq, s.ioapic.masked[irq as usize]
    );
    assert!(!s.ioapic.masked[irq as usize], "D: CAP-ordered mask is safe");

    // ---- Scenario E (model-only heal shape check, NOT source proof) --------
    let mut s = Sys::new();
    s.heal_armed = true;
    s.registry[0] = Some(Bound {
        irq,
        notification_live: false,
        claim: None,
        handler_live: Some(true),
        msi: None,
    });
    s.ioapic.program(irq, true);
    let evicted = s.reap_dead_bound_interrupts();
    s.caller_mask_leg(&evicted, &mut |sys| {
        sys.bind(irq, true).unwrap();
        sys.ack(irq, true).unwrap();
    });
    println!(
        "[E] heal-shape model: masked[{}]={} (mask-if-still-unbound closes the window)",
        irq, s.ioapic.masked[irq as usize]
    );
    assert!(!s.ioapic.masked[irq as usize], "E: modeled heal shape closes window");

    println!("MODEL DONE: harm demonstrated at 4 unscoped caller sites + drain leg (5 sites); claim-unbind excluded by CAP lease; heal shape modeled only.");
}
