# AUR packages

`cloister-bin/` repackages the `.deb` from a GitHub release: the app, the site-blocking helper
and its systemd unit. Nothing is compiled. Only the maintainer publishes it.

## Publish the first time

You need an [AUR account](https://aur.archlinux.org/register) with your SSH public key added.

```sh
git clone ssh://aur@aur.archlinux.org/cloister-bin.git ~/aur/cloister-bin
cp packaging/aur/cloister-bin/{PKGBUILD,.SRCINFO,cloister-bin.install} ~/aur/cloister-bin/
cd ~/aur/cloister-bin
makepkg -f && namcap PKGBUILD *.pkg.tar.zst   # builds from the release, installs nothing
git add PKGBUILD .SRCINFO cloister-bin.install
git commit -m "cloister-bin 0.1.0-1"
git push
```

## After each release

1. In `cloister-bin/PKGBUILD`, set `pkgver` to the new version, `pkgrel=1`, and the new
   `sha256sums` (the `.deb` line of the release's `SHA256SUMS`).
2. `makepkg --printsrcinfo > .SRCINFO`, then build and push as above.

`namcap` warns that `libayatana-appindicator` may not be needed: the app loads it at run time
for the tray icon, so the dependency stays.
