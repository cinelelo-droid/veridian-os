#[allow(dead_code, unused_imports)]
#[path = "../../../../libveridian/src/types.rs"]
mod userland_types;

#[test]
fn declared_default_agent_grants_fit_the_bootstrap_pool() {
    use crate::syscall_abi::{
        AGENT_MEM_UNTYPED_SLOTS, LLM_HEAP_SIZE, LLM_WORKER_STACK_SIZE, VISION_HEAP_SIZE,
    };
    let pool_pages = AGENT_MEM_UNTYPED_SLOTS.len() * 1024;
    let llm_pages = LLM_HEAP_SIZE as usize / 4096
        + userland_types::LLM_WORKER_COUNT * LLM_WORKER_STACK_SIZE as usize / 4096;
    let vision_pages = VISION_HEAP_SIZE as usize / 4096;
    assert_eq!(llm_pages + vision_pages, 4620);
    assert_eq!(pool_pages, 73728);
    assert!(llm_pages + vision_pages <= pool_pages);
}
