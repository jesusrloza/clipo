# Instala clipo en Windows para tu usuario y lo arranca; repitelo para actualizar. En Linux y macOS: install.sh
# Sin acentos: Windows PowerShell 5 los leeria mal.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$bin = "$env:USERPROFILE\.cargo\bin\clipo.exe"
$data = "$env:LOCALAPPDATA\clipo"
# Windows no deja sustituir un programa en marcha.
Get-Process clipo -ErrorAction SilentlyContinue | Where-Object Path -eq $bin | Stop-Process -Force -PassThru | Wait-Process
cargo install --locked --path . --root "$env:USERPROFILE\.cargo"
if ($LASTEXITCODE -ne 0) { throw 'cargo install ha fallado' }
New-Item -ItemType Directory -Force $data | Out-Null
Copy-Item assets\clipo.ico $data

$shell = New-Object -ComObject WScript.Shell
function New-Link($folder, $arguments) {
    $link = $shell.CreateShortcut((Join-Path ([Environment]::GetFolderPath($folder)) 'clipo.lnk'))
    $link.TargetPath = $bin
    $link.Arguments = $arguments
    $link.IconLocation = "$data\clipo.ico"
    $link.Save()
}
New-Link Programs ''        # menu Inicio
New-Link Startup 'daemon'   # al iniciar sesion
Start-Process $bin daemon
if (-not (Get-Command tesseract -ErrorAction SilentlyContinue) -and -not (Test-Path 'C:\Program Files\Tesseract-OCR\tesseract.exe')) {
    Write-Host 'Opcional, para buscar por el texto de las imagenes: winget install --interactive tesseract-ocr.tesseract'
}
Write-Host 'Listo: busca el icono de clipo junto al reloj, quiza tras la flecha de iconos ocultos. El atajo se pone en sus Ajustes.'
