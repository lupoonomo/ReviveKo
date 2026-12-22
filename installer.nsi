!include "MUI2.nsh"

Name "ReviveKo"
OutFile "src-tauri\target\release\bundle\nsis\ReviveKo_0.2.0_x64-setup.exe"
Unicode True
InstallDir "$LOCALAPPDATA\Programs\ReviveKo"
InstallDirRegKey HKCU "Software\ReviveKo" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma

!define MUI_ICON "src-tauri\icons\icon.ico"
!define MUI_UNICON "src-tauri\icons\icon.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\ReviveKo.exe"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Section "ReviveKo" SecMain
  SetOutPath "$INSTDIR"
  File "src-tauri\target\release\ReviveKo.exe"
  File "src-tauri\icons\icon.ico"

  WriteRegStr HKCU "Software\ReviveKo" "InstallDir" "$INSTDIR"

  ; Add/Remove Programs entry
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ReviveKo" "DisplayName" "ReviveKo"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ReviveKo" "DisplayVersion" "0.2.0"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ReviveKo" "Publisher" "ReviveKo"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ReviveKo" "DisplayIcon" "$INSTDIR\icon.ico"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ReviveKo" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ReviveKo" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ReviveKo" "NoRepair" 1

  WriteUninstaller "$INSTDIR\Uninstall.exe"

  ; Shortcuts
  CreateDirectory "$SMPROGRAMS\ReviveKo"
  CreateShortcut "$SMPROGRAMS\ReviveKo\ReviveKo.lnk" "$INSTDIR\ReviveKo.exe" "" "$INSTDIR\icon.ico"
  CreateShortcut "$SMPROGRAMS\ReviveKo\Uninstall ReviveKo.lnk" "$INSTDIR\Uninstall.exe" "" "$INSTDIR\icon.ico"
  CreateShortcut "$DESKTOP\ReviveKo.lnk" "$INSTDIR\ReviveKo.exe" "" "$INSTDIR\icon.ico"
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\ReviveKo.exe"
  Delete "$INSTDIR\icon.ico"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$SMPROGRAMS\ReviveKo\ReviveKo.lnk"
  Delete "$SMPROGRAMS\ReviveKo\Uninstall ReviveKo.lnk"
  RMDir "$SMPROGRAMS\ReviveKo"
  Delete "$DESKTOP\ReviveKo.lnk"

  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ReviveKo"
  DeleteRegKey HKCU "Software\ReviveKo"
SectionEnd
