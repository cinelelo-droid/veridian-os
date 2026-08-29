#![allow(missing_docs)]
//! CM-6C frame injectivity: 10,000 unique semantic assessments yield 10,000
//! unique frames. The semantic key is built from the inspector's decoded
//! fields (never the frame hash alone).

mod common;

use common::dynamic::{canonical_owned, dynamic_pair};
use common::inspector::inspect;
use crate::component_manifest_update_assessment::{
    encode_update_assessment_v1_into, encoded_len_update_assessment_v1, update_assessment_v1,
};
use std::collections::HashSet;

#[test]
fn frame_injectivity_10000() {
    let total = 10_000u64;
    let mut semantic_keys: HashSet<String> = HashSet::new();
    let mut frames: HashSet<Vec<u8>> = HashSet::new();
    let mut panics = 0u64;

    for seed in 0..total {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let (before_parts, after_parts) = dynamic_pair(seed);
            let before = canonical_owned(&before_parts);
            let after = canonical_owned(&after_parts);
            let assessment = update_assessment_v1(&before, &after).unwrap();
            let len = encoded_len_update_assessment_v1(&assessment);
            let mut buffer = vec![0u8; len as usize];
            let frame = encode_update_assessment_v1_into(&assessment, &mut buffer)
                .unwrap()
                .to_vec();
            let inspected = inspect(&frame).unwrap();
            // Semantic key: all decoded fields (ID, versions, fingerprints,
            // scalars, relations, changed kinds, set items, fact flags).
            let key = format!("{:?}", inspected);
            (key, frame)
        }));
        match result {
            Ok((key, frame)) => {
                semantic_keys.insert(key);
                frames.insert(frame);
            }
            Err(_) => panics += 1,
        }
    }

    println!("unique_semantic_keys={}", semantic_keys.len());
    println!("unique_frames={}", frames.len());
    println!("panics={panics}");

    assert_eq!(semantic_keys.len(), total as usize);
    assert_eq!(frames.len(), total as usize);
    assert_eq!(panics, 0);
}
