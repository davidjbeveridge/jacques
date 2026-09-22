#!/usr/bin/env bash
# Package the one verified Vite Studio build into the daemon's fixed embed set.
#
# This is intentionally narrower than a generic static-site copier: the daemon
# has exactly one HTML document, one JavaScript module, and one stylesheet.
set -euo pipefail

workspace_root="$(cd "$(dirname "$0")/.." && pwd)"
source_dir="${1:-$workspace_root/studio/presentation-studio/dist}"
destination_dir="$workspace_root/crates/jacques-daemon/studio-dist"

if [[ ! -d "$source_dir" ]]; then
  echo "Studio Vite build directory does not exist: $source_dir" >&2
  exit 1
fi

mapfile -t files < <(cd "$source_dir" && find . -type f -print | LC_ALL=C sort)
if (( ${#files[@]} != 3 )) \
  || [[ "${files[0]}" != "./assets/"*.css ]] \
  || [[ "${files[1]}" != "./assets/"*.js ]] \
  || [[ "${files[2]}" != "./index.html" ]]; then
  echo "Studio build must contain exactly index.html, one assets/*.css, and one assets/*.js" >&2
  exit 1
fi

css_file="${files[0]#./}"
js_file="${files[1]#./}"
if [[ ! "$css_file" =~ ^assets/[A-Za-z0-9._-]+\.css$ ]] \
  || [[ ! "$js_file" =~ ^assets/[A-Za-z0-9._-]+\.js$ ]]; then
  echo "Studio asset filenames are not safe fixed-embed inputs" >&2
  exit 1
fi

source_index="$source_dir/index.html"
if ! grep -Fq "src=\"/$js_file\"" "$source_index" \
  || ! grep -Fq "href=\"/$css_file\"" "$source_index"; then
  echo "Studio index.html does not reference the verified JavaScript and CSS assets" >&2
  exit 1
fi

staging_dir="$(mktemp -d)"
cleanup() { rm -rf "$staging_dir"; }
trap cleanup EXIT

sed \
  -e "s|/$js_file|/assets/jacques-studio.js|g" \
  -e "s|/$css_file|/assets/jacques-studio.css|g" \
  "$source_index" > "$staging_dir/index.html"

if ! grep -Fq 'src="/assets/jacques-studio.js"' "$staging_dir/index.html" \
  || ! grep -Fq 'href="/assets/jacques-studio.css"' "$staging_dir/index.html"; then
  echo "Studio index rewrite did not produce the fixed daemon routes" >&2
  exit 1
fi

install -d "$destination_dir"
install -m 0644 "$staging_dir/index.html" "$destination_dir/index.html"
install -m 0644 "$source_dir/$js_file" "$destination_dir/jacques-studio.js"
install -m 0644 "$source_dir/$css_file" "$destination_dir/jacques-studio.css"

echo "Packaged fixed Studio embed assets into $destination_dir"
