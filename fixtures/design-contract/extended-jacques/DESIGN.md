---
version: alpha
name: JACQUES Exchange Fixture
description: Exact fixture for a bounded DESIGN.md exchange profile.
colors:
  primary: "#102b3a"
  accent: "#0e7490"
typography:
  body-md:
    fontFamily: Inter
    fontSize: 16px
    fontWeight: 400
    lineHeight: 1.5
rounded:
  md: 8px
spacing:
  md: 16px
components:
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.accent}"
foreign-tool:
  retain: only-in-extended
  nested:
    - exact
    - untouched
x-jacques:
  presentationRegistry: design/presentation/registry.yaml
  surface: web
  purpose: fixture-only
---
# JACQUES Exchange Fixture

## Overview

This Markdown rationale must remain byte-for-byte intact across the extended
profile and untouched by strict frontmatter projection.

## Colors

The standard color tokens describe the fixture's portable visual values.

## Custom rationale

This unknown Markdown section remains outside the strict frontmatter contract.
