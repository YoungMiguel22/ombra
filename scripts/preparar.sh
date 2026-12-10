#!/usr/bin/env bash
# Descarga lo que no va en el repositorio:
#   - el modelo de caras YuNet (OpenCV Zoo, MIT) -> modelos/
#   - el modelo de texto PP-OCRv3 (OpenCV Zoo, Apache 2.0) -> modelos/
#   - el modelo de voz Whisper base (whisper.cpp, MIT)  -> modelos/
#   - ffmpeg y ffprobe para el sistema indicado -> src-tauri/binaries/
# Uso: bash scripts/preparar.sh [triple de Rust]   (por defecto, el de este equipo)
set -euo pipefail
cd "$(dirname "$0")/.."

TRIPLE="${1:-$(rustc -vV | sed -n 's/^host: //p')}"
mkdir -p modelos src-tauri/binaries

tam() { wc -c <"$1" | tr -d ' '; }
# descarga un modelo de OpenCV Zoo: modelo <carpeta del zoo> <archivo>
modelo() {
  local destino="modelos/$2" zoo="opencv/opencv_zoo/main/models/$1/$2"
  if [ ! -f "$destino" ] || [ "$(tam "$destino")" -lt 100000 ]; then
    echo "Descargando $2..."
    curl -fL --retry 3 -o "$destino" "https://media.githubusercontent.com/media/$zoo" ||
      curl -fL --retry 3 -o "$destino" "https://github.com/${zoo/\/main\//\/raw\/main\/}"
    [ "$(tam "$destino")" -ge 100000 ] || { echo "El modelo $2 descargado no es válido"; exit 1; }
  fi
}
modelo face_detection_yunet face_detection_yunet_2023mar.onnx
modelo text_detection_ppocr text_detection_en_ppocrv3_2023may.onnx

# modelo de voz Whisper "base" cuantizado (whisper.cpp, MIT)
WHISPER=modelos/ggml-base-q8_0.bin
if [ ! -f "$WHISPER" ] || [ "$(tam "$WHISPER")" -lt 50000000 ]; then
  echo "Descargando modelo de voz (Whisper, ~80 MB)..."
  curl -fL --retry 3 -o "$WHISPER" "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base-q8_0.bin"
  [ "$(tam "$WHISPER")" -ge 50000000 ] || { echo "El modelo de voz descargado no es válido"; exit 1; }
fi

case "$TRIPLE" in
  *apple-darwin*)
    # no hay ffmpeg ya compilado para Mac: se compila el recortado
    if [ ! -s "src-tauri/binaries/ombra-ffmpeg-$TRIPLE" ]; then bash scripts/ffmpeg-minimo.sh; fi
    echo "Listo: modelos/ y src-tauri/binaries/"
    exit 0 ;;
  *windows*) EXT=".exe"; PAQUETE="ffmpeg-master-latest-win64-gpl.zip" ;;
  x86_64*linux*) EXT=""; PAQUETE="ffmpeg-master-latest-linux64-gpl.tar.xz" ;;
  aarch64*linux*) EXT=""; PAQUETE="ffmpeg-master-latest-linuxarm64-gpl.tar.xz" ;;
  *) echo "Sistema no soportado: $TRIPLE"; exit 1 ;;
esac

# ffmpeg y ffprobe completos de BtbN, para desarrollar sin compilar nada.
# Los instaladores usan uno recortado (~18 MB): bash scripts/ffmpeg-minimo.sh
DESTINO="src-tauri/binaries/ombra-ffmpeg-$TRIPLE$EXT"
DESTINO_PROBE="src-tauri/binaries/ombra-ffprobe-$TRIPLE$EXT"
if [ ! -s "$DESTINO" ] || [ ! -s "$DESTINO_PROBE" ]; then
  echo "Descargando ffmpeg ($PAQUETE)..."
  TMP="$(mktemp -d)"
  curl -fL --retry 3 -o "$TMP/$PAQUETE" "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/$PAQUETE"
  case "$PAQUETE" in
    *.zip) (cd "$TMP" && (unzip -q "$PAQUETE" || 7z x -y "$PAQUETE" >/dev/null)) ;;
    *) tar -xJf "$TMP/$PAQUETE" -C "$TMP" ;;
  esac
  for prog in ffmpeg ffprobe; do
    BIN="$(find "$TMP" -type f -path "*/bin/$prog$EXT" | head -n 1)"
    [ -n "$BIN" ] || { echo "No se encontró $prog dentro de $PAQUETE"; exit 1; }
    cp "$BIN" "src-tauri/binaries/ombra-$prog-$TRIPLE$EXT"
    chmod +x "src-tauri/binaries/ombra-$prog-$TRIPLE$EXT"
  done
  rm -rf "$TMP"
fi

# Windows: el cargador de Vulkan (vulkan-1.dll, Khronos, Apache 2.0) va junto a
# Ombra.exe para que arranque aunque el equipo no tenga controlador de tarjeta
# gráfica (entonces transcribe con el procesador). Sale del Vulkan SDK o del sistema.
if [ "$EXT" = ".exe" ] && [ ! -s src-tauri/binaries/vulkan-1.dll ]; then
  SDK="${VULKAN_SDK:-}"
  if [ -n "$SDK" ] && command -v cygpath >/dev/null; then SDK="$(cygpath -u "$SDK")"; fi
  DLL=""
  if [ -n "$SDK" ] && [ -d "$SDK" ]; then
    DLL="$(find "$SDK" -iname vulkan-1.dll -ipath '*runtime*x64*' | head -n 1)"
    [ -n "$DLL" ] || DLL="$(find "$SDK" -iname vulkan-1.dll ! -ipath '*x86*' ! -ipath '*32*' | head -n 1)"
  fi
  SISTEMA="${SYSTEMROOT:-C:\Windows}\System32\vulkan-1.dll"
  if command -v cygpath >/dev/null; then SISTEMA="$(cygpath -u "$SISTEMA")"; fi
  [ -n "$DLL" ] || { [ -f "$SISTEMA" ] && DLL="$SISTEMA"; }
  [ -n "$DLL" ] || { echo "Falta vulkan-1.dll: instala el Vulkan SDK (https://vulkan.lunarg.com)"; exit 1; }
  cp "$DLL" src-tauri/binaries/vulkan-1.dll
  echo "vulkan-1.dll: $DLL"
fi
echo "Listo: modelos/, $DESTINO y $DESTINO_PROBE"
