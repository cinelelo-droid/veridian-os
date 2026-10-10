//! corr-w25-syscall-boundary: production heal for the w25-audit-syscall-
//! boundary2 OPEN findings F-SB2-1 (M), F-SB2-4 (n) and F-SB2-3 (n), all
//! confined to `kernel/src/syscall/abi.rs`. F-SB2-2 stays OPEN for its own
//! corrective phase -- this lane never touched SYS_IRQ_ACK.
//!
//! Healed literals asserted here (comment-stripped production text):
//!   F-SB2-1: the reap's `same_entry` evict predicate now carries
//!     `entry.msi == bound.msi` (the class2-r3 drain comparator) AND a
//!     generational handler leg over the Option-mapped
//!     `(cdt_node, cdt_gen)` edge tuple -- `Capability` has no
//!     `PartialEq`, so a whole-capability `==` could never compile.
//!   F-SB2-4: both caller sites (`unbind_irq_lines_for_claim`,
//!     `reap_dead_bound_interrupts`) now gate `MSI_VECTORS.free` on the
//!     `release_msi_route` verdict -- `false` covers owner-mismatch AND
//!     unprogram/IEC-failure, and neither frees a vector that is not
//!     ours to recycle. Same gate as `drain_orphaned_msi_routes`.
//!   F-SB2-3: every `ORPHANED_MSI_ROUTES` doc site now names the real
//!     producer (the thread-side evict sweep); no ISR-producer claim,
//!     and the drain's verdict text names BOTH false cases.
//!

use crate::source_pins::{read_anchor, repo_root};

/// `//` line comments stripped -- prose can never satisfy a needle.
fn strip_line_comments(body: &str) -> String {
    body.lines()
        .map(|l| l.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Body of one fn: name-anchored start, brace-matched end.
fn scope_of(src: &str, marker: &str) -> String {
    let start = src
        .find(marker)
        .unwrap_or_else(|| panic!("{marker} drifted"));
    let rest = &src[start..];
    let mut depth = 0i32;
    let mut end = rest.len();
    for (i, c) in rest.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    end = i + 1;
                    break;
                }
            }
            _ => {}
        }
    }
    rest[..end].to_string()
}

/// Every `MSI_VECTORS.lock().free(...)` line inside a scope sits inside
/// a verdict-gated `if released {` block -- locate each free and check
/// its nearest enclosing `if`.
fn frees_verdict_gated(stripped_scope: &str) -> bool {
    let mut idx = 0usize;
    let mut found = false;
    while let Some(off) = stripped_scope[idx..].find("MSI_VECTORS.lock().free") {
        found = true;
        let pos = idx + off;
        // The gate is the nearest `if released {`/`if crate::iommu::
        // release_msi_route(&route) {` before the free with no `}`
        // closing it in between: walk backwards brace-counting.
        let before = &stripped_scope[..pos];
        let mut depth = 0i32;
        let mut gated = false;
        for line in before.lines().rev() {
            depth += line.matches('}').count() as i32;
            depth -= line.matches('{').count() as i32;
            let t = line.trim();
            if depth < 0 {
                if t.starts_with("if released")
                    || t.starts_with("if crate::iommu::release_msi_route")
                {
                    gated = true;
                }
                break;
            }
        }
        if !gated {
            return false;
        }
        idx = pos + 1;
    }
    found
}

#[test]
fn sb2_1_reap_predicate_carries_route_and_handler_edge() {
    let abi = read_anchor("kernel/src/syscall/abi.rs");
    let scope = scope_of(&abi, "pub fn reap_dead_bound_interrupts");
    let s = strip_line_comments(&scope);
    assert!(
        s.contains("entry.msi == bound.msi"),
        "reap same_entry lost the route comparator (F-SB2-1 regressed)"
    );
    assert!(
        s.contains("handler") && s.contains("(h.cdt_node, h.cdt_gen)"),
        "reap same_entry lost the generational handler edge tuple"
    );
    // The notification legs stay: irq + notification cdt pair are the
    // primary discriminator; msi + handler are the ABA closers.
    assert!(
        s.contains("entry.notification.cdt_node == bound.notification.cdt_node")
            && s.contains("entry.notification.cdt_gen == bound.notification.cdt_gen"),
        "reap same_entry lost the notification edge legs"
    );
}

#[test]
fn sb2_4_vector_frees_verdict_gated_both_sites() {
    let abi = read_anchor("kernel/src/syscall/abi.rs");
    for marker in [
        "fn unbind_irq_lines_for_claim",
        "pub fn reap_dead_bound_interrupts",
    ] {
        let scope = scope_of(&abi, marker);
        let s = strip_line_comments(&scope);
        assert!(
            !s.contains("let _released"),
            "{marker} still discards the release verdict (F-SB2-4 regressed)"
        );
        assert!(
            frees_verdict_gated(&s),
            "{marker} frees a vector without gating on the release verdict"
        );
    }
    // The drain's gate stays the sibling shape.
    let drain = scope_of(&abi, "pub fn drain_orphaned_msi_routes");
    let d = strip_line_comments(&drain);
    assert!(
        d.contains("if crate::iommu::release_msi_route(&route) {"),
        "drain's verdict-gated free shape drifted"
    );
}

#[test]
fn sb2_3_orphan_docs_name_real_producer_and_verdict() {
    let abi = read_anchor("kernel/src/syscall/abi.rs");
    let region = {
        let start = abi
            .find("class2-r2 (R-CLASS2-CORR-1-2): routes the dead-notification")
            .expect("orphan-queue doc header drifted");
        let end = abi
            .find("pub fn drain_orphaned_msi_routes")
            .expect("drain decl drifted");
        &abi[start..end]
    };
    for stale in [
        "ISR pushes to this queue bare",
        "the ISR sweep hands it here",
        "the ISR push stays leaf",
        "a same-CPU ISR can never spin against",
    ] {
        assert!(
            !region.contains(stale),
            "stale ISR-producer claim still in ORPHANED_MSI_ROUTES docs"
        );
    }
    assert!(
        region.contains("thread-side evict sweep"),
        "orphan-queue docs no longer name the real producer"
    );
    // The drain verdict text names BOTH false cases now.
    assert!(
        region.contains("owner tag no longer")
            && region.contains("matches")
            && region.contains("IEC-failure"),
        "drain verdict doc lost a false case"
    );
}

#[test]
fn corr_scope_confined_to_abi_and_records() {
    // The lane's own delta is measured against the merged integration
    // tip it sits on (bed02437b = 4128429c8 + records-only #845), so the
    // window names only this lane's files.
    let out = std::process::Command::new("git")
        .args([
            "diff",
            "--name-only",
            "bed02437b5272121e0bd2ccb6c01b7ca654ed47a..HEAD",
        ])
        .current_dir(repo_root())
        .output()
        .expect("git diff failed");
    let text = String::from_utf8_lossy(&out.stdout);
    let allowed = [
        "kernel/src/syscall/abi.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_syscall_boundary.rs",
        "kernel/tests/r01a-host/src/lib.rs",
        "TRACK-U-NATIVE-USERLAND.md",
        ".gitignore",
        "docs/tracku/CORR_W25_SYSCALL_BOUNDARY.md",
    ];
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let ok = allowed.contains(&line)
            || line.starts_with("kernel/logs/corr-w25-syscall-boundary/")
            || line.starts_with("kernel/logs/solo-integration/corr-syscall-boundary");
        assert!(ok, "scope escape: {line} not in the declared window");
    }
}
