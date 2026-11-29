param(
    [ValidateRange(1, 16)]
    [int]$Hours
)

if (-not $PSBoundParameters.ContainsKey("Hours")) {
    $Hours = if ((Get-Date).Hour -ge 20) { 10 } else { 5 }
}

$repoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
$pythonPath = Join-Path $repoRoot ".venv\Scripts\python.exe"
if (-not (Test-Path -LiteralPath $pythonPath)) {
    throw "Project virtual environment was not found: $pythonPath"
}

$logDirectory = Join-Path $repoRoot "reports\neural_training\logs"
New-Item -ItemType Directory -Force -Path $logDirectory | Out-Null
$stamp = Get-Date -Format "yyyyMMdd_HHmmss"
$stdoutPath = Join-Path $logDirectory "training_$stamp.out.log"
$stderrPath = Join-Path $logDirectory "training_$stamp.err.log"

$process = Start-Process -FilePath $pythonPath `
    -ArgumentList @("-u", "scripts/ai_neural_train.py", "--hours", "$Hours") `
    -WorkingDirectory $repoRoot `
    -WindowStyle Hidden `
    -RedirectStandardOutput $stdoutPath `
    -RedirectStandardError $stderrPath `
    -PassThru
$process.PriorityClass = "BelowNormal"
$process.WaitForExit()

if ($process.ExitCode -ne 0) {
    throw "Neural training exited with code $($process.ExitCode). See $stderrPath"
}
