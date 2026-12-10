//! Textos de Ombra (los de Rust) en galego, euskara, français y português.
//!
//! `tr(idioma, ca, es, en)` lleva el catalán, el castellano y el inglés; para
//! los otros idiomas busca aquí el texto en castellano. Una prueba comprueba
//! que no falta ninguno (`motor/tests/traducciones.rs`).

/// ¿Está traducido este texto en castellano a los otros idiomas?
pub fn traducido(es: &str) -> bool {
    OTROS.iter().any(|(clave, t)| *clave == es && t.iter().all(|x| !x.is_empty()))
}

/// (texto en castellano, [galego, euskara, français, português])
pub static OTROS: &[(&str, [&str; 4])] = &[
    (
        "caras",
        [
            "caras",
            "aurpegiak",
            "visages",
            "rostos",
        ],
    ),
    (
        "transcribiendo",
        [
            "transcribindo",
            "transkribatzen",
            "transcription",
            "a transcrever",
        ],
    ),
    (
        "revisión",
        [
            "revisión",
            "berrikuspena",
            "vérification",
            "revisão",
        ],
    ),
    (
        "voz",
        [
            "voz",
            "ahotsa",
            "voix",
            "voz",
        ],
    ),
    (
        "guardando",
        [
            "gardando",
            "gordetzen",
            "enregistrement",
            "a guardar",
        ],
    ),
    (
        "listo",
        [
            "listo",
            "prest",
            "terminé",
            "pronto",
        ],
    ),
    (
        "cancelado",
        [
            "cancelado",
            "utzita",
            "annulé",
            "cancelado",
        ],
    ),
    (
        "falta el valor de",
        [
            "falta o valor de",
            "balioa falta da:",
            "valeur manquante pour",
            "falta o valor de",
        ],
    ),
    (
        "La voz se transcribe con",
        [
            "A voz transcríbese con",
            "Ahotsa honekin transkribatzen da",
            "La voix est transcrite avec",
            "A voz é transcrita com",
        ],
    ),
    (
        "Aviso: no se encuentra el modelo de Whisper; no se pitarán datos personales dichos en voz alta.",
        [
            "Aviso: non se atopa o modelo de Whisper; non se taparán os datos persoais ditos en voz alta.",
            "Abisua: ez da Whisper eredua aurkitu; ez dira ozen esandako datu pertsonalak estaliko.",
            "Avertissement : modèle Whisper introuvable ; les données personnelles dites à voix haute ne seront pas masquées.",
            "Aviso: o modelo do Whisper não foi encontrado; os dados pessoais ditos em voz alta não serão tapados.",
        ],
    ),
    (
        "ATENCIÓN: aún tiene datos ocultos:",
        [
            "ATENCIÓN: aínda ten datos ocultos:",
            "KONTUZ: datu ezkutuak ditu oraindik:",
            "ATTENTION : contient encore des données cachées :",
            "ATENÇÃO: ainda tem dados ocultos:",
        ],
    ),
    (
        "datos ocultos borrados:",
        [
            "datos ocultos borrados:",
            "datu ezkutuak ezabatuta:",
            "données cachées supprimées :",
            "dados ocultos apagados:",
        ],
    ),
    (
        "valor no válido para",
        [
            "valor non válido para",
            "balio baliogabea:",
            "valeur non valide pour",
            "valor inválido para",
        ],
    ),
    (
        "Uso: ombra-cli ARCHIVOS_O_CARPETAS... [opciones]\n\n  --voz neutra|grave|aguda|robot|ninguna   cambio de voz (por defecto: neutra)\n  --efecto pixelar|desenfocar|negro        cómo se tapan las caras (por defecto: pixelar)\n  --precision normal|alta                  alta = encuentra caras pequeñas en vídeos (más lento)\n  --texto si|no                            tapar también el texto: matrículas, carteles... (por defecto: si)\n  --pitido pitido|silencio|ninguno         datos personales dichos en voz alta (por defecto: pitido)\n  --idioma-voz auto|ca|es|en|eu|fr|gl|pt   idioma de lo que se dice (por defecto: auto)\n  --calidad normal|alta|reducida           calidad de lo que se guarda (reducida = archivos pequeños)\n  --gpu si|no                              usar la tarjeta gráfica: transcribir y guardar vídeo (por defecto: si)\n  --salida CARPETA                         dónde se guarda (por defecto: junto al original)\n  --confianza 0.45                         más bajo = encuentra más caras\n  --idioma ca|es|en|eu|fr|gl|pt            idioma de los mensajes",
        [
            "Uso: ombra-cli FICHEIROS_OU_CARTAFOLES... [opcións]\n\n  --voz neutra|grave|aguda|robot|ninguna   cambio de voz (por defecto: neutra)\n  --efecto pixelar|desenfocar|negro        como se tapan as caras (por defecto: pixelar)\n  --precision normal|alta                  alta = atopa caras pequenas nos vídeos (máis lento)\n  --texto si|no                            tapar tamén o texto: matrículas, carteis... (por defecto: si)\n  --pitido pitido|silencio|ninguno         datos persoais ditos en voz alta (por defecto: pitido)\n  --idioma-voz auto|ca|es|en|eu|fr|gl|pt   idioma do que se di (por defecto: auto)\n  --calidad normal|alta|reducida           calidade do que se garda (reducida = ficheiros pequenos)\n  --gpu si|no                              usar a tarxeta gráfica: transcribir e gardar vídeo (por defecto: si)\n  --salida CARTAFOL                        onde se garda (por defecto: xunto ao orixinal)\n  --confianza 0.45                         máis baixo = atopa máis caras\n  --idioma ca|es|en|eu|fr|gl|pt            idioma das mensaxes",
            "Erabilera: ombra-cli FITXATEGIAK_EDO_KARPETAK... [aukerak]\n\n  --voz neutra|grave|aguda|robot|ninguna   ahots-aldaketa (lehenetsia: neutra = beste pertsona bat)\n  --efecto pixelar|desenfocar|negro        nola estaltzen diren aurpegiak (lehenetsia: pixelar)\n  --precision normal|alta                  alta = bideoetako aurpegi txikiak aurkitzen ditu (motelago)\n  --texto si|no                            testua ere estali: matrikulak, kartelak... (lehenetsia: si)\n  --pitido pitido|silencio|ninguno         ozen esandako datu pertsonalak (lehenetsia: pitido = txistua)\n  --idioma-voz auto|ca|es|en|eu|fr|gl|pt   esaten denaren hizkuntza (lehenetsia: auto)\n  --calidad normal|alta|reducida           gordetakoaren kalitatea (reducida = fitxategi txikiak)\n  --gpu si|no                              txartel grafikoa erabili: transkribatu eta bideoa gorde (lehenetsia: si)\n  --salida KARPETA                         non gordetzen den (lehenetsia: jatorrizkoaren ondoan)\n  --confianza 0.45                         baxuagoa = aurpegi gehiago aurkitzen ditu\n  --idioma ca|es|en|eu|fr|gl|pt            mezuen hizkuntza",
            "Utilisation : ombra-cli FICHIERS_OU_DOSSIERS... [options]\n\n  --voz neutra|grave|aguda|robot|ninguna   changement de voix (par défaut : neutra = une autre personne)\n  --efecto pixelar|desenfocar|negro        comment masquer les visages (par défaut : pixelar = pixeliser)\n  --precision normal|alta                  alta = trouve les petits visages dans les vidéos (plus lent)\n  --texto si|no                            masquer aussi le texte : plaques, panneaux... (par défaut : si)\n  --pitido pitido|silencio|ninguno         données personnelles dites à voix haute : bip, silence ou rien (par défaut : pitido)\n  --idioma-voz auto|ca|es|en|eu|fr|gl|pt   langue parlée (par défaut : auto)\n  --calidad normal|alta|reducida           qualité de ce qui est enregistré (reducida = petits fichiers)\n  --gpu si|no                              utiliser la carte graphique : transcription et enregistrement vidéo (par défaut : si)\n  --salida DOSSIER                         où enregistrer (par défaut : à côté de l'original)\n  --confianza 0.45                         plus bas = trouve plus de visages\n  --idioma ca|es|en|eu|fr|gl|pt            langue des messages",
            "Utilização: ombra-cli FICHEIROS_OU_PASTAS... [opções]\n\n  --voz neutra|grave|aguda|robot|ninguna   alteração da voz (predefinição: neutra = outra pessoa)\n  --efecto pixelar|desenfocar|negro        como se tapam os rostos (predefinição: pixelar = pixelizar)\n  --precision normal|alta                  alta = encontra rostos pequenos nos vídeos (mais lento)\n  --texto si|no                            tapar também o texto: matrículas, cartazes... (predefinição: si)\n  --pitido pitido|silencio|ninguno         dados pessoais ditos em voz alta: apito, silêncio ou nada (predefinição: pitido)\n  --idioma-voz auto|ca|es|en|eu|fr|gl|pt   idioma falado (predefinição: auto)\n  --calidad normal|alta|reducida           qualidade do que se guarda (reducida = ficheiros pequenos)\n  --gpu si|no                              usar a placa gráfica: transcrever e guardar vídeo (predefinição: si)\n  --salida PASTA                           onde se guarda (predefinição: junto ao original)\n  --confianza 0.45                         mais baixo = encontra mais rostos\n  --idioma ca|es|en|eu|fr|gl|pt            idioma das mensagens",
        ],
    ),
    (
        "ubicación",
        [
            "localización",
            "kokapena",
            "position",
            "localização",
        ],
    ),
    (
        "móvil o cámara",
        [
            "móbil ou cámara",
            "mugikorra edo kamera",
            "téléphone ou appareil photo",
            "telemóvel ou câmara",
        ],
    ),
    (
        "fecha",
        [
            "data",
            "data",
            "date",
            "data",
        ],
    ),
    (
        "autor",
        [
            "autor",
            "egilea",
            "auteur",
            "autor",
        ],
    ),
    (
        "programa",
        [
            "programa",
            "programa",
            "logiciel",
            "programa",
        ],
    ),
    (
        "comentarios",
        [
            "comentarios",
            "iruzkinak",
            "commentaires",
            "comentários",
        ],
    ),
    (
        "números de serie",
        [
            "números de serie",
            "serie-zenbakiak",
            "numéros de série",
            "números de série",
        ],
    ),
    (
        "miniatura",
        [
            "miniatura",
            "miniatura",
            "miniature",
            "miniatura",
        ],
    ),
    (
        "otros",
        [
            "outros",
            "besteak",
            "autres",
            "outros",
        ],
    ),
    (
        "Cancelado",
        [
            "Cancelado",
            "Utzita",
            "Annulé",
            "Cancelado",
        ],
    ),
    (
        "No se encuentra ffmpeg (debería estar junto al programa)",
        [
            "Non se atopa ffmpeg (debería estar xunto ao programa)",
            "Ez da ffmpeg aurkitu (programaren ondoan egon beharko luke)",
            "ffmpeg introuvable (il devrait se trouver à côté du programme)",
            "O ffmpeg não foi encontrado (devia estar junto ao programa)",
        ],
    ),
    (
        "Formato no compatible",
        [
            "Formato non compatible",
            "Formatu bateraezina",
            "Format non pris en charge",
            "Formato não suportado",
        ],
    ),
    (
        "No se pudo abrir el archivo (quizá está dañado)",
        [
            "Non se puido abrir o ficheiro (quizais está danado)",
            "Ezin izan da fitxategia ireki (agian hondatuta dago)",
            "Impossible d'ouvrir le fichier (il est peut-être endommagé)",
            "Não foi possível abrir o ficheiro (talvez esteja danificado)",
        ],
    ),
    (
        "No se pudo guardar el resultado",
        [
            "Non se puido gardar o resultado",
            "Ezin izan da emaitza gorde",
            "Impossible d'enregistrer le résultat",
            "Não foi possível guardar o resultado",
        ],
    ),
    (
        "Error del detector de caras",
        [
            "Erro do detector de caras",
            "Aurpegi-detektagailuaren errorea",
            "Erreur du détecteur de visages",
            "Erro do detetor de rostos",
        ],
    ),
    (
        "Error",
        [
            "Erro",
            "Errorea",
            "Erreur",
            "Erro",
        ],
    ),
    (
        "listos",
        [
            "listos",
            "prest",
            "terminés",
            "prontos",
        ],
    ),
    (
        "para revisar",
        [
            "para revisar",
            "berrikusteko",
            "à vérifier",
            "para rever",
        ],
    ),
    (
        "con error",
        [
            "con erro",
            "errorearekin",
            "en erreur",
            "com erro",
        ],
    ),
    (
        "Ombra: hay archivos para revisar",
        [
            "Ombra: hai ficheiros para revisar",
            "Ombra: berrikusteko fitxategiak daude",
            "Ombra : des fichiers sont à vérifier",
            "Ombra: há ficheiros para rever",
        ],
    ),
    (
        "Ombra ha terminado",
        [
            "Ombra rematou",
            "Ombrak amaitu du",
            "Ombra a terminé",
            "O Ombra terminou",
        ],
    ),
    (
        "Elige fotos, vídeos o audios",
        [
            "Escolle fotos, vídeos ou audios",
            "Aukeratu argazkiak, bideoak edo audioak",
            "Choisissez des photos, des vidéos ou des audios",
            "Escolha fotos, vídeos ou áudios",
        ],
    ),
    (
        "Fotos, vídeos y audios",
        [
            "Fotos, vídeos e audios",
            "Argazkiak, bideoak eta audioak",
            "Photos, vidéos et audios",
            "Fotos, vídeos e áudios",
        ],
    ),
    (
        "Elige una carpeta para anonimizar todo lo que tenga",
        [
            "Escolle un cartafol para anonimizar todo o que teña",
            "Aukeratu karpeta bat, barruan duen guztia anonimizatzeko",
            "Choisissez un dossier pour anonymiser tout son contenu",
            "Escolha uma pasta para anonimizar tudo o que tiver",
        ],
    ),
    (
        "informe",
        [
            "informe",
            "txostena",
            "rapport",
            "relatorio",
        ],
    ),
    (
        "Guardar el informe",
        [
            "Gardar o informe",
            "Gorde txostena",
            "Enregistrer le rapport",
            "Guardar o relatório",
        ],
    ),
    (
        "Texto",
        [
            "Texto",
            "Testua",
            "Texte",
            "Texto",
        ],
    ),
    (
        "¿Dónde guardo los archivos anonimizados?",
        [
            "Onde gardo os ficheiros anonimizados?",
            "Non gorde ditut fitxategi anonimizatuak?",
            "Où enregistrer les fichiers anonymisés ?",
            "Onde guardo os ficheiros anonimizados?",
        ],
    ),
];
