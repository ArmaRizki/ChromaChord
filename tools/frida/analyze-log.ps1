# analyze-log.ps1
#
# Mengolah JSONL keluaran chordtracker-hooks.js menjadi tabel yang bisa
# dibaca, termasuk menjawab pertanyaan: q (kode/12) -> tipe chord apa?
#
# Pakai:
#   powershell -ExecutionPolicy Bypass -File tools\frida\analyze-log.ps1 `
#       -Log C:\path\ct-hooks.jsonl
#
# Semua perhitungan dilakukan tanpa Python.

param(
    [Parameter(Mandatory = $true)][string]$Log,
    [string]$Dict = "",
    [int]$MaxRows = 60
)

$ErrorActionPreference = 'Stop'

if (-not (Test-Path $Log)) { throw "log tidak ditemukan: $Log" }
if (-not $Dict) {
    $Dict = Join-Path $PSScriptRoot "..\..\app\src\main\assets\dnn_models"
}

function Read-NpyI8([string]$path) {
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $z = [System.IO.Compression.ZipFile]::OpenRead($path)
    $e = $z.Entries[0]
    $ms = New-Object System.IO.MemoryStream
    $e.Open().CopyTo($ms)
    $b = $ms.ToArray()
    $z.Dispose()
    $hlen = [BitConverter]::ToUInt16($b, 8)
    $start = 10 + $hlen
    $cnt = [int](($b.Length - $start) / 8)
    $vals = New-Object 'long[]' $cnt
    [Buffer]::BlockCopy($b, $start, $vals, 0, $b.Length - $start)
    return , $vals
}

# ---------------------------------------------------------------- baca log

$dictDump = $null
$viterbi = New-Object System.Collections.Generic.List[object]
$beats = New-Object System.Collections.Generic.List[object]
$kindCount = @{}
$meters = New-Object System.Collections.Generic.List[string]
$transitions = New-Object System.Collections.Generic.List[object]
$rootData = New-Object System.Collections.Generic.List[object]
$wrappers = New-Object System.Collections.Generic.List[object]

$n = 0
Get-Content $Log | ForEach-Object {
    if (-not $_.Trim()) { return }
    $n++
    try { $o = $_ | ConvertFrom-Json } catch { return }

    if ($kindCount.ContainsKey($o.k)) { $kindCount[$o.k]++ } else { $kindCount[$o.k] = 1 }

    switch ($o.k) {
        'dict.dump'    { $dictDump = $o }
        'viterbi'      { if ($o.states) { $viterbi.Add($o) } }
        'chord.beat'   { $beats.Add($o) }
        'meter'        { $meters.Add("$($o.num)/$($o.den)") }
        'hmm.transition' { $transitions.Add($o) }
        'chord.rootData' { $rootData.Add($o) }
        'code.root'    { $rootData.Add($o) }
        'chord.wrapper' { $wrappers.Add($o) }
    }
}

Write-Output "=== ringkasan ==="
Write-Output ("baris dibaca : {0}" -f $n)
foreach ($k in ($kindCount.Keys | Sort-Object)) {
    Write-Output ("  {0,-16} {1}" -f $k, $kindCount[$k])
}

if ($dictDump) {
    # toleransi: sebagian versi PowerShell membungkus array besar
    # menjadi objek { value: [...], Count: n }
    $dictValues = $dictDump.values
    if ($dictValues -and $dictValues.PSObject.Properties.Name -contains 'value') {
        $dictValues = $dictValues.value
    }

    Write-Output ""
    Write-Output ("=== kamus runtime ({0} indeks, getLastId={1}) ===" -f $dictDump.count, $dictDump.lastId)

    $file = Join-Path $Dict 'acdict_full.npz'
    if (Test-Path $file) {
        $npz = Read-NpyI8 $file
        $same = ($npz.Count -eq $dictValues.Count)
        if ($same) {
            for ($i = 0; $i -lt $npz.Count; $i++) {
                if ([long]$dictValues[$i] -ne $npz[$i]) { $same = $false; break }
            }
        }
        Write-Output ("cocok dengan acdict_full.npz (urutan sama): {0}" -f $same)
    } else {
        Write-Output "acdict_full.npz tidak ditemukan; dilewati"
    }
}

if ($meters.Count -gt 0) {
    Write-Output ""
    Write-Output ("=== meter === {0}" -f (($meters | Group-Object | ForEach-Object { "$($_.Name) x$($_.Count)" }) -join ', '))
}

# ------------------------------------------------ q -> tipe (butuh 2 sumber)

if ($dictDump -and $viterbi.Count -gt 0 -and $beats.Count -gt 0) {

    $map = @{}
    for ($i = 0; $i -lt $dictValues.Count; $i++) {
        $map[$i] = [int]$dictValues[$i]
    }

    # pakai pasangan (state ke-i, beat ke-i) dari analisis pertama
    $v = $viterbi[0]
    $qType = @{}
    $rootOk = 0
    $rootBad = 0

    $limit = [Math]::Min($v.states.Count, $beats.Count)
    for ($i = 0; $i -lt $limit; $i++) {
        $state = [int]$v.states[$i]
        if (-not $map.ContainsKey($state)) { continue }
        $code = $map[$state]
        $q = [int][math]::Floor($code / 12)
        $root = $code % 12

        $b = $beats[$i]
        if ($b.beat -ne $i) { continue }   # beat tidak selaras, lewati

        $t = [int]$b.type
        $key = "$q"
        if (-not $qType.ContainsKey($key)) {
            $qType[$key] = @{ type = $t; count = 0; roots = @{} }
        }
        $qType[$key].count++
        $qType[$key].roots["$root"] = 1

        if ($root -eq [int]$b.root) { $rootOk++ } else { $rootBad++ }
    }

    Write-Output ""
    Write-Output "=== kecocokan root = code % 12 ==="
    Write-Output ("cocok {0} / beda {1} (dari {2} beat yang selaras)" -f $rootOk, $rootBad, ($rootOk + $rootBad))

    if ($qType.Count -gt 0) {
        Write-Output ""
        Write-Output "=== q -> tipe chord (hasil observasi) ==="
        Write-Output ("{0,4}  {1,4}  {2,6}  {3}" -f 'q', 'tipe', 'jumlah', 'root terlihat')
        $rows = $qType.GetEnumerator() | Sort-Object { [int]$_.Key }
        foreach ($e in ($rows | Select-Object -First $MaxRows)) {
            $roots = ($e.Value.roots.Keys | Sort-Object { [int]$_ }) -join ','
            Write-Output ("{0,4}  {1,4}  {2,6}  {3}" -f $e.Key, $e.Value.type, $e.Value.count, $roots)
        }

        $types = @($qType.Values | ForEach-Object { $_.type } | Sort-Object -Unique)
        Write-Output ""
        Write-Output ("tipe unik yang muncul : {0}" -f ($types -join ','))
        Write-Output ("q yang muncul         : {0}" -f $qType.Count)
    } else {
        Write-Output ""
        Write-Output "Tidak ada beat yang selaras index-nya. Lihat pesan di bawah."
    }
} else {
    Write-Output ""
    Write-Output "Butuh dict.dump + viterbi + chord.beat untuk menghitung peta q -> tipe."
}

# ------------------------------------------------ transisi HMM

if ($transitions.Count -gt 0) {
    Write-Output ""
    Write-Output "=== transisi HMM (contoh) ==="
    $transitions |
        Select-Object -First 12 |
        ForEach-Object { Write-Output ("i={0} j={1} fase={2} meter={3} bobot={4}" -f $_.i, $_.j, $_.phase, $_.meter, $_.weight) }
}

# ------------------------------------------------ wrapper

if ($wrappers.Count -gt 0) {
    Write-Output ""
    Write-Output "=== tipe chord yang dibaca UI (chord.wrapper) ==="
    $wrappers |
        Group-Object { "$($_.root)/$($_.type)/$($_.bass)" } |
        Sort-Object Count -Descending |
        Select-Object -First 20 |
        ForEach-Object { Write-Output ("{0,-10} x{1}" -f $_.Name, $_.Count) }
}
