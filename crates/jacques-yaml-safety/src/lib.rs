//! Token-only, bounded YAML syntax safety checks.
//!
//! This crate is the sole reviewed exception to JACQUES's workspace-wide
//! `unsafe_code = "forbid"` policy. `libyaml-rs` exposes token scanning only
//! through unsafe functions, and JACQUES must use the same scanner grammar as
//! `yaml_serde` before any YAML value deserialization. The unsafe surface is
//! confined to a stable heap-allocated parser and a single RAII token guard.
//! No API from this crate exposes raw pointers, scanner errors, or YAML values.

#![deny(unsafe_op_in_unsafe_fn)]

use std::marker::PhantomData;
use std::mem::MaybeUninit;

use libyaml_rs::{
    YAML_ALIAS_TOKEN, YAML_ANCHOR_TOKEN, YAML_BLOCK_END_TOKEN, YAML_BLOCK_ENTRY_TOKEN,
    YAML_BLOCK_MAPPING_START_TOKEN, YAML_BLOCK_SEQUENCE_START_TOKEN, YAML_DOCUMENT_END_TOKEN,
    YAML_DOCUMENT_START_TOKEN, YAML_DOUBLE_QUOTED_SCALAR_STYLE, YAML_FLOW_ENTRY_TOKEN,
    YAML_FLOW_MAPPING_END_TOKEN, YAML_FLOW_MAPPING_START_TOKEN, YAML_FLOW_SEQUENCE_END_TOKEN,
    YAML_FLOW_SEQUENCE_START_TOKEN, YAML_FOLDED_SCALAR_STYLE, YAML_KEY_TOKEN,
    YAML_LITERAL_SCALAR_STYLE, YAML_NO_TOKEN, YAML_PLAIN_SCALAR_STYLE, YAML_SCALAR_TOKEN,
    YAML_SINGLE_QUOTED_SCALAR_STYLE, YAML_STREAM_END_TOKEN, YAML_STREAM_START_TOKEN,
    YAML_TAG_DIRECTIVE_TOKEN, YAML_TAG_TOKEN, YAML_UTF8_ENCODING, YAML_VALUE_TOKEN,
    YAML_VERSION_DIRECTIVE_TOKEN, yaml_parser_delete, yaml_parser_initialize, yaml_parser_scan,
    yaml_parser_set_encoding, yaml_parser_set_input_string, yaml_parser_t, yaml_token_delete,
    yaml_token_t,
};

/// Maximum token work accepted for one already byte-bounded YAML input.
pub const MAX_YAML_SAFETY_TOKENS: usize = 262_144;
const MAX_YAML_SAFETY_NESTING: usize = 255;

/// Returns true when token scanning rejects the input, bounded work is
/// exceeded, or syntax the lossless DESIGN.md route does not support appears.
///
/// The scan never invokes a YAML event/value parser and never resolves an
/// alias. All failure detail is deliberately collapsed to this boolean so
/// untrusted input cannot reach a report or terminal. Structural malformed
/// source that tokenization cannot establish is rejected later by the bounded
/// value validator, but only after this scan has ruled out hazardous tokens.
#[must_use]
pub fn has_unsafe_yaml_constructs(source: &str) -> bool {
    has_unsafe_yaml_bytes(source.as_bytes())
}

/// Byte-oriented variant of [`has_unsafe_yaml_constructs`] for bounded fuzz
/// harnesses and byte-level intake checks. Invalid UTF-8 is rejected because
/// JACQUES YAML sources are always UTF-8 text.
///
/// This function does not parse or compose YAML values.
#[must_use]
pub fn has_unsafe_yaml_bytes(source: &[u8]) -> bool {
    has_unsafe_yaml_bytes_with_limit(source, MAX_YAML_SAFETY_TOKENS)
}

#[cfg(test)]
fn has_unsafe_yaml_constructs_with_limit(source: &str, token_limit: usize) -> bool {
    has_unsafe_yaml_bytes_with_limit(source.as_bytes(), token_limit)
}

fn has_unsafe_yaml_bytes_with_limit(source: &[u8], token_limit: usize) -> bool {
    if std::str::from_utf8(source).is_err() || source.contains(&0) {
        return true;
    }
    let Ok(mut parser) = RawParser::new(source) else {
        return true;
    };
    let mut tokens = 0_usize;
    let mut nesting = 0_usize;
    let mut expecting_key_scalar = false;
    let mut plain_merge_key = false;

    loop {
        let Ok(token) = parser.next_token() else {
            return true;
        };
        tokens += 1;
        if tokens > token_limit {
            return true;
        }
        match token.kind() {
            TokenKind::Hazardous | TokenKind::Unknown => return true,
            TokenKind::StreamEnd => return nesting != 0,
            TokenKind::CollectionStart => {
                nesting += 1;
                if nesting > MAX_YAML_SAFETY_NESTING {
                    return true;
                }
                expecting_key_scalar = false;
                plain_merge_key = false;
            }
            TokenKind::CollectionEnd => {
                let Some(next_nesting) = nesting.checked_sub(1) else {
                    return true;
                };
                nesting = next_nesting;
                expecting_key_scalar = false;
                plain_merge_key = false;
            }
            TokenKind::Key => {
                expecting_key_scalar = true;
                plain_merge_key = false;
            }
            TokenKind::PlainMergeScalar => {
                plain_merge_key = expecting_key_scalar;
                expecting_key_scalar = false;
            }
            TokenKind::Value if plain_merge_key => return true,
            TokenKind::Value | TokenKind::Scalar | TokenKind::Known => {
                expecting_key_scalar = false;
                plain_merge_key = false;
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum TokenKind {
    Hazardous,
    StreamEnd,
    CollectionStart,
    CollectionEnd,
    Key,
    PlainMergeScalar,
    Scalar,
    Value,
    Known,
    Unknown,
}

/// Address-stable parser storage. `libyaml-rs` stores its own parser pointer as
/// string-read-handler state, so the parser lives in a `Box` for its full scan.
struct RawParser<'source> {
    parser: Box<MaybeUninit<yaml_parser_t>>,
    initialized: bool,
    _source: PhantomData<&'source [u8]>,
}

impl<'source> RawParser<'source> {
    fn new(source: &'source [u8]) -> Result<Self, ()> {
        let mut parser = Box::new(MaybeUninit::<yaml_parser_t>::uninit());
        let parser_ptr = parser.as_mut_ptr();
        // SAFETY: `parser_ptr` points to address-stable, writable storage for
        // one `yaml_parser_t`; this call initializes it before every other API
        // use. It does not inspect `source`.
        let initialized = unsafe { yaml_parser_initialize(parser_ptr).ok };
        if !initialized {
            return Err(());
        }
        // SAFETY: the parser remains heap-address-stable; `source` is valid
        // UTF-8 bytes and its lifetime is tied to this parser through
        // `PhantomData`, so the pointer stays valid until parser deletion.
        unsafe {
            // Match yaml_serde's explicit UTF-8 parser configuration before
            // installing our Rust `str` input bytes.
            yaml_parser_set_encoding(parser_ptr, YAML_UTF8_ENCODING);
            yaml_parser_set_input_string(parser_ptr, source.as_ptr(), source.len() as u64);
        }
        Ok(Self {
            parser,
            initialized: true,
            _source: PhantomData,
        })
    }

    fn next_token(&mut self) -> Result<RawToken, ()> {
        let mut token = RawToken::uninitialized();
        // SAFETY: `self.parser` was initialized once and is address-stable;
        // `token` is writable uninitialized storage required by libyaml.
        let scanned = unsafe { yaml_parser_scan(self.parser.as_mut_ptr(), token.as_mut_ptr()) };
        if !scanned.ok {
            // `yaml_parser_scan` zeroes output storage before scanning and
            // transfers no token ownership when it returns failure, so this
            // token must not be deleted.
            return Err(());
        }
        token.initialized = true;
        if token.is_no_token() {
            return Err(());
        }
        Ok(token)
    }
}

impl Drop for RawParser<'_> {
    fn drop(&mut self) {
        if self.initialized {
            // SAFETY: this parser was initialized exactly once in `new`, its
            // storage remains valid and address-stable, and tokens are scoped
            // to finish before the parser drops.
            unsafe {
                yaml_parser_delete(self.parser.as_mut_ptr());
            }
        }
    }
}

/// RAII owner for exactly one libyaml scanner token.
struct RawToken {
    token: MaybeUninit<yaml_token_t>,
    initialized: bool,
}

impl RawToken {
    fn uninitialized() -> Self {
        Self {
            token: MaybeUninit::uninit(),
            initialized: false,
        }
    }

    fn as_mut_ptr(&mut self) -> *mut yaml_token_t {
        self.token.as_mut_ptr()
    }

    fn is_no_token(&self) -> bool {
        self.token_type() == YAML_NO_TOKEN
    }

    fn kind(&self) -> TokenKind {
        match self.token_type() {
            YAML_ALIAS_TOKEN | YAML_ANCHOR_TOKEN | YAML_TAG_TOKEN | YAML_TAG_DIRECTIVE_TOKEN => {
                TokenKind::Hazardous
            }
            YAML_STREAM_END_TOKEN => TokenKind::StreamEnd,
            YAML_BLOCK_SEQUENCE_START_TOKEN
            | YAML_BLOCK_MAPPING_START_TOKEN
            | YAML_FLOW_SEQUENCE_START_TOKEN
            | YAML_FLOW_MAPPING_START_TOKEN => TokenKind::CollectionStart,
            YAML_BLOCK_END_TOKEN | YAML_FLOW_SEQUENCE_END_TOKEN | YAML_FLOW_MAPPING_END_TOKEN => {
                TokenKind::CollectionEnd
            }
            YAML_KEY_TOKEN => TokenKind::Key,
            YAML_VALUE_TOKEN => TokenKind::Value,
            YAML_SCALAR_TOKEN => self.scalar_kind(),
            YAML_STREAM_START_TOKEN
            | YAML_VERSION_DIRECTIVE_TOKEN
            | YAML_DOCUMENT_START_TOKEN
            | YAML_DOCUMENT_END_TOKEN
            | YAML_BLOCK_ENTRY_TOKEN
            | YAML_FLOW_ENTRY_TOKEN => TokenKind::Known,
            _ => TokenKind::Unknown,
        }
    }

    fn token_type(&self) -> libyaml_rs::yaml_token_type_t {
        // SAFETY: `initialized` is set immediately after `yaml_parser_scan`,
        // which zeroes then initializes the token. Callers cannot access a
        // `RawToken` before that transition.
        unsafe { (*self.token.as_ptr()).type_ }
    }

    fn scalar_kind(&self) -> TokenKind {
        // SAFETY: this branch only executes for a scalar token, so accessing
        // the scalar union member is valid and does not dereference input data.
        let scalar = unsafe { (*self.token.as_ptr()).data.scalar };
        match scalar.style {
            YAML_LITERAL_SCALAR_STYLE | YAML_FOLDED_SCALAR_STYLE => TokenKind::Hazardous,
            YAML_PLAIN_SCALAR_STYLE if scalar.length == 2 => {
                // SAFETY: scalar tokens with nonzero length have a valid
                // buffer owned by libyaml for exactly `length` bytes until
                // `yaml_token_delete`.
                if unsafe { std::slice::from_raw_parts(scalar.value, 2) == b"<<" } {
                    TokenKind::PlainMergeScalar
                } else {
                    TokenKind::Scalar
                }
            }
            YAML_PLAIN_SCALAR_STYLE
            | YAML_SINGLE_QUOTED_SCALAR_STYLE
            | YAML_DOUBLE_QUOTED_SCALAR_STYLE => TokenKind::Scalar,
            _ => TokenKind::Unknown,
        }
    }
}

impl Drop for RawToken {
    fn drop(&mut self) {
        if self.initialized {
            // SAFETY: `yaml_parser_scan` initialized this token and it has not
            // been deleted or moved. libyaml permits deleting every token type,
            // including a zero/stream-end token.
            unsafe {
                yaml_token_delete(self.token.as_mut_ptr());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        MAX_YAML_SAFETY_TOKENS, has_unsafe_yaml_bytes, has_unsafe_yaml_constructs,
        has_unsafe_yaml_constructs_with_limit,
    };

    #[test]
    fn accepts_ordinary_punctuation_and_multiline_plain_scalars() {
        for source in [
            "",
            "tagline: \"Fast & calm!\" # ! * | >\n",
            "tagline: it's calm\n",
            "command: printf x > out\n",
            "tagline: This is\n  > comparison\n",
            "value: <<\n",
            "\"<<\": value\n",
            "'<<': value\n",
            "%YAML 1.2\n---\nname: ordinary\n",
        ] {
            assert!(!has_unsafe_yaml_constructs(source), "{source:?}");
        }
    }

    #[test]
    fn rejects_unsupported_tokens_before_value_parsing() {
        for source in [
            "seed: &seed [value]\n",
            "fanout: *seed\n",
            "name: !tag value\n",
            "%TAG !u! tag:example.com,2026:\n---\nname: value\n",
            "description: |\n  block\n",
            "description: >\n  block\n",
            "<<: { defaults: true }\n",
            "<< : { defaults: true }\n",
            "? <<\n: { defaults: true }\n",
            "values: [<< : { defaults: true }]\n",
            "values: { nested: { <<: { defaults: true } } }\n",
        ] {
            assert!(has_unsafe_yaml_constructs(source), "{source:?}");
        }
    }

    #[test]
    fn rejects_every_known_libyaml_specific_alias_bypass() {
        for line_break in ['\u{0085}', '\u{2028}', '\u{2029}'] {
            assert!(has_unsafe_yaml_constructs(&format!(
                "list:\n  - dummy{line_break}  - &seed [value]{line_break}  - *seed\n"
            )));
        }
        for source in [
            "\u{feff}{\"seed\":&seed [value],\"fanout\":[*seed,*seed]}\n",
            "--- {\"seed\":&seed [value],\"fanout\":[*seed,*seed]}\n",
            "seed: [foo', &anchor [value], bar']\n",
            "fanout: [foo', *missing, *missing, bar']\n",
        ] {
            assert!(has_unsafe_yaml_constructs(source), "{source:?}");
        }
    }

    #[test]
    fn rejects_scanner_errors_and_over_budget_token_streams() {
        for source in [
            "quote: \"unterminated",
            "tag: !unterminated",
            "anchor: &unterminated",
            "%TAG !u!",
            "nul: \0",
        ] {
            assert!(has_unsafe_yaml_constructs(source), "{source:?}");
        }
        let values = "0,".repeat((MAX_YAML_SAFETY_TOKENS / 2) + 2);
        assert!(has_unsafe_yaml_constructs(&format!("items: [{values}]")));
    }

    #[test]
    fn enforces_token_and_nesting_bounds_without_value_composition() {
        // Empty YAML produces exactly stream-start and stream-end tokens.
        assert!(!has_unsafe_yaml_constructs_with_limit("", 2));
        assert!(has_unsafe_yaml_constructs_with_limit("", 1));

        let within_limit = format!("{}value{}", "[".repeat(255), "]".repeat(255));
        assert!(!has_unsafe_yaml_constructs(&within_limit));
        let beyond_limit = format!("{}value{}", "[".repeat(256), "]".repeat(256));
        assert!(has_unsafe_yaml_constructs(&beyond_limit));
    }

    #[test]
    fn rejects_non_utf8_bytes_without_invoking_a_value_parser() {
        assert!(has_unsafe_yaml_bytes(b"name: \xff\n"));
        assert!(!has_unsafe_yaml_bytes("name: caf\u{00e9}\n".as_bytes()));
    }
}
