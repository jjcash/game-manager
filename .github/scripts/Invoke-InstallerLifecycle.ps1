# SPDX-License-Identifier: GPL-3.0-or-later
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
Set-StrictMode -Version Latest

if (-not $IsWindows -or $env:GITHUB_ACTIONS -ne 'true' -or
    $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:RUNNER_OS -ne 'Windows') {
    throw 'Installer execution is restricted to the disposable hosted Windows job.'
}

$desktop = Join-Path $PSScriptRoot '../../apps/desktop'
$configPath = Join-Path $desktop 'src-tauri/tauri.conf.json'
$configBytes = [IO.File]::ReadAllBytes($configPath)
$config = (Get-Content -Raw -LiteralPath $configPath) | ConvertFrom-Json -AsHashtable
if ($config.identifier -ne 'io.github.game-manager.desktop' -or $config.productName -ne 'Game Manager') {
    throw 'Installer test identity has changed. Review the retention paths before running.'
}

$data = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) $config.identifier
$roaming = Join-Path ([Environment]::GetFolderPath('ApplicationData')) $config.identifier
$install = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) $config.productName
$app = Join-Path $install 'game-manager.exe'
$uninstaller = Join-Path $install 'uninstall.exe'
$registration = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Game Manager'
$machineRegistration = 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Game Manager'
$machineRegistration32 = 'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Game Manager'
foreach ($path in @($data, $roaming, $install, $registration, $machineRegistration, $machineRegistration32)) {
    if (Test-Path -LiteralPath $path) { throw 'A clean runner with no Game Manager installation or data is required.' }
}

foreach ($name in @('GAME_MANAGER_DATA_DIR', 'GAME_MANAGER_BENCHMARK_DB', 'GAME_MANAGER_SYNTHETIC_ROOT',
        'GAME_MANAGER_BENCHMARK_ARTWORK', 'WEBVIEW2_USER_DATA_FOLDER', 'WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS')) {
    Remove-Item -LiteralPath "Env:$name" -ErrorAction SilentlyContinue
}
$scratch = (New-Item -ItemType Directory -Path (Join-Path $env:RUNNER_TEMP "gm-installer-$env:GITHUB_RUN_ID-$env:GITHUB_RUN_ATTEMPT")).FullName
$env:CARGO_TARGET_DIR = Join-Path $scratch 'target'
$bundle = Join-Path $env:CARGO_TARGET_DIR 'x86_64-pc-windows-msvc/release/bundle/nsis'
$external = Join-Path $scratch 'inert-game.exe'
$lock = Join-Path $data 'database/library.sqlite3.gm-lock'
$fixture = Join-Path $PSScriptRoot 'installer-lifecycle-fixture.py'
$versionA = [version]$config.version
$versionB = [version]::new($versionA.Major, $versionA.Minor, $versionA.Build + 1)

function Build-Package([version]$Version, [string]$Label) {
    Push-Location $desktop
    try {
        $buildLog = Join-Path $scratch "build-$Label.log"
        pnpm desktop:package:windows-dev *> $buildLog
        if ($LASTEXITCODE -ne 0) {
            Get-Content -LiteralPath $buildLog -Tail 40 | ForEach-Object {
                $_ -replace '(?i)[A-Z]:[/\\][^"<>|:]*', '<runner path>'
            }
            throw "Package $Label build failed."
        }
    } finally { Pop-Location }
    $package = Join-Path $bundle "$($config.productName)_${Version}_x64-setup.exe"
    if (-not (Test-Path -LiteralPath $package -PathType Leaf)) { throw "Package $Label was not produced." }
    $saved = Join-Path $scratch "setup-$Label.exe"
    Copy-Item -LiteralPath $package -Destination $saved
    Write-Host "Unsigned test package $Label version $Version SHA-256 $((Get-FileHash -LiteralPath $saved).Hash)"
    return $saved
}

function Invoke-Setup([string]$File, [string]$Arguments, [int]$Expected, [string]$Label) {
    $process = Start-Process -FilePath $File -ArgumentList $Arguments -PassThru
    try {
        if (-not $process.WaitForExit(120000)) {
            $process.Kill($true)
            throw "$Label timed out."
        }
        if ($process.ExitCode -ne $Expected) {
            throw "$Label exited with $($process.ExitCode); expected $Expected."
        }
    } finally { $process.Dispose() }
    Write-Host "$Label exit status verified."
}

function Require-Installation([version]$Version) {
    $state = Get-ItemProperty -LiteralPath $registration
    if ($state.DisplayVersion -ne $Version.ToString() -or $state.InstallLocation.Trim('"') -ne $install -or
        $state.UninstallString.Trim('"') -ne $uninstaller -or
        -not (Test-Path -LiteralPath $app -PathType Leaf) -or
        -not (Test-Path -LiteralPath $uninstaller -PathType Leaf) -or
        (Test-Path -LiteralPath $machineRegistration) -or (Test-Path -LiteralPath $machineRegistration32)) {
        throw "Wrong scope, path or version after installing $Version."
    }
    return (Get-FileHash -LiteralPath $app).Hash
}

function Invoke-Fixture([string]$Action) {
    $proof = python -B $fixture $Action $data $roaming $external 2> (Join-Path $scratch 'fixture-error.log')
    if ($LASTEXITCODE -ne 0) { throw "Synthetic fixture step $Action failed." }
    return $proof
}

function Test-LibraryInitialized {
    python -B $fixture initialized $data $roaming $external 2> (Join-Path $scratch 'readiness-error.log')
    return $LASTEXITCODE -eq 0
}

function Test-LibraryOpen {
    if (-not (Test-Path -LiteralPath $lock -PathType Leaf)) { return $false }
    $file = [IO.File]::Open($lock, 'Open', 'ReadWrite', 'ReadWrite, Delete')
    try {
        $file.Lock(0, 1)
        $file.Unlock(0, 1)
        return $false
    } catch [IO.IOException] {
        if (($_.Exception.HResult -band 0xffff) -ne 33) { throw }
        return $true
    } finally { $file.Dispose() }
}

function Invoke-InstalledApp([string]$Label, [scriptblock]$WhileOpen = {}) {
    $stderr = Join-Path $scratch "app-$Label.stderr"
    $process = Start-Process -FilePath $app -PassThru -RedirectStandardError $stderr
    try {
        $watch = [Diagnostics.Stopwatch]::StartNew()
        do {
            if ($process.HasExited) { throw "$Label exited before opening the library." }
            $process.Refresh()
            if ($process.MainWindowHandle -ne 0 -and (Test-LibraryOpen) -and (Test-LibraryInitialized)) { break }
            if ($watch.Elapsed.TotalSeconds -ge 50) { throw "$Label did not open the default library within 50 seconds." }
            Start-Sleep -Milliseconds 250
        } while ($true)
        & $WhileOpen
        $process.Refresh()
        if ($process.HasExited -or -not (Test-LibraryOpen)) { throw "$Label lost its running app or library lock." }
        if (-not $process.CloseMainWindow() -or -not $process.WaitForExit(20000) -or $process.ExitCode -ne 0) {
            throw "$Label did not close normally."
        }
        if ((Get-Item -LiteralPath $stderr).Length -ne 0) { throw "$Label logged a startup or shutdown diagnostic." }
    } finally {
        if (-not $process.HasExited) { $process.Kill($true); [void]$process.WaitForExit(10000) }
        $process.Dispose()
    }
    Write-Host "$Label opened and closed the default synthetic library."
}

Write-Host "Source $(git rev-parse HEAD), tree $(git rev-parse 'HEAD^{tree}'), Windows build $([Environment]::OSVersion.Version.Build), image $env:ImageVersion"
try {
    $setupA = Build-Package $versionA 'A'
    Invoke-Setup $setupA '/S' 0 'Install A'
    $installedA = Require-Installation $versionA
    Invoke-InstalledApp 'A'
    Invoke-Fixture 'seed'
    $before = Invoke-Fixture 'verify'

    $config.version = $versionB.ToString()
    $config | ConvertTo-Json -Depth 32 | Set-Content -LiteralPath $configPath
    $setupB = Build-Package $versionB 'B'
    [IO.File]::WriteAllBytes($configPath, $configBytes)

    # Run a temporary copy so the installed uninstaller can remove its own original.
    # The documented NSIS _?= argument is last and unquoted, even for paths with spaces.
    $uninstallCopy = Join-Path $scratch 'uninstall.exe'
    Copy-Item -LiteralPath $uninstaller -Destination $uninstallCopy
    Invoke-InstalledApp 'A-running' {
        Invoke-Setup $setupB '/S' 1 'Upgrade while running'
        Invoke-Setup $uninstallCopy "/S _?=$install" 1 'Uninstall while running'
        if ((Require-Installation $versionA) -ne $installedA) { throw 'Running A was replaced.' }
    }
    if ((Invoke-Fixture 'verify') -ne $before) { throw 'Data changed after rejected operations.' }

    Invoke-Setup $setupB '/S' 0 'Upgrade A to B'
    $installedB = Require-Installation $versionB
    Invoke-InstalledApp 'B-after-upgrade'
    Invoke-Setup $setupA '/S' 1 'Refuse downgrade'
    if ((Require-Installation $versionB) -ne $installedB -or (Invoke-Fixture 'verify') -ne $before) {
        throw 'Upgrade or downgrade attempt changed the preserved library or executable.'
    }

    Copy-Item -LiteralPath $uninstaller -Destination $uninstallCopy -Force
    Invoke-Setup $uninstallCopy "/S _?=$install" 0 'Uninstall B'
    foreach ($path in @($app, $uninstaller, $registration, $machineRegistration, $machineRegistration32)) {
        if (Test-Path -LiteralPath $path) { throw 'Uninstall left a registered executable or Installed Apps entry.' }
    }
    if ((Invoke-Fixture 'verify') -ne $before) { throw 'Uninstall did not retain synthetic user data.' }

    Invoke-Setup $setupB '/S' 0 'Reinstall B'
    if ((Require-Installation $versionB) -ne $installedB) { throw 'Reinstalled executable differs.' }
    Invoke-InstalledApp 'B-after-reinstall'
    if ((Invoke-Fixture 'verify') -ne $before) { throw 'Reinstall did not preserve the synthetic library.' }
    Write-Host 'Hosted synthetic lifecycle passed. Database graph, original artwork, recovery and external sentinel verified.'
} finally {
    [IO.File]::WriteAllBytes($configPath, $configBytes)
}
