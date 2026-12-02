; Ganchos del instalador de Windows (NSIS).
; Guarda el idioma elegido en el asistente (código LANGID: 1027 català,
; 1034 castellano, 1033 English) para que Ombra se abra en ese idioma.

!macro NSIS_HOOK_POSTINSTALL
  Push $0
  FileOpen $0 "$INSTDIR\idioma-instalador.txt" w
  FileWrite $0 "$LANGUAGE"
  FileClose $0
  Pop $0
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  Delete "$INSTDIR\idioma-instalador.txt"
!macroend
