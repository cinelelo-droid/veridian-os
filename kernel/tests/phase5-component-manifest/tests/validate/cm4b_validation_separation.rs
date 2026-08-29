//! CM-4B parser/validator separation matrix.
//!
//! Proves the parser does NOT perform CM-4A semantic validation: declarations
//! with duplicates or a component self-dependency parse successfully, and the
//! CM-4A validator then rejects them with the exact expected error tuple.
//!
//! At least 100 cases per category:
//! - duplicate provided service
//! - duplicate required service dependency
//! - duplicate required component dependency
//! - component self-dependency

use crate::component_manifest_parse::parse_manifest_document_default;
use crate::component_manifest_types::{ComponentId, ServiceId};
use crate::component_manifest_validate::{
    validate_service_dependencies, ServiceDependencyValidationError,
};

fn v2(provided: &str, required: &str, cid: &str) -> String {
    format!(
        "manifest_version = \"2.0\"\n\
         component_id = \"{cid}\"\n\
         component_version = \"1.0.0\"\n\
         architecture = \"x86_64\"\n\
         execution_backend = \"native\"\n\
         provided_services = {provided}\n\
         required_dependencies = {required}\n\
         [entrypoint]\n\
         kind = \"native_symbol\"\n\
         target = \"main\"\n"
    )
}

/// Parse V2 (must succeed), then run CM-4A validation, returning the result.
#[allow(clippy::result_large_err)]
fn parse_then_validate(src: &str, cid: &str) -> Result<(), ServiceDependencyValidationError> {
    let parsed = parse_manifest_document_default(src.as_bytes())
        .unwrap_or_else(|e| panic!("parser must accept, got {e:?}\n{src}"));
    let v2 = parsed.as_v2().expect("V2");
    let component_id = ComponentId::new(cid).unwrap();
    validate_service_dependencies(component_id, v2.service_dependencies().clone()).map(|_| ())
}

fn sid(i: u32) -> String {
    format!("org.example.svc{i:03}")
}

#[test]
fn duplicate_provided_service() {
    let mut checked = 0u32;
    for n in 0..100u32 {
        // n pairs of a duplicated service id, plus filler.
        let dup = sid(n % 50);
        let mut items = vec![format!("\"{dup}\""), format!("\"{}\"", sid(99))];
        for k in 0..(n % 5) {
            items.push(format!("\"{}\"", sid(60 + k)));
        }
        items.push(format!("\"{dup}\"")); // the duplicate
        let provided = format!("[{}]", items.join(", "));
        let src = v2(&provided, "[]", "org.example.app");
        let err = parse_then_validate(&src, "org.example.app").unwrap_err();
        match err {
            ServiceDependencyValidationError::DuplicateProvidedService {
                service_id,
                first_index,
                duplicate_index,
            } => {
                assert_eq!(service_id, ServiceId::new(&dup).unwrap());
                assert_eq!(first_index, 0);
                assert_eq!(duplicate_index as usize, items.len() - 1);
            }
            other => panic!("expected DuplicateProvidedService, got {other:?}"),
        }
        checked += 1;
    }
    assert_eq!(checked, 100);
}

#[test]
fn duplicate_required_service() {
    let mut checked = 0u32;
    for n in 0..100u32 {
        let dup = sid(n % 50);
        let items = [
            format!("\"service:{dup}\""),
            format!("\"service:{}\"", sid(99)),
            format!("\"service:{dup}\""),
        ];
        let required = format!("[{}]", items.join(", "));
        let src = v2("[]", &required, "org.example.app");
        let err = parse_then_validate(&src, "org.example.app").unwrap_err();
        match err {
            ServiceDependencyValidationError::DuplicateRequiredDependency {
                dependency_id,
                first_index,
                duplicate_index,
            } => {
                assert!(dependency_id.is_service());
                assert_eq!(first_index, 0);
                assert_eq!(duplicate_index, 2);
            }
            other => panic!("expected DuplicateRequiredDependency, got {other:?}"),
        }
        checked += 1;
    }
    assert_eq!(checked, 100);
}

#[test]
fn duplicate_required_component() {
    let mut checked = 0u32;
    for n in 0..100u32 {
        let dup = format!("org.example.dep{:03}", n % 50);
        let items = [
            format!("\"component:{dup}\""),
            format!("\"component:{}\"", "org.example.other"),
            format!("\"component:{dup}\""),
        ];
        let required = format!("[{}]", items.join(", "));
        let src = v2("[]", &required, "org.example.app");
        let err = parse_then_validate(&src, "org.example.app").unwrap_err();
        match err {
            ServiceDependencyValidationError::DuplicateRequiredDependency {
                dependency_id,
                first_index,
                duplicate_index,
            } => {
                assert!(dependency_id.is_component());
                assert_eq!(first_index, 0);
                assert_eq!(duplicate_index, 2);
            }
            other => panic!("expected DuplicateRequiredDependency, got {other:?}"),
        }
        checked += 1;
    }
    assert_eq!(checked, 100);
}

#[test]
fn component_self_dependency() {
    let mut checked = 0u32;
    for n in 0..100u32 {
        let self_cid = format!("org.example.self{:03}", n);
        // Vary position of the self-dependency among other deps.
        let pos = (n % 3) as usize;
        let mut items: Vec<String> = vec![
            format!("\"component:{}\"", "org.example.a"),
            format!("\"component:{}\"", "org.example.b"),
            format!("\"component:{}\"", "org.example.c"),
        ];
        items.insert(pos, format!("\"component:{self_cid}\""));
        let required = format!("[{}]", items.join(", "));
        let src = v2("[]", &required, &self_cid);
        let err = parse_then_validate(&src, &self_cid).unwrap_err();
        match err {
            ServiceDependencyValidationError::SelfComponentDependency {
                component_id,
                index,
            } => {
                assert_eq!(component_id, ComponentId::new(&self_cid).unwrap());
                assert_eq!(index as usize, pos);
            }
            other => panic!("expected SelfComponentDependency, got {other:?}"),
        }
        checked += 1;
    }
    assert_eq!(checked, 100);
}

#[test]
fn precedence_self_over_duplicate() {
    // Both a self-dependency and a duplicate present → self-dependency wins.
    let self_cid = "org.example.app";
    let src = v2(
        "[\"org.example.dup\", \"org.example.dup\"]",
        "[\"component:org.example.app\"]",
        self_cid,
    );
    let err = parse_then_validate(&src, self_cid).unwrap_err();
    assert!(matches!(
        err,
        ServiceDependencyValidationError::SelfComponentDependency { .. }
    ));
}
