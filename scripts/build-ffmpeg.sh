#!/usr/bin/env bash
# Builds a small, static, audio-only, LGPL ffmpeg for Apple Silicon and places it
# where Tauri expects the sidecar: src-tauri/binaries/ffmpeg-aarch64-apple-darwin
#
# Only decoders/demuxers for common audio (and the audio track of video files)
# are enabled, plus the AAC encoder used to produce upload chunks.
# No --enable-gpl / --enable-nonfree, so the result is LGPL-2.1+.
set -euo pipefail

FFMPEG_VERSION="${FFMPEG_VERSION:-8.1.4}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT_BIN="$ROOT/src-tauri/binaries/ffmpeg-aarch64-apple-darwin"
WORK="${FFMPEG_WORK:-$ROOT/.ffmpeg-build}"

if [[ -x "$OUT_BIN" && "${FORCE:-0}" != "1" ]]; then
  echo "ffmpeg sidecar already built: $OUT_BIN (FORCE=1 to rebuild)"; exit 0
fi

mkdir -p "$WORK" "$(dirname "$OUT_BIN")"
cd "$WORK"
TARBALL="ffmpeg-$FFMPEG_VERSION.tar.xz"
if [[ ! -f "$TARBALL" ]]; then
  curl -fL --proto '=https' -o "$TARBALL" "https://ffmpeg.org/releases/$TARBALL"
fi
if [[ -f "$ROOT/scripts/ffmpeg.sha256" ]]; then
  (cd "$WORK" && shasum -a 256 -c "$ROOT/scripts/ffmpeg.sha256")
fi
rm -rf "ffmpeg-$FFMPEG_VERSION"
tar xf "$TARBALL"
cd "ffmpeg-$FFMPEG_VERSION"

DEMUXERS=mp3,aac,mov,wav,aiff,flac,ogg,matroska,asf,amr,amrnb,amrwb,caf,w64,au,ac3,eac3,mpegts,mpegps,avi,flv,loas,dts,truehd,wv,ape,tta,mpc,mpc8,xwma,voc,gsm
DECODERS=mp3,mp3float,mp2,mp2float,mp1,mp1float,aac,aac_fixed,aac_latm,alac,flac,vorbis,opus,\
pcm_s8,pcm_u8,pcm_s16le,pcm_s16be,pcm_s24le,pcm_s24be,pcm_s32le,pcm_s32be,pcm_f32le,pcm_f32be,pcm_f64le,pcm_f64be,pcm_alaw,pcm_mulaw,\
adpcm_ima_wav,adpcm_ima_qt,adpcm_ms,adpcm_g722,adpcm_g726,wmav1,wmav2,wmapro,wmavoice,wmalossless,amrnb,amrwb,ac3,eac3,dca,truehd,\
gsm,gsm_ms,qdm2,qdmc,ape,wavpack,tta,mpc7,mpc8,speex,ilbc,g723_1,g729,mlp,cook,ra_144,ra_288,atrac3,atrac3p,nellymoser
PARSERS=aac,aac_latm,mpegaudio,flac,opus,vorbis,ac3,dca,mlp,gsm,amr

./configure \
  --prefix="$WORK/prefix" --arch=arm64 --target-os=darwin --cc=clang \
  --extra-cflags="-mmacosx-version-min=11.0 -O2" \
  --extra-ldflags="-mmacosx-version-min=11.0" \
  --enable-static --disable-shared --disable-debug --disable-doc \
  --disable-ffplay --disable-ffprobe --disable-network --disable-autodetect \
  --enable-zlib \
  --disable-everything \
  --disable-avdevice --disable-swscale \
  --enable-swresample \
  --enable-protocol=file,pipe \
  --enable-demuxer="$DEMUXERS" \
  --enable-decoder="$DECODERS" \
  --enable-parser="$PARSERS" \
  --enable-encoder=aac,pcm_s16le \
  --enable-muxer=ipod,mp4,adts,wav,pcm_s16le,s16le,null \
  --enable-filter=aresample,aformat,anull,atrim,asetpts,pan,volume,silencedetect,amix,anullsink \
  --enable-bsf=aac_adtstoasc

make -j"$(sysctl -n hw.ncpu)" ffmpeg
strip ffmpeg
cp ffmpeg "$OUT_BIN"
chmod +x "$OUT_BIN"
echo "Built: $OUT_BIN"
"$OUT_BIN" -hide_banner -version | head -1
otool -L "$OUT_BIN"
