param([int]$AppProcessId, [string]$FilePath)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class QaDialogWindow {
  public delegate bool EnumProc(IntPtr h, IntPtr p);
  [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr h, EnumProc callback, IntPtr p);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h, System.Text.StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern int GetDlgCtrlID(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetParent(IntPtr h);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, string l);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  public static IntPtr Filename(IntPtr dialog) {
    IntPtr found=IntPtr.Zero;
    EnumChildWindows(dialog, delegate(IntPtr h, IntPtr p) {
      var name=new System.Text.StringBuilder(128); GetClassName(h,name,128);
      int id=GetDlgCtrlID(h), parent=0; IntPtr ancestor=GetParent(h);
      for(int i=0;i<4 && ancestor!=IntPtr.Zero;i++) {
        if(GetDlgCtrlID(ancestor)==1148) { parent=1148; break; }
        ancestor=GetParent(ancestor);
      }
      if (name.ToString().Equals("Edit",StringComparison.OrdinalIgnoreCase) &&
          (id==1152 || id==1148 || parent==1148)) { found=h; return false; }
      return true;
    },IntPtr.Zero);
    return found;
  }
}
'@
$resolved = (Resolve-Path -LiteralPath $FilePath).Path
if ($resolved -notlike "$(Join-Path (Get-Location).Path '.tools\desktop-qa-*')*") {
  throw 'Only synthetic desktop QA files may be selected.'
}
$root = [System.Windows.Automation.AutomationElement]::RootElement
$pidCondition = New-Object System.Windows.Automation.PropertyCondition(
  [System.Windows.Automation.AutomationElement]::ProcessIdProperty, $AppProcessId)
$dialog = $null
for ($i=0; $i -lt 50 -and !$dialog; $i++) {
  $windows = $root.FindAll([System.Windows.Automation.TreeScope]::Children, $pidCondition)
  foreach ($window in $windows) {
    if ($window.Current.Name -eq 'Save CampusPilot export') { $dialog = $window; break }
  }
  if (!$dialog) { Start-Sleep -Milliseconds 300 }
}
if (!$dialog) { throw 'CampusPilot file dialog was not found.' }
try {
  $editCondition = New-Object System.Windows.Automation.PropertyCondition(
    [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
    [System.Windows.Automation.ControlType]::Edit)
  $edits = $dialog.FindAll([System.Windows.Automation.TreeScope]::Descendants, $editCondition)
  $filename = $null
  foreach ($edit in $edits) {
    if ($edit.Current.AutomationId -in @('1148','1001','FileNameControlHost')) { $filename=$edit; break }
  }
  if (!$filename) {
    $handle = [IntPtr]$dialog.Current.NativeWindowHandle
    $editHandle = [QaDialogWindow]::Filename($handle)
    if ($editHandle -eq [IntPtr]::Zero) { throw 'Native QA file name control was not found.' }
    $null = [QaDialogWindow]::SendMessage($editHandle, 0x000C, [IntPtr]::Zero, $resolved)
    $null = [QaDialogWindow]::PostMessage($handle, 0x0111, [IntPtr]1, [IntPtr]::Zero)
    return
  }
  $filename.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue($resolved)
  $buttonCondition = New-Object System.Windows.Automation.PropertyCondition(
    [System.Windows.Automation.AutomationElement]::NameProperty, 'Open')
  $button = $dialog.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $buttonCondition)
  if (!$button) { throw 'Open button was not found.' }
  $button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
} catch {
  try { $dialog.GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern).Close() } catch {}
  throw
}
