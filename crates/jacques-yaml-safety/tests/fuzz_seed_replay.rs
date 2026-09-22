//! Deterministic replay for the checked-in libFuzzer seed corpus.
//!
//! This is intentionally a bounded regression suite, not a claim of fuzzing
//! completeness. The standalone `fuzz/` target supplies arbitrary bytes when
//! `cargo fuzz` is available.

use std::fs;
use std::path::PathBuf;

use jacques_yaml_safety::has_unsafe_yaml_bytes;

#[test]
fn replays_every_checked_in_yaml_scanner_seed() {
    let corpus =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/corpus/yaml_safety_scan");
    let mut seeds = fs::read_dir(&corpus)
        .expect("checked-in YAML scanner fuzz corpus must be readable")
        .map(|entry| entry.expect("corpus entry must be readable").path())
        .filter(|path| path.is_file())
        .collect::<Vec<_>>();
    seeds.sort();

    assert!(!seeds.is_empty(), "fuzz seed corpus must not be empty");
    for seed in seeds {
        let name = seed
            .file_name()
            .and_then(|value| value.to_str())
            .expect("seed filename must be UTF-8");
        let source = fs::read(&seed).expect("checked-in seed must be readable");
        let expected_safe = name.starts_with("safe-");
        assert_eq!(
            !has_unsafe_yaml_bytes(&source),
            expected_safe,
            "seed {name} had an unexpected bounded scanner result"
        );
    }
}
