param(
    [Parameter(Mandatory = $true, Position = 0)]
    [string]$NewVersion
)

$ErrorActionPreference = 'Stop'
$clean = $NewVersion.Trim().TrimStart('v', 'V')
if ($clean -notmatch '^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$') {
    throw "Phiên bản không hợp lệ '$NewVersion'. Ví dụ hợp lệ: 0.1.1 hoặc 1.0.0"
}

$repoRoot = Split-Path -Parent $PSScriptRoot
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)

function Write-Utf8NoBom([string]$Path, [string]$Text) {
    [System.IO.File]::WriteAllText($Path, $Text, $utf8NoBom)
}

# 1. desktop/package.json
$pkgPath = Join-Path $repoRoot 'desktop\package.json'
$pkgRaw = [System.IO.File]::ReadAllText($pkgPath)
$pkgUpdated = [regex]::Replace($pkgRaw, '("version"\s*:\s*")[^"]+(")', "`${1}$clean`${2}", 1)
Write-Utf8NoBom $pkgPath $pkgUpdated

# 2. desktop/src-tauri/tauri.conf.json
$tauriPath = Join-Path $repoRoot 'desktop\src-tauri\tauri.conf.json'
$tauriRaw = [System.IO.File]::ReadAllText($tauriPath)
$tauriUpdated = [regex]::Replace($tauriRaw, '("version"\s*:\s*")[^"]+(")', "`${1}$clean`${2}", 1)
Write-Utf8NoBom $tauriPath $tauriUpdated

# 3. desktop/src-tauri/Cargo.toml
$cargoPath = Join-Path $repoRoot 'desktop\src-tauri\Cargo.toml'
$cargoRaw = [System.IO.File]::ReadAllText($cargoPath)
$cargoUpdated = [regex]::Replace($cargoRaw, '(?m)^version\s*=\s*"[^"]+"', "version = `"$clean`"", 1)
Write-Utf8NoBom $cargoPath $cargoUpdated

# 4. desktop/src-tauri/Cargo.lock (keep --locked valid)
$cargoLockPath = Join-Path $repoRoot 'desktop\src-tauri\Cargo.lock'
if (Test-Path $cargoLockPath) {
    $lockRaw = [System.IO.File]::ReadAllText($cargoLockPath)
    $lockUpdated = [regex]::Replace(
        $lockRaw,
        '(?ms)(name\s*=\s*"jarvis-desktop"\r?\nversion\s*=\s*")[^"]+(")',
        "`${1}$clean`${2}",
        1
    )
    Write-Utf8NoBom $cargoLockPath $lockUpdated
}

# 5. desktop/package-lock.json (root package version)
$pkgLockPath = Join-Path $repoRoot 'desktop\package-lock.json'
if (Test-Path $pkgLockPath) {
    $pkgLockRaw = [System.IO.File]::ReadAllText($pkgLockPath)
    $pkgLockUpdated = [regex]::Replace(
        $pkgLockRaw,
        '(?ms)("name"\s*:\s*"jarvis-desktop",\r?\n\s*"version"\s*:\s*")[^"]+(")',
        "`${1}$clean`${2}"
    )
    Write-Utf8NoBom $pkgLockPath $pkgLockUpdated
}

# 6. pyproject.toml (optional sync if present)
$pyPath = Join-Path $repoRoot 'pyproject.toml'
if (Test-Path $pyPath) {
    $pyRaw = [System.IO.File]::ReadAllText($pyPath)
    $pyUpdated = [regex]::Replace($pyRaw, '(?m)^version\s*=\s*"[^"]+"', "version = `"$clean`"", 1)
    Write-Utf8NoBom $pyPath $pyUpdated
}

Write-Host "Đã đồng bộ phiên bản Jarvis sang v$clean tại:" -ForegroundColor Green
Write-Host "  - desktop/package.json"
Write-Host "  - desktop/package-lock.json"
Write-Host "  - desktop/src-tauri/tauri.conf.json"
Write-Host "  - desktop/src-tauri/Cargo.toml"
Write-Host "  - desktop/src-tauri/Cargo.lock"
if (Test-Path $pyPath) { Write-Host "  - pyproject.toml" }
Write-Host ""
Write-Host "Bước tiếp theo để phát hành GitHub Release:" -ForegroundColor Cyan
Write-Host "  git add desktop/package.json desktop/package-lock.json desktop/src-tauri/tauri.conf.json desktop/src-tauri/Cargo.toml desktop/src-tauri/Cargo.lock pyproject.toml"
Write-Host "  git commit -m `"chore(release): v$clean`""
Write-Host "  git tag v$clean"
Write-Host "  git push origin HEAD --tags"
