<p align="center">
  <img src="build/icon.png" width="112" alt="Icona d'Ombra">
</p>

<h1 align="center">Ombra</h1>

<div align="center">

[English](README.md) · [Castellano](README.es.md) · **Català**

</div>

<p align="center">
  <b>Ombra</b> anonimitza fotos, vídeos i àudios: troba i tapa les cares i el text (matrícules,
  cartells, documents), canvia la veu, tapa amb un xiulet els noms i telèfons dits en veu alta i
  esborra les dades ocultes. Abans de desar, veus exactament què es taparà i decideixes tu.<br>
  <b>Tot es processa al teu ordinador</b>: no es puja res a internet.
</p>

<p align="center">
  Fet amb <b>Rust</b> + <a href="https://tauri.app">Tauri 2</a> · Windows, Mac i Linux · portable i instal·lable ·
  en 7 idiomes
</p>

---

## Què fa

- **Fotos** → troba totes les cares (també petites o llunyanes) i tot el text escrit, i els tapa.
- **Vídeos** → cerca cares i text a cada fotograma **fent servir tots els nuclis de la CPU**, els
  **segueix** encara que es moguin i omple els moments en què el detector els perd (de perfil,
  tapats un instant, moguts). A més, **canvia la veu** i tapa amb un **xiulet** els noms, telèfons
  i adreces dits en veu alta.
- **Àudios** (notes de veu, entrevistes…) → canvia la veu i tapa les dades personals que es diuen.
- **Esborra les dades ocultes**: ubicació GPS, model del mòbil, data, autor…
- Arrossegues fitxers o carpetes senceres i s'analitzen l'un darrere l'altre, en cua. L'original
  no es toca: el resultat es desa com a `nom_anonimo.ext`.

| Opció | Valors |
|---|---|
| Cares | Pixelar · Difuminar · Tapar (oval negre) |
| Veu | Una altra persona · Greu · Aguda · Robot · Sense canvis |
| Cerca de cares | Ràpida · A fons (cares petites en vídeos grans, més lenta) |
| Text | Tapar (matrícules, cartells, documents, pantalles…) · No tapar |
| Dades dites en veu alta | Xiulet · Silenci · No tocar |
| Abans de desar | Revisar · Desar directament |
| Desa a | Al costat de l'original · una altra carpeta |
| Qualitat *(més opcions)* | Normal · Alta · Fitxer petit (per enviar per missatge o correu) |
| Targeta gràfica *(més opcions)* | Fer-la servir (la veu es transcriu i els vídeos es desen més de pressa) · No |
| Sensibilitat *(més opcions)* | Baixa (menys requadres equivocats) · Normal · Alta (troba més cares) |
| Transcripció *(més opcions)* | Bàsica (inclosa) · Precisa (es baixa un cop, 190 MB; entén millor els noms i el català) |
| Idioma del que es diu *(més opcions)* | Detectar · Català · Castellano · English · Euskara · Français · Galego · Português |
| Buscar actualitzacions *(més opcions)* | Sí · No |

## Formats

| | Obre | Desa com a |
|---|---|---|
| Fotos | JPG, PNG, WebP, TIFF, BMP, **HEIC/HEIF** (iPhone), AVIF | el mateix format; HEIC i AVIF com a JPG |
| Vídeos | MP4, MOV, MKV, AVI, WebM, WMV, 3GP, MTS, MPG, **GIF animats** | MP4 (H.264 + AAC); els GIF com a GIF |
| Àudios | MP3, WAV, M4A, AAC, OGG, Opus, FLAC, WMA, AMR | el mateix format (o M4A) |

D'un vídeo només es conserva la primera pista d'àudio, i les pistes de subtítols es treuen (poden
contenir noms). Quan passa, Ombra ho diu a la revisió i en acabar.

Els vídeos HDR (els que graven per defecte l'iPhone i molts Android, també en Dolby Vision) es desen
en color normal (SDR), perquè es vegin bé en qualsevol pantalla i programa, sense quedar grisos i
apagats. Les fotos i els vídeos fets amb el mòbil en vertical o del revés es desen drets.

## Revisió abans de desar

Quan un fitxer està analitzat, s'obre la pantalla de revisió amb tot el que Ombra ha trobat:

- **Abans i després alhora**: arrossega la línia per comparar l'original amb el resultat, o
  canvia a veure només l'*Original* o només el *Resultat*.
- **Cada cara i cada text, amb la seva miniatura.** Tria quins es tapen i quins queden a la vista
  (la periodista, el nom d'una botiga que no importa…) amb un clic a la llista o a la mateixa
  imatge.
- **Tapa qualsevol altra cosa** arrossegant sobre la imatge: un tatuatge, un uniforme, un objecte…
  Les zones es poden moure arrossegant-les, i també amb el teclat: *Afegeix una zona* en posa una al
  mig, les fletxes la mouen, <kbd>Alt</kbd> + fletxes en canvien la mida i <kbd>Supr</kbd> la treu.
  Als vídeos, cada zona afegida pot tapar tot el vídeo o només un tram (*Comença aquí* / *Acaba
  aquí*), i pot **seguir el moviment** del que hi ha a sota (una matrícula que passa, algú que
  camina).
- **Unir cares**: si la mateixa persona surt dues vegades i apareix com dues cares, s'uneixen i es
  decideix un sol cop.
- **El que es diu**, paraula a paraula, amb les suggerides ja marcades. Prem una paraula per
  tapar-la o deixar-la. Als vídeos se subratlla la paraula que es diu a cada moment.
- **Escolta** abans de desar: reprodueix el so *com quedarà* (amb la veu canviada i els xiulets) o
  l'*original*. Comença a l'última paraula que hagis premut, i es ressalta la paraula que sona.
- **Línia de temps** (vídeos): mostra quan surt cada cara i cada text, què es tapa i quan hi ha un
  xiulet. Prem una cara per anar-hi; avança fotograma a fotograma amb ← → (Maj + fletxa = un segon).
- **Com es tapa** es pot canviar a cada fitxer sense tocar la configuració general.

El que decideixes es va desant: si tanques Ombra amb fitxers a mitges o pendents de revisar, quan
el tornis a obrir encara hi són. Els àudios s'obren directament en el que es diu. *Desa* aplica el que has decidit; si hi ha més
fitxers esperant, s'obre el següent. Si a la configuració tries **Desar directament**, es tapa tot
el que es trobi i totes les paraules suggerides sense preguntar: útil per a lots grans. Amb
diversos fitxers esperant, *Desa'ls tots* a la llista els desa d'un cop.

## Informe

Quan un fitxer està acabat, **Informe** mostra què se li ha fet:

- **Dades ocultes que tenia l'original**: ubicació (GPS), model del mòbil o la càmera, data, autor,
  números de sèrie, una còpia petita de la foto sense tapar dins del fitxer…
- **Comprovació**: Ombra torna a llegir el fitxer desat i confirma que ja no en queda cap.
- **Què s'ha tapat**: cares, textos, zones, paraules amb xiulet, veu canviada i pistes tretes.

L'informe només diu quin tipus de dades hi havia, mai el seu contingut. Es pot copiar o desar com a
fitxer de text, per exemple per deixar constància de la feina.

## Accessibilitat

El botó d'accessibilitat de dalt a la dreta (o <kbd>F1</kbd>) obre:

- **Tema**: el del sistema, clar o fosc.
- **Mida del text**: normal, gran o molt gran (s'amplia tota la finestra).
- **Contrast alt**: blanc i negre, amb vores i marques de focus més gruixudes.
- **Animacions**: les del sistema, o reduïdes (cap).
- **Avís en acabar**: una notificació del sistema quan acaba la cua, si Ombra no està al davant.

Tot es pot fer servir amb el teclat (<kbd>Ctrl</kbd>+<kbd>O</kbd> triar fitxers,
<kbd>Ctrl</kbd>+<kbd>⇧</kbd>+<kbd>O</kbd> triar carpeta, <kbd>Ctrl</kbd>+<kbd>↵</kbd> desar a la
revisió, <kbd>Esc</kbd> tancar; a la revisió també s'hi afegeixen, mouen i treuen zones) i amb lectors de pantalla: cada control té nom, les barres de progrés
diuen per on va cada fitxer i Ombra avisa quan un acaba, dona error o està llest per revisar.

## Idiomes

Ombra està en **català**, **castellà**, **anglès**, **basc**, **francès**, **gallec** i **portuguès**:

- **Instal·lador de Windows**: el primer que pregunta és l'idioma, i l'aplicació ja s'obre en aquest idioma.
- **Versions portables i .deb**: el primer cop que s'obre apareix una pantalla per triar l'idioma
  (suggereix el del sistema).
- Es pot canviar en qualsevol moment amb el selector de dalt a la dreta.

## Descàrregues

A **[Releases](../../releases)**:

| Sistema | Instal·lable | Portable (no instal·la res) |
|---|---|---|
| **Windows 10/11** | `Ombra-x.y.z-Windows-Instalador.exe` | `Ombra-x.y.z-Windows-Portable.zip` |
| **Linux** (x64) | `Ombra-x.y.z-Linux-Instalador.deb` | `Ombra-x.y.z-Linux-Portable.AppImage` |
| **Mac** (Apple Silicon: M1 i posteriors) | `Ombra-x.y.z-Mac-AppleSilicon.dmg` | — |
| **Mac** (Intel) | `Ombra-x.y.z-Mac-Intel.dmg` | — |

- **Windows portable**: descomprimeix el `.zip` on vulguis (també en un USB) i obre
  `Ombra.exe`. La configuració es desa a `Ombra-datos`, al costat: no deixa rastre a l'ordinador.
  Deixa `ombra-whisper.bin` (el model de veu) a la mateixa carpeta.
  Fa servir WebView2, que ja ve amb Windows 10 i 11.
- **Linux AppImage**: `chmod +x Ombra-*.AppImage` i doble clic.
- **Linux .deb**: `sudo apt install ./Ombra-*-Linux-Instalador.deb`
- **Mac**: obre el `.dmg` i arrossega Ombra a Aplicacions. Com que no està signat per Apple, el
  primer cop macOS no deixa obrir-lo: ves a *Configuració del Sistema → Privadesa i seguretat* i
  prem *Obre igualment*.

**Des de l'explorador de fitxers:** a Windows, el botó dret sobre una foto, un vídeo, un àudio o una
carpeta té *Anonimitza amb Ombra* (a Windows 11, dins de *Mostra més opcions*). A Mac i Linux, Ombra
apareix a *Obre amb*.

**Actualitzacions:** en obrir-se, Ombra mira a GitHub si hi ha una versió nova i avisa. L'instal·lador
de Windows, el Mac i l'AppImage s'actualitzen sols amb un clic; les versions portables i el `.deb`
porten a la pàgina de descàrregues. Es pot desactivar a *Més opcions*.

## Per què Rust i Tauri

| | Ombra (Rust + Tauri) | Una app típica amb Electron |
|---|---|---|
| Programa | ~15 MB | ~150 MB (inclou un Chromium sencer) |
| Memòria en repòs | ~40–80 MB | ~200–300 MB |
| Processament | codi natiu, tots els nuclis | JavaScript, un nucli |

La interfície fa servir el motor web que ja porta el sistema (WebView2 a Windows, WebKit a Mac, WebKitGTK a Linux).
Els detectors de cares i de text s'executen amb [tract](https://github.com/sonos/tract), ONNX en
Rust pur: no cal cap DLL i els models van incrustats a l'executable. La veu es transcriu amb
[whisper.cpp](https://github.com/ggml-org/whisper.cpp), compilat dins del programa. Al costat hi
van dues peces: el **model de veu de Whisper** (~80 MB) i **ffmpeg**, per llegir i desar vídeo i
àudio. L'ffmpeg d'Ombra es compila només amb el que fa servir (els formats que obre i desa, H.264,
MP3, Opus, AV1 i la compressió amb targeta gràfica): ~18 MB en lloc dels ~180 MB habituals.

## Com funciona

**Cares.** [YuNet](https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet)
(OpenCV Zoo), un detector de cares petit i precís. Als vídeos es fa en dues passades:

1. S'analitza el vídeo (a 1280 px com a màxim, diversos fotogrames alhora en paral·lel) i se segueix
   cada cara d'un fotograma a l'altre. Els forats de fins a ~1,5 s en què no es detecta s'omplen
   interpolant, i es tapen uns quants fotogrames de més al principi i al final. *Millor tapar de
   més que de menys.*
2. Es torna a llegir el vídeo a resolució completa, es tapa el que s'ha decidit a la revisió i es desa
   en MP4 (H.264 + AAC). Si hi ha una targeta gràfica que sàpiga comprimir vídeo (NVIDIA NVENC, o
   AMD AMF a Windows), es fa servir; si falla, continua el processador sense perdre res.

El pixelat fa servir pocs quadrats per cara, de manera que no es pot reconstruir; el difuminat
també parteix d'un pixelat pel mateix motiu.

**Veu.** Una veu es reconeix pel **to** (greu o agut) i pel **timbre** (els formants, que depenen
de la forma de la gola i la boca). Ombra canvia tots dos **per separat**: el to, estirant
l'àudio amb WSOLA i remostrejant-lo; el timbre, deformant l'envolupant de l'espectre (cepstre) amb
un factor que, a més, varia lentament en el temps. Així no n'hi ha prou amb "desfer" un canvi de to
per recuperar la veu. La durada no canvia: l'àudio continua sincronitzat amb el vídeo.

**Text.** [PP-OCRv3](https://github.com/opencv/opencv_zoo/tree/main/models/text_detection_ppocr)
(PaddleOCR, via OpenCV Zoo) troba on hi ha text escrit; no el llegeix, només el marca per tapar-lo.
Als vídeos el cerca dues vegades per segon i el segueix com les cares. El text es tapa amb un
rectangle sencer, en quadres de mitja lletra d'alt, perquè no es pugui llegir.

**Dades personals dites en veu alta.** L'àudio es transcriu al teu ordinador amb
[Whisper](https://github.com/openai/whisper) (el model «base», que entén català, castellà, anglès i
molts idiomes més), paraula a paraula i amb el moment en què es diu cadascuna. Es marquen les que
semblen dades personals: noms, números (telèfons, DNI, portals), correus i el que ve després de «em
dic» o «carrer». En desar, aquests moments es tapen amb un xiulet o amb silenci, després de
canviar la veu.

Si hi ha targeta gràfica, la transcripció la fa servir: Vulkan a Windows i Linux (NVIDIA, AMD o
Intel, també les integrades) i Metal a Mac. Va unes quantes vegades més de pressa, sobretot amb el
model precís. Si no n'hi ha cap que serveixi, o s'ha desactivat a «Més opcions», es fa amb el
processador i el resultat és el mateix. A «Més opcions», sota «Targeta gràfica», es veu amb quina
es transcriu.

## Llicència

[MIT](LICENSE). Els components de tercers tenen les seves pròpies llicències: vegeu
[AVISOS-TERCERS.md](AVISOS-TERCERS.md).
