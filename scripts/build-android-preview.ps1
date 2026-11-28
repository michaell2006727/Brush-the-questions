$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'enter-env.ps1')

$source = Join-Path $projectRoot 'apps/android-preview'
$staging = Join-Path $projectRoot 'build/android-preview'
$release = Join-Path $projectRoot 'build/releases'
$log = Join-Path $projectRoot 'build/logs/android-ui-preview-build.log'
$apk = Join-Path $release 'brush-questions-ui-preview.apk'
New-Item -ItemType Directory -Force -Path $staging, $release, (Split-Path $log) | Out-Null

foreach ($folder in 'ui', 'src-tauri') {
    New-Item -ItemType Directory -Force -Path (Join-Path $staging $folder) | Out-Null
    Get-ChildItem -LiteralPath (Join-Path $source $folder) | Copy-Item -Destination (Join-Path $staging $folder) -Recurse -Force
}
Copy-Item -LiteralPath (Join-Path $source 'package.json') -Destination $staging -Force

$previousTarget = $env:CARGO_TARGET_DIR
$previousJobs = $env:CARGO_BUILD_JOBS
try {
    # Reuse the toolchain check's compiled dependency cache when available.
    $checkedTarget = Join-Path $projectRoot 'build/tauri-environment-check/src-tauri/target'
    $registry = Join-Path $env:CARGO_HOME 'registry/src'
    $template = if (Test-Path -LiteralPath $registry) {
        Get-ChildItem -LiteralPath $registry -Directory | ForEach-Object {
            Join-Path $_.FullName 'tauri-2.11.5/mobile/android-codegen/TauriActivity.kt'
        } | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
    }
    $env:CARGO_TARGET_DIR = if ($template -and (Test-Path -LiteralPath $checkedTarget)) { $checkedTarget } else { Join-Path $staging 'target' }
    $env:CARGO_BUILD_JOBS = '4'
    Push-Location -LiteralPath $staging
    try {
        & pnpm.cmd tauri android init --ci --skip-targets-install *> $log
        if ($LASTEXITCODE -ne 0) { throw 'Tauri Android initialization failed' }
        $android = Join-Path $staging 'src-tauri/gen/android/app/src/main'
        $activity = Join-Path $android 'java/com/brushquestions/uipreview/MainActivity.kt'
        if (-not (Test-Path -LiteralPath $activity)) { throw "Generated MainActivity missing: $activity" }
        Copy-Item -LiteralPath (Join-Path $source 'MainActivity.kt') -Destination $activity -Force
        # Tauri's dependency build can reuse a compiled crate without emitting its
        # Kotlin template into this app's separate generated project.
        $generated = Join-Path (Split-Path $activity) 'generated'
        $tauriActivity = Join-Path $generated 'TauriActivity.kt'
        if ($template -and -not (Test-Path -LiteralPath $tauriActivity)) {
            New-Item -ItemType Directory -Path $generated -Force | Out-Null
            (Get-Content -LiteralPath $template -Raw -Encoding UTF8).
                Replace('{{package}}', 'com.brushquestions.uipreview').
                Replace('{{library}}', 'brush_questions_ui_preview_lib') |
                Set-Content -LiteralPath $tauriActivity -Encoding utf8NoBOM
        }
        $manifest = Join-Path $android 'AndroidManifest.xml'
        $content = Get-Content -LiteralPath $manifest -Raw -Encoding UTF8
        if (-not $content.Contains('android:windowSoftInputMode=')) {
            $content = $content.Replace('android:launchMode="singleTask"', 'android:launchMode="singleTask" android:windowSoftInputMode="adjustResize"')
            Set-Content -LiteralPath $manifest -Value $content -Encoding utf8NoBOM
        }
        & pnpm.cmd tauri android build --debug --apk --target aarch64 --ci *>> $log
        if ($LASTEXITCODE -ne 0) { throw 'Tauri APK build failed' }
        $stagedApk = Get-ChildItem -LiteralPath 'src-tauri/gen/android/app/build/outputs/apk' -Recurse -Filter '*debug.apk' | Select-Object -First 1
        if (-not $stagedApk) { throw 'Build succeeded without an APK' }
        $buildTools = Join-Path $env:ANDROID_HOME "build-tools/$($projectConfig.buildTools)"
        & (Join-Path $buildTools 'apksigner.bat') verify --verbose $stagedApk.FullName
        if ($LASTEXITCODE -ne 0) { throw 'Invalid APK signature' }
        $metadata = & (Join-Path $buildTools 'aapt2.exe') dump badging $stagedApk.FullName
        if ($LASTEXITCODE -ne 0 -or $metadata[0] -notmatch "name='com\.brushquestions\.uipreview'" -or
            ($metadata | Where-Object { $_ -like 'native-code:*' }) -ne "native-code: 'arm64-v8a'") {
            throw 'Unexpected APK identity or CPU architecture'
        }
        Copy-Item -LiteralPath $stagedApk.FullName -Destination $apk -Force
        $metadata | Where-Object { $_ -match '^package:|^sdkVersion:|^targetSdkVersion:|^native-code:' }
        Get-FileHash -LiteralPath $apk -Algorithm SHA256
    } catch {
        if (Test-Path -LiteralPath $log) {
            Get-Content -LiteralPath $log | Where-Object { $_.Length -lt 600 } | Select-Object -Last 35
        }
        throw
    } finally { Pop-Location }
} finally {
    $env:CARGO_TARGET_DIR = $previousTarget
    $env:CARGO_BUILD_JOBS = $previousJobs
}
