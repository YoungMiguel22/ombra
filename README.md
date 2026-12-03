<p align="center">
  <img src="build/icon.png" width="112" alt="Ombra icon">
</p>

<h1 align="center">Ombra</h1>

<div align="center">

**English** · [Castellano](README.es.md) · [Català](README.ca.md)

</div>

<p align="center">
  <b>Ombra</b> anonymizes photos, videos and audio: it finds and covers faces and text (licence
  plates, signs, documents), changes voices, bleeps names and phone numbers said out loud and
  removes hidden data. Before saving, you see exactly what will be covered and decide.<br>
  <b>Everything is processed on your computer</b>: nothing is uploaded to the internet.
</p>

<p align="center">
  Built with <b>Rust</b> + <a href="https://tauri.app">Tauri 2</a> · Windows and Linux · portable and installable ·
  in Catalan, Spanish and English
</p>

---

## What it does

- **Photos** → finds every face (small or distant ones too) and all written text, and covers them.
- **Videos** → finds faces and text in every frame **using all CPU cores**, **tracks** them as they
  move and fills in the moments when the detector loses them (profile, briefly covered, motion
  blur). It also **changes the voice** and **bleeps** names, phone numbers and addresses said out
  loud.
- **Audio** (voice notes, interviews…) → changes the voice and bleeps spoken personal data.
- **Removes hidden data**: GPS location, phone model, date, author…
- Drop files or whole folders and they are analysed one after another, in a queue. The original
  is never touched: the result is saved as `name_anonimo.ext`.

| Setting | Options |
|---|---|
| Faces | Pixelate · Blur · Cover (black oval) |
| Voice | Another person · Deep · High · Robot · Unchanged |
| Face search | Fast · Thorough (small faces in large videos, slower) |
| Text | Cover (licence plates, signs, documents, screens…) · Don't cover |
| Spoken personal data | Bleep · Silence · Leave |
| Before saving | Review · Save directly |
| Save to | Next to the original · another folder |
| Quality *(more options)* | Normal · High · Small file (to send by message or email) |
| Graphics card *(more options)* | Use it (NVIDIA or AMD; faster videos) · No |
| Sensitivity *(more options)* | Low (fewer wrong boxes) · Normal · High (finds more faces) |

## Formats

| | Opens | Saves as |
|---|---|---|
| Photos | JPG, PNG, WebP, TIFF, BMP, **HEIC/HEIF** (iPhone), AVIF | the same format; HEIC and AVIF as JPG |
| Videos | MP4, MOV, MKV, AVI, WebM, WMV, 3GP, MTS, MPG, **animated GIF** | MP4 (H.264 + AAC); GIFs as GIF |
| Audio | MP3, WAV, M4A, AAC, OGG, Opus, FLAC, WMA, AMR | the same format (or M4A) |

Only the first audio track of a video is kept, and subtitle tracks are removed (they may contain
names). When that happens, Ombra says so in the review and when it finishes.

## Review before saving

When a file has been analysed, the review screen opens with everything Ombra found:

- **Before and after side by side**: drag the line to compare the original with the result, or
  switch to *Original* or *Result* only.
- **Every face and every text, with its thumbnail.** Choose which ones are covered and which stay
  visible (the interviewer, the name of a shop that doesn't matter…) with one click on the list
  or on the image.
- **Cover anything else** by dragging over the image: a tattoo, a uniform, an object… In videos,
  each added area can cover the whole clip or only a stretch of it (*Starts here* / *Ends here*).
- **What is said**, word by word, with the suggested words already marked. Click a word to cover it
  or leave it. In videos, the word being said at each moment is underlined.
- **Timeline** (videos): it shows when each face and text appears, what will be covered and when
  there is a bleep. Click a face to jump to it; step frame by frame with ← → (Shift + arrow = one
  second).
- **How it is covered** can be changed for each file without touching the general settings.

Audio files open straight on what is said. *Save* applies what you decided; if more files are
waiting, the next one opens. When you choose **Save directly** in the settings, everything found
and every suggested word is covered without asking: handy for large batches. With many files
waiting, *Save all* in the list saves them all at once.

## Accessibility

The accessibility button at the top right (or <kbd>F1</kbd>) opens:

- **Theme**: system, light or dark.
- **Text size**: normal, large or extra large (the whole window scales).
- **High contrast**: black and white, with thicker borders and focus outlines.
- **Animations**: as set in the system, or reduced (none at all).
- **Notify when done**: a system notification when the queue finishes, if Ombra is not in front.

Everything works with the keyboard (<kbd>Ctrl</kbd>+<kbd>O</kbd> choose files,
<kbd>Ctrl</kbd>+<kbd>⇧</kbd>+<kbd>O</kbd> choose a folder, <kbd>Ctrl</kbd>+<kbd>↵</kbd> save in the
review, <kbd>Esc</kbd> close), and with screen readers: every control has a name, progress bars say
how far each file has got, and Ombra announces when a file is done, has an error or is ready to
review.

## Languages

Ombra is available in **Catalan**, **Spanish** and **English**:

- **Windows installer**: the first thing it asks is the language, and the app opens in that language.
- **Portable versions and .deb**: the first time it opens, a screen asks you to choose the
  language (it suggests the system one).
- You can change it at any time with the selector at the top right.
- The command-line tool uses `--idioma ca|es|en` (or the system language).

## Downloads

On the **[Releases](../../releases)** page:

| System | Installable | Portable (installs nothing) |
|---|---|---|
| **Windows 10/11** | `Ombra-x.y.z-Windows-Instalador.exe` | `Ombra-x.y.z-Windows-Portable.zip` |
| **Linux** (x64) | `Ombra-x.y.z-Linux-Instalador.deb` | `Ombra-x.y.z-Linux-Portable.AppImage` |

- **Windows portable**: unzip it anywhere (a USB stick works too) and open `Ombra.exe`.
  Settings are stored in `Ombra-datos`, next to it: it leaves no trace on the computer. Keep
  `ombra-whisper.bin` (the speech model) in the same folder.
  It uses WebView2, which comes with Windows 10 and 11.
- **Linux AppImage**: `chmod +x Ombra-*.AppImage` and double-click it.
- **Linux .deb**: `sudo apt install ./Ombra-*-Linux-Instalador.deb`

## Why Rust and Tauri

| | Ombra (Rust + Tauri) | A typical Electron app |
|---|---|---|
| Program size | ~15 MB | ~150 MB (ships a whole Chromium) |
| Idle memory | ~40–80 MB | ~200–300 MB |
| Processing | native code, all cores | JavaScript, one core |

The interface uses the web engine that already comes with the system (WebView2 on Windows,
WebKitGTK on Linux). The face and text detectors run with [tract](https://github.com/sonos/tract),
pure-Rust ONNX: no DLLs are needed and the models are embedded in the executable. Speech is
transcribed with [whisper.cpp](https://github.com/ggml-org/whisper.cpp), compiled into the program.
Two pieces are shipped next to it: the **Whisper speech model** (~80 MB) and **ffmpeg**, to read
and write video and audio. Ombra's ffmpeg is built from source with only what Ombra uses (the
formats it opens and saves, H.264, MP3, Opus, AV1 and graphics card compression): ~18 MB instead of
the usual ~180 MB.

## How it works

**Faces.** [YuNet](https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet)
(OpenCV Zoo), a small and accurate face detector. Videos are processed in two passes:

1. The video is analysed (at most 1280 px, several frames at a time in parallel) and each face is
   tracked from frame to frame. Gaps of up to ~1.5 s where it is not detected are filled by
   interpolation, and a few extra frames are covered at the start and end. *Better to cover too
   much than too little.*
2. The video is read again at full resolution, whatever was decided in the review is covered and
   it is saved as MP4 (H.264 + AAC). If there is a graphics card that can compress video (NVIDIA
   NVENC, or AMD AMF on Windows), it is used; if it fails, the processor takes over without
   losing anything.

Pixelation uses only a few blocks per face, so it cannot be reconstructed; blurring also starts
from a pixelation for the same reason.

**Voice.** A voice is recognized by its **pitch** (how high or low it is) and its **timbre** (the
formants, which depend on the shape of the throat and mouth). Ombra changes both
**separately**: the pitch by stretching the audio with WSOLA and resampling it; the timbre by
warping the spectral envelope (cepstrum) with a factor that also drifts slowly over time. So simply
"undoing" a pitch shift is not enough to recover the voice. The duration does not change: the audio
stays in sync with the video.

**Text.** [PP-OCRv3](https://github.com/opencv/opencv_zoo/tree/main/models/text_detection_ppocr)
(PaddleOCR, via OpenCV Zoo) finds where there is written text; it does not read it, it only marks
it so it can be covered. In videos it looks for text twice per second and tracks it like faces.
Text is covered as a full rectangle, in blocks half a letter high, so it cannot be read.

**Spoken personal data.** The audio is transcribed on your computer with
[Whisper](https://github.com/openai/whisper) (the "base" model, which understands Catalan, Spanish,
English and many more languages), word by word and with the moment each word is said. Words that
look like personal data are marked: names, numbers (phone numbers, ID numbers, house numbers),
email addresses, and what comes after "my name is" or "street". When saving, those moments are
covered with a bleep or with silence, after the voice change.

## Development

You need [Rust](https://rustup.rs), the Tauri CLI (`cargo install tauri-cli --version "^2"`) and
[CMake](https://cmake.org), a C++ compiler and [LLVM/Clang](https://releases.llvm.org) (to build
whisper.cpp; on Windows, the C++ compiler is the Visual Studio Build Tools that Rust already uses).
On Linux, also the [Tauri dependencies](https://tauri.app/start/prerequisites/)
(`libwebkit2gtk-4.1-dev` and friends).

```bash
# 1. Download the models (faces, text, speech) and ffmpeg (they are not in the repository)
bash scripts/preparar.sh                                        # Linux
powershell -ExecutionPolicy Bypass -File scripts\preparar.ps1   # Windows

# 2. Test and run
cargo test -p ombra-motor --release   # engine tests
cargo tauri dev                           # opens the app
cargo tauri build                         # builds the installer for your current system
```

Command-line tool, handy for whole folders or scripts:

```bash
cargo run --release --bin ombra-cli -- video.mp4 photos/ --voz grave --efecto desenfocar --salida anonymized/ --idioma en
```

### Layout

The code is written in Spanish (identifiers and comments).

```
motor/                   Rust library with all the processing (no UI)
  src/detector.rs        YuNet: 640x640 letterbox, tiles and decoding
  src/modelo.rs          model loading with tract (embedded in the executable)
  src/seguimiento.rs     face tracking and gap filling
  src/texto.rs           text detection (PP-OCRv3): probability map to boxes
  src/transcripcion.rs   transcription (Whisper), personal data suggestions and bleeps
  src/revision.rs        review: analysis result and plan (what is covered and what is not)
  src/imagen.rs          pixelate / blur / cover
  src/voz.rs             voice anonymization (WSOLA, resampling, formants, FFT)
  src/ffmpeg.rs          reading and writing video and audio with ffmpeg
  src/foto.rs            photos (EXIF orientation, saving without metadata)
  src/procesar.rs        photos, videos and audio end to end (parallel analysis)
  src/tipos.rs           shared types and error messages in the 3 languages
  src/bin/ombra-cli.rs  command-line tool
  tests/                 tests
src-tauri/               desktop app (Tauri 2): window, queue, settings
  nsis/                  installer: Catalan strings and saving the chosen language
ui/                      interface (HTML, CSS and dependency-free JavaScript)
  i18n.js                interface strings in the 3 languages
scripts/preparar.*       downloads the models and ffmpeg (full, for development)
scripts/ffmpeg-minimo.sh builds the trimmed-down ffmpeg the installers use
```

### Adding or fixing a translation

- Interface: `ui/i18n.js` (one block per language).
- Error messages and dialogs: calls to `tr(idioma, "català", "castellano", "English")` in
  `motor/src/tipos.rs` and `src-tauri/src/main.rs`.
- Windows installer: `src-tauri/nsis/Catalan.nsh` (Spanish and English come with Tauri).

## Publishing a release

Builds are made by GitHub Actions (`.github/workflows/compilar.yml`) on Windows and Linux.

1. Change the version in `Cargo.toml` (`[workspace.package]`) and in `src-tauri/tauri.conf.json`.
2. `git commit -am "Version 1.1.0"`
3. `git tag v1.1.0 && git push && git push --tags`

A few minutes later the 4 downloadable files appear under **Releases**.

## License

[MIT](LICENSE). Third-party components have their own licenses: see
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
