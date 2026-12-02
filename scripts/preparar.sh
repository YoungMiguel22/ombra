#!/usr/bin/env bash
# Descarga lo que no va en el repositorio:
#   - el modelo de caras YuNet (OpenCV Zoo, MIT) -> modelos/
#   - ffmpeg para el sistema indicado            -> src-tauri/binaries/
# Uso: bash scripts/preparar.sh [triple de Rust]   (por defecto, el de este equipo)
set -euo pipefail
cd "$(dirname "$0")/.."

TRIPLE="${1:-$(rustc -vV | sed -n 's/^host: //p')}"
mkdir -p modelos src-tauri/binaries

MODELO=modelos/face_detection_yunet_2023mar.onnx
ZOO=opencv/opencv_zoo/main/models/face_detection_yunet/face_detection_yunet_2023mar.onnx
tam() { wc -c <"$1" | tr -d ' '; }
if [ ! -f "$MODELO" ] || [ "$(tam "$MODELO")" -lt 100000 ]; then
  echo "Descargando modelo de caras..."
  curl -fL --retry 3 -o "$MODELO" "https://media.githubusercontent.com/media/$ZOO" ||
    curl -fL --retry 3 -o "$MODELO" "https://github.com/${ZOO/\/main\//\/raw\/main\/}"
  [ "$(tam "$MODELO")" -ge 100000 ] || { echo "El modelo descargado no es válido"; exit 1; }
fi

case "$TRIPLE" in
  *windows*) EXT=".exe"; PAQUETE="ffmpeg-master-latest-win64-gpl.zip" ;;
  x86_64*linux*) EXT=""; PAQUETE="ffmpeg-master-latest-linux64-gpl.tar.xz" ;;
  aarch64*linux*) EXT=""; PAQUETE="ffmpeg-master-latest-linuxarm64-gpl.tar.xz" ;;
  *) echo "Sistema no soportado: $TRIPLE"; exit 1 ;;
esac

DESTINO="src-tauri/binaries/ombra-ffmpeg-$TRIPLE$EXT"
if [ ! -s "$DESTINO" ]; then
  echo "Descargando ffmpeg ($PAQUETE)..."
  TMP="$(mktemp -d)"
  curl -fL --retry 3 -o "$TMP/$PAQUETE" "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/$PAQUETE"
  case "$PAQUETE" in
    *.zip) (cd "$TMP" && (unzip -q "$PAQUETE" || 7z x -y "$PAQUETE" >/dev/null)) ;;
    *) tar -xJf "$TMP/$PAQUETE" -C "$TMP" ;;
  esac
  BIN="$(find "$TMP" -type f -path "*/bin/ffmpeg$EXT" | head -n 1)"
  [ -n "$BIN" ] || { echo "No se encontró ffmpeg dentro de $PAQUETE"; exit 1; }
  cp "$BIN" "$DESTINO"
  chmod +x "$DESTINO"
  rm -rf "$TMP"
fi
echo "Listo: $MODELO y $DESTINO"
