// Host substrate: identity table lookup, cap/CDT predicates, latch and runner.
// The transaction and all refusal branches appended by the extractor are live.
#[derive(Clone, Debug, PartialEq, Eq)]
enum VcpuRunState {
    Parked,
    Entered,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct VcpuLatch {
    dying: bool,
    run_state: VcpuRunState,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct InitLatch(std::cell::RefCell<VcpuLatch>);
impl InitLatch {
    fn new() -> Self {
        Self(std::cell::RefCell::new(VcpuLatch {
            dying: false,
            run_state: VcpuRunState::Parked,
        }))
    }
    fn lock(&self) -> std::cell::RefMut<'_, VcpuLatch> {
        self.0.borrow_mut()
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct InitFlag(bool);
impl InitFlag {
    fn load(&self, _: Ordering) -> bool {
        self.0
    }
}
#[derive(Clone, Copy)]
struct ObjectHandle {
    id: usize,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum CapType {
    CNode,
    Vm,
}
enum CapRights {
    WRITE,
}
struct InitCap {
    cap_type: CapType,
    object_ref: usize,
}
#[derive(Clone, Copy)]
struct Access {
    root: bool,
    present: bool,
    kind: bool,
    write: bool,
    cdt: bool,
}
static ACCESS: Mutex<Access> = Mutex::new(Access {
    root: true,
    present: true,
    kind: true,
    write: true,
    cdt: true,
});
impl InitCap {
    fn has_right(&self, _: CapRights) -> bool {
        ACCESS.lock().unwrap().write
    }
}
impl System {
    fn slot_matches_handle(&self, _: CapType, _: ObjectHandle) -> bool {
        ACCESS.lock().unwrap().root
    }
    fn lookup_slot_cap(&self, _: usize, _: u64) -> Option<InitCap> {
        let a = *ACCESS.lock().unwrap();
        a.present.then_some(InitCap {
            cap_type: if a.kind { CapType::Vm } else { CapType::CNode },
            object_ref: 0,
        })
    }
    fn require_valid_cdt(_: &InitCap) -> Result<(), VmmError> {
        if ACCESS.lock().unwrap().cdt {
            Ok(())
        } else {
            Err(VmmError::CapSpace("CDT"))
        }
    }
    fn any_thread_active_vcpu_is(&self, id: usize) -> bool {
        self.cpus[id].active
    }
    fn vcpu_object_mut(&mut self, id: usize) -> Option<&mut VcpuObject> {
        self.cpus.get_mut(id)
    }
}
