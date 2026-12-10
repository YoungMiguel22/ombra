# Components de tercers

[English](THIRD-PARTY-NOTICES.md) · [Castellano](AVISOS-TERCEROS.md) · **Català**

Ombra (llicència MIT) fa servir o es distribueix juntament amb aquests components:

| Component | Per a què | Llicència |
|---|---|---|
| [YuNet](https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet) (OpenCV Zoo) | Model que detecta les cares (va incrustat) | MIT |
| [PP-OCRv3](https://github.com/opencv/opencv_zoo/tree/main/models/text_detection_ppocr) ([PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR), via OpenCV Zoo) | Model que detecta el text: matrícules, cartells... (va incrustat) | Apache 2.0 |
| [tract](https://github.com/sonos/tract) | Executa els models de cares i de text | MIT / Apache 2.0 |
| [Whisper](https://github.com/openai/whisper) (model «base», en el format de [whisper.cpp](https://github.com/ggml-org/whisper.cpp)) | Model que transcriu la veu per trobar dades personals (`ombra-whisper.bin`) | MIT |
| [whisper.cpp](https://github.com/ggml-org/whisper.cpp) i [whisper-rs](https://codeberg.org/tazz4843/whisper-rs) | Executen el model de veu | MIT / Unlicense |
| [Vulkan Loader](https://github.com/KhronosGroup/Vulkan-Loader) (Khronos) | `vulkan-1.dll` a Windows: transcriure amb la targeta gràfica | Apache 2.0 |
| [ureq](https://github.com/algesten/ureq) i [sha2](https://github.com/RustCrypto/hashes) | Baixar i comprovar el model de veu precís (opcional: Whisper «small», MIT) | MIT / Apache 2.0 |
| [image](https://github.com/image-rs/image) | Llegir i desar fotos | MIT / Apache 2.0 |
| [kamadak-exif](https://github.com/kamadak/exif-rs) | Informe: quines dades ocultes (EXIF) tenia una foto, sense desar-les | BSD-2-Clause |
| [Tauri](https://tauri.app) | Finestra de l'aplicació | MIT / Apache 2.0 |
| [FFmpeg](https://ffmpeg.org/) (compilació pròpia i retallada: `scripts/ffmpeg-minimo.sh`) | Llegir i desar vídeo i àudio (`ombra-ffmpeg`, `ombra-ffprobe`) | GPL v3 |
| [x264](https://www.videolan.org/developers/x264.html), [LAME](https://lame.sourceforge.io/), [Opus](https://opus-codec.org/), [dav1d](https://code.videolan.org/videolan/dav1d) | Compilats dins de FFmpeg: H.264, MP3, Opus i AV1/AVIF | GPL v2 / LGPL / BSD / BSD |

FFmpeg s'inclou com a programa independent (`ombra-ffmpeg`) i no s'enllaça amb el codi
d'Ombra. El seu codi font està disponible a https://ffmpeg.org/download.html i a
https://ffmpeg.org/releases/.
