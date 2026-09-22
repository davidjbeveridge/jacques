# Jacques

## Exhaustive Product, Architecture, Design-System, and SDLC Specification

---

# 0. Document authority

This document is the authoritative master specification for the Jacques, referred to throughout as **JACQUES**.

`jacques` is the provisional command and binary name. The final product name may change without changing the architecture.

This specification supersedes all prior drafts and incorporates their requirements across:

- Brand and media-system derivation
- Product and application design systems
- Visual design
- Content design
- Interaction design
- UX design
- Frontend architecture
- State management
- Accessibility
- Responsive behavior
- Component development
- Design-system evolution
- Agent skills
- Agent harnesses
- MCP interfaces
- Developer tooling
- Repository integration
- Deterministic validation
- CI and deployment
- Cross-platform implementation
- Design-tool interoperability
- Multi-repository coordination
- Testing of the toolkit itself

Implementation may be sequenced, but the committed product scope is the complete system described here.

## 0.1 Normative language

The terms below have specific meanings:

- **MUST**: required for conformance.
- **MUST NOT**: prohibited.
- **SHOULD**: the default; deviations require a concrete reason.
- **SHOULD NOT**: normally prohibited; deviations require a concrete reason.
- **MAY**: optional.
- **CANONICAL**: the authoritative persisted representation.
- **GENERATED**: derived from a canonical artifact and not manually maintained.
- **PREVIEW**: temporary development state that is not canonical.
- **SURFACE**: a specific application or media implementation, such as a web app, iOS app, Android app, documentation site, or email system.
- **SYSTEM**: a design system, brand system, application UI system, or related governed interface system.

---

# 1. Executive summary

JACQUES is a toolkit for designing, building, evolving, and validating world-class application interfaces through an AI-first software-development lifecycle.

It is not one frontend framework, one component library, one design tool, one agent, or one repository layout.

JACQUES provides:

```text
One deterministic Rust engine
One native binary
One local development daemon
One MCP server
One Presentation Studio
One repository protocol
One universal DESIGN.md entry point
One top-level orchestration skill
Six focused specialist skills
One installable Codex-first plugin
One deterministic CI command
A surface-adapter protocol
A design-source adapter protocol
An external-skill capability protocol
```

JACQUES supports:

- React
- Vue
- Solid
- Svelte
- React Native
- SwiftUI
- Jetpack Compose
- Compose Multiplatform where compatible
- Tauri applications using supported web surfaces

JACQUES integrates with or exchanges design context with:

- Affinity Studio
- Penpot
- Figma
- Google Stitch through `DESIGN.md`
- Claude design workflows
- Codex browser and design workflows
- Codex Sites
- Cursor Design Mode
- GitHub Copilot Plan and Agent modes
- Screenshots
- HTML captures
- SVG, PDF, PNG, and other ordinary assets
- User-provided skills
- Existing agent harnesses

The user experience has two primary control surfaces:

1. **The top-level agent skill**, for conversational design and development.
2. **Presentation Studio**, for live visual inspection and tuning.

The CLI is the stable execution interface beneath those surfaces. It is available to advanced users, agents, CI, scripts, and integrations, but it is not the primary control surface for ordinary users.

---

# 2. Product goals

JACQUES MUST optimize for:

1. Excellent user interfaces
2. Simple and understandable application code
3. Minimal architectural complexity
4. Human-readable application output
5. Strong visual consistency
6. Strong interaction consistency
7. Accessible interfaces
8. Responsive and adaptive interfaces
9. Cross-platform consistency without forcing identical renderers
10. Explicit state ownership
11. Truthful optimistic interaction
12. Production-grade error and recovery behavior
13. Low control and visual clutter
14. Centralized presentation control
15. Brand consistency across media
16. Application-specific usability
17. Agent-friendly repository architecture
18. Human-reviewable implementation
19. Deterministic enforcement of known quality rules
20. Incremental adoption
21. Framework preservation
22. Repository-topology independence
23. Replaceable third-party dependencies
24. Support for naive vibe-coding users
25. Support for advanced low-level users
26. Safe design-system evolution
27. Safe cross-repository contribution
28. Local and cloud development
29. Fast feedback
30. Reproducible builds and generated artifacts
31. Interoperability with existing and future design tools
32. Independence from paid design-tool APIs
33. Independence from one coding-agent vendor
34. Independence from one CI or source-control provider

---

# 3. Non-goals

JACQUES MUST NOT become:

- A mandatory all-in-one agent harness
- A replacement for every existing agent harness
- A universal frontend framework
- A universal runtime component library
- A generic arbitrary-CSS theme engine
- A user-facing page builder
- A Figma replacement
- An Affinity replacement
- A Penpot replacement
- A general-purpose vector editor
- A general-purpose design canvas
- A mandatory hosted SaaS service
- A central runtime service every application must contact
- An LLM-dependent required CI gate
- A proprietary source format that traps design data
- A system that forces identical code across platforms
- A system that forces one repository layout
- A system that forces one package manager
- A system that forces one backend architecture
- A system that forces a complete rewrite
- A system that publishes every component as a shared package
- A system that creates abstractions before reuse is demonstrated
- A system that hides all controls in menus
- A system that turns every interface into cards
- A system that treats visual screenshots as the canonical design source
- A system that lets an agent silently rewrite the design system
- A system that permits arbitrary repository writes through MCP
- A system that exposes developer tooling in production
- A system that requires Figma or paid MCP usage

---

# 4. Governing principles

## 4.1 Simplicity

When two approaches are reasonable, choose the one with:

- Fewer dependencies
- Fewer concepts
- Fewer layers
- Less indirection
- Less configuration
- Less generated code
- More ordinary HTML
- More ordinary TypeScript
- More ordinary CSS
- More native platform behavior
- More explicit data
- More readable feature code

Two clear implementations are often better than one highly configurable abstraction.

## 4.2 The system owns presentation

Feature code supplies:

- Meaning
- Content
- Semantic state
- User intent
- Behavior

The interface system supplies:

- Visual treatment
- Layout
- Spacing
- Typography
- Color
- Icon mapping
- Density
- Responsive composition
- Interaction presentation
- Accessibility plumbing

Feature agents compose approved decisions. They do not design every screen from scratch.

## 4.3 Content, behavior, state, and presentation are distinct

```text
Content:
  What the user is told

Behavior:
  What the application does

Semantic state:
  What the current condition means

Presentation:
  How content, behavior, and state appear
```

These concerns MUST remain independently changeable.

## 4.4 Brand and application design are related but not identical

The higher-level brand system governs cross-media identity.

The application presentation system governs how that identity is expressed in interactive software.

The application MAY diverge from an upstream brand default when required by:

- Accessibility
- Data density
- Focus visibility
- Interaction clarity
- Platform conventions
- Trading safety
- Responsive behavior
- Touch behavior
- Error clarity

Such divergence MUST be explicit and documented.

## 4.5 Every intentional presentation choice is represented

Every shared intentional presentation decision MUST be one of:

1. A semantic presentation variable
2. A controlled presentation recipe
3. A documented implementation invariant

No shared visual decision should exist only as an unexplained value in a CSS file.

## 4.6 Determinism before agent judgment

Anything that can be validated deterministically SHOULD be validated deterministically.

Agent or human judgment is reserved for:

- New visual hierarchy
- Overall polish
- Product appropriateness
- New interaction design
- Abstraction quality
- Whether a control should exist
- Whether a composition feels coherent

## 4.7 Preview is not persistence

A temporary Presentation Studio or MCP change is not canonical.

Repository mutation requires an explicit persistence operation.

## 4.8 One engine, multiple surfaces

The CLI, MCP server, Presentation Studio, CI, and agent skills MUST use the same deterministic engine and canonical contracts.

Do not implement separate logic for humans and agents.

---

# 5. Source-of-truth hierarchy

JACQUES MUST preserve a clear hierarchy of authority.

```text
Higher-Level Brand and Media System
        ↓
Versioned Brand Contract
        ↓
Application or Surface DESIGN.md
        ↓
Application Presentation Registry
        ↓
Component and Interaction Contracts
        ↓
Feature UI Change Packets
        ↓
Generated Platform Bindings
        ↓
Application Implementations
        ↓
Screenshots, tests, and review evidence
```

## 5.1 Authority matrix

| Concern | Canonical authority |
|---|---|
| Cross-media brand identity | Brand contract |
| Broad application design intent | `DESIGN.md` |
| Exact application presentation values | Presentation registry |
| Component behavior and API | Component contract |
| Feature-specific UX intent | UI change packet |
| Repository and surface topology | Workspace manifest |
| Resolved dependency graph | JACQUES lockfile |
| Implementation | Source code |
| Generated platform values | Generated outputs |
| Visual evidence | Screenshots and review bundles |
| Agent workflow | Skills and harness integration |
| Mechanical correctness | Deterministic checks |

## 5.2 Artifacts that are not canonical

These MUST NOT be treated as source of truth:

- Temporary Presentation Studio overrides
- Temporary MCP previews
- Screenshots
- Visual-regression baselines
- Figma files
- Penpot files
- Affinity files
- Stitch output
- Claude-generated prototypes
- Codex Sites deployments
- Cursor runtime edits
- Copilot plans
- Generated CSS
- Generated Swift
- Generated Kotlin
- Generated TypeScript
- The current rendered DOM

These are inputs, outputs, proposals, or evidence.

---

# 6. Canonical artifact model

JACQUES uses a deliberately small set of canonical artifact types.

## 6.1 `jacques.yaml`

The workspace manifest describes:

- Repository role
- Repository topology
- Design-system ownership
- Surface locations
- Framework adapters
- Design sources
- Brand source
- Commands
- CI behavior
- Skill bindings
- Policy profile
- Cross-repository relationships
- Generated-output paths
- Runtime-bridge configuration

## 6.2 `jacques.lock.json`

The generated lockfile records:

- Resolved systems
- Resolved repository references
- Package versions
- Contract versions
- Adapter versions
- Brand snapshot hash
- Presentation registry hash
- Consumer relationships
- Compatible surface versions
- Last successful synchronization

The lockfile SHOULD be committed.

It MUST NOT be manually edited.

## 6.3 `DESIGN.md`

`DESIGN.md` is the universal human- and agent-readable design entry point.

It contains:

- Broad design intent
- Brand expression
- Visual principles
- Content principles
- Interaction principles
- Responsive behavior
- Accessibility
- Data-presentation rules
- Component philosophy
- Do’s and don’ts
- Pointers to deeper canonical contracts

It SHOULD support a Google Stitch-compatible core profile.

It MAY include namespaced JACQUES extensions.

## 6.4 Brand contract

The brand contract contains:

- Brand colors
- Brand typography
- Brand assets
- Icon character
- Motion character
- Illustration guidance
- Photography guidance
- Voice and tone
- Cross-media semantic roles
- Provenance
- Version
- Source identifier
- Content hash

DTCG-compatible token export SHOULD be supported.

## 6.5 Presentation registry

The presentation registry contains:

- Semantic presentation variable definitions
- Current values
- Brand-derived values
- Application overrides
- Constraints
- Modes
- Capability profiles
- Component relationships
- Generated-output mappings
- Developer-editability metadata

## 6.6 UI change packet

A UI change packet describes a feature or flow change.

It includes:

- Desired user outcome
- Audience
- Current problem
- Information hierarchy
- Content requirements
- User flow
- States
- Interactions
- Responsive behavior
- Accessibility
- Data and state requirements
- Existing components
- New component candidates
- Presentation changes
- Affected surfaces
- Risks
- Acceptance criteria
- Approval status

## 6.7 Component contract

A component contract describes:

- Semantic name
- Ownership
- Layer
- Purpose
- Content API
- Behavior API
- States
- Events
- Accessibility
- Responsive behavior
- Platform behavior
- Required fixtures
- Presentation variables consumed
- Implementations
- Consumers
- Version
- Deprecation status

## 6.8 Review bundle

A review bundle contains:

- Change packet
- Implementation plan
- Code diff
- Presentation diff
- Component-contract diff
- Before screenshots
- After screenshots
- Visual diffs
- Accessibility report
- Overflow report
- Content-quality report
- Responsive report
- Consumer-impact report
- External skill findings
- Final review verdict

## 6.9 Adapter descriptor

An adapter descriptor declares:

- Adapter ID
- Adapter version
- Protocol version
- Capabilities
- Supported frameworks or tools
- Required executables
- Read paths
- Write paths
- Commands
- Conformance status

## 6.10 Skill descriptor

A skill descriptor MAY declare:

- Skill name
- Capabilities provided
- Inputs accepted
- Outputs produced
- Mutation behavior
- Ordering requirements
- Host requirements
- Fallback skill

Skills without descriptors remain usable through their ordinary names and descriptions.

---

# 7. `DESIGN.md` specification

## 7.1 Purpose

Every participating product or design system SHOULD have a root `DESIGN.md`.

Agents MUST read the nearest applicable resolved `DESIGN.md` before significant UI work.

## 7.2 Compatibility

JACQUES SHOULD preserve compatibility with the public `DESIGN.md` format used by Google Stitch.

JACQUES MUST avoid redefining the standard fields.

JACQUES extensions SHOULD use:

```yaml
x-jacques:
  ...
```

JACQUES MAY add additional Markdown sections beyond the compatible core.

## 7.3 Ownership inside the file

The file has two ownership regions:

1. **Structured frontmatter**
   - Generated or synchronized from the presentation registry
   - Machine validated
   - Not manually edited unless explicitly imported and reconciled

2. **Markdown rationale**
   - Human- and agent-maintained
   - Reviewed as design documentation
   - May include product-specific design principles

## 7.4 Required broad sections

A JACQUES `DESIGN.md` SHOULD include:

```text
Overview
Brand expression
Colors
Typography
Layout
Spacing
Surfaces and elevation
Shapes
Motion
Icons
Components
Content and language
Interaction and state
Responsive and platform behavior
Accessibility
Data-heavy interfaces
Financial and consequential actions
Do’s and don’ts
Source-of-truth references
```

## 7.5 Layered design files

JACQUES MUST support scoped design files:

```text
/DESIGN.md
/apps/web/DESIGN.md
/apps/mobile/DESIGN.md
/apps/macos/DESIGN.md
/features/trading/DESIGN.md
```

A scoped file MAY declare:

```yaml
x-jacques:
  extends: ../../DESIGN.md
  surface: swiftui
```

JACQUES MUST support flattening a layered design contract for external tools.

## 7.6 Strict and extended exports

JACQUES MUST support:

```bash
jacques design contract export --profile strict-stitch
jacques design contract export --profile extended-jacques
jacques design contract flatten --surface web
jacques design contract export --target dtcg
```

- `strict-stitch` emits only compatible standard fields.
- `extended-jacques` includes namespaced JACQUES metadata.
- `flatten` resolves inheritance, modes, profiles, and mappings.
- `dtcg` exports portable design tokens.

## 7.7 Drift detection

CI MUST detect drift between:

- `DESIGN.md` frontmatter
- Presentation registry
- Brand contract
- Generated platform outputs

---

# 8. Default repository structure

Repository structure may vary. The following is a recommended layout, not a mandatory monorepo shape.

```text
jacques.yaml
jacques.lock.json
DESIGN.md
AGENTS.md

design/
  brand/
    brand.dtcg.json
    snapshot.json

  presentation/
    variable-definitions.yaml
    values.yaml
    brand-mappings.yaml

    modes/
      compact.yaml
      high-contrast.yaml
      reduced-motion.yaml

    profiles/
      authoring.yaml
      compact.yaml
      companion.yaml

  components/
    button.yaml
    dialog.yaml
    data-table.yaml

  changes/
    improve-strategy-results.yaml

  reviews/
    .gitkeep

src/
  app/
  features/

  presentation/
    generated/

  ui/
    foundations/
    icons/
    primitives/
    layout/
    patterns/
    dev/

.jacques/
  cache/
  sessions/
  previews/
  captures/
```

## 8.1 Worktree-local state

Temporary state MUST remain worktree-local:

```text
.jacques/cache/
.jacques/sessions/
.jacques/previews/
```

These paths SHOULD be ignored by Git.

JACQUES MUST NOT depend on hidden global mutable state for repository operations.

---

# 9. Repository topology support

JACQUES MUST support all of the following.

## 9.1 Embedded design system

```text
application repository
  └── src/ui
```

No package publication is required.

## 9.2 Monorepo workspace design system

```text
repository
  ├── packages/ui
  ├── apps/web
  ├── apps/desktop
  └── apps/mobile
```

JACQUES follows workspace dependencies.

## 9.3 Separate design-system repository

```text
design-system repository
        ↓ package or contract release
consumer repositories
```

JACQUES supports contribution packets, compatibility checks, and consumer updates.

## 9.4 Separate repository per surface

```text
web repository
ios repository
android repository
desktop repository
```

The repositories share contracts, presentation semantics, or released packages without sharing all implementation code.

## 9.5 Mixed topology

A project MAY use:

- External foundations and primitives
- Embedded application patterns
- Feature-local domain components
- Separate native implementations

## 9.6 Microfrontends

For microfrontends:

- The host owns the global presentation contract.
- Remotes declare compatible contract versions.
- Domain components remain local.
- Shared design packages are versioned.
- Runtime mutable central services are avoided.
- Host and remotes agree on semantic CSS-variable or native-binding contracts.
- Compatibility is checked before deployment.

## 9.7 Backend topology

JACQUES MUST remain independent of whether the backend is:

- Monolithic
- Service-oriented
- Microservice-based
- Serverless
- Local
- Cloud-hosted

JACQUES needs only:

- Data contracts
- State ownership
- Error semantics
- Freshness semantics
- Application start and test commands

---

# 10. Workspace manifest

A representative manifest:

```yaml
schemaVersion: 1

project:
  id: optionlab
  workflowMode: guided
  policyProfile: strict-simple

repository:
  role: mixed

brand:
  source:
    type: local
    path: design/brand/snapshot.json

designContract:
  path: DESIGN.md

presentation:
  definitions: design/presentation/variable-definitions.yaml
  values: design/presentation/values.yaml
  brandMappings: design/presentation/brand-mappings.yaml
  generatedRoot: src/presentation/generated

systems:
  - id: application-ui
    kind: design-system
    location:
      type: workspace
      path: packages/ui

surfaces:
  - id: web
    kind: web
    adapter: react
    root: apps/web
    consumes:
      - application-ui

    commands:
      dev: pnpm dev
      build: pnpm build
      test: pnpm test

  - id: desktop
    kind: tauri
    adapter: react
    root: apps/desktop
    consumes:
      - application-ui

  - id: ios
    kind: native
    adapter: swiftui
    root: apps/ios
    consumes:
      - application-ui-contracts

  - id: android
    kind: native
    adapter: compose
    root: apps/android
    consumes:
      - application-ui-contracts

designSources:
  - id: affinity-brand
    adapter: affinity
    root: design/affinity

  - id: penpot-product
    adapter: penpot
    optional: true

  - id: figma-product
    adapter: figma
    optional: true

skills:
  bindings:
    review.novice-usability:
      prefer:
        - interface-intuition-audit
      fallback:
        - jacques-review

policies:
  newTailwind: prohibited
  rawUserFacingValues: prohibited
  arbitraryCssThroughMcp: prohibited
  generatedFileEdits: prohibited

ci:
  command: jacques check --ci
```

---

# 11. System architecture

```text
Agent conversation
        ↓
Top-level orchestration skill
        ↓
Specialist skills and external skills
        ↓
MCP tools and resources
        ↓
Rust deterministic engine
        ↕
Presentation Studio
        ↕
Runtime surface bridges
        ↓
Application repositories and design-system repositories
        ↓
CI, builds, tests, and deployment
```

## 11.1 Minimal product inventory

The complete system consists of:

```text
1 Rust engine
1 native binary
1 local daemon
1 MCP server
1 Presentation Studio
1 repository protocol
1 top-level orchestration skill
6 specialist skills
1 installable plugin
1 deterministic CI command
1 surface-adapter protocol
7 first-party surface adapters
1 design-source protocol
First-party design-source adapters
1 external-skill capability protocol
```

## 11.2 No duplicate logic

The following MUST use the same engine:

- CLI
- MCP server
- Presentation Studio
- CI
- Harness integration
- Repository persistence
- Presentation validation
- Component promotion
- Design synchronization

---

# 12. Implementation technology

## 12.1 Deterministic kernel

The kernel MUST be implemented in Rust.

It includes:

- CLI
- Repository discovery
- Workspace graph
- Schema parsing
- Contract validation
- Presentation resolution
- Code and binding generation
- Component indexing
- Dependency analysis
- Change-impact analysis
- Git integration
- Safe persistence
- Dev daemon
- MCP server
- Adapter host
- CI check engine
- Design-source synchronization
- Test-fixture orchestration

## 12.2 Presentation Studio

The first-party Presentation Studio SHOULD use:

- SolidJS
- TypeScript
- CSS Modules
- Generated semantic presentation variables
- No Tailwind
- No runtime CSS-in-JS

The Studio implementation framework is not part of the public protocol.

The compiled Studio SHOULD be embedded in or served by the Rust binary.

## 12.3 Runtime bridge packages

First-party bridge packages:

```text
@jacques/react
@jacques/vue
@jacques/solid
@jacques/svelte
@jacques/react-native

JACQUESSwiftUI
jacques-compose
```

These packages provide:

- Runtime registration
- Inspection metadata
- Development preview application
- Profile selection
- Studio connection
- Fixture-host integration

They MUST NOT become universal application component libraries.

## 12.4 One binary

The primary binary is:

```text
jacques
```

It exposes:

```bash
jacques
jacques serve
jacques mcp
jacques check
```

No separate global daemon is required for ordinary use.

---

# 13. Rust workspace architecture

```text
crates/
  jacques-core/
  jacques-schema/
  jacques-workspace/
  jacques-presentation/
  jacques-components/
  jacques-design/
  jacques-checks/
  jacques-git/
  jacques-adapter-api/
  jacques-adapter-host/
  jacques-daemon/
  jacques-mcp/
  jacques-cli/

adapters/
  react/
  vue/
  solid/
  svelte/
  react-native/
  swiftui/
  compose/

studio/
  presentation-studio/

bindings/
  react/
  vue/
  solid/
  svelte/
  react-native/

swift/
  JACQUESSwiftUI/

kotlin/
  jacques-compose/

skills/
  jacques/
  jacques-bootstrap/
  jacques-design/
  jacques-plan/
  jacques-implement/
  jacques-evolve/
  jacques-review/
```

Crate boundaries are internal.

Users install the relevant binary, plugin, and surface bridge.

---

# 14. Adapter architecture

## 14.1 Built-in and external adapters

Built-in adapters MAY be compiled into the Rust binary.

Third-party adapters MUST be supported through a versioned external process protocol.

The external protocol SHOULD use:

- Structured JSON messages
- Standard input and output
- Explicit capability negotiation
- Schema-version negotiation
- Declared read and write paths
- Deterministic output
- No arbitrary shell execution from tool payloads

## 14.2 Surface-adapter contract

Conceptually:

```rust
trait SurfaceAdapter {
    fn detect(&self, workspace: &Workspace) -> DetectionResult;

    fn inspect(
        &self,
        surface: &SurfaceDefinition
    ) -> Result<SurfaceInspection>;

    fn index_components(
        &self,
        surface: &SurfaceDefinition
    ) -> Result<ComponentIndex>;

    fn generate_presentation_bindings(
        &self,
        profile: &ResolvedPresentationProfile
    ) -> Result<GeneratedArtifacts>;

    fn install_dev_bridge(
        &self,
        surface: &SurfaceDefinition
    ) -> Result<PatchPlan>;

    fn validate_static_structure(
        &self,
        surface: &SurfaceDefinition
    ) -> Result<ValidationReport>;

    fn build_fixture_plan(
        &self,
        contract: &ComponentContract
    ) -> Result<FixturePlan>;

    fn capture_plan(
        &self,
        target: &CaptureTarget
    ) -> Result<CapturePlan>;

    fn test_plan(
        &self,
        surface: &SurfaceDefinition
    ) -> Result<TestPlan>;
}
```

## 14.3 Adapter conformance baseline

Every surface adapter MUST support:

- Framework detection
- Surface-root detection
- Component indexing
- Design-system ownership detection
- Import-boundary validation
- Presentation binding generation
- Development preview override application
- Component inspection
- Fixture planning
- Screenshot planning
- Static validation
- Native or framework build invocation
- Generated-file validation
- Idempotent installation
- Safe failure when unsupported

---

# 15. Supported application surfaces

Full product scope includes all listed adapters.

## 15.1 React

Support:

- React DOM applications
- Common routing systems
- Vite
- Next.js where compatible with client runtime inspection
- Tauri-hosted React applications
- CSS Modules
- Private Ark UI wrappers
- Existing state and data libraries

## 15.2 Vue

Support:

- Vue 3
- Composition API
- Vite
- Nuxt where compatible
- Tauri-hosted Vue applications
- CSS Modules or scoped styles under policy
- Private Ark UI wrappers where supported

## 15.3 Solid

Support:

- SolidJS
- Vite
- SolidStart where compatible
- Tauri-hosted Solid applications
- CSS Modules
- Private Ark UI wrappers

## 15.4 Svelte

Support:

- Svelte
- SvelteKit where compatible
- Vite
- Tauri-hosted Svelte applications
- CSS Modules or scoped component styles under policy
- Private headless interaction primitives

## 15.5 React Native

Support:

- React Native
- Expo where present
- Native navigation
- Native accessibility
- Typed presentation objects
- Development inspection bridge
- Fixture host
- Screenshot testing
- Platform-specific component implementations

Browser CSS architecture MUST NOT be forced into React Native.

## 15.6 SwiftUI

Provide a Swift package containing:

- Typed semantic presentation values
- Color resolution
- Typography resolution
- Spacing and shape values
- Environment integration
- Semantic modifiers
- Component inspection metadata
- Presentation Studio bridge
- Fixture host
- Snapshot helpers
- Accessibility helpers

Application components remain application- or design-system-owned.

## 15.7 Compose

Provide a Kotlin package containing:

- Typed semantic presentation values
- `CompositionLocal` integration
- Semantic modifiers
- Component inspection metadata
- Presentation Studio bridge
- Fixture host
- Screenshot helpers
- Accessibility helpers

Material components MAY be used privately where appropriate.

Material MUST NOT define the application’s public component architecture.

## 15.8 Tauri

Tauri is treated as a platform shell around a supported web surface.

JACQUES MUST support:

- Shared web renderer
- Desktop-specific profile
- Native window and menu adapters
- Platform capability inspection
- Desktop screenshot and smoke testing
- Separate macOS and Windows baselines where required

---

# 16. Cross-platform contract rule

JACQUES shares contracts before it shares implementation.

The cross-platform invariant includes:

- Product vocabulary
- Content models
- Semantic action definitions
- State transitions
- Component contracts
- Presentation-variable meanings
- Accessibility requirements
- Responsive intent
- Fixtures
- Analytics vocabulary
- Review criteria

Platform implementations MAY differ in:

- Navigation
- Menus
- Gestures
- Touch behavior
- Keyboard behavior
- Window management
- Native controls
- Safe areas
- Platform permissions
- Information density
- Background behavior

“One architecture” does not mean “one identical component tree.”

---

# 17. Design-source adapter architecture

Conceptually:

```rust
trait DesignSourceAdapter {
    fn detect(
        &self,
        workspace: &Workspace
    ) -> Result<Vec<DesignSource>>;

    fn inspect(
        &self,
        source: &DesignSource
    ) -> Result<DesignInspection>;

    fn import_context(
        &self,
        request: &DesignImportRequest
    ) -> Result<DesignContext>;

    fn export_assets(
        &self,
        request: &AssetExportRequest
    ) -> Result<AssetExportResult>;

    fn compare(
        &self,
        source: &DesignSource,
        repository: &RepositoryDesignState
    ) -> Result<DesignDiff>;

    fn create_change_packet(
        &self,
        source: &DesignSource
    ) -> Result<UiChangePacket>;
}
```

## 17.1 Required first-party adapters

JACQUES MUST include:

- Running application
- Screenshot or image
- HTML capture
- Generic SVG
- Generic PDF
- Generic structured design manifest
- Affinity
- Penpot
- Figma
- Stitch `DESIGN.md`
- Generic MCP design source

## 17.2 Adapter integration methods

A design adapter MAY use:

- Native API
- MCP
- File export and import
- Sidecar manifest
- Browser automation
- Manual export
- Clipboard
- Structured screenshots

No design workflow may require a paid API.

---

# 18. Design-tool strategy

## 18.1 Default tool roles

| Need | Preferred default |
|---|---|
| Brand assets and vector editing | Affinity Studio |
| Raster editing and compositing | Affinity Studio |
| Publication and layout assets | Affinity Studio |
| UI flows and interactive prototypes | Penpot |
| Collaborative UI design | Penpot |
| Repository truth | JACQUES contracts and source code |
| Live implementation tuning | Presentation Studio |
| Fast visual exploration | Stitch, Claude, Codex, or other available tools |
| Running interface critique | JACQUES review skills and external review skills |

## 18.2 Figma

Figma is supported but optional.

Core workflows MUST remain functional without:

- Figma MCP
- Paid Figma seats
- Figma APIs
- Figma-hosted design tokens

## 18.3 Penpot

Penpot SHOULD be the default integrated UI-design and prototyping alternative where a free or self-controlled workflow is desired.

The Penpot adapter SHOULD support:

- Components
- Pages
- Tokens
- Layouts
- Flows
- Asset export
- Controlled import
- Design comparison
- Change-packet generation

## 18.4 Affinity Studio

Affinity is first-class for:

- Brand assets
- Logos
- Icons
- Illustration
- Raster assets
- Publication layouts
- Visual exploration
- Exported application assets

Native Affinity documents may be treated as opaque source files.

A sidecar manifest MUST provide semantic identity and expected exports.

Example:

```yaml
schemaVersion: 1

source:
  file: ../sources/brand-system
  application: affinity

assets:
  - id: brand.logo.primary
    sourceName: Primary Logo
    semanticRole: brand-mark

    exports:
      - format: svg
        path: ../exports/svg/logo-primary.svg

      - format: png
        scale: 2
        path: ../exports/png/logo-primary@2x.png
```

The Affinity adapter MUST support:

```bash
jacques design inspect affinity
jacques design package affinity
jacques design import affinity
jacques design validate affinity
jacques design diff affinity
jacques design watch affinity
```

It MUST validate exported assets for:

- Expected semantic ID
- File type
- Dimensions
- View box
- Fonts
- Duplicate IDs
- Unexpected raster embedding
- Unexpected raw colors
- Missing variants
- File hash
- Accessibility metadata where applicable

Direct Affinity automation MAY be added if a stable supported interface exists.

Core Affinity support MUST NOT depend on direct proprietary automation.

## 18.5 Stitch

Stitch interop SHOULD use:

- Strict `DESIGN.md`
- DTCG token exports
- UI change packets
- Screenshots
- Explicit import and reconciliation

Stitch output MUST NOT overwrite the presentation registry directly.

## 18.6 Claude design workflows

Claude design workflows MAY consume:

- `DESIGN.md`
- DTCG tokens
- Change packets
- Screenshots
- Component gallery
- Brand assets
- Component contracts

Output is treated as a design proposal or prototype.

## 18.7 Codex design workflows

Codex integrations MAY use:

- Browser annotations
- Runtime component selection
- Screenshots
- Generated mockups
- Sites prototypes
- Design and review skills
- MCP presentation tools

Runtime style suggestions MUST be translated into semantic presentation changes rather than persisted as arbitrary CSS.

## 18.8 Cursor Design Mode

Cursor runtime selection MAY be enhanced through development metadata:

```html
data-ui-component="Button"
data-ui-contract="button"
data-ui-inspection-id="strategy-run"
data-ui-presentation="action.primary"
```

Cursor remains a control surface, not a source of truth.

## 18.9 GitHub Copilot

Copilot Plan mode MAY consume:

- `DESIGN.md`
- UI change packet
- Component contracts
- Workspace inspection

Copilot Agent mode MAY implement approved plans.

Deterministic JACQUES checks remain the correctness gate.

---

# 19. Vendor capability model

JACQUES MUST model external tools by capabilities rather than assuming one tool owns the entire SDLC.

Example:

```yaml
adapters:
  stitch:
    provides:
      - design.visual-generate
      - design.flow-prototype
      - design.import-contract
      - design.export-contract

  penpot:
    provides:
      - design.visual-edit
      - design.flow-prototype
      - design.component-model
      - design.token-model

  affinity:
    provides:
      - design.vector-edit
      - design.raster-edit
      - design.asset-export

  cursor-design-mode:
    provides:
      - design.runtime-select
      - design.runtime-annotate

  codex-browser:
    provides:
      - design.runtime-select
      - design.runtime-annotate
      - design.live-style-preview

  github-copilot:
    provides:
      - plan.implementation
      - implement.code
```

Possible capabilities include:

```text
design.discovery
design.visual-generate
design.visual-edit
design.vector-edit
design.raster-edit
design.flow-prototype
design.component-model
design.token-model
design.import-contract
design.export-contract
design.codebase-ingest
design.runtime-select
design.runtime-annotate
design.live-style-preview
plan.implementation
implement.code
review.visual
review.accessibility
deploy.prototype
```

---

# 20. Brand contract and derivation

## 20.1 Brand snapshot

The repository MUST use a versioned brand snapshot or contract.

The application MUST NOT require a production network call to obtain its brand configuration.

## 20.2 Application mappings

Application presentation variables derive from brand semantics through explicit mappings.

Example:

```text
brand.color.accent.primary
        ↓
action.primary.background

brand.color.neutral.950
        ↓
text.primary

brand.type.family.ui
        ↓
type.body.family
        ↓
type.label.family
```

Application components MUST consume application variables, not raw brand primitives.

## 20.3 Application overrides

An override MUST record:

- Variable ID
- Brand-derived value
- Application value
- Reason
- Date
- Optional decision-record link

## 20.4 Synchronization

A brand synchronization operation MUST:

1. Load the new brand contract.
2. Compare it with the current snapshot.
3. Preserve approved application overrides.
4. Resolve newly inherited values.
5. Report affected application variables.
6. Validate contrast and constraints.
7. Generate a reviewable diff.
8. Require explicit persistence.

---
# 21. Presentation-variable model

## 21.1 Definition

A presentation variable is a semantic, domain-oriented representation of an intentional presentation choice.

Prefer:

```text
action.primary.background
action.primary.foreground
control.height.default
field.label.color
surface.panel.separation
layout.page.inlinePadding
table.row.density
status.warning.emphasis
environment.live.prominence
motion.overlay.duration
```

Avoid:

```text
blue.500
gray.700
padding.4
radius.2
shadow.3
```

## 21.2 What must become a variable

A shared value MUST become a presentation variable when changing it would reasonably be a:

- Brand decision
- Visual-design decision
- Density decision
- Typography decision
- Layout decision
- Surface decision
- Responsive decision
- Motion decision
- Data-presentation decision

## 21.3 What remains an invariant

Mechanical implementation details MAY remain in code:

```text
display: inline-flex
position: relative
box-sizing: border-box
semantic element choice
focus trap
logical DOM order
ARIA association
```

## 21.4 Variable definition

Conceptually:

```ts
interface PresentationVariableDefinition {
  id: string;
  domain: string;
  label: string;
  description: string;

  kind:
    | "color"
    | "length"
    | "number"
    | "font-family"
    | "font-size"
    | "font-weight"
    | "line-height"
    | "duration"
    | "easing"
    | "shadow"
    | "enum"
    | "boolean"
    | "icon-role";

  ownership:
    | "brand-derived"
    | "application-owned"
    | "application-override";

  derivesFrom?: string;
  defaultValue?: unknown;

  editableInDev: boolean;
  allowedScopes: string[];
  allowedModes: string[];

  constraints?: PresentationConstraint[];
  affects?: string[];
}
```

## 21.5 Variable categories

Initial domains:

- Brand mapping
- Canvas
- Surface
- Text
- Typography
- Layout
- Action
- Control
- Field
- Navigation
- Panel
- Table
- Status
- Overlay
- Motion
- Focus
- Data visualization
- Environment

## 21.6 Recipes

Some choices are categorical recipes:

```text
panel.separation = border | tonal | raised
toolbar.compactMode = labeled | icon | overflow
field.labelPlacement = above | inline
navigation.compactMode = collapsed | drawer
table.narrowStrategy = scroll | summarize | prioritize
```

Recipes select preimplemented, tested behavior.

They MUST NOT generate arbitrary CSS or JSX.

## 21.7 Constraints

Variables MAY declare:

- Minimum
- Maximum
- Step
- Unit
- Allowed references
- Allowed enum values
- Contrast relationship
- Minimum target size
- Minimum focus thickness
- Maximum motion duration
- Mode restrictions
- Profile restrictions
- Mutually exclusive combinations

All intentional presentation choices MUST be inspectable in development.

Safe choices SHOULD be editable in development.

Hard accessibility or semantic invariants remain visible but locked.

## 21.8 Resolution order

```text
Brand-derived default
        ↓
Application mapping
        ↓
Application-owned base value
        ↓
Approved application override
        ↓
Mode override
        ↓
Capability-profile override
        ↓
Validated resolved value
```

## 21.9 Generated outputs

### Web

- CSS custom properties
- Typed variable IDs
- Recipe IDs
- Runtime inspection metadata

### React Native

- Typed presentation objects
- Platform-resolved values
- Runtime inspection bridge

### SwiftUI

- Typed Swift values
- Environment integration
- Semantic modifiers

### Compose

- Typed Kotlin values
- `CompositionLocal` integration
- Semantic modifiers

Generated artifacts MUST NOT be edited manually.

---

# 22. Presentation Studio

## 22.1 Purpose

Presentation Studio is the visual developer interface for:

- Inspecting application components
- Inspecting variable provenance
- Tuning presentation values
- Previewing profiles
- Reviewing responsive behavior
- Comparing brand and application values
- Validating accessibility constraints
- Reviewing affected components
- Persisting approved changes

## 22.2 Architecture

```text
Canonical presentation registry
        ↓
Rust resolver and validator
        ↓
Development override store
        ↓
Runtime bridge
        ↓
Running application
        ↑
Component inspection metadata
        ↑
Presentation Studio
        ↕
Repository persistence service
        ↕
MCP server
```

## 22.3 One Studio for all surfaces

The Studio is one web application.

Web surfaces MAY display it as:

- Isolated overlay
- Docked panel
- Separate synchronized window

Native surfaces MAY connect through:

- Local authenticated WebSocket
- Development-only embedded web view
- Sidecar browser window
- Simulator-adjacent window

## 22.4 Required Studio features

The Studio MUST provide:

- Open and close
- Docked and floating modes
- Search
- Domain filters
- Component inspection
- Variable provenance
- Current resolved value
- Brand-derived value
- Application override
- Constraints
- Affected components
- Active mode
- Active capability profile
- Live preview
- Undo
- Redo
- Reset
- Before and after
- Validation
- Preview diff
- Repository diff
- Explicit persistence

## 22.5 Inspect mode

When a developer selects a component, show:

- Component name
- Component contract
- Owner
- Semantic variant
- Content state
- Active profile
- Active mode
- Variables consumed
- Variable provenance
- Relevant recipes
- Responsive behavior
- Accessibility constraints
- Known consumers

## 22.6 Live editing

Editors are generated from variable schema:

- Color control
- Number and unit control
- Constrained slider
- Enum selector
- Registered font selector
- Duration control
- Approved boolean toggle
- Icon-role selector

The Studio MUST NOT provide:

- Arbitrary CSS editor
- Arbitrary selector editor
- Arbitrary DOM editing
- Arbitrary code execution
- Arbitrary repository file editor

## 22.7 Preview state

Preview changes:

- Apply immediately
- Are reversible
- Support undo and redo
- Are validated continuously
- Survive navigation where useful
- Remain separate from canonical values
- Can be cleared in one action
- Are scoped to a worktree and session

## 22.8 Persistence

Persistence requires:

- Explicit user or authorized-agent direction
- Valid change set
- Expected repository revision
- Approved write targets
- Successful constraint validation
- Reviewable diff

Persistence does not create a Git commit automatically.

## 22.9 Responsive preview

The Studio MUST provide approved preview environments:

- Narrow
- Intermediate
- Wide
- Authoring
- Compact
- Companion
- Supported density modes
- Supported color modes
- Reduced motion
- High contrast

## 22.10 Accessibility feedback

The Studio MUST report:

- Contrast failure
- Insufficient focus visibility
- Undersized targets
- Excessive motion
- Invalid color-only distinctions
- Text below approved minimum
- Invalid density combinations
- Missing presentation mappings

Hard accessibility violations MUST block persistence.

---

# 23. MCP interface

## 23.1 Transport

Default transport:

```text
stdio
```

Development HTTP or WebSocket transport MAY be supported.

Network listeners MUST bind to loopback by default.

## 23.2 Shared engine

The MCP server and Studio MUST use the same:

- Registry
- Resolver
- Validator
- Preview store
- Persistence service
- Revision model
- Workspace graph

## 23.3 Resources

Suggested resources:

```text
ui://workspace
ui://system-graph
ui://design-contract
ui://brand-contract
ui://presentation
ui://components
ui://active-change
ui://review/latest
ui://validation/latest
ui://affected-consumers
ui://current-revision
```

## 23.4 Tools

Suggested tools:

```text
ui.inspect_workspace
ui.inspect_target

ui.change.create
ui.change.inspect
ui.change.validate
ui.change.impact

ui.presentation.list
ui.presentation.get
ui.presentation.preview
ui.presentation.preview_batch
ui.presentation.reset
ui.presentation.undo
ui.presentation.redo
ui.presentation.validate
ui.presentation.persist

ui.component.search
ui.component.inspect
ui.component.scaffold
ui.component.propose_promotion
ui.component.impact

ui.design.inspect
ui.design.import
ui.design.compare
ui.design.export

ui.capture.surface
ui.review.bundle
ui.sync.system
```

## 23.5 Tool restrictions

MCP MUST NOT expose:

- Arbitrary filesystem writes
- Arbitrary shell commands
- Arbitrary CSS
- Arbitrary Git commands
- Arbitrary component editing
- Arbitrary test-baseline updates
- Arbitrary code execution

The coding agent already has normal repository tools.

MCP provides typed domain operations and controlled mutation boundaries.

---

# 24. CLI

## 24.1 Role

The CLI is the underlying execution and automation surface.

It is not the primary novice-user experience.

## 24.2 Global behavior

Every applicable command MUST support:

```text
--json
--dry-run
--quiet
--no-color
--output <path>
--root <path>
```

Mutating commands MUST support:

```text
--expected-revision
--write
```

A proposed change MUST NOT become a mutation merely because the proposal was calculated.

## 24.3 Commands

```bash
jacques init
jacques inspect
jacques dev
jacques serve
jacques mcp
jacques check

jacques change new
jacques change inspect
jacques change impact
jacques change validate
jacques change close

jacques component search
jacques component inspect
jacques component scaffold
jacques component promote
jacques component impact
jacques component deprecate

jacques presentation inspect
jacques presentation preview
jacques presentation validate
jacques presentation persist
jacques presentation reset

jacques design inspect
jacques design import
jacques design compare
jacques design package
jacques design sync
jacques design contract export
jacques design contract flatten

jacques skills discover
jacques skills capabilities
jacques skills bindings

jacques harness detect
jacques harness inspect
jacques harness integrate
jacques harness bootstrap

jacques sync brand
jacques sync design-system
jacques sync consumers
```

## 24.4 Agent inspection

```bash
jacques inspect --agent --json
```

This returns only task-relevant context:

- Repository topology
- Surface adapters
- Design-system ownership
- Relevant contracts
- Active change packet
- Presentation domains
- Available skills
- Commands
- Detected violations
- Consumer impact

---

# 25. Skill architecture

## 25.1 Top-level orchestration skill

The default skill is:

```text
$jacques
```

It is designed for naive users.

Responsibilities:

1. Understand the requested outcome.
2. Inspect the repository.
3. Inspect the active application when relevant.
4. Determine the current SDLC phase.
5. Discover available skills.
6. Select specialist skills.
7. Invoke deterministic tools.
8. Coordinate review.
9. Identify decisions requiring judgment.
10. Return a clear result.

It is a router and coordinator, not a copy of every child skill.

## 25.2 Specialist skills

### `$jacques-bootstrap`

Use for:

- New repository adoption
- Existing repository audit
- Harness integration
- Manifest creation
- Initial design-system setup
- Migration planning

### `$jacques-design`

Use for:

- UX discovery
- Information architecture
- Visual exploration
- Interaction design
- Design-tool intake
- Change-packet creation

### `$jacques-plan`

Use for:

- Repository-specific implementation planning
- Existing-component mapping
- State planning
- Surface impact
- Consumer impact
- Test planning
- Migration planning

### `$jacques-implement`

Use for:

- Feature implementation
- Content mapping
- Component composition
- State implementation
- Fixtures
- Tests
- Presentation-variable use
- Responsive behavior

### `$jacques-evolve`

Use for:

- Primitive creation
- Pattern creation
- Shared-component changes
- Component promotion
- Cross-surface contracts
- Upstream contribution
- API versioning
- Consumer migration

### `$jacques-review`

Use for:

- Architecture review
- Content review
- Accessibility review
- Visual review
- Responsive review
- State review
- Simplification review
- Compatibility review

## 25.3 Workflow state

```text
uninitialized
    ↓
audit
    ↓
design
    ↓
plan
    ↓
implement
    ↓
review
    ↓
revise
    ↓
validate
    ↓
complete
```

Not every request uses every stage.

---

# 26. External-skill integration

External skills are first-class.

## 26.1 Capability model

Examples:

```text
design.discovery
design.information-architecture
design.visual
design.interaction

review.novice-usability
review.visual
review.accessibility
review.content
review.architecture
review.state
review.performance
review.simplification
review.domain-safety

implementation.web
implementation.native
implementation.testing

abstraction.component-promotion
abstraction.api-design
```

## 26.2 Skill binding

```yaml
skills:
  bindings:
    review.novice-usability:
      prefer:
        - interface-intuition-audit
      fallback:
        - jacques-review

    review.accessibility:
      prefer:
        - organization-accessibility-audit
      fallback:
        - jacques-review
```

Absolute user-machine paths MUST NOT be committed.

## 26.3 Discovery order

The orchestration layer SHOULD inspect:

1. Explicit user-selected skill
2. Repository binding
3. Workspace binding
4. User-level installed skills
5. Bundled first-party skills
6. First-party fallback

## 26.4 Skill descriptor

Example:

```yaml
schemaVersion: 1

skill: interface-intuition-audit

provides:
  - review.novice-usability
  - review.visual
  - review.interaction

accepts:
  - running-surface
  - screenshots
  - change-packet
  - review-bundle

produces:
  - structured-review
  - evidence
  - scorecard

ordering:
  sourceInspection: after-cold-pass

mutatesRepository: false
```

## 26.5 `interface-intuition-audit`

The existing skill is a preferred provider for:

```text
review.novice-usability
review.interaction
review.recovery
review.visual-first-impression
```

Its cold-pass requirement MUST be preserved.

Required sequence:

1. Cold visual pass
2. Domain-naive interaction
3. Error and recovery attempts
4. Confirmation and state-understanding check
5. Semantic and accessibility pass
6. Source-aware engineering pass

Source code MUST NOT be inspected before the cold novice pass when that skill requires it.

---

# 27. Skill interoperability

JACQUES SHOULD generate a standard review bundle.

Example:

```yaml
change:
  packet: design/changes/strategy-results.yaml
  plan: .jacques/sessions/strategy-results/plan.yaml

surfaces:
  - id: web
    screenshots:
      before: ...
      after: ...

states:
  - ready
  - loading
  - empty
  - error
  - stale

evidence:
  accessibilityReport: ...
  overflowReport: ...
  componentDiff: ...
  presentationDiff: ...

requestedCapabilities:
  - review.novice-usability
  - review.accessibility
  - review.visual
```

Preferred structured skill output:

```yaml
reviewer: interface-intuition-audit

capabilities:
  - review.novice-usability

verdict: revise

findings:
  - severity: high
    category: understand
    target: strategy-status
    problem: The status label does not explain whether the run is active.
    recommendation: Use an explicit current-state label and last-update time.
```

Unstructured output remains acceptable.

---

# 28. Plugin packaging

The Codex-first plugin SHOULD contain:

```text
jacques-plugin/
  .codex-plugin/
    plugin.json

  skills/
    jacques/
    jacques-bootstrap/
    jacques-design/
    jacques-plan/
    jacques-implement/
    jacques-evolve/
    jacques-review/

  .mcp.json
```

The plugin contains:

- Top-level skill
- Specialist skills
- MCP connection
- Default configuration
- Starter prompts
- Evaluation cases
- Integration documentation

The plugin is a distribution mechanism.

The repository contracts and Rust engine remain authoritative.

---

# 29. Harness integration

## 29.1 Principle

JACQUES MUST fit into an existing harness.

It MUST NOT require wholesale replacement.

## 29.2 Commands

```bash
jacques harness detect
jacques harness inspect
jacques harness integrate --target codex --dry-run
jacques harness integrate --target codex
jacques harness bootstrap --target codex
jacques harness export --target generic
```

## 29.3 Integration behavior

Harness integration MUST:

- Detect existing instruction files
- Detect skills
- Detect MCP configuration
- Detect hooks
- Detect repository commands
- Generate a proposed patch
- Preserve existing instructions
- Add only missing pointers
- Support no-harness operation

## 29.4 Minimal repository instruction

```md
# Interface work

For frontend, native UI, design-system, or UX work:

1. Use `$jacques`.
2. Read the nearest resolved `DESIGN.md`.
3. Run the repository jacques checks before completion.
4. Treat the presentation registry as authoritative.
5. Do not edit generated presentation files.
6. Do not expose raw application values to users.

Run `jacques inspect --agent` for repository-specific context.
```

Detailed rules belong in linked documents, skills, contracts, and deterministic tooling.

---

# 30. Agentic SDLC

## 30.1 Stage 1: bootstrap and audit

Inputs:

- Existing repository
- Existing application
- Existing design assets
- Existing harness

Outputs:

- Workspace manifest
- Topology report
- Framework report
- Design-system ownership report
- Tailwind inventory
- UI dependency inventory
- Brand-source inventory
- Visual-defect inventory
- Raw-data exposure inventory
- Recommended representative screen
- Migration order

## 30.2 Stage 2: upstream design

Inputs MAY include:

- Written requirement
- Current route
- Screenshot
- Screen recording
- HTML
- Affinity assets
- Penpot project
- Figma project
- Stitch output
- Claude prototype
- Codex prototype
- Whiteboard
- Competitor reference

Outputs:

- UI change packet
- Design options
- Information hierarchy
- Interaction flow
- State matrix
- Responsive model
- Accessibility requirements

## 30.3 Stage 3: design critique

Review:

- User goal
- Discoverability
- Understanding
- Actionability
- Recovery
- Confirmation
- Visual hierarchy
- Control density
- Accessibility
- Platform fit

## 30.4 Stage 4: planning

The plan identifies:

- Existing components
- Local components
- Shared-component candidates
- Presentation variables
- State ownership
- Data requirements
- Surface differences
- Tests
- Migration
- Consumer impact
- Design-system contribution needs

## 30.5 Stage 5: implementation

The agent:

- Creates human-readable content mappings
- Reuses approved components
- Implements behavior
- Implements states
- Uses presentation variables
- Adds fixtures
- Adds tests
- Avoids speculative abstraction
- Avoids new Tailwind
- Avoids arbitrary styling

## 30.6 Stage 6: live tuning

The human or agent:

- Opens Presentation Studio
- Selects the target
- Inspects provenance
- Tunes registered values
- Reviews affected components
- Checks narrow and wide layouts
- Validates accessibility
- Persists authorized changes

## 30.7 Stage 7: abstraction and contribution

The system decides whether to:

- Keep feature-local
- Promote to application pattern
- Promote to design-system primitive
- Create cross-surface contract
- Contribute to external design-system repository

## 30.8 Stage 8: review

Independent passes:

- Architecture
- Content
- State
- Accessibility
- Visual quality
- Responsive behavior
- Simplification
- Consumer compatibility
- Domain safety

## 30.9 Stage 9: deterministic validation

Run:

```bash
jacques check
```

## 30.10 Stage 10: release and synchronization

Actions MAY include:

- Design-system release
- Consumer update
- Brand synchronization
- Component-contract version
- Migration note
- Visual baseline approval
- Deployment

---

# 31. Naive developer experience

A naive developer should be able to say:

```text
Use the interface system to improve this screen.
```

The top-level skill handles:

1. Inspection
2. Capture
3. Design-source discovery
4. Novice audit
5. Change-packet creation
6. Design
7. Planning
8. Implementation
9. Presentation tuning
10. Review
11. Validation

The user primarily sees:

- User outcome
- Major design decisions
- Before and after
- Specific review findings
- Decisions requiring approval
- Final validation status

The user does not need to understand:

- Rust
- MCP
- Ark UI
- Adapter protocols
- CSS generation
- Contract schemas
- CLI syntax
- Component ownership graphs

---

# 32. Advanced developer experience

Advanced users may:

- Invoke specific skills
- Run the CLI directly
- Edit contracts
- Query MCP resources
- Add adapters
- Control scopes
- Manage profiles
- Build custom CI tiers
- Inspect provenance
- Control component promotion
- Manage semver
- Manage cross-repository releases
- Run adapter conformance
- Use the engine without an agent

Examples:

```bash
jacques inspect --json

jacques change impact \
  --change strategy-results \
  --json

jacques presentation validate \
  --profile companion

jacques component promote \
  BacktestResultSummary \
  --dry-run

jacques check \
  --adapter swiftui

jacques check \
  --compat
```

There are not separate novice and advanced products.

They use the same engine.

---

# 33. Application UI architecture

For web applications:

```text
Application routes and screens
        ↓
Feature and domain components
        ↓
Shared application patterns
        ↓
Private design-system primitives
        ↓
Native HTML first
        +
Private headless behavior where required
        ↓
CSS Modules and generated semantic variables
```

For native applications:

```text
Application screens
        ↓
Feature and domain components
        ↓
Shared native application patterns
        ↓
Private native primitives
        ↓
Platform-native controls and behavior
        ↓
Generated semantic presentation values
```

## 33.1 Dependency boundaries

```text
app
  └── may import features, ui, presentation runtime, and shared

features
  └── may import ui and shared

ui/patterns
  └── may import primitives, layout, icons, and presentation values

ui/layout
  └── may import foundations and presentation values

ui/primitives
  └── may import private headless dependencies,
      native platform APIs, foundations, and icons

presentation
  └── may import brand contracts and schema utilities

shared
  └── contains only non-UI cross-feature utilities
```

Prohibited:

- UI importing features
- UI importing application APIs
- UI importing routes
- UI importing application stores
- Feature code importing private headless libraries
- Feature code importing raw third-party icons
- Feature code importing raw brand primitives
- Production code importing developer tooling
- Shared patterns receiving raw API records

---

# 34. Default architecture policy

The first-party default policy profile is:

```text
strict-simple
```

It prohibits new managed-code use of:

- Tailwind
- shadcn/ui
- Panda CSS
- Park UI
- Mantine
- Material UI as a public application architecture
- Chakra UI
- Ant Design
- PrimeReact
- Fluent UI as a public application architecture
- Runtime CSS-in-JS
- `sx` props
- Utility-class strings
- Generic style-prop systems
- Generic `Box` components
- Generalized theme engines
- Direct private-library imports
- Arbitrary polymorphic component props

Existing legacy code MAY remain during migration.

New legacy usage MUST be blocked.

A project MAY declare a documented policy deviation, but deviations MUST be visible in the workspace manifest and review output.

---

# 35. Native HTML and native controls first

## 35.1 Web native elements

Use native HTML for:

- Buttons
- Links
- Headings
- Paragraphs
- Lists
- Basic inputs
- Textareas
- Ordinary selects
- Basic checkboxes
- Basic radio groups
- Static tables
- Forms
- Fieldsets
- Details and summary
- Progress
- Time
- Output

Use private headless behavior for:

- Dialogs
- Alert dialogs
- Menus
- Popovers
- Tooltips
- Comboboxes
- Complex selects
- Complex segmented controls
- Switches
- Managed tabs
- Toasts
- Date pickers
- Trees
- Composite widgets

Ark UI SHOULD be the default private headless dependency where the selected framework has an appropriate supported implementation.

An equivalent private headless primitive MAY be used when necessary.

Feature code MUST never depend directly on it.

## 35.2 Native platforms

Use platform-native semantics and controls where they adequately solve the interaction.

Private wrappers MAY standardize:

- Presentation
- Semantic role
- Accessibility
- Application behavior
- Component contracts

Do not rebuild native controls solely to make platforms look pixel-identical.

---

# 36. Component hierarchy

```text
Foundations
    ↓
Layout primitives
    ↓
Interactive primitives
    ↓
Application patterns
    ↓
Feature and domain components
    ↓
Page compositions
    ↓
Screens
```

## 36.1 Foundations

- Typography
- Spacing
- Color
- Borders
- Shape
- Elevation
- Motion
- Density
- Layering
- Focus
- Canvas

## 36.2 Layout primitives

Initial set:

- `Page`
- `Section`
- `Stack`
- `Inline`
- `Grid`

Do not create a generic style-prop layout system.

## 36.3 Interactive primitives

Initial set:

- `Button`
- `IconButton`
- `LinkButton`
- `TextField`
- `TextAreaField`
- `SelectField`
- `ComboboxField`
- `Checkbox`
- `RadioGroup`
- `Dialog`
- `Menu`
- `Popover`
- `Tooltip`
- `Tabs`
- `Toast`
- `Status`
- `TechnicalDetails`

## 36.4 Application patterns

Initial set:

- `PageHeader`
- `Toolbar`
- `ResponsiveActionBar`
- `ActionButton`
- `FormActions`
- `EmptyState`
- `ErrorState`
- `LoadingState`
- `ConfirmDialog`
- `DescriptionList`
- `StatusBanner`

## 36.5 Feature components

Feature components remain with the owning feature when they:

- Name a domain concept
- Depend on domain permissions
- Render domain statuses
- Render domain actions
- Have speculative reuse
- Would require a large generic API

---

# 37. Component API rules

Public APIs MUST be:

- Narrow
- Semantic
- Typed
- Predictable
- Independent of private implementation
- Independent of raw API records
- Difficult to misuse

Prefer:

```tsx
<Button variant="danger" size="compact">
  Delete
</Button>
```

Avoid:

```tsx
<Button
  background="red.600"
  paddingX="4"
  radius="md"
/>
```

## 37.1 Semantic variants

Use:

```text
primary
secondary
quiet
danger
```

Do not use visual names such as:

```text
blue
gray
red
```

## 37.2 Size vocabulary

Use:

```text
compact
default
large
```

No arbitrary numeric size props.

## 37.3 Polymorphism

Do not expose generic:

```text
as
asChild
component
```

by default.

Use explicit semantic components.

## 37.4 Styling surface

Public components MUST NOT expose:

- Margin
- Padding
- Color
- Background
- Font size
- Font weight
- Radius
- Shadow
- Internal-part class names
- `sx`
- Arbitrary style objects

---

# 38. Content and presentation separation

## 38.1 Content models

Content models MAY contain:

- Labels
- Titles
- Descriptions
- Formatted values
- Units
- Status text
- Error explanations
- Semantic importance
- Semantic consequence
- Semantic status

Content models MUST NOT contain:

- CSS classes
- Colors
- Font sizes
- Margins
- Padding
- Layout instructions
- React nodes for icons
- Ark components
- Breakpoints
- CSS-variable names

## 38.2 Required flow

```text
Raw record
    ↓
Feature content mapping
    ↓
Human-readable content and semantic state
    ↓
UI component
    ↓
Resolved presentation
    ↓
Rendered interface
```

## 38.3 Presentation registry restrictions

Presentation configuration MUST NOT contain ordinary product copy.

It MAY contain developer-facing labels and descriptions for variables.

## 38.4 CSS content

CSS-generated content MUST NOT provide essential product text.

---

# 39. Human-readable output

The UI MUST NOT expose ordinary users to:

- Database slugs
- Internal enum values
- JSON
- Raw configuration
- UUIDs
- Internal primary keys
- Machine timestamps
- Boolean `true` or `false`
- Null
- Undefined
- Raw error objects
- API field names
- Stack traces
- Exception classes
- Serialized objects
- Internal permission codes
- State-machine event names
- Raw provider payloads

## 39.1 Presentation mapping

```ts
type ItemRecord = {
  processing_status: "awaiting_external_connection";
  created_at: string;
};

type ItemContent = {
  statusLabel: string;
  statusMeaning: "warning";
  createdLabel: string;
};
```

Do not generate labels by replacing underscores.

## 39.2 Unknown values

Use deliberate labels:

```text
Unknown status
Not available
Not configured
Unable to determine
```

## 39.3 Technical details

Raw technical information MAY appear only in an explicitly labeled technical-details or developer surface.

It SHOULD be:

- Hidden by default
- Copyable
- Clearly separated
- Excluded from ordinary raw-value checks

---

# 40. User-facing copy quality

Rules:

- Use user vocabulary.
- Use sentence case.
- Buttons begin with specific verbs.
- Destinations use nouns.
- Status labels describe current condition.
- Avoid unexplained acronyms.
- Avoid schema language.
- Avoid vague labels such as “Manage.”
- Do not use “Something went wrong” when more is known.
- Do not blame the user.
- Do not claim success before confirmation.

Error copy answers:

1. What happened?
2. What was affected?
3. What can the user do?
4. Is retrying safe?

Bad:

```text
BROKER_AUTH_REFRESH_REQUIRED
```

Good:

```text
Reconnect your broker

Your authorization has expired. Reconnect the account before running
paper or live strategies.
```

---
# 41. Control-density rules

The application exposes the minimum controls needed for the current task.

Required:

- One dominant primary action per page or major region
- Frequent secondary actions remain visible
- Infrequent actions move to overflow
- Destructive actions are separated
- Controls are near affected content
- Filters exist only when useful
- Bulk actions appear after selection
- Advanced options remain collapsed
- Safe defaults replace unnecessary controls
- Duplicate actions are removed

## 41.1 Default budgets

| Location | Expanded | Compact |
|---|---|---|
| Page header | 1 primary, up to 2 secondary | 1 primary and overflow |
| Panel header | 1 common action and overflow | Overflow |
| Table row | 1 frequent action and overflow | Overflow |
| Form footer | 1 submit and 1 quiet cancel | Same, stacked if needed |
| Empty state | 1 primary action | Same |
| Error state | 1 recovery action and optional details | Same |

## 41.2 Menus

Menus organize secondary actions.

They MUST NOT hide the primary task.

Nested menus SHOULD be avoided.

---

# 42. Control semantics

- Button performs an action.
- Link navigates.
- Switch changes a persistent binary setting.
- Checkbox selects an option or member.
- Radio group chooses one value.
- Menu exposes secondary actions.
- Tabs switch peer views.
- Disclosure reveals subordinate content.

No clickable `div`s.

No button behavior implemented as an ordinary link.

No navigation implemented through an action button when a link is correct.

---

# 43. Icons

Use one approved icon source per surface.

Feature code imports semantic icon roles through the application icon registry.

Examples:

```text
add
remove
delete
edit
run
stop
refresh
open
close
settings
warning
success
information
offline
live
paper
simulation
```

Rules:

- Icons supplement meaning.
- Decorative icons are hidden from assistive technology.
- Icon-only controls have accessible names.
- Pointer interfaces provide tooltips.
- Touch interfaces do not depend on tooltips.
- Unfamiliar actions retain visible text.
- Consequential actions usually retain visible text.
- Icons are not added merely for decoration.

---

# 44. Forms

Every field MUST have:

- Visible label
- Expected input
- Accessible description where needed
- Inline validation
- Human-readable error
- Required or optional status
- Keyboard access
- Visible focus
- Correct semantics
- Preserved input after recoverable error
- Units
- Appropriate formatting

Rules:

- Placeholder never replaces label.
- Labels use user language.
- Required instructions remain visible.
- Helper text contains required explanation.
- Tooltips are supplemental.
- Errors explain correction.
- Errors do not appear prematurely.
- Advanced settings are disclosed progressively.
- First invalid field receives focus where appropriate.
- Fieldsets and legends are used for groups.
- Existing form libraries remain feature-level concerns.
- Design-system controls do not depend on one form library.

---

# 45. Dynamic text and overflow

Every dynamic text slot has an explicit policy:

```text
wrap
truncate to a defined number of lines
scroll inside an intentional data surface
expand
collapse into summary and detail
```

Rules:

- Do not reduce font size merely to fit.
- Do not hide overflow merely because layout broke.
- Truncated values remain accessible when needed.
- Long identifiers are copyable.
- Toolbars move actions into overflow rather than incoherent wrapping.
- Tables prioritize columns.
- Long uninterrupted strings do not break pages.
- Tooltips are not the only path to critical content.

Required stress fixtures:

- Empty
- Normal
- Long
- Unbroken long
- Missing
- Large positive
- Large negative
- Zero
- Long decimal
- Pseudo-localized
- Unusual punctuation
- Long word

---

# 46. Visual-design laws

## 46.1 Hierarchy

- One page title
- One page purpose
- One dominant action per major region
- No more than three meaningful emphasis levels
- Secondary information recedes
- Destructive actions do not compete with routine actions
- Headings represent actual structure
- Do not emphasize everything

## 46.2 Spacing and alignment

- Use semantic spacing variables
- Parent layouts own gaps
- Related items are closer
- Shared edges align
- Toolbar controls share height
- Avoid arbitrary spacing
- Avoid unexplained asymmetry
- Avoid negative-margin repairs

## 46.3 Typography

- Use semantic roles
- Use sentence case
- Use semibold sparingly
- Reserve monospace for code and fixed-width inspection
- Use tabular numerals for financial data
- Constrain prose width
- Do not shrink text to fit

## 46.4 Surfaces

- Borders, backgrounds, and shadows must communicate meaning
- Do not combine all three by default
- Shadows are mainly for elevation
- Avoid card nesting
- Avoid boxing every section
- Keep surface hierarchy shallow

## 46.5 Color

- Most surfaces remain neutral
- Brand color is used deliberately
- Status colors are stable
- Meaning does not depend on color alone
- Do not invent one-off status colors
- Required text must remain readable

## 46.6 Motion

- Motion communicates change
- Motion is restrained
- Continuous animation is limited to genuine activity
- Reduced motion is respected
- Animation does not delay action
- Refresh does not hide useful stale content

## 46.7 Visual-noise test

Every visible element must:

- Communicate information
- Enable an action
- Establish hierarchy
- Communicate state
- Clarify grouping
- Prevent a mistake

Otherwise remove it.

---

# 47. Responsive architecture

Responsive behavior prioritizes meaning, not merely shrinking.

## 47.1 Web

Use:

- CSS media queries
- Container queries
- Intrinsic layout
- Flexbox
- Grid
- Logical properties
- Content-driven wrapping

Do not use JavaScript viewport state solely for presentation.

## 47.2 Native

Use native environment and size-class mechanisms.

Do not force browser breakpoint concepts into native platforms.

## 47.3 Collapse order

1. Remove decoration.
2. Reduce nonessential metadata.
3. Use approved short labels.
4. Move infrequent actions into overflow.
5. Recompose multi-column layouts.
6. Reduce density within approved limits.
7. Preserve primary content.
8. Preserve critical context.
9. Preserve primary action.
10. Preserve accessible names.

## 47.4 Capability profiles

### Authoring

- Full editing
- Multiple panels
- Resizable workspace
- Detailed tables
- Keyboard-oriented workflows

### Compact

- One or two major regions
- Mode switching
- Drawers
- Prioritized controls
- Reduced metadata

### Companion

- Monitoring
- Notifications
- Status inspection
- Constrained actions
- Drill-in detail

Do not force the complete desktop authoring experience onto a phone.

---

# 48. Accessibility

Every migrated component and screen MUST support:

- Keyboard navigation
- Visible focus
- Correct semantics
- Programmatic labels
- Accessible errors
- Accessible icon-button names
- Dialog focus management
- Focus restoration
- Escape and dismissal behavior
- Reduced motion
- Sufficient contrast
- Non-color status communication
- Zoom and text resizing
- Practical hit areas
- Screen-reader announcements
- Logical heading order
- Logical tab order
- Accessible tables
- Accessible disclosures

Automated checks are required but insufficient.

Critical flows require manual or agent-assisted keyboard and screen-reader review.

---

# 49. State ownership

Do not create one undifferentiated global store.

| State | Proper owner |
|---|---|
| Canonical domain data | Server or domain layer |
| Server-derived cache | Existing query or data layer |
| Route state | Router or navigation system |
| Form draft | Form or feature controller |
| Multi-step workflow | Reducer or explicit state machine |
| Ephemeral UI state | Local component |
| Durable user preference | Approved preference store |
| Canonical presentation | Repository registry |
| Dev presentation preview | Development override store |
| Studio UI state | Presentation Studio |
| Generated presentation | Build output |

Rules:

- One owner per fact.
- Compute derived values.
- Keep state local until necessary.
- Views render state and emit intent.
- Do not use effects to synchronize duplicate facts.
- Persisted formats are versioned.
- Async work defines retry and cancellation.
- Feature code cannot mutate canonical presentation.
- Dev preview is never product user state.

---

# 50. Async and optimistic behavior

Every data-driven region accounts for applicable states:

```text
initial
loading
background refresh
empty
filtered empty
ready
submitting
success
recoverable error
terminal error
partial data
stale data
offline
reconnecting
retrying
disabled
permission denied
cancelled
```

Rules:

- Preserve stale content during refresh.
- Distinguish empty from failed.
- Prevent duplicate submissions.
- Explain retry safety.
- Place feedback near its cause.
- Do not claim consequential success before acknowledgment.
- Use toasts only when confirmation would otherwise be unclear.
- Do not use full-page errors for local failures.

## 50.1 Safe optimism

May include:

- Local preference
- Panel arrangement
- Local draft rename
- Unsaved field edit
- Pinning
- Expansion state

## 50.2 Consequential operations

Use explicit states:

```text
requested
transmitting
acknowledged
accepted
rejected
cancelled
failed
```

Examples:

- Publishing
- Connecting an account
- Sending an order
- Starting live execution
- Changing permissions
- Deleting durable data
- Paid operations

---

# 51. Financial and trading overlay

For trading and financial applications:

1. Simulation, backtest, shadow, paper, and live MUST not be confusable.
2. Environment uses text and structure, not color alone.
3. Market-sensitive values expose freshness.
4. Source is inspectable where relevant.
5. Consequential actions show account.
6. Strategy actions show version.
7. Consequential actions show environment.
8. Stale, delayed, disconnected, and offline are first-class states.
9. Charts have textual or accessible data alternatives.
10. Local, saved, synchronized, queued, acknowledged, and confirmed are distinct.
11. Numeric data uses tabular numerals.
12. Numeric columns align consistently.
13. Units are clear.
14. Gain and loss use explicit signs where appropriate.
15. Gain and loss do not depend solely on color.
16. Estimates are labeled.
17. Delayed values are labeled.
18. Missing data is not silently zero.
19. Zero is not silently missing.
20. Live actions are not unexplained icon controls.
21. Errors explain whether anything was submitted or accepted.
22. Retry cannot create duplicate consequential operations.
23. Freshness remains visible during refresh.
24. Long-running operations expose cancellation and recovery where possible.

---

# 52. Component lifecycle and promotion

## 52.1 Ownership decision

```text
Domain-specific?
  → Keep in feature.

Repeated in one application?
  → Consider application pattern.

Application-agnostic interaction behavior?
  → Consider primitive.

Shared across products or surfaces?
  → Create shared contract and separate implementations.
```

## 52.2 Create a primitive when

- A real screen needs it
- Behavior is application-agnostic
- API can be narrow
- Centralization improves accessibility or consistency

## 52.3 Create a pattern when

- Two real screens use the same arrangement
- Meaning is stable
- API does not require domain records

## 52.4 Reject abstraction when

- It has one use
- It is mostly slots
- It exposes visual implementation
- It has many booleans
- It accepts raw records
- It is generic in name but feature-specific
- It merely renames HTML
- It exists only to remove a few lines
- It hides behavior

## 52.5 Promotion workflow

`jacques component promote` MUST:

1. Inspect current uses.
2. Search existing registry.
3. Determine owner.
4. Generate contribution packet.
5. Propose API.
6. Add contract.
7. Add fixtures.
8. Add tests.
9. Calculate consumers.
10. Classify version impact.
11. Generate migration instructions.
12. Require explicit application.

## 52.6 External design-system repository

When upstream is separate:

```text
Consumer implementation
        ↓
Contribution packet
        ↓
Design-system source repository
        ↓
Release
        ↓
Consumer update
```

If the upstream repository is unavailable locally, JACQUES emits:

- Patch bundle
- Component contract
- Screenshots
- Fixtures
- API proposal
- Consumer evidence
- Migration plan

---

# 53. Development component gallery

Do not require Storybook initially.

Each surface SHOULD provide a development fixture host.

For web:

```text
/dev/ui
```

It MUST cover applicable:

- Primitives
- Variants
- Density
- Hover
- Focus
- Active
- Disabled
- Loading
- Error
- Empty
- Stale
- Offline
- Long labels
- Missing data
- Narrow layouts
- Wide layouts
- Reduced motion
- High zoom
- Pseudo-localization
- Dialogs
- Menus
- Tooltips
- Popovers
- Financial values

Native surfaces require equivalent fixture hosts.

Presentation Studio MUST work against fixture hosts.

---

# 54. Deterministic checks

Visual quality has three layers.

## 54.1 Hard invariants

Enforced through:

- Types
- Schemas
- AST checks
- Import rules
- CSS checks
- DOM checks
- Native UI checks
- Accessibility tests
- Presentation constraints
- Contract checks

## 54.2 Approved appearance

Enforced through focused screenshot comparison.

## 54.3 New visual judgment

Handled by human or visual-agent review.

Automated checks MUST NOT pretend to prove beauty.

---

# 55. Static checks

Possible first-party rules:

```text
ui/no-clickable-div
ui/no-unlabeled-control
ui/no-placeholder-only-field
ui/no-direct-headless-import
ui/no-direct-icon-import
ui/no-json-in-user-interface
ui/no-raw-error-message
ui/no-raw-domain-enum
ui/no-raw-id-or-slug
ui/no-new-tailwind
ui/no-inline-style-object
ui/no-feature-style-system
ui/no-ambiguous-button-label
ui/no-content-style-properties
ui/no-presentation-copy
ui/no-direct-brand-token
ui/no-unregistered-presentation-variable
ui/no-generated-file-edit
```

Flag:

```tsx
<div onClick={...}>
<span role="button">
{JSON.stringify(value)}
{error.message}
{record.slug}
{record.id}
{record.processing_status}
<input placeholder="Name" />
```

---

# 56. Presentation-registry checks

CI MUST validate:

- Unique IDs
- Reference resolution
- No cycles
- Correct value types
- Allowed enums
- Valid mode targets
- Valid provenance
- Contrast relationships
- Current generated output
- Registered CSS variables
- Used or intentionally reserved variables
- No raw brand values in components
- No product copy in presentation config
- No styles in content models
- No generated-file edits

---

# 57. CSS and presentation checks

Reject:

- `!important`
- Unapproved raw colors
- New Tailwind
- Arbitrary z-index values
- Feature-level globals
- Focus removal
- Unapproved shared font sizes
- Unapproved shared spacing
- Concealment through unexplained overflow
- Runtime CSS-in-JS
- Style-prop systems
- Direct brand variables
- Unregistered custom properties

Mechanical values such as `0`, `100%`, `auto`, `inherit`, and `currentColor` MAY remain.

---

# 58. Runtime checks

Fail when:

- Page has accidental horizontal scrolling.
- Content escapes without approved behavior.
- Text clips unexpectedly.
- A control lacks accessible name.
- A field lacks visible label.
- Focus is invisible.
- Focus is covered.
- Interactive targets overlap.
- Target size is inadequate.
- Error lacks recovery where possible.
- Filtered empty state cannot clear filters.
- Disabled action lacks explanation where required.
- Dialog focus fails.
- Menu keyboard behavior fails.
- Important status update is not announced.
- Suspicious machine output is visible.

Suspicious output includes:

```text
undefined
null
[object Object]
JSON-like output
stack traces
UUID-like values
ALL_CAPS_UNDERSCORE_ENUMS
snake_case field names
exception classes
```

Technical-detail surfaces are explicitly excluded.

---

# 59. Overflow detection

A web detector MAY use:

```ts
element.scrollWidth > element.clientWidth
element.scrollHeight > element.clientHeight
```

Equivalent native checks MUST be implemented through adapter tooling.

Intentional overflow MUST be declared through component contract or inspection metadata.

---

# 60. Visual regression

Use focused screenshots for:

- UI gallery
- Representative screens
- Complex overlays
- Narrow layouts
- Wide layouts
- Data-heavy states
- Error states
- Loading states
- Stale states
- Offline states

Rules:

- Use platform-specific baselines where rendering differs.
- Temporary previews do not update baselines.
- An implementation agent does not approve its own baseline changes.
- Baseline changes require explicit authorization and review.
- Visual tests remain focused, not enormous and brittle.

---
# 61. Visual review rubric

Review:

## Hierarchy

- Is purpose clear?
- Is primary action obvious?
- Is secondary information subordinate?
- Are destructive actions separated?
- Are emphasis treatments competing?

## Content

- Is every value human-readable?
- Are labels specific?
- Are units clear?
- Are internal terms exposed?
- Is current state understandable?

## Controls

- Can controls be removed?
- Are common controls visible?
- Are infrequent controls in overflow?
- Are controls near their target?
- Does chrome dominate?

## Spacing

- Are related items grouped?
- Are edges aligned?
- Is rhythm consistent?
- Is density necessary?

## Typography

- Are roles consistent?
- Is content legible?
- Is too much bold?
- Are numbers comparable?

## Surfaces

- Are borders and shadows necessary?
- Is card nesting present?
- Is elevation understandable?

## Responsive behavior

- Is meaning preserved?
- Is primary action available?
- Is context preserved?
- Are icons used appropriately?
- Is desktop merely squeezed?

## Brand alignment

- Does the surface feel like the same brand?
- Is brand emphasis appropriate?
- Are application deviations justified?
- Are raw brand primitives leaking?

## Accessibility

- Is focus visible?
- Is the flow keyboard-operable?
- Are labels associated?
- Does zoom preserve the task?
- Are targets practical?

Feedback must be specific.

---

# 62. One root validation command

Every participating repository MUST expose one jacques validation command.

Default:

```bash
jacques check
```

CI:

```bash
jacques check --ci
```

## 62.1 Fast tier

- Contract validation
- Generated-file freshness
- Import boundaries
- Type checking
- Static UI rules
- CSS rules
- Changed unit tests

## 62.2 UI tier

- Application build
- Fixture host
- Interaction tests
- Accessibility tests
- Overflow checks
- Focused screenshots

## 62.3 Compatibility tier

- Component-contract diff
- Public API diff
- Presentation-contract diff
- Consumer impact
- Package build
- Migration-note validation

## 62.4 Release tier

- All prior checks
- Package integrity
- Generated exports
- Consumer smoke matrix
- Version validation
- Adapter compatibility

The engine selects the smallest correct set based on the change graph.

---

# 63. CI integration

CI-provider integrations MUST remain thin.

Example:

```yaml
- run: jacques check --ci
```

The CLI is canonical.

Provider integrations MAY add:

- Status reporting
- Artifact upload
- PR comments
- Consumer matrix
- Release publication

Mechanical checks are required gates.

Agent critique is advisory until explicitly calibrated and approved as a gate.

---

# 64. Local, cloud, and remote development

JACQUES MUST support:

- Local repository development
- Containers
- Remote workspaces
- Cloud development environments
- CI workers
- Agent worktrees

## 64.1 Daemon

The development daemon SHOULD:

- Bind to loopback by default
- Use a random available port
- Use an authentication nonce
- Scope sessions to worktree
- Support multiple worktrees
- Watch canonical files
- Serve Presentation Studio
- Coordinate runtime bridges
- Share the preview store with MCP

## 64.2 Remote development

Remote development MAY expose the daemon through an authenticated tunnel.

It MUST NOT expose an unauthenticated public listener.

## 64.3 Production

Production applications MUST NOT include:

- Presentation Studio
- Repository writer
- MCP server
- Dev override store
- Developer inspection metadata beyond approved negligible identifiers
- Arbitrary presentation mutation API

CI MUST verify exclusion.

---

# 65. Security and safety

## 65.1 Filesystem

JACQUES MUST:

- Use approved write roots
- Reject path traversal
- Reject arbitrary paths from MCP
- Use atomic writes
- Validate expected revisions
- Roll back on failure
- Report exact changed files
- Avoid partial persistence

## 65.2 Shell execution

MCP payloads MUST NOT contain arbitrary shell commands.

The engine invokes only:

- Manifest-declared commands
- Adapter-declared commands
- First-party commands

## 65.3 Git

Mutating operations:

- Do not auto-commit by default
- Do not push by default
- Do not rewrite history
- Do not update visual baselines silently
- Do not modify unrelated files

## 65.4 External assets

Imported assets are untrusted.

Validate:

- SVG scripts
- External references
- Embedded data
- Unexpected fonts
- File size
- Image dimensions
- Malformed documents
- Path names
- Duplicate identifiers

## 65.5 Screenshots and sensitive data

Screenshots may contain:

- Personal data
- Financial data
- Credentials
- Customer information

JACQUES MUST:

- Keep captures local by default
- Support fixture and redacted modes
- Require authorization before upload to external tools
- Exclude secrets from diagnostic bundles
- Support capture-directory cleanup

## 65.6 Agent authorization

Agents may persist when:

- The user requested the change, or
- The assigned task explicitly authorizes it

Preview experimentation alone is not authorization.

---

# 66. Tool observability

JACQUES SHOULD provide:

- Structured logs
- Human-readable logs
- Operation IDs
- Change-set IDs
- Revision IDs
- Adapter traces
- Validation summaries
- Diagnostic bundles

Telemetry MUST be:

- Off by default or explicitly opt-in
- Free of repository content by default
- Free of screenshots by default
- Free of user-facing application data
- Documented

---

# 67. Performance

The engine MUST be fast enough for repeated agent use.

Use:

- Content hashing
- Incremental indexes
- Change-aware checks
- Parallel independent checks
- Worktree-local caching
- Bounded traversal
- Cached adapter detection
- Generated-output caching
- Persistent daemon during development only

The engine MUST NOT require a database server.

Canonical state remains in repository files.

The Studio SHOULD update scalar previews interactively without rebuilding the application where platform capabilities permit.

---

# 68. Versioning

JACQUES MUST version:

- Workspace schema
- Lockfile schema
- Presentation schema
- Component-contract schema
- UI change-packet schema
- Adapter protocol
- Runtime bridge protocol
- Skill descriptor schema
- MCP tool schema
- Generated binding format

## 68.1 Component changes

Classify changes as:

- Patch
- Compatible additive
- Deprecating
- Breaking

## 68.2 Migrations

JACQUES MUST:

- Detect old schemas
- Provide dry-run migrations
- Preserve comments where feasible
- Generate reviewable diffs
- Avoid silent destructive migration
- Support rollback

## 68.3 Cross-repository release

A shared system change SHOULD follow:

1. Contract change
2. Impact report
3. Consumer compatibility
4. Canary or local reference
5. Release
6. Consumer update
7. Migration
8. Lockfile update

---

# 69. Distribution

## 69.1 Core binary

Provide signed binaries for:

- macOS Apple Silicon
- macOS Intel where supported
- Windows x64
- Windows ARM where practical
- Linux x64
- Linux ARM where practical

## 69.2 Runtime packages

Distribute through native ecosystems:

- npm-compatible registry for web and React Native bridges
- Swift Package Manager for SwiftUI
- Maven-compatible repository for Compose

## 69.3 Plugin

Distribute:

- Codex plugin
- Standalone skill folders
- Generic MCP configuration
- Generic harness documentation

## 69.4 Offline operation

Core repository inspection, validation, generation, Studio use, and local MCP MUST work without a hosted JACQUES service.

External design-tool integrations MAY require network access.

---

# 70. Testing the toolkit itself

The toolkit modifies many repositories and requires a high test bar.

## 70.1 Unit tests

Test:

- Schema parsing
- Path normalization
- Repository detection
- Graph construction
- Presentation resolution
- Override precedence
- Constraints
- Component ownership
- Impact analysis
- Diff generation
- Write allowlists
- Revision checks
- Adapter selection
- Skill capability resolution

## 70.2 Property tests

Verify:

- Resolution is deterministic
- Input ordering does not alter output
- Persist and reload preserve semantics
- Generated output never references unknown variables
- Paths never escape roots
- Cycles are rejected
- Stale revisions do not overwrite current state
- Reset returns to canonical state
- Repeated generation is idempotent

## 70.3 Golden tests

Maintain goldens for:

- CSS
- TypeScript
- React Native
- Swift
- Kotlin
- Manifest normalization
- Change packets
- Component contracts
- Review bundles
- CLI JSON
- Repository patches
- `DESIGN.md` exports

## 70.4 Fixture repositories

Required fixtures:

```text
React SPA
Vue SPA
Solid SPA
Svelte SPA
React Native application
SwiftUI application
Compose application
Tauri plus React
Tauri plus Solid
Embedded design system
Monorepo package design system
External design-system consumer
Multiple surfaces
Microfrontend host and remote
```

Each tests:

- Detection
- Inspection
- Generation
- Dev-bridge installation
- Static validation
- Build
- Component indexing
- Impact
- Idempotence

## 70.5 Integration tests

Test:

- CLI to core
- MCP to core
- Studio to daemon
- Runtime bridge to daemon
- Persistence to generation
- Design adapter to repository
- Skill discovery
- Git diff and rollback
- Concurrent preview sessions
- Concurrent write rejection

## 70.6 MCP conformance

Test:

- Tools
- Resources
- Errors
- Cancellation
- Transports
- Structured output
- Invalid requests
- Mutation authorization
- Production unavailability

## 70.7 Adapter conformance

Every adapter passes:

- Valid detection
- Invalid rejection
- Component indexing
- Binding generation
- Dev bridge
- Static checks
- Fixtures
- Capture plan
- Safe unsupported behavior
- Write-path restrictions
- Idempotence

## 70.8 Native builds

Run:

- React build
- Vue build
- Solid build
- Svelte build
- React Native build
- Swift package tests
- iOS sample build
- Compose tests
- Android sample build
- Tauri smoke build

## 70.9 Fuzzing

Fuzz:

- YAML
- JSON
- Contracts
- Change packets
- SVG
- Design manifests
- Paths
- MCP payloads

## 70.10 Mutation testing

Periodically test:

- Path allowlists
- Revision protection
- Generated-file protection
- Rollback
- Constraint enforcement
- Import enforcement

## 70.11 Reproducibility

Control:

- Clock
- Random seed
- Temporary roots
- Newlines
- File ordering
- Path separators
- Locale
- Time zone
- Generated IDs

Equivalent input must produce equivalent normalized output.

## 70.12 Skill evaluations

Evaluate:

- Top-level routing
- Naive requests
- Specialist selection
- External skill binding
- Cold-pass ordering
- Mutation authorization
- Design-system promotion
- Review completeness
- Failure recovery

LLM evaluations are not deterministic merge gates.

---

# 71. Toolkit CI

## 71.1 Fast matrix

- Rust formatting
- Rust lint
- Unit tests
- Property tests
- Schema tests
- Goldens
- CLI tests
- MCP tests
- Studio build
- Web adapter checks

## 71.2 Adapter matrix

Run affected adapters based on changed files.

## 71.3 Full release matrix

| Environment | Work |
|---|---|
| Linux | Core, web, React Native, Compose, Android |
| macOS | Core, web, React Native, SwiftUI, Tauri |
| Windows | Core, web, path and process behavior |
| Browsers | Chromium, focused Firefox and WebKit |
| MCP | Protocol conformance |
| Fixtures | Full topology matrix |

## 71.4 Scheduled robustness

- Fuzzing
- Mutation testing
- Full native samples
- Full topology suite
- Dependency updates
- Reproducibility
- Performance regression

---

# 72. Full implementation plan

Sequencing manages risk. It does not reduce scope.

## Phase 1: deterministic kernel

Deliver:

- Rust workspace
- Schemas
- Workspace protocol
- Lockfile
- Repository graph
- Presentation resolver
- Generator
- Safe persistence
- CLI
- Core tests
- MCP foundation

## Phase 2: design contracts

Deliver:

- `DESIGN.md` support
- Layering
- Stitch-compatible export
- DTCG export
- Brand contract
- Presentation registry
- Component contract
- UI change packet
- Review bundle

## Phase 3: agent workflow

Deliver:

- `$jacques`
- Six specialist skills
- Plugin
- Skill-capability registry
- External skill discovery
- Harness integration
- `interface-intuition-audit` binding

## Phase 4: web surface family

Deliver:

- Web adapter foundation
- React
- Vue
- Solid
- Svelte
- Runtime bridges
- Fixture hosts
- Browser checks
- Tauri support

## Phase 5: Presentation Studio

Deliver:

- Studio
- Inspect mode
- Live preview
- Profiles
- Modes
- Persistence
- Affected-component view
- Accessibility constraints
- MCP integration

## Phase 6: React Native

Deliver:

- Generated bindings
- Runtime bridge
- Fixture host
- Screenshot integration
- Accessibility integration
- Sample application
- Conformance suite

## Phase 7: SwiftUI

Deliver:

- Swift package
- Generated bindings
- Environment integration
- Runtime bridge
- Fixture host
- Snapshot tests
- Accessibility helpers
- Sample application
- Conformance suite

## Phase 8: Compose

Deliver:

- Kotlin package
- Generated bindings
- `CompositionLocal`
- Runtime bridge
- Fixture host
- Screenshot tests
- Accessibility helpers
- Sample application
- Conformance suite

## Phase 9: design integrations

Deliver:

- Screenshot intake
- HTML intake
- SVG and PDF intake
- Affinity
- Penpot
- Figma
- Stitch
- Generic MCP design source
- Design comparison
- Change-packet generation
- Asset validation

## Phase 10: design-system evolution

Deliver:

- Component registry
- Promotion
- Contribution packets
- API compatibility
- Consumer impact
- Cross-surface contracts
- Migration generation

## Phase 11: topology and delivery

Deliver:

- Embedded mode
- Monorepo mode
- External design-system mode
- Multi-repository mode
- Microfrontend mode
- Cloud development
- CI adapters
- Git-provider adapters
- Release compatibility

## Phase 12: hardening

Deliver:

- Full adapter matrix
- Full fixtures
- MCP conformance
- Fuzzing
- Mutation testing
- Reproducibility
- Performance tuning
- Documentation
- Example repositories
- Plugin evaluations
- Novice usability testing of JACQUES itself

---

# 73. First reference implementation

OptionLab should be the first reference implementation.

The representative vertical slice SHOULD include:

- Page hierarchy
- Human-readable data
- Form or filters
- Primary and secondary actions
- Loading
- Empty
- Error
- Stale
- Offline
- Dialog or menu
- Responsive behavior
- Long content
- Domain status
- Data-heavy region
- Consequential action
- Presentation Studio tuning
- Component promotion candidate

The existing acceptable shell SHOULD be preserved.

Migration SHOULD proceed page by page.

---

# 74. Consumer-repository migration

## Phase 1: audit

Produce:

- Framework report
- Build report
- Tailwind inventory
- UI dependency report
- Token report
- Icon report
- Form and state report
- Test report
- Brand report
- Raw-data exposure report
- Visual-defect inventory
- Route screenshots
- Representative screen recommendation

## Phase 2: foundation

Add:

- Brand snapshot
- `DESIGN.md`
- Presentation registry
- Generated values
- Foundation styles
- Import boundaries
- No-growth legacy rules

## Phase 3: initial components

Build only components required by the representative screen.

## Phase 4: Studio and enforcement

Add:

- Presentation Studio bridge
- Component inspection
- Raw-value checks
- Accessibility checks
- Overflow checks
- Fixture host

## Phase 5: representative slice

Migrate one complete screen.

## Phase 6: review

Remove:

- Unnecessary props
- Accidental abstractions
- Duplicate patterns
- Raw records
- Feature styling
- Unapproved controls

## Phase 7: page-by-page migration

For each area:

1. Convert raw data to content model.
2. Separate content from presentation.
3. Replace raw controls.
4. Move styles to approved mechanism.
5. Replace shared literals with presentation variables.
6. Remove Tailwind.
7. Add states.
8. Test keyboard behavior.
9. Test narrow layouts.
10. Test long content.
11. Run raw-value detection.
12. Tune through Studio.
13. Persist.
14. Review screenshots.
15. Delete obsolete code.

## Phase 8: legacy removal

Remove legacy styling only after zero production usage.

---

# 75. Acceptance criteria

The product is not complete until all criteria below are satisfied.

## 75.1 Core

- One Rust binary works on macOS, Windows, and Linux.
- CLI, daemon, MCP, and Studio use the same engine.
- Mutations are revision-protected.
- Generation is deterministic.
- Contracts are schema-validated.
- Core tests pass.

## 75.2 Contracts

- Workspace manifest works.
- Lockfile works.
- `DESIGN.md` works.
- Layered design files work.
- Stitch-compatible export works.
- DTCG export works.
- Presentation registry works.
- Component contracts work.
- Change packets work.
- Review bundles work.

## 75.3 Agent experience

- Top-level skill handles naive end-to-end requests.
- Specialist skills are independently usable.
- External skills bind by capability.
- Existing harnesses are preserved.
- Harness bootstrap works.
- Codex is the best-supported host.
- Other MCP- and skill-capable hosts work.

## 75.4 Surfaces

- React passes conformance.
- Vue passes conformance.
- Solid passes conformance.
- Svelte passes conformance.
- React Native passes conformance.
- SwiftUI passes conformance.
- Compose passes conformance.
- Tauri integration works.

## 75.5 Design tools

- Running-app capture works.
- Screenshot intake works.
- HTML intake works.
- Affinity round-trip works.
- Penpot integration works.
- Figma integration works when configured.
- Stitch interoperability works.
- Core workflows do not require Figma.

## 75.6 Presentation Studio

- One Studio controls all supported surfaces.
- Preview is immediate where platform permits.
- Persistence is explicit.
- Provenance is visible.
- Constraints are enforced.
- Production excludes developer tooling.

## 75.7 MCP

- MCP and Studio share a service.
- Resources work.
- Typed tools work.
- Arbitrary file writes are impossible.
- Arbitrary CSS is impossible.
- Stale writes are rejected.
- Production exposes no MCP presentation service.

## 75.8 Design systems

- Embedded systems work.
- Monorepo systems work.
- External repositories work.
- Component promotion works.
- Cross-surface contracts work.
- Consumer impact works.
- Breaking changes are identified.

## 75.9 Quality

- Human-readable output rules are enforced.
- Control-density rules are enforced where deterministic.
- Accessibility checks work.
- Overflow checks work.
- Visual review bundles work.
- Native and web fixtures work.
- Generated artifacts are reproducible.
- JACQUES itself passes novice-usability review.

## 75.10 Security

- Write roots are enforced.
- Path traversal is blocked.
- Persistence is atomic.
- Revision protection works.
- External assets are validated.
- Screenshots remain local by default.
- Production exclusion is verified.
- MCP does not expose arbitrary execution.

---

# 76. Definition of done for the first complete production release

The first complete production release has delivered:

1. Rust engine
2. Native binary
3. Local daemon
4. MCP server
5. Presentation Studio
6. Workspace manifest
7. Lockfile
8. `DESIGN.md`
9. DTCG export
10. Brand contract
11. Presentation registry
12. Component contracts
13. UI change packets
14. Review bundles
15. Top-level skill
16. Six specialist skills
17. Codex plugin
18. Generic skill distribution
19. Harness integration
20. External-skill binding
21. `interface-intuition-audit` support
22. React adapter
23. Vue adapter
24. Solid adapter
25. Svelte adapter
26. React Native adapter
27. SwiftUI adapter
28. Compose adapter
29. Tauri support
30. Affinity adapter
31. Penpot adapter
32. Figma adapter
33. Stitch interoperability
34. Screenshot adapter
35. HTML adapter
36. Generic asset adapters
37. Component promotion
38. Cross-repository contribution
39. Change-aware CI
40. Full deterministic test suite
41. Adapter conformance
42. MCP conformance
43. Fixture repositories
44. Fuzzing
45. Mutation testing
46. Reproducibility
47. Documentation
48. Example projects
49. OptionLab reference implementation
50. Toolkit novice-usability validation

---

# 77. Final decision hierarchy

When resolving implementation questions:

1. Correct semantics
2. Accessibility
3. Truthful behavior
4. Human-readable output
5. Clear user outcome
6. Content and presentation separation
7. Clear hierarchy
8. Fewer controls
9. Simple feature code
10. Native platform behavior
11. Narrow APIs
12. Semantic presentation variables
13. Plain platform-native styling
14. Existing dependencies
15. Private headless behavior
16. Repeated clear code
17. New abstraction after demonstrated reuse
18. New dependency only when materially better

When resolving brand questions:

1. Preserve brand meaning.
2. Preserve accessibility.
3. Preserve application usability.
4. Map brand semantics into application semantics.
5. Document divergence.
6. Do not consume raw brand primitives in components.
7. Promote application discoveries upstream only through review.

When resolving presentation questions:

1. Preserve meaning.
2. Preserve critical context.
3. Preserve primary task.
4. Remove unnecessary controls.
5. Use an existing pattern.
6. Use registered variables.
7. Use approved typography and spacing.
8. Use neutral surfaces.
9. Use emphasis sparingly.
10. Recompose for available space.
11. Add a variable only for a real shared decision.
12. Add a pattern only after explicit review.

When using Presentation Studio:

1. Inspect before changing.
2. Change registered values only.
3. Preview before persisting.
4. Validate continuously.
5. Review affected components.
6. Compare brand-derived values.
7. Capture before and after.
8. Persist only when authorized.
9. Review exact diff.
10. Never update baselines merely to bless a change.

---

# 78. Final governing principles

> The higher-level brand system is the source of truth for cross-media identity.

> The surface presentation registry is the source of truth for exact application presentation.

> `DESIGN.md` is the universal human and agent entry point.

> Content communicates meaning. Behavior determines action. Semantic state communicates condition. Presentation determines appearance.

> Every intentional shared presentation choice is a semantic variable, controlled recipe, or documented invariant.

> Humans and agents use the same contracts, validation, preview system, and persistence boundary.

> The CLI is infrastructure. The agent conversation and Presentation Studio are the product experience.

> Skills decide how to perform the workflow. The Rust engine performs deterministic operations. MCP gives agents typed access. Presentation Studio gives humans visual access. CI enforces what can be proven.

> Known bad UI should be illegal. Approved UI should be protected. New visual judgment should be reviewed explicitly.

> Feature agents compose approved design decisions. They do not invent each screen from scratch.

> The application depends on its own UI language. Third-party libraries may support that language privately, but they must never define the application architecture.
