# JACQUES jacques toolkit

## Overview

JACQUES helps teams define, inspect, change, generate, and verify an application
interface system without surrendering source-of-truth control to a design tool,
agent, or framework.

The primary human task is:

> Starting from a repository with a JACQUES system, an author can understand its
> current design rules, propose one bounded change, preview its consequences,
> and obtain a validated, reviewable changeset before applying it.

## Brand expression

JACQUES should feel precise, calm, candid, and deliberately non-magical. It makes
authority, scope, uncertainty, side effects, and evidence visible. The product
avoids a visual language that implies an agent has completed work it only
previewed or planned.

## Colors and typography

Color distinguishes semantic status and groups related information, but never
stands alone for an essential meaning. Typography prioritizes current
repository state, blocking diagnostics, and the next safe action. Exact values
will be introduced as semantic presentation variables rather than raw source
constants.

## Layout, spacing, surfaces, elevation, and shapes

The current system status and the user's next safe action are primary. A
changeset must show its affected source contracts, generated artifacts,
diagnostics, evidence, and apply scope without forcing a user to infer them
from a diff alone.

## Motion and icons

Motion explains state change, loading, reordering, and confirmation without
masking unfinished work. Icons reinforce visible labels; an icon alone is not
the only means of understanding a required action or state.

## Components

JACQUES uses primitives for interaction mechanics, product patterns for recurring
workbench composition, and domain components for concepts specific to a system.
Component contracts own states, events, accessibility, responsive behavior,
and capability/deviation declarations. A component is promoted to a shared
layer only after demonstrated reuse.

## Content and language

Use direct language. Distinguish inspect, validate, plan, preview, apply,
generate, and release. Do not describe a planned, previewed, or generated
artifact as published, deployed, accepted, or complete.

## Interaction and state

Every mutable workflow visibly distinguishes:

1. Current persisted state.
2. Proposed change.
3. Validation result.
4. Preview or generated output.
5. Explicit apply operation.
6. Confirmation, conflict, or recovery state.

Optimistic UI may reflect local reversible preference changes. It must not
claim confirmation for repository mutation, external tool synchronization,
publishing, deployment, or any consequential action.

## Responsive and platform behavior

Presentation Studio adapts through capability profiles. A compact surface may
sequence system health, change packet, and evidence instead of presenting a
miniature desktop workbench. A companion mobile surface emphasizes review,
notification, and narrowly scoped inspection rather than full graph or source
editing.

## Accessibility

Primary actions use visible names, keyboard operation, clear focus, semantic
roles/states, and direct success/failure feedback. Diff and preview views must
have text alternatives. Screen-reader and text-scaling behavior are core
contract requirements rather than a later audit.

## Data-heavy and consequential interfaces

Diagnostics, policy status, generated-file manifests, and validation evidence
show source, freshness, severity, and actionable remediation. Applying a
changeset exposes exact repository scope and preconditions. No critical fact is
represented by color alone.

## Do's and don'ts

Do:

- make the next safe action and persisted state obvious;
- use stable diagnostic codes and explain remediation;
- preserve work through failures and make recovery explicit;
- keep human-owned and generated code boundaries visible.

Do not:

- hide an essential change behind an unlabeled icon or menu;
- treat screenshots, agent output, or a running preview as canonical;
- overwrite human-owned code;
- imply success without deterministic evidence or explicit confirmation.

## Source-of-truth references

- docs/JACQUES-SPEC.md is the product specification.
- docs/BUILD-PLAN.md is the delivery plan.
- jacques.yaml identifies the JACQUES workspace.
- design/presentation/registry.yaml is the provisional canonical registry for
  exact semantic presentation values.
- Canonical contracts and generated artifacts will live in design/, contracts/,
  and schemas/ as their versioned formats are implemented.
