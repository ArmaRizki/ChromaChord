# Uji APK rilis arm64 di ponsel ARM fisik.
#
# Skrip ini memasang APK, memastikan proses benar-benar memakai arm64-v8a,
# lalu memantau analisis: waktu yang ditampilkan aplikasi dan puncak memori.
# Aplikasi tidak bisa diotomasi sepenuhnya karena pemilihan berkas lewat
# pemilih sistem, jadi satu langkah tetap manual.
#
# Pakai:
#   powershell -ExecutionPolicy Bypass -File tools\check-arm64.ps1
#   powershell -ExecutionPolicy Bypass -File tools\check-arm64.ps1 -Apk dist\ChromaChord-1.0.0-release.apk -TimeoutSec 600
#
# Syarat: adb ada di PATH atau di %LOCALAPPDATA%\Android\Sdk\platform-tools,
# ponsel tersambung dengan USB debugging aktif, dan berkas uji BELUM pernah
# dianalisis (analisis yang tersimpan di cache tidak menjalankan model lagi).

param(
    [string]$Apk = "dist\ChromaChord-1.0.0-release.apk",
    [int]$TimeoutSec = 420,
    [int]$IntervalSec = 3
)

$ErrorActionPreference = "Stop"

function Resolve-Adb {
    $cmd = Get-Command adb -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    $guess = Join-Path $env:LOCALAPPDATA "Android\Sdk\platform-tools\adb.exe"
    if (Test-Path $guess) { return $guess }
    throw "adb tidak ditemukan. Pasang platform-tools atau tambahkan ke PATH."
}

$adb = Resolve-Adb
if (-not (Test-Path $Apk)) { throw "APK tidak ada: $Apk" }
$Apk = (Resolve-Path $Apk).Path

Write-Host "== 1. Perangkat =="
$devices = & $adb devices | Select-String -Pattern "\sdevice$"
if (-not $devices) { throw "Tidak ada perangkat tersambung. Cek kabel dan USB debugging." }
if ($devices.Count -gt 1) { throw "Lebih dari satu perangkat tersambung. Cabut yang lain." }
Write-Host ("   {0}" -f $devices.Line.Trim())

$abi = (& $adb shell getprop ro.product.cpu.abi) -join ""
$abiList = (& $adb shell getprop ro.product.cpu.abilist) -join ""
Write-Host "   abi      : $($abi.Trim())"
Write-Host "   abilist  : $($abiList.Trim())"
if ($abiList -notmatch "arm64-v8a") {
    throw "Perangkat ini tidak punya arm64-v8a. APK rilis tidak akan berjalan di sini."
}

Write-Host "== 2. Pasang APK =="
$out = & $adb install -r $Apk 2>&1
if ($LASTEXITCODE -ne 0) { $out | ForEach-Object { Write-Host "   $_" }; throw "Instalasi gagal." }
Write-Host "   terpasang"

# pm dump menyebut ABI yang benar-benar dipakai proses, bukan yang didukung.
$dump = & $adb shell pm dump id.chromachord 2>&1
$primary = ($dump | Select-String -Pattern "primaryCpuAbi=(\S+)").Matches.Groups[1].Value
Write-Host "   primaryCpuAbi: $primary"
if ($primary -ne "arm64-v8a") {
    Write-Host "   PERINGATAN: proses tidak memakai arm64-v8a. Hasil di bawah tidak sah."
}

Write-Host "== 3. Bersihkan log dan buka aplikasi =="
& $adb logcat -c 2>&1 | Out-Null
& $adb shell am force-stop id.chromachord 2>&1 | Out-Null
& $adb shell am start -n id.chromachord/.MainActivity 2>&1 | Out-Null
Start-Sleep -Seconds 3

Write-Host ""
Write-Host "== 4. Sekarang di ponsel =="
Write-Host "   1. Ketuk Tambah, pilih berkas audio yang BELUM pernah dianalisis."
Write-Host "   2. Biarkan analisis berjalan sampai bagan akor muncul."
Write-Host ""
Write-Host "Skrip memantau sendiri: berhenti saat 'birama' muncul atau setelah $TimeoutSec detik."
Write-Host ""

$maxElapsed = -1
$peakPssKb = 0
$done = $false
$sw = [System.Diagnostics.Stopwatch]::StartNew()
$tmp = Join-Path $env:TEMP "cc-arm64-dump.xml"

while ($sw.Elapsed.TotalSeconds -lt $TimeoutSec) {
    # Memori: satu baris TOTAL PSS dari dumpsys meminfo.
    $mem = & $adb shell dumpsys meminfo id.chromachord 2>&1
    $pssLine = $mem | Select-String -Pattern "^\s*TOTAL\s+(\d+)" | Select-Object -First 1
    if ($pssLine) {
        $pss = [int]$pssLine.Matches.Groups[1].Value
        if ($pss -gt $peakPssKb) { $peakPssKb = $pss }
    }

    # Waktu: penghitung "N detik" di layar analisis.
    & $adb shell uiautomator dump /sdcard/cc-dump.xml 2>&1 | Out-Null
    & $adb shell cat /sdcard/cc-dump.xml > $tmp 2>&1
    if ((Test-Path $tmp) -and (Get-Item $tmp).Length -gt 0) {
        $xml = [System.IO.File]::ReadAllText($tmp, [System.Text.Encoding]::UTF8)
        $sec = [regex]::Match($xml, 'text="(\d+) detik"')
        if ($sec.Success) {
            $v = [int]$sec.Groups[1].Value
            if ($v -gt $maxElapsed) { $maxElapsed = $v }
        }
        if ($xml -match 'birama' -and $maxElapsed -ge 0) { $done = $true; break }
    }

    $state = if ($maxElapsed -ge 0) { "analisis $maxElapsed s" } else { "menunggu berkas dipilih" }
    Write-Host ("   [{0,4:N0}s] {1,-28} puncak PSS {2,6:N0} MB" -f $sw.Elapsed.TotalSeconds, $state, ($peakPssKb / 1024))
    Start-Sleep -Seconds $IntervalSec
}

$sw.Stop()

Write-Host ""
Write-Host "== 5. Hasil =="
if ($done) {
    Write-Host ("   analisis selesai: {0} detik (dari penghitung di layar)" -f $maxElapsed)
} elseif ($maxElapsed -ge 0) {
    Write-Host ("   analisis berjalan minimal {0} detik, belum selesai saat batas waktu" -f $maxElapsed)
} else {
    Write-Host "   tidak ada analisis terdeteksi (berkas tidak dipilih, atau sudah di-cache)"
}
Write-Host ("   puncak memori   : {0:N0} MB PSS" -f ($peakPssKb / 1024))

$crash = & $adb logcat -b crash -d 2>&1 | Select-String -Pattern "id.chromachord|FATAL EXCEPTION|libonnxruntime|libct_jni"
Write-Host "   jejak crash     : $(if ($crash) { 'ADA - lihat di bawah' } else { 'tidak ada' })"
if ($crash) { $crash | ForEach-Object { Write-Host "     $_" } }

$native = & $adb logcat -d 2>&1 | Select-String -Pattern "Fatal signal|UnsatisfiedLinkError|dlopen failed"
Write-Host "   error native    : $(if ($native) { 'ADA - lihat di bawah' } else { 'tidak ada' })"
if ($native) { $native | ForEach-Object { Write-Host "     $_" } }

Write-Host ""
Write-Host "Bandingkan dengan emulator x86_64 (lihat chordcore/README.md, bagian Inference tuning):"
Write-Host "  - 300 detik audio, 6 thread: sekitar 4,8 detik inferensi + DSP"
Write-Host "  - puncak memori 366 detik audio: sekitar 2,0 GB"
Write-Host "Kalau ponsel jauh lebih lambat, catat model dan RAM-nya di chromachord/README.md."
