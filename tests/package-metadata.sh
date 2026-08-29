#!/usr/bin/env bash
set -euo pipefail

project_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
test_root="$(mktemp -d)"
trap 'rm -rf -- "$test_root"' EXIT

package_path="$test_root/cosmic-applet-show-desktop_0.1.0_amd64.deb"
app_id="com.github.tausif35.CosmicAppletShowDesktop"
repository_url="https://github.com/tausif35/cosmic-applet-show-desktop"

"$project_root/packaging/build-deb.sh" "$test_root" >/dev/null
dpkg-deb -x "$package_path" "$test_root/root"

test "$(dpkg-deb -f "$package_path" Maintainer)" = \
    "Tausif Ahmed <tausif35@users.noreply.github.com>"
test -f "$test_root/root/usr/share/applications/$app_id.desktop"
test -f "$test_root/root/usr/share/icons/hicolor/scalable/apps/$app_id.svg"
test -f "$test_root/root/usr/share/metainfo/$app_id.metainfo.xml"

desktop_file="$test_root/root/usr/share/applications/$app_id.desktop"
metainfo_file="$test_root/root/usr/share/metainfo/$app_id.metainfo.xml"

grep -Fxq "Icon=$app_id" "$desktop_file"
grep -Fq "<id>$app_id</id>" "$metainfo_file"
grep -Fq "<launchable type=\"desktop-id\">$app_id.desktop</launchable>" "$metainfo_file"
grep -Fq "<url type=\"homepage\">$repository_url</url>" "$metainfo_file"
strings "$test_root/root/usr/bin/cosmic-applet-show-desktop" | grep -Fq "$app_id"
