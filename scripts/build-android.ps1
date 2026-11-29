# Build staging is generated packaging material; project source stays in apps/.
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'enter-env.ps1')
$source = Join-Path $projectRoot 'apps/android'
$staging = Join-Path $projectRoot 'build/android-framework'
$log = Join-Path $projectRoot 'build/logs/android-framework-build.log'
$release = Join-Path $projectRoot 'build/releases'
$appVersion = (Get-Content -LiteralPath (Join-Path $projectRoot 'package.json') -Raw | ConvertFrom-Json).version
$apk = Join-Path $release "brush-questions-framework-$appVersion-arm64-debug.apk"
New-Item -ItemType Directory -Force -Path $staging, $release, (Split-Path $log) | Out-Null

Push-Location -LiteralPath $projectRoot
try {
    & pnpm.cmd install --frozen-lockfile
    if ($LASTEXITCODE -ne 0) { throw 'Locked frontend dependency install failed' }
    & pnpm.cmd build
    if ($LASTEXITCODE -ne 0) { throw 'Frontend build failed' }
} finally { Pop-Location }

$stagedRust = Join-Path $staging 'src-tauri'
New-Item -ItemType Directory -Force -Path $stagedRust | Out-Null
foreach ($entry in 'src', 'icons', 'build.rs') {
    Copy-Item -LiteralPath (Join-Path $source "src-tauri/$entry") -Destination $stagedRust -Recurse -Force
}
$manifest = (Get-Content -LiteralPath (Join-Path $source 'src-tauri/Cargo.toml') -Raw).
    Replace('version.workspace = true', ('version = "' + $appVersion + '"')).
    Replace('edition.workspace = true', 'edition = "2021"').
    Replace('license.workspace = true', 'license = "Apache-2.0"')
Set-Content -LiteralPath (Join-Path $stagedRust 'Cargo.toml') -Value ($manifest + "`n[workspace]`n") -Encoding utf8NoBOM
Copy-Item -LiteralPath (Join-Path $projectRoot 'Cargo.lock') -Destination (Join-Path $stagedRust 'Cargo.lock') -Force
$config = Get-Content -LiteralPath (Join-Path $source 'src-tauri/tauri.conf.json') -Raw | ConvertFrom-Json
$config.build = @{ frontendDist = '../ui' }
$config | ConvertTo-Json -Depth 20 | Set-Content -LiteralPath (Join-Path $stagedRust 'tauri.conf.json') -Encoding utf8NoBOM
$stagedUi = [IO.Path]::GetFullPath((Join-Path $staging 'ui'))
if ($stagedUi -ne [IO.Path]::GetFullPath((Join-Path $projectRoot 'build/android-framework/ui'))) {
    throw 'Unexpected packaging output path'
}
if (Test-Path -LiteralPath $stagedUi) { Remove-Item -LiteralPath $stagedUi -Recurse -Force }
New-Item -ItemType Directory -Force -Path $stagedUi | Out-Null
Copy-Item -Path (Join-Path $projectRoot 'build/client-dist/*') -Destination $stagedUi -Recurse -Force
@{ name = 'brush-android-packaging'; version = $appVersion; private = $true; scripts = @{ tauri = 'tauri' } } | ConvertTo-Json |
    Set-Content -LiteralPath (Join-Path $staging 'package.json') -Encoding utf8NoBOM

$previousTarget = $env:CARGO_TARGET_DIR
$previousJobs = $env:CARGO_BUILD_JOBS
try {
    $env:CARGO_TARGET_DIR = Join-Path $projectRoot 'build/cargo-target'
    $env:CARGO_BUILD_JOBS = '4'
    Push-Location -LiteralPath $staging
    try {
        & pnpm.cmd tauri android init --ci --skip-targets-install *> $log
        if ($LASTEXITCODE -ne 0) { throw 'Tauri Android initialization failed' }
        # Reuse the reviewed native window/keyboard inset adaptation.
        $activity = Join-Path $stagedRust 'gen/android/app/src/main/java/com/brushquestions/app/MainActivity.kt'
        if (-not (Test-Path -LiteralPath $activity)) { throw 'Generated MainActivity missing' }
        # A cached Tauri dependency may not emit Kotlin templates into a fresh
        # generated project. Use the template from the exact pinned crate.
        $generated = Join-Path (Split-Path $activity) 'generated'
        $tauriActivity = Join-Path $generated 'TauriActivity.kt'
        if (-not (Test-Path -LiteralPath $tauriActivity)) {
            $template = Get-ChildItem -LiteralPath (Join-Path $env:CARGO_HOME 'registry/src') -Directory | ForEach-Object {
                Join-Path $_.FullName 'tauri-2.11.5/mobile/android-codegen/TauriActivity.kt'
            } | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
            if ($template) {
                New-Item -ItemType Directory -Path $generated -Force | Out-Null
                (Get-Content -LiteralPath $template -Raw).
                    Replace('{{package}}', 'com.brushquestions.app').
                    Replace('{{library}}', 'brush_android_lib') |
                    Set-Content -LiteralPath $tauriActivity -Encoding utf8NoBOM
            }
        }
        (Get-Content -LiteralPath (Join-Path $projectRoot 'apps/android-preview/MainActivity.kt') -Raw).
            Replace('package com.brushquestions.uipreview', 'package com.brushquestions.app') |
            Set-Content -LiteralPath $activity -Encoding utf8NoBOM
        $androidManifest = Join-Path $stagedRust 'gen/android/app/src/main/AndroidManifest.xml'
        $manifestXml = Get-Content -LiteralPath $androidManifest -Raw
        if (-not $manifestXml.Contains('android:windowSoftInputMode=')) {
            $manifestXml.Replace('android:launchMode="singleTask"', 'android:launchMode="singleTask" android:windowSoftInputMode="adjustResize"') |
                Set-Content -LiteralPath $androidManifest -Encoding utf8NoBOM
        }
        & pnpm.cmd tauri android build --debug --apk --target aarch64 --ci *>> $log
        if ($LASTEXITCODE -ne 0) { throw 'Tauri Android build failed' }
        $stagedApk = Get-ChildItem -LiteralPath 'src-tauri/gen/android/app/build/outputs/apk' -Recurse -Filter '*debug.apk' | Select-Object -First 1
        if (-not $stagedApk) { throw 'Build succeeded without an APK' }
        $buildTools = Join-Path $env:ANDROID_HOME "build-tools/$($projectConfig.buildTools)"
        & (Join-Path $buildTools 'apksigner.bat') verify --verbose $stagedApk.FullName
        if ($LASTEXITCODE -ne 0) { throw 'Invalid APK signature' }
        $metadata = & (Join-Path $buildTools 'aapt2.exe') dump badging $stagedApk.FullName
        if ($LASTEXITCODE -ne 0 -or $metadata[0] -notmatch "name='com\.brushquestions\.app'" -or
            ($metadata | Where-Object { $_ -like 'native-code:*' }) -ne "native-code: 'arm64-v8a'") {
            throw 'Unexpected APK identity or architecture'
        }
        Copy-Item -LiteralPath $stagedApk.FullName -Destination $apk -Force
        $metadata | Where-Object { $_ -match '^package:|^sdkVersion:|^targetSdkVersion:|^native-code:' }
        Get-FileHash -LiteralPath $apk -Algorithm SHA256
    } finally { Pop-Location }
} catch {
    if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log -Tail 40 }
    throw
} finally {
    $env:CARGO_TARGET_DIR = $previousTarget
    $env:CARGO_BUILD_JOBS = $previousJobs
}
