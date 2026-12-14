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
    cargo test --workspace --locked --test client mcp_native_editor -- --ignored --nocapture
    if ($LASTEXITCODE -ne 0) { throw 'Native MCP pilot failed.' }
} finally {
    if (!$process.HasExited) { $process.Kill() }
}

$env:OPENSKY_BROWSER = [guid]::NewGuid().ToString()
$profilePath = Join-Path $env:RUNNER_TEMP $env:OPENSKY_BROWSER
$page = ([uri](Resolve-Path scripts/browser.html).Path).AbsoluteUri + '#' + $env:OPENSKY_BROWSER
$chrome = Join-Path $env:ProgramFiles 'Google\Chrome\Application\chrome.exe'
$browser = Start-Process -FilePath $chrome -ArgumentList @("--user-data-dir=""$profilePath""", '--no-first-run','--no-default-browser-check','--disable-background-networking','--disable-gpu',"--app=$page") -PassThru
try {
    Start-Sleep -Seconds 4
    cargo test --workspace --locked --test browser -- --ignored --nocapture
    if ($LASTEXITCODE -ne 0) { throw 'Browser pilot failed.' }
} finally {
    if (!$browser.HasExited) { $browser.Kill() }
}
& ./target/debug/opensky-desktop.exe --smoke-test
if ($LASTEXITCODE -ne 0) { throw 'Panel smoke test failed.' }
