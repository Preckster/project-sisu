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
    [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int height, bool repaint);
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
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
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $r = New-Object W+RECT
    $r.Left = $b.Left; $r.Top = $b.Top; $r.Right = $b.Right; $r.Bottom = $b.Bottom
    $w = $r.Right - $r.Left
    $h = $r.Bottom - $r.Top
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
$r0 = Rect
$script:width = $r0.Right - $r0.Left
$script:height = $r0.Bottom - $r0.Top
$script:pts = @{}

# Asks Windows where the parts are now, and keeps the places in $script:pts. For the window with
# the system's title bar, the title bar is scanned from left to right with WM_NCHITTEST. For the
# other two the bar is the probe's own, and its places are known from its layout.
function Layout([bool]$print = $false)
{
    $r = Rect
    $pts = @{}
    if ($Mode -eq 'system') {
        $y = (Visible).Top + [int](12 * $scale)
        $ranges = @{}
        for ($x = $r.Left; $x -lt $r.Right; $x++) {
            $code = Hit $x $y
            if (-not $ranges.ContainsKey($code)) { $ranges[$code] = @($x, $x) } else { $ranges[$code][1] = $x }
        }
        if ($print) {
            foreach ($code in ($ranges.Keys | Sort-Object { $ranges[$_][0] })) {
                Say "scan of the system title bar at y=${y}: $(HitName $code) from x=$($ranges[$code][0]) to x=$($ranges[$code][1])"
            }
        }
        $mid = { param($code) if ($ranges.ContainsKey($code)) { [int](($ranges[$code][0] + $ranges[$code][1]) / 2) } else { $null } }
        $pts.blank = @((& $mid 2), $y)
        # The three buttons are where Windows draws them, 46 wide at 96 dpi, from the right edge of
        # the visible frame (UI Automation says the same). The scan above is what the window itself
        # answers when it is asked by a message, and that uses the older, narrower sizes of the
        # buttons, so a press is aimed by the drawing, not by the scan.
        $edge = (Visible).Right
        $pts.min = @([int]($edge - 115 * $scale), $y)
        $pts.max = @([int]($edge - 69 * $scale), $y)
        $pts.close = @([int]($edge - 23 * $scale), $y)
        $pts.sysmenu = @((& $mid 3), $y)
        $pts.tab = @($null, $null)
    } else {
        $origin = New-Object W+POINT
        [void][W]::ClientToScreen($script:hwnd, [ref]$origin)
        $c = New-Object W+RECT
        [void][W]::GetClientRect($script:hwnd, [ref]$c)
        $right = $origin.X + $c.Right
        $top = $origin.Y
        $y = $top + [int](20 * $scale)
        $pts.blank = @([int]($origin.X + 500 * $scale), $y)
        $pts.min = @([int]($right - 115 * $scale), $y)
        $pts.max = @([int]($right - 69 * $scale), $y)
        $pts.close = @([int]($right - 23 * $scale), $y)
        $pts.tab = @([int]($origin.X + 108 * $scale), [int]($top + 24 * $scale))
    }
    $pts.page = @([int](($r.Left + $r.Right) / 2), [int]($r.Bottom - 80))
    $script:pts = $pts
}

# Puts the window back where the next step expects it: not minimised, not maximised, near the
# top left of the screen (the runner's screen is small), as large as it was, and in front.
function Place()
{
    if ([W]::IsIconic($script:hwnd)) { [void][W]::ShowWindow($script:hwnd, 9); Start-Sleep -Milliseconds 800 }
    if ([W]::IsZoomed($script:hwnd)) { [void][W]::ShowWindow($script:hwnd, 9); Start-Sleep -Milliseconds 800 }
    for ($i = 0; $i -lt 6; $i++) {
        [void][W]::MoveWindow($script:hwnd, 20, 20, $script:width, $script:height, $true)
        Start-Sleep -Milliseconds 500
        $now = Rect
        if (($now.Right - $now.Left) -eq $script:width -and ($now.Bottom - $now.Top) -eq $script:height -and $now.Left -eq 20 -and $now.Top -eq 20) { break }
    }
    [void][W]::SetForegroundWindow($script:hwnd)
    Start-Sleep -Milliseconds 300
    Layout
}

Place
Layout $true
$pts = $script:pts

# --- 1. What Windows is told is under the mouse (WM_NCHITTEST) -----------------------------------

foreach ($part in 'blank', 'min', 'max', 'close', 'sysmenu', 'tab', 'page') {
    if ($pts.ContainsKey($part) -and $null -ne $pts[$part][0]) {
        $code = Hit $pts[$part][0] $pts[$part][1]
        Result 'INFO' "hit-test $part" "WM_NCHITTEST at ($($pts[$part][0]), $($pts[$part][1])) is $(HitName $code) ($code)"
    }
}
$r = Rect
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
if ($null -ne $pts.max[0]) {
    $code = Hit $pts.max[0] $pts.max[1]
    if ($code -eq 9) {
        Result 'PASS' 'snap layouts: the maximise button answers HTMAXBUTTON' 'Windows 11 shows its snap layouts menu when the mouse rests on a button that answers this'
    } else {
        Result 'FAIL' 'snap layouts: the maximise button answers HTMAXBUTTON' "it answers $(HitName $code), so Windows 11 shows no snap layouts menu there"
    }
} else {
    Result 'FAIL' 'snap layouts: the maximise button answers HTMAXBUTTON' 'there is no maximise button of the system to ask'
}

# --- 2. The tab is still a button of the page ---------------------------------------------------

if ($null -ne $pts.tab[0]) {
    $before = TabPresses
    Click $pts.tab[0] $pts.tab[1]
    Start-Sleep -Milliseconds 400
    $after = TabPresses
    if ($after -gt $before) { Result 'PASS' 'a press on the tab reaches the page' "the probe counted $after" }
    else { Result 'FAIL' 'a press on the tab reaches the page' 'the probe counted none' }
}

# --- 3. What it looks like with the mouse over the maximise button ------------------------------------

MoveMouse $pts.max[0] $pts.max[1]
Start-Sleep -Milliseconds 1500
Shot 'over-maximise'
Result 'INFO' 'the mouse rests on the maximise button for 1.5 s' "a menu window is open: $(MenuOpen) (snap layouts is a flyout of Windows 11 only, and this is $os)"

# --- 4. Dragging the window by the empty part of the bar ------------------------------------------

Place
$pts = $script:pts
$before = Rect
Drag $pts.blank[0] $pts.blank[1] 150 100
$after = Rect
$moved = ($after.Left - $before.Left)
$movedDown = ($after.Top - $before.Top)
if ($moved -ge 100 -and $movedDown -ge 60) { Result 'PASS' 'dragging the empty part of the bar moves the window' "moved by ($moved, $movedDown) for a drag of (150, 100)" }
else { Result 'FAIL' 'dragging the empty part of the bar moves the window' "moved by ($moved, $movedDown) for a drag of (150, 100)" }
Shot 'after-drag'

# --- 5. Double click on the empty part of the bar -----------------------------------------------

Place
$pts = $script:pts
DoubleClick $pts.blank[0] $pts.blank[1]
if ([W]::IsZoomed($script:hwnd)) { Result 'PASS' 'a double click on the empty part of the bar maximises' 'the window is maximised' }
else { Result 'FAIL' 'a double click on the empty part of the bar maximises' 'the window is not maximised' }
Shot 'maximised'
$r = Rect
Say "maximised window: left $($r.Left) top $($r.Top) right $($r.Right) bottom $($r.Bottom); screen $([W]::GetSystemMetrics(0)) x $([W]::GetSystemMetrics(1))"
Layout
$pts = $script:pts
DoubleClick $pts.blank[0] $pts.blank[1]
if (-not [W]::IsZoomed($script:hwnd)) { Result 'PASS' 'a second double click restores it' 'the window is not maximised' }
else { Result 'FAIL' 'a second double click restores it' 'the window is still maximised' }

# --- 6. The maximise button ---------------------------------------------------------------------

Place
$pts = $script:pts
Click $pts.max[0] $pts.max[1]
Start-Sleep -Milliseconds 800
if ([W]::IsZoomed($script:hwnd)) { Result 'PASS' 'pressing the maximise button maximises' 'the window is maximised' }
else { Result 'FAIL' 'pressing the maximise button maximises' 'the window is not maximised' }
Layout
$pts = $script:pts
Click $pts.max[0] $pts.max[1]
Start-Sleep -Milliseconds 800
if (-not [W]::IsZoomed($script:hwnd)) { Result 'PASS' 'pressing it again restores' 'the window is not maximised' }
else { Result 'FAIL' 'pressing it again restores' 'the window is still maximised' }

# --- 7. The system menu: a right click on the bar, and Alt+Space ------------------------------------

Place
$pts = $script:pts
RightClick $pts.blank[0] $pts.blank[1]
$open = MenuOpen
Shot 'right-click'
if ($open) { Result 'PASS' 'a right click on the empty part of the bar shows the system menu' 'a menu window is open' }
else { Result 'FAIL' 'a right click on the empty part of the bar shows the system menu' 'no menu window is open' }
Escape
Escape
Place
$pts = $script:pts
Click $pts.page[0] $pts.page[1]
[void][W]::SetForegroundWindow($script:hwnd)
[System.Windows.Forms.SendKeys]::SendWait('% ')
Start-Sleep -Milliseconds 800
$open = MenuOpen
Shot 'alt-space'
if ($open) { Result 'PASS' 'Alt+Space shows the system menu' 'a menu window is open' }
else { Result 'FAIL' 'Alt+Space shows the system menu' 'no menu window is open' }
Escape
Escape

# --- 8. Resizing by the corner ------------------------------------------------------------------

Place
$r = Rect
$before = $r.Right - $r.Left
Drag ($r.Right - 3) ($r.Bottom - 3) 60 40
$r = Rect
$grew = ($r.Right - $r.Left) - $before
if ($grew -ge 40) { Result 'PASS' 'dragging the bottom right corner resizes the window' "the window grew by $grew for a drag of 60" }
else { Result 'FAIL' 'dragging the bottom right corner resizes the window' "the window grew by $grew for a drag of 60" }
Shot 'after-resize'

# --- 9. The minimise button ---------------------------------------------------------------------

Place
Start-Sleep -Milliseconds 1000
if ([W]::IsZoomed($script:hwnd)) { Say 'the window was maximised before the press on minimise; putting it back'; Place }
$pts = $script:pts
$now = Rect
Say "before the press on minimise: window ($($now.Left), $($now.Top), $($now.Right), $($now.Bottom)), maximised: $([W]::IsZoomed($script:hwnd)), the press is at ($($pts.min[0]), $($pts.min[1])), which answers $(HitName (Hit $pts.min[0] $pts.min[1]))"
Click $pts.min[0] $pts.min[1]
$states = @()
for ($i = 0; $i -lt 6; $i++) { Start-Sleep -Milliseconds 400; $states += [W]::IsIconic($script:hwnd) }
Shot 'after-minimise'
Say "after the press on the minimise button, minimised after 0.4 s, 0.8 s ...: $($states -join ', ')"
if ($states -contains $true) { Result 'PASS' 'pressing the minimise button minimises' 'the window is minimised' }
else { Result 'FAIL' 'pressing the minimise button minimises' "the window is not minimised (the press was at ($($pts.min[0]), $($pts.min[1])), which answers $(HitName (Hit $pts.min[0] $pts.min[1])))" }

# --- 9b. High contrast ---------------------------------------------------------------------------

Place
$hc = New-Object W+HIGHCONTRAST
$hc.cbSize = [System.Runtime.InteropServices.Marshal]::SizeOf($hc)
$hc.dwFlags = 0x1 -bor 0x2
$hc.lpszDefaultScheme = 'High Contrast Black'
$set = [W]::SystemParametersInfo(0x43, $hc.cbSize, [ref]$hc, 0x2)
Start-Sleep -Seconds 4
Say "SystemParametersInfo(SPI_SETHIGHCONTRAST, on): $set"
Shot 'high-contrast'
$seen = @(Select-String -Path $log -Pattern 'high contrast on').Count
if ($seen -gt 0) { Result 'PASS' 'the program is told that a high-contrast theme is on' 'the probe read it from Windows and drew the bar and the page in the theme colours (see the picture)' }
else { Result 'INFO' 'the program is told that a high-contrast theme is on' "the probe did not see it (the call returned $set)" }
$hc.dwFlags = 0x2
$hc.lpszDefaultScheme = $null
[void][W]::SystemParametersInfo(0x43, $hc.cbSize, [ref]$hc, 0x2)
Start-Sleep -Seconds 3
Shot 'high-contrast-off'

# --- 10. The close button -----------------------------------------------------------------------

Place
$pts = $script:pts
Click $pts.close[0] $pts.close[1]
Start-Sleep -Seconds 3
$process.Refresh()
if ($process.HasExited) { Result 'PASS' 'pressing the close button closes the window' "the program ended with $($process.ExitCode)" }
else { Result 'FAIL' 'pressing the close button closes the window' 'the program is still running'; Stop-Process -Id $process.Id -Force }

Say '--- what the probe printed ---'
Get-Content $log | ForEach-Object { Say "probe: $_" }
if (Test-Path $err) { Get-Content $err | ForEach-Object { Say "probe (error output): $_" } }
exit 0
