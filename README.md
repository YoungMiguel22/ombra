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
  Built with <b>Rust</b> + <a href="https://tauri.app">Tauri 2</a> · Windows, Mac and Linux · portable and installable ·
  in 7 languages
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
| Graphics card *(more options)* | Use it (faster speech transcription and video saving) · No |
| Sensitivity *(more options)* | Low (fewer wrong boxes) · Normal · High (finds more faces) |
| Transcription *(more options)* | Basic (included) · Accurate (downloaded once, 190 MB; better with names and Catalan) |
| Spoken language *(more options)* | Detect · Català · Castellano · English · Euskara · Français · Galego · Português |
| Check for updates *(more options)* | Yes · No |

## Formats

| | Opens | Saves as |
|---|---|---|
| Photos | JPG, PNG, WebP, TIFF, BMP, **HEIC/HEIF** (iPhone), AVIF | the same format; HEIC and AVIF as JPG |
| Videos | MP4, MOV, MKV, AVI, WebM, WMV, 3GP, MTS, MPG, **animated GIF** | MP4 (H.264 + AAC); GIFs as GIF |
| Audio | MP3, WAV, M4A, AAC, OGG, Opus, FLAC, WMA, AMR | the same format (or M4A) |

Only the first audio track of a video is kept, and subtitle tracks are removed (they may contain
names). When that happens, Ombra says so in the review and when it finishes.

HDR videos (the default on iPhones and many Android phones, including Dolby Vision) are saved in
standard colour (SDR), so they look right on any screen and in any app instead of grey and washed out.
Photos and videos taken with the phone upright or upside down are saved the right way up.

## Review before saving

When a file has been analysed, the review screen opens with everything Ombra found:

- **Before and after side by side**: drag the line to compare the original with the result, or
  switch to *Original* or *Result* only.
- **Every face and every text, with its thumbnail.** Choose which ones are covered and which stay
  visible (the interviewer, the name of a shop that doesn't matter…) with one click on the list
  or on the image.
- **Cover anything else** by dragging over the image: a tattoo, a uniform, an object… Areas can
  be moved by dragging them, and also with the keyboard: *Add area* puts one in the middle, the
  arrows move it, <kbd>Alt</kbd> + arrows resize it and <kbd>Delete</kbd> removes it. In videos,
  each added area can cover the whole clip or only a stretch of it (*Starts here* / *Ends here*), and
  it can **follow the movement** of what is under it (a passing licence plate, someone walking).
- **Merge faces**: if the same person appears twice and shows up as two faces, merge them and
  decide only once.
- **What is said**, word by word, with the suggested words already marked. Click a word to cover it
  or leave it. In videos, the word being said at each moment is underlined.
- **Listen** before saving: play the sound *as it will be* (with the changed voice and the bleeps)
  or the *original*. It starts at the last word you clicked, and the word being heard is
  highlighted.
- **Timeline** (videos): it shows when each face and text appears, what will be covered and when
  there is a bleep. Click a face to jump to it; step frame by frame with ← → (Shift + arrow = one
  second).
- **How it is covered** can be changed for each file without touching the general settings.

Your decisions are saved as you go: if you close Ombra with files half-done or waiting for review,
they are still there when you open it again. Audio files open straight on what is said. *Save* applies what you decided; if more files are
waiting, the next one opens. When you choose **Save directly** in the settings, everything found
and every suggested word is covered without asking: handy for large batches. With many files
waiting, *Save all* in the list saves them all at once.

## Report

When a file is finished, **Report** shows what was done with it:

- **Hidden data the original had**: location (GPS), phone or camera model, date, author, serial
  numbers, a small copy of the uncovered photo inside the file…
- **Check**: Ombra reads the saved file again and confirms that none of that data is left.
- **What was covered**: faces, text, areas, bleeped words, changed voice and removed tracks.

The report only says what kind of data there was, never its content. It can be copied or saved as a
text file, for example to keep a record of the work.

## Accessibility

The accessibility button at the top right (or <kbd>F1</kbd>) opens:

- **Theme**: system, light or dark.
- **Text size**: normal, large or extra large (the whole window scales).
- **High contrast**: black and white, with thicker borders and focus outlines.
- **Animations**: as set in the system, or reduced (none at all).
- **Notify when done**: a system notification when the queue finishes, if Ombra is not in front.

Everything works with the keyboard (<kbd>Ctrl</kbd>+<kbd>O</kbd> choose files,
<kbd>Ctrl</kbd>+<kbd>⇧</kbd>+<kbd>O</kbd> choose a folder, <kbd>Ctrl</kbd>+<kbd>↵</kbd> save in the
review, <kbd>Esc</kbd> close; in the review, areas can also be added, moved and removed), and with screen readers: every control has a name, progress bars say
how far each file has got, and Ombra announces when a file is done, has an error or is ready to
review.

## Languages

Ombra is available in **Catalan**, **Spanish**, **English**, **Basque**, **French**, **Galician** and **Portuguese**:

- **Windows installer**: the first thing it asks is the language, and the app opens in that language.
- **Portable versions and .deb**: the first time it opens, a screen asks you to choose the
  language (it suggests the system one).
- You can change it at any time with the selector at the top right.

## Downloads

On the **[Releases](../../releases)** page:

| System | Installable | Portable (installs nothing) |
|---|---|---|
| **Windows 10/11** | `Ombra-x.y.z-Windows-Instalador.exe` | `Ombra-x.y.z-Windows-Portable.zip` |
| **Linux** (x64) | `Ombra-x.y.z-Linux-Instalador.deb` | `Ombra-x.y.z-Linux-Portable.AppImage` |
| **Mac** (Apple Silicon: M1 and later) | `Ombra-x.y.z-Mac-AppleSilicon.dmg` | — |
| **Mac** (Intel) | `Ombra-x.y.z-Mac-Intel.dmg` | — |

- **Windows portable**: unzip it anywhere (a USB stick works too) and open `Ombra.exe`.
  Settings are stored in `Ombra-datos`, next to it: it leaves no trace on the computer. Keep
  `ombra-whisper.bin` (the speech model) in the same folder.
  It uses WebView2, which comes with Windows 10 and 11.
- **Linux AppImage**: `chmod +x Ombra-*.AppImage` and double-click it.
- **Linux .deb**: `sudo apt install ./Ombra-*-Linux-Instalador.deb`
- **Mac**: open the `.dmg` and drag Ombra to Applications. As it is not signed by Apple, macOS
  won't open it the first time: go to *System Settings → Privacy & Security* and click *Open Anyway*.

**From the file explorer:** on Windows, right-clicking a photo, video, audio file or folder offers
*Anonymize with Ombra* (on Windows 11, under *Show more options*). On Mac and Linux, Ombra appears
in *Open with*.

**Updates:** on start, Ombra checks GitHub for a new version and lets you know. The Windows
installer, the Mac version and the AppImage update themselves with one click; the portable versions
and the `.deb` take you to the downloads page. It can be turned off in *More options*.

## Why Rust and Tauri

| | Ombra (Rust + Tauri) | A typical Electron app |
|---|---|---|
| Program size | ~15 MB | ~150 MB (ships a whole Chromium) |
| Idle memory | ~40–80 MB | ~200–300 MB |
| Processing | native code, all cores | JavaScript, one core |

The interface uses the web engine that already comes with the system (WebView2 on Windows,
WebKit on Mac, WebKitGTK on Linux). The face and text detectors run with [tract](https://github.com/sonos/tract),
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

If there is a graphics card, transcription uses it: Vulkan on Windows and Linux (NVIDIA, AMD or
Intel, integrated ones too) and Metal on Mac. It is several times faster, especially with the
accurate model. If there is none that works, or it has been turned off in "More options", the
processor is used and the result is the same. "More options", under "Graphics card", shows which
one is used for transcription.

## License

[MIT](LICENSE). Third-party components have their own licenses: see
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
