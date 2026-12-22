# clipo

Historial del portapapeles para Linux, Windows y macOS: textos, capturas, copias guardadas con alias y contraseñas
cifradas. Alternativa propia a Ditto y CopyQ, escrita en Rust.

![Ventana de clipo](assets/captura.png)

Son dos piezas del mismo ejecutable: un daemon que vigila el portapapeles y pone el icono en la barra, y la ventana, que
se cierra sola al copiar algo o al perder el foco.

Se desarrolla y se usa a diario en Ubuntu con GNOME. En Windows y macOS se compila y se prueba de forma automática en cada
cambio, pero está mucho menos usado: si algo falla, abre un issue.

## Instalar

Se compila desde el código, así que hace falta [Rust](https://rustup.rs) en una versión reciente (`rustup update`).
Tesseract es opcional: sin él todo funciona igual, salvo que no se puede buscar ni copiar el texto de las imágenes. Se
puede instalar después; clipo lo detecta solo.

Para actualizar, `git pull` y repite el instalador.

### Linux

| Dependencia | Para qué | Ubuntu y Debian | Fedora |
|---|---|---|---|
| Compilador de C | Compilar | `sudo apt install build-essential` | `sudo dnf install gcc` |
| X11 o XWayland | Leer el portapapeles | Ya viene | Ya viene |
| Extensión AppIndicator | Icono en la barra de GNOME | Ubuntu la trae; en Debian, `gnome-shell-extension-appindicator` | `gnome-shell-extension-appindicator` |
| GNOME Keyring o KWallet | Contraseñas | Ya viene | Ya viene |
| Tesseract (opcional) | Texto de las imágenes | `sudo apt install tesseract-ocr tesseract-ocr-spa` | `sudo dnf install tesseract tesseract-langpack-spa` |

```bash
git clone https://github.com/jesusrloza/clipo
cd clipo
./install.sh
```

Instala el ejecutable en `~/.cargo/bin`, el icono, la entrada del menú de aplicaciones y un servicio de systemd que
arranca clipo en cada sesión.

### Windows

En PowerShell. Las herramientas de C++ son lo que Rust usa para enlazar:

```powershell
winget install Git.Git Rustlang.Rustup
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install --interactive tesseract-ocr.tesseract    # opcional; marca «Spanish» en los idiomas adicionales
```

Abre otra terminal, para que encuentre lo recién instalado:

```powershell
git clone https://github.com/jesusrloza/clipo
cd clipo
powershell -ExecutionPolicy Bypass -File install.ps1
```

Instala el ejecutable en `%USERPROFILE%\.cargo\bin`, la entrada del menú Inicio y otra en la carpeta de Inicio, que lo
arranca en cada sesión. Windows suele esconder los iconos nuevos tras la flecha junto al reloj; arrástralo fuera para
verlo siempre.

### macOS

```bash
xcode-select --install                    # compilador y git
brew install tesseract tesseract-lang     # opcional
git clone https://github.com/jesusrloza/clipo
cd clipo
./install.sh
```

Instala el ejecutable en `~/.cargo/bin` y un LaunchAgent que lo arranca en cada sesión. No crea una app en Aplicaciones:
se abre desde su icono en la barra de menús o con un atajo.

macOS puede preguntar si clipo puede leer el portapapeles o usar el llavero; acepta las dos cosas. Como el ejecutable no
está firmado, puede volver a preguntarlo tras cada actualización.

## Abrirlo con un atajo

El mismo atajo abre la ventana y la cierra, y puedes tener varios. De entrada no hay ninguno.

### Linux: en el escritorio

En Wayland una app no puede escuchar el teclado de las demás, así que el atajo lo pone el escritorio y no clipo. En GNOME:
Configuración → Teclado → Ver y personalizar atajos → Atajos personalizados → Añadir atajo, con esta orden:

```
/home/TU_USUARIO/.cargo/bin/clipo toggle
```

Para tener varios, añade otro con la misma orden. Es útil si alternas distribuciones, por ejemplo inglés y español
latinoamericano: una tecla como `` ` `` no existe igual en las dos, y con un atajo por distribución funciona siempre.
Otros escritorios (KDE, Cinnamon…) tienen un apartado parecido.

### Windows y macOS: en los Ajustes de clipo

Abre la ventana, pulsa `Ctrl+,` y escribe uno o más atajos separados por comas:

```
Ctrl+Shift+Space, Alt+F9
```

- Modificadores: `Ctrl`, `Alt` (u `Option`), `Shift` y `Cmd` (en Windows, la tecla Windows). Hace falta alguno además de
  `Shift`, salvo con las teclas de función.
- Teclas: letras, números, `F1` a `F24` y nombres en inglés como `Space`, `Comma` o `Backquote`.
- Funcionan al segundo de guardarlos. Si otro programa ya usa uno, el menú del icono lo dice.
- Con un teclado en español en Windows, evita `Ctrl+Alt`: equivale a `AltGr`, que escribe `@` o `\`.

## Logotipo

Hay cuatro logotipos en `docs/logos.html`. Para cambiarlo, en Linux: `./install.sh capas`, `tabla`, `clip` o `idem`.

## Saber si está en marcha y controlarlo

Si el icono está en la barra, clipo está vigilando. Su menú dice cuántas copias hay y permite abrir la ventana o dejar de
vigilar. Abrir la ventana arranca el daemon si estaba parado.

| Quiero… | Comando |
|---|---|
| Abrir la ventana | `clipo` |
| Abrirla, o cerrarla si ya está abierta | `clipo toggle` |
| Ver si está en marcha | `clipo status` |
| Pararlo o volver a arrancarlo | `clipo stop`, `clipo start` |
| Ejecutarlo en la terminal, para ver sus mensajes | `clipo stop` y luego `clipo daemon` |

| Quiero… | Linux | Windows | macOS |
|---|---|---|---|
| Que no arranque con la sesión | `systemctl --user disable clipo` | Configuración → Aplicaciones → Inicio | `launchctl disable gui/$UID/lab.clipo` |
| Ver los mensajes del servicio | `journalctl --user -u clipo` | — | — |
| Desinstalarlo, sin borrar tus datos | `./uninstall.sh` | `powershell -ExecutionPolicy Bypass -File uninstall.ps1` | `./uninstall.sh` |

## Usar la ventana

| Tecla | Acción |
|---|---|
| Escribir | Buscar en textos, alias y el texto de las imágenes, sin distinguir acentos ni mayúsculas |
| `↑` `↓` | Moverse |
| `Enter` o doble clic | Copiar; después pega con `Ctrl+V` |
| `Ctrl+S` | Guardar con icono y alias, editar o quitar de guardados |
| `Ctrl+P` | Guardar como contraseña, con usuario, correo y URL |
| `Ctrl+G` | Generar una contraseña nueva |
| `Ctrl+Q` | Crear un QR con el enlace seleccionado |
| `Ctrl+C` | Copiar solo el trozo seleccionado con el ratón |
| `Ctrl+T` | Copiar el texto de la imagen seleccionada |
| `Ctrl+H` | Mostrar u ocultar una contraseña o un contenido oculto |
| `Tab` | Cambiar entre Todo, Guardados, Contraseñas e Imágenes |
| `Mayús+Supr` | Borrar (lo guardado hay que quitarlo antes de guardados) |
| `Ctrl+,` | Ajustes |
| `Esc` | Volver o cerrar |

En macOS son las mismas teclas, con `Ctrl`, salvo copiar y pegar texto (`Cmd+C`, `Cmd+V`); para borrar vale también
`Mayús+Retroceso`.

## Qué guarda

- Textos de hasta 1 MiB e imágenes. Por defecto, las últimas 500 copias sin caducidad, y de ellas 50 imágenes como
  máximo. El número y los días se cambian en Ajustes.
- Lo guardado con `Ctrl+S` no cuenta para esos límites ni caduca.
- Todo, salvo las contraseñas de `Ctrl+P`, está **sin cifrar** en tu carpeta personal, legible solo por tu usuario.
  «Ocultar el contenido» solo lo tapa en pantalla; para una contraseña usa `Ctrl+P`.
- No guarda lo que los gestores de contraseñas marcan como secreto con la señal habitual de cada sistema, pero sí una
  contraseña copiada desde una app que no la marque.

| | Historial | Ajustes |
|---|---|---|
| Linux | `~/.local/share/clipo` | `~/.config/clipo/config` |
| Windows | `%LOCALAPPDATA%\clipo` | `%LOCALAPPDATA%\clipo\config` |
| macOS | `~/Library/Application Support/clipo` | `~/Library/Application Support/clipo/config` |

## Contraseñas

`Ctrl+P` pasa la copia seleccionada al llavero del sistema, que la cifra (GNOME Keyring o KWallet en
Linux, el Administrador de credenciales en Windows, el Llavero en macOS), y borra la copia sin
cifrar del historial. En la carpeta de clipo solo queda una ficha con el nombre, el usuario, el correo y la URL.

- Sale siempre tapada. Lo desenfocado son letras falsas, así que no revela nada ni en una grabación.
- `Enter` la copia marcada como secreta, para que ni clipo ni otros gestores compatibles la guarden en su historial. A los
  30 segundos se vacía el portapapeles, salvo que hayas copiado otra cosa.
- `Ctrl+G` genera una de 20 caracteres; en el formulario eliges la longitud y si lleva símbolos.
- Se ve en la lista como un texto normal desde que la copias hasta que pulsas `Ctrl+P`.
- El llavero se abre al iniciar sesión: protege el disco, pero no de otros programas que ejecutes con tu usuario.
- No hay sincronización ni copia de seguridad propia. Para tus cuentas importantes usa un gestor dedicado.
- Al desinstalar clipo siguen en el llavero; bórralas antes desde la ventana, o después con la app
  «Contraseñas y claves» (Linux), «Administrador de credenciales» (Windows) o «Acceso a Llaveros» (macOS).

## Códigos QR

`Ctrl+Q` sobre un enlace abre el diseñador: forma, colores y logotipo. De entrada es negro y cuadrado. `Enter` copia el QR
como imagen y lo deja en el historial con su icono y su enlace. El último diseño se recuerda, y `Ctrl+Q` sobre un QR
permite rehacerlo.

El botón de QR junto a los ajustes abre los perfiles sin necesidad de un enlace; `Ctrl+Q` también, si lo seleccionado no lo es.

Un perfil guarda forma, colores y logotipo con el nombre que le pongas, para repetir el diseño con un clic. Por ejemplo,
para un QR azul con marcos dorados, elige la forma «Redondo», escribe estos códigos y guárdalo como perfil:

| Parte | Color |
|---|---|
| Módulos | `#152F4A` |
| Marcos (de las tres esquinas) | `#C09F77` |
| Centros (de las tres esquinas) | `#152F4A` |
| Fondo | `#FFFFFF` |

El logotipo es un PNG, JPEG o WebP de tu equipo; clipo recuerda la ruta, sin copiarlo. Los perfiles se guardan
con los ajustes, fuera del proyecto.

La imagen mide 1024 × 1024 píxeles. Los QR usan la corrección Q, que recupera un 25 % de daño, y el logotipo tapa como
mucho el 10 %. Antes de imprimir muchos, prueba uno.

## Texto de las imágenes

Con Tesseract instalado (ver [Instalar](#instalar)), el daemon lee el texto de cada imagen para poder buscarla y copiarlo.
Sin él, las imágenes se guardan igual pero sin texto.

Lee español, y con él también inglés, sin enviar nada fuera del equipo. Las imágenes que ya tenías se leen con la siguiente que copies,
o al reiniciar clipo. Acierta casi todo en capturas normales; en código puede fallar algún símbolo.

El texto queda **sin cifrar** en un `.txt` junto a la imagen y se borra con ella. Si una captura muestra una contraseña, su
texto también quedará ahí. Una imagen con «Ocultar el contenido» no aparece al buscar por su texto.

## Tipos de texto

Cada texto lleva un icono según lo que parece: enlace, correo, color (con su muestra), ruta, JSON, SQL, comando o código.
Se decide por señales sencillas (`src/kind.rs`), así que a veces falla; no afecta a lo que se guarda ni a lo que se copia.

## Letra e iconos

El contenido usa «FiraCode Nerd Font» en Linux, si está instalada, «Consolas» en Windows y «Menlo» en macOS; en Ajustes puedes poner cualquier otra del sistema. Se ven los
símbolos de la terminal, pero no sus colores: la terminal copia solo texto.

Los iconos son la colección completa de [Lucide](https://lucide.dev), incluida en el ejecutable. Se actualiza con
`cargo update -p lucide-icons`. Los que se ofrecen al guardar están en `ICONS`, en `src/window.rs`.

## Desarrollo

```bash
cargo test
cargo build --release      # target/release/clipo
```

Lo propio de cada sistema está en archivos `*_linux.rs` y `*_desktop.rs` (Windows y macOS). Desde Linux se puede comprobar
que compila para los otros dos, sin ejecutarlo:

```bash
rustup target add x86_64-pc-windows-gnu aarch64-apple-darwin
cargo check --target x86_64-pc-windows-gnu
cargo check --target aarch64-apple-darwin
```

Los iconos de la barra (`*-symbolic.svg`) solo llevan rellenos: GNOME los recolorea y no respeta los trazos.

En Linux necesita X11 o XWayland: GNOME no permite a una app Wayland sin foco leer el portapapeles.

Créditos: Lucide (ISC), Atkinson Hyperlegible Next (SIL OFL, `assets/LICENSE-OFL.txt`) e ideas de diseño de
[Beetroot](https://github.com/mnardit/beetroot-releases).

## Licencia

[MIT](LICENSE). La letra incluida tiene la suya: SIL OFL (`assets/LICENSE-OFL.txt`).
