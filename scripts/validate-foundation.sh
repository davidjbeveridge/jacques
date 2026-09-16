#!/usr/bin/env bash
set -euo pipefail

workspace_root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$workspace_root"

cargo fmt --check
bash scripts/validate-phase-1-kernel-evidence.sh
cargo test --workspace
cargo test -p jaques-mcp conformance
cargo test -p jaques-mcp --test stdio
cargo clippy --workspace --all-targets -- -D warnings
node scripts/validate-source-integrity.mjs
node scripts/test-source-integrity.mjs
scripts/validate-phase-4a-receipt-ledger.sh
bash scripts/validate-react-vite-fixture.sh
bash scripts/validate-vue-vite-fixture.sh
bash scripts/validate-solid-vite-fixture.sh
bash scripts/validate-svelte-vite-fixture.sh
bash scripts/validate-tauri-react-fixture.sh
node --check scripts/validate-tauri-react-runtime-fixture.mjs
bash scripts/validate-react-native-expo-fixture.sh
bash scripts/validate-swiftui-spm-fixture.sh
node --check scripts/validate-swiftui-runtime-fixture.mjs
bash scripts/validate-compose-static-fixture.sh
bash scripts/test-native-runtime-preflight.sh
bash scripts/test-interface-intuition-evidence.sh
node scripts/validate-plugin-distribution-fixture.mjs
node scripts/test-html-screenshot-evidence.mjs
cargo run -q -p jaques-cli -- validate --workspace .
cargo run -q -p jaques-cli -- validate --workspace fixtures/minimal
cargo run -q -p jaques-cli -- registry validate design/presentation/registry.yaml
cargo run -q -p jaques-cli -- registry validate fixtures/minimal/presentation-registry.yaml
cargo run -q -p jaques-cli -- component validate fixtures/minimal/component-contract-button.yaml
cargo run -q -p jaques-cli -- component registry validate fixtures/minimal/component-registry.yaml
cargo run -q -p jaques-cli -- component promote --workspace . --request fixtures/minimal/component-promotion-request.yaml --dry-run --json >/dev/null
cargo run -q -p jaques-cli -- change validate fixtures/minimal/ui-change-packet-strategy-results.yaml
cargo run -q -p jaques-cli -- review validate fixtures/minimal/review-bundle-strategy-results.yaml
cargo run -q -p jaques-cli -- review evidence --workspace . --descriptor fixtures/minimal/review-evidence-strategy-results.yaml --json >/dev/null
cargo run -q -p jaques-cli -- brand validate fixtures/minimal/brand-snapshot.yaml
cargo run -q -p jaques-cli -- design contract validate fixtures/design-contract/extended-jaques/DESIGN.md
cmp -s \
  <(cargo run -q -p jaques-cli -- design contract export --profile extended-jaques fixtures/design-contract/extended-jaques/DESIGN.md) \
  fixtures/design-contract/extended-jaques/DESIGN.md
cmp -s \
  <(cargo run -q -p jaques-cli -- design contract export --profile strict-stitch fixtures/design-contract/extended-jaques/DESIGN.md) \
  fixtures/design-contract/strict-stitch/expected-DESIGN.md
cmp -s \
  <(cargo run -q -p jaques-cli -- design contract flatten --workspace fixtures/layered-design --surface web) \
  fixtures/layered-design/expected-DESIGN.md
cargo run -q -p jaques-cli -- design contract export --target dtcg fixtures/dtcg/simple-presentation-registry.yaml >/dev/null
cargo run -q -p jaques-cli -- design validate affinity --workspace fixtures/affinity-sidecar --sidecar design/affinity/brand-system.affinity.yaml --json >/dev/null
cargo run -q -p jaques-cli -- design validate penpot --workspace fixtures/penpot-export --bundle design/penpot/brand-export.penpot.yaml --json >/dev/null
cargo run -q -p jaques-cli -- design validate figma --workspace fixtures/figma-export --bundle design/figma/brand-export.figma.yaml --json >/dev/null
cargo run -q -p jaques-cli -- design context validate --workspace . --packet fixtures/context-packet/v1/context.packet.yaml --json >/dev/null
cargo run -q -p jaques-cli -- design validate screenshot --workspace fixtures/screenshot-intake --descriptor design/screenshot/local-preview.screenshot.yaml --json >/dev/null
cargo run -q -p jaques-cli -- design validate html --workspace fixtures/html-intake --descriptor design/html/local-capture.html.yaml --json >/dev/null
cargo run -q -p jaques-cli -- design validate asset --workspace fixtures/asset-intake --descriptor design/assets/primary-logo.asset.yaml --json >/dev/null
cargo run -q -p jaques-cli -- design validate mcp-source --workspace fixtures/mcp-design-source --descriptor design/mcp/source.intake.yaml --json >/dev/null
for projection_surface in react-web vue-web solid-web svelte-web react-native swiftui-ios compose-android; do
  cargo run -q -p jaques-cli -- adapter projection --workspace fixtures/semantic-runtime-projection/v1 --surface "$projection_surface" --mode dark --json >/dev/null
done
cargo run -q -p jaques-cli -- adapter conformance validate --workspace . --report fixtures/adapter-conformance/v1/react-vite-report.json --json >/dev/null
cargo run -q -p jaques-cli -- adapter conformance run-react-vite --workspace . --report fixtures/adapter-conformance/v1/react-vite-report.json --json >/dev/null
cargo run -q -p jaques-cli -- adapter conformance validate --workspace . --report fixtures/adapter-conformance/v1/vue-vite-report.json --json >/dev/null
cargo run -q -p jaques-cli -- adapter conformance run-vue-vite --workspace . --report fixtures/adapter-conformance/v1/vue-vite-report.json --json >/dev/null
cargo run -q -p jaques-cli -- adapter conformance validate --workspace . --report fixtures/adapter-conformance/v1/solid-vite-report.json --json >/dev/null
cargo run -q -p jaques-cli -- adapter conformance run-solid-vite --workspace . --report fixtures/adapter-conformance/v1/solid-vite-report.json --json >/dev/null
cargo run -q -p jaques-cli -- adapter conformance validate --workspace . --report fixtures/adapter-conformance/v1/svelte-vite-report.json --json >/dev/null
cargo run -q -p jaques-cli -- adapter conformance run-svelte-vite --workspace . --report fixtures/adapter-conformance/v1/svelte-vite-report.json --json >/dev/null
if cargo run -q -p jaques-cli -- design contract export --target dtcg fixtures/dtcg/alias-presentation-registry.yaml >/dev/null 2>&1; then
  echo "expected alias-bearing DTCG projection to be unavailable" >&2
  exit 1
fi
cargo run -q -p jaques-cli -- lock validate --workspace .
cargo run -q -p jaques-cli -- lock validate --workspace fixtures/minimal
cargo run -q -p jaques-cli -- check run --workspace . --tier ui --changed scripts/validate-vite-keyboard-accessibility.mjs --json >/dev/null
cargo run -q -p jaques-cli -- check --workspace . --ci
cargo run -q -p jaques-cli -- check --workspace fixtures/minimal --ci
cargo run -q -p jaques-cli -- requirements validate docs/JAQUES-SPEC.md docs/requirements.yaml
cargo run -q -p jaques-cli -- requirements candidates validate \
  docs/JAQUES-SPEC.md docs/requirements.yaml docs/RELEASE-GATES.md \
  docs/normativity-classifications.yaml
cargo run -q -p jaques-cli -- validate DESIGN.md --profile jaques
cargo run -q -p jaques-cli -- validate fixtures/minimal/DESIGN.md --profile jaques

for required_file in \
  docs/JAQUES-SPEC.md \
  docs/BUILD-PLAN.md \
  docs/PHASE-1-ACCEPTANCE.md \
  docs/PHASE-4A-ACCEPTANCE.md \
  docs/LOCKFILE.md \
  docs/AFFINITY-SIDECAR.md \
  docs/ASSET-INTAKE.md \
  docs/ADAPTER-CONFORMANCE.md \
  docs/DESIGN-CONTRACT.md \
  docs/REQUIREMENTS.md \
  docs/REVIEWED-CHANGE.md \
  docs/REVIEWED-REGISTRY-CHANGE.md \
  docs/MCP-PREVIEW.md \
  docs/MCP-CONFORMANCE.md \
  docs/PLUGIN-DISTRIBUTION.md \
  docs/CHECK-TIERS.md \
  docs/FOUNDATION-INVENTORY.md \
  docs/adr/0072-authoritative-source-integrity.md \
  docs/NORMATIVITY-CANDIDATES.md \
  docs/requirements.yaml \
  docs/normativity-classifications.yaml \
  docs/SOURCE-RECONCILIATION.md \
  scripts/validate-source-integrity.mjs \
  scripts/test-source-integrity.mjs \
  schemas/jaques-manifest.schema.json \
  schemas/jaques-design-contract-flatten.schema.json \
  schemas/jaques-lockfile.schema.json \
  schemas/jaques-lockfile-v1.1.schema.json \
  schemas/jaques-structural-migration-input-v1.1.schema.json \
  schemas/jaques-workspace-graph.schema.json \
  schemas/jaques-component-contract.schema.json \
  schemas/jaques-component-registry.schema.json \
  schemas/jaques-component-promotion-request.schema.json \
  schemas/jaques-change-plan.schema.json \
  schemas/jaques-ui-change-packet.schema.json \
  schemas/jaques-review-bundle.schema.json \
  schemas/jaques-review-evidence.schema.json \
  schemas/jaques-brand-snapshot.schema.json \
  schemas/jaques-presentation-registry.schema.json \
  schemas/jaques-presentation-inspection.schema.json \
  schemas/jaques-presentation-preview.schema.json \
  schemas/jaques-interface-intuition-evidence.schema.json \
  schemas/jaques-context-packet.schema.json \
  schemas/jaques-skill-evaluation.schema.json \
  schemas/jaques-html-intake.schema.json \
  schemas/jaques-asset-intake.schema.json \
  schemas/jaques-asset-intake-inspection.schema.json \
  schemas/jaques-mcp-design-source-intake.schema.json \
  schemas/jaques-mcp-design-source-snapshot.schema.json \
  schemas/jaques-mcp-design-source-inspection.schema.json \
  schemas/jaques-adapter-conformance-report.schema.json \
  schemas/jaques-adapter-conformance-fixture-manifest.schema.json \
  schemas/jaques-adapter-conformance-inspection.schema.json \
  schemas/jaques-adapter-conformance-run.schema.json \
  schemas/jaques-phase-4a-receipt.schema.json \
  schemas/jaques-normativity-classifications.schema.json \
  design/presentation/registry.yaml \
  jaques.lock.json \
  fixtures/minimal/jaques.lock.json \
  fixtures/workspace-graph-v11/jaques.yaml \
  fixtures/workspace-graph-v11/expected-workspace-graph.json \
  fixtures/workspace-topologies-v11/jaques.yaml \
  fixtures/minimal/component-contract-button.yaml \
  fixtures/minimal/component-registry.yaml \
  fixtures/minimal/component-promotion-request.yaml \
  fixtures/minimal/component-promotion-search.txt \
  fixtures/minimal/ui-change-packet-strategy-results.yaml \
  fixtures/minimal/review-bundle-strategy-results.yaml \
  fixtures/minimal/review-evidence-strategy-results.yaml \
  fixtures/minimal/brand-snapshot.yaml \
  fixtures/semantic-runtime-projection/v1/jaques.yaml \
  fixtures/semantic-runtime-projection/v1/jaques.lock.json \
  fixtures/semantic-runtime-projection/v1/presentation-registry.yaml \
  fixtures/semantic-runtime-projection/v1/brand-snapshot.yaml \
  fixtures/semantic-runtime-projection/v1/DESIGN.md \
  fixtures/semantic-runtime-projection/v1/README.md \
  fixtures/design-contract/extended-jaques/DESIGN.md \
  fixtures/design-contract/strict-stitch/expected-DESIGN.md \
  fixtures/design-contract/invalid-x-jaques.md \
  fixtures/layered-design/jaques.yaml \
  fixtures/layered-design/DESIGN.md \
  fixtures/layered-design/design/shared.md \
  fixtures/layered-design/apps/web/DESIGN.md \
  fixtures/layered-design/expected-DESIGN.md \
  fixtures/dtcg/simple-presentation-registry.yaml \
  fixtures/dtcg/multi-mode-presentation-registry.yaml \
  fixtures/dtcg/alias-presentation-registry.yaml \
  fixtures/affinity-sidecar/jaques.yaml \
  fixtures/affinity-sidecar/design/affinity/brand-system.affinity.yaml \
  fixtures/affinity-sidecar/sources/brand-system.afdesign \
  fixtures/affinity-sidecar/exports/svg/logo-primary.svg \
  fixtures/penpot-export/jaques.yaml \
  fixtures/penpot-export/design/penpot/brand-export.penpot.yaml \
  fixtures/penpot-export/sources/penpot-export.json \
  fixtures/penpot-export/exports/svg/logo-primary.svg \
  fixtures/penpot-export/exports/png/logo-primary.png \
  fixtures/penpot-export/exports/pdf/logo-primary.pdf \
  fixtures/react-vite-bindings/package.json \
  fixtures/react-vite-bindings/package-lock.json \
  fixtures/react-vite-bindings/src/main.jsx \
  fixtures/react-vite-bindings/src/entry-client.jsx \
  fixtures/react-vite-bindings/src/entry-server.jsx \
  fixtures/react-vite-bindings/src/BehaviorFrame.jsx \
  fixtures/react-vite-bindings/src/BehaviorFrame.module.css \
  fixtures/react-vite-bindings/server.mjs \
  fixtures/react-vite-bindings/ssr.html \
  fixtures/react-vite-bindings/vite.ssr-client.config.js \
  fixtures/react-vite-bindings/src/jaques.dev-bridge.ts \
  fixtures/react-vite-bindings/src/jaques.presentation.generated.css \
  fixtures/vue-css-modules/package.json \
  fixtures/vue-css-modules/package-lock.json \
  fixtures/vue-css-modules/vite.config.ts \
  fixtures/vue-css-modules/src/main.ts \
  fixtures/vue-css-modules/src/entry-client.ts \
  fixtures/vue-css-modules/src/entry-server.ts \
  fixtures/vue-css-modules/src/components/BehaviorFrame.vue \
  fixtures/vue-css-modules/src/components/BehaviorFrame.module.css \
  fixtures/vue-css-modules/server.mjs \
  fixtures/vue-css-modules/ssr.html \
  fixtures/vue-css-modules/vite.ssr-client.config.ts \
  fixtures/vue-css-modules/src/jaques.dev-bridge.ts \
  fixtures/vue-css-modules/src/jaques.presentation.generated.css \
  fixtures/solid-css-modules/package.json \
  fixtures/solid-css-modules/package-lock.json \
  fixtures/solid-css-modules/index.html \
  fixtures/solid-css-modules/vite.config.ts \
  fixtures/solid-css-modules/src/main.tsx \
  fixtures/solid-css-modules/src/entry-client.tsx \
  fixtures/solid-css-modules/src/entry-server.tsx \
  fixtures/solid-css-modules/server.mjs \
  fixtures/solid-css-modules/ssr.html \
  fixtures/solid-css-modules/vite.ssr-client.config.ts \
  fixtures/solid-css-modules/vite.ssr-server.config.ts \
  fixtures/solid-css-modules/src/App.tsx \
  fixtures/solid-css-modules/src/components/AccountSummary.tsx \
  fixtures/solid-css-modules/src/components/AccountSummary.module.css \
  fixtures/solid-css-modules/src/components/BehaviorBoundary.tsx \
  fixtures/solid-css-modules/src/jaques.dev-bridge.ts \
  fixtures/solid-css-modules/src/jaques.presentation.generated.css \
  fixtures/svelte-css-modules/package.json \
  fixtures/svelte-css-modules/package-lock.json \
  fixtures/svelte-css-modules/index.html \
  fixtures/svelte-css-modules/vite.config.ts \
  fixtures/svelte-css-modules/src/main.ts \
  fixtures/svelte-css-modules/src/entry-client.ts \
  fixtures/svelte-css-modules/src/entry-server.ts \
  fixtures/svelte-css-modules/server.mjs \
  fixtures/svelte-css-modules/ssr.html \
  fixtures/svelte-css-modules/vite.ssr-client.config.ts \
  fixtures/svelte-css-modules/vite.ssr-server.config.ts \
  fixtures/svelte-css-modules/src/App.svelte \
  fixtures/svelte-css-modules/src/lib/AccountSummary.svelte \
  fixtures/svelte-css-modules/src/lib/AccountSummary.module.css \
  fixtures/svelte-css-modules/src/lib/BehaviorBoundary.svelte \
  fixtures/svelte-css-modules/src/jaques.dev-bridge.ts \
  fixtures/svelte-css-modules/src/jaques.presentation.generated.css \
  fixtures/react-native-expo/package.json \
  fixtures/react-native-expo/package-lock.json \
  fixtures/react-native-expo/app.json \
  fixtures/react-native-expo/tsconfig.json \
  fixtures/react-native-expo/App.tsx \
  fixtures/react-native-expo/src/App.tsx \
  fixtures/react-native-expo/src/components/BalanceCard.tsx \
  fixtures/react-native-expo/src/jaques.native.presentation.generated.ts \
  fixtures/react-native-expo/src/jaques.native.fixtures.generated.ts \
  fixtures/swiftui/Package.swift \
  fixtures/swiftui/Sources/AccountCard.swift \
  fixtures/swiftui/Sources/JAQUESGeneratedPresentation.swift \
  fixtures/swiftui/Sources/JAQUESDevBridge.swift \
  fixtures/swiftui/Sources/JAQUESFixturePlan.swift \
  fixtures/swiftui/App/JAQUESSwiftUIFixtureApp.swift \
  fixtures/swiftui/Verification/JAQUESSwiftUIFixtureVerification.swift \
  fixtures/compose/build.gradle.kts \
  fixtures/compose/settings.gradle.kts \
  fixtures/compose/app/build.gradle.kts \
  fixtures/compose/app/src/main/AndroidManifest.xml \
  fixtures/compose/app/src/main/java/example/AccountCard.kt \
  fixtures/compose/app/src/main/java/example/MainActivity.kt \
  fixtures/compose/app/src/main/java/jaques/JAQUESGeneratedPresentation.kt \
  fixtures/compose/app/src/main/java/jaques/JAQUESDevBridge.kt \
  fixtures/compose/app/src/main/java/jaques/JAQUESFixturePlan.kt \
  fixtures/compose/.jaques/plans/compose-preview-plan.json \
  fixtures/compose/.jaques/plans/compose-test-plan.json \
  fixtures/tauri-react-static/package.json \
  fixtures/tauri-react-static/package-lock.json \
  fixtures/tauri-react-static/index.html \
  fixtures/tauri-react-static/vite.config.js \
  fixtures/tauri-react-static/src/main.jsx \
  fixtures/tauri-react-static/src/App.jsx \
  fixtures/tauri-react-static/src/styles.css \
  fixtures/tauri-react-static/src-tauri/Cargo.toml \
  fixtures/tauri-react-static/src-tauri/Cargo.lock \
  fixtures/tauri-react-static/src-tauri/build.rs \
  fixtures/tauri-react-static/src-tauri/tauri.conf.json \
  fixtures/tauri-react-static/src-tauri/src/main.rs \
  fixtures/tauri-react-static/src-tauri/capabilities/default.json \
  fixtures/tauri-react-static/src-tauri/icons/icon.svg \
  fixtures/tauri-react-static/src-tauri/icons/icon.png \
  fixtures/tauri-react-static/README.md \
  scripts/validate-vite-fixture.sh \
  scripts/validate-vite-dev-bridge-browser.mjs \
  scripts/validate-vite-keyboard-accessibility.mjs \
  scripts/validate-react-vite-fixture.sh \
  scripts/validate-react-vite-ssr-fixture.sh \
  scripts/validate-react-vite-ssr-fixture.mjs \
  scripts/validate-vue-vite-fixture.sh \
  scripts/validate-vue-vite-ssr-fixture.sh \
  scripts/validate-vue-vite-ssr-fixture.mjs \
  scripts/validate-solid-vite-fixture.sh \
  scripts/validate-solid-vite-ssr-fixture.sh \
  scripts/validate-solid-vite-ssr-fixture.mjs \
  scripts/validate-svelte-vite-fixture.sh \
  scripts/validate-svelte-vite-ssr-fixture.sh \
  scripts/validate-svelte-vite-ssr-fixture.mjs \
  scripts/validate-tauri-react-fixture.sh \
  scripts/validate-tauri-react-runtime-fixture.mjs \
  scripts/run-phase-4a-receipt.mjs \
  scripts/validate-phase-4a-receipt-ledger.sh \
  scripts/validate-react-native-expo-fixture.sh \
  scripts/validate-swiftui-spm-fixture.sh \
  scripts/validate-swiftui-runtime-fixture.mjs \
  scripts/validate-compose-static-fixture.sh \
  scripts/preflight-native-runtime.sh \
  scripts/test-native-runtime-preflight.sh \
  scripts/validate-interface-intuition-evidence.mjs \
  scripts/test-interface-intuition-evidence.sh \
  scripts/validate-plugin-distribution-fixture.mjs \
  plugins/jaques-plugin/.codex-plugin/plugin.json \
  plugins/jaques-plugin/.mcp.json \
  plugins/jaques-plugin/STARTER-PROMPTS.md \
  plugins/jaques-plugin/EVALUATIONS.md \
  plugins/jaques-plugin/INTEGRATION.md \
  distribution/generic-skill-bundle/README.md \
  distribution/generic-skill-bundle/manifest.json \
  fixtures/plugin-distribution/v1/distribution.fixture.json \
  fixtures/plugin-distribution/v1/plugin-manifest.json \
  scripts/package-studio-dist.sh \
  crates/jaques-daemon/studio-dist/index.html \
  crates/jaques-daemon/studio-dist/jaques-studio.js \
  crates/jaques-daemon/studio-dist/jaques-studio.css \
  docs/adr/0022-bounded-react-vite-generated-bindings.md \
  docs/adr/0023-bounded-vue-vite-generated-bindings.md \
  docs/adr/0024-read-only-affinity-sidecar-intake.md \
  docs/adr/0025-read-only-penpot-export-bundle-intake.md \
  docs/adr/0026-read-only-react-vite-dev-bridge.md \
  docs/adr/0027-read-only-vue-vite-dev-bridge.md \
  docs/adr/0028-deterministic-expo-ios-bundle-export.md \
  docs/adr/0029-read-only-solid-vite-dev-bridge.md \
  docs/adr/0030-read-only-svelte-vite-dev-bridge.md \
  docs/adr/0031-deterministic-swiftui-spm-fixture-build.md \
  docs/adr/0017-native-static-adapter-foundation.md \
  docs/adr/0032-rendered-interface-intuition-evidence-gate.md \
  docs/adr/0034-static-tauri-shell-inspection.md \
  docs/adr/0036-static-skill-routing-evaluation.md \
  docs/adr/0038-canonical-presentation-inspection-parity.md \
  docs/templates/interface-intuition-audit-report.md \
  fixtures/presentation-studio-intuition-audit/fixture.json \
  fixtures/presentation-studio-intuition-audit/evidence.json \
  fixtures/presentation-studio-intuition-audit/report.md \
  fixtures/presentation-studio-intuition-audit/artifacts/cold-desktop-1280x720.jpg \
  fixtures/presentation-studio-intuition-audit/artifacts/cold-mobile-390x844.jpg \
  fixtures/presentation-studio-intuition-audit/artifacts/valid-color-committed.jpg \
  fixtures/presentation-studio-intuition-audit/artifacts/invalid-color.jpg \
  fixtures/presentation-studio-intuition-audit/artifacts/invalid-color-escape-recovered.jpg \
  fixtures/presentation-studio-intuition-audit/artifacts/review-dialog.jpg \
  fixtures/presentation-studio-intuition-audit/artifacts/review-dialog-escape-recovered.jpg \
  fixtures/presentation-studio-intuition-audit/artifacts/mobile-no-horizontal-overflow.jpg \
  fixtures/interface-intuition-evidence-validator/evidence.json \
  fixtures/interface-intuition-evidence-validator/pending-evidence.json \
  fixtures/interface-intuition-evidence-validator/cold-pass.txt \
  fixtures/interface-intuition-evidence-validator/behavioral.txt \
  fixtures/interface-intuition-evidence-validator/required-headings.md \
  fixtures/skill-evaluation/naive-ui-change-approved.yaml \
  fixtures/skill-evaluation/system-adoption-approved.yaml \
  docs/PENPOT-EXPORT-BUNDLE.md \
  docs/FIGMA-EXPORT-BUNDLE.md \
  docs/CONTEXT-PACKET.md \
  docs/SCREENSHOT-INTAKE.md \
  docs/adr/0035-read-only-local-screenshot-intake.md \
  fixtures/screenshot-intake/jaques.yaml \
  fixtures/screenshot-intake/design/screenshot/local-preview.screenshot.yaml \
  fixtures/screenshot-intake/artifacts/local-preview.jpg \
  fixtures/html-intake/jaques.yaml \
  fixtures/html-intake/design/html/local-capture.html.yaml \
  fixtures/html-intake/artifacts/local-capture.html \
  docs/HTML-INTAKE.md \
  fixtures/html-screenshot-evidence/jaques.yaml \
  fixtures/html-screenshot-evidence/artifacts/local-capture.html \
  fixtures/html-screenshot-evidence/design/html/local-capture.html.yaml \
  fixtures/html-screenshot-evidence/design/html/local-capture.evidence.json \
  scripts/validate-html-screenshot-evidence.mjs \
  scripts/test-html-screenshot-evidence.mjs \
  docs/HTML-SCREENSHOT-EVIDENCE.md \
  fixtures/figma-export/jaques.yaml \
  fixtures/figma-export/design/figma/brand-export.figma.yaml \
  fixtures/figma-export/sources/figma-export.json \
  fixtures/figma-export/exports/svg/logo-primary.svg \
  fixtures/figma-export/exports/png/logo-primary.png \
  fixtures/figma-export/exports/pdf/logo-primary.pdf \
  fixtures/context-packet/v1/context.packet.yaml \
  fixtures/context-packet/v1/materials/interaction-principles.md \
  fixtures/asset-intake/design/assets/primary-logo.asset.yaml \
  fixtures/asset-intake/design/assets/guide.asset.yaml \
  fixtures/asset-intake/assets/primary-logo.svg \
  fixtures/asset-intake/assets/guide.pdf \
  fixtures/mcp-design-source/design/mcp/source.intake.yaml \
  fixtures/mcp-design-source/design/mcp/source.snapshot.json \
  fixtures/mcp-conformance/v1/corpus.json \
  fixtures/mcp-conformance/v1/stdio-process-corpus.json \
  fixtures/adapter-conformance/v1/react-vite-report.json \
  fixtures/adapter-conformance/v1/react-vite-fixture-manifest.json \
  fixtures/adapter-conformance/v1/react-vite-adapter-descriptor.json \
  fixtures/adapter-conformance/v1/vue-vite-report.json \
  fixtures/adapter-conformance/v1/vue-vite-fixture-manifest.json \
  fixtures/adapter-conformance/v1/vue-vite-adapter-descriptor.json \
  fixtures/adapter-conformance/v1/solid-vite-report.json \
  fixtures/adapter-conformance/v1/solid-vite-fixture-manifest.json \
  fixtures/adapter-conformance/v1/solid-vite-adapter-descriptor.json \
  fixtures/adapter-conformance/v1/svelte-vite-report.json \
  fixtures/adapter-conformance/v1/svelte-vite-fixture-manifest.json \
  fixtures/adapter-conformance/v1/svelte-vite-adapter-descriptor.json \
  fixtures/phase-4a-receipts/v1/react-vite.json \
  fixtures/phase-4a-receipts/v1/vue-vite.json \
  fixtures/phase-4a-receipts/v1/solid-vite.json \
  fixtures/phase-4a-receipts/v1/svelte-vite.json \
  fixtures/phase-4a-receipts/v1/tauri-react.json \
  docs/adr/0039-read-only-local-html-capture-intake.md \
  docs/adr/0047-adapter-conformance-evidence-gap-foundation.md \
  docs/adr/0040-read-only-component-promotion-planning.md \
  docs/adr/0041-read-only-review-evidence-resolution.md \
  docs/adr/0042-reviewed-design-document-apply.md \
  docs/adr/0043-in-process-studio-mcp-preview.md \
  docs/adr/0044-read-only-generic-asset-intake.md \
  docs/adr/0045-mcp-transcript-conformance-foundation.md \
  docs/adr/0046-offline-external-mcp-design-source-snapshot-intake.md \
  docs/adr/0048-studio-reviewed-design-apply.md \
  docs/adr/0049-reviewed-registry-value-apply.md \
  docs/adr/0050-bounded-solid-svelte-vite-generated-bindings.md \
  docs/adr/0052-bounded-react-vite-ssr-hydration-fixture.md \
  docs/adr/0054-bounded-vue-vite-ssr-hydration-fixture.md \
  docs/adr/0055-bounded-solid-vite-ssr-hydration-fixture.md \
  docs/adr/0056-bounded-svelte-vite-ssr-hydration-fixture.md \
  docs/adr/0057-bounded-vite-behavior-parity-fixture.md \
  docs/adr/0053-pinned-react-vite-conformance-observation.md \
  docs/adr/0058-pinned-vue-vite-conformance-observation.md \
  docs/adr/0059-pinned-solid-vite-conformance-observation.md \
  docs/adr/0060-pinned-svelte-vite-conformance-observation.md \
  docs/adr/0061-bounded-tauri-react-build-and-runtime-fixture.md \
  docs/adr/0062-bounded-swiftui-macos-build-and-runtime-fixture.md \
  docs/adr/0063-real-stdio-mcp-subprocess-transcript-fixture.md \
  docs/adr/0064-deterministic-expo-ios-project-fixture.md \
  docs/adr/0065-opt-in-native-runtime-readiness-preflight.md \
  docs/adr/0066-bounded-tauri-webview-native-accessibility-runtime-proof.md \
  docs/adr/0067-bounded-change-aware-fast-check-planning.md \
  docs/adr/0068-bounded-local-html-screenshot-evidence.md \
  docs/adr/0069-optional-offline-figma-export-bundle-intake.md \
  docs/adr/0070-offline-vendor-neutral-context-packet.md \
  docs/adr/0071-bounded-static-ui-check-tier.md \
  docs/NATIVE-RUNTIME-READINESS.md \
  docs/adr/0051-launch-bound-mcp-reviewed-registry-apply.md \
  jaques.yaml; do
  test -f "$required_file"
done

for required_skill in \
  jaques \
  jaques-bootstrap \
  jaques-design \
  jaques-plan \
  jaques-implement \
  jaques-evolve \
  jaques-review; do
  test -f "skills/$required_skill/SKILL.md"
  test -f "skills/$required_skill/jaques-skill.yaml"
done

awk '
  /^# ADR [0-9][0-9][0-9][0-9]:/ {
    if (seen[$3]++) {
      print "duplicate ADR identifier " $3 > "/dev/stderr"
      failed = 1
    }
  }
  END { exit failed }
' docs/adr/*.md

echo "foundation validation passed"
