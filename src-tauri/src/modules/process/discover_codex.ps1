# Read-only probe. Emit one UTF-8 JSON object per candidate, stable channel first.
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$found = $false
foreach ($name in 'OpenAI.Codex', 'OpenAI.CodexBeta', 'OpenAI.ChatGPT', 'OpenAI.ChatGPT-Desktop') {
    try {
        $packages = @(Get-AppxPackage -Name $name | Sort-Object Version -Descending)
    } catch { continue }
    foreach ($pkg in $packages) {
        if (!$pkg.InstallLocation) { continue }
        try {
            $manifest = Get-AppxPackageManifest -Package $pkg
            $apps = @(foreach ($app in $manifest.Package.Applications.Application) {
                # A standalone ChatGPT installation can have the same executable name.
                if ($name -like 'OpenAI.ChatGPT*' -and $app.Id -notlike 'Codex*' -and
                    $app.VisualElements.DisplayName -notlike 'Codex*') { continue }
                @{ id = [string]$app.Id; exe = [string]$app.Executable }
            })
            if (!$apps.Count) { continue }
            @{ family = $pkg.PackageFamilyName; root = $pkg.InstallLocation; apps = $apps } |
                ConvertTo-Json -Depth 4 -Compress
            if ($apps | Where-Object { $_.id -ne 'Skydive' -and $_.exe -match '(^|[\\/])(ChatGPT|Codex)\.exe$' }) {
                $found = $true
            }
        } catch { continue }
    }
}

# When AppX manifest access fails, pair a real Start menu ID with its package
# on a local volume. Never guess "!App" or use an unrelated ChatGPT shortcut.
if (!$found) {
    try {
        $entries = @(Get-StartApps | Where-Object {
            $_.AppID -match '^OpenAI\.Codex(Beta)?_[\w]+!(?!Skydive$)[\w.-]+$'
        })
        foreach ($entry in $entries) {
            $family, $id = $entry.AppID -split '!', 2
            $name, $publisher = $family -split '_', 2
            $roots = @("$env:ProgramFiles\WindowsApps")
            foreach ($drive in [IO.DriveInfo]::GetDrives()) {
                if ($drive.DriveType -eq 'Fixed') { $roots += (Join-Path $drive.Name 'WindowsApps') }
            }
            $dirs = Get-ChildItem -LiteralPath $roots -Directory -Filter ($name + '_*__' + $publisher) -ErrorAction SilentlyContinue
            foreach ($dir in ($dirs | Sort-Object { [version]($_.Name.Split('_')[1]) } -Descending)) {
                foreach ($exe in 'app\ChatGPT.exe', 'app\Codex.exe') {
                    if (Test-Path -LiteralPath (Join-Path $dir.FullName $exe) -PathType Leaf) {
                        @{ family = $family; root = $dir.FullName; apps = @(@{id = $id; exe = $exe}) } |
                            ConvertTo-Json -Depth 4 -Compress
                        break
                    }
                }
            }
        }
    } catch { }
}

# Unpackaged installations can register an App Path or a Start menu shortcut.
foreach ($hive in 'HKCU:', 'HKLM:') {
    $key = Get-Item -LiteralPath "$hive\Software\Microsoft\Windows\CurrentVersion\App Paths\Codex.exe" -ErrorAction SilentlyContinue
    if ($key) { @{ local = $key.GetValue('') } | ConvertTo-Json -Compress }
}
foreach ($folder in 'Programs', 'CommonPrograms') {
    $base = [Environment]::GetFolderPath($folder)
    if (!$base) { continue }
    foreach ($file in 'Codex.lnk', 'Codex\Codex.lnk', 'OpenAI\Codex.lnk') {
        $link = Join-Path $base $file
        if (Test-Path -LiteralPath $link -PathType Leaf) {
            try {
                $target = (New-Object -ComObject WScript.Shell).CreateShortcut($link).TargetPath
                if ($target) { @{ local = $target } | ConvertTo-Json -Compress }
            } catch { }
        }
    }
}
