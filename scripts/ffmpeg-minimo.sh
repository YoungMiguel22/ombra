#!/usr/bin/env bash
# Compila un ffmpeg y un ffprobe pequeños y estáticos, solo con lo que usa Ombra.
# El ffmpeg completo ocupa ~180 MB; este, unos 20 MB.
#
#   Linux:   bash scripts/ffmpeg-minimo.sh
#   Windows: dentro de MSYS2 (entorno MINGW64): bash scripts/ffmpeg-minimo.sh
#   Mac:     bash scripts/ffmpeg-minimo.sh
#
# Deja ombra-ffmpeg-<triple> y ombra-ffprobe-<triple> en src-tauri/binaries/.
# Dependencias:
#   Linux (Ubuntu/Debian): build-essential nasm meson ninja-build pkg-config
#     libx264-dev libmp3lame-dev libopus-dev zlib1g-dev [libffmpeg-nvenc-dev]
#     (x264, lame y opus estáticos de apt; dav1d se compila aquí y las
#     cabeceras de NVENC se descargan si las del sistema son antiguas)
#   MSYS2: lo instala este mismo script con pacman
#   Mac: con Homebrew (lo instala este mismo script)
set -euo pipefail
cd "$(dirname "$0")/.."
RAIZ="$PWD"

VERSION_FFMPEG=9.0.3
VERSION_DAV1D=1.5.5
VERSION_NVENC=n13.0.19.0

OBRA="${OMBRA_OBRA:-$RAIZ/target/ffmpeg-minimo}"
PREFIJO="$OBRA/prefijo"
mkdir -p "$OBRA" "$PREFIJO" src-tauri/binaries
export PKG_CONFIG_PATH="$PREFIJO/lib/pkgconfig:${PKG_CONFIG_PATH:-}"
NUCLEOS="$(nproc 2>/dev/null || sysctl -n hw.ncpu 2>/dev/null || echo 4)"

case "$(uname -s)" in
  MINGW* | MSYS*) SISTEMA=windows; TRIPLE=x86_64-pc-windows-msvc; EXT=.exe ;;
  Linux) SISTEMA=linux; TRIPLE="$(uname -m)-unknown-linux-gnu"; EXT="" ;;
  Darwin) SISTEMA=mac; TRIPLE="$(uname -m | sed 's/arm64/aarch64/')-apple-darwin"; EXT="" ;;
  *) echo "Sistema no soportado: $(uname -s)"; exit 1 ;;
esac

descargar() { # url destino
  [ -f "$2" ] || curl -fL --retry 3 -o "$2" "$1"
}

# --- dependencias ------------------------------------------------------------
# tarjeta gráfica: NVIDIA (NVENC) en Windows y Linux; VideoToolbox en Mac
GPU=(--enable-ffnvcodec --enable-nvenc)
EXTRA_GPU=()
if [ "$SISTEMA" = windows ]; then
  pacman -S --needed --noconfirm \
    mingw-w64-x86_64-gcc mingw-w64-x86_64-nasm mingw-w64-x86_64-pkgconf make diffutils \
    mingw-w64-x86_64-libx264 mingw-w64-x86_64-lame mingw-w64-x86_64-opus mingw-w64-x86_64-dav1d \
    mingw-w64-x86_64-zlib mingw-w64-x86_64-ffnvcodec-headers mingw-w64-x86_64-amf-headers
  # AMD (AMF) además de NVIDIA. Intel Quick Sync necesita libvpl, que no se puede
  # enlazar estática: en equipos Intel se comprime con el procesador.
  EXTRA_GPU=(--enable-amf --enable-encoder=h264_amf)
  # LAME 4 (MSYS2) usa mpg123, que a su vez necesita shlwapi: al enlazar estático hay que nombrarlas
  ESTATICO=(--extra-ldflags=-static --extra-ldexeflags=-static "--extra-libs=-lmpg123 -lshlwapi")
else
  if [ "$SISTEMA" = mac ]; then
    # Homebrew: x264, lame y opus traen su versión estática (.a); dav1d se compila aquí.
    # Si brew avisa de algo (p. ej. enlaces de Python que ya existen) se sigue:
    # más abajo se comprueba que estén las librerías que hacen falta.
    brew install nasm pkg-config x264 lame opus mpg123 ||
      echo "Aviso: brew install no terminó limpio; se comprueban las librerías más abajo"
    # meson y ninja con pip, en un entorno aparte: con brew arrastran una versión
    # de Python que en Mac Intel se compila desde cero y puede fallar al enlazar
    if ! command -v meson >/dev/null || ! command -v ninja >/dev/null; then
      python3 -m venv "$OBRA/herramientas"
      "$OBRA/herramientas/bin/pip" install --quiet meson ninja
      export PATH="$OBRA/herramientas/bin:$PATH"
    fi
    GPU=(--enable-videotoolbox --enable-encoder=h264_videotoolbox)
  fi
  if [ ! -f "$PREFIJO/lib/libdav1d.a" ]; then
    descargar "https://code.videolan.org/videolan/dav1d/-/archive/$VERSION_DAV1D/dav1d-$VERSION_DAV1D.tar.gz" "$OBRA/dav1d.tar.gz"
    rm -rf "$OBRA/dav1d" && mkdir "$OBRA/dav1d" && tar -xzf "$OBRA/dav1d.tar.gz" -C "$OBRA/dav1d" --strip-components=1
    (cd "$OBRA/dav1d" && meson setup build --buildtype=release --default-library=static \
      --prefix="$PREFIJO" --libdir=lib -Denable_tools=false -Denable_tests=false &&
      ninja -C build install)
  fi
  # cabeceras de NVENC: las del sistema (libffmpeg-nvenc-dev) si son nuevas; si no, se descargan
  if [ "$SISTEMA" = linux ] && ! pkg-config --exists "ffnvcodec >= 12.1.14.0" &&
    [ ! -f "$PREFIJO/include/ffnvcodec/nvEncodeAPI.h" ]; then
    descargar "https://codeload.github.com/FFmpeg/nv-codec-headers/tar.gz/refs/tags/$VERSION_NVENC" "$OBRA/nvenc.tar.gz"
    rm -rf "$OBRA/nvenc" && mkdir "$OBRA/nvenc" && tar -xzf "$OBRA/nvenc.tar.gz" -C "$OBRA/nvenc" --strip-components=1
    make -C "$OBRA/nvenc" install PREFIX="$PREFIJO"
  fi
  # las librerías de apt, estáticas: se copian sus .a aquí para que el enlazador
  # no coja las .so (que no estarían en el equipo de quien instala Ombra)
  # (en Mac, zlib es del sistema y siempre está)
  LIBS=(x264 mp3lame opus z)
  DIRS=(/usr/lib /usr/lib64)
  if [ "$SISTEMA" = mac ]; then
    # LAME 4 usa mpg123: también estática
    LIBS=(x264 mp3lame opus mpg123)
    DIRS=("$(brew --prefix)/lib" "$(brew --prefix)/opt")
  fi
  for lib in "${LIBS[@]}"; do
    # (find falla en carpetas que no puede leer: da igual, solo interesa lo que encuentre)
    a="$( (find -L "${DIRS[@]}" -name "lib$lib.a" 2>/dev/null || true) | head -n 1)"
    [ -n "$a" ] || { echo "Falta lib$lib.a (instala su paquete -dev)"; exit 1; }
    cp "$a" "$PREFIJO/lib/"
  done
  # glibc no se enlaza estática (no es portable); el resto sí
  ESTATICO=(--extra-ldflags="-L$PREFIJO/lib" --extra-libs="-lpthread -lm")
  if [ "$SISTEMA" = mac ]; then
    # las cabeceras de Homebrew no están donde el compilador mira por defecto
    ESTATICO=(--extra-cflags="-I$(brew --prefix)/include" --extra-ldflags="-L$PREFIJO/lib"
      --extra-libs="-lpthread -lm -lmpg123")
  fi
fi

# --- ffmpeg ------------------------------------------------------------------
descargar "https://ffmpeg.org/releases/ffmpeg-$VERSION_FFMPEG.tar.xz" "$OBRA/ffmpeg.tar.xz"
rm -rf "$OBRA/ffmpeg" && mkdir "$OBRA/ffmpeg" && tar -xJf "$OBRA/ffmpeg.tar.xz" -C "$OBRA/ffmpeg" --strip-components=1

lista() { local IFS=,; echo "$*"; }

# Lo que abre: vídeos, audios, fotos raras (HEIC, AVIF) y lo que crean las pruebas
DEMUXERS=(mov matroska avi asf mpegts mpegps mpegvideo flv gif wav w64 mp3 aac ac3 eac3 ogg flac amr
  amrnb amrwb rawvideo pcm_f32le image2 image_png_pipe image_jpeg_pipe image_webp_pipe h264 hevc srt ass)
MUXERS=(mp4 mov ipod matroska wav mp3 flac ogg opus gif null rawvideo pcm_f32le)
DECODERS=(h264 hevc mpeg4 mpeg1video mpeg2video msmpeg4v1 msmpeg4v2 msmpeg4v3 wmv1 wmv2 wmv3 vc1 h263
  h263p flv vp8 vp9 libdav1d prores mjpeg png gif bmp tiff webp rawvideo theora dvvideo
  aac aac_latm mp1 mp2 mp3 mp3float ac3 eac3 opus vorbis flac alac wmav1 wmav2 wmapro wmavoice
  amrnb amrwb pcm_s16le pcm_s16be pcm_s24le pcm_s32le pcm_f32le pcm_u8 pcm_mulaw pcm_alaw
  adpcm_ima_wav adpcm_ms subrip ass ssa mov_text wrapped_avframe)
ENCODERS=(libx264 h264_nvenc aac libmp3lame libopus flac pcm_s16le pcm_f32le gif rawvideo wrapped_avframe
  subrip srt png)
PARSERS=(h264 hevc aac aac_latm mpegaudio mpeg4video mpegvideo vc1 vp8 vp9 av1 opus vorbis flac ac3
  mjpeg png gif h263 webp)
BSFS=(aac_adtstoasc h264_mp4toannexb hevc_mp4toannexb extract_extradata vp9_superframe
  vp9_superframe_split av1_frame_split null)
# filtros: los de Ombra, los que ffmpeg pone solo (girar, mosaicos HEIC) y los de las pruebas
FILTERS=(buffer buffersink abuffer abuffersink scale format aformat aresample fps null anull split
  palettegen paletteuse transpose hflip vflip rotate crop pad overlay xstack hstack vstack color
  testsrc testsrc2 sine anullsrc trim atrim setpts asetpts setsar copy)

cd "$OBRA/ffmpeg"
./configure \
  --prefix="$PREFIJO" --pkg-config-flags=--static \
  --extra-cflags="-I$PREFIJO/include" "${ESTATICO[@]}" \
  --enable-gpl --enable-version3 --enable-static --disable-shared \
  --disable-doc --disable-debug --disable-network --disable-autodetect --disable-everything \
  --enable-ffmpeg --enable-ffprobe --disable-ffplay \
  --enable-avdevice --enable-avfilter --enable-swscale --enable-swresample \
  --enable-zlib --enable-libx264 --enable-libmp3lame --enable-libopus --enable-libdav1d \
  "${GPU[@]}" ${EXTRA_GPU[@]+"${EXTRA_GPU[@]}"} \
  --enable-protocol=file,pipe --enable-indev=lavfi \
  --enable-demuxer="$(lista "${DEMUXERS[@]}")" \
  --enable-muxer="$(lista "${MUXERS[@]}")" \
  --enable-decoder="$(lista "${DECODERS[@]}")" \
  --enable-encoder="$(lista "${ENCODERS[@]}")" \
  --enable-parser="$(lista "${PARSERS[@]}")" \
  --enable-bsf="$(lista "${BSFS[@]}")" \
  --enable-filter="$(lista "${FILTERS[@]}")"
make -j"$NUCLEOS"
strip "ffmpeg$EXT" "ffprobe$EXT"

cp "ffmpeg$EXT" "$RAIZ/src-tauri/binaries/ombra-ffmpeg-$TRIPLE$EXT"
cp "ffprobe$EXT" "$RAIZ/src-tauri/binaries/ombra-ffprobe-$TRIPLE$EXT"
ls -la "$RAIZ/src-tauri/binaries/"
