# Windows: descarga el modelo de caras y ffmpeg (lo que no va en el repositorio).
# Uso: powershell -ExecutionPolicy Bypass -File scripts\preparar.ps1
$ErrorActionPreference = "Stop"
$raiz = Split-Path $PSScriptRoot -Parent
Set-Location $raiz
New-Item -ItemType Directory -Force modelos, src-tauri\binaries | Out-Null

$modelo = "modelos\face_detection_yunet_2023mar.onnx"
if (-not (Test-Path $modelo) -or (Get-Item $modelo).Length -lt 100000) {
  Write-Host "Descargando modelo de caras..."
  $zoo = "opencv/opencv_zoo/main/models/face_detection_yunet/face_detection_yunet_2023mar.onnx"
  try { Invoke-WebRequest "https://media.githubusercontent.com/media/$zoo" -OutFile $modelo }
  catch { Invoke-WebRequest ("https://github.com/" + $zoo.Replace("/main/", "/raw/main/")) -OutFile $modelo }
}

$triple = "x86_64-pc-windows-msvc"
$destino = "src-tauri\binaries\ombra-ffmpeg-$triple.exe"
if (-not (Test-Path $destino)) {
  Write-Host "Descargando ffmpeg..."
  $tmp = Join-Path $env:TEMP ("ombra-" + [guid]::NewGuid())
  New-Item -ItemType Directory $tmp | Out-Null
  $zip = Join-Path $tmp "ffmpeg.zip"
  Invoke-WebRequest "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip" -OutFile $zip
  Expand-Archive $zip -DestinationPath $tmp
  $bin = Get-ChildItem $tmp -Recurse -Filter ffmpeg.exe | Where-Object { $_.Directory.Name -eq "bin" } | Select-Object -First 1
  Copy-Item $bin.FullName $destino
  Remove-Item $tmp -Recurse -Force
}
Write-Host "Listo: $modelo y $destino"
