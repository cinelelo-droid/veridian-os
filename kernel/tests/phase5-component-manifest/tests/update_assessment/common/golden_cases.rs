#![allow(dead_code)]
//! Shared CM-6C golden case definitions as a language-neutral semantic
//! descriptor. Both the Rust generator/golden test and the independent Python
//! reference consume the same semantics.

use super::dynamic::OwnedParts;
use crate::component_manifest_types::{
    AcceleratorClass, Architecture, ByteCount, CapabilityRequest, ComponentId, ComputeAccess,
    ComputeCapabilityRequest, DependencyId, DeviceAccess, DeviceCapabilityRequest, DeviceClass,
    ExecutionBackend, FilesystemAccess, FilesystemCapabilityRequest, FilesystemScope,
    LinuxGuestExecutable, MilliCores, NativeSymbol, NetworkCapabilityRequest, NetworkOperation,
    NetworkProtocol, NetworkScope, OptionalLimit, ServiceCapabilityRequest, ServiceId,
    ServiceOperation, SourceEntrypoint,
};

#[derive(Clone, Debug)]
pub struct SemVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    pub prerelease: Option<String>,
}

/// A capability request as a token list, e.g.
/// `["filesystem","component-data","read-only"]`.
pub type SemCapability = Vec<String>;

#[derive(Clone, Debug)]
pub struct SemManifest {
    pub id: String,
    pub version: SemVersion,
    pub display: Option<String>,
    pub architecture: String,
    pub backend: String,
    pub entrypoint_kind: String,
    pub entrypoint_target: String,
    pub memory: Option<u64>,
    pub cpu: Option<u32>,
    pub storage: Option<u64>,
    pub provided: Vec<String>,
    /// (kind, id) with kind in {"service","component"}.
    pub required: Vec<(String, String)>,
    pub capabilities: Vec<SemCapability>,
}

pub fn base_sem(id: &str) -> SemManifest {
    SemManifest {
        id: id.to_string(),
        version: SemVersion {
            major: 1,
            minor: 0,
            patch: 0,
            prerelease: None,
        },
        display: None,
        architecture: "x86_64".to_string(),
        backend: "native".to_string(),
        entrypoint_kind: "native_symbol".to_string(),
        entrypoint_target: "cm6c_entry".to_string(),
        memory: None,
        cpu: None,
        storage: None,
        provided: Vec::new(),
        required: Vec::new(),
        capabilities: Vec::new(),
    }
}

pub struct GoldenCase {
    pub name: &'static str,
    pub before: SemManifest,
    pub after: SemManifest,
}

fn cap(tokens: &[&str]) -> SemCapability {
    tokens.iter().map(|s| s.to_string()).collect()
}

/// Build the 32 golden cases.
pub fn golden_cases() -> Vec<GoldenCase> {
    let id = "org.example.cm6c.golden";
    let mut cases: Vec<GoldenCase> = Vec::new();

    // 1. identical minimal
    cases.push(GoldenCase {
        name: "01_identical_minimal",
        before: base_sem(id),
        after: base_sem(id),
    });

    // 2. patch forward
    let b = base_sem(id);
    let mut a = base_sem(id);
    a.version.patch = 1;
    cases.push(GoldenCase {
        name: "02_patch_forward",
        before: b,
        after: a,
    });

    // 3. version backward
    let mut b = base_sem(id);
    b.version.major = 2;
    let mut a = base_sem(id);
    a.version.major = 1;
    cases.push(GoldenCase {
        name: "03_version_backward",
        before: b,
        after: a,
    });

    // 4. prerelease progression
    let mut b = base_sem(id);
    b.version.prerelease = Some("alpha.1".to_string());
    let mut a = base_sem(id);
    a.version.prerelease = Some("beta.1".to_string());
    cases.push(GoldenCase {
        name: "04_prerelease_progression",
        before: b,
        after: a,
    });

    // 5. prerelease to release
    let mut b = base_sem(id);
    b.version.prerelease = Some("rc.2".to_string());
    let a = base_sem(id);
    cases.push(GoldenCase {
        name: "05_prerelease_to_release",
        before: b,
        after: a,
    });

    // 6. display-only ASCII
    let b = base_sem(id);
    let mut a = base_sem(id);
    a.display = Some("Hello Display".to_string());
    cases.push(GoldenCase {
        name: "06_display_only_ascii",
        before: b,
        after: a,
    });

    // 7. display-only UTF-8
    let b = base_sem(id);
    let mut a = base_sem(id);
    a.display = Some("Exibição — componente ✓".to_string());
    cases.push(GoldenCase {
        name: "07_display_only_utf8",
        before: b,
        after: a,
    });

    // 8. same-version content drift (display changed, version equal)
    let b = base_sem(id);
    let mut a = base_sem(id);
    a.display = Some("Drifted".to_string());
    cases.push(GoldenCase {
        name: "08_same_version_content_drift",
        before: b,
        after: a,
    });

    // 9. architecture change
    let b = base_sem(id);
    let mut a = base_sem(id);
    a.architecture = "aarch64".to_string();
    cases.push(GoldenCase {
        name: "09_architecture_change",
        before: b,
        after: a,
    });

    // 10. backend + entrypoint
    let b = base_sem(id);
    let mut a = base_sem(id);
    a.backend = "linux_guest".to_string();
    a.entrypoint_kind = "linux_executable".to_string();
    a.entrypoint_target = "/opt/app/bin/run".to_string();
    cases.push(GoldenCase {
        name: "10_backend_and_entrypoint",
        before: b,
        after: a,
    });

    // 11. memory introduced
    let b = base_sem(id);
    let mut a = base_sem(id);
    a.memory = Some(1_048_576);
    cases.push(GoldenCase {
        name: "11_memory_introduced",
        before: b,
        after: a,
    });

    // 12. memory removed
    let mut b = base_sem(id);
    b.memory = Some(1_048_576);
    let a = base_sem(id);
    cases.push(GoldenCase {
        name: "12_memory_removed",
        before: b,
        after: a,
    });

    // 13. memory increased
    let mut b = base_sem(id);
    b.memory = Some(1_000);
    let mut a = base_sem(id);
    a.memory = Some(2_000);
    cases.push(GoldenCase {
        name: "13_memory_increased",
        before: b,
        after: a,
    });

    // 14. CPU decreased
    let mut b = base_sem(id);
    b.cpu = Some(2_000);
    let mut a = base_sem(id);
    a.cpu = Some(1_000);
    cases.push(GoldenCase {
        name: "14_cpu_decreased",
        before: b,
        after: a,
    });

    // 15. storage changed
    let mut b = base_sem(id);
    b.storage = Some(4_096);
    let mut a = base_sem(id);
    a.storage = Some(8_192);
    cases.push(GoldenCase {
        name: "15_storage_changed",
        before: b,
        after: a,
    });

    // 16. provided add
    let b = base_sem(id);
    let mut a = base_sem(id);
    a.provided = vec!["org.example.cm6c.svc.added".to_string()];
    cases.push(GoldenCase {
        name: "16_provided_add",
        before: b,
        after: a,
    });

    // 17. provided remove
    let mut b = base_sem(id);
    b.provided = vec!["org.example.cm6c.svc.gone".to_string()];
    let a = base_sem(id);
    cases.push(GoldenCase {
        name: "17_provided_remove",
        before: b,
        after: a,
    });

    // 18. provided maximum disjoint (16 -> 16)
    let mut b = base_sem(id);
    let mut a = base_sem(id);
    b.provided = (0..16)
        .map(|i| format!("org.example.cm6c.prov.a{i}"))
        .collect();
    a.provided = (0..16)
        .map(|i| format!("org.example.cm6c.prov.b{i}"))
        .collect();
    cases.push(GoldenCase {
        name: "18_provided_maximum_disjoint",
        before: b,
        after: a,
    });

    // 19. required Service add
    let b = base_sem(id);
    let mut a = base_sem(id);
    a.required = vec![(
        "service".to_string(),
        "org.example.cm6c.dep.svc".to_string(),
    )];
    cases.push(GoldenCase {
        name: "19_required_service_add",
        before: b,
        after: a,
    });

    // 20. required Component remove
    let mut b = base_sem(id);
    b.required = vec![(
        "component".to_string(),
        "org.example.cm6c.dep.comp".to_string(),
    )];
    let a = base_sem(id);
    cases.push(GoldenCase {
        name: "20_required_component_remove",
        before: b,
        after: a,
    });

    // 21. same-text dependency kind substitution
    let mut b = base_sem(id);
    b.required = vec![(
        "service".to_string(),
        "org.example.cm6c.same.text".to_string(),
    )];
    let mut a = base_sem(id);
    a.required = vec![(
        "component".to_string(),
        "org.example.cm6c.same.text".to_string(),
    )];
    cases.push(GoldenCase {
        name: "21_same_text_dependency_kind_substitution",
        before: b,
        after: a,
    });

    // 22. required maximum disjoint (32 -> 32, mixed kinds)
    let mut b = base_sem(id);
    let mut a = base_sem(id);
    b.required = (0..32)
        .map(|i| {
            if i < 16 {
                ("service".to_string(), format!("org.example.cm6c.req.a{i}"))
            } else {
                (
                    "component".to_string(),
                    format!("org.example.cm6c.req.a{i}"),
                )
            }
        })
        .collect();
    a.required = (0..32)
        .map(|i| {
            if i < 16 {
                ("service".to_string(), format!("org.example.cm6c.req.b{i}"))
            } else {
                (
                    "component".to_string(),
                    format!("org.example.cm6c.req.b{i}"),
                )
            }
        })
        .collect();
    cases.push(GoldenCase {
        name: "22_required_maximum_disjoint",
        before: b,
        after: a,
    });

    // 23. filesystem qualifier
    let b = base_sem(id);
    let mut a = base_sem(id);
    a.capabilities = vec![cap(&["filesystem", "component-data", "read-write"])];
    cases.push(GoldenCase {
        name: "23_filesystem_qualifier",
        before: b,
        after: a,
    });

    // 24. network qualifier
    let b = base_sem(id);
    let mut a = base_sem(id);
    a.capabilities = vec![cap(&["network", "internet", "tcp", "connect"])];
    cases.push(GoldenCase {
        name: "24_network_qualifier",
        before: b,
        after: a,
    });

    // 25. device qualifier
    let b = base_sem(id);
    let mut a = base_sem(id);
    a.capabilities = vec![cap(&["device", "camera", "exclusive"])];
    cases.push(GoldenCase {
        name: "25_device_qualifier",
        before: b,
        after: a,
    });

    // 26. service qualifier (with matching required service dependency)
    let b = base_sem(id);
    let mut a = base_sem(id);
    a.required = vec![(
        "service".to_string(),
        "org.example.cm6c.cap.svc".to_string(),
    )];
    a.capabilities = vec![cap(&["service", "org.example.cm6c.cap.svc", "subscribe"])];
    cases.push(GoldenCase {
        name: "26_service_qualifier",
        before: b,
        after: a,
    });

    // 27. compute qualifier
    let b = base_sem(id);
    let mut a = base_sem(id);
    a.capabilities = vec![cap(&["compute", "npu", "exclusive"])];
    cases.push(GoldenCase {
        name: "27_compute_qualifier",
        before: b,
        after: a,
    });

    // 28. capability maximum disjoint (32 -> 32 service capabilities)
    let mut b = base_sem(id);
    let mut a = base_sem(id);
    b.required = (0..32)
        .map(|i| {
            (
                "service".to_string(),
                format!("org.example.cm6c.maxcap.a{i}"),
            )
        })
        .collect();
    a.required = (0..32)
        .map(|i| {
            (
                "service".to_string(),
                format!("org.example.cm6c.maxcap.b{i}"),
            )
        })
        .collect();
    b.capabilities = (0..32)
        .map(|i| {
            cap(&[
                "service",
                &format!("org.example.cm6c.maxcap.a{i}"),
                "invoke",
            ])
        })
        .collect();
    a.capabilities = (0..32)
        .map(|i| {
            cap(&[
                "service",
                &format!("org.example.cm6c.maxcap.b{i}"),
                "invoke",
            ])
        })
        .collect();
    cases.push(GoldenCase {
        name: "28_capability_maximum_disjoint",
        before: b,
        after: a,
    });

    // 29. all 11 change kinds (backend changed)
    let mut b = base_sem(id);
    let mut a = base_sem(id);
    a.version.major = 2;
    a.display = Some("All Kinds".to_string());
    a.architecture = "aarch64".to_string();
    a.backend = "linux_guest".to_string();
    a.entrypoint_kind = "linux_executable".to_string();
    a.entrypoint_target = "/opt/all/kinds".to_string();
    b.memory = Some(1_000);
    a.memory = Some(2_000);
    b.cpu = Some(2_000);
    a.cpu = Some(1_000);
    b.storage = Some(4_096);
    a.storage = Some(8_192);
    b.provided = vec!["org.example.cm6c.allk.p0".to_string()];
    a.provided = vec!["org.example.cm6c.allk.p1".to_string()];
    b.required = vec![(
        "service".to_string(),
        "org.example.cm6c.allk.r0".to_string(),
    )];
    a.required = vec![(
        "service".to_string(),
        "org.example.cm6c.allk.r1".to_string(),
    )];
    b.capabilities = vec![cap(&["filesystem", "temporary", "read-only"])];
    a.capabilities = vec![cap(&["filesystem", "shared-data", "read-only"])];
    cases.push(GoldenCase {
        name: "29_all_11_change_kinds",
        before: b,
        after: a,
    });

    // 30. source-equivalent empty assessment (identical canonical content)
    cases.push(GoldenCase {
        name: "30_source_equivalent_empty_assessment",
        before: base_sem(id),
        after: base_sem(id),
    });

    // 31. maximum-length assessment (21,953 bytes)
    let mid = super::id_128("maxcomp", 0);
    let mut b = base_sem(&mid);
    let mut a = base_sem(&mid);
    b.version = SemVersion {
        major: 1,
        minor: 0,
        patch: 0,
        prerelease: Some(super::prerelease_32("before", 0)),
    };
    a.version = SemVersion {
        major: 2,
        minor: 0,
        patch: 0,
        prerelease: Some(super::prerelease_32("after", 0)),
    };
    b.display = Some(super::display_96("before", 0));
    a.display = Some(super::display_96("after", 0));
    a.architecture = "aarch64".to_string();
    b.backend = "linux_guest".to_string();
    a.backend = "linux_guest".to_string();
    b.entrypoint_kind = "linux_executable".to_string();
    a.entrypoint_kind = "linux_executable".to_string();
    b.entrypoint_target = super::linux_path_192("before", 0);
    a.entrypoint_target = super::linux_path_192("after", 0);
    b.memory = Some(1_000);
    a.memory = Some(2_000);
    b.cpu = Some(100);
    a.cpu = Some(200);
    b.storage = Some(5_000);
    a.storage = Some(6_000);
    b.provided = (0..16).map(|i| super::id_128("prova", i)).collect();
    a.provided = (0..16).map(|i| super::id_128("provb", i)).collect();
    b.required = (0..32)
        .map(|i| ("service".to_string(), super::id_128("reqa", i)))
        .collect();
    a.required = (0..32)
        .map(|i| ("service".to_string(), super::id_128("reqb", i)))
        .collect();
    b.capabilities = (0..32)
        .map(|i| cap(&["service", &super::id_128("reqa", i), "invoke"]))
        .collect();
    a.capabilities = (0..32)
        .map(|i| cap(&["service", &super::id_128("reqb", i), "invoke"]))
        .collect();
    cases.push(GoldenCase {
        name: "31_maximum_length_assessment",
        before: b,
        after: a,
    });

    // 32. long IDs, prereleases, display and entrypoints
    let lid = super::id_128("longcase", 7);
    let mut b = base_sem(&lid);
    let mut a = base_sem(&lid);
    b.version = SemVersion {
        major: 3,
        minor: 1,
        patch: 4,
        prerelease: Some(super::prerelease_32("longb", 7)),
    };
    a.version = SemVersion {
        major: 3,
        minor: 2,
        patch: 4,
        prerelease: Some(super::prerelease_32("longa", 7)),
    };
    b.display = Some(super::display_96("longb", 7));
    a.display = Some(super::display_96("longa", 7));
    b.backend = "linux_guest".to_string();
    a.backend = "linux_guest".to_string();
    b.entrypoint_kind = "linux_executable".to_string();
    a.entrypoint_kind = "linux_executable".to_string();
    b.entrypoint_target = super::linux_path_192("longb", 7);
    a.entrypoint_target = super::linux_path_192("longa", 7);
    b.provided = (0..4).map(|i| super::id_128("longprov", i)).collect();
    a.provided = (0..4).map(|i| super::id_128("longprov", i + 4)).collect();
    cases.push(GoldenCase {
        name: "32_long_ids_prereleases_display_entrypoints",
        before: b,
        after: a,
    });

    assert_eq!(cases.len(), 32);
    cases
}

// ---- Conversion to typed OwnedParts (Rust side) ----

fn arch_from(s: &str) -> Architecture {
    match s {
        "x86_64" => Architecture::X86_64,
        "aarch64" => Architecture::Aarch64,
        "architecture_independent" => Architecture::ArchitectureIndependent,
        _ => panic!("bad arch {s}"),
    }
}

fn cap_from(tokens: &[String]) -> CapabilityRequest {
    match tokens[0].as_str() {
        "filesystem" => CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
            match tokens[1].as_str() {
                "component-data" => FilesystemScope::ComponentData,
                "component-cache" => FilesystemScope::ComponentCache,
                "temporary" => FilesystemScope::Temporary,
                "shared-data" => FilesystemScope::SharedData,
                _ => panic!("bad fs scope"),
            },
            match tokens[2].as_str() {
                "read-only" => FilesystemAccess::ReadOnly,
                "read-write" => FilesystemAccess::ReadWrite,
                _ => panic!("bad fs access"),
            },
        )),
        "network" => CapabilityRequest::Network(NetworkCapabilityRequest::new(
            match tokens[1].as_str() {
                "loopback" => NetworkScope::Loopback,
                "local-network" => NetworkScope::LocalNetwork,
                "internet" => NetworkScope::Internet,
                _ => panic!("bad net scope"),
            },
            match tokens[2].as_str() {
                "tcp" => NetworkProtocol::Tcp,
                "udp" => NetworkProtocol::Udp,
                _ => panic!("bad net protocol"),
            },
            match tokens[3].as_str() {
                "connect" => NetworkOperation::Connect,
                "listen" => NetworkOperation::Listen,
                _ => panic!("bad net operation"),
            },
        )),
        "device" => CapabilityRequest::Device(DeviceCapabilityRequest::new(
            match tokens[1].as_str() {
                "display" => DeviceClass::Display,
                "human-input" => DeviceClass::HumanInput,
                "audio-input" => DeviceClass::AudioInput,
                "audio-output" => DeviceClass::AudioOutput,
                "camera" => DeviceClass::Camera,
                "removable-storage" => DeviceClass::RemovableStorage,
                _ => panic!("bad device class"),
            },
            match tokens[2].as_str() {
                "shared" => DeviceAccess::Shared,
                "exclusive" => DeviceAccess::Exclusive,
                _ => panic!("bad device access"),
            },
        )),
        "service" => CapabilityRequest::Service(ServiceCapabilityRequest::new(
            ServiceId::new(&tokens[1]).unwrap(),
            match tokens[2].as_str() {
                "invoke" => ServiceOperation::Invoke,
                "subscribe" => ServiceOperation::Subscribe,
                _ => panic!("bad service operation"),
            },
        )),
        "compute" => CapabilityRequest::Compute(ComputeCapabilityRequest::new(
            match tokens[1].as_str() {
                "gpu" => AcceleratorClass::Gpu,
                "npu" => AcceleratorClass::Npu,
                "dsp" => AcceleratorClass::Dsp,
                _ => panic!("bad accelerator"),
            },
            match tokens[2].as_str() {
                "shared" => ComputeAccess::Shared,
                "exclusive" => ComputeAccess::Exclusive,
                _ => panic!("bad compute access"),
            },
        )),
        _ => panic!("bad capability class"),
    }
}

pub fn sem_to_owned(sem: &SemManifest) -> OwnedParts {
    let mut parts = OwnedParts {
        id: sem.id.clone(),
        version: (
            sem.version.major,
            sem.version.minor,
            sem.version.patch,
            sem.version.prerelease.clone(),
        ),
        display: sem.display.clone(),
        architecture: arch_from(&sem.architecture),
        backend: match sem.backend.as_str() {
            "native" => ExecutionBackend::Native,
            "linux_guest" => ExecutionBackend::LinuxGuest,
            _ => panic!("bad backend"),
        },
        entrypoint: match sem.entrypoint_kind.as_str() {
            "native_symbol" => {
                SourceEntrypoint::Native(NativeSymbol::new(&sem.entrypoint_target).unwrap())
            }
            "linux_executable" => {
                SourceEntrypoint::Linux(LinuxGuestExecutable::new(&sem.entrypoint_target).unwrap())
            }
            _ => panic!("bad entrypoint kind"),
        },
        memory: match sem.memory {
            None => OptionalLimit::Unspecified,
            Some(v) => OptionalLimit::Limited(ByteCount::new(v).unwrap()),
        },
        cpu: match sem.cpu {
            None => OptionalLimit::Unspecified,
            Some(v) => OptionalLimit::Limited(MilliCores::new(v).unwrap()),
        },
        storage: match sem.storage {
            None => OptionalLimit::Unspecified,
            Some(v) => OptionalLimit::Limited(ByteCount::new(v).unwrap()),
        },
        provided: sem
            .provided
            .iter()
            .map(|s| ServiceId::new(s).unwrap())
            .collect(),
        required: sem
            .required
            .iter()
            .map(|(kind, id)| match kind.as_str() {
                "service" => DependencyId::from_service(ServiceId::new(id).unwrap()),
                "component" => DependencyId::from_component(ComponentId::new(id).unwrap()),
                _ => panic!("bad dependency kind"),
            })
            .collect(),
        capabilities: sem.capabilities.iter().map(|c| cap_from(c)).collect(),
    };
    let _ = &mut parts;
    parts
}

// ---- JSON serialization of the descriptor (manual, no serde) ----

fn json_escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn json_str_array(items: &[String]) -> String {
    let inner: Vec<String> = items
        .iter()
        .map(|s| format!("\"{}\"", json_escape(s)))
        .collect();
    format!("[{}]", inner.join(", "))
}

pub fn sem_manifest_to_json(sem: &SemManifest) -> String {
    let mut s = String::new();
    s.push_str("{\n");
    s.push_str(&format!(
        "      \"component_id\": \"{}\",\n",
        json_escape(&sem.id)
    ));
    s.push_str(&format!(
        "      \"component_version\": [{}, {}, {}, {}],\n",
        sem.version.major,
        sem.version.minor,
        sem.version.patch,
        match &sem.version.prerelease {
            Some(p) => format!("\"{}\"", json_escape(p)),
            None => "null".to_string(),
        }
    ));
    s.push_str(&format!(
        "      \"display_name\": {},\n",
        match &sem.display {
            Some(d) => format!("\"{}\"", json_escape(d)),
            None => "null".to_string(),
        }
    ));
    s.push_str(&format!(
        "      \"architecture\": \"{}\",\n",
        sem.architecture
    ));
    s.push_str(&format!(
        "      \"execution_backend\": \"{}\",\n",
        sem.backend
    ));
    s.push_str(&format!(
        "      \"entrypoint_kind\": \"{}\",\n",
        sem.entrypoint_kind
    ));
    s.push_str(&format!(
        "      \"entrypoint_target\": \"{}\",\n",
        json_escape(&sem.entrypoint_target)
    ));
    s.push_str(&format!(
        "      \"memory\": {},\n",
        match sem.memory {
            Some(v) => v.to_string(),
            None => "null".to_string(),
        }
    ));
    s.push_str(&format!(
        "      \"cpu\": {},\n",
        match sem.cpu {
            Some(v) => v.to_string(),
            None => "null".to_string(),
        }
    ));
    s.push_str(&format!(
        "      \"storage\": {},\n",
        match sem.storage {
            Some(v) => v.to_string(),
            None => "null".to_string(),
        }
    ));
    s.push_str(&format!(
        "      \"provided\": {},\n",
        json_str_array(&sem.provided)
    ));
    let required: Vec<String> = sem
        .required
        .iter()
        .map(|(kind, id)| format!("[\"{}\", \"{}\"]", kind, json_escape(id)))
        .collect();
    s.push_str(&format!("      \"required\": [{}],\n", required.join(", ")));
    let capabilities: Vec<String> = sem.capabilities.iter().map(|c| json_str_array(c)).collect();
    s.push_str(&format!(
        "      \"capabilities\": [{}]\n",
        capabilities.join(", ")
    ));
    s.push_str("    }");
    s
}
