param([string]$ProcName, [string]$TitleLike, [string]$Out, [int]$DeadlineSec = 30, [string]$Start = "", [string[]]$StartArgs = @())
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public class G {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint flags);
  [DllImport("user32.dll")] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
}
"@
[void][G]::SetProcessDPIAware()
if ($Start -ne "") { Start-Process -FilePath $Start }
$deadline = (Get-Date).AddSeconds($DeadlineSec)
$found = [IntPtr]::Zero
while ((Get-Date) -lt $deadline -and $found -eq [IntPtr]::Zero) {
  Start-Sleep -Milliseconds 500
  foreach ($p in (Get-Process -Name $ProcName -ErrorAction SilentlyContinue)) {
    if ($p.MainWindowHandle -ne [IntPtr]::Zero) {
      $sb = New-Object System.Text.StringBuilder 256
      [void][G]::GetWindowText($p.MainWindowHandle, $sb, 256)
      if ($sb.ToString() -like $TitleLike) { $found = $p.MainWindowHandle; break }
    }
  }
}
if ($found -eq [IntPtr]::Zero) { Write-Output "NO_WINDOW"; exit 2 }
Start-Sleep -Seconds 6
$r = New-Object G+RECT
[void][G]::GetWindowRect($found, [ref]$r)
$w = $r.R - $r.L; $hh = $r.B - $r.T
$bmp = New-Object System.Drawing.Bitmap $w, $hh
$g = [System.Drawing.Graphics]::FromImage($bmp)
$hdc = $g.GetHdc()
$ok = [G]::PrintWindow($found, $hdc, 2)
$g.ReleaseHdc($hdc)
$bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
$g.Dispose(); $bmp.Dispose()
Write-Output "printed=$ok ${w}x${hh} -> $Out"

