; Installer E-ABSENSI untuk Windows (NSIS).
; Satu file .exe: backend+dashboard, Caddy (443+WSS), service Windows
; auto-start, secret acak, admin awal, firewall, health check.
; Redis (Memurai) dan ejabberd (WSL2) opsional — lihat README-WINDOWS.md.
; Build: installer/windows/build-windows.sh (staging di ./stage).
Unicode True
RequestExecutionLevel admin
SetCompressor /SOLID lzma

!include "MUI2.nsh"
!include "nsDialogs.nsh"
!include "LogicLib.nsh"

!ifndef VERSION
  !define VERSION "0.2.6"
!endif
Name "E-ABSENSI ${VERSION}"
OutFile "e-absensi-installer-windows-v${VERSION}.exe"
InstallDir "$PROGRAMFILES64\E-ABSENSI"
InstallDirRegKey HKLM "Software\E-ABSENSI" "InstallDir"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "E-ABSENSI"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "CompanyName" "Nezha Valkyrie Soft"

Var Domain
Var Email
Var AdminUser
Var OptMemurai
Var OptEjabberd
Var hDomain
Var hEmail
Var hAdmin
Var hMemurai
Var hEjabberd

!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_WELCOME
Page custom ConfigPage ConfigPageLeave
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Indonesian"
!insertmacro MUI_LANGUAGE "English"

Function ConfigPage
  nsDialogs::Create 1018
  Pop $0
  ${NSD_CreateLabel} 0 0 100% 24u "Domain publik (kosongkan untuk mode lokal HTTP :8080). Untuk HTTPS 443, DNS domain harus mengarah ke server ini dan port 80/443 terbuka."
  ${NSD_CreateText} 0 26u 100% 12u ""
  Pop $hDomain
  ${NSD_CreateLabel} 0 44u 100% 12u "Email untuk sertifikat Let's Encrypt:"
  ${NSD_CreateText} 0 58u 100% 12u ""
  Pop $hEmail
  ${NSD_CreateLabel} 0 76u 100% 12u "Username admin awal:"
  ${NSD_CreateText} 0 90u 100% 12u "admin"
  Pop $hAdmin
  ${NSD_CreateCheckbox} 0 110u 100% 12u "Pasang Redis (Memurai Developer, lisensi dev/test saja)"
  Pop $hMemurai
  ${NSD_CreateCheckbox} 0 126u 100% 100% "Pasang ejabberd chat lewat WSL2 Ubuntu (harus sudah terpasang)"
  Pop $hEjabberd
  nsDialogs::Show
FunctionEnd

Function ConfigPageLeave
  ${NSD_GetText} $hDomain $Domain
  ${NSD_GetText} $hEmail $Email
  ${NSD_GetText} $hAdmin $AdminUser
  ${NSD_GetState} $hMemurai $OptMemurai
  ${NSD_GetState} $hEjabberd $OptEjabberd
  ${If} $AdminUser == ""
    StrCpy $AdminUser "admin"
  ${EndIf}
FunctionEnd

Section "E-ABSENSI" SecMain
  SetOutPath "$INSTDIR"
  ; Hentikan service lama bila upgrade (data/.env tidak disentuh).
  nsExec::ExecToLog '"$INSTDIR\e-absensi-backend-service.exe" stop'
  nsExec::ExecToLog '"$INSTDIR\e-absensi-caddy-service.exe" stop'
  Sleep 2000
  File "stage\e-absensi-backend.exe"
  File "stage\caddy.exe"
  File "stage\WinSW-x64.exe"
  File "setup.ps1"
  File "ejabberd-wsl.ps1"
  File "README-WINDOWS.md"
  SetOutPath "$INSTDIR\licenses"
  File "licenses\Caddy-LICENSE.txt"
  File "licenses\WinSW-LICENSE.txt"
  SetOutPath "$INSTDIR\public\build"
  File /r "stage\public\build\*.*"
  SetOutPath "$INSTDIR"

  StrCpy $0 ""
  ${If} $OptMemurai == ${BST_CHECKED}
    StrCpy $0 "$0 -InstallMemurai"
  ${EndIf}
  ${If} $OptEjabberd == ${BST_CHECKED}
    StrCpy $0 "$0 -InstallEjabberdWsl"
  ${EndIf}
  DetailPrint "Menjalankan setup (service, secret, firewall, health check)..."
  nsExec::ExecToLog 'powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$INSTDIR\setup.ps1" -Domain "$Domain" -Email "$Email" -AdminUsername "$AdminUser" -InstallDir "$INSTDIR"$0'
  Pop $1
  ${If} $1 != 0
    MessageBox MB_ICONEXCLAMATION "Setup belum sepenuhnya berhasil (kode $1). Periksa log di $INSTDIR\logs dan jalankan ulang setup.ps1 sebagai Administrator."
  ${EndIf}

  WriteRegStr HKLM "Software\E-ABSENSI" "InstallDir" "$INSTDIR"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\E-ABSENSI" "DisplayName" "E-ABSENSI ${VERSION}"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\E-ABSENSI" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\E-ABSENSI" "DisplayVersion" "${VERSION}"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateDirectory "$SMPROGRAMS\E-ABSENSI"
  CreateShortCut "$SMPROGRAMS\E-ABSENSI\Dashboard.lnk" "https://$Domain/admin"
  CreateShortCut "$SMPROGRAMS\E-ABSENSI\Folder E-ABSENSI.lnk" "$INSTDIR"
SectionEnd

Section "Uninstall"
  nsExec::ExecToLog '"$INSTDIR\e-absensi-backend-service.exe" stop'
  nsExec::ExecToLog '"$INSTDIR\e-absensi-caddy-service.exe" stop'
  Sleep 2000
  nsExec::ExecToLog '"$INSTDIR\e-absensi-backend-service.exe" uninstall'
  nsExec::ExecToLog '"$INSTDIR\e-absensi-caddy-service.exe" uninstall'
  nsExec::ExecToLog 'powershell.exe -NoProfile -Command "Remove-NetFirewallRule -DisplayName ''E-ABSENSI HTTPS 443'',''E-ABSENSI HTTP 80'' -ErrorAction SilentlyContinue"'
  MessageBox MB_YESNO "Hapus juga data (database, upload, selfie, .env, sertifikat)? Pilih No untuk menyimpannya." IDYES purge IDNO keep
  purge:
    RMDir /r "$INSTDIR\data"
    RMDir /r "$INSTDIR\caddy-data"
    Delete "$INSTDIR\.env"
    Delete "$INSTDIR\xmpp-jwt.key"
    Delete "$INSTDIR\admin-password.txt"
  keep:
  Delete "$INSTDIR\e-absensi-backend.exe"
  Delete "$INSTDIR\caddy.exe"
  Delete "$INSTDIR\WinSW-x64.exe"
  Delete "$INSTDIR\e-absensi-backend-service.exe"
  Delete "$INSTDIR\e-absensi-backend-service.xml"
  Delete "$INSTDIR\e-absensi-caddy-service.exe"
  Delete "$INSTDIR\e-absensi-caddy-service.xml"
  Delete "$INSTDIR\Caddyfile"
  Delete "$INSTDIR\setup.ps1"
  Delete "$INSTDIR\ejabberd-wsl.ps1"
  Delete "$INSTDIR\README-WINDOWS.md"
  RMDir /r "$INSTDIR\public"
  RMDir /r "$INSTDIR\licenses"
  RMDir /r "$INSTDIR\logs"
  Delete "$SMPROGRAMS\E-ABSENSI\Dashboard.lnk"
  Delete "$SMPROGRAMS\E-ABSENSI\Folder E-ABSENSI.lnk"
  RMDir "$SMPROGRAMS\E-ABSENSI"
  DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\E-ABSENSI"
  DeleteRegKey HKLM "Software\E-ABSENSI"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DetailPrint "Catatan: Memurai dan ejabberd di WSL2 tidak ikut dihapus; hapus manual bila perlu."
SectionEnd
