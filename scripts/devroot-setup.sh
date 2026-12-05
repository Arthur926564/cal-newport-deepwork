#!/usr/bin/env bash
# Fetch WebKitGTK 4.1 (needed by Tauri) and Xvfb (headless tests) into .devroot/
# without root. See DECISIONS.md D7. Nothing outside the project is modified.
set -euo pipefail
cd "$(dirname "$0")/.."

packages=(webkit2gtk-4.1 xorg-server-xvfb)
pkgdir=.devroot/pkgs
root=.devroot/root
mkdir -p "$pkgdir" "$root"

for name in "${packages[@]}"; do
  info=$(LC_ALL=C pacman -Si "$name")
  version=$(awk -F': +' '/^Version/ {print $2; exit}' <<<"$info")
  arch=$(awk -F': +' '/^Architecture/ {print $2; exit}' <<<"$info")
  file="$name-$version-$arch.pkg.tar.zst"
  url="https://archive.archlinux.org/packages/${name:0:1}/$name/$file"
  [[ -f "$pkgdir/$file" ]] || curl -fL --proto '=https' -o "$pkgdir/$file" "$url"
  [[ -f "$pkgdir/$file.sig" ]] || curl -fL --proto '=https' -o "$pkgdir/$file.sig" "$url.sig"
  pacman-key --verify "$pkgdir/$file.sig" "$pkgdir/$file"
  bsdtar -xf "$pkgdir/$file" -C "$root" --exclude '.*'
done

# WebDriver bridge for the end-to-end tests.
[[ -x .devroot/cargo/bin/tauri-driver ]] ||
  scripts/with-devroot.sh cargo install tauri-driver --version '=2.1.0' --locked --root .devroot/cargo
echo "dev root ready"
