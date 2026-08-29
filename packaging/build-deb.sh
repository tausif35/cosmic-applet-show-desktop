#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
project_root="$(cd -- "$script_dir/.." && pwd)"
output_dir="${1:-$project_root/../outputs}"
binary="$project_root/target/release/cosmic-applet-show-desktop"
package_name="cosmic-applet-show-desktop_0.1.0_amd64.deb"

if [[ ! -x "$binary" ]]; then
    echo "Release binary not found: $binary" >&2
    echo "Run cargo build --release before packaging." >&2
    exit 1
fi

if [[ "$(dpkg --print-architecture)" != "amd64" ]]; then
    echo "This package recipe supports amd64 only." >&2
    exit 1
fi

mkdir -p "$output_dir"
output_dir="$(cd -- "$output_dir" && pwd)"
stage="$(mktemp -d)"
trap 'rm -rf -- "$stage"' EXIT
chmod 0755 "$stage"

install -Dm0755 "$binary" "$stage/usr/bin/cosmic-applet-show-desktop"
strip --strip-unneeded "$stage/usr/bin/cosmic-applet-show-desktop"
install -Dm0644 \
    "$project_root/resources/com.github.tausif35.CosmicAppletShowDesktop.desktop" \
    "$stage/usr/share/applications/com.github.tausif35.CosmicAppletShowDesktop.desktop"
install -Dm0644 \
    "$project_root/resources/com.github.tausif35.CosmicAppletShowDesktop.metainfo.xml" \
    "$stage/usr/share/metainfo/com.github.tausif35.CosmicAppletShowDesktop.metainfo.xml"
install -Dm0644 \
    "$project_root/resources/com.github.tausif35.CosmicAppletShowDesktop.svg" \
    "$stage/usr/share/icons/hicolor/scalable/apps/com.github.tausif35.CosmicAppletShowDesktop.svg"

installed_size="$(du -sk "$stage/usr" | cut -f1)"
mkdir -p "$stage/DEBIAN"
sed "s/@INSTALLED_SIZE@/$installed_size/" \
    "$project_root/packaging/debian/DEBIAN/control" > "$stage/DEBIAN/control"
chmod 0644 "$stage/DEBIAN/control"

dpkg-deb --root-owner-group --build "$stage" "$output_dir/$package_name"
echo "$output_dir/$package_name"
