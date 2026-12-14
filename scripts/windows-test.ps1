$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Use this harness on a disposable GitHub runner.' }
$env:OPENSKY_FIXTURE = [guid]::NewGuid().ToString()
$file = Join-Path $env:RUNNER_TEMP ($env:OPENSKY_FIXTURE + '.txt')
[System.IO.File]::WriteAllText($file, $env:OPENSKY_FIXTURE)
$process = [System.Diagnostics.Process]::Start('notepad.exe', $file)
try {
    Start-Sleep -Seconds 2
    cargo test --workspace --locked --test native -- --ignored --nocapture
    if ($LASTEXITCODE -ne 0) { throw 'Native Windows pilot failed.' }
} finally {
    if (!$process.HasExited) { $process.Kill() }
}
