; Tells Windows that this app plays videos. It then appears under "Open with" and
; in Settings > Default apps. It does not take over any file type by itself: which
; app opens a video is for the user to choose, and Windows asks for that choice.

!define VIDEO_CLASS "Binge.Video"
!define CAPABILITIES "Software\${PRODUCTNAME}\Capabilities"
!define OPEN_COMMAND '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'

!macro EachVideoType Do
  !insertmacro ${Do} "mkv"
  !insertmacro ${Do} "mp4"
  !insertmacro ${Do} "m4v"
  !insertmacro ${Do} "mov"
  !insertmacro ${Do} "avi"
  !insertmacro ${Do} "ts"
  !insertmacro ${Do} "m2ts"
  !insertmacro ${Do} "mts"
  !insertmacro ${Do} "webm"
  !insertmacro ${Do} "wmv"
  !insertmacro ${Do} "mpg"
  !insertmacro ${Do} "mpeg"
  !insertmacro ${Do} "flv"
  !insertmacro ${Do} "ogm"
  !insertmacro ${Do} "ogv"
  !insertmacro ${Do} "divx"
  !insertmacro ${Do} "vob"
  !insertmacro ${Do} "rmvb"
  !insertmacro ${Do} "3gp"
!macroend

!macro AddVideoType EXT
  WriteRegStr SHCTX "Software\Classes\.${EXT}\OpenWithProgids" "${VIDEO_CLASS}" ""
  WriteRegStr SHCTX "Software\Classes\Applications\${MAINBINARYNAME}.exe\SupportedTypes" ".${EXT}" ""
  WriteRegStr SHCTX "${CAPABILITIES}\FileAssociations" ".${EXT}" "${VIDEO_CLASS}"
!macroend

!macro RemoveVideoType EXT
  DeleteRegValue SHCTX "Software\Classes\.${EXT}\OpenWithProgids" "${VIDEO_CLASS}"
!macroend

!macro TellExplorer
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend

!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr SHCTX "Software\Classes\${VIDEO_CLASS}" "" "Video"
  WriteRegStr SHCTX "Software\Classes\${VIDEO_CLASS}\DefaultIcon" "" "$INSTDIR\${MAINBINARYNAME}.exe,0"
  WriteRegStr SHCTX "Software\Classes\${VIDEO_CLASS}\shell\open" "FriendlyAppName" "${PRODUCTNAME}"
  WriteRegStr SHCTX "Software\Classes\${VIDEO_CLASS}\shell\open\command" "" `${OPEN_COMMAND}`
  WriteRegStr SHCTX "Software\Classes\Applications\${MAINBINARYNAME}.exe" "FriendlyAppName" "${PRODUCTNAME}"
  WriteRegStr SHCTX "Software\Classes\Applications\${MAINBINARYNAME}.exe\shell\open\command" "" `${OPEN_COMMAND}`
  WriteRegStr SHCTX "${CAPABILITIES}" "ApplicationName" "${PRODUCTNAME}"
  WriteRegStr SHCTX "${CAPABILITIES}" "ApplicationDescription" "Film and series player with a library"
  WriteRegStr SHCTX "${CAPABILITIES}" "ApplicationIcon" "$INSTDIR\${MAINBINARYNAME}.exe,0"
  !insertmacro EachVideoType AddVideoType
  WriteRegStr SHCTX "Software\RegisteredApplications" "${PRODUCTNAME}" "${CAPABILITIES}"
  !insertmacro TellExplorer
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  !insertmacro EachVideoType RemoveVideoType
  DeleteRegValue SHCTX "Software\RegisteredApplications" "${PRODUCTNAME}"
  DeleteRegKey SHCTX "Software\Classes\${VIDEO_CLASS}"
  DeleteRegKey SHCTX "Software\Classes\Applications\${MAINBINARYNAME}.exe"
  DeleteRegKey SHCTX "${CAPABILITIES}"
  DeleteRegKey /ifempty SHCTX "Software\${PRODUCTNAME}"
  !insertmacro TellExplorer
!macroend
