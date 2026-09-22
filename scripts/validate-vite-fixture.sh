#!/usr/bin/env bash
set -euo pipefail

fixture_name="${1:?usage: validate-vite-fixture.sh <react-vite-bindings|vue-css-modules|solid-css-modules|svelte-css-modules>}"
case "$fixture_name" in
  react-vite-bindings|vue-css-modules|solid-css-modules|svelte-css-modules) ;;
  *)
    echo "unsupported Vite fixture: $fixture_name" >&2
    exit 2
    ;;
esac

workspace_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
fixture_root="$workspace_root/fixtures/$fixture_name"

cleanup() {
  rm -rf "$fixture_root/node_modules" "$fixture_root/dist"
}
trap cleanup EXIT

cleanup
cd "$fixture_root"
npm ci
npm run build

if [[ "$fixture_name" == "react-vite-bindings" ]] \
  && rg -q --glob '*.js' '__JACQUES_REACT_DEV_BRIDGE__' "$fixture_root/dist"; then
  echo "production React/Vite build must not install the JACQUES development bridge" >&2
  exit 1
fi

if [[ "$fixture_name" == "vue-css-modules" ]] \
  && rg -q --glob '*.js' '__JACQUES_VUE_DEV_BRIDGE__' "$fixture_root/dist"; then
  echo "production Vue/Vite build must not install the JACQUES development bridge" >&2
  exit 1
fi

if [[ "$fixture_name" == "solid-css-modules" ]] \
  && rg -q --glob '*.js' '__JACQUES_SOLID_DEV_BRIDGE__' "$fixture_root/dist"; then
  echo "production Solid/Vite build must not install the JACQUES development bridge" >&2
  exit 1
fi

if [[ "$fixture_name" == "svelte-css-modules" ]] \
  && rg -q --glob '*.js' '__JACQUES_SVELTE_DEV_BRIDGE__' "$fixture_root/dist"; then
  echo "production Svelte/Vite build must not install the JACQUES development bridge" >&2
  exit 1
fi
