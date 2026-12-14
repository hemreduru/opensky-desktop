# Windows synthetic Turkish evaluation. Requires the installed Tolga voice.
$ErrorActionPreference = 'Stop'
if (!$env:OPENSKY_TEST_AUDIO) { throw 'Set OPENSKY_TEST_AUDIO to an empty directory for synthetic recordings.' }
$directory = Get-Item -LiteralPath $env:OPENSKY_TEST_AUDIO
if (Get-ChildItem -LiteralPath $directory -Force) { throw 'Test directory must be empty.' }
$voice = New-Object -ComObject SAPI.SpVoice
$token = New-Object -ComObject SAPI.SpObjectToken
$token.SetId('HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Speech_OneCore\Voices\Tokens\MSTTS_V110_trTR_Tolga')
$voice.Voice = $token
$phrases = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'turkish.txt') -Encoding utf8
for ($i=0; $i -lt $phrases.Count; $i++) {
    $stream = New-Object -ComObject SAPI.SpFileStream
    $stream.Format.Type=18
    $stream.Open((Join-Path $directory.FullName "$i.wav"),3,$false)
    try {
        $voice.AudioOutputStream=$stream
        [void]$voice.Speak($phrases[$i])
    } finally { $stream.Close() }
}
cargo test --workspace --locked --test turkish -- --ignored --nocapture
if ($LASTEXITCODE -ne 0) { throw 'Speech trial did not pass.' }
