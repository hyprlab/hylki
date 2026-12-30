# Building from source

Hylki needs the Rust toolchain ([rustup](https://rustup.rs)), a C compiler,
and the GTK 4 / libadwaita / WebKitGTK 6 development libraries, plus
OpenSSL, gettext and Wayland headers. OpenSSL's libcrypto also backs the
SQLCipher that encrypts the mail cache, which is built from the copy
`rusqlite` bundles, and the Sequoia library that handles OpenPGP v6 keys,
whose bindings to it are generated at build time with libclang. At runtime it
needs a Secret Service provider (e.g. gnome-keyring), which keeps the cache's
key as well as the passwords.

## Dependencies

**Fedora**

```sh
sudo dnf install gcc gcc-c++ gtk4-devel libadwaita-devel webkitgtk6.0-devel \
    poppler-glib-devel openssl-devel clang-devel gettext-devel wayland-devel
```

**Debian / Ubuntu**

```sh
sudo apt install build-essential pkg-config libgtk-4-dev libadwaita-1-dev \
    libwebkitgtk-6.0-dev libpoppler-glib-dev libssl-dev libclang-dev gettext \
    libwayland-dev
```

## Build and install

```sh
git clone https://github.com/hyprlab/hylki.git
cd hylki
cargo build --release
./install.sh          # installs the binary, icon and .desktop file into ~/.local
./uninstall.sh        # removes them again (--purge also removes settings and the mail cache)
```

### Memory

The release profile compiles Hylki as one unit with thin LTO, so the last
step runs on a single core and needs about 6 GB of memory. Full debug info
more than doubles that, to about 13 GB: makepkg's default `debug` option adds
it through `RUSTFLAGS`, so a PKGBUILD wants `!debug` in its `options`. On a
machine with less memory, these settings split the work and lower the peak,
for a somewhat slower binary (#765):

```sh
CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 cargo build --release
```

## Translations

`tools/build-locale.sh` compiles `po/*.po` so a source-tree run picks them up;
the Flatpak, the RPM, the Debian package and `install.sh` all do it as part of
their own build. After changing a string, `tools/update-pot.sh` refreshes the
template and the files translators work from.
See [po/README.md](../po/README.md).

## Flatpak

The manifest is `co.hyprlab.Hylki.yml`, built with `flatpak-builder` (or
`org.flatpak.Builder`). Its Rust dependencies come from `cargo-sources.json`,
which has to be regenerated whenever `Cargo.lock` changes:

```sh
python3 flatpak-cargo-generator.py Cargo.lock -o cargo-sources.json
```

## RPM and Debian packages

`tools/build-packages.sh rpm` and `tools/build-packages.sh deb` produce
`packaging/out/hylki-<version>-1.fc44.x86_64.rpm` and
`packaging/out/hylki_<version>-1_amd64.deb`; with no argument it builds both.
A beta's version is written `1.45.0~beta.1` in both, which sorts before
`1.45.0`. Each is built for the machine it runs on: the ARM64 ones
(`.aarch64.rpm`, `_arm64.deb`) come from `.github/workflows/build-arm64.yml`,
which builds them on GitHub's arm64 runners and installs each in a clean
Fedora 44 or Debian 13 container to check it.

The RPM wraps a release build from the host, so it is built on Fedora. The
Debian package is built inside a Debian 13 container (the script starts one
with podman), because a binary built on Fedora needs a newer C library than
Debian has, and Debian 13 is the oldest release with libadwaita 1.7. On a
Debian host with the dependencies above and `dpkg-dev`, it builds in place.
`dpkg-shlibdeps` works out the package's dependencies from the binary.

## AppImage

`tools/build-appimage.sh` produces `packaging/out/Hylki-<arch>.AppImage`, or
`Hylki-Beta-<arch>.AppImage` when the version is a beta, which is then built
with the `beta` feature as the Flatpak beta is (#235). It runs inside an Arch
container (the script starts one with podman; in CI it is already in one),
because the bundle carries every library down to the C library and those have
to be current. The library collecting is [pkgforge's
`quick-sharun`](https://github.com/pkgforge-dev/Anylinux-AppImages), fetched
by the script rather than vendored. `HYLKI_APPIMAGE_SRC` names another
checkout to build with this script, such as an older tag.

The bundle also carries the spell-check dictionaries and a few fonts with a
fontconfig file of their own (`packaging/appimage/fonts-fallback.conf`), which
the message view falls back to when the system's fonts hang it (#296).

`.github/workflows/build-appimage.yml` builds it for x86_64 and aarch64 on
every tag. Nothing is published from CI: the release attaches the two
AppImages, and Flatout on hylki.hyprlab.co serves each channel's newest one
with the `.zsync` file AppImage updaters read.

## Arch binary tarball

`tools/build-arch.sh` produces
`packaging/out/hylki-<version>-arch-<arch>.tar.zst`, containing the release
binary, desktop entries, metainfo, icons, compiled translations and `LICENSE`,
linked against stock Arch libraries (for downstream packaging such as an AUR
`-bin` package). On Arch it builds in place; on other distributions it starts
an Arch container with podman. A beta version builds with the `beta` feature
as the Flatpak and AppImage betas do.

`.github/workflows/build-arch.yml` builds it for x86_64 and aarch64 on every
tag and unpacks each tarball in a clean Arch container to check its libraries
and metadata. Nothing is published from CI: the release attaches the two
tarballs. When Arch moves to a new major version of a library, an older tarball
may no longer start; running the workflow by hand on its tag builds it again.

## Your own OAuth client

Google, Dropbox and Zoom clients can be compiled in at build time; see
[Configuration](DOCUMENTATION.md#oauth-google--microsoft).
