#Requires -Version 7
# README görsellerini gerçek çizim kodundan üretir (ekrana bir şey açmaz). Önce: cargo build --release. ffmpeg ister.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$kok = Split-Path $PSScriptRoot
$g = "$kok\target\tanitim"
$cikti = "$PSScriptRoot\readme"
New-Item -ItemType Directory -Force $g, $cikti | Out-Null
# Örnek kapaklar: telifli görsel kullanılmaz
ffmpeg -v error -y -f lavfi -i 'gradients=s=512x512:c0=0x10243f:c1=0xff7a3d:x0=0:y0=0:x1=0:y1=512:nb_colors=2:d=1' -f lavfi -i 'color=0xffd68c:s=512x512:d=1' -filter_complex "[1]format=rgba,geq=r='r(X,Y)':g='g(X,Y)':b='b(X,Y)':a='255*lt(hypot(X-256,Y-290),120)*lt(mod(Y,36),27)'[s];[0][s]overlay" -frames:v 1 "$g\a.png"
ffmpeg -v error -y -f lavfi -i 'gradients=s=512x512:c0=0x0b6e6e:c1=0xbfe3c0:x0=0:y0=0:x1=512:y1=512:nb_colors=2:d=1' -frames:v 1 "$g\b.png"
$p = Start-Process "$kok\target\release\notch.exe" '--onizleme', "`"$g`"", 'tanitim', "`"$g\a.png`"", "`"$g\b.png`"" -Wait -PassThru
if ($p.ExitCode) { throw "Çizilemedi ($($p.ExitCode))" }

# En, `pencere_boyu` ile aynı: 884. Boy dosyadan bulunur
foreach ($f in Get-ChildItem $g -Filter *.bgra) {
    if ($f.BaseName -eq 'film') { continue }
    $w = 1768; $h = $f.Length / 4 / $w
    # Kapalı çentik küçük: yakından gösterilir
    $kirp = switch ($f.BaseName) { 'settings' { "${w}:1080:0:0" } 'widgets' { '1060:384:660:0' } default { "${w}:640:0:0" } }
    ffmpeg -v error -y -f rawvideo -pix_fmt bgra -s "${w}x$h" -i $f.FullName -vf "crop=${kirp},scale=1200:-2:flags=lanczos,format=rgb24" -frames:v 1 "$cikti\$($f.BaseName).png"
}
$w = 1326; $h = [int][math]::Ceiling((Get-Item "$g\home.bgra").Length / 4 / 1768 / 2 * 1.5)
ffmpeg -v error -y -f rawvideo -pix_fmt bgra -s "${w}x$h" -r 25 -i "$g\film.bgra" -filter_complex "crop=${w}:480:0:0,scale=1000:-2:flags=lanczos,split[a][b];[a]palettegen=stats_mode=full[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle" "$cikti\demo.gif"
Remove-Item "$g\*.bgra"
Get-ChildItem $cikti | Select-Object Name, Length
