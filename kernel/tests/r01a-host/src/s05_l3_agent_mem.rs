//! s05-l3: carved agent-memory pool vs declared mem_grant budget.

#[cfg(test)]
mod tests {
    use crate::syscall_abi::{
        AGENT_MEM_POOL_BYTES, AGENT_MEM_SLOT_BYTES, AGENT_MEM_UNTYPED_SLOTS,
        ASSISTANT_WEIGHT_BYTES,
    };

    fn grant_bytes_fit_carved_pool(grant_bytes: u64, carved_slots: usize) -> bool {
        let carved_bytes = carved_slots as u64 * AGENT_MEM_SLOT_BYTES;
        grant_bytes <= carved_bytes && grant_bytes <= AGENT_MEM_POOL_BYTES
    }

    fn grant_huge_mint_plan(grant_bytes: u64) -> (u64, u64) {
        const HUGE_BYTES: u64 = 512 * 4096;
        let pages = grant_bytes / 4096;
        let mut p = 0u64;
        let mut objects = 0u64;
        while p < pages {
            if p * 4096 % HUGE_BYTES == 0 && pages - p >= 512 {
                objects += 1;
                p += 512;
            } else {
                objects += 1;
                p += 1;
            }
        }
        (pages, objects)
    }

    #[test]
    fn carved_pool_bound_matches_alpha_tcg_capture() {
        assert!(!grant_bytes_fit_carved_pool(
            ASSISTANT_WEIGHT_BYTES,
            15
        ));
        assert!(grant_bytes_fit_carved_pool(
            15 * AGENT_MEM_SLOT_BYTES,
            15
        ));
    }

    #[test]
    fn full_carve_admits_assistant_profile() {
        assert!(grant_bytes_fit_carved_pool(
            ASSISTANT_WEIGHT_BYTES,
            AGENT_MEM_UNTYPED_SLOTS.len(),
        ));
        assert_eq!(AGENT_MEM_POOL_BYTES, 72 * AGENT_MEM_SLOT_BYTES);
    }

    #[test]
    fn huge_mint_plan_for_assistant_is_affordable() {
        let (pages, objects) = grant_huge_mint_plan(ASSISTANT_WEIGHT_BYTES);
        assert_eq!(pages, 96 * 1024 * 1024 / 4096);
        assert_eq!(objects, 48, "96 MiB @ 2 MiB objects — G8 ruling");
    }

    /// Loader wiring: carved census + fail-closed band check against it.
    #[test]
    fn loader_pins_carved_pool_gate() {
        let loader = crate::source_pins::read_anchor("init/src/loader.rs");
        let flat: String = loader.chars().filter(|c| !c.is_whitespace()).collect();
        for token in [
            "agent_mem_carved_slots()",
            "grant_bytes_fit_carved_pool(",
            "exceedcarvedagent-mempoolbytes=",
            "carved_slots=",
            "AGENT_MEM_PROBE_SLOT:u64=497",
        ] {
            assert!(flat.contains(token), "loader missing {token}");
        }
    }
}