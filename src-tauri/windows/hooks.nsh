; Installateur Windows de Noise.
;
; 1. Icônes des fichiers audio (une couleur par format). Les associations elles-mêmes sont
;    déclarées dans tauri.conf.json (une par format, classe « Noise.<ext> »). Ici, après
;    l'installation, chaque classe reçoit son icône (dossier « filetypes » installé avec
;    l'application) et l'application est ajoutée à la liste « Ouvrir avec » du format, sans
;    retirer les autres applications.
;
; 2. Passage de « DJ Library Manager » à « Noise » (0.9.38, D-919). Le nouveau nom installe
;    l'application dans un nouveau dossier : l'ancienne serait restée installée à côté, et une
;    mise à jour automatique ne crée pas de raccourci. Donc, si l'ancienne application est
;    trouvée : les raccourcis « Noise » sont créés là où l'ancienne en avait (menu Démarrer
;    toujours, Bureau si elle y était), puis l'ancienne est désinstallée sans questions.
;    Ses données (bibliothèque, réglages, historique) ne sont jamais effacées : elles sont
;    rangées sous l'identifiant de l'application, inchangé, et la désinstallation silencieuse
;    ne coche pas « supprimer les données ». Aucun fichier audio n'est concerné.

!define NOISE_OLD_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\DJ Library Manager"

!macro NOISE_FILETYPE EXT ICO
  WriteRegStr SHCTX "Software\Classes\Noise.${EXT}\DefaultIcon" "" "$INSTDIR\filetypes\${ICO}.ico"
  WriteRegStr SHCTX "Software\Classes\.${EXT}\OpenWithProgids" "Noise.${EXT}" ""
!macroend

!macro NOISE_FILETYPE_REMOVE EXT
  DeleteRegValue SHCTX "Software\Classes\.${EXT}\OpenWithProgids" "Noise.${EXT}"
!macroend

; Après le retrait de l'ancienne application, son désinstalleur a remis l'ancienne valeur
; par défaut du format : elle redevient « Noise.<ext> », et la valeur à remettre plus tard
; (si Noise est désinstallée) est celle d'avant DJ Library Manager.
!macro NOISE_REASSOC EXT
  ReadRegStr $R6 SHCTX "Software\Classes\.${EXT}" ""
  ${If} $R6 != "Noise.${EXT}"
    WriteRegStr SHCTX "Software\Classes\.${EXT}" "Noise.${EXT}_backup" "$R6"
    WriteRegStr SHCTX "Software\Classes\.${EXT}" "" "Noise.${EXT}"
  ${EndIf}
  DeleteRegValue SHCTX "Software\Classes\.${EXT}" "DJLibraryManager.${EXT}_backup"
!macroend

; Retire l'ancienne « DJ Library Manager » d'une racine du registre (HKCU ou HKLM).
!macro NOISE_REMOVE_OLD ROOT
  ReadRegStr $R7 ${ROOT} "${NOISE_OLD_KEY}" "InstallLocation"
  ${If} $R7 != ""
    ; L'adresse est rangée entre guillemets.
    StrCpy $R8 $R7 1
    ${If} $R8 == '"'
      StrCpy $R7 $R7 "" 1
      StrCpy $R7 $R7 -1
    ${EndIf}
    ${If} ${FileExists} "$R7\uninstall.exe"
      ; Raccourcis du nouveau nom, là où l'ancienne application en avait.
      CreateShortcut "$SMPROGRAMS\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
      !insertmacro SetLnkAppUserModelId "$SMPROGRAMS\${PRODUCTNAME}.lnk"
      ${If} ${FileExists} "$DESKTOP\DJ Library Manager.lnk"
        CreateShortcut "$DESKTOP\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
      ${EndIf}
      ; Désinstallation silencieuse (sans « /UPDATE » : ses raccourcis sont retirés).
      ExecWait '"$R7\uninstall.exe" /S _?=$R7'
      Delete "$R7\uninstall.exe"
      RMDir "$R7"
      !insertmacro NOISE_REASSOC "mp3"
      !insertmacro NOISE_REASSOC "wav"
      !insertmacro NOISE_REASSOC "flac"
      !insertmacro NOISE_REASSOC "aif"
      !insertmacro NOISE_REASSOC "aiff"
      !insertmacro NOISE_REASSOC "m4a"
      !insertmacro NOISE_REASSOC "ogg"
      !insertmacro NOISE_REASSOC "opus"
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro NOISE_FILETYPE "mp3" "mp3"
  !insertmacro NOISE_FILETYPE "wav" "wav"
  !insertmacro NOISE_FILETYPE "flac" "flac"
  !insertmacro NOISE_FILETYPE "aif" "aiff"
  !insertmacro NOISE_FILETYPE "aiff" "aiff"
  !insertmacro NOISE_FILETYPE "m4a" "m4a"
  !insertmacro NOISE_FILETYPE "ogg" "ogg"
  !insertmacro NOISE_FILETYPE "opus" "opus"
  !insertmacro NOISE_REMOVE_OLD HKCU
  !insertmacro NOISE_REMOVE_OLD HKLM
  ; Prévient l'Explorateur : les nouvelles icônes s'affichent tout de suite.
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  !insertmacro NOISE_FILETYPE_REMOVE "mp3"
  !insertmacro NOISE_FILETYPE_REMOVE "wav"
  !insertmacro NOISE_FILETYPE_REMOVE "flac"
  !insertmacro NOISE_FILETYPE_REMOVE "aif"
  !insertmacro NOISE_FILETYPE_REMOVE "aiff"
  !insertmacro NOISE_FILETYPE_REMOVE "m4a"
  !insertmacro NOISE_FILETYPE_REMOVE "ogg"
  !insertmacro NOISE_FILETYPE_REMOVE "opus"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend
