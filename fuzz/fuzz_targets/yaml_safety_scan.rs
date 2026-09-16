#![no_main]

use libfuzzer_sys::fuzz_target;
use jaques_yaml_safety::has_unsafe_yaml_bytes;

fuzz_target!(|data: &[u8]| {
    let _ = has_unsafe_yaml_bytes(data);
});
