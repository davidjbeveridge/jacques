# Jacques

**Reusable design-system skills for coding agents, backed by deterministic UI tooling.**

<img src="https://lumiere-a.akamaihd.net/v1/images/jacque_fc_finding-nemo_t_28536299.jpeg?region=0%2C0%2C600%2C600" alt="Jacques, the cleaner shrimp from Finding Nemo" width="280">

Named after the meticulous cleaner shrimp from *Finding Nemo*.
[Image: Disney/Pixar, via Disney Japan](https://www.disney.co.jp/fc/pixar/finding-nemo/character/jacque).
This independent project is not affiliated with Disney or Pixar. The character image is not project-owned artwork.

Jacques helps a coding agent establish design rules, plan and implement UI changes,
and verify the result. Reuse it across projects instead of rebuilding your design
workflow in every conversation. Ordinary changes need one agent; supported
validation, generation, and drift checks run without model calls.

The executable and entry skill are both **`jacques`**. Specialist skills use the
`jacques-` prefix. See [migration instructions](docs/RENAMING.md) for older installations.

## Install

You need Git, Rust/Cargo (Rust 1.85 or newer), Node.js, and access to this private
repository. Install on the machine where your coding agent runs. This is a
source-based development installation.

```sh
git clone git@github.com:davidjbeveridge/jacques.git
cd jacques
cargo build --locked -p jacques-cli
```

### Recommended: project-local skills

Replace `/absolute/path/to/your-project` with your consumer project:

```sh
node scripts/install-local.mjs \
  --skills-dir /absolute/path/to/your-project/.codex/skills
```

This installs seven skills into that project and the executable into
`~/.local/bin/jacques`. It does not create design rules or change application code.

For a user-level installation instead:

```sh
node scripts/install-local.mjs
```

That installs skills into `~/.codex/skills`. After installation, start a fresh
Codex task in your consumer project so its skill catalog can refresh.

Verify the executable:

```sh
~/.local/bin/jacques --help
```

Add `~/.local/bin` to PATH if you want to type just `jacques`. Repeat installation
is supported; the installer refuses to overwrite locally modified managed
files. See [custom destinations and installation details](docs/LOCAL-INSTALL.md).

## Use it

Open your consumer project in Codex and paste this setup prompt:

> Use the jacques skill to set up this project's design system. Inspect
> the existing UI and conventions, preserve product behavior, and create the
> minimum reusable design guidance and supported configuration. Verify the setup
> and explain what is ready. Keep this task scoped to setup.

For a UI change:

> Use jacques to improve [screen or component]. The desired change is
> [describe it]. Reuse our design rules and components, preserve existing
> behavior, implement the change, and verify the affected screen. Prefer
> deterministic checks and keep the work bounded.

Installation and project setup are separate. Setup establishes project-specific
guidance such as `DESIGN.md` and supported JACQUES configuration. Once configured,
validate without model calls:

```sh
~/.local/bin/jacques check --workspace /absolute/path/to/your-project --ci --json
```

For a configured Next.js surface named `web`, check generated bindings:

```sh
~/.local/bin/jacques generate next-bindings validate \
  --workspace /absolute/path/to/your-project --surface web --json
```

Use your declared surface ID. Static checks do not replace browser,
accessibility, or native runtime verification. Generation uses explicit
plan/apply steps; see the [Next.js adoption guide](docs/NEXTJS-ADOPTION.md)
and `jacques --help` for commands.

## Webflow mode

Select Webflow explicitly in your request:

> Use jacques in Webflow mode to fix [issue] on [site ID or URL]. Use the
> connected Webflow MCP or Data API. Preserve the site's existing design system,
> native editability and content bindings. Keep the change scoped to the issue.

Or for a new capability:

> Use jacques in Webflow mode to add a blog to [site ID or URL]. Reuse the site's
> components and classes, design an appropriate CMS model, and implement the
> listing and article template in Webflow.

The same seven skills and workflow apply. The mode adds native component/class,
CMS, Ecommerce, performance, SEO and transport practices, loaded only when relevant.
It uses available Webflow MCP/API access; it does not add a CLI flag, install a
Webflow connection or claim a deterministic Webflow adapter. Local Jacques checks
retain their existing coverage. A remote-only site does not need a fabricated
local manifest to use the mode.

Verification is proportional to the requested change: use the cheapest reliable
evidence, investigate actual uncertainty and stop when the result is established.
See the [mode instructions](skills/jacques/references/webflow-mode.md). Re-run the
existing installer after updating this checkout to include the bundled references;
unchanged installer-owned files upgrade without overwriting local edits.

## Included skills

| Skill | Purpose |
| --- | --- |
| `jacques` | Entry point that selects the appropriate workflow |
| `jacques-bootstrap` | Adopt the system in a project |
| `jacques-design` | Define the intended UI and states |
| `jacques-plan` | Plan bounded implementation work |
| `jacques-implement` | Implement the planned change |
| `jacques-evolve` | Update shared design rules and reusable elements |
| `jacques-review` | Review against the project's contracts |

## Current status

Ready for local development and testing: the seven skills, local installer,
deterministic toolkit, and explicit Webflow agent mode. TradeAssembly Studio is
the first consumer proof,
with Next.js token bindings and a tested Strategy Library iteration. Studio is
an example consumer, not a dependency.

This is not a finished production release. Second-project reuse, the visual
editor, and broader platform/runtime proof remain on the roadmap. The Studio
proof does not establish complete React/Tauri runtime support.

- [Build status and verification](docs/BUILD-STATUS.md)
- [Delivery roadmap](docs/EXECUTION-PLAN.md)
- [Full product specification](docs/JACQUES-SPEC.md)
- [Validation boundaries](docs/CHECK-TIERS.md)
- [Historical implementation notes](docs/IMPLEMENTATION-HISTORY.md)

## Releases

`main` contains only passing, integrated checkpoints. Release creation is
explicit and local: it versions the Rust workspace, plugin, and Studio together;
runs the full release gate; builds a native bundle containing `jacques` and the
seven skills; then creates an immutable Git tag and GitHub Release. See the
[release instructions](docs/RELEASES.md).

## Develop

```sh
cargo test --locked --workspace
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
node --test scripts/install-local.test.mjs scripts/skill-files.test.mjs scripts/sync-skill-package.test.mjs
```

Follow the [execution policy](AGENTS.md) for bounded milestones and verification.
Crates, configuration formats, generated files, and skills use `jacques` naming.

## License

Jacques is proprietary software. Copyright © 2026 MakeLark, LLC. See
[LICENSE](LICENSE).
