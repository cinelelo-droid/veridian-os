//! Lane 6 Wave-47: SYS_RETYPE Lane-7 review pins (N7/N9/N12-N14/
//! N17/N19 + construction-site census). Predicate/helper rows live
//! as unit tests in cap/space.rs; these pins cover what unit tests
//! cannot: every UntypedMemory construction site in kernel/src is
//! classified, refusal precedes watermark carve, provenance is an
//! object property derivation cannot forge, slot 20 is restricted
//! to Mmio|Reserved with the kind logged, and the inverted error
//! string is gone.

use crate::source_pins;
use std::collections::BTreeMap;
use std::path::Path;

fn walk_rs(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("kernel/src readable") {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            walk_rs(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn wave47_untyped_construction_site_census() {
    let root = source_pins::repo_root();
    let mut files = Vec::new();
    walk_rs(&root.join("kernel/src"), &mut files);
    let mut census: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for path in files {
        let bytes = std::fs::read(&path).expect("source readable");
        let src = String::from_utf8_lossy(&bytes);
        let ram = src.matches("UntypedMemory::new(").count();
        let device = src.matches("UntypedMemory::new_device(").count();
        if ram + device > 0 {
            let rel = path
                .strip_prefix(&root)
                .expect("under repo root")
                .to_string_lossy()
                .replace('\\', "/");
            census.insert(rel, (ram, device));
        }
    }
    // Classified sites: space.rs RAM = bootstrap + frame +
    // agent-memory PMM allocations; device = slot20 + fallback +
    // framebuffer. cap/mod.rs and cap/untyped.rs are test fixtures.
    // A new site anywhere fails here until classified.
    let expected: BTreeMap<String, (usize, usize)> = [
        ("kernel/src/cap/mod.rs".to_string(), (1, 0)),
        ("kernel/src/cap/space.rs".to_string(), (3, 3)),
        ("kernel/src/cap/untyped.rs".to_string(), (2, 0)),
    ]
    .into_iter()
    .collect();
    assert_eq!(census, expected, "unclassified UntypedMemory site");
}

#[test]
fn wave47_retype_refusal_atomicity_and_provenance_shape() {
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    // N17: classification refusal precedes the watermark carve, so
    // a refused retype cannot advance the watermark or publish.
    let gate = space
        .find("retype_classification_refusal(source_is_device, object_type, in_usable)")
        .expect("classification gate present");
    let carve = space
        .find("untyped.retype(object_type, object_size_bits, count)")
        .expect("watermark carve present");
    assert!(gate < carve, "refusal must precede watermark advance");
    // Slot 20 restricted + kind logged + delta named.
    assert!(space.contains("slot20_region_eligible(region.kind)"));
    assert!(space.contains("kind={1:?}"));
    assert!(space.contains("phys 0x0 to phys 0x800000"));
    // Inverted error string flipped everywhere in production.
    assert!(!space.contains("Non-RAM/Reserved memory can only be retyped"));
    assert!(space.contains("normal kernel objects can only be retyped from RAM memory"));
    assert!(space.contains("IoMem can only be retyped from non-RAM memory"));

    // N19: provenance is a private object field with no setter;
    // derivation (copy/mint) goes through Capability::mint, which
    // preserves object_ref for non-IoPort/Interrupt types, so a
    // derived device-untyped cap still names the device object.
    let untyped = source_pins::read_anchor("kernel/src/cap/untyped.rs");
    assert!(untyped.contains("    device: bool,"));
    assert!(!untyped.contains("pub fn set_device"));
    assert!(!untyped.contains("pub(crate) fn set_device"));
    let capability = source_pins::read_anchor("kernel/src/cap/capability.rs");
    assert!(capability.contains("let mut object_ref = self.object_ref;"));
    assert!(space.contains("source_cap\n            .mint(source_cap.rights, source_cap.badge)"));
    assert!(space.contains(".mint(new_rights, badge)"));

    // N9: reclaim runs inside mm::init, called from kernel main
    // before any root cspace (hence any RAM untyped) can exist.
    let main = source_pins::read_anchor("kernel/src/main.rs");
    assert!(main.contains("mm::init(boot_info);"));
    let mm = source_pins::read_anchor("kernel/src/mm/mod.rs");
    assert!(mm.contains("pmm.reclaim_bootloader_regions(&boot_info.memory_map"));
}
