# Third-party components

**English** · [Castellano](AVISOS-TERCEROS.md) · [Català](AVISOS-TERCERS.md)

Ombra (MIT license) uses or is distributed with these components:

| Component | Used for | License |
|---|---|---|
| [YuNet](https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet) (OpenCV Zoo) | Face detection model (embedded) | MIT |
| [PP-OCRv3](https://github.com/opencv/opencv_zoo/tree/main/models/text_detection_ppocr) ([PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR), via OpenCV Zoo) | Text detection model: licence plates, signs... (embedded) | Apache 2.0 |
| [tract](https://github.com/sonos/tract) | Runs the face and text models | MIT / Apache 2.0 |
| [Whisper](https://github.com/openai/whisper) ("base" model, in [whisper.cpp](https://github.com/ggml-org/whisper.cpp) format) | Speech model that transcribes voices to find personal data (`ombra-whisper.bin`) | MIT |
| [whisper.cpp](https://github.com/ggml-org/whisper.cpp) and [whisper-rs](https://codeberg.org/tazz4843/whisper-rs) | Run the speech model | MIT / Unlicense |
| [Vulkan Loader](https://github.com/KhronosGroup/Vulkan-Loader) (Khronos) | `vulkan-1.dll` on Windows: transcribe with the graphics card | Apache 2.0 |
| [ureq](https://github.com/algesten/ureq) and [sha2](https://github.com/RustCrypto/hashes) | Download and check the accurate speech model (optional: Whisper "small", MIT) | MIT / Apache 2.0 |
| [image](https://github.com/image-rs/image) | Reading and writing photos | MIT / Apache 2.0 |
| [kamadak-exif](https://github.com/kamadak/exif-rs) | Report: which hidden data (EXIF) a photo had, without keeping it | BSD-2-Clause |
| [Tauri](https://tauri.app) | Application window | MIT / Apache 2.0 |
| [FFmpeg](https://ffmpeg.org/) (own trimmed-down build: `scripts/ffmpeg-minimo.sh`) | Reading and writing video and audio (`ombra-ffmpeg`, `ombra-ffprobe`) | GPL v3 |
| [x264](https://www.videolan.org/developers/x264.html), [LAME](https://lame.sourceforge.io/), [Opus](https://opus-codec.org/), [dav1d](https://code.videolan.org/videolan/dav1d) | Built into FFmpeg: H.264, MP3, Opus and AV1/AVIF | GPL v2 / LGPL / BSD / BSD |

FFmpeg is shipped as a separate program (`ombra-ffmpeg`) and is not linked with Ombra's
code. Its source code is available at https://ffmpeg.org/download.html and
https://ffmpeg.org/releases/.
