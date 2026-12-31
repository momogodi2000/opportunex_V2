; Désinstallation propre : retire le lancement à l'ouverture de session créé par
; l'application. Conservé pendant une mise à jour. Les données du profil restent.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Opportunex"
  ${EndIf}
!macroend
