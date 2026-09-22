use jacques_core::{
    flatten_layered_design_sources, has_unsafe_yaml_constructs, inspect_layered_design_controls,
};

const BASE: &str = "---\nname: Layered Example\ncolors:\n  primary: \"#102b3a\"\n---\n# Product\n";
const PARENT: &str =
    "---\nx-jacques:\n  extends: DESIGN.md\nspacing:\n  md: 16px\n---\n# Product\n";
const LEAF: &str = "---\nx-jacques:\n  extends: parent.md\n  surface: web\ncomponents:\n  button:\n    backgroundColor: \"{colors.primary}\"\n---\n# Product\n";

#[test]
fn losslessly_composes_disjoint_raw_blocks_and_retains_leaf_controls() {
    let flattened =
        flatten_layered_design_sources(&[BASE.to_owned(), PARENT.to_owned(), LEAF.to_owned()]);
    assert!(flattened.is_lossless());
    assert_eq!(
        flattened.source.as_deref(),
        Some(
            "---\nname: Layered Example\ncolors:\n  primary: \"#102b3a\"\nspacing:\n  md: 16px\nx-jacques:\n  extends: parent.md\n  surface: web\ncomponents:\n  button:\n    backgroundColor: \"{colors.primary}\"\n---\n# Product\n"
        )
    );
}

#[test]
fn retains_identical_raw_blocks_once_and_preserves_crlf_without_a_final_newline() {
    let duplicate =
        flatten_layered_design_sources(&[BASE.to_owned(), BASE.to_owned(), LEAF.to_owned()]);
    assert!(duplicate.is_lossless());
    assert_eq!(
        duplicate
            .source
            .as_deref()
            .expect("duplicate blocks should compose")
            .matches("name: Layered Example")
            .count(),
        1
    );

    let base = "---\r\nname: Layered\r\n---\r\n# Product";
    let leaf = "---\r\nx-jacques:\r\n  extends: base.md\r\n  surface: web\r\ncomponents:\r\n  button: primary\r\n---\r\n# Product";
    let crlf = flatten_layered_design_sources(&[base.to_owned(), leaf.to_owned()]);
    assert!(crlf.is_lossless());
    assert_eq!(
        crlf.source.as_deref(),
        Some(
            "---\r\nname: Layered\r\nx-jacques:\r\n  extends: base.md\r\n  surface: web\r\ncomponents:\r\n  button: primary\r\n---\r\n# Product"
        )
    );
}

#[test]
fn refuses_extra_carriage_returns_that_raw_composition_cannot_own() {
    let malformed_opening = LEAF.replacen("---\n", "---\r\r\n", 1);
    let opening = flatten_layered_design_sources(&[malformed_opening]);
    assert!(!opening.is_lossless());
    assert_eq!(
        opening.report.diagnostics()[0].code,
        "JACQUES-DESIGN-FLATTEN-004"
    );

    let malformed_parent = PARENT.replacen("extends: DESIGN.md\n", "extends: DESIGN.md\r\r\n", 1);
    let parent =
        flatten_layered_design_sources(&[BASE.to_owned(), malformed_parent, LEAF.to_owned()]);
    assert!(!parent.is_lossless());
    assert_eq!(
        parent.report.diagnostics()[0].code,
        "JACQUES-DESIGN-FLATTEN-009"
    );
}

#[test]
fn refuses_parent_x_jacques_whitespace_that_omission_would_drop() {
    for suffix in [" ", "\t", "\u{00a0}", "\u{0085}", "\u{2028}", "\u{2029}"] {
        let parent = PARENT.replacen(
            "extends: DESIGN.md\n",
            &format!("extends: DESIGN.md{suffix}\n"),
            1,
        );
        let flattened = flatten_layered_design_sources(&[BASE.to_owned(), parent, LEAF.to_owned()]);
        assert!(
            !flattened.is_lossless(),
            "suffix {suffix:?} must be retained or refused"
        );
        assert_eq!(
            flattened.report.diagnostics()[0].code,
            "JACQUES-DESIGN-FLATTEN-009"
        );
    }

    let extra_leading_space = PARENT.replacen("extends: DESIGN.md", "extends:  DESIGN.md", 1);
    let flattened =
        flatten_layered_design_sources(&[BASE.to_owned(), extra_leading_space, LEAF.to_owned()]);
    assert!(!flattened.is_lossless());
    assert_eq!(
        flattened.report.diagnostics()[0].code,
        "JACQUES-DESIGN-FLATTEN-009"
    );
}

#[test]
fn refuses_differing_raw_block_or_markdown_body() {
    let collision = flatten_layered_design_sources(&[
        BASE.to_owned(),
        BASE.replace("#102b3a", "#ffffff"),
        LEAF.to_owned(),
    ]);
    assert!(!collision.is_lossless());
    assert_eq!(
        collision.report.diagnostics()[0].code,
        "JACQUES-DESIGN-FLATTEN-003"
    );
    let body = flatten_layered_design_sources(&[
        BASE.to_owned(),
        PARENT.replace("# Product", "# Different"),
        LEAF.to_owned(),
    ]);
    assert!(!body.is_lossless());
    assert_eq!(
        body.report.diagnostics()[0].code,
        "JACQUES-DESIGN-FLATTEN-002"
    );
}

#[test]
fn refuses_unnormed_controls_and_unsafe_raw_yaml() {
    for source in [
        "---\nmodes:\n  dark: {}\nx-jacques:\n  surface: web\n---\n# Product\n",
        "---\nprofiles:\n  wide: {}\nx-jacques:\n  surface: web\n---\n# Product\n",
        "---\nmappings:\n  a: b\nx-jacques:\n  surface: web\n---\n# Product\n",
        "---\nx-jacques:\n  surface: web\n  modes:\n    dark: {}\n---\n# Product\n",
        "---\nx-jacques:\n  surface: web\n  nested:\n    profiles:\n      wide: {}\n---\n# Product\n",
        "---\nx-jacques:\n  surface: web\n  nested:\n    mappings:\n      a: b\n---\n# Product\n",
        "---\nname: Layered\ncolors: &colors\n  primary: \"#102b3a\"\n---\n# Product\n",
        "---\nname: Layered\ncolors: *colors\n---\n# Product\n",
        "---\nname: !tag Layered\n---\n# Product\n",
        "---\nname: Layered\ndescription: |\n  block\n---\n# Product\n",
        "---\nname: Layered\ncolors:\n  primary: &anchor \"#102b3a\"\n---\n# Product\n",
        "---\nname: Layered\ncolors:\n  primary: *anchor\n---\n# Product\n",
        "---\nname: Layered\ncolors:\n  primary: !tag \"#102b3a\"\n---\n# Product\n",
        "---\nname: Layered\ncolors:\n  primary: >\n    folded\n---\n# Product\n",
        "---\nname: Layered\n# unsafe comment ownership is rejected\nx-jacques:\n  surface: web\n---\n# Product\n",
        "---\nname: Layered\n\nx-jacques:\n  surface: web\n---\n# Product\n",
    ] {
        let inspection = inspect_layered_design_controls(source);
        assert!(!inspection.report.is_valid());
    }
}

#[test]
fn refuses_unnormed_features_anywhere_in_the_raw_frontmatter_tree() {
    for (source, pointer) in [
        (
            "---\nx-jacques:\n  surface: web\ncomponents:\n  foreign:\n    modes:\n      dark: true\n---\n# Product\n",
            "/frontmatter/components/foreign/modes",
        ),
        (
            "---\nx-jacques:\n  surface: web\ncomponents:\n  - profiles:\n      compact: true\n---\n# Product\n",
            "/frontmatter/components/0/profiles",
        ),
        (
            "---\nx-jacques:\n  surface: web\ncomponents:\n  foreign:\n    \"mappings\":\n      compact: true\n---\n# Product\n",
            "/frontmatter/components/foreign/mappings",
        ),
    ] {
        let inspection = inspect_layered_design_controls(source);
        assert!(!inspection.report.is_valid());
        let diagnostic = &inspection.report.diagnostics()[0];
        assert_eq!(diagnostic.code, "JACQUES-DESIGN-FLATTEN-007");
        assert_eq!(diagnostic.pointer.as_deref(), Some(pointer));
    }
}

#[test]
fn refuses_anchor_amplification_before_yaml_deserialization() {
    let mut aliases = String::new();
    for _ in 0..4_096 {
        aliases.push_str("*seed,");
    }
    let source = format!(
        "---\nseed: &seed [value]\nfanout: [{aliases}]\nx-jacques:\n  surface: web\n---\n# Product\n"
    );
    let inspection = inspect_layered_design_controls(&source);
    assert!(!inspection.report.is_valid());
    assert_eq!(
        inspection.report.diagnostics()[0].code,
        "JACQUES-DESIGN-FLATTEN-006"
    );
}

#[test]
fn refuses_parent_x_jacques_comments_that_would_be_dropped() {
    for parent in [
        PARENT.replace(
            "x-jacques:\n  extends: DESIGN.md",
            "x-jacques:\n  # resolver note\n  extends: DESIGN.md",
        ),
        PARENT.replace("extends: DESIGN.md", "extends: DESIGN.md # resolver note"),
    ] {
        let flattened = flatten_layered_design_sources(&[BASE.to_owned(), parent, LEAF.to_owned()]);
        assert!(!flattened.is_lossless());
        assert_eq!(
            flattened.report.diagnostics()[0].code,
            "JACQUES-DESIGN-FLATTEN-009"
        );
    }
}

#[test]
fn never_propagates_hostile_keys_into_layered_diagnostic_pointers() {
    let long_key = "x".repeat(300);
    for source in [
        "---\nx-jacques:\n  surface: web\ncomponents:\n  \"\\u001b[31m\":\n    modes:\n      dark: true\n---\n# Product\n".to_owned(),
        "---\nx-jacques:\n  surface: web\ncomponents:\n  \"\\u202e\":\n    modes:\n      dark: true\n---\n# Product\n".to_owned(),
        format!(
            "---\nx-jacques:\n  surface: web\ncomponents:\n  \"{long_key}\":\n    modes:\n      dark: true\n---\n# Product\n"
        ),
    ] {
        let inspection = inspect_layered_design_controls(&source);
        assert!(!inspection.report.is_valid());
        let diagnostic = &inspection.report.diagnostics()[0];
        assert_eq!(diagnostic.code, "JACQUES-DESIGN-FLATTEN-007");
        assert_eq!(diagnostic.pointer.as_deref(), Some("/frontmatter"));
        assert!(
            diagnostic
                .pointer
                .as_deref()
                .unwrap_or_default()
                .is_ascii()
        );
    }
}

#[test]
fn accepts_quoted_markers_and_inline_comments_as_plain_yaml_content() {
    let source = "---\ntagline: This is\n  > comparison\napostrophe: it's calm\nquoted: \"Fast & calm! * | >\" # comment & ! * | >\ncommand: printf x > out\nvalue: <<\nx-jacques:\n  surface: web\n---\n# Product\n";
    let inspection = inspect_layered_design_controls(source);
    assert!(inspection.report.is_valid());
    assert_eq!(
        inspection.controls.and_then(|controls| controls.surface),
        Some("web".to_owned())
    );
}

#[test]
fn refuses_disguised_flow_anchors_and_aliases_before_yaml_deserialization() {
    for source in [
        "---\nseed: [foo', &anchor [value], bar']\nx-jacques:\n  surface: web\n---\n# Product\n",
        "---\nfanout: [foo', *missing, *missing, bar']\nx-jacques:\n  surface: web\n---\n# Product\n",
    ] {
        let inspection = inspect_layered_design_controls(source);
        assert!(!inspection.report.is_valid());
        assert_eq!(
            inspection.report.diagnostics()[0].code,
            "JACQUES-DESIGN-FLATTEN-006"
        );
    }
}

#[test]
fn refuses_spaced_merge_keys_before_yaml_deserialization() {
    for source in [
        "---\n<< : { defaults: true }\nx-jacques:\n  surface: web\n---\n# Product\n",
        "---\nvalues: [<< : { defaults: true }]\nx-jacques:\n  surface: web\n---\n# Product\n",
    ] {
        let inspection = inspect_layered_design_controls(source);
        assert!(!inspection.report.is_valid());
        assert_eq!(
            inspection.report.diagnostics()[0].code,
            "JACQUES-DESIGN-FLATTEN-006"
        );
    }
}

#[test]
fn refuses_anchor_and_alias_after_a_yaml_document_marker() {
    assert!(has_unsafe_yaml_constructs(
        "--- &seed\nfanout: [*seed, *seed]\n"
    ));
    assert!(has_unsafe_yaml_constructs(
        "--- {\"seed\":&seed [value],\"fanout\":[*seed,*seed]}\n"
    ));
}

#[test]
fn refuses_bom_prefixed_adjacent_flow_anchor_and_alias_fanout() {
    assert!(has_unsafe_yaml_constructs(
        "\u{feff}{\"seed\":&seed [value],\"fanout\":[*seed,*seed]}\n"
    ));
}

#[test]
fn refuses_aliases_concealed_after_every_libyaml_line_break() {
    for line_break in ['\u{0085}', '\u{2028}', '\u{2029}'] {
        assert!(has_unsafe_yaml_constructs(&format!(
            "list:\n  - dummy{line_break}  - &seed [value]{line_break}  - *seed\n"
        )));
    }
}
