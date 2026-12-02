<p align="center">
  <img src="build/icon.png" width="112" alt="Icona d'Ombra">
</p>

<h1 align="center">Ombra</h1>

<div align="center">

[English](README.md) · [Castellano](README.es.md) · **Català**

</div>

<p align="center">
  <b>Ombra</b> anonimitza fotos, vídeos i àudios: troba i tapa les cares (seguint-les als vídeos),
  canvia la veu perquè no es reconegui ningú i esborra les dades ocultes. Abans de desar, veus
  exactament què es taparà i decideixes tu.<br>
  <b>Tot es processa al teu ordinador</b>: no es puja res a internet.
</p>

<p align="center">
  Fet amb <b>Rust</b> + <a href="https://tauri.app">Tauri 2</a> · Windows i Linux · portable i instal·lable ·
  en català, castellà i anglès
</p>

---

## Què fa

- **Fotos** → troba totes les cares (també petites o llunyanes) i les tapa.
- **Vídeos** → cerca les cares a cada fotograma **fent servir tots els nuclis de la CPU**, les
  **segueix** encara que es moguin i omple els moments en què el detector les perd (de perfil,
  tapades un instant, mogudes). A més, **canvia la veu**.
- **Àudios** (notes de veu, entrevistes…) → canvia la veu.
- **Esborra les dades ocultes**: ubicació GPS, model del mòbil, data, autor…
- Arrossegues fitxers o carpetes senceres i s'analitzen l'un darrere l'altre, en cua. L'original
  no es toca: el resultat es desa com a `nom_anonimo.ext`.

| Opció | Valors |
|---|---|
| Cares | Pixelar · Difuminar · Tapar (oval negre) |
| Veu | Una altra persona · Greu · Aguda · Robot · Sense canvis |
| Cerca de cares | Ràpida · A fons (cares petites en vídeos grans, més lenta) |
| Abans de desar | Revisar · Desar directament |
| Desa a | Al costat de l'original · una altra carpeta |

## Revisió abans de desar

Quan una foto o un vídeo està analitzat, s'obre la pantalla de revisió amb tot el que Ombra ha
trobat:

- **Abans i després alhora**: arrossega la línia per comparar l'original amb el resultat, o
  canvia a veure només l'*Original* o només el *Resultat*.
- **Cada cara, amb la seva miniatura.** Tria quines es tapen i quines queden a la vista (la
  periodista, la persona que ha acceptat sortir…) amb un clic a la llista o a la mateixa imatge.
- **Tapa qualsevol altra cosa** arrossegant sobre la imatge: una matrícula, una acreditació, una
  pantalla, el número d'un portal… Als vídeos, cada zona afegida pot tapar tot el vídeo o només
  un tram (*Comença aquí* / *Acaba aquí*).
- **Línia de temps** (vídeos): mostra quan surt cada cara i què es tapa a cada moment. Prem una
  cara per anar-hi; avança fotograma a fotograma amb ← → (Maj + fletxa = un segon).
- **Com es tapa** es pot canviar a cada fitxer sense tocar la configuració general.

*Desa* aplica el que has decidit; si hi ha més fitxers esperant, s'obre el següent. Si a la
configuració tries **Desar directament**, es tapa tot el que es trobi sense preguntar: útil per a
lots grans. Amb diversos fitxers esperant, *Desa'ls tots* a la llista els desa d'un cop.

## Idiomes

Ombra està en **català**, **castellà** i **anglès**:

- **Instal·lador de Windows**: el primer que pregunta és l'idioma, i l'aplicació ja s'obre en aquest idioma.
- **Versions portables i .deb**: el primer cop que s'obre apareix una pantalla per triar l'idioma
  (suggereix el del sistema).
- Es pot canviar en qualsevol moment amb el selector de dalt a la dreta.
- L'eina de consola fa servir `--idioma ca|es|en` (o l'idioma del sistema).

## Descàrregues

A **[Releases](../../releases)**:

| Sistema | Instal·lable | Portable (no instal·la res) |
|---|---|---|
| **Windows 10/11** | `Ombra-x.y.z-Windows-Instalador.exe` | `Ombra-x.y.z-Windows-Portable.zip` |
| **Linux** (x64) | `Ombra-x.y.z-Linux-Instalador.deb` | `Ombra-x.y.z-Linux-Portable.AppImage` |

- **Windows portable**: descomprimeix el `.zip` on vulguis (també en un USB) i obre
  `Ombra.exe`. La configuració es desa a `Ombra-datos`, al costat: no deixa rastre a l'ordinador.
  Fa servir WebView2, que ja ve amb Windows 10 i 11.
- **Linux AppImage**: `chmod +x Ombra-*.AppImage` i doble clic.
- **Linux .deb**: `sudo apt install ./Ombra-*-Linux-Instalador.deb`

## Per què Rust i Tauri

| | Ombra (Rust + Tauri) | Una app típica amb Electron |
|---|---|---|
| Programa | ~10 MB | ~150 MB (inclou un Chromium sencer) |
| Memòria en repòs | ~40–80 MB | ~200–300 MB |
| Processament | codi natiu, tots els nuclis | JavaScript, un nucli |

La interfície fa servir el motor web que ja porta el sistema (WebView2 a Windows, WebKitGTK a Linux).
El detector de cares s'executa amb [tract](https://github.com/sonos/tract), ONNX en Rust pur:
no cal cap DLL i el model va incrustat a l'executable. L'únic extern és **ffmpeg**, que s'inclou
al costat del programa per llegir i desar vídeo i àudio (és la part que més ocupa de la descàrrega).

## Com funciona

**Cares.** [YuNet](https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet)
(OpenCV Zoo), un detector de cares petit i precís. Als vídeos es fa en dues passades:

1. S'analitza el vídeo (a 1280 px com a màxim, diversos fotogrames alhora en paral·lel) i se segueix
   cada cara d'un fotograma a l'altre. Els forats de fins a ~1,5 s en què no es detecta s'omplen
   interpolant, i es tapen uns quants fotogrames de més al principi i al final. *Millor tapar de
   més que de menys.*
2. Es torna a llegir el vídeo a resolució completa, es tapa el que s'ha decidit a la revisió i es desa
   en MP4 (H.264 + AAC).

El pixelat fa servir pocs quadrats per cara, de manera que no es pot reconstruir; el difuminat
també parteix d'un pixelat pel mateix motiu.

**Veu.** Una veu es reconeix pel **to** (greu o agut) i pel **timbre** (els formants, que depenen
de la forma de la gola i la boca). Ombra canvia tots dos **per separat**: el to, estirant
l'àudio amb WSOLA i remostrejant-lo; el timbre, deformant l'envolupant de l'espectre (cepstre) amb
un factor que, a més, varia lentament en el temps. Així no n'hi ha prou amb "desfer" un canvi de to
per recuperar la veu. La durada no canvia: l'àudio continua sincronitzat amb el vídeo.

## Desenvolupament

Necessites [Rust](https://rustup.rs) i la CLI de Tauri (`cargo install tauri-cli --version "^2"`).
A Linux, a més, les [dependències de Tauri](https://tauri.app/start/prerequisites/)
(`libwebkit2gtk-4.1-dev` i companyia).

```bash
# 1. Baixar el model de cares i ffmpeg (no van al repositori)
bash scripts/preparar.sh                                        # Linux
powershell -ExecutionPolicy Bypass -File scripts\preparar.ps1   # Windows

# 2. Provar i executar
cargo test -p ombra-motor --release   # proves del motor
cargo tauri dev                           # obre l'aplicació
cargo tauri build                         # crea l'instal·lador del sistema on siguis
```

Eina de consola, útil per a carpetes senceres o scripts:

```bash
cargo run --release --bin ombra-cli -- video.mp4 fotos/ --voz grave --efecto desenfocar --salida anonimitzats/ --idioma ca
```

### Estructura

```
motor/                   biblioteca en Rust amb tot el processament (sense interfície)
  src/detector.rs        YuNet: encaix 640x640, mosaics i descodificació
  src/modelo.rs          càrrega del model amb tract (incrustat a l'executable)
  src/seguimiento.rs     seguiment de cares i emplenat de forats
  src/revision.rs        revisió: resultat de l'anàlisi i pla (què es tapa i què no)
  src/imagen.rs          pixelar / difuminar / tapar
  src/voz.rs             anonimització de veu (WSOLA, remostreig, formants, FFT)
  src/ffmpeg.rs          lectura i escriptura de vídeo i àudio amb ffmpeg
  src/foto.rs            fotos (orientació EXIF, desar sense metadades)
  src/procesar.rs        fotos, vídeos i àudios de principi a fi (anàlisi en paral·lel)
  src/tipos.rs           tipus comuns i missatges d'error en els 3 idiomes
  src/bin/ombra-cli.rs  eina de consola
  tests/                 proves
src-tauri/               aplicació d'escriptori (Tauri 2): finestra, cua, configuració
  nsis/                  instal·lador: textos en català i desat de l'idioma triat
ui/                      interfície (HTML, CSS i JavaScript sense dependències)
  i18n.js                textos de la interfície en els 3 idiomes
scripts/preparar.*       baixada del model i de ffmpeg
```

### Afegir o corregir una traducció

- Interfície: `ui/i18n.js` (un bloc per idioma).
- Missatges d'error i diàlegs: crides a `tr(idioma, "català", "castellano", "English")` a
  `motor/src/tipos.rs` i `src-tauri/src/main.rs`.
- Instal·lador de Windows: `src-tauri/nsis/Catalan.nsh` (el castellà i l'anglès els porta Tauri).

## Publicar una versió

Les compilacions les fa GitHub Actions (`.github/workflows/compilar.yml`) a Windows i Linux.

1. Canvia la versió a `Cargo.toml` (`[workspace.package]`) i a `src-tauri/tauri.conf.json`.
2. `git commit -am "Versió 1.1.0"`
3. `git tag v1.1.0 && git push && git push --tags`

En uns minuts apareixen els 4 fitxers descarregables a **Releases**.

## Llicència

[MIT](LICENSE). Els components de tercers tenen les seves pròpies llicències: vegeu
[AVISOS-TERCERS.md](AVISOS-TERCERS.md).
