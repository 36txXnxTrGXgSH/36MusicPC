# Prepare dans dist\ le zip portable et l'installateur MSI de 36MusicPC.
# WiX 3 est lu dans bin\wix. Fichier sans accents.
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
Set-Location $root
$version = (Select-String -Path "$root\Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
$rustupHome = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { "$env:USERPROFILE\.rustup" }
# Chemins de cette machine retires de l'exe. Separateur 0x1F : le dossier contient un espace.
# crt-static : aucun composant Visual C++ a installer.
$old = $env:CARGO_ENCODED_RUSTFLAGS
$env:CARGO_ENCODED_RUSTFLAGS = @("-Ctarget-feature=+crt-static", "--remap-path-prefix=$root=36MusicPC", "--remap-path-prefix=$cargoHome=cargo", "--remap-path-prefix=$rustupHome=rustup") -join [char]0x1F
# Meme chose pour le C++ de whisper.cpp et d'Opus : cl.exe lit ses options dans la variable CL.
$oldCl = $env:CL
$env:CL = "/d1trimfile:`"$root\\`" /d1trimfile:`"$cargoHome\\`" $oldCl"
# whisper.cpp prendrait sinon les instructions du processeur de cette machine (AVX2) : l'application
# s'arreterait net sur un processeur plus ancien.
$env:GGML_NATIVE = 'OFF'; $env:GGML_SSE42 = 'ON'
foreach ($i in 'AVX', 'AVX2', 'FMA', 'F16C', 'BMI2') { Set-Item "env:GGML_$i" 'OFF' }
$ErrorActionPreference = 'Continue'
cargo build --release --target-dir target\dist 2>&1 | ForEach-Object { "$_" }
$code = $LASTEXITCODE
$ErrorActionPreference = 'Stop'
$env:CARGO_ENCODED_RUSTFLAGS = $old
$env:CL = $oldCl
if ($code -ne 0) { throw 'Echec de la compilation.' }
# Un chemin de cette machine reste dans l'exe : on s'arrete avant de le distribuer.
$bytes = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes("$root\target\dist\release\36musicpc.exe")).Replace("$([char]0)", '')
foreach ($p in $root, $cargoHome, $rustupHome, $env:USERPROFILE) { if ($bytes.IndexOf($p, [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "L'exe contient encore : $p (cargo clean -p whisper-rs-sys -p opusic-sys --release --target-dir target\dist)" } }
$bytes = $null
# Cargo ne voit pas un changement des options GGML : on verifie ce qui a vraiment servi.
$sys = Get-ChildItem "$root\target\dist\release\build\whisper-rs-sys-*\out" | Sort-Object LastWriteTime | Select-Object -Last 1
if (Get-ChildItem $sys.FullName -Recurse -Filter 'ggml-cpu.vcxproj' | Select-String 'AdvancedVectorExtensions' -Quiet) { throw 'whisper.cpp exige encore AVX (cargo clean -p whisper-rs-sys --release --target-dir target\dist)' }

$name = "36MusicPC-$version"
$stage = "$root\dist\$name"
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item "$root\target\dist\release\36musicpc.exe", "$root\LISEZ-MOI.md", "$root\LICENSE", "$root\NOTICE.md", "$root\LICENCES-TIERCES.txt" $stage

# MSI
$obj = "$root\dist\$name.wixobj"
& "$root\bin\wix\candle.exe" -nologo "-dVersion=$version" "-dSource=$stage" -out $obj "$root\packaging\36MusicPC.wxs"
if ($LASTEXITCODE -ne 0) { throw 'candle a echoue' }
& "$root\bin\wix\light.exe" -nologo -sice:ICE91 -cultures:fr-fr -out "$root\dist\$name.msi" $obj
if ($LASTEXITCODE -ne 0) { throw 'light a echoue' }
Remove-Item $obj, "$root\dist\$name.wixpdb" -ErrorAction SilentlyContinue

# Zip portable : le dossier donnees a cote de l'exe active le mode portable.
New-Item -ItemType Directory -Force "$stage\donnees\modeles" | Out-Null
Set-Content "$stage\donnees\modeles\LISEZ-MOI.txt" 'Placer ici les modeles de voix (voir LISEZ-MOI.md).'
Compress-Archive -Path "$stage\*" -DestinationPath "$root\dist\$name-portable.zip" -Force
Remove-Item $stage -Recurse -Force
Get-ChildItem "$root\dist" | ForEach-Object { '{0} : {1:N1} Mo' -f $_.Name, ($_.Length / 1MB) }
