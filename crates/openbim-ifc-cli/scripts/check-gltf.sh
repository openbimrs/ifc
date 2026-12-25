#!/usr/bin/env bash
# Validate what `openbim-ifc export` writes with the Khronos glTF validator
# (#460): .glb and .gltf of fixtures with placements far from the origin,
# colours, openings and nothing to draw. Any error or warning fails.
# Needs Node and the root package.json's pinned `gltf-validator` (`npm ci`).
set -euo pipefail

crate_dir="$(cd "$(dirname "$0")/.." && pwd)"
cd "$crate_dir/../.."
target_dir="${CARGO_TARGET_DIR:-$PWD/target}"
cargo build -p openbim-ifc-cli --features mesh
binary="$target_dir/debug/openbim-ifc"

out="$(mktemp -d)"
trap 'rm -rf "$out"' EXIT

# export <name> <fixture> [argument...]: exit 1 is a product left out, which
# still writes a file; anything above it is a failure.
export_both() {
    local name="$1" fixture="$2" code
    shift 2
    for format in glb gltf; do
        code=0
        "$binary" export "test/fixtures/$fixture" "$out/$name.$format" "$@" 2>/dev/null || code=$?
        if [ "$code" -gt 1 ]; then
            echo "check-gltf: export of $fixture exited $code" >&2
            exit 1
        fi
    done
}

export_both placed synthetic-bindings/binding_geometry.ifc
export_both coloured synthetic-colour/material_colour.ifc
export_both openings synthetic-lowering/flush_openings_site_placements.ifc
export_both empty synthetic-bindings/binding_geometry.ifc --context Plan

node "$crate_dir/scripts/check-gltf.mjs" "$out" 8
