# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# The check of the title bar that the browser window draws itself (issue #546,
# docs/design/ux/title-bar.md, docs/checks.md). It finds the three buttons by name through UI
# Automation (uia-dump), asks Windows what is under the mouse at the parts of the row
# (WM_NCHITTEST), and then drags, maximises, restores, minimises and closes the window with the
# mouse. It needs a desktop that somebody is logged in to.
#
#   check-title-bar.ps1 -Shell preck-shell.exe -Uia uia-dump.exe

param(
    [Parameter(Mandatory = $true)][string]$Shell,
    [Parameter(Mandatory = $true)][string]$Uia
)

$ErrorActionPreference = 'Stop'

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

public static class Title
{
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left, Top, Right, Bottom; }

    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int height, bool repaint);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint f, int dx, int dy, uint d, UIntPtr e);
    [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint f, UIntPtr e);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string cls, string title);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetWindowText(IntPtr h, System.Text.StringBuilder text, int most);

    // Whether a menu is open: a window of the class of menus is shown.
    public static bool MenuOpen()
    {
        IntPtr menu = IntPtr.Zero;
        while ((menu = FindWindowEx(IntPtr.Zero, menu, "#32768", null)) != IntPtr.Zero)
        {
            if (IsWindowVisible(menu)) { return true; }
        }
        return false;
    }
}
'@
[void][Title]::SetProcessDPIAware()

$script:failed = 0

function Check([bool]$ok, [string]$what) {
    if ($ok) { Write-Host "PASS $what" } else { Write-Host "FAIL $what"; $script:failed++ }
}

# Waits up to ten seconds for something to become true.
function Until([scriptblock]$condition) {
    for ($i = 0; $i -lt 100; $i++) {
        if (& $condition) { return $true }
        Start-Sleep -Milliseconds 100
    }
    return $false
}

# The window's elements as uia-dump prints them, with their places on the screen.
function Read-Tree {
    $lines = & $Uia --pid $script:process.Id --wait 60 dump 2>&1
    if ($LASTEXITCODE -ne 0) { throw "uia-dump failed: $lines" }
    return $lines
}

# Only the window's own elements count (they name the framework): a maximised window also has the
# title bar and buttons that Windows adds itself, with the same names and no place.
function Place($lines, [string]$type, [string]$name) {
    $pattern = '^\s*' + $type + ' "' + [regex]::Escape($name) + '" .* at=\((-?\d+),(-?\d+)\) size=(\d+)x(\d+) framework="preck-shell'
    foreach ($line in $lines) {
        if ("$line" -match $pattern) {
            $left = [int]$Matches[1]; $top = [int]$Matches[2]
            $width = [int]$Matches[3]; $height = [int]$Matches[4]
            return @{
                Left = $left; Top = $top; Right = $left + $width; Bottom = $top + $height
                X = $left + [int]($width / 2); Y = $top + [int]($height / 2)
            }
        }
    }
    throw "no $type named `"$name`" with a place in the window's tree"
}

# What Windows is told is at a point of the screen.
function Hit([int]$x, [int]$y) {
    $lparam = [IntPtr](($y -shl 16) -bor ($x -band 0xFFFF))
    return [int][Title]::SendMessage($script:hwnd, 0x84, [IntPtr]::Zero, $lparam).ToInt64()
}

function Rect {
    $r = New-Object Title+RECT
    [void][Title]::GetWindowRect($script:hwnd, [ref]$r)
    return $r
}

function MoveMouse([int]$x, [int]$y) {
    [void][Title]::SetCursorPos($x, $y)
    [Title]::mouse_event(0x1, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 150
}
function Button([uint32]$flags) { [Title]::mouse_event($flags, 0, 0, 0, [UIntPtr]::Zero) }
function Click([int]$x, [int]$y) {
    MoveMouse $x $y
    Button 0x2; Start-Sleep -Milliseconds 60; Button 0x4; Start-Sleep -Milliseconds 500
}
function DoubleClick([int]$x, [int]$y) {
    MoveMouse $x $y
    Button 0x2; Start-Sleep -Milliseconds 30; Button 0x4; Start-Sleep -Milliseconds 60
    Button 0x2; Start-Sleep -Milliseconds 30; Button 0x4; Start-Sleep -Milliseconds 800
}
function RightClick([int]$x, [int]$y) {
    MoveMouse $x $y
    Button 0x8; Start-Sleep -Milliseconds 60; Button 0x10; Start-Sleep -Milliseconds 800
}
# Escape, until no menu is open.
function CloseMenu {
    for ($i = 0; $i -lt 3 -and [Title]::MenuOpen(); $i++) {
        [Title]::keybd_event(0x1B, 0, 0, [UIntPtr]::Zero)
        [Title]::keybd_event(0x1B, 0, 2, [UIntPtr]::Zero)
        Start-Sleep -Milliseconds 500
    }
}
function Drag([int]$x, [int]$y, [int]$dx, [int]$dy) {
    MoveMouse $x $y
    Button 0x2
    Start-Sleep -Milliseconds 100
    for ($i = 1; $i -le 10; $i++) {
        MoveMouse ($x + [int]($dx * $i / 10)) ($y + [int]($dy * $i / 10))
    }
    Button 0x4
    Start-Sleep -Milliseconds 700
}

# The empty part of the row: between the button that opens a tab and the button that minimises.
function Empty($lines) {
    $new = Place $lines 'Button' 'Open a new tab'
    $minimise = Place $lines 'Button' 'Minimize'
    return @{ X = [int](($new.Right + $minimise.Left) / 2); Y = $minimise.Y }
}

$script:errors = [System.IO.Path]::GetTempFileName()

# A folder with a record of the first-run screen, so that the window opens and not that screen
# (docs/design/first-run.md). Each start has a new one.
function Recorded-Folder {
    $folder = Join-Path ([System.IO.Path]::GetTempPath()) ([System.IO.Path]::GetRandomFileName())
    New-Item -ItemType Directory -Force $folder | Out-Null
    Copy-Item (Join-Path $PSScriptRoot '..\..\preck\shell\tests\data\first-run.json') $folder
    return $folder
}

$script:process = Start-Process -FilePath $Shell -ArgumentList '--profile', (Recorded-Folder), '--size', '800x600', 'about:blank' -RedirectStandardError $script:errors -PassThru
try {
    & $Uia --pid $script:process.Id --wait 120 `
        expect Button Minimize expect Button Maximize expect Button Close `
        expect Pane '' expect MenuItem System expect TabItem 'New tab'
    Check ($LASTEXITCODE -eq 0) 'the three buttons, the title bar and the system menu are found by name'

    $script:process.Refresh()
    $script:hwnd = $script:process.MainWindowHandle
    if ($script:hwnd -eq [IntPtr]::Zero) { throw 'the window has no handle' }
    [void][Title]::MoveWindow($script:hwnd, 20, 20, 800, 600, $true)
    [void][Title]::SetForegroundWindow($script:hwnd)
    Start-Sleep -Seconds 2

    $tree = Read-Tree
    $tree | ForEach-Object { Write-Host "uia: $_" }
    $minimise = Place $tree 'Button' 'Minimize'
    $maximise = Place $tree 'Button' 'Maximize'
    $close = Place $tree 'Button' 'Close'
    $tab = Place $tree 'TabItem' 'New tab'
    $new = Place $tree 'Button' 'Open a new tab'
    $empty = Empty $tree

    foreach ($case in @(
            @{ What = 'the minimise button answers HTMINBUTTON'; X = $minimise.X; Y = $minimise.Y; Code = 8 },
            @{ What = 'the maximise button answers HTMAXBUTTON'; X = $maximise.X; Y = $maximise.Y; Code = 9 },
            @{ What = 'the close button answers HTCLOSE'; X = $close.X; Y = $close.Y; Code = 20 },
            @{ What = 'the empty part of the row answers HTCAPTION'; X = $empty.X; Y = $empty.Y; Code = 2 },
            @{ What = 'the middle of a tab is not title bar'; X = $tab.X; Y = $tab.Y; Code = 1 },
            @{ What = 'the top of a tab is not title bar'; X = $tab.X; Y = $tab.Top + 1; Code = 1 },
            @{ What = 'the bottom of a tab is not title bar'; X = $tab.X; Y = $tab.Bottom - 1; Code = 1 },
            @{ What = 'the left of a tab is not title bar'; X = $tab.Left + 1; Y = $tab.Y; Code = 1 },
            @{ What = 'the button that opens a tab is not title bar'; X = $new.X; Y = $new.Y; Code = 1 }
        )) {
        $code = Hit $case.X $case.Y
        Check ($code -eq $case.Code) "$($case.What) (at $($case.X),$($case.Y): $code)"
    }

    # The system menu is for the empty part only. The first step also shows that an open menu is
    # seen, without which the next two would prove nothing.
    RightClick $empty.X $empty.Y
    Check (Until { [Title]::MenuOpen() }) 'a right click on the empty part opens the system menu'
    CloseMenu
    foreach ($case in @(
            @{ What = 'a right click on a tab opens no menu'; Place = $tab },
            @{ What = 'a right click on the button that opens a tab opens no menu'; Place = $new }
        )) {
        RightClick $case.Place.X $case.Place.Y
        Check (-not [Title]::MenuOpen()) $case.What
        CloseMenu
    }
    DoubleClick $tab.X $tab.Y
    Check (-not [Title]::IsZoomed($script:hwnd)) 'a double click on a tab does not maximise'

    $before = Rect
    Drag $empty.X $empty.Y 60 40
    $after = Rect
    Check (($after.Left - $before.Left) -ge 40 -and ($after.Top - $before.Top) -ge 25) `
        "a drag of the empty part moves the window ($($before.Left),$($before.Top) to $($after.Left),$($after.Top))"

    $empty = Empty (Read-Tree)
    DoubleClick $empty.X $empty.Y
    Check (Until { [Title]::IsZoomed($script:hwnd) }) 'a double click on the empty part maximises'
    Start-Sleep -Seconds 1
    $empty = Empty (Read-Tree)
    DoubleClick $empty.X $empty.Y
    Check (Until { -not [Title]::IsZoomed($script:hwnd) }) 'a second double click restores'
    Start-Sleep -Seconds 1

    $maximise = Place (Read-Tree) 'Button' 'Maximize'
    Click $maximise.X $maximise.Y
    Check (Until { [Title]::IsZoomed($script:hwnd) }) 'the maximise button maximises'
    Start-Sleep -Seconds 1
    # The places are looked for again after a resize: give them time, and say what was read.
    $script:tree = Read-Tree
    $placed = Until {
        $script:tree = Read-Tree
        (Place $script:tree 'Button' 'Restore').Right -ne (Place $script:tree 'Button' 'Restore').Left
    }
    $script:tree | ForEach-Object { Write-Host "uia, maximised: $_" }
    Check $placed 'the buttons of the maximised window have places'
    $restore = Place $script:tree 'Button' 'Restore'
    $minimise = Place $script:tree 'Button' 'Minimize'
    $r = Rect
    Write-Host "maximised: window $($r.Left),$($r.Top) to $($r.Right),$($r.Bottom)"
    $code = Hit $restore.X $restore.Y
    Check ($code -eq 9) "the button named Restore answers HTMAXBUTTON (at $($restore.X),$($restore.Y): $code)"
    $code = Hit $minimise.X $minimise.Y
    Check ($code -eq 8) "the maximised minimise button answers HTMINBUTTON (at $($minimise.X),$($minimise.Y): $code)"
    Click $restore.X $restore.Y
    Check (Until { -not [Title]::IsZoomed($script:hwnd) }) 'the button, now named Restore, restores'
    Start-Sleep -Seconds 1

    $minimise = Place (Read-Tree) 'Button' 'Minimize'
    Click $minimise.X $minimise.Y
    Check (Until { [Title]::IsIconic($script:hwnd) }) 'the minimise button minimises'
    [void][Title]::ShowWindow($script:hwnd, 9)
    [void][Title]::SetForegroundWindow($script:hwnd)
    Start-Sleep -Seconds 2

    $close = Place (Read-Tree) 'Button' 'Close'
    Click $close.X $close.Y
    Check (Until { $script:process.HasExited }) 'the close button closes the window and the program ends'
} finally {
    if (-not $script:process.HasExited) {
        & taskkill.exe /PID $script:process.Id /T /F 2>&1 | Out-Null
    }
    Get-Content $script:errors -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "preck-shell: $_" }
    $global:LASTEXITCODE = 0
}

# A page in a minimised window (issue #990): it is hidden, it is shown again when the window
# comes back, and it gets no resize. The page writes what it is told into its title, which is in
# the window's title.
$page = Join-Path ([System.IO.Path]::GetTempPath()) 'preck-minimised.html'
Set-Content -Path $page -Encoding ascii -Value @'
<!doctype html><title>loading</title><script>
var told = [];
function say() { document.title = 'P:' + document.visibilityState + ':' + told.join() + ':'; }
document.addEventListener('visibilitychange', () => { told.push(document.visibilityState); say(); });
addEventListener('resize', () => { told.push('resize'); say(); });
addEventListener('load', say);
</script>
'@

# The title of the window with this handle. The process's MainWindowTitle will not do once the
# window is minimised: it can then be the title of the console that the program was given.
function Title-Of {
    $text = [System.Text.StringBuilder]::new(1024)
    [void][Title]::GetWindowText($script:hwnd, $text, $text.Capacity)
    return $text.ToString()
}

$script:process = Start-Process -FilePath $Shell -ArgumentList '--profile', (Recorded-Folder), '--size', '800x600', ([Uri]$page).AbsoluteUri -RedirectStandardError $script:errors -PassThru
try {
    # A debug build takes a while to open its window.
    & $Uia --pid $script:process.Id --wait 120 expect Button Minimize
    Check ($LASTEXITCODE -eq 0) 'the window on the page is open'
    Check (Until { $script:process.Refresh(); $script:process.MainWindowTitle -like '*P:visible:*' }) "the window's title has what the page is told"
    $script:hwnd = $script:process.MainWindowHandle
    Check ((Title-Of) -like '*P:visible:*') "the page is visible as the window opens: $(Title-Of)"
    [void][Title]::SetForegroundWindow($script:hwnd)
    # What the page is told while the window opens does not count.
    Start-Sleep -Seconds 3
    $before = [regex]::Match((Title-Of), 'P:visible:([^:]*):').Groups[1].Value
    $hidden = (@($before -split ',' | Where-Object { $_ }) + 'hidden') -join ','

    [void][Title]::ShowWindow($script:hwnd, 6)
    Check (Until { [Title]::IsIconic($script:hwnd) }) 'the window is minimised'
    Check (Until { (Title-Of).Contains("P:hidden:${hidden}:") }) "minimised, the page is hidden and not resized: $(Title-Of)"
    Start-Sleep -Seconds 2
    [void][Title]::ShowWindow($script:hwnd, 9)
    [void][Title]::SetForegroundWindow($script:hwnd)
    Check (Until { (Title-Of).Contains("P:visible:${hidden},visible:") }) "restored, the page is visible: $(Title-Of)"
    Start-Sleep -Seconds 2
    Check ((Title-Of).Contains("P:visible:${hidden},visible:")) "and was told no more, no resize: $(Title-Of)"
} finally {
    if (-not $script:process.HasExited) {
        & taskkill.exe /PID $script:process.Id /T /F 2>&1 | Out-Null
    }
    Get-Content $script:errors -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "preck-shell: $_" }
    $global:LASTEXITCODE = 0
}

if ($script:failed -gt 0) {
    Write-Host "check-title-bar: $script:failed step(s) failed"
    exit 1
}
Write-Host 'check-title-bar: the title bar does what a title bar does'
