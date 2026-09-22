//! Fixed-seed, bounded arbitrary-input resilience receipt for the YAML scanner.
//!
//! This is deliberately not coverage-guided fuzzing. It exercises a small,
//! deterministic byte set in normal `cargo test`; the standalone `cargo-fuzz`
//! target remains the optional route for libFuzzer runs.

use std::fs;
use std::path::PathBuf;

use jacques_yaml_safety::has_unsafe_yaml_bytes;

const RNG_SEED: u64 = 0x5eed_cafe_1234_5678;
const MAX_INPUT_BYTES: usize = 512;
const RAW_BYTE_CASES: usize = 192;
const PRINTABLE_UTF8_CASES: usize = 192;
const MAX_CORPUS_SEEDS: usize = 32;
const MUTATIONS_PER_CORPUS_SEED: usize = 12;

#[test]
fn fixed_seed_arbitrary_inputs_are_repeatable_and_panic_free() {
    let first_inputs = bounded_inputs();
    let second_inputs = bounded_inputs();

    assert_eq!(
        first_inputs, second_inputs,
        "fixed-seed inputs must repeat exactly"
    );
    let expected_case_count =
        RAW_BYTE_CASES + PRINTABLE_UTF8_CASES + corpus_seeds().len() * MUTATIONS_PER_CORPUS_SEED;
    assert_eq!(
        first_inputs.len(),
        expected_case_count,
        "each checked-in seed must contribute the exact mutation count"
    );
    assert!(
        first_inputs.len()
            <= RAW_BYTE_CASES + PRINTABLE_UTF8_CASES + MAX_CORPUS_SEEDS * MUTATIONS_PER_CORPUS_SEED,
        "the receipt must stay within its explicit input bound"
    );
    assert!(
        first_inputs
            .iter()
            .all(|input| input.len() <= MAX_INPUT_BYTES),
        "the receipt must stay within its explicit byte bound"
    );

    let first_results = scan_all(&first_inputs);
    let second_results = scan_all(&second_inputs);
    assert_eq!(
        first_results, second_results,
        "scanner results must repeat exactly"
    );
}

fn bounded_inputs() -> Vec<Vec<u8>> {
    let mut rng = FixedRng::new(RNG_SEED);
    let mut inputs = raw_byte_inputs(&mut rng);
    inputs.extend(printable_utf8_inputs(&mut rng));

    let seeds = corpus_seeds();
    assert!(
        seeds.len() <= MAX_CORPUS_SEEDS,
        "checked-in corpus exceeds the bounded mutation receipt"
    );
    for seed in seeds {
        inputs.extend(mutate_seed(&seed, &mut rng));
    }
    inputs
}

fn raw_byte_inputs(rng: &mut FixedRng) -> Vec<Vec<u8>> {
    (0..RAW_BYTE_CASES)
        .map(|case_index| {
            let length = (case_index * 37 + rng.next_usize()) % (MAX_INPUT_BYTES + 1);
            (0..length).map(|_| rng.next_byte()).collect()
        })
        .collect()
}

fn printable_utf8_inputs(rng: &mut FixedRng) -> Vec<Vec<u8>> {
    const YAMLISH: &[u8] =
        b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 :-[]{}#,?&*!|>\\\"'\\n";
    const UTF8_FRAGMENTS: &[&[u8]] = &[
        b"\xc2\xa0",
        b"\xc3\xa9",
        b"\xe2\x80\x94",
        b"\xe6\x9d\xb1",
        b"\xf0\x9f\x99\x82",
    ];

    (0..PRINTABLE_UTF8_CASES)
        .map(|case_index| {
            let target_length = (case_index * 29 + rng.next_usize()) % (MAX_INPUT_BYTES + 1);
            let mut input = Vec::with_capacity(target_length);
            while input.len() < target_length {
                let fragment = UTF8_FRAGMENTS[rng.next_usize() % UTF8_FRAGMENTS.len()];
                if rng.next_usize() % 7 == 0 && input.len() + fragment.len() <= target_length {
                    input.extend_from_slice(fragment);
                } else if rng.next_usize() % 11 == 0 {
                    input.push(b'\n');
                } else {
                    input.push(YAMLISH[rng.next_usize() % YAMLISH.len()]);
                }
            }
            input
        })
        .collect()
}

fn corpus_seeds() -> Vec<Vec<u8>> {
    let corpus =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/corpus/yaml_safety_scan");
    let mut paths = fs::read_dir(corpus)
        .expect("checked-in YAML scanner fuzz corpus must be readable")
        .map(|entry| entry.expect("corpus entry must be readable").path())
        .filter(|path| path.is_file())
        .collect::<Vec<_>>();
    paths.sort();

    paths
        .into_iter()
        .map(|path| fs::read(path).expect("checked-in seed must be readable"))
        .collect()
}

fn mutate_seed(seed: &[u8], rng: &mut FixedRng) -> Vec<Vec<u8>> {
    let mut current = seed[..seed.len().min(MAX_INPUT_BYTES)].to_vec();
    (0..MUTATIONS_PER_CORPUS_SEED)
        .map(|_| {
            match rng.next_usize() % 4 {
                0 if !current.is_empty() => {
                    let index = rng.next_usize() % current.len();
                    current[index] = rng.next_byte();
                }
                1 if current.len() < MAX_INPUT_BYTES => {
                    let index = rng.next_usize() % (current.len() + 1);
                    current.insert(index, rng.next_byte());
                }
                2 if !current.is_empty() => {
                    current.remove(rng.next_usize() % current.len());
                }
                _ if current.len() > 1 => {
                    let left = rng.next_usize() % current.len();
                    let right = rng.next_usize() % current.len();
                    current.swap(left, right);
                }
                _ => current.push(rng.next_byte()),
            }
            current.clone()
        })
        .collect()
}

fn scan_all(inputs: &[Vec<u8>]) -> Vec<bool> {
    inputs
        .iter()
        .map(|input| has_unsafe_yaml_bytes(input))
        .collect()
}

#[derive(Debug)]
struct FixedRng(u64);

impl FixedRng {
    const fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_usize(&mut self) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 & u64::from(u32::MAX)).expect("masked RNG value must fit usize")
    }

    fn next_byte(&mut self) -> u8 {
        u8::try_from(self.next_usize() & usize::from(u8::MAX))
            .expect("masked RNG value must fit u8")
    }
}
