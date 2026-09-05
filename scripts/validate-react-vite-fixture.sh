#!/usr/bin/env bash
set -euo pipefail

script_root="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
bash "$script_root/validate-vite-fixture.sh" react-vite-bindings
