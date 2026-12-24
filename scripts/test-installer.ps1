param($Installer, $Folder)
# Clicks through the real installer windows: folder, installation, last page.
# Kadrigo has to be open at the start, to see that the installer waits until it is closed.
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class Win {
  delegate bool Each(IntPtr h, IntPtr p);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr p);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr h, Each f, IntPtr p);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool IsWindowEnabled(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, StringBuilder l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, string l);
  [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  public class Control { public IntPtr Handle; public string Class; public string Text; }
  public static List<Control> Controls(int pid) {
    var found = new List<Control>();
    Each add = (h, p) => {
      if (IsWindowVisible(h) && IsWindowEnabled(h)) {
        var c = new StringBuilder(256); GetClassName(h, c, 256);
        var t = new StringBuilder(2048); SendMessage(h, 0x0D, (IntPtr)2048, t);
        found.Add(new Control { Handle = h, Class = c.ToString(), Text = t.ToString() });
      }
      return true;
    };
    EnumWindows((h, p) => { uint owner; GetWindowThreadProcessId(h, out owner); if (owner == pid && IsWindowVisible(h)) { add(h, p); EnumChildWindows(h, add, p); } return true; }, IntPtr.Zero);
    return found;
  }
  public static void Click(IntPtr h) { PostMessage(h, 0xF5, IntPtr.Zero, IntPtr.Zero); }
  public static void Type(IntPtr h, string s) { SendMessage(h, 0x0C, IntPtr.Zero, s); }
}
'@
$p = Start-Process $Installer -PassThru
function Find($class, $text) {
  foreach ($try in 1..60) {
    $all = [Win]::Controls($p.Id)
    $hit = $all | Where-Object { $_.Class -eq $class -and $_.Text -match $text } | Select-Object -First 1
    if ($hit) { return $hit }
    Start-Sleep -Milliseconds 500
  }
  $all | ForEach-Object { Write-Host "  $($_.Class): $($_.Text)" }
  Stop-Process $p
  throw "Not found: $class $text"
}
$edit = Find 'Edit' ''
Write-Host "Suggested folder: $($edit.Text)"
[Win]::Type($edit.Handle, $Folder)
[Win]::Click((Find 'Button' '^&?Install$').Handle)
Find 'Static' '^Kadrigo is open' | Out-Null
Stop-Process -Name kadrigo -Force
Start-Sleep 3
[Win]::Click((Find 'Button' '^&?Retry$').Handle)
[Win]::Click((Find 'Button' '^&?Run').Handle)
[Win]::Click((Find 'Button' '^&?Finish$').Handle)
$p.WaitForExit(30000) | Out-Null
