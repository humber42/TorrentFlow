# Ejecución prolongada de transferencias aisladas en bucle local desde la raíz del proyecto.
param([ValidateRange(1,1440)][int]$Minutes = 30)
$ErrorActionPreference = 'Stop'
$manifest = 'src-tauri/Cargo.toml'
$report = Join-Path 'src-tauri/target' ('stability-' + (Get-Date -Format yyyyMMdd-HHmmss) + '.csv')
$artifacts = cargo test --manifest-path $manifest --workspace --release --no-run --message-format=json
if ($LASTEXITCODE -ne 0) {throw 'No se pudo compilar'}
$tests = $artifacts | ForEach-Object {ConvertFrom-Json $_} | Where-Object {$_.reason -eq 'compiler-artifact' -and $_.profile.test -and $_.executable -and $_.target.name -in @('torrentflow','transfer_tests')}
if (@($tests).Count -ne 2){throw 'No se encontraron ambos ejecutables de prueba'}
$clock = [Diagnostics.Stopwatch]::StartNew()
$round = 0
do {
    $round++
    foreach($test in $tests){
        $command = $test.executable
        $start = $clock.ElapsedMilliseconds
        $process = Start-Process -FilePath $command -ArgumentList "--test-threads=1" -WindowStyle Hidden -Wait -PassThru
        $code = $process.ExitCode
        [PSCustomObject]@{Round=$round; Test=$test.target.name; ElapsedMs=$clock.ElapsedMilliseconds; DurationMs=($clock.ElapsedMilliseconds-$start); ExitCode=$code} | Export-Csv -Append -Path $report
        if ($code -ne 0){throw "Error en $command. Consulta $report"}
    }
} while($clock.Elapsed.TotalMinutes -lt $Minutes)
Write-Output $report
