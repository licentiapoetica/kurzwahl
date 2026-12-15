#!/usr/bin/env bash
# Builds a static pjproject into ./.deps/pjproject so the app can link it
# without a system-wide install (pjproject is not packaged in Arch's official repos).
#
# Usage: scripts/build-pjproject.sh [version]
set -euo pipefail

VERSION="${1:-2.18}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DEPS="$ROOT/.deps"
SRC="$DEPS/src/pjproject-$VERSION"
PREFIX="$DEPS/pjproject"

mkdir -p "$DEPS/src"
if [ ! -d "$SRC" ]; then
    echo ">> downloading pjproject $VERSION"
    curl -fsSL "https://github.com/pjsip/pjproject/archive/refs/tags/$VERSION.tar.gz" \
        | tar -xz -C "$DEPS/src"
fi

cd "$SRC"
cat > pjlib/include/pj/config_site.h <<'CFG'
#define PJ_HAS_IPV6 1
#define PJMEDIA_HAS_VIDEO 0
#define PJSUA_MAX_ACC 32
#define PJSUA_MAX_CALLS 32
#define PJSUA_MAX_PLAYERS 32
#define PJSUA_MAX_RECORDERS 32
#define PJSUA_MAX_CONF_PORTS (PJSUA_MAX_CALLS + 2*PJSUA_MAX_PLAYERS)
#define PJMEDIA_HAS_SRTP 1
#define PJMEDIA_HAS_OPUS_CODEC 1
#define PJMEDIA_AUDIO_DEV_HAS_PORTAUDIO 0
#define PJMEDIA_AUDIO_DEV_HAS_ALSA 1
#define PJ_ENABLE_EXTRA_CHECK 1
#define PJSIP_TLS_KEEP_ALIVE_INTERVAL 90
CFG

echo ">> configuring"
CFLAGS="-O2 -fPIC" ./configure \
    --prefix="$PREFIX" \
    --disable-video \
    --disable-v4l2 \
    --disable-sdl \
    --disable-ffmpeg \
    --disable-openh264 \
    --disable-libyuv \
    --disable-libwebrtc \
    --disable-android-mediacodec \
    --disable-bcg729 \
    --with-external-srtp \
    --with-external-speex \
    --with-external-gsm \
    --enable-shared=no >/dev/null

echo ">> building"
make dep >/dev/null
make -j"$(nproc)" >/dev/null
make install >/dev/null
echo ">> installed to $PREFIX"
echo "   export PKG_CONFIG_PATH=$PREFIX/lib/pkgconfig:\$PKG_CONFIG_PATH"
