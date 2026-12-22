# Quita clipo de tu usuario en Windows. Conserva el historial, los ajustes y las contrasenas.
$bin = "$env:USERPROFILE\.cargo\bin\clipo.exe"
Get-Process clipo -ErrorAction SilentlyContinue | Where-Object Path -eq $bin | Stop-Process -Force -PassThru | Wait-Process
foreach ($folder in 'Programs', 'Startup') {
    Remove-Item (Join-Path ([Environment]::GetFolderPath($folder)) 'clipo.lnk') -ErrorAction SilentlyContinue
}
cargo uninstall --root "$env:USERPROFILE\.cargo" clipo
Write-Host "clipo desinstalado. Para borrar tambien sus datos: Remove-Item -Recurse $env:LOCALAPPDATA\clipo"
