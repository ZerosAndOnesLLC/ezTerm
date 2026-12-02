# Snap Store

ezTerm is published to the [Snap Store](https://snapcraft.io/ezterm) as the
`ezterm` snap with **classic confinement**. The Snap Store is what Ubuntu's
App Center installs from, and snapd is available on most other distros.

```bash
sudo snap install ezterm --classic
```

## Why classic

ezTerm is a terminal. Local shell tabs must run the user's real shell with
their normal environment, and SSH auth uses the host's ssh-agent socket and
`~/.ssh` keys. A strictly confined snap would run local shells inside the
sandbox, so the snap is classic, like other terminal emulators in the store.
Classic confinement needs a one-time manual approval from the Snap Store
reviewers (see [First-time setup](#first-time-setup)).

## How the snap build differs

The snap contains the same `ezterm` binary as the GitHub release. At runtime
the app sees `SNAP_NAME=ezterm` (set by snapd) and reports its install channel
as `snap` through the `install_channel` command (`src-tauri/src/packaging.rs`):

| | GitHub install (`direct`) | Snap install (`snap`) |
|---|---|---|
| Updates | Built-in updater (`tauri-plugin-updater`) | snapd refreshes it automatically |
| Update button, Settings → Updates | Shown | Hidden |
| `updater_check` / `updater_download_install` | Work | Refused by the backend |

User data lives in `~/.local/share/...` like the deb and AppImage, so moving
between a deb install and the snap keeps sessions and the vault.

### Bundled runtime

A classic snap runs on the host's libraries unless it brings its own, and the
host may not have WebKitGTK 4.1 at all. The snap therefore bundles GTK 3,
WebKitGTK 4.1 and Mesa from Ubuntu 24.04 (`base: core24`):

- **ELF patching.** `enable-patchelf` points every bundled binary's
  interpreter and RPATH into the snap. Mesa's driver code (`dri/` and, since
  Mesa 25, `libgallium-*.so`) segfaults at startup when patched, so it's
  staged unpatched in its own part and found through `LD_LIBRARY_PATH`.
- **WebKit helper processes.** WebKitGTK starts `WebKitWebProcess` and
  `WebKitNetworkProcess` from a directory compiled into the library. Classic
  snaps can't use layouts, so the build rewrites that path in
  `libwebkit2gtk-4.1.so.0` (same byte length) to `/snap/ezterm/current/…/wk`,
  a symlink to the bundled helpers. Because of this, parallel installs
  (`ezterm_<key>`) aren't supported; the launcher refuses them.
- **Launcher.** `snap/local/ezterm-launch` points GTK, GIO, gdk-pixbuf,
  GStreamer and Mesa at the bundled files and saves each host value it
  overrides as `EZTERM_HOST_<VAR>`.
- **Host environment for children.** Local shell tabs and the browser opened
  for a terminal link must not inherit those variables, or host programs
  would load the snap's libraries. `src-tauri/src/snap_env.rs` restores the
  saved host values (and drops `SNAP*` variables) for both. Its variable list
  must match the launcher's.

## Files

| Path | Purpose |
|---|---|
| `snap/snapcraft.yaml` | Snap definition: parts, staged libraries, WebKit path patch. |
| `snap/local/ezterm-launch` | Launcher that sets up the bundled runtime. |
| `snap/gui/ezterm.desktop` | Desktop entry (snapcraft picks it up by app name). |
| `src-tauri/src/snap_env.rs` | Host environment for local shells and `xdg-open`. |
| `.github/workflows/snap-promote.yml` | Moves a tested snap from candidate to stable. |

## Release flow

1. Publishing a GitHub pre-release runs `release.yml`. Its `snap` job builds
   the snap natively on amd64 and arm64 and uploads it to the
   **candidate** channel. The `.snap` files are also kept as workflow
   artifacts for 7 days.
2. Test it:
   ```bash
   sudo snap install ezterm --classic --candidate   # or: snap refresh ezterm --candidate
   ```
3. `scripts/promote-release.sh X.Y.Z` promotes the GitHub release and runs
   `snap-promote.yml`, which checks that candidate holds `X.Y.Z` on every
   architecture and then promotes it to **stable**.

## First-time setup

These steps need a Snapcraft (Ubuntu One) account and happen once.

1. **Register the name:**
   ```bash
   sudo snap install snapcraft --classic
   snapcraft login
   snapcraft register ezterm
   ```
2. **Request classic confinement.** Post in the
   [`store-requests`](https://forum.snapcraft.io/c/store-requests/19) category
   of the Snapcraft forum, titled
   *"Classic confinement request for ezterm"*: say that ezTerm is a terminal
   emulator / SSH client whose local shell tabs must run the user's host
   shells and that SSH auth needs the host ssh-agent and `~/.ssh` keys. Until
   it's approved, uploads are held for manual review.
3. **Create CI credentials** limited to this snap and the channels CI uses:
   ```bash
   snapcraft export-login --snaps=ezterm \
     --acls package_access,package_push,package_update,package_release \
     --channels=candidate,stable \
     --expires "$(date -d '+1 year' +%Y-%m-%d)" \
     ezterm-ci.login
   gh secret set SNAPCRAFT_STORE_CREDENTIALS < ezterm-ci.login
   rm ezterm-ci.login
   ```
   The credential expires after a year; repeat this step to renew it.
4. **Fill in the store listing** at
   `https://snapcraft.io/ezterm/listing`: screenshots, the website link and
   the categories (*Development*, *Utilities*).

Without `SNAPCRAFT_STORE_CREDENTIALS` the `snap` job still builds and keeps
the `.snap` artifacts but skips the upload, and `snap-promote.yml` fails.

## Testing a local build

Snapcraft builds in an LXD container:

```bash
sudo snap install snapcraft --classic
sudo snap install lxd && sudo lxd init --auto
snapcraft pack
sudo snap install ./ezterm_*.snap --classic --dangerous
```

Check that the window renders (WebKit helpers start), a local shell tab has
your normal `PATH` and no `SNAP` or `EZTERM_HOST_*` variables (`env | grep -E
'^(SNAP|EZTERM_HOST_|LD_LIBRARY_PATH)'` prints nothing), terminal links open
in your browser, and SSH agent auth works.
