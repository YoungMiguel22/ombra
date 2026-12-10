# Windows: descarga los modelos y ffmpeg (lo que no va en el repositorio).
# Uso: powershell -ExecutionPolicy Bypass -File scripts\preparar.ps1
$ErrorActionPreference = "Stop"
$raiz = Split-Path $PSScriptRoot -Parent
Set-Location $raiz
New-Item -ItemType Directory -Force modelos, src-tauri\binaries | Out-Null

# descarga un modelo de OpenCV Zoo
function Descargar-Modelo($carpeta, $archivo) {
  $destino = "modelos\$archivo"
  if (-not (Test-Path $destino) -or (Get-Item $destino).Length -lt 100000) {
    Write-Host "Descargando $archivo..."
    $zoo = "opencv/opencv_zoo/main/models/$carpeta/$archivo"
    try { Invoke-WebRequest "https://media.githubusercontent.com/media/$zoo" -OutFile $destino }
    catch { Invoke-WebRequest ("https://github.com/" + $zoo.Replace("/main/", "/raw/main/")) -OutFile $destino }
  }
}
Descargar-Modelo "face_detection_yunet" "face_detection_yunet_2023mar.onnx"
Descargar-Modelo "text_detection_ppocr" "text_detection_en_ppocrv3_2023may.onnx"

# modelo de voz Whisper "base" cuantizado (whisper.cpp, MIT)
$whisper = "modelos\ggml-base-q8_0.bin"
if (-not (Test-Path $whisper) -or (Get-Item $whisper).Length -lt 50000000) {
  Write-Host "Descargando modelo de voz (Whisper, ~80 MB)..."
  Invoke-WebRequest "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base-q8_0.bin" -OutFile $whisper
}

# ffmpeg y ffprobe completos de BtbN, para desarrollar sin compilar nada.
# Los instaladores usan uno recortado (~18 MB), compilado con scripts/ffmpeg-minimo.sh en MSYS2.
$triple = "x86_64-pc-windows-msvc"
$destino = "src-tauri\binaries\ombra-ffmpeg-$triple.exe"
$destinoProbe = "src-tauri\binaries\ombra-ffprobe-$triple.exe"
if (-not (Test-Path $destino) -or -not (Test-Path $destinoProbe)) {
  Write-Host "Descargando ffmpeg..."
  $tmp = Join-Path $env:TEMP ("ombra-" + [guid]::NewGuid())
  New-Item -ItemType Directory $tmp | Out-Null
  $zip = Join-Path $tmp "ffmpeg.zip"
  Invoke-WebRequest "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip" -OutFile $zip
  Expand-Archive $zip -DestinationPath $tmp
  foreach ($prog in "ffmpeg", "ffprobe") {
    $bin = Get-ChildItem $tmp -Recurse -Filter "$prog.exe" | Where-Object { $_.Directory.Name -eq "bin" } | Select-Object -First 1
    Copy-Item $bin.FullName "src-tauri\binaries\ombra-$prog-$triple.exe"
  }
  Remove-Item $tmp -Recurse -Force
}

# El cargador de Vulkan (vulkan-1.dll, Khronos, Apache 2.0) va junto a Ombra.exe
# para que arranque aunque el equipo no tenga controlador de tarjeta gráfica
# (entonces transcribe con el procesador). Sale del Vulkan SDK o del sistema.
$vulkan = "src-tauri\binaries\vulkan-1.dll"
if (-not (Test-Path $vulkan)) {
  $dll = $null
  if ($env:VULKAN_SDK -and (Test-Path $env:VULKAN_SDK)) {
    $dll = Get-ChildItem $env:VULKAN_SDK -Recurse -Filter "vulkan-1.dll" |
      Where-Object { $_.FullName -match "runtime.*x64" } | Select-Object -First 1
  }
  if (-not $dll) {
    $sistema = Join-Path $env:SystemRoot "System32\vulkan-1.dll"
    if (Test-Path $sistema) { $dll = Get-Item $sistema }
  }
  if (-not $dll) { throw "Falta vulkan-1.dll: instala el Vulkan SDK (https://vulkan.lunarg.com)" }
  Copy-Item $dll.FullName $vulkan
}
Write-Host "Listo: modelos\, $destino y $destinoProbe"
