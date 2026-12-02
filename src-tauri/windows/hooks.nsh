; Installateur Windows : icônes des fichiers audio (une couleur par format).
; Les associations elles-mêmes sont déclarées dans tauri.conf.json (une par format,
; classe « DJLibraryManager.<ext> »). Ici, après l'installation, chaque classe reçoit
; son icône (dossier « filetypes » installé avec l'application) et l'application est
; ajoutée à la liste « Ouvrir avec » du format, sans retirer les autres applications.

!macro DJLM_FILETYPE EXT ICO
  WriteRegStr SHCTX "Software\Classes\DJLibraryManager.${EXT}\DefaultIcon" "" "$INSTDIR\filetypes\${ICO}.ico"
  WriteRegStr SHCTX "Software\Classes\.${EXT}\OpenWithProgids" "DJLibraryManager.${EXT}" ""
!macroend

!macro DJLM_FILETYPE_REMOVE EXT
  DeleteRegValue SHCTX "Software\Classes\.${EXT}\OpenWithProgids" "DJLibraryManager.${EXT}"
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro DJLM_FILETYPE "mp3" "mp3"
  !insertmacro DJLM_FILETYPE "wav" "wav"
  !insertmacro DJLM_FILETYPE "flac" "flac"
  !insertmacro DJLM_FILETYPE "aif" "aiff"
  !insertmacro DJLM_FILETYPE "aiff" "aiff"
  !insertmacro DJLM_FILETYPE "m4a" "m4a"
  !insertmacro DJLM_FILETYPE "ogg" "ogg"
  !insertmacro DJLM_FILETYPE "opus" "opus"
  ; Prévient l'Explorateur : les nouvelles icônes s'affichent tout de suite.
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  !insertmacro DJLM_FILETYPE_REMOVE "mp3"
  !insertmacro DJLM_FILETYPE_REMOVE "wav"
  !insertmacro DJLM_FILETYPE_REMOVE "flac"
  !insertmacro DJLM_FILETYPE_REMOVE "aif"
  !insertmacro DJLM_FILETYPE_REMOVE "aiff"
  !insertmacro DJLM_FILETYPE_REMOVE "m4a"
  !insertmacro DJLM_FILETYPE_REMOVE "ogg"
  !insertmacro DJLM_FILETYPE_REMOVE "opus"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend
