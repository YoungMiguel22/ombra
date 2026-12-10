; Ganchos del instalador de Windows (NSIS).
; - Guarda el idioma elegido en el asistente (código LANGID: 1027 català,
;   1034 castellano, 1033 English, 1069 euskara, 1036 français, 1110 galego,
;   2070 português) para que Ombra se abra en ese idioma.
; - Añade "Anonimizar con Ombra" al menú del botón derecho de las fotos, los
;   vídeos, los audios y las carpetas (en Windows 11, en "Mostrar más opciones").

!macro OmbraMenuAlta CLAVE
  WriteRegStr HKCU "Software\Classes\${CLAVE}\shell\Ombra" "" "$R9"
  WriteRegStr HKCU "Software\Classes\${CLAVE}\shell\Ombra" "Icon" "$INSTDIR\${MAINBINARYNAME}.exe,0"
  WriteRegStr HKCU "Software\Classes\${CLAVE}\shell\Ombra\command" "" '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'
!macroend

!macro OmbraMenuBaja CLAVE
  DeleteRegKey HKCU "Software\Classes\${CLAVE}\shell\Ombra"
!macroend

!macro NSIS_HOOK_POSTINSTALL
  Push $0
  FileOpen $0 "$INSTDIR\idioma-instalador.txt" w
  FileWrite $0 "$LANGUAGE"
  FileClose $0
  Pop $0

  ; texto del menú en el idioma del instalador
  StrCpy $R9 "Anonymize with Ombra"
  StrCmp $LANGUAGE 1027 0 +2
    StrCpy $R9 "Anonimitza amb Ombra"
  StrCmp $LANGUAGE 1034 0 +2
    StrCpy $R9 "Anonimizar con Ombra"
  StrCmp $LANGUAGE 1069 0 +2
    StrCpy $R9 "Anonimizatu Ombrarekin"
  StrCmp $LANGUAGE 1036 0 +2
    StrCpy $R9 "Anonymiser avec Ombra"
  StrCmp $LANGUAGE 1110 0 +2
    StrCpy $R9 "Anonimizar con Ombra"
  StrCmp $LANGUAGE 2070 0 +2
    StrCpy $R9 "Anonimizar com o Ombra"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.jpg"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.jpeg"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.png"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.webp"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.tif"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.tiff"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.bmp"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.heic"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.heif"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.avif"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.mp4"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.mov"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.m4v"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.mkv"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.avi"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.webm"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.wmv"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.3gp"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.mts"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.m2ts"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.mpg"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.mpeg"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.gif"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.mp3"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.wav"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.m4a"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.aac"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.ogg"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.opus"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.flac"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.wma"
  !insertmacro OmbraMenuAlta "SystemFileAssociations\.amr"
  !insertmacro OmbraMenuAlta "Directory"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  Delete "$INSTDIR\idioma-instalador.txt"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.jpg"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.jpeg"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.png"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.webp"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.tif"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.tiff"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.bmp"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.heic"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.heif"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.avif"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.mp4"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.mov"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.m4v"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.mkv"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.avi"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.webm"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.wmv"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.3gp"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.mts"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.m2ts"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.mpg"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.mpeg"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.gif"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.mp3"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.wav"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.m4a"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.aac"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.ogg"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.opus"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.flac"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.wma"
  !insertmacro OmbraMenuBaja "SystemFileAssociations\.amr"
  !insertmacro OmbraMenuBaja "Directory"
!macroend
