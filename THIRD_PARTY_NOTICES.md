# Third-party notices

## FFmpeg

Transound ships a separate `ffmpeg` executable inside the app bundle
(`Transound.app/Contents/MacOS/ffmpeg`). Transound runs it as a separate process;
it is not linked into Transound.

- Project: FFmpeg, <https://ffmpeg.org>
- Version: 8.1.4 (source tarball SHA-256 in [`scripts/ffmpeg.sha256`](scripts/ffmpeg.sha256))
- License: **GNU Lesser General Public License v2.1 or later** (LGPL-2.1+).
  The build uses neither `--enable-gpl` nor `--enable-nonfree`.
- Exact build configuration: [`scripts/build-ffmpeg.sh`](scripts/build-ffmpeg.sh).
  Running it reproduces the bundled binary from the official source tarball.
- Source code: <https://ffmpeg.org/releases/ffmpeg-8.1.4.tar.xz>.
  On request, the maintainer will also provide the corresponding source for any released build.

You may replace the bundled `ffmpeg` with your own build of FFmpeg (it must
support the same demuxers, decoders, the `aac` encoder and the `ipod`/`adts`/`s16le` muxers).

The full LGPL-2.1 text: <https://www.gnu.org/licenses/old-licenses/lgpl-2.1.html>

## Other dependencies

The Rust crates and npm packages Transound uses are under permissive licenses
(MIT, Apache-2.0, BSD, ISC, MPL-2.0 for some transitive crates). Their license
texts are in each package's source, listed in `src-tauri/Cargo.lock` and
`package-lock.json`.
