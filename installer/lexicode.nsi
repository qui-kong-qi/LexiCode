; LexiCode NSIS 安装脚本（Windows x64，当前用户安装，无需管理员权限）。
;
; 用法（在仓库根目录，已构建 target\release\lexicode.exe 后）：
;   makensis /DVERSION=0.3.0 /DOUTFILE=lexicode-v0.3.0-windows-x64-setup.exe installer\lexicode.nsi
;
; 说明：
; - 默认安装到 %LOCALAPPDATA%\Programs\LexiCode，快捷方式（开始菜单 + 桌面）装到当前用户。
; - 卸载只删除程序、快捷方式与注册表项；%APPDATA%\LexiCode 下的设置与生词本保留。
; - 版本号由 /DVERSION 传入（与 Cargo.toml 一致，release.yml 会校验）；未传时回退 0.0.0。
; - 可选签名：release.yml 在存在签名证书 secrets 时会用 signtool 对 exe 与安装包签名。

Unicode true

!ifndef VERSION
  !define VERSION "0.0.0"
!endif
!ifndef OUTFILE
  !define OUTFILE "lexicode-v${VERSION}-windows-x64-setup.exe"
!endif

!define APP_NAME "LexiCode"
!define APP_EXE "lexicode.exe"
!define APP_PUBLISHER "LexiCode contributors"
!define APP_URL "https://github.com/qui-kong-qi/LexiCode"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\LexiCode"

Name "${APP_NAME} ${VERSION}"
OutFile "..\${OUTFILE}"
InstallDir "$LOCALAPPDATA\Programs\${APP_NAME}"
InstallDirRegKey HKCU "${UNINSTALL_KEY}" "InstallLocation"
RequestExecutionLevel user
SetCompressor /SOLID lzma

!include "MUI2.nsh"

!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "${APP_NAME} ${VERSION} 安装向导"
!define MUI_WELCOMEPAGE_TEXT "LexiCode 是 Windows 桌面词典与编程术语解释器：全局热键取词/翻译、LLM 解释、生词本、TTS 朗读。$\r$\n$\r$\n安装前如果 LexiCode 正在运行，请先从系统托盘右键选「退出」，否则程序文件可能被占用。$\r$\n$\r$\n本安装包按当前用户安装，不需要管理员权限；设置与生词本保存在 %APPDATA%\LexiCode，卸载时不会删除。"
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "运行 ${APP_NAME}"
!define MUI_FINISHPAGE_TEXT "${APP_NAME} 已安装。首次使用请到「设置」填写 API Key；托盘图标常驻，关闭窗口只是隐藏到托盘。"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "English"

Function .onInit
  ; 只有一个语言时无需选择；两个语言时让用户选。
  !insertmacro MUI_LANGDLL_DISPLAY
FunctionEnd

Section "LexiCode" SecMain
  SectionIn RO
  SetShellVarContext current

  ; 旧版本正在运行时删除会失败；这里只做提醒，不强制结束进程。
  IfFileExists "$INSTDIR\${APP_EXE}" 0 no_old
  MessageBox MB_ICONINFORMATION|MB_OK "检测到已安装的 ${APP_NAME}。如果它正在运行，请先从系统托盘「退出」，再继续覆盖安装。" /SD IDOK
no_old:

  SetOutPath "$INSTDIR"
  File "..\target\release\${APP_EXE}"
  File "..\LICENSE"
  File "..\README.md"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
  CreateShortCut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0

  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "URLInfoAbout" "${APP_URL}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\${APP_EXE},0"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" "$\"$INSTDIR\Uninstall.exe$\""
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" "$\"$INSTDIR\Uninstall.exe$\" /S"
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" 12000
SectionEnd

Section "Uninstall"
  SetShellVarContext current

  Delete "$DESKTOP\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
  RMDir "$SMPROGRAMS\${APP_NAME}"

  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  DeleteRegKey HKCU "${UNINSTALL_KEY}"

  ; 设置、生词本、音频缓存都在 %APPDATA%\LexiCode 或自定义数据目录，保留不动。
  MessageBox MB_ICONINFORMATION|MB_OK "已卸载 ${APP_NAME}。$\r$\n$\r$\n设置、生词本与缓存文件保留在 %APPDATA%\LexiCode（或你在设置页指定的数据目录）；如不再需要可手动删除。" /SD IDOK
SectionEnd
