param([string]$DataDirectory = 'build/import06/manual-data', [int]$Port = 18331, [switch]$AllowWordCom)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'enter-env.ps1')
$env:BRUSH_DOCUMENT_PYTHON = Join-Path $projectRoot 'build/import06/venv/Scripts/python.exe'
if (-not (Test-Path -LiteralPath $env:BRUSH_DOCUMENT_PYTHON)) { throw 'Create build/import06/venv and install document-worker requirements first.' }
$env:BRUSH_DOCUMENT_SCRIPT = Join-Path $projectRoot 'packages/document-worker/worker.py'
$env:BRUSH_DOCUMENT_TMP = Join-Path $projectRoot 'build/import06/tasks'
$env:PYTHONPYCACHEPREFIX = Join-Path $projectRoot 'build/import06/pycache'
$env:BRUSH_DATA_DIR = [IO.Path]::GetFullPath((Join-Path $projectRoot $DataDirectory))
$env:BRUSH_DOCUMENT_LOCK = Join-Path $env:BRUSH_DATA_DIR 'document-worker.lock'
$env:BRUSH_LISTEN = "127.0.0.1:$Port"
$env:BRUSH_ALLOW_WORD_COM = if ($AllowWordCom) { '1' } else { '0' }
$env:CARGO_TARGET_DIR = Join-Path $projectRoot 'build/cargo-target'
Push-Location -LiteralPath $projectRoot
try {
    cargo build -p brush-server
    if ($LASTEXITCODE -ne 0) { throw 'Server build failed' }
    & (Join-Path $env:CARGO_TARGET_DIR 'debug/brush-server.exe')
} finally { Pop-Location }
