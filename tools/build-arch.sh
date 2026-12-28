#!/usr/bin/env bash
#
# Build the dynamically linked Arch Linux binary tarball.
#
#   tools/build-arch.sh              # builds on Arch, or in a container from another distro
#   HYLKI_ARCH_SRC=<checkout> tools/build-arch.sh
#                                    # builds another checkout (a tag, the beta worktree)
#
# Output lands in packaging/out/:
#   hylki-<ver>-arch-<arch>.tar.zst  - release binary, desktop entries, metainfo,
#                                      icons, translations and LICENSE
#
# A beta (X.Y.Z-beta.N) builds with the `beta` feature and app ID
# co.hyprlab.Hylki.Beta, matching the Flatpak and AppImage beta channels.
#
# On a non-Arch host the script re-runs itself inside an Arch container
# (podman) so the binary links against stock Arch libraries (GTK 4,
# libadwaita, WebKitGTK 6.0, OpenSSL 4). On an Arch host with the build
# dependencies installed it builds in place without touching system files;
# in CI (`HYLKI_ARCH_CONTAINER=1`) it installs the build dependencies first.
set -euo pipefail

HERE="$(cd "$(dirname "$0")/.." && pwd)"
ROOT="${HYLKI_ARCH_SRC:-$HERE}"
ARCH="$(uname -m)"
if [ "$ARCH" = "x86_64" ]; then
    DEFAULT_IMAGE="docker.io/library/archlinux:latest"
else
    DEFAULT_IMAGE="ghcr.io/pkgforge-dev/archlinux:latest"
fi
IMAGE="${HYLKI_ARCH_IMAGE:-$DEFAULT_IMAGE}"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)"
case "$VERSION" in
    *-beta.*)
        APP_ID="co.hyprlab.Hylki.Beta"
        FEATURES=(--features beta)
        ;;
    *)
        APP_ID="co.hyprlab.Hylki"
        FEATURES=()
        ;;
esac
TARBALL_DIR="hylki-$VERSION-arch-$ARCH"
TARBALL="$TARBALL_DIR.tar.zst"

# ---------------------------------------------------------------- host side

if [ ! -f /etc/arch-release ]; then
    OUT="$ROOT/packaging/out"
    mkdir -p "$OUT"
    echo "==> Building in $IMAGE (podman)"
    # The tree is copied in so target/ is never shared with the host's builds,
    # named volumes keep target/ and crate downloads between runs, and
    # `label=disable` spares relabelling the working tree for SELinux.
    exec podman run --rm \
        --security-opt label=disable \
        -e HYLKI_ARCH_CONTAINER=1 \
        -v "$ROOT":/src:ro \
        -v "$HERE":/here:ro \
        -v "$OUT":/out \
        -v hylki-arch-target:/build/target \
        -v hylki-arch-cargo:/root/.cargo \
        "$IMAGE" \
        sh -euc '
            mkdir -p /build
            tar -C /src --exclude=./target --exclude="./target-*" --exclude=./temp --exclude=./.git --exclude=./.claude \
                        --exclude=./dist --exclude=./packaging/out \
                        --exclude=./.flatpak-builder -cf - . \
                | tar -C /build -xf -
            HYLKI_ARCH_SRC=/build exec /here/tools/build-arch.sh
        '
fi

# ---------------------------------------------------------------- build side

# /out is the host's packaging/out when this script re-ran itself above; in CI
# or on an Arch host nothing is mounted there and output lands in packaging/out.
OUT="$([ -d /out ] && echo /out || echo "$ROOT/packaging/out")"
mkdir -p "$OUT"

if [ -n "${HYLKI_ARCH_CONTAINER:-}" ]; then
    echo "==> Installing build dependencies"
    pacman -Syu --noconfirm --needed \
        base-devel rust pkgconf clang gettext desktop-file-utils zstd \
        gtk4 libadwaita webkitgtk-6.0 poppler-glib openssl wayland
fi

echo "==> Building the release binary ($APP_ID $VERSION)"
cd "$ROOT"
cargo build --release "${FEATURES[@]}"

echo "==> Packaging binary tarball ($TARBALL)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
STAGE="$WORK/$TARBALL_DIR"
install -Dm755 target/release/hylki "$STAGE/bin/hylki"
install -Dm644 LICENSE "$STAGE/LICENSE"
install -d "$STAGE/share/applications" "$STAGE/share/metainfo"
msgfmt --desktop --template="data/$APP_ID.desktop" -d po -o "$STAGE/share/applications/$APP_ID.desktop"
if [ -f "data/$APP_ID.Calendar.desktop" ]; then
    install -Dm644 "data/$APP_ID.Calendar.desktop" "$STAGE/share/applications/$APP_ID.Calendar.desktop"
fi
msgfmt --xml --template="data/$APP_ID.metainfo.xml" -d po -o "$STAGE/share/metainfo/$APP_ID.metainfo.xml"
for po in po/*.po; do
    [ -e "$po" ] || continue
    lang="$(basename "$po" .po)"
    install -d "$STAGE/share/locale/$lang/LC_MESSAGES"
    msgfmt -o "$STAGE/share/locale/$lang/LC_MESSAGES/hylki.mo" "$po"
done
for size in 256x256 512x512; do
    install -Dm644 "data/icons/hicolor/$size/apps/$APP_ID.png" \
        "$STAGE/share/icons/hicolor/$size/apps/$APP_ID.png"
done
install -Dm644 "data/icons/hicolor/scalable/apps/$APP_ID.svg" \
    "$STAGE/share/icons/hicolor/scalable/apps/$APP_ID.svg"
if [ -f "data/icons/hicolor/symbolic/apps/co.hyprlab.Hylki-symbolic.svg" ]; then
    install -Dm644 "data/icons/hicolor/symbolic/apps/co.hyprlab.Hylki-symbolic.svg" \
        "$STAGE/share/icons/hicolor/symbolic/apps/$APP_ID-symbolic.svg"
fi
desktop-file-validate "$STAGE/share/applications/$APP_ID.desktop"
if [ -f "$STAGE/share/applications/$APP_ID.Calendar.desktop" ]; then
    desktop-file-validate "$STAGE/share/applications/$APP_ID.Calendar.desktop"
fi
tar -C "$WORK" --owner=0 --group=0 --numeric-owner \
    -I 'zstd -T0 -19' -cf "$OUT/$TARBALL" "$TARBALL_DIR"

echo "==> Tarball in $OUT:"
ls -lh "$OUT/$TARBALL"
