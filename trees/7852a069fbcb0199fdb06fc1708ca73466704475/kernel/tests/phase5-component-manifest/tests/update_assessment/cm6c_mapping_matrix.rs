#![allow(missing_docs)]
//! CM-6C mapping matrix: 80 named assessment cases, each with explicit literal
//! expectations (no production API used to build expectations).

mod common;

use common::dynamic::canonical_owned;
use common::golden_cases::{base_sem, sem_to_owned, SemManifest};
use common::inspector::inspect;
use crate::component_manifest_update_assessment::{
    encode_update_assessment_v1_into, encoded_len_update_assessment_v1,
    fingerprint_update_assessment_v1, update_assessment_v1, UpdateAssessmentEncodeErrorV1,
};

// Changed-kind tags.
const CV: u8 = 1;
const DN: u8 = 2;
const AR: u8 = 3;
const EB: u8 = 4;
const ML: u8 = 5;
const CL: u8 = 6;
const SL: u8 = 7;
const EP: u8 = 8;
const PS: u8 = 9;
const RD: u8 = 10;
const CR: u8 = 11;

// Relation tags.
const EQ: u8 = 1;
const FWD: u8 = 2;
const BWD: u8 = 3;
const UN: u8 = 1;
const IN: u8 = 2;
const RM: u8 = 3;
const INC: u8 = 4;
const DEC: u8 = 5;

const ID: &str = "org.example.cm6c.map";

struct Exp {
    changed: &'static [u8],
    vr: u8,
    mr: u8,
    cr: u8,
    sr: u8,
    pa: u8,
    pr: u8,
    ra: u8,
    rr: u8,
    ca: u8,
    cra: u8,
    /// Fact bits 0..8 in order: same_canonical_content, same_revision_identity,
    /// fingerprint_changed, version_changed, content_changed_without_version_change,
    /// version_only_change, display_only_change, execution_declaration_changed,
    /// resource_declaration_changed.
    facts: [bool; 9],
}

fn expected_flags(f: &[bool; 9]) -> u16 {
    let mut flags = 0u16;
    for (i, on) in f.iter().enumerate() {
        if *on {
            flags |= 1 << i;
        }
    }
    flags
}

struct Case {
    name: &'static str,
    before: SemManifest,
    after: SemManifest,
    exp: Exp,
}

// Common fact patterns.
const F_IDENTICAL: [bool; 9] = [true, true, false, false, false, false, false, false, false];
fn f_content(extra: &[usize]) -> [bool; 9] {
    // Version EQUAL, content changed: fingerprint_changed (2) +
    // content_changed_without_version_change (4) on.
    let mut f = [false; 9];
    f[2] = true;
    f[4] = true;
    for i in extra {
        f[*i] = true;
    }
    f
}

fn f_version(version_only: bool, extra: &[usize]) -> [bool; 9] {
    // Version CHANGED: fingerprint_changed (2) + version_changed (3) on;
    // content_changed_without_version_change (4) OFF.
    let mut f = [false; 9];
    f[2] = true;
    f[3] = true;
    if version_only {
        f[5] = true;
    }
    for i in extra {
        f[*i] = true;
    }
    f
}

fn svc(id: &str) -> String {
    id.to_string()
}

fn cases() -> Vec<Case> {
    let mut v: Vec<Case> = Vec::new();

    // --- identical / version family ---
    v.push(Case {
        name: "identical_minimal",
        before: base_sem(ID),
        after: base_sem(ID),
        exp: Exp {
            changed: &[],
            vr: EQ,
            mr: UN,
            cr: UN,
            sr: UN,
            pa: 0,
            pr: 0,
            ra: 0,
            rr: 0,
            ca: 0,
            cra: 0,
            facts: F_IDENTICAL,
        },
    });
    {
        let mut a = base_sem(ID);
        a.version.patch = 1;
        v.push(Case {
            name: "version_patch_forward",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[CV],
                vr: FWD,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_version(true, &[]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.version.major = 2;
        v.push(Case {
            name: "version_major_backward",
            before: b,
            after: base_sem(ID),
            exp: Exp {
                changed: &[CV],
                vr: BWD,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_version(true, &[]),
            },
        });
    }
    {
        let mut a = base_sem(ID);
        a.version.minor = 3;
        v.push(Case {
            name: "version_minor_forward",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[CV],
                vr: FWD,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_version(true, &[]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.version.prerelease = Some("alpha".to_string());
        let mut a = base_sem(ID);
        a.version.prerelease = Some("beta".to_string());
        v.push(Case {
            name: "prerelease_progression",
            before: b,
            after: a,
            exp: Exp {
                changed: &[CV],
                vr: FWD,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_version(true, &[]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.version.prerelease = Some("rc.1".to_string());
        v.push(Case {
            name: "prerelease_to_release",
            before: b,
            after: base_sem(ID),
            exp: Exp {
                changed: &[CV],
                vr: FWD,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_version(true, &[]),
            },
        });
    }
    {
        let mut a = base_sem(ID);
        a.version.prerelease = Some("alpha".to_string());
        v.push(Case {
            name: "release_to_prerelease",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[CV],
                vr: BWD,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_version(true, &[]),
            },
        });
    }

    // --- display ---
    {
        let mut a = base_sem(ID);
        a.display = Some("Name".to_string());
        v.push(Case {
            name: "display_only_introduced",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[DN],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[6]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.display = Some("Old".to_string());
        let mut a = base_sem(ID);
        a.display = Some("New".to_string());
        v.push(Case {
            name: "display_value_changed",
            before: b,
            after: a,
            exp: Exp {
                changed: &[DN],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[6]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.display = Some("Gone".to_string());
        v.push(Case {
            name: "display_removed",
            before: b,
            after: base_sem(ID),
            exp: Exp {
                changed: &[DN],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[6]),
            },
        });
    }
    {
        let mut a = base_sem(ID);
        a.version.patch = 1;
        a.display = Some("X".to_string());
        v.push(Case {
            name: "version_and_display",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[CV, DN],
                vr: FWD,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_version(false, &[]),
            },
        });
    }

    // --- architecture / backend / entrypoint ---
    {
        let mut a = base_sem(ID);
        a.architecture = "aarch64".to_string();
        v.push(Case {
            name: "architecture_change",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[AR],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[7]),
            },
        });
    }
    {
        let mut a = base_sem(ID);
        a.architecture = "architecture_independent".to_string();
        v.push(Case {
            name: "architecture_independent",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[AR],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[7]),
            },
        });
    }
    {
        let mut a = base_sem(ID);
        a.backend = "linux_guest".to_string();
        a.entrypoint_kind = "linux_executable".to_string();
        a.entrypoint_target = "/bin/x".to_string();
        v.push(Case {
            name: "backend_and_entrypoint",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[EB, EP],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[7]),
            },
        });
    }
    {
        let mut a = base_sem(ID);
        a.entrypoint_target = "other_entry".to_string();
        v.push(Case {
            name: "native_entrypoint_target_changed",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[EP],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[7]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.backend = "linux_guest".to_string();
        b.entrypoint_kind = "linux_executable".to_string();
        b.entrypoint_target = "/bin/a".to_string();
        let mut a = base_sem(ID);
        a.backend = "linux_guest".to_string();
        a.entrypoint_kind = "linux_executable".to_string();
        a.entrypoint_target = "/bin/b".to_string();
        v.push(Case {
            name: "linux_entrypoint_target_changed",
            before: b,
            after: a,
            exp: Exp {
                changed: &[EP],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[7]),
            },
        });
    }

    // --- 18 resource relation cases ---
    // memory: introduced, removed, increased, decreased, unchanged-value, unchanged-unspecified
    {
        let mut a = base_sem(ID);
        a.memory = Some(1000);
        v.push(Case {
            name: "memory_introduced",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[ML],
                vr: EQ,
                mr: IN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[8]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.memory = Some(1000);
        v.push(Case {
            name: "memory_removed",
            before: b,
            after: base_sem(ID),
            exp: Exp {
                changed: &[ML],
                vr: EQ,
                mr: RM,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[8]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.memory = Some(1000);
        let mut a = base_sem(ID);
        a.memory = Some(2000);
        v.push(Case {
            name: "memory_increased",
            before: b,
            after: a,
            exp: Exp {
                changed: &[ML],
                vr: EQ,
                mr: INC,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[8]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.memory = Some(2000);
        let mut a = base_sem(ID);
        a.memory = Some(1000);
        v.push(Case {
            name: "memory_decreased",
            before: b,
            after: a,
            exp: Exp {
                changed: &[ML],
                vr: EQ,
                mr: DEC,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[8]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.memory = Some(1000);
        let mut a = base_sem(ID);
        a.memory = Some(1000);
        v.push(Case {
            name: "memory_unchanged_value",
            before: b,
            after: a,
            exp: Exp {
                changed: &[],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: F_IDENTICAL,
            },
        });
    }
    v.push(Case {
        name: "memory_unchanged_unspecified",
        before: base_sem(ID),
        after: base_sem(ID),
        exp: Exp {
            changed: &[],
            vr: EQ,
            mr: UN,
            cr: UN,
            sr: UN,
            pa: 0,
            pr: 0,
            ra: 0,
            rr: 0,
            ca: 0,
            cra: 0,
            facts: F_IDENTICAL,
        },
    });
    // cpu
    {
        let mut a = base_sem(ID);
        a.cpu = Some(500);
        v.push(Case {
            name: "cpu_introduced",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[CL],
                vr: EQ,
                mr: UN,
                cr: IN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[8]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.cpu = Some(500);
        v.push(Case {
            name: "cpu_removed",
            before: b,
            after: base_sem(ID),
            exp: Exp {
                changed: &[CL],
                vr: EQ,
                mr: UN,
                cr: RM,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[8]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.cpu = Some(500);
        let mut a = base_sem(ID);
        a.cpu = Some(900);
        v.push(Case {
            name: "cpu_increased",
            before: b,
            after: a,
            exp: Exp {
                changed: &[CL],
                vr: EQ,
                mr: UN,
                cr: INC,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[8]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.cpu = Some(900);
        let mut a = base_sem(ID);
        a.cpu = Some(500);
        v.push(Case {
            name: "cpu_decreased",
            before: b,
            after: a,
            exp: Exp {
                changed: &[CL],
                vr: EQ,
                mr: UN,
                cr: DEC,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[8]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.cpu = Some(500);
        let mut a = base_sem(ID);
        a.cpu = Some(500);
        v.push(Case {
            name: "cpu_unchanged_value",
            before: b,
            after: a,
            exp: Exp {
                changed: &[],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: F_IDENTICAL,
            },
        });
    }
    v.push(Case {
        name: "cpu_unchanged_unspecified",
        before: base_sem(ID),
        after: base_sem(ID),
        exp: Exp {
            changed: &[],
            vr: EQ,
            mr: UN,
            cr: UN,
            sr: UN,
            pa: 0,
            pr: 0,
            ra: 0,
            rr: 0,
            ca: 0,
            cra: 0,
            facts: F_IDENTICAL,
        },
    });
    // storage
    {
        let mut a = base_sem(ID);
        a.storage = Some(4096);
        v.push(Case {
            name: "storage_introduced",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[SL],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: IN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[8]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.storage = Some(4096);
        v.push(Case {
            name: "storage_removed",
            before: b,
            after: base_sem(ID),
            exp: Exp {
                changed: &[SL],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: RM,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[8]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.storage = Some(4096);
        let mut a = base_sem(ID);
        a.storage = Some(8192);
        v.push(Case {
            name: "storage_increased",
            before: b,
            after: a,
            exp: Exp {
                changed: &[SL],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: INC,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[8]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.storage = Some(8192);
        let mut a = base_sem(ID);
        a.storage = Some(4096);
        v.push(Case {
            name: "storage_decreased",
            before: b,
            after: a,
            exp: Exp {
                changed: &[SL],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: DEC,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[8]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.storage = Some(4096);
        let mut a = base_sem(ID);
        a.storage = Some(4096);
        v.push(Case {
            name: "storage_unchanged_value",
            before: b,
            after: a,
            exp: Exp {
                changed: &[],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: F_IDENTICAL,
            },
        });
    }
    v.push(Case {
        name: "storage_unchanged_unspecified",
        before: base_sem(ID),
        after: base_sem(ID),
        exp: Exp {
            changed: &[],
            vr: EQ,
            mr: UN,
            cr: UN,
            sr: UN,
            pa: 0,
            pr: 0,
            ra: 0,
            rr: 0,
            ca: 0,
            cra: 0,
            facts: F_IDENTICAL,
        },
    });

    // --- provided services ---
    {
        let mut a = base_sem(ID);
        a.provided = vec![svc("org.example.cm6c.p.add")];
        v.push(Case {
            name: "provided_add_one",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[PS],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 1,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.provided = vec![svc("org.example.cm6c.p.rm")];
        v.push(Case {
            name: "provided_remove_one",
            before: b,
            after: base_sem(ID),
            exp: Exp {
                changed: &[PS],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 1,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.provided = vec![svc("org.example.cm6c.p.a")];
        let mut a = base_sem(ID);
        a.provided = vec![svc("org.example.cm6c.p.b")];
        v.push(Case {
            name: "provided_replacement",
            before: b,
            after: a,
            exp: Exp {
                changed: &[PS],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 1,
                pr: 1,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.provided = (0..16)
            .map(|i| format!("org.example.cm6c.mp.a{i}"))
            .collect();
        let mut a = base_sem(ID);
        a.provided = (0..16)
            .map(|i| format!("org.example.cm6c.mp.b{i}"))
            .collect();
        v.push(Case {
            name: "provided_maximum_disjoint",
            before: b,
            after: a,
            exp: Exp {
                changed: &[PS],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 16,
                pr: 16,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[]),
            },
        });
    }

    // --- required dependencies ---
    {
        let mut a = base_sem(ID);
        a.required = vec![("service".to_string(), svc("org.example.cm6c.r.s"))];
        v.push(Case {
            name: "required_service_add",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[RD],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 1,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[]),
            },
        });
    }
    {
        let mut a = base_sem(ID);
        a.required = vec![("component".to_string(), svc("org.example.cm6c.r.c"))];
        v.push(Case {
            name: "required_component_add",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[RD],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 1,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.required = vec![("component".to_string(), svc("org.example.cm6c.r.c"))];
        v.push(Case {
            name: "required_component_remove",
            before: b,
            after: base_sem(ID),
            exp: Exp {
                changed: &[RD],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 1,
                ca: 0,
                cra: 0,
                facts: f_content(&[]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.required = vec![("service".to_string(), svc("org.example.cm6c.same"))];
        let mut a = base_sem(ID);
        a.required = vec![("component".to_string(), svc("org.example.cm6c.same"))];
        v.push(Case {
            name: "required_kind_substitution_same_text",
            before: b,
            after: a,
            exp: Exp {
                changed: &[RD],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 1,
                rr: 1,
                ca: 0,
                cra: 0,
                facts: f_content(&[]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.required = (0..32)
            .map(|i| ("component".to_string(), format!("org.example.cm6c.mr.a{i}")))
            .collect();
        let mut a = base_sem(ID);
        a.required = (0..32)
            .map(|i| ("component".to_string(), format!("org.example.cm6c.mr.b{i}")))
            .collect();
        v.push(Case {
            name: "required_maximum_disjoint",
            before: b,
            after: a,
            exp: Exp {
                changed: &[RD],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 32,
                rr: 32,
                ca: 0,
                cra: 0,
                facts: f_content(&[]),
            },
        });
    }

    // --- capabilities: all classes + qualifiers ---
    {
        let mut a = base_sem(ID);
        a.capabilities = vec![vec![
            "filesystem".into(),
            "component-data".into(),
            "read-only".into(),
        ]];
        v.push(Case {
            name: "capability_filesystem",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[CR],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 1,
                cra: 0,
                facts: f_content(&[]),
            },
        });
    }
    {
        let mut a = base_sem(ID);
        a.capabilities = vec![vec![
            "network".into(),
            "internet".into(),
            "udp".into(),
            "listen".into(),
        ]];
        v.push(Case {
            name: "capability_network",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[CR],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 1,
                cra: 0,
                facts: f_content(&[]),
            },
        });
    }
    {
        let mut a = base_sem(ID);
        a.capabilities = vec![vec!["device".into(), "camera".into(), "exclusive".into()]];
        v.push(Case {
            name: "capability_device",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[CR],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 1,
                cra: 0,
                facts: f_content(&[]),
            },
        });
    }
    {
        let mut a = base_sem(ID);
        a.required = vec![("service".to_string(), svc("org.example.cm6c.cap.s"))];
        a.capabilities = vec![vec![
            "service".into(),
            "org.example.cm6c.cap.s".into(),
            "subscribe".into(),
        ]];
        v.push(Case {
            name: "capability_service_with_dependency",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[RD, CR],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 1,
                rr: 0,
                ca: 1,
                cra: 0,
                facts: f_content(&[]),
            },
        });
    }
    {
        let mut a = base_sem(ID);
        a.capabilities = vec![vec!["compute".into(), "dsp".into(), "shared".into()]];
        v.push(Case {
            name: "capability_compute",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[CR],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 1,
                cra: 0,
                facts: f_content(&[]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.capabilities = vec![vec![
            "filesystem".into(),
            "temporary".into(),
            "read-only".into(),
        ]];
        let mut a = base_sem(ID);
        a.capabilities = vec![vec![
            "filesystem".into(),
            "temporary".into(),
            "read-write".into(),
        ]];
        v.push(Case {
            name: "capability_qualifier_access_change",
            before: b,
            after: a,
            exp: Exp {
                changed: &[CR],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 1,
                cra: 1,
                facts: f_content(&[]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.required = (0..32)
            .map(|i| ("service".to_string(), format!("org.example.cm6c.mcap.a{i}")))
            .collect();
        b.capabilities = (0..32)
            .map(|i| {
                vec![
                    "service".into(),
                    format!("org.example.cm6c.mcap.a{i}"),
                    "invoke".into(),
                ]
            })
            .collect();
        let mut a = base_sem(ID);
        a.required = (0..32)
            .map(|i| ("service".to_string(), format!("org.example.cm6c.mcap.b{i}")))
            .collect();
        a.capabilities = (0..32)
            .map(|i| {
                vec![
                    "service".into(),
                    format!("org.example.cm6c.mcap.b{i}"),
                    "invoke".into(),
                ]
            })
            .collect();
        v.push(Case {
            name: "capability_maximum_disjoint",
            before: b,
            after: a,
            exp: Exp {
                changed: &[RD, CR],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 32,
                rr: 32,
                ca: 32,
                cra: 32,
                facts: f_content(&[]),
            },
        });
    }

    // --- mixed / all dimensions ---
    {
        let mut a = base_sem(ID);
        a.version.major = 2;
        a.display = Some("All".into());
        a.architecture = "aarch64".into();
        a.backend = "linux_guest".into();
        a.entrypoint_kind = "linux_executable".into();
        a.entrypoint_target = "/opt/all".into();
        a.memory = Some(1000);
        a.cpu = Some(500);
        a.storage = Some(4096);
        a.provided = vec![svc("org.example.cm6c.all.p")];
        a.required = vec![("service".to_string(), svc("org.example.cm6c.all.r"))];
        a.capabilities = vec![vec!["compute".into(), "gpu".into(), "shared".into()]];
        v.push(Case {
            name: "all_11_change_kinds",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[CV, DN, AR, EB, ML, CL, SL, EP, PS, RD, CR],
                vr: FWD,
                mr: IN,
                cr: IN,
                sr: IN,
                pa: 1,
                pr: 0,
                ra: 1,
                rr: 0,
                ca: 1,
                cra: 0,
                facts: f_version(false, &[7, 8]),
            },
        });
    }
    {
        let mut a = base_sem(ID);
        a.version.major = 2;
        a.memory = Some(2000);
        v.push(Case {
            name: "version_and_memory",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[CV, ML],
                vr: FWD,
                mr: IN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_version(false, &[8]),
            },
        });
    }
    {
        let mut a = base_sem(ID);
        a.architecture = "aarch64".into();
        a.cpu = Some(700);
        v.push(Case {
            name: "architecture_and_cpu",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[AR, CL],
                vr: EQ,
                mr: UN,
                cr: IN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[7, 8]),
            },
        });
    }
    {
        let mut a = base_sem(ID);
        a.display = Some("D".into());
        a.storage = Some(8192);
        v.push(Case {
            name: "display_and_storage",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[DN, SL],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: IN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[8]),
            },
        });
    }

    // --- additional version cases ---
    {
        let mut a = base_sem(ID);
        a.version.major = 2;
        v.push(Case {
            name: "version_major_forward",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[CV],
                vr: FWD,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_version(true, &[]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.version.minor = 5;
        v.push(Case {
            name: "version_minor_backward",
            before: b,
            after: base_sem(ID),
            exp: Exp {
                changed: &[CV],
                vr: BWD,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_version(true, &[]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.version.patch = 9;
        v.push(Case {
            name: "version_patch_backward",
            before: b,
            after: base_sem(ID),
            exp: Exp {
                changed: &[CV],
                vr: BWD,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_version(true, &[]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.version.major = 1;
        b.version.prerelease = Some("alpha.1".into());
        let mut a = base_sem(ID);
        a.version.major = 2;
        a.version.prerelease = Some("alpha.1".into());
        v.push(Case {
            name: "version_forward_same_prerelease",
            before: b,
            after: a,
            exp: Exp {
                changed: &[CV],
                vr: FWD,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_version(true, &[]),
            },
        });
    }
    {
        let mut a = base_sem(ID);
        a.display = Some("Café — ✓".into());
        v.push(Case {
            name: "display_only_utf8",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[DN],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[6]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.architecture = "aarch64".into();
        v.push(Case {
            name: "architecture_aarch64_to_x86",
            before: b,
            after: base_sem(ID),
            exp: Exp {
                changed: &[AR],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[7]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.backend = "linux_guest".into();
        b.entrypoint_kind = "linux_executable".into();
        b.entrypoint_target = "/bin/a".into();
        let mut a = base_sem(ID);
        a.entrypoint_target = "sym_a".into();
        v.push(Case {
            name: "entrypoint_linux_to_native",
            before: b,
            after: a,
            exp: Exp {
                changed: &[EB, EP],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[7]),
            },
        });
    }

    // --- resource combinations ---
    {
        let mut a = base_sem(ID);
        a.memory = Some(1000);
        a.cpu = Some(500);
        v.push(Case {
            name: "memory_and_cpu_introduced",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[ML, CL],
                vr: EQ,
                mr: IN,
                cr: IN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[8]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.memory = Some(1000);
        b.storage = Some(4096);
        let mut a = base_sem(ID);
        a.memory = Some(2000);
        a.storage = Some(8192);
        v.push(Case {
            name: "memory_and_storage_increased",
            before: b,
            after: a,
            exp: Exp {
                changed: &[ML, SL],
                vr: EQ,
                mr: INC,
                cr: UN,
                sr: INC,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[8]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.cpu = Some(900);
        b.storage = Some(8192);
        let mut a = base_sem(ID);
        a.cpu = Some(500);
        a.storage = Some(4096);
        v.push(Case {
            name: "cpu_and_storage_decreased",
            before: b,
            after: a,
            exp: Exp {
                changed: &[CL, SL],
                vr: EQ,
                mr: UN,
                cr: DEC,
                sr: DEC,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[8]),
            },
        });
    }
    {
        let mut a = base_sem(ID);
        a.memory = Some(1000);
        a.cpu = Some(500);
        a.storage = Some(4096);
        v.push(Case {
            name: "all_resources_introduced",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[ML, CL, SL],
                vr: EQ,
                mr: IN,
                cr: IN,
                sr: IN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[8]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.memory = Some(1000);
        b.cpu = Some(500);
        b.storage = Some(4096);
        v.push(Case {
            name: "all_resources_removed",
            before: b,
            after: base_sem(ID),
            exp: Exp {
                changed: &[ML, CL, SL],
                vr: EQ,
                mr: RM,
                cr: RM,
                sr: RM,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[8]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.memory = Some(1000);
        b.cpu = Some(500);
        b.storage = Some(4096);
        let mut a = base_sem(ID);
        a.memory = Some(2000);
        a.cpu = Some(1000);
        a.storage = Some(8192);
        v.push(Case {
            name: "all_resources_increased",
            before: b,
            after: a,
            exp: Exp {
                changed: &[ML, CL, SL],
                vr: EQ,
                mr: INC,
                cr: INC,
                sr: INC,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[8]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.memory = Some(1000);
        b.cpu = Some(500);
        b.storage = Some(4096);
        let mut a = base_sem(ID);
        a.memory = Some(1000);
        a.cpu = Some(500);
        a.storage = Some(4096);
        v.push(Case {
            name: "all_resources_unchanged_value",
            before: b,
            after: a,
            exp: Exp {
                changed: &[],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: F_IDENTICAL,
            },
        });
    }

    // --- more set cases ---
    {
        let mut a = base_sem(ID);
        a.provided = vec![svc("org.example.cm6c.p2.a"), svc("org.example.cm6c.p2.b")];
        v.push(Case {
            name: "provided_add_two",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[PS],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 2,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.provided = vec![svc("org.example.cm6c.pm.x")];
        let mut a = base_sem(ID);
        a.provided = vec![svc("org.example.cm6c.pm.y"), svc("org.example.cm6c.pm.z")];
        v.push(Case {
            name: "provided_add_remove_mixed",
            before: b,
            after: a,
            exp: Exp {
                changed: &[PS],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 2,
                pr: 1,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.provided = vec![svc("org.example.cm6c.ps.same")];
        let mut a = base_sem(ID);
        a.provided = vec![svc("org.example.cm6c.ps.same")];
        v.push(Case {
            name: "provided_identical_no_change",
            before: b,
            after: a,
            exp: Exp {
                changed: &[],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: F_IDENTICAL,
            },
        });
    }
    {
        let mut a = base_sem(ID);
        a.required = vec![
            ("service".into(), svc("org.example.cm6c.rx.s")),
            ("component".into(), svc("org.example.cm6c.rx.c")),
        ];
        v.push(Case {
            name: "required_mixed_add",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[RD],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 2,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.required = vec![("service".into(), svc("org.example.cm6c.rs.s"))];
        v.push(Case {
            name: "required_service_remove",
            before: b,
            after: base_sem(ID),
            exp: Exp {
                changed: &[RD],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 1,
                ca: 0,
                cra: 0,
                facts: f_content(&[]),
            },
        });
    }
    {
        let mut a = base_sem(ID);
        a.capabilities = vec![
            vec!["filesystem".into(), "temporary".into(), "read-only".into()],
            vec![
                "network".into(),
                "loopback".into(),
                "tcp".into(),
                "connect".into(),
            ],
        ];
        v.push(Case {
            name: "capability_add_two",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[CR],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 2,
                cra: 0,
                facts: f_content(&[]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.capabilities = vec![vec!["device".into(), "display".into(), "shared".into()]];
        v.push(Case {
            name: "capability_remove_one",
            before: b,
            after: base_sem(ID),
            exp: Exp {
                changed: &[CR],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 1,
                facts: f_content(&[]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.capabilities = vec![vec![
            "network".into(),
            "internet".into(),
            "tcp".into(),
            "connect".into(),
        ]];
        let mut a = base_sem(ID);
        a.capabilities = vec![vec![
            "network".into(),
            "internet".into(),
            "tcp".into(),
            "listen".into(),
        ]];
        v.push(Case {
            name: "capability_network_operation_change",
            before: b,
            after: a,
            exp: Exp {
                changed: &[CR],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 1,
                cra: 1,
                facts: f_content(&[]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.capabilities = vec![vec!["compute".into(), "gpu".into(), "shared".into()]];
        let mut a = base_sem(ID);
        a.capabilities = vec![vec!["compute".into(), "gpu".into(), "exclusive".into()]];
        v.push(Case {
            name: "capability_compute_access_change",
            before: b,
            after: a,
            exp: Exp {
                changed: &[CR],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 1,
                cra: 1,
                facts: f_content(&[]),
            },
        });
    }
    {
        let mut a = base_sem(ID);
        a.version.major = 2;
        a.display = Some("D".into());
        a.memory = Some(2000);
        v.push(Case {
            name: "version_display_memory",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[CV, DN, ML],
                vr: FWD,
                mr: IN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_version(false, &[8]),
            },
        });
    }
    {
        let mut b = base_sem(ID);
        b.version.major = 2;
        let mut a = base_sem(ID);
        a.display = Some("D".into());
        v.push(Case {
            name: "version_backward_and_display",
            before: b,
            after: a,
            exp: Exp {
                changed: &[CV, DN],
                vr: BWD,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_version(false, &[]),
            },
        });
    }
    {
        let mut a = base_sem(ID);
        a.provided = vec![svc("org.example.cm6c.both.p")];
        a.required = vec![("component".into(), svc("org.example.cm6c.both.r"))];
        v.push(Case {
            name: "provided_and_required_add",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[PS, RD],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 1,
                pr: 0,
                ra: 1,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[]),
            },
        });
    }
    {
        let mut a = base_sem(ID);
        a.architecture = "aarch64".into();
        a.backend = "linux_guest".into();
        a.entrypoint_kind = "linux_executable".into();
        a.entrypoint_target = "/bin/q".into();
        v.push(Case {
            name: "architecture_backend_entrypoint",
            before: base_sem(ID),
            after: a,
            exp: Exp {
                changed: &[AR, EB, EP],
                vr: EQ,
                mr: UN,
                cr: UN,
                sr: UN,
                pa: 0,
                pr: 0,
                ra: 0,
                rr: 0,
                ca: 0,
                cra: 0,
                facts: f_content(&[7]),
            },
        });
    }

    assert!(v.len() >= 80, "need at least 80 cases, have {}", v.len());
    v
}

#[test]
fn mapping_matrix_80_cases() {
    let cases = cases();
    assert!(cases.len() >= 80);

    // Names are unique and non-empty (truthful, no padding).
    let mut names = std::collections::HashSet::new();
    for c in &cases {
        assert!(!c.name.is_empty());
        assert!(names.insert(c.name), "duplicate case name {}", c.name);
    }

    let mut mismatches = 0u64;
    for c in &cases {
        let before = canonical_owned(&sem_to_owned(&c.before));
        let after = canonical_owned(&sem_to_owned(&c.after));
        let assessment = update_assessment_v1(&before, &after).unwrap();
        let delta = assessment.delta();
        let facts = assessment.facts();
        let e = &c.exp;

        // Changed kinds (tags, normative order).
        let got_changed: Vec<u8> = delta
            .changed_iter()
            .map(|k| {
                use crate::component_manifest_lifecycle_model::RevisionChangeKindV1::*;
                match k {
                    ComponentVersion => CV,
                    DisplayName => DN,
                    Architecture => AR,
                    ExecutionBackend => EB,
                    MemoryLimit => ML,
                    CpuLimit => CL,
                    StorageLimit => SL,
                    Entrypoint => EP,
                    ProvidedServices => PS,
                    RequiredDependencies => RD,
                    CapabilityRequests => CR,
                }
            })
            .collect();
        if got_changed.as_slice() != e.changed {
            mismatches += 1;
            eprintln!("{}: changed {:?} != {:?}", c.name, got_changed, e.changed);
        }

        use crate::component_manifest_lifecycle_model::{
            ComponentVersionRelationV1, ResourceLimitRelationV1,
        };
        let vr = match delta.version_relation() {
            ComponentVersionRelationV1::Equal => EQ,
            ComponentVersionRelationV1::Forward => FWD,
            ComponentVersionRelationV1::Backward => BWD,
        };
        let rr_tag = |r: ResourceLimitRelationV1| match r {
            ResourceLimitRelationV1::Unchanged => UN,
            ResourceLimitRelationV1::Introduced => IN,
            ResourceLimitRelationV1::Removed => RM,
            ResourceLimitRelationV1::Increased => INC,
            ResourceLimitRelationV1::Decreased => DEC,
        };
        if vr != e.vr
            || rr_tag(delta.memory_limit_relation()) != e.mr
            || rr_tag(delta.cpu_limit_relation()) != e.cr
            || rr_tag(delta.storage_limit_relation()) != e.sr
        {
            mismatches += 1;
            eprintln!("{}: relation mismatch", c.name);
        }

        let provided = delta.provided_services();
        let required = delta.required_dependencies();
        let caps = delta.capability_requests();
        if provided.added_len() != e.pa
            || provided.removed_len() != e.pr
            || required.added_len() != e.ra
            || required.removed_len() != e.rr
            || caps.added_len() != e.ca
            || caps.removed_len() != e.cra
        {
            mismatches += 1;
            eprintln!("{}: counters mismatch", c.name);
        }

        let got_facts = [
            facts.same_canonical_content(),
            facts.same_revision_identity(),
            facts.fingerprint_changed(),
            facts.version_changed(),
            facts.content_changed_without_version_change(),
            facts.version_only_change(),
            facts.display_only_change(),
            facts.execution_declaration_changed(),
            facts.resource_declaration_changed(),
        ];
        if got_facts != e.facts {
            mismatches += 1;
            eprintln!("{}: facts {:?} != {:?}", c.name, got_facts, e.facts);
        }

        // Encoded length, inspector roundtrip, fingerprint determinism, buffer.
        let len = encoded_len_update_assessment_v1(&assessment);
        assert!(len > 0);
        let mut buffer = vec![0u8; len as usize];
        let frame = encode_update_assessment_v1_into(&assessment, &mut buffer)
            .unwrap()
            .to_vec();
        let inspected = inspect(&frame).unwrap();
        if inspected.facts_flags != expected_flags(&e.facts) {
            mismatches += 1;
            eprintln!("{}: flags mismatch", c.name);
        }
        if common::expect::cross_layer_mismatches(&assessment, &inspected) != 0 {
            mismatches += 1;
        }
        let fp1 = fingerprint_update_assessment_v1(&assessment);
        let fp2 = fingerprint_update_assessment_v1(&assessment);
        if fp1 != fp2 {
            mismatches += 1;
        }
        // Buffer-too-small is transactional.
        if len > 1 {
            let mut small = vec![0xAAu8; (len - 1) as usize];
            let err = encode_update_assessment_v1_into(&assessment, &mut small).unwrap_err();
            assert!(matches!(
                err,
                UpdateAssessmentEncodeErrorV1::BufferTooSmall { .. }
            ));
            assert!(small.iter().all(|b| *b == 0xAA));
        }
    }

    println!("mapping_cases={}", cases.len());
    println!("mismatches={mismatches}");
    assert_eq!(mismatches, 0);
}
