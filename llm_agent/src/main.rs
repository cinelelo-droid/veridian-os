#![no_std]
#![no_main]
// avx2/fma target_feature on x86_64-unknown-none is denied by nightlies
// since at least 2026-08-28 (rust#117938 transition: "previously accepted,
// being phased out"). This allow is the compiler's own migration mechanism
// and stays until the kernelsim avx2 path is reworked.
#![allow(x86_softfloat_sse)]

use core::panic::PanicInfo;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering, fence};
use libveridian::ipc::{
    OP_PROCESS, OP_REGISTER, REGISTER_SCOPE_BOOT_CLASS, RegisterRequest, ServiceName,
};
use libveridian::syscalls::{
    cnode_revoke, frame_unmap, ipc_call, ipc_receive, print, set_affinity, signal, tcb_configure,
    tcb_create, tcb_start, thread_arg0, thread_id, vspace_map_frame, wait, yield_now,
};
use libveridian::types::{
    CHILD_CSPACE_LLM_WORKER_DONE_NOTIF_SLOT, CHILD_CSPACE_LLM_WORKER_START_NOTIF_BASE_SLOT,
    CHILD_CSPACE_LLM_WORKER_TCB_BASE_SLOT, CHILD_CSPACE_REGISTRY_SLOT,
    CHILD_CSPACE_SELF_ENDPOINT_SLOT, CapRights, CapType, Capability, LLM_WORKER_COUNT,
    MAX_EXTRA_CAPS, MessageRegisters, RecvOutput,
};

extern crate alloc;

mod kv_cache_smoke;
mod microtensor;
mod microtensor_core_smoke;

const WEIGHTS_VADDR: u64 = 0x6000_0000_0000;
const SHARED_VADDR: u64 = 0x6100_0000_0000;
const FRAME_MAP_WRITE: u64 = 1;
const JOB_KIND_F32: usize = 1;
const JOB_KIND_INT4: usize = 2;
const SCALE_PER_TENSOR: usize = 0;
const SCALE_PER_GROUP: usize = 1;
const AP_CPU_MASK: u64 = 0b1110;
const SMP_SMOKE_DIM: usize = 8;
/// Bounded spin window for `retire_job_ptrs`'s in-flight drain —
/// on the unreachable timeout the marker prints the class rather
/// than lie that the window is empty (F-LLM-1-15).
const RETIRE_DRAIN_SPINS: usize = 100_000;

static WORKERS_STARTED: AtomicUsize = AtomicUsize::new(0);
static WORKER_READY_BITS: AtomicU64 = AtomicU64::new(0);
static WORKER_IDLE_BITS: AtomicU64 = AtomicU64::new(0);
static JOB_GENERATION: AtomicU64 = AtomicU64::new(0);
static JOB_KIND: AtomicUsize = AtomicUsize::new(0);
static JOB_ACTIVE_WORKERS: AtomicUsize = AtomicUsize::new(0);
static JOB_M: AtomicUsize = AtomicUsize::new(0);
static JOB_K: AtomicUsize = AtomicUsize::new(0);
static JOB_N: AtomicUsize = AtomicUsize::new(0);
static JOB_A_PTR: AtomicUsize = AtomicUsize::new(0);
static JOB_B_PTR: AtomicUsize = AtomicUsize::new(0);
static JOB_C_PTR: AtomicUsize = AtomicUsize::new(0);
static JOB_Q_BYTES_PTR: AtomicUsize = AtomicUsize::new(0);
static JOB_Q_BYTES_LEN: AtomicUsize = AtomicUsize::new(0);
static JOB_SCALE_KIND: AtomicUsize = AtomicUsize::new(SCALE_PER_TENSOR);
static JOB_SCALE_BITS: AtomicUsize = AtomicUsize::new(0);
static JOB_SCALE_PTR: AtomicUsize = AtomicUsize::new(0);
static JOB_SCALE_LEN: AtomicUsize = AtomicUsize::new(0);
static JOB_GROUP_SIZE: AtomicUsize = AtomicUsize::new(0);
static JOB_ZERO_POINT: AtomicUsize = AtomicUsize::new(0);
static JOB_AVX_COUNT: AtomicUsize = AtomicUsize::new(0);
// F-LLM-1-3: per-worker done GENERATION, not a bare mask — a worker
// stamps the generation it completed, so a straggler finishing an
// old generation can never satisfy a wait on a newer one.
static JOB_DONE_GEN: [AtomicU64; LLM_WORKER_COUNT] =
    [const { AtomicU64::new(0) }; LLM_WORKER_COUNT];
// F-LLM-1-15: claim-epoch + in-flight counter — a worker increments
// IN_FLIGHT under the current epoch before touching the published
// pointer set; the master bumps the epoch at retire (a claimant
// that slipped between its increment and its epoch re-load backs
// out before any pointer touch) then drains the counter before the
// caller's buffers may die. The retire window is thus provably
// unreferenced — SeqCst makes inc↔drain + epoch↔recheck a Dekker
// pair (one side always observes the other).
static JOB_CLAIM_IN_FLIGHT: AtomicUsize = AtomicUsize::new(0);
static JOB_CLAIM_EPOCH: AtomicU64 = AtomicU64::new(0);

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    print("[llm_agent] Booting...\n");

    // ADR-0005: the loader pre-provisions this heap (zeroed, RW) from the
    // system manager's dedicated untypeds — no anon-mapping concession.
    let heap_size = libveridian::types::LLM_HEAP_SIZE;
    let heap_start = libveridian::types::AGENT_HEAP_BASE;
    libveridian::allocator::init_heap(heap_start as usize, heap_size as usize);
    print("[llm_agent] Heap initialized (pre-provisioned)!\n");

    let workers = init_smp_workers();
    print("[llm_agent] SMP workers online: ");
    print_u64(workers as u64);
    print("\n");

    kv_cache_smoke::run_kv_cache_smoke();
    microtensor_core_smoke::run_microtensor_core_smoke();
    run_microtensor_validation();

    register_with_naming_server();
    wait_for_vision_agent();

    print("[llm_agent] Zero-Copy IPC Transaction complete. Idling...\n");
    loop {
        yield_now();
    }
}

fn run_microtensor_validation() {
    print("[llm_agent] Initializing MicroTensor validation...\n");

    let shape = alloc::vec![16, 16];
    print("[llm_agent] Extracting Zero-Copy Weights from 0x6000_0000_0000...\n");
    let weight_tensor = staged_weights(shape.clone());

    let mut local_tensor = microtensor::Tensor::zeros(shape.clone());
    for val in local_tensor.as_mut_slice().iter_mut() {
        *val = 0.5;
    }

    if let Some(ref w) = weight_tensor {
        print("[llm_agent] f32 matmul start\n");
        let start = microtensor::rdtsc();
        let (result, backend) = w.matmul_auto_with_backend(&local_tensor);
        let cycles = microtensor::rdtsc().wrapping_sub(start);
        print("[llm_agent] f32 matmul done\n");
        log_backend_result("f32", backend.as_str(), cycles, &result);

        let scalar = w.matmul_scalar(&local_tensor);
        if tensors_close(&result, &scalar, 0.00001) && close_to(result.as_slice()[0], 8.0, 0.00001)
        {
            print("[llm_agent] f32 validation OK\n");
        } else {
            print("[llm_agent] f32 validation FAILED\n");
        }
    }

    let elems = 16 * 16;
    // F-LLM-1-7: an asymmetric byte exercises the unified even→LOW
    // nibble convention (0x11 decodes identically under either order).
    let int4_bytes = alloc::vec![0x12u8; (elems + 1) / 2];
    let Some(qweights) = microtensor::QuantizedTensor::from_int4_parts(
        shape.clone(),
        int4_bytes.as_slice(),
        microtensor::QuantScale::PerTensor(1.0),
        0,
    ) else {
        print("[llm_agent] int4 weights refused\n");
        return;
    };
    print("[llm_agent] int4 matmul start\n");
    let start = microtensor::rdtsc();
    let (int4_result, int4_backend) = local_tensor.matmul_int4_auto_with_backend(&qweights);
    let cycles = microtensor::rdtsc().wrapping_sub(start);
    print("[llm_agent] int4 matmul done\n");
    log_backend_result("int4", int4_backend.as_str(), cycles, &int4_result);
    // 0x12 → even cols decode q=2, odd cols q=1: c[0]=16, c[1]=8.
    if close_to(int4_result.as_slice()[0], 16.0, 0.00001)
        && close_to(int4_result.as_slice()[1], 8.0, 0.00001)
    {
        print("[llm_agent] INT4 validation OK\n");
    } else {
        print("[llm_agent] INT4 validation FAILED\n");
    }

    let smp_shape = alloc::vec![SMP_SMOKE_DIM, SMP_SMOKE_DIM];
    let mut smp_a = microtensor::Tensor::zeros(smp_shape.clone());
    let mut smp_b = microtensor::Tensor::zeros(smp_shape.clone());
    for val in smp_a.as_mut_slice().iter_mut() {
        *val = 1.0;
    }
    for val in smp_b.as_mut_slice().iter_mut() {
        *val = 0.5;
    }
    let smp_scalar = smp_a.matmul_scalar(&smp_b);
    let smp_int4_bytes = alloc::vec![0x11u8; (SMP_SMOKE_DIM * SMP_SMOKE_DIM + 1) / 2];
    let Some(smp_qweights) = microtensor::QuantizedTensor::from_int4_parts(
        smp_shape,
        smp_int4_bytes.as_slice(),
        microtensor::QuantScale::PerTensor(1.0),
        0,
    ) else {
        print("[llm_agent] SMP int4 weights refused\n");
        return;
    };
    print("[llm_agent] SMP INT4 scalar start\n");
    let smp_int4_scalar = smp_a.matmul_int4(&smp_qweights);
    print("[llm_agent] SMP INT4 scalar done\n");

    let mut smp_f32_result = microtensor::Tensor::zeros(alloc::vec![SMP_SMOKE_DIM, SMP_SMOKE_DIM]);
    let mut smp_int4_result = microtensor::Tensor::zeros(alloc::vec![SMP_SMOKE_DIM, SMP_SMOKE_DIM]);
    let bench32_a = make_bench_tensor(32, 0.25);
    let bench32_b = make_bench_tensor(32, 0.75);
    let bench64_a = make_bench_tensor(64, 0.25);
    let bench64_b = make_bench_tensor(64, 0.75);
    let bench256_a = make_bench_tensor(256, 0.25);
    let bench256_b = make_bench_tensor(256, 0.75);

    if let Some((backend_name, cycles)) = run_smp_f32(
        &smp_a,
        &smp_b,
        &mut smp_f32_result,
        SMP_SMOKE_DIM,
        SMP_SMOKE_DIM,
        SMP_SMOKE_DIM,
    ) {
        log_backend_result("smp_f32", backend_name, cycles, &smp_f32_result);
        if tensors_close(&smp_f32_result, &smp_scalar, 0.00001) {
            print("[llm_agent] SMP f32 validation OK\n");
        } else {
            print("[llm_agent] SMP f32 validation FAILED\n");
        }
    } else {
        print("[llm_agent] SMP unavailable; using single-thread fallback\n");
    }

    print("[llm_agent] SMP INT4 run start\n");
    if let Some((backend_name, cycles)) = run_smp_int4(
        &smp_a,
        &smp_qweights,
        &mut smp_int4_result,
        SMP_SMOKE_DIM,
        SMP_SMOKE_DIM,
        SMP_SMOKE_DIM,
    ) {
        log_backend_result("smp_int4", backend_name, cycles, &smp_int4_result);
        if tensors_close(&smp_int4_result, &smp_int4_scalar, 0.00001) {
            print("[llm_agent] SMP INT4 validation OK\n");
        } else {
            print("[llm_agent] SMP INT4 validation FAILED\n");
        }
    }

    run_square_bench("bench_32", &bench32_a, &bench32_b);
    run_square_bench("bench_64", &bench64_a, &bench64_b);
    run_square_bench("bench_256", &bench256_a, &bench256_b);

    print("[llm_agent] Zero-Copy Math Success! Shape: [16, 16]\n");
}

/// The loader's staged-weights descriptor — `{magic, staged_len}` at
/// `LLM_WEIGHTS_INFO_VADDR`, mapped unconditionally for this domain.
/// `staged_len == 0` (or a foreign magic) means the initramfs carried
/// no payload — the weights leg refuses rather than probe an absent
/// mapping (F-LLM-1-5).
fn staged_weights_len() -> Option<usize> {
    let info = libveridian::types::LLM_WEIGHTS_INFO_VADDR as *const u64;
    let magic = unsafe { core::ptr::read_unaligned(info) };
    let staged_len = unsafe { core::ptr::read_unaligned(info.add(1)) } as usize;
    if magic != libveridian::types::LLM_WEIGHTS_INFO_MAGIC || staged_len == 0 {
        return None;
    }
    Some(staged_len)
}

/// Presence probe + bounded payload window — `None` when the boot
/// staged no payload or the file-controlled header fails the
/// extent/alignment gates (F-LLM-1-1/5): a refusal marker, never a
/// wrong pointer or a fault.
fn staged_weights(shape: alloc::vec::Vec<usize>) -> Option<microtensor::Tensor<'static>> {
    let staged_len = match staged_weights_len() {
        Some(len) => len,
        None => {
            print("[llm_agent] weights absent — f32 legs refused\n");
            return None;
        }
    };
    match microtensor::Tensor::from_safetensors_window(
        WEIGHTS_VADDR as *const u8,
        staged_len,
        shape,
    ) {
        Ok(t) => Some(t),
        Err(e) => {
            print("[llm_agent] weights refused err=");
            print_u64(e as u64);
            print("\n");
            None
        }
    }
}

fn make_bench_tensor(size: usize, value: f32) -> microtensor::Tensor<'static> {
    let mut tensor = microtensor::Tensor::zeros(alloc::vec![size, size]);
    for val in tensor.as_mut_slice().iter_mut() {
        *val = value;
    }
    tensor
}

fn run_square_bench(label: &'static str, a: &microtensor::Tensor<'_>, b: &microtensor::Tensor<'_>) {
    print("[llm_agent] ");
    print(label);
    print(" matmul start\n");
    let start = microtensor::rdtsc();
    let (result, backend) = a.matmul_auto_with_backend(b);
    let cycles = microtensor::rdtsc().wrapping_sub(start);
    print("[llm_agent] ");
    print(label);
    print(" matmul done\n");
    log_backend_result(label, backend.as_str(), cycles, &result);
}

fn init_smp_workers() -> usize {
    let already = WORKERS_STARTED.load(Ordering::Acquire);
    if already != 0 {
        return already;
    }

    let mut started = 0usize;
    for worker in 0..LLM_WORKER_COUNT {
        let tcb_slot = CHILD_CSPACE_LLM_WORKER_TCB_BASE_SLOT + worker as u64;
        let tid = tcb_create(tcb_slot, (worker + 1) as u64);
        if tid == u64::MAX {
            print("[llm_agent] worker tcb_create failed\n");
            break;
        }

        // ADR-0005: worker stacks are pre-provisioned by the loader.
        let stack_base = libveridian::types::LLM_WORKER_STACK_BASE
            + worker as u64 * libveridian::types::LLM_WORKER_STACK_STRIDE;
        let stack_top = stack_base + libveridian::types::LLM_WORKER_STACK_SIZE;
        if tcb_configure(
            tcb_slot,
            microtensor_worker_entry as *const () as u64,
            stack_top,
            0,
            0,
        ) == u64::MAX
        {
            print("[llm_agent] worker tcb_configure failed\n");
            break;
        }

        if tcb_start(tcb_slot) == u64::MAX {
            print("[llm_agent] worker tcb_start failed\n");
            break;
        }

        let ready_bit = 1u64 << worker;
        for _ in 0..1024 {
            if WORKER_READY_BITS.load(Ordering::Acquire) & ready_bit != 0 {
                break;
            }
            yield_now();
        }
        if WORKER_READY_BITS.load(Ordering::Acquire) & ready_bit == 0 {
            print("[llm_agent] worker did not reach wait loop\n");
            break;
        }

        // T7 ABI: affinity takes the worker's TCB capability, not its tid.
        let _ = set_affinity(tcb_slot, AP_CPU_MASK);

        started += 1;
    }

    let target = (1u64 << started) - 1;
    let ready = (WORKER_READY_BITS.load(Ordering::Acquire) & target).count_ones() as usize;
    WORKERS_STARTED.store(ready, Ordering::Release);
    ready
}

extern "C" fn microtensor_worker_entry() -> ! {
    let raw_idx = thread_arg0() as usize;
    let worker_idx = raw_idx.saturating_sub(1);
    let worker_bit = 1u64 << worker_idx;
    print("[llm_worker] started\n");
    let start_notif = CHILD_CSPACE_LLM_WORKER_START_NOTIF_BASE_SLOT + worker_idx as u64;
    WORKER_IDLE_BITS.fetch_or(worker_bit, Ordering::Release);
    WORKER_READY_BITS.fetch_or(worker_bit, Ordering::Release);
    let _ = wait(start_notif);
    WORKER_IDLE_BITS.fetch_and(!worker_bit, Ordering::Release);

    let mut seen_generation = 0u64;
    loop {
        WORKER_IDLE_BITS.fetch_or(worker_bit, Ordering::Release);
        let mut generation = JOB_GENERATION.load(Ordering::Acquire);
        while generation == seen_generation {
            yield_now();
            generation = JOB_GENERATION.load(Ordering::Acquire);
        }
        WORKER_IDLE_BITS.fetch_and(!worker_bit, Ordering::Release);
        seen_generation = generation;
        print("[llm_worker] job\n");
        process_worker_job(worker_idx);
        // Stamp the generation just completed — never a bare bit
        // (F-LLM-1-3): a straggler's old stamp can't satisfy a wait
        // on a newer generation.
        JOB_DONE_GEN[worker_idx].store(seen_generation, Ordering::Release);
        print("[llm_worker] done\n");
        let signal_result = signal(CHILD_CSPACE_LLM_WORKER_DONE_NOTIF_SLOT, 1u64 << worker_idx);
        if signal_result == u64::MAX {
            print("[llm_worker] done signal failed\n");
        }
    }
}

fn process_worker_job(worker_idx: usize) {
    // F-LLM-1-15: claim under the current epoch — the increment
    // paired with the epoch re-load makes the in-flight window
    // visible to the master's retire drain; an epoch that moved
    // between the two means retire already committed and this
    // claim backs out before any pointer touch.
    let claim_epoch = JOB_CLAIM_EPOCH.load(Ordering::SeqCst);
    JOB_CLAIM_IN_FLIGHT.fetch_add(1, Ordering::SeqCst);
    if JOB_CLAIM_EPOCH.load(Ordering::SeqCst) != claim_epoch {
        JOB_CLAIM_IN_FLIGHT.fetch_sub(1, Ordering::SeqCst);
        return;
    }
    process_claimed_job(worker_idx);
    JOB_CLAIM_IN_FLIGHT.fetch_sub(1, Ordering::SeqCst);
}

fn process_claimed_job(worker_idx: usize) {
    let kind = JOB_KIND.load(Ordering::Acquire);
    let active = JOB_ACTIVE_WORKERS.load(Ordering::Acquire);
    let m = JOB_M.load(Ordering::Relaxed);
    let k = JOB_K.load(Ordering::Relaxed);
    let n = JOB_N.load(Ordering::Relaxed);
    let (row_start, row_end) = row_range(m, worker_idx + 1, active + 1);
    if row_start == row_end {
        return;
    }

    match kind {
        JOB_KIND_F32 => unsafe {
            let a_ptr = JOB_A_PTR.load(Ordering::Relaxed) as *const f32;
            let b_ptr = JOB_B_PTR.load(Ordering::Relaxed) as *const f32;
            let c_ptr = JOB_C_PTR.load(Ordering::Relaxed) as *mut f32;
            // A retired job leaves null published pointers — the
            // master cleared the set after its consume/timeout, so a
            // late claimant refuses instead of scribbling into a
            // stale buffer (F-LLM-1-3).
            if a_ptr.is_null() || b_ptr.is_null() || c_ptr.is_null() {
                return;
            }
            let rows = row_end - row_start;
            let a = core::slice::from_raw_parts(a_ptr.add(row_start * k), rows * k);
            let b = core::slice::from_raw_parts(b_ptr, k * n);
            let c = core::slice::from_raw_parts_mut(c_ptr.add(row_start * n), rows * n);
            let backend = microtensor::matmul_chunk_auto_into(a, b, c, rows, k, n);
            if backend == microtensor::MatmulBackend::Avx2F32 {
                JOB_AVX_COUNT.fetch_add(1, Ordering::Relaxed);
            }
        },
        JOB_KIND_INT4 => unsafe {
            let a_ptr = JOB_A_PTR.load(Ordering::Relaxed) as *const f32;
            let c_ptr = JOB_C_PTR.load(Ordering::Relaxed) as *mut f32;
            let q_ptr = JOB_Q_BYTES_PTR.load(Ordering::Relaxed) as *const u8;
            if a_ptr.is_null() || c_ptr.is_null() || q_ptr.is_null() {
                return;
            }
            let q_len = JOB_Q_BYTES_LEN.load(Ordering::Relaxed);
            let rows = row_end - row_start;
            let a = core::slice::from_raw_parts(a_ptr.add(row_start * k), rows * k);
            let c = core::slice::from_raw_parts_mut(c_ptr.add(row_start * n), rows * n);
            let bytes = core::slice::from_raw_parts(q_ptr, q_len);
            let qweights = match build_quantized_job(bytes, k, n) {
                Some(q) => q,
                None => return,
            };
            let backend = microtensor::matmul_int4_chunk_auto_into(a, &qweights, c, rows, k, n);
            if backend == microtensor::MatmulBackend::Int4Avx2 {
                JOB_AVX_COUNT.fetch_add(1, Ordering::Relaxed);
            }
        },
        _ => {}
    }
}

fn run_smp_f32(
    a: &microtensor::Tensor<'_>,
    b: &microtensor::Tensor<'_>,
    result: &mut microtensor::Tensor<'_>,
    m: usize,
    k: usize,
    n: usize,
) -> Option<(&'static str, u64)> {
    let active = WORKERS_STARTED.load(Ordering::Acquire);
    if active == 0 {
        return None;
    }

    if !wait_for_worker_idle(active) {
        print("[llm_agent] SMP job refused — workers busy\n");
        return None;
    }
    JOB_A_PTR.store(a.as_slice().as_ptr() as usize, Ordering::Relaxed);
    JOB_B_PTR.store(b.as_slice().as_ptr() as usize, Ordering::Relaxed);
    JOB_C_PTR.store(
        result.as_mut_slice().as_mut_ptr() as usize,
        Ordering::Relaxed,
    );
    let job_gen = publish_job_common(JOB_KIND_F32, active, m, k, n);

    let start = microtensor::rdtsc();
    signal_workers(active);
    let backend = process_master_f32(a, b, result, active, m, k, n);
    let ok = wait_for_workers(active, job_gen);
    // Retire the published pointers — consumed or refused, this
    // generation's write window closes here (F-LLM-1-3), and the
    // epoch bump + in-flight drain prove the retired set is
    // unreferenced before the caller's buffers die (F-LLM-1-15).
    retire_job_ptrs();
    let cycles = microtensor::rdtsc().wrapping_sub(start);
    if !ok {
        print("[llm_agent] SMP job failed gen=");
        print_u64(job_gen);
        print(" — result refused\n");
        return None;
    }

    let used_avx = backend == microtensor::MatmulBackend::Avx2F32
        || JOB_AVX_COUNT.load(Ordering::Acquire) != 0;
    Some((if used_avx { "smp_avx2" } else { "smp_scalar" }, cycles))
}

fn run_smp_int4(
    a: &microtensor::Tensor<'_>,
    b: &microtensor::QuantizedTensor<'_>,
    result: &mut microtensor::Tensor<'_>,
    m: usize,
    k: usize,
    n: usize,
) -> Option<(&'static str, u64)> {
    let active = WORKERS_STARTED.load(Ordering::Acquire);
    if active == 0 {
        return None;
    }

    if !wait_for_worker_idle(active) {
        print("[llm_agent] SMP job refused — workers busy\n");
        return None;
    }
    JOB_A_PTR.store(a.as_slice().as_ptr() as usize, Ordering::Relaxed);
    JOB_C_PTR.store(
        result.as_mut_slice().as_mut_ptr() as usize,
        Ordering::Relaxed,
    );
    JOB_Q_BYTES_PTR.store(b.bytes.as_ptr() as usize, Ordering::Relaxed);
    JOB_Q_BYTES_LEN.store(b.bytes.len(), Ordering::Relaxed);
    publish_quant_scale(b);
    let job_gen = publish_job_common(JOB_KIND_INT4, active, m, k, n);

    let start = microtensor::rdtsc();
    signal_workers(active);
    let backend = process_master_int4(a, b, result, active, m, k, n);
    let ok = wait_for_workers(active, job_gen);
    retire_job_ptrs();
    let cycles = microtensor::rdtsc().wrapping_sub(start);
    if !ok {
        print("[llm_agent] SMP job failed gen=");
        print_u64(job_gen);
        print(" — result refused\n");
        return None;
    }

    let used_avx = backend == microtensor::MatmulBackend::Int4Avx2
        || JOB_AVX_COUNT.load(Ordering::Acquire) != 0;
    Some((if used_avx { "smp_avx2" } else { "smp_scalar" }, cycles))
}

/// Publish the job fields then bump the generation — returns the
/// published generation so the wait can demand that exact stamp.
fn publish_job_common(kind: usize, active: usize, m: usize, k: usize, n: usize) -> u64 {
    JOB_AVX_COUNT.store(0, Ordering::Relaxed);
    JOB_ACTIVE_WORKERS.store(active, Ordering::Relaxed);
    JOB_M.store(m, Ordering::Relaxed);
    JOB_K.store(k, Ordering::Relaxed);
    JOB_N.store(n, Ordering::Relaxed);
    JOB_KIND.store(kind, Ordering::Relaxed);
    let next = JOB_GENERATION.load(Ordering::Relaxed).wrapping_add(1);
    JOB_GENERATION.store(next, Ordering::Release);
    next
}

fn publish_quant_scale(b: &microtensor::QuantizedTensor<'_>) {
    JOB_ZERO_POINT.store((b.zero_point as i16 as u16) as usize, Ordering::Relaxed);
    match b.scales {
        microtensor::QuantScale::PerTensor(scale) => {
            JOB_SCALE_KIND.store(SCALE_PER_TENSOR, Ordering::Relaxed);
            JOB_SCALE_BITS.store(scale.to_bits() as usize, Ordering::Relaxed);
            JOB_SCALE_PTR.store(0, Ordering::Relaxed);
            JOB_SCALE_LEN.store(0, Ordering::Relaxed);
            JOB_GROUP_SIZE.store(0, Ordering::Relaxed);
        }
        microtensor::QuantScale::PerGroup { group_size, scales } => {
            JOB_SCALE_KIND.store(SCALE_PER_GROUP, Ordering::Relaxed);
            JOB_SCALE_PTR.store(scales.as_ptr() as usize, Ordering::Relaxed);
            JOB_SCALE_LEN.store(scales.len(), Ordering::Relaxed);
            JOB_GROUP_SIZE.store(group_size, Ordering::Relaxed);
        }
    }
}

fn build_quantized_job<'a>(
    bytes: &'a [u8],
    k: usize,
    n: usize,
) -> Option<microtensor::QuantizedTensor<'a>> {
    let zero_point = JOB_ZERO_POINT.load(Ordering::Relaxed) as u16 as i16 as i8;
    let scales = if JOB_SCALE_KIND.load(Ordering::Relaxed) == SCALE_PER_TENSOR {
        microtensor::QuantScale::PerTensor(f32::from_bits(
            JOB_SCALE_BITS.load(Ordering::Relaxed) as u32
        ))
    } else {
        let ptr = JOB_SCALE_PTR.load(Ordering::Relaxed);
        let len = JOB_SCALE_LEN.load(Ordering::Relaxed);
        // Same retired-job arm as the data pointers (F-LLM-1-3).
        if ptr == 0 || len == 0 {
            return None;
        }
        let scales = unsafe { core::slice::from_raw_parts(ptr as *const f32, len) };
        microtensor::QuantScale::PerGroup {
            group_size: JOB_GROUP_SIZE.load(Ordering::Relaxed),
            scales,
        }
    };
    microtensor::QuantizedTensor::from_int4_parts(
        alloc::vec![k, n],
        bytes,
        scales,
        zero_point,
    )
}

fn signal_workers(active: usize) {
    for worker in 0..active {
        let _ = signal(
            CHILD_CSPACE_LLM_WORKER_START_NOTIF_BASE_SLOT + worker as u64,
            1,
        );
    }
}

/// All active workers idle → the published pointer set can be
/// re-targeted. `false` on timeout: a busy straggler still holds the
/// previous generation's pointers, so the next publish is refused
/// loudly rather than racing it (F-LLM-1-3).
fn wait_for_worker_idle(active: usize) -> bool {
    let target = (1u64 << active) - 1;
    for _ in 0..100_000 {
        if WORKER_IDLE_BITS.load(Ordering::Acquire) & target == target {
            return true;
        }
        yield_now();
    }
    print("[llm_agent] worker idle timeout bits=");
    print_u64(WORKER_IDLE_BITS.load(Ordering::Acquire) & target);
    print("\n");
    false
}

/// Retire the job's published pointer set (F-LLM-1-15): the stores
/// close the write window for LATE claimants (their null-check),
/// the epoch bump ejects a claimant that slipped between its
/// in-flight increment and its epoch re-load, and the bounded drain
/// waits out claims that arrived legally — the retired pointers are
/// provably unreferenced before the caller's buffers die. On the
/// (unreachable-on-this-stack) drain timeout the marker prints the
/// class loudly rather than lying that the window is empty.
fn retire_job_ptrs() {
    JOB_C_PTR.store(0, Ordering::Relaxed);
    JOB_A_PTR.store(0, Ordering::Relaxed);
    JOB_B_PTR.store(0, Ordering::Relaxed);
    JOB_Q_BYTES_PTR.store(0, Ordering::Relaxed);
    JOB_SCALE_PTR.store(0, Ordering::Relaxed);
    JOB_CLAIM_EPOCH.fetch_add(1, Ordering::SeqCst);
    let mut spins = 0usize;
    while JOB_CLAIM_IN_FLIGHT.load(Ordering::SeqCst) != 0 {
        yield_now();
        spins += 1;
        if spins >= RETIRE_DRAIN_SPINS {
            print("[llm_agent] retire drain timeout — in-flight claimant\n");
            break;
        }
    }
}

/// Every active worker's done-generation reaches `job_gen` → the job's
/// result may be consumed. `false` on timeout: a worker that never
/// answers is an error, not a silent continuation — the caller
/// refuses the result (F-LLM-1-3).
fn wait_for_workers(active: usize, job_gen: u64) -> bool {
    let all_done = |w_limit: usize, target_gen: u64| -> bool {
        (0..w_limit).all(|w| JOB_DONE_GEN[w].load(Ordering::Acquire) >= target_gen)
    };
    for spin in 0..2_000_000 {
        if all_done(active, job_gen) {
            print("[llm_agent] worker done gen=");
            print_u64(job_gen);
            print("\n");
            fence(Ordering::Acquire);
            return true;
        }
        if spin & 0x3f == 0 {
            core::hint::spin_loop();
        }
    }
    for _ in 0..10_000 {
        if all_done(active, job_gen) {
            print("[llm_agent] worker done gen=");
            print_u64(job_gen);
            print("\n");
            fence(Ordering::Acquire);
            return true;
        }
        yield_now();
    }
    print("[llm_agent] worker done timeout gen=");
    print_u64(job_gen);
    print(" seen=");
    for w in 0..active {
        print_u64(JOB_DONE_GEN[w].load(Ordering::Acquire));
        print(",");
    }
    print("\n");
    fence(Ordering::Acquire);
    false
}

fn process_master_f32(
    a: &microtensor::Tensor<'_>,
    b: &microtensor::Tensor<'_>,
    result: &mut microtensor::Tensor<'_>,
    active: usize,
    m: usize,
    k: usize,
    n: usize,
) -> microtensor::MatmulBackend {
    let (row_start, row_end) = row_range(m, 0, active + 1);
    let rows = row_end - row_start;
    microtensor::matmul_chunk_auto_into(
        &a.as_slice()[row_start * k..row_end * k],
        b.as_slice(),
        &mut result.as_mut_slice()[row_start * n..row_end * n],
        rows,
        k,
        n,
    )
}

fn process_master_int4(
    a: &microtensor::Tensor<'_>,
    b: &microtensor::QuantizedTensor<'_>,
    result: &mut microtensor::Tensor<'_>,
    active: usize,
    m: usize,
    k: usize,
    n: usize,
) -> microtensor::MatmulBackend {
    let (row_start, row_end) = row_range(m, 0, active + 1);
    let rows = row_end - row_start;
    microtensor::matmul_int4_chunk_auto_into(
        &a.as_slice()[row_start * k..row_end * k],
        b,
        &mut result.as_mut_slice()[row_start * n..row_end * n],
        rows,
        k,
        n,
    )
}

fn row_range(m: usize, participant: usize, total: usize) -> (usize, usize) {
    let start = participant * m / total;
    let end = (participant + 1) * m / total;
    (start, end)
}

fn register_with_naming_server() {
    let mut reg_msg = MessageRegisters::new();
    reg_msg.words[0] = OP_REGISTER;
    let req = RegisterRequest {
        name: ServiceName::from_str("llm_agent"),
    };
    let req_words = req.name.into_words();
    reg_msg.words[1] = req_words[0];
    reg_msg.words[2] = req_words[1];
    reg_msg.words[3] = req_words[2];
    reg_msg.words[4] = req_words[3];
    // Re-aim (door2-r1-corr / F-R-DOOR2-REV1-1): the optional scope
    // word declares this row boot-class-scoped — the registry mints
    // the endpoint's SEND cap on LOOKUP only to badge-0 callers, so
    // a spawned program (badged client copy, kernel-assigned) can no
    // longer mint the cap a forged vision handshake needs.
    reg_msg.words[5] = REGISTER_SCOPE_BOOT_CLASS;
    // registry-tidpin (the door2-r1 deferred residual): the member
    // pair narrows the resolver set from the whole badge-0 class to
    // {this row's owner tid, the member name's owner tid} —
    // `vision_agent` self-registers its name→tid binding, and the
    // registry reads that row's kernel-written owner tid against the
    // LOOKUP caller's kernel-written sender_tid.
    let member = ServiceName::from_str("vision_agent")
        .member_words()
        .expect("vision_agent fits the 16-byte member field");
    reg_msg.words[6] = member[0];
    reg_msg.words[7] = member[1];
    reg_msg.info.length = 8;
    reg_msg.cap_transfer[0] = Some(Capability {
        cap_type: CapType::Endpoint,
        object_ref: CHILD_CSPACE_SELF_ENDPOINT_SLOT,
        rights: CapRights::ALL,
        badge: 0,
    });
    reg_msg.info.extra_caps = 1;

    let mut out = RecvOutput::new();
    ipc_call(CHILD_CSPACE_REGISTRY_SLOT, &reg_msg, &mut out, 0);

    if out.words[0] == 0 {
        print("[llm_agent] Registered with Naming Server successfully.\n");
    } else {
        print("[llm_agent] Failed to register!\n");
    }
}

/// door2-corr (F-DOOR-5): the accepted-sender discipline on the
/// one-shot vision handshake. The wire carries no name claim and no
/// tid→name service reaches an agent domain — the registry's LOOKUP
/// returns a SEND-minted cap, never an owner tid, the boot-domain tid
/// table is init-internal, and this CSpace holds no probe TCB — so
/// vision_agent has no stable identity a receiver can match here.
/// The accepted sender is therefore bounded by the vision contract's
/// exact delivered shape:
///   * `sender_tid` — kernel-written on delivery, unforgeable; a real
///     peer thread (nonzero, never this thread's own tid);
///   * `label == 0`, `badge == 0` — vision_agent's endpoint copy is
///     the registry's badge-0 SEND-only mint; a badged send did not
///     arrive via the naming-service path;
///   * `length == 1` with `words[0] == OP_PROCESS` and the seven
///     remaining words zero (the kernel delivers the full 8-word
///     block — `write_recv_output` copies the whole message whose
///     undeclared words stay zero from `MessageRegisters::one_word`);
///   * exactly one deposited cap, and that cap must map as a frame —
///     `vspace_map_frame` type-checks it kernel-side, so a non-frame
///     deposit fails typed and rejoins the refusal path.
/// A non-conforming message no longer consumes the one-shot: its
/// deposits are revoked, a strike is counted, and the receive
/// re-arms. `VISION_RECV_BUDGET` bounds the refusal loop — the same
/// bound class as vision_agent's own `LOOKUP_RETRIES`; on exhaustion
/// the handshake fails closed with a marker instead of hanging. A
/// conforming message's deposit is likewise revoked once the frame
/// is mapped — the mapping lives in this VSpace, the delivered cap
/// copy is a handle the door no longer needs.
const VISION_RECV_BUDGET: u32 = 4096;

fn wait_for_vision_agent() {
    let mut recv_out = RecvOutput::new();
    let self_tid = thread_id();
    let mut strikes: u32 = 0;
    // Re-aim (door2-r1-corr / R-DOOR2-REV1-2): non-delivery is its
    // own bounded class — a wakeup where the kernel wrote no frame
    // (timeout / cancel / destroy / copyout fault / preserved-rax
    // resume) is not a refusal and never spends a shape strike.
    let mut nondeliveries: u32 = 0;
    loop {
        // Re-poison `sender_tid` every round: the kernel writes it
        // only when a frame lands, so a surviving sentinel marks a
        // non-delivery return no sender-controlled field can forge
        // (unlike the return value, a delivered words[0] CAN carry
        // the u64::MAX error band). A stale delivered frame is
        // cleared too — the struct is rebuilt, not patched.
        recv_out = RecvOutput::new();
        recv_out.sender_tid = u64::MAX;
        ipc_receive(CHILD_CSPACE_SELF_ENDPOINT_SLOT, &mut recv_out);
        if recv_out.sender_tid == u64::MAX {
            nondeliveries += 1;
            if nondeliveries >= VISION_RECV_BUDGET {
                print("[llm_agent] vision handshake failed: nondelivery bound\n");
                return;
            }
            continue;
        }

        let shape_ok = recv_out.sender_tid != 0
            && recv_out.sender_tid != self_tid
            && recv_out.label == 0
            && recv_out.badge == 0
            && recv_out.length == 1
            && recv_out.words[0] == OP_PROCESS
            && recv_out.words[1..].iter().all(|&w| w == 0)
            && recv_out.extra_caps_count == 1;
        // A shape-conforming message still owes a real frame — the
        // map type-checks the deposit kernel-side; a non-frame cap
        // fails and is treated as a refusal like any other.
        let frame_cptr = recv_out.cap_slots[0];
        let mapped = shape_ok
            && vspace_map_frame(frame_cptr, SHARED_VADDR, FRAME_MAP_WRITE) != u64::MAX;
        if !mapped {
            // Refusal leg: release every deposit the rejected message
            // carried (clamped to the delivered window — a hostile
            // count cannot read past the three-slot array), strike,
            // and re-arm.
            for i in 0..recv_out.extra_caps_count.min(MAX_EXTRA_CAPS as u64) {
                let _ = cnode_revoke(recv_out.cap_slots[i as usize]);
            }
            strikes += 1;
            if strikes >= VISION_RECV_BUDGET {
                print("[llm_agent] vision handshake refused: budget exhausted\n");
                return;
            }
            continue;
        }
        break;
    }

    let shared_mem = unsafe { core::slice::from_raw_parts(SHARED_VADDR as *const u8, 32) };
    let len = shared_mem.iter().position(|&c| c == 0).unwrap_or(32);
    if let Ok(msg_str) = core::str::from_utf8(&shared_mem[..len]) {
        print("[llm_agent] Recebido: ");
        print(msg_str);
        print("\n");
    } else {
        print("[llm_agent] Received invalid UTF-8!\n");
    }
    // Consume order: read out of the mapped frame, unmap the
    // SHARED_VADDR window (revoke is cap-level only — the mapping in
    // this VSpace would outlive it, R-DOOR2-REV1-3), then release
    // the delivered cap copy — no deposit outlives the handshake.
    // The delivered frame copy arrived verbatim (send-leg deposits
    // are not narrowed) carrying vision's WRITE|REVOKE, and this
    // domain is the mapper — frame_unmap's gate admits it.
    let _ = frame_unmap(recv_out.cap_slots[0]);
    let _ = cnode_revoke(recv_out.cap_slots[0]);
}

fn log_backend_result(label: &str, backend: &str, cycles: u64, tensor: &microtensor::Tensor<'_>) {
    print("[llm_agent] ");
    print(label);
    print(" backend=");
    print(backend);
    print(" cycles=");
    print_u64(cycles);
    print(" checksum_x1000=");
    print_f32_scaled(microtensor::checksum(tensor), 1000.0);
    print("\n");
}

fn tensors_close(a: &microtensor::Tensor<'_>, b: &microtensor::Tensor<'_>, tol: f32) -> bool {
    let aa = a.as_slice();
    let bb = b.as_slice();
    if aa.len() != bb.len() {
        return false;
    }
    for i in 0..aa.len() {
        if !close_to(aa[i], bb[i], tol) {
            return false;
        }
    }
    true
}

fn close_to(a: f32, b: f32, tol: f32) -> bool {
    let diff = if a > b { a - b } else { b - a };
    diff <= tol
}

fn print_u64(mut value: u64) {
    let mut buf = [0u8; 20];
    if value == 0 {
        print("0");
        return;
    }

    let mut idx = buf.len();
    while value != 0 {
        idx -= 1;
        buf[idx] = b'0' + (value % 10) as u8;
        value /= 10;
    }
    let s = unsafe { core::str::from_utf8_unchecked(&buf[idx..]) };
    print(s);
}

fn print_i64(value: i64) {
    if value < 0 {
        print("-");
        print_u64(value.wrapping_neg() as u64);
    } else {
        print_u64(value as u64);
    }
}

fn print_f32_scaled(value: f32, scale: f32) {
    print_i64((value * scale) as i64);
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    print("[llm_agent] PANIC!\n");
    loop {
        yield_now();
    }
}
