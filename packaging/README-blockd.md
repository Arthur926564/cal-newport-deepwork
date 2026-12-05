# Installing the site-blocking helper (manual, needs sudo)

The app never asks for root. To let it block sites, install `deepwork-blockd` once:

```sh
cargo build --release -p deepwork-blockd
sudo install -Dm755 target/release/deepwork-blockd /usr/local/bin/deepwork-blockd
sed "s/@UID@/$(id -u)/" packaging/deepwork-blockd.service \
  | sudo tee /etc/systemd/system/deepwork-blockd.service >/dev/null
sudo systemctl daemon-reload
sudo systemctl enable --now deepwork-blockd.service
```

Check it: `systemctl status deepwork-blockd`. The app's Blocking page should say
"Site blocking helper: connected".

What it does, and does not do:

- It only touches the lines between `# BEGIN deepwork-blockd` and `# END deepwork-blockd`
  in `/etc/hosts`, and only maps names to `0.0.0.0` / `::`.
- It drops the block when the app stops renewing it (90 s at most after a crash), when it
  starts (boot) and when it stops.
- Its socket is `0600` and owned by your user: other users cannot use it.

Uninstall:

```sh
sudo systemctl disable --now deepwork-blockd.service   # also clears the block
sudo rm /etc/systemd/system/deepwork-blockd.service /usr/local/bin/deepwork-blockd
sudo systemctl daemon-reload
```
