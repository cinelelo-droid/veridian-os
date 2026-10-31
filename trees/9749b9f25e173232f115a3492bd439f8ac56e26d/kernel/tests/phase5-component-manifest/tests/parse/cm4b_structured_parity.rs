//! CM-4B structured/source V2 parity (>= 10 000 cases).
//!
//! Build a `SourceManifestV2` directly from parts, emit it as V2 source, parse
//! it back, and require the parsed result to equal the directly-built one
//! (including declaration order, duplicates, and dependency kinds).

mod common;

use common::{emit_v2, variant_classes};
use crate::component_manifest_parse::parse_manifest_document_default;
use crate::component_manifest_types::{
    Architecture, ComponentId, ComponentVersion, DependencyId, ExecutionBackend, ManifestVersion,
    ProvidedServiceDeclarations, RequiredDependencyDeclarations, ServiceDependencyDeclarations,
    ServiceId, SourceEntrypoint, SourceManifestV2, SourceManifestV2Parts,
};
use crate::component_manifest_types::{NativeSymbol, OptionalLimit};

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    fn range(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() % n as u64) as usize
        }
    }
}

fn svc_str(rng: &mut Rng) -> String {
    format!("org.example.svc{}", rng.range(10000))
}
fn cmp_str(rng: &mut Rng) -> String {
    format!("org.example.cmp{}", rng.range(10000))
}

fn gen_parts(rng: &mut Rng) -> (SourceManifestV2Parts, Vec<String>, Vec<String>) {
    let np = rng.range(6);
    let mut provided_ids: Vec<ServiceId> = Vec::new();
    let mut provided_src: Vec<String> = Vec::new();
    for _ in 0..np {
        let s = svc_str(rng);
        provided_src.push(format!("\"{s}\""));
        provided_ids.push(ServiceId::new(&s).unwrap());
    }
    let nr = rng.range(6);
    let mut required_ids: Vec<DependencyId> = Vec::new();
    let mut required_src: Vec<String> = Vec::new();
    for _ in 0..nr {
        if rng.range(2) == 0 {
            let s = svc_str(rng);
            required_src.push(format!("\"service:{s}\""));
            required_ids.push(DependencyId::from_service(ServiceId::new(&s).unwrap()));
        } else {
            let s = cmp_str(rng);
            required_src.push(format!("\"component:{s}\""));
            required_ids.push(DependencyId::from_component(ComponentId::new(&s).unwrap()));
        }
    }
    let parts = SourceManifestV2Parts {
        manifest_version: ManifestVersion::new(2, 0).unwrap(),
        component_id: ComponentId::new("org.example.app").unwrap(),
        display_name: None,
        component_version: ComponentVersion::new(1, 0, 0).unwrap(),
        architecture: Architecture::X86_64,
        execution_backend: ExecutionBackend::Native,
        entrypoint: SourceEntrypoint::Native(NativeSymbol::new("main").unwrap()),
        memory_limit: OptionalLimit::Unspecified,
        cpu_limit: OptionalLimit::Unspecified,
        storage_limit: OptionalLimit::Unspecified,
        service_dependencies: ServiceDependencyDeclarations::new(
            ProvidedServiceDeclarations::try_from_slice(&provided_ids).unwrap(),
            RequiredDependencyDeclarations::try_from_slice(&required_ids).unwrap(),
        ),
    };
    (parts, provided_src, required_src)
}

#[test]
fn structured_source_v2_parity_10k() {
    let mut rng = Rng::new(0xC4B0_A000_0001);
    let variants = variant_classes();
    let mut mismatches = 0u64;

    for i in 0..10_000usize {
        let (parts, provided_src, required_src) = gen_parts(&mut rng);
        let direct = SourceManifestV2::try_from_parts(parts).unwrap();

        // Emit under a rotating variant and parse back.
        let v = variants[i % variants.len()];
        let src = emit_v2(&provided_src, &required_src, &v);
        let parsed = parse_manifest_document_default(src.as_bytes())
            .unwrap_or_else(|e| panic!("case {i}: {e:?}\n{src}"));
        let parsed_v2 = parsed
            .as_v2()
            .unwrap_or_else(|| panic!("case {i}: not V2\n{src}"));

        if parsed_v2 != &direct {
            mismatches += 1;
            eprintln!("MISMATCH case {i}\n  direct={direct:?}\n  parsed={parsed_v2:?}");
        }
    }

    assert_eq!(mismatches, 0, "expected 0 mismatches, got {mismatches}");
}
