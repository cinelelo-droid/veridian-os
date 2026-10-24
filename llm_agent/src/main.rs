#![no_std]
#![no_main]
// avx2/fma target_feature on x86_64-unknown-none is denied by nightlies
// since at least 2026-08-28 (rust#117938 transition: "previously accepted,
// being phased out"). This allow is the compiler's own migration mechanism
// and stays until the kernelsim avx2 path is reworked.
#![allow(x86_softfloat_sse)]

use core::panic::PanicInfo;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering, fence};
use libveridian::ipc::{OP_PROCESS, OP_REGISTER, RegisterRequest, ServiceName};
use libveridian::syscalls::{
    ipc_call, ipc_receive, print, set_affinity, signal, tcb_configure, tcb_create_named,
    tcb_start,
    thread_arg0, vspace_map_frame, wait, wait_timeout, yield_now,
};
use libveridian::types::{
    CHILD_CSPACE_LLM_WORKER_DONE_NOTIF_SLOT, CHILD_CSPACE_LLM_WORKER_START_NOTIF_BASE_SLOT,
    CHILD_CSPACE_LLM_WORKER_TCB_BASE_SLOT, CHILD_CSPACE_REGISTRY_SLOT,
    CHILD_CSPACE_SELF_ENDPOINT_SLOT, CapRights, CapType, Capability, LLM_WORKER_COUNT,
    MessageRegisters, RecvOutput,
};

extern crate alloc;

mod kv_cache_smoke;
mod microtensor;
mod microtensor_core_smoke;
mod worker_start;

const WEIGHTS_VADDR: u64 = 0x6000_0000_0000;
const SHARED_VADDR: u64 = 0x6100_0000_0000;
const FRAME_MAP_WRITE: u64 = 1;
const JOB_KIND_F32: usize = 1;
const JOB_KIND_INT4: usize = 2;
const SCALE_PER_TENSOR: usize = 0;
const SCALE_PER_GROUP: usize = 1;
const AP_CPU_MASK: u64 = 0b1110;
const SMP_SMOKE_DIM: usize = 8;

static WORKERS_STARTED: AtomicUsize = AtomicUsize::new(0);
static WORKER_READY_BITS: AtomicU64 = AtomicU64::new(0);
static WORKER_IDLE_BITS: AtomicU64 = AtomicU64::new(0);
/// Workers the master gave up on during start-up; they park for good
/// (`worker_start::worker_must_park`). Published before WORKERS_STARTED
/// and before any job generation (Release) the workers Acquire-load.
static WORKER_ABANDONED_BITS: AtomicU64 = AtomicU64::new(0);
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
static JOB_DONE_BITS: AtomicU64 = AtomicU64::new(0);

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    print("[llm_agent] Booting...\n");

    // ADR-0005: the loader pre-provisions this heap (zeroed, RW) from the
    // system manager's dedicated untypeds — no anon-mapping concession.
    let heap_size = libveridian::types::LLM_HEAP_SIZE;
    let heap_start = libveridian::types::AGENT_HEAP_BASE;
    libveridian::allocator::init_heap(heap_start as usize, heap_size as usize);
    print("[llm_agent] Heap initialized (pre-provisioned)!\n");

    // LANE-09 heap-OOM evidence (opt-in, feature `lane09-heap-oom-probe`):
    // first work after heap-init — the arena is live, and the run stays
    // inside the QEMU marker window (the smoke/bench suite alone burns
    // >120s under TCG). (a) `try_reserve` on an oversize request is the
    // typed-refusal shape — the allocator declines and `Err` comes back,
    // no panic; (b) an infallible `vec!` past the arena size reaches
    // `#[alloc_error_handler]`, which prints the `[MM] heap alloc error
    // size=.. align=..` marker over SYS_PRINT and THEN panics — the task
    // panic banner follows; the task dies here (registry/console init on
    // other threads is unaffected).
    #[cfg(feature = "lane09-heap-oom-probe")]
    {
        print("[LANE09] heap-oom: begin\n");
        let mut probe: alloc::vec::Vec<u8> = alloc::vec::Vec::new();
        let refused = probe
            .try_reserve_exact(libveridian::types::LLM_HEAP_SIZE as usize + 1)
            .is_err();
        print("[LANE09] heap-oom: try_reserve refused=");
        print(if refused { "yes\n" } else { "no\n" });
        print("[LANE09] heap-oom: forcing infallible alloc past arena size (expect [MM] heap alloc error + PANIC)\n");
        let _bomb: alloc::vec::Vec<u8> =
            alloc::vec![0xABu8; libveridian::types::LLM_HEAP_SIZE as usize + 1];
        print("[LANE09] heap-oom: UNREACHABLE — oversize alloc succeeded\n");
        core::hint::black_box(&_bomb);
    }

    let workers = init_smp_workers();
    print("[llm_agent] SMP workers online: ");
    print_u64(workers as u64);
    print("\n");

    // Register the endpoint BEFORE the (long) smoke/validation sequence:
    // once the name resolves, consumers simply block in ipc_call on this
    // endpoint until we finish bring-up and ipc_receive — instead of
    // hot-polling OP_LOOKUP for the whole bench window. vision_agent's
    // unthrottled lookup loop previously flooded the registry with
    // ~1-4.6k missed lookups per boot, and each miss prints two console
    // lines; that storm starved the interactive shell's own prints and
    // timed out 3/5 scripted boots (lane06 determinism evidence,
    // kernel/logs/lane06/determinism/baseline-7263d26).
    register_with_naming_server();

    kv_cache_smoke::run_kv_cache_smoke();
    microtensor_core_smoke::run_microtensor_core_smoke();
    run_microtensor_validation();

    wait_for_vision_agent();

    print("[llm_agent] Zero-Copy IPC Transaction complete. Idling...\n");


    loop {
        yield_now();
    }
}

fn run_microtensor_validation() {
    print("[llm_agent] Initializing MicroTensor validation...\n");

    let shape = alloc::vec![16, 16];
    let mapped_ptr = WEIGHTS_VADDR as *const u8;
    print("[llm_agent] Extracting Zero-Copy Weights from 0x6000_0000_0000...\n");
    let weight_tensor = microtensor::Tensor::from_safetensors_ptr(mapped_ptr, shape.clone());

    let mut local_tensor = microtensor::Tensor::zeros(shape.clone());
    for val in local_tensor.as_mut_slice().iter_mut() {
        *val = 0.5;
    }

    print("[llm_agent] f32 matmul start\n");
    let start = microtensor::rdtsc();
    let (result, backend) = weight_tensor.matmul_auto_with_backend(&local_tensor);
    let cycles = microtensor::rdtsc().wrapping_sub(start);
    print("[llm_agent] f32 matmul done\n");
    log_backend_result("f32", backend.as_str(), cycles, &result);

    let scalar = weight_tensor.matmul_scalar(&local_tensor);
    if tensors_close(&result, &scalar, 0.00001) && close_to(result.as_slice()[0], 8.0, 0.00001) {
        print("[llm_agent] f32 validation OK\n");
    } else {
        print("[llm_agent] f32 validation FAILED\n");
    }

    let elems = 16 * 16;
    let int4_bytes = alloc::vec![0x11u8; (elems + 1) / 2];
    let qweights = microtensor::QuantizedTensor::from_int4_parts(
        shape.clone(),
        int4_bytes.as_slice(),
        microtensor::QuantScale::PerTensor(1.0),
        0,
    );
    print("[llm_agent] int4 matmul start\n");
    let start = microtensor::rdtsc();
    let (int4_result, int4_backend) = local_tensor.matmul_int4_auto_with_backend(&qweights);
    let cycles = microtensor::rdtsc().wrapping_sub(start);
    print("[llm_agent] int4 matmul done\n");
    log_backend_result("int4", int4_backend.as_str(), cycles, &int4_result);
    if close_to(int4_result.as_slice()[0], 8.0, 0.00001) {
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
    let smp_qweights = microtensor::QuantizedTensor::from_int4_parts(
        smp_shape,
        smp_int4_bytes.as_slice(),
        microtensor::QuantScale::PerTensor(1.0),
        0,
    );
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
        // LANE-09 naming: workers all carry "llm-worker" — the tid in
        // the same kernel line distinguishes them.
        let tid = tcb_create_named(tcb_slot, (worker + 1) as u64, b"llm-worker");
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

        if !wait_worker_ready(worker) {
            // Fail closed: the worker may still come up later; it must
            // never run a job (see worker_start::worker_must_park).
            WORKER_ABANDONED_BITS.fetch_or(1u64 << worker, Ordering::Release);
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

/// Block until worker `worker` reports ready (see `worker_start`): the
/// worker sets its READY bit, then signals the worker notification with
/// `ready_signal_bit(worker)`. The master sleeps in bounded
/// `wait_timeout` slices; the give-up bound is kernel-timer time
/// (`START_WAIT_SLICES * START_WAIT_SLICE_US`), not a count of master
/// yields, so it does not shrink when TCG is oversubscribed.
fn wait_worker_ready(worker: usize) -> bool {
    use worker_start::{classify_wait, StartBudget, WaitReturn, START_WAIT_SLICE_US};
    let ready_bit = 1u64 << worker;
    let mut budget = StartBudget::new();
    loop {
        if WORKER_READY_BITS.load(Ordering::Acquire) & ready_bit != 0 {
            return true;
        }
        let ret = classify_wait(wait_timeout(
            CHILD_CSPACE_LLM_WORKER_DONE_NOTIF_SLOT,
            START_WAIT_SLICE_US,
        ));
        if ret == WaitReturn::Refused {
            yield_now();
        }
        if !budget.charge(ret) {
            return WORKER_READY_BITS.load(Ordering::Acquire) & ready_bit != 0;
        }
    }
}

/// Park an abandoned / uncounted worker for good: block on its own start
/// notification, which the master never signals for it again.
fn park_worker(start_notif: u64) -> ! {
    loop {
        let _ = wait(start_notif);
    }
}

extern "C" fn microtensor_worker_entry() -> ! {
    let raw_idx = thread_arg0() as usize;
    let worker_idx = raw_idx.saturating_sub(1);
    let worker_bit = 1u64 << worker_idx;
    print("[llm_worker] started\n");
    let start_notif = CHILD_CSPACE_LLM_WORKER_START_NOTIF_BASE_SLOT + worker_idx as u64;
    WORKER_IDLE_BITS.fetch_or(worker_bit, Ordering::Release);
    WORKER_READY_BITS.fetch_or(worker_bit, Ordering::Release);
    // Wake the master blocked in `wait_worker_ready` (high-half bit, never
    // confused with this worker's per-job done bit).
    let _ = signal(
        CHILD_CSPACE_LLM_WORKER_DONE_NOTIF_SLOT,
        worker_start::ready_signal_bit(worker_idx),
    );
    let _ = wait(start_notif);
    if WORKER_ABANDONED_BITS.load(Ordering::Acquire) & worker_bit != 0 {
        park_worker(start_notif);
    }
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
        // A worker the master gave up on in init_smp_workers (readiness
        // wait timed out, so it is not counted in JOB_ACTIVE_WORKERS) can
        // still get here. Its row_range(m, idx + 1, active + 1) lies past
        // the end of A/C and would write out of bounds into the heap
        // (soak f3d545985: SMP INT4 checksum corrupted + llm_agent PANIC).
        // It parks for good instead of running (or yield-spinning on) jobs.
        if worker_start::worker_must_park(
            worker_idx,
            WORKER_ABANDONED_BITS.load(Ordering::Acquire),
            JOB_ACTIVE_WORKERS.load(Ordering::Acquire),
        ) {
            WORKER_IDLE_BITS.fetch_and(!worker_bit, Ordering::Release);
            park_worker(start_notif);
        }
        print("[llm_worker] job\n");
        process_worker_job(worker_idx);
        JOB_DONE_BITS.fetch_or(1u64 << worker_idx, Ordering::Release);
        print("[llm_worker] done\n");
        let signal_result = signal(CHILD_CSPACE_LLM_WORKER_DONE_NOTIF_SLOT, 1u64 << worker_idx);
        if signal_result == u64::MAX {
            print("[llm_worker] done signal failed\n");
        }
    }
}

fn process_worker_job(worker_idx: usize) {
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
            let q_len = JOB_Q_BYTES_LEN.load(Ordering::Relaxed);
            let rows = row_end - row_start;
            let a = core::slice::from_raw_parts(a_ptr.add(row_start * k), rows * k);
            let c = core::slice::from_raw_parts_mut(c_ptr.add(row_start * n), rows * n);
            let bytes = core::slice::from_raw_parts(q_ptr, q_len);
            let qweights = build_quantized_job(bytes, k, n);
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

    wait_for_worker_idle(active);
    JOB_A_PTR.store(a.as_slice().as_ptr() as usize, Ordering::Relaxed);
    JOB_B_PTR.store(b.as_slice().as_ptr() as usize, Ordering::Relaxed);
    JOB_C_PTR.store(
        result.as_mut_slice().as_mut_ptr() as usize,
        Ordering::Relaxed,
    );
    publish_job_common(JOB_KIND_F32, active, m, k, n);

    let start = microtensor::rdtsc();
    signal_workers(active);
    let backend = process_master_f32(a, b, result, active, m, k, n);
    wait_for_workers(active);
    let cycles = microtensor::rdtsc().wrapping_sub(start);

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

    wait_for_worker_idle(active);
    JOB_A_PTR.store(a.as_slice().as_ptr() as usize, Ordering::Relaxed);
    JOB_C_PTR.store(
        result.as_mut_slice().as_mut_ptr() as usize,
        Ordering::Relaxed,
    );
    JOB_Q_BYTES_PTR.store(b.bytes.as_ptr() as usize, Ordering::Relaxed);
    JOB_Q_BYTES_LEN.store(b.bytes.len(), Ordering::Relaxed);
    publish_quant_scale(b);
    publish_job_common(JOB_KIND_INT4, active, m, k, n);

    let start = microtensor::rdtsc();
    signal_workers(active);
    let backend = process_master_int4(a, b, result, active, m, k, n);
    wait_for_workers(active);
    let cycles = microtensor::rdtsc().wrapping_sub(start);

    let used_avx = backend == microtensor::MatmulBackend::Int4Avx2
        || JOB_AVX_COUNT.load(Ordering::Acquire) != 0;
    Some((if used_avx { "smp_avx2" } else { "smp_scalar" }, cycles))
}

fn publish_job_common(kind: usize, active: usize, m: usize, k: usize, n: usize) {
    JOB_AVX_COUNT.store(0, Ordering::Relaxed);
    JOB_ACTIVE_WORKERS.store(active, Ordering::Relaxed);
    JOB_M.store(m, Ordering::Relaxed);
    JOB_K.store(k, Ordering::Relaxed);
    JOB_N.store(n, Ordering::Relaxed);
    JOB_KIND.store(kind, Ordering::Relaxed);
    JOB_DONE_BITS.store(0, Ordering::Relaxed);
    let next = JOB_GENERATION.load(Ordering::Relaxed).wrapping_add(1);
    JOB_GENERATION.store(next, Ordering::Release);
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
) -> microtensor::QuantizedTensor<'a> {
    let zero_point = JOB_ZERO_POINT.load(Ordering::Relaxed) as u16 as i16 as i8;
    let scales = if JOB_SCALE_KIND.load(Ordering::Relaxed) == SCALE_PER_TENSOR {
        microtensor::QuantScale::PerTensor(f32::from_bits(
            JOB_SCALE_BITS.load(Ordering::Relaxed) as u32
        ))
    } else {
        let ptr = JOB_SCALE_PTR.load(Ordering::Relaxed) as *const f32;
        let len = JOB_SCALE_LEN.load(Ordering::Relaxed);
        let scales = unsafe { core::slice::from_raw_parts(ptr, len) };
        microtensor::QuantScale::PerGroup {
            group_size: JOB_GROUP_SIZE.load(Ordering::Relaxed),
            scales,
        }
    };
    microtensor::QuantizedTensor::from_int4_parts(alloc::vec![k, n], bytes, scales, zero_point)
}

fn signal_workers(active: usize) {
    for worker in 0..active {
        let _ = signal(
            CHILD_CSPACE_LLM_WORKER_START_NOTIF_BASE_SLOT + worker as u64,
            1,
        );
    }
}

fn wait_for_worker_idle(active: usize) {
    let target = (1u64 << active) - 1;
    for _ in 0..100_000 {
        if WORKER_IDLE_BITS.load(Ordering::Acquire) & target == target {
            return;
        }
        yield_now();
    }
    print("[llm_agent] worker idle timeout bits=");
    print_u64(WORKER_IDLE_BITS.load(Ordering::Acquire) & target);
    print("\n");
}

fn wait_for_workers(active: usize) {
    let target = (1u64 << active) - 1;
    for spin in 0..2_000_000 {
        let observed = JOB_DONE_BITS.load(Ordering::Acquire);
        if observed & target == target {
            print("[llm_agent] worker done bits=");
            print_u64(observed & target);
            print("\n");
            fence(Ordering::Acquire);
            return;
        }
        if spin & 0x3f == 0 {
            core::hint::spin_loop();
        }
    }
    for _ in 0..10_000 {
        let observed = JOB_DONE_BITS.load(Ordering::Acquire);
        if observed & target == target {
            print("[llm_agent] worker done bits=");
            print_u64(observed & target);
            print("\n");
            fence(Ordering::Acquire);
            return;
        }
        yield_now();
    }
    if JOB_DONE_BITS.load(Ordering::Acquire) & target != target {
        print("[llm_agent] worker done timeout bits=");
        print_u64(JOB_DONE_BITS.load(Ordering::Acquire) & target);
        print("\n");
    }
    fence(Ordering::Acquire);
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
    reg_msg.info.length = 5;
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

fn wait_for_vision_agent() {
    let mut recv_out = RecvOutput::new();
    ipc_receive(CHILD_CSPACE_SELF_ENDPOINT_SLOT, &mut recv_out);

    if recv_out.words[0] == OP_PROCESS && recv_out.extra_caps_count > 0 {
        let frame_cptr = recv_out.cap_slots[0];
        let map_res = vspace_map_frame(frame_cptr, SHARED_VADDR, FRAME_MAP_WRITE);
        if map_res != u64::MAX {
            let shared_mem = unsafe { core::slice::from_raw_parts(SHARED_VADDR as *const u8, 32) };
            let len = shared_mem.iter().position(|&c| c == 0).unwrap_or(32);
            if let Ok(msg_str) = core::str::from_utf8(&shared_mem[..len]) {
                print("[llm_agent] Recebido: ");
                print(msg_str);
                print("\n");
            } else {
                print("[llm_agent] Received invalid UTF-8!\n");
            }
        } else {
            print("[llm_agent] Failed to map received frame!\n");
        }
    } else {
        print("[llm_agent] Received unexpected message!\n");
    }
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
