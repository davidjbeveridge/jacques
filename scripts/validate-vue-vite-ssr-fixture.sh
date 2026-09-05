#!/usr/bin/env bash
set -euo pipefail

script_root="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
exec node "$script_root/validate-vue-vite-ssr-fixture.mjs"
