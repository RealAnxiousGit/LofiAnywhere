!macro NSIS_HOOK_PREFINISHPAGE
  Var ClearSettingsDialog
  Var ClearSettingsCheckbox
  Var ClearSettingsState

  Page custom ClearSettingsPageCreate ClearSettingsPageLeave

  Function ClearSettingsPageCreate
    ${If} $PassiveMode = 1
    ${OrIf} ${Silent}
    ${OrIf} $UpdateMode = 1
      Abort
    ${EndIf}

    !insertmacro MUI_HEADER_TEXT "Settings" "Choose whether to keep or reset saved LofiAnywhere preferences."

    nsDialogs::Create 1018
    Pop $ClearSettingsDialog
    ${If} $ClearSettingsDialog == error
      Abort
    ${EndIf}

    ${NSD_CreateCheckbox} 0 16u 100% 14u "Clear settings"
    Pop $ClearSettingsCheckbox
    SendMessage $ClearSettingsCheckbox ${BM_SETCHECK} ${BST_UNCHECKED} 0

    ${NSD_CreateLabel} 14u 36u 90% 32u "Deletes your saved configuration in %APPDATA%\LofiAnywhere\settings.json. Leave this unchecked to preserve existing settings across installs."
    Pop $0

    nsDialogs::Show
  FunctionEnd

  Function ClearSettingsPageLeave
    ${NSD_GetState} $ClearSettingsCheckbox $ClearSettingsState
    ${If} $ClearSettingsState == ${BST_CHECKED}
      SetShellVarContext current
      Delete "$APPDATA\LofiAnywhere\settings.json"
    ${EndIf}
  FunctionEnd
!macroend
