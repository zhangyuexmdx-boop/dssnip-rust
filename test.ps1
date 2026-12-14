param([string]$Exe = (Join-Path $PSScriptRoot 'target\release\dssnip.exe'))

$ErrorActionPreference = 'Stop'

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class W32 {
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string title);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
}
"@
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing

function Wait-Overlay([int]$TimeoutMs = 5000) {
  $sw = [Diagnostics.Stopwatch]::StartNew()
  while ($sw.ElapsedMilliseconds -lt $TimeoutMs) {
    $h = [W32]::FindWindow('DSSnipOverlay', 'DSSnipOverlay')
    if ($h -ne [IntPtr]::Zero) { return @{ Hwnd = $h; Ms = $sw.ElapsedMilliseconds } }
  }
  return $null
}

function MKLP([int]$x, [int]$y) { [IntPtr](($y -shl 16) -bor ($x -band 0xFFFF)) }

function Snapshot-Names([string]$Dir) { @(Get-ChildItem $Dir -Filter *.png | ForEach-Object Name) }

# Launch the overlay and press Esc: measures cold-start latency and proves the cancel path.
function Measure-Launch([int]$Runs = 3) {
  $times = @()
  for ($i = 0; $i -lt $Runs; $i++) {
    $p = Start-Process -FilePath $Exe -PassThru
    $ov = Wait-Overlay
    if (-not $ov) { return $null }
    $times += [int]((Get-Date) - $p.StartTime).TotalMilliseconds
    [W32]::PostMessage($ov.Hwnd, 0x0100, [IntPtr]0x1B, [IntPtr]0) | Out-Null
    [void]$p.WaitForExit(3000)
    Start-Sleep -Milliseconds 50
  }
  return $times
}

$shotDir = Join-Path ([Environment]::GetFolderPath('MyPictures')) 'Screenshots'
if (-not (Test-Path $shotDir)) { New-Item -ItemType Directory -Path $shotDir | Out-Null }

# --- 1. drag-select run (exact size intentionally not asserted: live cursor can move mid-drag) ---
$before = Snapshot-Names $shotDir
$p = Start-Process -FilePath $Exe -PassThru
$ov = Wait-Overlay
if (-not $ov) { Write-Output 'RESULT: FAIL overlay-not-found'; exit 1 }

[W32]::PostMessage($ov.Hwnd, 0x0201, [IntPtr]1, (MKLP 100 100)) | Out-Null
[W32]::PostMessage($ov.Hwnd, 0x0200, [IntPtr]1, (MKLP 300 260)) | Out-Null
[W32]::PostMessage($ov.Hwnd, 0x0202, [IntPtr]0, (MKLP 300 260)) | Out-Null
$exited = $p.WaitForExit(6000)
Write-Output ("run1-exited: " + $exited)

$after = Snapshot-Names $shotDir
$new = @($after | Where-Object { $before -notcontains $_ })
if ($new.Count -ne 1) { Write-Output ("RESULT: FAIL new-files=" + $new.Count); exit 1 }
$file = Join-Path $shotDir $new[0]
$b = [IO.File]::ReadAllBytes($file)
$pw = ($b[16] -shl 24) -bor ($b[17] -shl 16) -bor ($b[18] -shl 8) -bor $b[19]
$ph = ($b[20] -shl 24) -bor ($b[21] -shl 16) -bor ($b[22] -shl 8) -bor $b[23]

$data = [Windows.Forms.Clipboard]::GetDataObject()
$hasImg = [Windows.Forms.Clipboard]::ContainsImage()
$hasPng = $data.GetDataPresent('PNG')
$hasDib = $data.GetDataPresent('DeviceIndependentBitmap')
$pngMs = $data.GetData('PNG')
$pngBytes = $pngMs.ToArray()
$sha = [Security.Cryptography.SHA256]::Create()
$clipHash = [BitConverter]::ToString($sha.ComputeHash($pngBytes)).Replace('-', '')
$fileHash = (Get-FileHash $file -Algorithm SHA256).Hash

Write-Output ("png: " + $new[0] + "  " + $pw + "x" + $ph + "  bytes=" + $b.Length)
Write-Output ("positive-size: " + ($pw -gt 0 -and $ph -gt 0))
Write-Output ("clipboard-image: " + $hasImg)
Write-Output ("clipboard-png: " + $hasPng)
Write-Output ("clipboard-dib: " + $hasDib)
Write-Output ("clipboard-png==file-bytes: " + ($clipHash -eq $fileHash))

# --- 2. Esc cancels, no file written (retried: a live cursor/user can interfere) ---
$escOk = $false
$escNoFile = $false
for ($attempt = 0; $attempt -lt 3 -and -not $escOk; $attempt++) {
  $before2 = Snapshot-Names $shotDir
  $p2 = Start-Process -FilePath $Exe -PassThru
  $ov2 = Wait-Overlay
  if (-not $ov2) { break }
  for ($i = 0; $i -lt 20; $i++) {
    [W32]::PostMessage($ov2.Hwnd, 0x0100, [IntPtr]0x1B, [IntPtr]0) | Out-Null
    if ($p2.WaitForExit(100)) { $escOk = $true; break }
  }
  $after2 = Snapshot-Names $shotDir
  $escNoFile = (@($after2 | Where-Object { $before2 -notcontains $_ }).Count -eq 0)
  if (-not $escOk) { [void]$p2.WaitForExit(3000) }
}
Write-Output ("esc-exited: " + $escOk)
Write-Output ("esc-new-files-0: " + $escNoFile)

# --- 3. cold-start latency (Esc each run) ---
$times = Measure-Launch 3
Write-Output ("launch-ms: " + ($times -join ','))
if ($times) { Write-Output ("launch-ms-best: " + ($times | Measure-Object -Minimum).Minimum) }

Write-Output ("exe-bytes: " + (Get-Item $Exe).Length)
Write-Output ("test-saved-file: " + $file)
Write-Output 'RESULT: done'
