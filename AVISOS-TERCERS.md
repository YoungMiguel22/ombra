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
| [image](https://github.com/image-rs/image) | Llegir i desar fotos | MIT / Apache 2.0 |
| [Tauri](https://tauri.app) | Finestra de l'aplicació | MIT / Apache 2.0 |
| [FFmpeg](https://ffmpeg.org/) (compilació de [BtbN](https://github.com/BtbN/FFmpeg-Builds)) | Llegir i desar vídeo i àudio | GPL v3 |

FFmpeg s'inclou com a programa independent (`ombra-ffmpeg`) i no s'enllaça amb el codi
d'Ombra. El seu codi font està disponible a https://ffmpeg.org/download.html i a
https://github.com/BtbN/FFmpeg-Builds.
