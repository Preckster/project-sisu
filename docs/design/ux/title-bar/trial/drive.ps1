# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# The driver of the trial of issue #80 (docs/design/ux/title-bar.md): it starts the probe in one
# mode, does to its window what a person does to a title bar, with a real mouse and real keys,
# and says after each step what Windows did. It asks Windows what is under the mouse with
# WM_NCHITTEST, the message that snap layouts and everything else about a title bar hang from.
#
#   drive.ps1 -Probe title-bar-probe.exe -Mode system|iced|frame -Out DIRECTORY [-Uia uia-dump.exe]
#
# Every result line starts with "RESULT". PASS, FAIL and INFO are the driver's own judgement of
# the step; INFO means a measurement that has no right answer.

param(
    [Parameter(Mandatory = $true)][string]$Probe,
    [Parameter(Mandatory = $true)][string]$Mode,
    [Parameter(Mandatory = $true)][string]$Out,
    [string]$Uia = ''
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

public static class W
{
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left, Top, Right, Bottom; }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    public struct HIGHCONTRAST
    {
        public uint cbSize;
        public uint dwFlags;
        public string lpszDefaultScheme;
    }

    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint f, int dx, int dy, uint d, UIntPtr e);
    [DllImport("user32.dll")] public static extern IntPtr FindWindow(string c, string t);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll", SetLastError = true)]
    public static extern bool SystemParametersInfo(uint action, uint param, ref HIGHCONTRAST hc, uint flags);
    [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int attribute, out RECT r, int size);
    [DllImport("user32.dll")] public static extern int GetSystemMetrics(int index);
}
'@

New-Item -ItemType Directory -Force -Path $Out | Out-Null
$log = Join-Path $Out "$Mode-probe.log"
$err = Join-Path $Out "$Mode-probe.err"
$results = Join-Path $Out "$Mode-drive.txt"
Remove-Item -ErrorAction SilentlyContinue $results

function Say([string]$line)
{
    Write-Host $line
    Add-Content -Path $results -Value $line
}

function Result([string]$verdict, [string]$name, [string]$detail)
{
    Say "RESULT ${Mode}: $verdict $name - $detail"
}

$names = @{
    0 = 'HTERROR'; 1 = 'HTCLIENT'; 2 = 'HTCAPTION'; 3 = 'HTSYSMENU'; 4 = 'HTGROWBOX'; 5 = 'HTMENU';
    6 = 'HTHSCROLL'; 7 = 'HTVSCROLL'; 8 = 'HTMINBUTTON'; 9 = 'HTMAXBUTTON'; 10 = 'HTLEFT'; 11 = 'HTRIGHT';
    12 = 'HTTOP'; 13 = 'HTTOPLEFT'; 14 = 'HTTOPRIGHT'; 15 = 'HTBOTTOM'; 16 = 'HTBOTTOMLEFT';
    17 = 'HTBOTTOMRIGHT'; 18 = 'HTBORDER'; 20 = 'HTCLOSE'; 21 = 'HTHELP'
}
function Hit([int]$x, [int]$y)
{
    $lparam = [IntPtr](($y -shl 16) -bor ($x -band 0xFFFF))
    $code = [int][W]::SendMessage($script:hwnd, 0x84, [IntPtr]::Zero, $lparam).ToInt64()
    return $code
}
function HitName([int]$code)
{
    if ($names.ContainsKey($code)) { return $names[$code] } else { return "code $code" }
}

function Rect()
{
    $r = New-Object W+RECT
    [void][W]::GetWindowRect($script:hwnd, [ref]$r)
    return $r
}

function Visible()
{
    # The frame that a person sees: the window's rectangle includes borders that Windows draws
    # nothing in.
    $r = New-Object W+RECT
    $size = [System.Runtime.InteropServices.Marshal]::SizeOf($r)
    if ([W]::DwmGetWindowAttribute($script:hwnd, 9, [ref]$r, $size) -ne 0) { return Rect }
    return $r
}

function Shot([string]$name)
{
    $r = Rect
    $w = $r.Right - $r.Left
    $h = $r.Bottom - $r.Top
    if ($w -le 0 -or $h -le 0) { return }
    $bitmap = New-Object System.Drawing.Bitmap $w, $h
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $graphics.CopyFromScreen($r.Left, $r.Top, 0, 0, (New-Object System.Drawing.Size $w, $h))
    $path = Join-Path $Out "$Mode-$name.png"
    $bitmap.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    $graphics.Dispose()
    $bitmap.Dispose()
    Say "picture: $Mode-$name.png ($w x $h)"
}

function MoveMouse([int]$x, [int]$y) { [void][W]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 120 }
function Down() { [W]::mouse_event(0x2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60 }
function Up() { [W]::mouse_event(0x4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 120 }
function Click([int]$x, [int]$y) { MoveMouse $x $y; Down; Up }
function DoubleClick([int]$x, [int]$y)
{
    MoveMouse $x $y
    [W]::mouse_event(0x2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 30
    [W]::mouse_event(0x4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60
    [W]::mouse_event(0x2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 30
    [W]::mouse_event(0x4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 700
}
function RightClick([int]$x, [int]$y)
{
    MoveMouse $x $y
    [W]::mouse_event(0x8, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60
    [W]::mouse_event(0x10, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 500
}
function Drag([int]$x, [int]$y, [int]$dx, [int]$dy)
{
    MoveMouse $x $y
    Down
    for ($i = 1; $i -le 10; $i++) { [void][W]::SetCursorPos($x + [int]($dx * $i / 10), $y + [int]($dy * $i / 10)); Start-Sleep -Milliseconds 40 }
    Start-Sleep -Milliseconds 100
    Up
    Start-Sleep -Milliseconds 300
}
function MenuOpen() { return ([W]::FindWindow("#32768", [NullString]::Value) -ne [IntPtr]::Zero) }
function TabPresses()
{
    if (-not (Test-Path $log)) { return 0 }
    return @(Select-String -Path $log -Pattern 'the tab was pressed').Count
}
function Escape() { [System.Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep -Milliseconds 300 }

# --- Start the probe ---------------------------------------------------------------------------

$os = [System.Environment]::OSVersion.VersionString
Say "OS: $os; mode: $Mode"
$process = Start-Process -FilePath $Probe -ArgumentList '--mode', $Mode, '--exit-after', '600' `
    -RedirectStandardOutput $log -RedirectStandardError $err -PassThru
$script:hwnd = [IntPtr]::Zero
for ($i = 0; $i -lt 120 -and $script:hwnd -eq [IntPtr]::Zero; $i++) {
    Start-Sleep -Milliseconds 500
    $process.Refresh()
    if ($process.HasExited) { Say "the probe ended early with $($process.ExitCode)"; Get-Content $err | ForEach-Object { Say $_ }; exit 1 }
    $script:hwnd = [W]::FindWindow([NullString]::Value, "Title bar probe ($Mode)")
}
if ($script:hwnd -eq [IntPtr]::Zero) { Say 'no window'; Stop-Process -Id $process.Id -Force; exit 1 }
Start-Sleep -Seconds 3
$dpi = [W]::GetDpiForWindow($script:hwnd)
$r = Rect
Say "window: left $($r.Left) top $($r.Top) right $($r.Right) bottom $($r.Bottom); dpi $dpi; process $($process.Id)"
[void][W]::SetForegroundWindow($script:hwnd)
Start-Sleep -Milliseconds 500
Shot 'start'

if ($Uia -ne '') {
    Say '--- UI Automation: what a screen reader is given (uia-dump dump) ---'
    & $Uia --pid $process.Id dump 2>&1 | ForEach-Object { Say "uia: $_" }
}

# --- Where the parts of the bar are --------------------------------------------------------------

$scale = $dpi / 96.0
$r = Rect
$vis = Visible
$points = @{}
if ($Mode -eq 'system') {
    # Scan the title bar from left to right, asking Windows what is at each place.
    $y = $vis.Top + [int](12 * $scale)
    $ranges = @{}
    for ($x = $r.Left; $x -lt $r.Right; $x++) {
        $code = Hit $x $y
        if (-not $ranges.Contains($code)) { $ranges[$code] = @($x, $x) } else { $ranges[$code][1] = $x }
    }
    foreach ($code in ($ranges.Keys | Sort-Object { $ranges[$_][0] })) {
        Say "scan of the system title bar at y=${y}: $(HitName $code) from x=$($ranges[$code][0]) to x=$($ranges[$code][1])"
    }
    $mid = { param($code) if ($ranges.Contains($code)) { [int](($ranges[$code][0] + $ranges[$code][1]) / 2) } else { $null } }
    $points.blank = @((& $mid 2), $y)
    $points.min = @((& $mid 8), $y)
    $points.max = @((& $mid 9), $y)
    $points.close = @((& $mid 20), $y)
    $points.sysmenu = @((& $mid 3), $y)
    $points.tab = @($null, $null)
    $points.page = @([int](($r.Left + $r.Right) / 2), [int]($r.Bottom - 40))
} else {
    $y = $r.Top + [int](20 * $scale)
    $points.blank = @([int]($r.Left + 500 * $scale), $y)
    $points.min = @([int]($r.Right - 115 * $scale), $y)
    $points.max = @([int]($r.Right - 69 * $scale), $y)
    $points.close = @([int]($r.Right - 23 * $scale), $y)
    $points.tab = @([int]($r.Left + 108 * $scale), [int]($r.Top + 24 * $scale))
    $points.page = @([int](($r.Left + $r.Right) / 2), [int]($r.Bottom - 80))
}

# --- 1. What Windows is told is under the mouse (WM_NCHITTEST) -----------------------------------

foreach ($part in 'blank', 'min', 'max', 'close', 'sysmenu', 'tab', 'page') {
    if ($points.ContainsKey($part) -and $points[$part][0] -ne $null) {
        $code = Hit $points[$part][0] $points[$part][1]
        Result 'INFO' "hit-test $part" "WM_NCHITTEST at ($($points[$part][0]), $($points[$part][1])) is $(HitName $code) ($code)"
    }
}
$edges = [ordered]@{
    'left edge' = @(($r.Left + 1), [int](($r.Top + $r.Bottom) / 2));
    'right edge' = @(($r.Right - 2), [int](($r.Top + $r.Bottom) / 2));
    'bottom edge' = @([int](($r.Left + $r.Right) / 2), ($r.Bottom - 2));
    'bottom right corner' = @(($r.Right - 2), ($r.Bottom - 2));
    'top edge, left of the bar' = @(($r.Left + 300), ($r.Top + 1))
}
foreach ($edge in $edges.Keys) {
    $code = Hit $edges[$edge][0] $edges[$edge][1]
    Result 'INFO' "hit-test $edge" "WM_NCHITTEST is $(HitName $code) ($code)"
}
if ($points.max[0] -ne $null) {
    $code = Hit $points.max[0] $points.max[1]
    if ($code -eq 9) {
        Result 'PASS' 'snap layouts: the maximise button answers HTMAXBUTTON' 'Windows 11 shows its snap layouts menu when the mouse rests on a button that answers this'
    } else {
        Result 'FAIL' 'snap layouts: the maximise button answers HTMAXBUTTON' "it answers $(HitName $code), so Windows 11 shows no snap layouts menu there"
    }
} else {
    Result 'FAIL' 'snap layouts: the maximise button answers HTMAXBUTTON' 'there is no maximise button of the system to ask'
}

# --- 2. The tab is still a button of the page ---------------------------------------------------

if ($points.tab[0] -ne $null) {
    $before = TabPresses
    Click $points.tab[0] $points.tab[1]
    Start-Sleep -Milliseconds 400
    $after = TabPresses
    if ($after -gt $before) { Result 'PASS' 'a press on the tab reaches the page' "the probe counted $after" }
    else { Result 'FAIL' 'a press on the tab reaches the page' 'the probe counted none' }
}

# --- 3. What it looks like with the mouse over the maximise button -----------------------------------

if ($points.max[0] -ne $null) {
    MoveMouse $points.max[0] $points.max[1]
    Start-Sleep -Milliseconds 1500
    Shot 'over-maximise'
    $menu = MenuOpen
    Result 'INFO' 'the mouse rests on the maximise button for 1.5 s' "a menu window is open: $menu (snap layouts is a flyout of Windows 11 only, and this is $os)"
}

# --- 4. Dragging the window by the empty part of the bar ------------------------------------------

$before = Rect
Drag $points.blank[0] $points.blank[1] 150 100
$after = Rect
$moved = ($after.Left - $before.Left)
$movedDown = ($after.Top - $before.Top)
if ($moved -ge 100 -and $movedDown -ge 60) { Result 'PASS' 'dragging the empty part of the bar moves the window' "moved by ($moved, $movedDown) for a drag of (150, 100)" }
else { Result 'FAIL' 'dragging the empty part of the bar moves the window' "moved by ($moved, $movedDown) for a drag of (150, 100)" }
Shot 'after-drag'

# --- 5. Double click on the empty part of the bar -----------------------------------------------

$r = Rect
$points.blank[0] = [int]($r.Left + 500 * $scale)
if ($Mode -eq 'system') { $points.blank[1] = (Visible).Top + [int](12 * $scale) } else { $points.blank[1] = $r.Top + [int](20 * $scale) }
DoubleClick $points.blank[0] $points.blank[1]
$zoomed = [W]::IsZoomed($script:hwnd)
if ($zoomed) { Result 'PASS' 'a double click on the empty part of the bar maximises' 'the window is maximised' }
else { Result 'FAIL' 'a double click on the empty part of the bar maximises' 'the window is not maximised' }
Shot 'maximised'
$r = Rect
Say "maximised window: left $($r.Left) top $($r.Top) right $($r.Right) bottom $($r.Bottom); screen $([W]::GetSystemMetrics(0)) x $([W]::GetSystemMetrics(1))"
$y2 = if ($Mode -eq 'system') { (Visible).Top + [int](12 * $scale) } else { $r.Top + [int](20 * $scale) }
DoubleClick ([int]($r.Left + 500 * $scale)) $y2
if (-not [W]::IsZoomed($script:hwnd)) { Result 'PASS' 'a second double click restores it' 'the window is not maximised' }
else { Result 'FAIL' 'a second double click restores it' 'the window is still maximised' }

# --- 6. The maximise button ---------------------------------------------------------------------

$r = Rect
if ($Mode -ne 'system') { $points.max = @([int]($r.Right - 69 * $scale), [int]($r.Top + 20 * $scale)) }
else {
    $vis = Visible
    $points.max[0] = [int]($vis.Right - 66 * $scale)
    $points.max[1] = $vis.Top + [int](12 * $scale)
}
Click $points.max[0] $points.max[1]
Start-Sleep -Milliseconds 700
if ([W]::IsZoomed($script:hwnd)) { Result 'PASS' 'pressing the maximise button maximises' 'the window is maximised' }
else { Result 'FAIL' 'pressing the maximise button maximises' 'the window is not maximised' }
$r = Rect
if ($Mode -ne 'system') { $max2 = @([int]($r.Right - 69 * $scale), [int]($r.Top + 20 * $scale)) }
else { $v = Visible; $max2 = @([int]($v.Right - 66 * $scale), ($v.Top + [int](12 * $scale))) }
Click $max2[0] $max2[1]
Start-Sleep -Milliseconds 700
if (-not [W]::IsZoomed($script:hwnd)) { Result 'PASS' 'pressing it again restores' 'the window is not maximised' }
else { Result 'FAIL' 'pressing it again restores' 'the window is still maximised' }

# --- 7. The system menu: a right click on the bar, and Alt+Space ------------------------------------

$r = Rect
$by = if ($Mode -eq 'system') { (Visible).Top + [int](12 * $scale) } else { $r.Top + [int](20 * $scale) }
RightClick ([int]($r.Left + 500 * $scale)) $by
$open = MenuOpen
Shot 'right-click'
if ($open) { Result 'PASS' 'a right click on the empty part of the bar shows the system menu' 'a menu window is open' }
else { Result 'FAIL' 'a right click on the empty part of the bar shows the system menu' 'no menu window is open' }
Escape
Click $points.page[0] $points.page[1]
[System.Windows.Forms.SendKeys]::SendWait('% ')
Start-Sleep -Milliseconds 700
$open = MenuOpen
Shot 'alt-space'
if ($open) { Result 'PASS' 'Alt+Space shows the system menu' 'a menu window is open' }
else { Result 'FAIL' 'Alt+Space shows the system menu' 'no menu window is open' }
Escape
Escape

# --- 8. Resizing by an edge ----------------------------------------------------------------------

$r = Rect
$before = $r.Right - $r.Left
Drag ($r.Right - 3) ($r.Bottom - 3) 100 80
$r = Rect
$grew = ($r.Right - $r.Left) - $before
if ($grew -ge 60) { Result 'PASS' 'dragging the bottom right corner resizes the window' "the window grew by $grew" }
else { Result 'FAIL' 'dragging the bottom right corner resizes the window' "the window grew by $grew for a drag of 100" }
Shot 'after-resize'

# --- 9. High contrast ----------------------------------------------------------------------------

$hc = New-Object W+HIGHCONTRAST
$hc.cbSize = [System.Runtime.InteropServices.Marshal]::SizeOf($hc)
$hc.dwFlags = 0x1 -bor 0x2
$hc.lpszDefaultScheme = 'High Contrast Black'
$set = [W]::SystemParametersInfo(0x43, $hc.cbSize, [ref]$hc, 0x2)
Start-Sleep -Seconds 4
Say "SystemParametersInfo(SPI_SETHIGHCONTRAST, on): $set"
Shot 'high-contrast'
$seen = @(Select-String -Path $log -Pattern 'high contrast on').Count
if ($seen -gt 0) { Result 'PASS' 'the program is told that a high-contrast theme is on' 'the probe read it from Windows and drew the bar and the page in the theme colours' }
else { Result 'INFO' 'the program is told that a high-contrast theme is on' "the probe did not see it (the call returned $set)" }
$hc.dwFlags = 0x2
$hc.lpszDefaultScheme = $null
[void][W]::SystemParametersInfo(0x43, $hc.cbSize, [ref]$hc, 0x2)
Start-Sleep -Seconds 3
Shot 'high-contrast-off'

# --- 10. The minimise and close buttons ---------------------------------------------------------

$r = Rect
if ($Mode -ne 'system') {
    $minp = @([int]($r.Right - 115 * $scale), [int]($r.Top + 20 * $scale))
    $closep = @([int]($r.Right - 23 * $scale), [int]($r.Top + 20 * $scale))
} else {
    $v = Visible
    $minp = @([int]($v.Right - 112 * $scale), ($v.Top + [int](12 * $scale)))
    $closep = @([int]($v.Right - 20 * $scale), ($v.Top + [int](12 * $scale)))
}
Click $minp[0] $minp[1]
Start-Sleep -Milliseconds 900
if ([W]::IsIconic($script:hwnd)) { Result 'PASS' 'pressing the minimise button minimises' 'the window is minimised' }
else { Result 'FAIL' 'pressing the minimise button minimises' 'the window is not minimised' }
[void][W]::ShowWindow($script:hwnd, 9)
Start-Sleep -Milliseconds 900
[void][W]::SetForegroundWindow($script:hwnd)
$r = Rect
if ($Mode -ne 'system') { $closep = @([int]($r.Right - 23 * $scale), [int]($r.Top + 20 * $scale)) }
else { $v = Visible; $closep = @([int]($v.Right - 20 * $scale), ($v.Top + [int](12 * $scale))) }
Click $closep[0] $closep[1]
Start-Sleep -Seconds 3
$process.Refresh()
if ($process.HasExited) { Result 'PASS' 'pressing the close button closes the window' "the program ended with $($process.ExitCode)" }
else { Result 'FAIL' 'pressing the close button closes the window' 'the program is still running'; Stop-Process -Id $process.Id -Force }

Say '--- what the probe printed ---'
Get-Content $log | ForEach-Object { Say "probe: $_" }
if (Test-Path $err) { Get-Content $err | ForEach-Object { Say "probe (error output): $_" } }
exit 0
