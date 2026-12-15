# Sweep the decoder knobs over the rendered corpus.
# One inference pass per run, so every line is the same audio and labels.
param([string]$Corpus = "eval\corpus", [string]$Reports = "eval\reports")

New-Item -ItemType Directory -Force -Path $Reports | Out-Null
$exe = ".\target\release\ct-cli.exe"
$summary = Join-Path $Reports "sweep.txt"

$variants = @(
  @{ name = "legacy";            spec = "legacy" },
  @{ name = "free";              spec = "start=free" },
  @{ name = "free-p20";          spec = "start=free,penalty=20" },
  @{ name = "free-p25";          spec = "start=free,penalty=25" },
  @{ name = "free-p35";          spec = "start=free,penalty=35" },
  @{ name = "free-p40";          spec = "start=free,penalty=40" },
  @{ name = "free-min04";        spec = "start=free,min=0.4" },
  @{ name = "free-min05";        spec = "start=free,min=0.5" },
  @{ name = "free-min06";        spec = "start=free,min=0.6" },
  @{ name = "mean-p6";           spec = "start=free,scale=mean,penalty=6" },
  @{ name = "mean-p8";           spec = "start=free,scale=mean,penalty=8" },
  @{ name = "mean-p10";          spec = "start=free,scale=mean,penalty=10" },
  @{ name = "mean-p12";          spec = "start=free,scale=mean,penalty=12" }
)

$rows = @()
foreach ($v in $variants) {
  $json = Join-Path $Reports ("sweep-" + $v.name + ".json")
  $null = & $exe eval $Corpus --label $v.name --decoder $v.spec --json $json 2>&1
  if (-not (Test-Path $json)) { Write-Output "$($v.name): FAILED"; continue }
  $a = (Get-Content $json -Raw | ConvertFrom-Json).aggregate
  $rows += [pscustomobject]@{
    label   = $v.name
    majmin  = [math]::Round($a.majmin * 100, 1)
    root    = [math]::Round($a.root * 100, 1)
    seventh = [math]::Round($a.seventh * 100, 1)
    full    = [math]::Round($a.full * 100, 1)
    bndF    = [math]::Round($a.boundaries.f * 100, 1)
    bndP    = [math]::Round($a.boundaries.precision * 100, 1)
    bndR    = [math]::Round($a.boundaries.recall * 100, 1)
    segmin  = [math]::Round($a.segments_per_minute, 2)
    flicker = [math]::Round($a.flicker_per_minute, 2)
  }
  Write-Output ("{0}`t{1}" -f $v.name, $rows[-1])
}

$rows | Format-Table -AutoSize | Out-String | Write-Output
$rows | Export-Csv -Path (Join-Path $Reports "sweep.csv") -NoTypeInformation
