#!/usr/bin/env bash

# Cross compile Rust CLI project to Windows and Linux using cross with podman.

set -e

APP_NAME="$(grep -E '^\s*name\s*=' Cargo.toml | grep -o '".*"' | tr -d '"')"
APP_VERSION="$(grep -E '^\s*version\s*=' Cargo.toml | grep -o '".*"' | tr -d '"')"

# Add target names to build here.
# Command to list available targets: rustc --print target-list
TARGETS=(
    "x86_64-unknown-linux-gnu"
    "x86_64-unknown-linux-musl"
    "x86_64-pc-windows-gnu"
)

# Additional files to add. Filenames and directories are supported. Paths start
# from root of project.
FILES=(
    "LICENSE"
    "README.md"
    "EXAMPLES.md"
    "TEMPLATE.md"
    "templates"
)

# Make sure cross uses podman instead docker.
export CROSS_CONTAINER_ENGINE=podman

# Make sure Cargo.toml contains following setting, so that Windows builds are
# forced to be statically linked:
#
#   [target.x86_64-pc-windows-gnu]
#   rustflags = ["-C", "link-arg=-static-libgcc"]
#

echo "Cleaning up previous builds..."
cargo clean
rm -rf dist
mkdir -p dist

for target in "${TARGETS[@]}"; do
    package_name="${APP_NAME}-v${APP_VERSION}-${target}"

    echo "Building ${package_name}..."
    cross build --release --target "${target}"

    if [[ "${target}" =~ windows ]]; then
        zip "dist/${package_name}.zip" -j "target/${target}/release/${APP_NAME}.exe"
        zip "dist/${package_name}.zip" -r "${FILES[@]}"
    else
        tar -czf "dist/${package_name}.tar.gz" "${FILES[@]}" \
            -C "target/${target}/release/" "${APP_NAME}"
    fi
done

echo "Cross compilation and packaging complete!"
echo "Distribution files are located in dist/ directory"
echo ""
echo "Created packages:"
ls -la dist/
