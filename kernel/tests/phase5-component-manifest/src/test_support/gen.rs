//! Deterministic valid manifest generators with explicit category coverage.

use crate::test_support::emit::{emit_source_toml, EmitOptions, LineEnding, RootFieldOrder};
use crate::test_support::prng::SplitMix64;
use crate::component_manifest_types::{
    Architecture, ByteCount, ComponentId, ComponentVersion, DisplayName, ExecutionBackend,
    LinuxGuestExecutable, ManifestVersion, MilliCores, NativeSymbol, OptionalLimit,
    SourceEntrypoint, SourceManifest, SourceManifestParts,
};

/// Coverage counters for generator diversity asserts.
#[derive(Debug, Default, Clone)]
pub struct GenCoverage {
    pub native: u32,
    pub linux: u32,
    pub x86: u32,
    pub aarch64: u32,
    pub arch_indep: u32,
    pub release_ver: u32,
    pub pre_ver: u32,
    pub display_none: u32,
    pub display_ascii: u32,
    pub display_utf8: u32,
    pub mem_none: u32,
    pub mem_small: u32,
    pub mem_max: u32,
    pub cpu_none: u32,
    pub cpu_small: u32,
    pub cpu_max: u32,
    pub storage_none: u32,
    pub storage_small: u32,
    pub storage_max: u32,
    pub native_near_max: u32,
    pub linux_near_max: u32,
}

impl GenCoverage {
    pub fn observe(&mut self, p: &SourceManifestParts) {
        match &p.entrypoint {
            SourceEntrypoint::Native(s) => {
                self.native += 1;
                if s.len() as usize >= 48 {
                    self.native_near_max += 1;
                }
            }
            SourceEntrypoint::Linux(path) => {
                self.linux += 1;
                if path.len() as usize >= 128 {
                    self.linux_near_max += 1;
                }
            }
        }
        match p.architecture {
            Architecture::X86_64 => self.x86 += 1,
            Architecture::Aarch64 => self.aarch64 += 1,
            Architecture::ArchitectureIndependent => self.arch_indep += 1,
        }
        if p.component_version.is_prerelease() {
            self.pre_ver += 1;
        } else {
            self.release_ver += 1;
        }
        match &p.display_name {
            None => self.display_none += 1,
            Some(d) if d.as_bytes().iter().all(|b| b.is_ascii()) => self.display_ascii += 1,
            Some(_) => self.display_utf8 += 1,
        }
        match p.memory_limit {
            OptionalLimit::Unspecified => self.mem_none += 1,
            OptionalLimit::Limited(bc) if bc.get() == u64::MAX => self.mem_max += 1,
            OptionalLimit::Limited(_) => self.mem_small += 1,
        }
        match p.cpu_limit {
            OptionalLimit::Unspecified => self.cpu_none += 1,
            OptionalLimit::Limited(c) if c.get() == u32::MAX => self.cpu_max += 1,
            OptionalLimit::Limited(_) => self.cpu_small += 1,
        }
        match p.storage_limit {
            OptionalLimit::Unspecified => self.storage_none += 1,
            OptionalLimit::Limited(bc) if bc.get() == u64::MAX => self.storage_max += 1,
            OptionalLimit::Limited(_) => self.storage_small += 1,
        }
    }

    /// Fail if a required diversity category never appeared.
    pub fn assert_minima(&self, ctx: &str) {
        assert!(self.native > 0, "{ctx}: no native");
        assert!(self.linux > 0, "{ctx}: no linux");
        assert!(self.x86 > 0, "{ctx}: no x86");
        assert!(self.aarch64 > 0, "{ctx}: no aarch64");
        assert!(self.arch_indep > 0, "{ctx}: no arch_indep");
        assert!(self.release_ver > 0, "{ctx}: no release");
        assert!(self.pre_ver > 0, "{ctx}: no prerelease");
        assert!(self.display_none > 0, "{ctx}: no display none");
        assert!(self.display_ascii > 0, "{ctx}: no display ascii");
        assert!(self.display_utf8 > 0, "{ctx}: no display utf8");
        assert!(self.mem_none > 0, "{ctx}: no mem none");
        assert!(self.mem_small > 0, "{ctx}: no mem small");
        assert!(self.mem_max > 0, "{ctx}: no mem max");
        assert!(self.cpu_none > 0, "{ctx}: no cpu none");
        assert!(self.cpu_small > 0, "{ctx}: no cpu small");
        assert!(self.cpu_max > 0, "{ctx}: no cpu max");
        assert!(self.storage_none > 0, "{ctx}: no storage none");
        assert!(self.storage_small > 0, "{ctx}: no storage small");
        assert!(self.storage_max > 0, "{ctx}: no storage max");
        assert!(self.native_near_max > 0, "{ctx}: no native near max");
        assert!(self.linux_near_max > 0, "{ctx}: no linux near max");
    }
}

/// Generate a valid `SourceManifestParts` with explicit category cycling.
pub fn generate_valid_parts(rng: &mut SplitMix64) -> SourceManifestParts {
    let cat = rng.next_u64() as usize;
    generate_valid_parts_with_category(rng, cat)
}

/// Force category by index for coverage (0..24 cycles).
pub fn generate_valid_parts_with_category(
    rng: &mut SplitMix64,
    category: usize,
) -> SourceManifestParts {
    let cat = category % 24;
    let native = matches!(cat, 0..=11);
    let (backend, entry) = if native {
        let near = matches!(cat, 2 | 3 | 10 | 11);
        let sym = gen_native_symbol(rng, near);
        (ExecutionBackend::Native, SourceEntrypoint::Native(sym))
    } else {
        let near = matches!(cat, 14 | 15 | 22 | 23);
        let path = gen_linux_path(rng, near);
        (ExecutionBackend::LinuxGuest, SourceEntrypoint::Linux(path))
    };
    let arch = match cat % 3 {
        0 => Architecture::X86_64,
        1 => Architecture::Aarch64,
        _ => Architecture::ArchitectureIndependent,
    };
    let display = match cat % 4 {
        0 => None,
        1 => Some(gen_display_ascii(rng)),
        2 => Some(gen_display_utf8(rng)),
        _ => Some(gen_display_ascii(rng)),
    };
    // Memory: cycle none / small / max
    let memory = match cat % 3 {
        0 => OptionalLimit::Unspecified,
        1 => OptionalLimit::Limited(ByteCount::new(4096).unwrap()),
        _ => OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap()),
    };
    // CPU: none / small / max forced on known cats
    let cpu = match cat % 5 {
        0 => OptionalLimit::Unspecified,
        1 | 2 => {
            OptionalLimit::Limited(MilliCores::new(100 + (rng.next_u64() % 900) as u32).unwrap())
        }
        _ => OptionalLimit::Limited(MilliCores::new(u32::MAX).unwrap()),
    };
    // Storage: none / small / max
    let storage = match cat % 3 {
        0 => OptionalLimit::Unspecified,
        1 => OptionalLimit::Limited(ByteCount::new(8192).unwrap()),
        _ => OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap()),
    };
    // Force dedicated categories for guaranteed maxima (overwrite for specific cats)
    let (memory, cpu, storage) = match cat {
        4 => (
            OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap()),
            OptionalLimit::Limited(MilliCores::new(u32::MAX).unwrap()),
            OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap()),
        ),
        5 => (
            OptionalLimit::Unspecified,
            OptionalLimit::Unspecified,
            OptionalLimit::Unspecified,
        ),
        16 => (
            OptionalLimit::Limited(ByteCount::new(100).unwrap()),
            OptionalLimit::Limited(MilliCores::new(50).unwrap()),
            OptionalLimit::Limited(ByteCount::new(200).unwrap()),
        ),
        _ => (memory, cpu, storage),
    };
    let version = if cat % 3 == 0 {
        gen_version_pre(rng)
    } else {
        gen_version_release(rng)
    };

    SourceManifestParts {
        manifest_version: ManifestVersion::new(1, 0).unwrap(),
        component_id: gen_component_id(rng),
        display_name: display,
        component_version: version,
        architecture: arch,
        execution_backend: backend,
        entrypoint: entry,
        memory_limit: memory,
        cpu_limit: cpu,
        storage_limit: storage,
    }
}

/// Force a native or linux parts for rejection campaigns.
pub fn generate_backend_parts(rng: &mut SplitMix64, linux: bool) -> SourceManifestParts {
    let mut p = generate_valid_parts_with_category(rng, if linux { 12 } else { 0 });
    if linux {
        p.execution_backend = ExecutionBackend::LinuxGuest;
        p.entrypoint = SourceEntrypoint::Linux(gen_linux_path(rng, false));
    } else {
        p.execution_backend = ExecutionBackend::Native;
        p.entrypoint = SourceEntrypoint::Native(gen_native_symbol(rng, false));
    }
    p
}

/// Build manifest and emit source TOML with formatting variation.
pub fn generate_valid_source(rng: &mut SplitMix64) -> (SourceManifest, String) {
    let parts = generate_valid_parts(rng);
    let m = SourceManifest::try_from_parts(parts).expect("generated parts valid");
    let opts = EmitOptions {
        line_ending: if rng.next_u64() % 2 == 0 {
            LineEnding::Lf
        } else {
            LineEnding::Crlf
        },
        spaces_around_eq: rng.next_u64() % 2 == 0,
        blank_before_entrypoint: rng.next_u64() % 4 == 0,
        comment_before_entrypoint: false,
        trailing_comment_on: if rng.next_u64() % 4 == 0 {
            crate::test_support::emit::TrailingCommentField::ManifestVersion
        } else {
            crate::test_support::emit::TrailingCommentField::None
        },
        header_comment: rng.next_u64() % 4 == 0,
        final_newline: rng.next_u64() % 8 != 0,
        root_order: match rng.next_u64() % 3 {
            0 => RootFieldOrder::SchemaOrder,
            1 => RootFieldOrder::Reverse,
            _ => RootFieldOrder::Rotated((rng.next_u64() % 7) as u8),
        },
        blank_lines_after_mv: (rng.next_u64() % 3) as u8,
        comment_lines_after_mv: (rng.next_u64() % 2) as u8,
        root_comment: crate::test_support::emit::RootCommentPlacement::None,
    };
    let src = emit_source_toml(&m, &opts);
    (m, src)
}

fn gen_component_id(rng: &mut SplitMix64) -> ComponentId {
    let n = rng.gen_range(1_000_000);
    let m = rng.gen_range(1_000);
    ComponentId::new(&format!("org.t{n}.s{m}")).expect("id")
}

fn gen_version_release(rng: &mut SplitMix64) -> ComponentVersion {
    ComponentVersion::new(
        (rng.next_u64() % 50) as u32,
        (rng.next_u64() % 50) as u32,
        (rng.next_u64() % 50) as u32,
    )
    .expect("ver")
}

fn gen_version_pre(rng: &mut SplitMix64) -> ComponentVersion {
    let base = gen_version_release(rng);
    let tag = format!("rc{}", rng.gen_range(9) + 1);
    ComponentVersion::with_prerelease(base.major(), base.minor(), base.patch(), Some(tag.as_str()))
        .unwrap_or(base)
}

fn gen_display_ascii(rng: &mut SplitMix64) -> DisplayName {
    let len = 1 + rng.gen_range(24);
    let mut s = String::new();
    for _ in 0..len {
        s.push((b'a' + (rng.next_u64() % 26) as u8) as char);
    }
    DisplayName::new(&s).expect("display")
}

fn gen_display_utf8(rng: &mut SplitMix64) -> DisplayName {
    let mut s = String::from("caf\u{00e9}-");
    s.push((b'a' + (rng.next_u64() % 26) as u8) as char);
    DisplayName::new(&s).expect("utf8 display")
}

fn gen_native_symbol(rng: &mut SplitMix64, near_max: bool) -> NativeSymbol {
    let len = if near_max {
        48 + rng.gen_range(16)
    } else {
        1 + rng.gen_range(12)
    };
    let mut s = String::from("f");
    while s.len() < len.min(64) {
        s.push((b'a' + (rng.next_u64() % 26) as u8) as char);
    }
    NativeSymbol::new(&s).expect("symbol")
}

fn gen_linux_path(rng: &mut SplitMix64, near_max: bool) -> LinuxGuestExecutable {
    let mut s = String::from("/usr");
    let segs = if near_max { 6 } else { 1 + rng.gen_range(2) };
    for i in 0..segs {
        s.push('/');
        let len = if near_max { 20 } else { 1 + rng.gen_range(6) };
        for _ in 0..len {
            s.push((b'a' + ((rng.next_u64() as usize + i) % 26) as u8) as char);
        }
    }
    if near_max {
        while s.len() < 160 && s.len() < 192 {
            s.push('x');
        }
        if s.len() > 192 {
            s.truncate(192);
        }
        if s.ends_with('/') {
            s.pop();
            s.push('z');
        }
    }
    LinuxGuestExecutable::new(&s)
        .unwrap_or_else(|_| LinuxGuestExecutable::new("/usr/bin/app").expect("fallback path"))
}
