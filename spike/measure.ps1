# Windows: measures the release build five times with the graphics card and five times without.
# Usage: powershell -ExecutionPolicy Bypass -File measure.ps1 [-Runs 5] [-App path]
param([int]$Runs = 5, [string]$App = "$PSScriptRoot\target\release\rustblock-spike.exe")
New-Item -ItemType Directory -Force "$PSScriptRoot\results" | Out-Null
$out = "$PSScriptRoot\results\Windows-$env:PROCESSOR_ARCHITECTURE.jsonl"
Remove-Item $out -ErrorAction SilentlyContinue
foreach ($force in 0, 1) {
  for ($i = 1; $i -le $Runs; $i++) {
    $env:FLOEM_FORCE_TINY_SKIA = "$force"
    $env:SPIKE_START_MS = "$([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())"
    & $App --bench | Add-Content $out
    if ($LASTEXITCODE -ne 0) { Write-Warning "run $i failed" }
  }
}
Get-Content $out
