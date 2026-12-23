//! Texto de las imágenes, leído en este equipo con Tesseract si está instalado. Va en un `.txt` junto a la imagen.
use crate::history;
use crate::lang::tr;
use image::imageops::{FilterType, resize};
use image::{DynamicImage, GrayImage};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};
use std::{env, thread};

#[cfg(target_os = "linux")]
pub const INSTALL: &str = "sudo apt install tesseract-ocr tesseract-ocr-spa";
#[cfg(windows)]
pub const INSTALL: &str = "winget install --interactive tesseract-ocr.tesseract";
#[cfg(target_os = "macos")]
pub const INSTALL: &str = "brew install tesseract tesseract-lang";

/// Lo que se le da a una imagen; una captura normal tarda un segundo.
const LIMIT: Duration = Duration::from_secs(60);

/// El ejecutable de Tesseract, si está instalado. Además del PATH se mira donde lo dejan su instalador de Windows y
/// Homebrew: el primero no lo añade al PATH, y en macOS lo que arranca con la sesión no ve el de la terminal.
fn tesseract() -> Option<PathBuf> {
    let path = env::var_os("PATH").unwrap_or_default();
    let usual: &[&str] = match env::consts::OS {
        "windows" => &[r"C:\Program Files\Tesseract-OCR"],
        "macos" => &["/opt/homebrew/bin", "/usr/local/bin"],
        _ => &[],
    };
    let name = format!("tesseract{}", env::consts::EXE_SUFFIX);
    env::split_paths(&path).chain(usual.iter().map(PathBuf::from)).map(|dir| dir.join(&name)).find(|file| file.is_file())
}

pub fn available() -> bool {
    tesseract().is_some()
}

/// Lee en segundo plano las imágenes pendientes: al arrancar y cada vez que se le avisa.
pub fn start(dir: &Path) -> Sender<()> {
    let (wake, woken) = channel();
    let dir = dir.to_path_buf();
    thread::spawn(move || {
        loop {
            if let Err(e) = read_pending(&dir) {
                eprintln!("clipo: {}: {e}", tr("could not read the text in images", "no pude leer el texto de las imágenes"));
            }
            if woken.recv().is_err() {
                return;
            }
            while woken.try_recv().is_ok() {}
        }
    });
    wake
}

fn read_pending(dir: &Path) -> io::Result<()> {
    let Some(tesseract) = tesseract() else { return Ok(()) };
    let language = language(&tesseract)?;
    for path in history::images_without_text(dir)? {
        // Una imagen que falla queda como vacía: si no, se reintentaría con cada copia.
        let text = read(&tesseract, &path, language).unwrap_or_else(|e| {
            eprintln!("clipo: {} {}: {e}", tr("could not read the text in", "no pude leer el texto de"), path.display());
            String::new()
        });
        history::add_image_text(&path, &text)?;
    }
    Ok(())
}

/// El español lee también el inglés; con los dos a la vez, el inglés cambia «ñ» por «fi» y tarda más.
fn language(tesseract: &Path) -> io::Result<&'static str> {
    let output = in_background(tesseract).arg("--list-langs").output()?;
    let installed = String::from_utf8_lossy(&output.stdout);
    let language = ["spa", "eng"].into_iter().find(|l| installed.lines().any(|line| line == *l));
    language.ok_or_else(|| {
        io::Error::other(format!(
            "{}: {INSTALL}",
            tr("Tesseract has no languages; install", "a Tesseract le faltan los idiomas; instala")
        ))
    })
}

/// Deja letra oscura sobre fondo claro y con todo el contraste, que es como mejor lee Tesseract.
fn prepare(picture: &mut GrayImage) {
    let mut histogram = [0u64; 256];
    picture.pixels().for_each(|p| histogram[p.0[0] as usize] += 1);
    let total: u64 = histogram.iter().sum();
    let sum: u64 = histogram.iter().enumerate().map(|(light, count)| light as u64 * count).sum();
    let dark = sum < total * 128;
    // Se recorta solo el 0,01 % de cada extremo: en una captura casi vacía, el texto ocupa menos del 1 %.
    let edge = |count: &mut u64, n: &u64| {
        *count += n;
        Some(*count)
    };
    let low = histogram.iter().scan(0, edge).position(|count| count > total / 10_000).unwrap_or(0) as f32;
    let high = 255.0 - histogram.iter().rev().scan(0, edge).position(|count| count > total / 10_000).unwrap_or(0) as f32;
    let range = (high - low).max(1.0);
    for pixel in picture.pixels_mut() {
        let light = ((pixel.0[0] as f32 - low) / range * 255.0).clamp(0.0, 255.0) as u8;
        pixel.0[0] = if dark { 255 - light } else { light };
    }
}

/// `program` con la prioridad más baja, y en Windows sin que asome una consola.
fn in_background(program: &Path) -> Command {
    #[cfg(unix)]
    {
        let mut command = Command::new("nice");
        command.args(["-n", "19"]).arg(program);
        command
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::System::Threading::{CREATE_NO_WINDOW, IDLE_PRIORITY_CLASS};
        let mut command = Command::new(program);
        command.creation_flags(CREATE_NO_WINDOW | IDLE_PRIORITY_CLASS);
        command
    }
}

/// Le pasa `input` y devuelve lo que contesta. Si pasa de `limit` lo cierra: una imagen atascada frenaría a las demás.
fn run(command: &mut Command, input: Vec<u8>, limit: Duration) -> io::Result<Vec<u8>> {
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let mut stdin = child.stdin.take().expect("se pidió la entrada");
    let mut stdout = child.stdout.take().expect("se pidió la salida");
    // En hilos, para que ni escribir ni leer impidan vigilar el tiempo.
    let writer = thread::spawn(move || stdin.write_all(&input));
    let reader = thread::spawn(move || {
        let mut output = Vec::new();
        stdout.read_to_end(&mut output).map(|_| output)
    });
    let end = Instant::now() + limit;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= end {
            child.kill()?;
            child.wait()?;
            return Err(io::Error::other(tr("it took too long", "tardaba demasiado")));
        }
        thread::sleep(Duration::from_millis(20));
    };
    if !status.success() {
        return Err(io::Error::other(format!("tesseract: {status}")));
    }
    let failed = |_| io::Error::other(tr("a thread failed", "falló un hilo"));
    writer.join().map_err(failed)??;
    reader.join().map_err(failed)?
}

fn read(tesseract: &Path, path: &Path, language: &str) -> io::Result<String> {
    let mut picture = image::open(path).map_err(io::Error::other)?.into_luma8();
    prepare(&mut picture);
    // La letra de pantalla es pequeña para Tesseract: al doble acierta más. Una captura enorme ya va sobrada.
    if picture.width().max(picture.height()) <= 4000 {
        picture = resize(&picture, picture.width() * 2, picture.height() * 2, FilterType::CatmullRom);
    }
    let png = history::encode_png(&DynamicImage::ImageLuma8(picture).into_rgba8())?;
    let mut command = in_background(tesseract);
    command.args(["-", "-", "-l", language]).env("OMP_THREAD_LIMIT", "1");
    Ok(tidy(&String::from_utf8_lossy(&run(&mut command, png, LIMIT)?)))
}

/// Quita los saltos de página y deja como mucho una línea en blanco seguida.
fn tidy(text: &str) -> String {
    let mut lines: Vec<_> = text.lines().map(|line| line.trim_matches(|c: char| c == '\u{c}' || c.is_whitespace())).collect();
    lines.dedup_by(|a, b| a.is_empty() && b.is_empty());
    lines.join("\n").trim().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tidies_what_tesseract_prints() {
        assert_eq!(super::tidy("\n uno \n\n \n\ndos\ndos\n\u{c}"), "uno\n\ndos\ndos");
        assert_eq!(super::tidy(" \n\u{c}"), "");
    }

    #[test]
    fn makes_text_dark_on_white() {
        for (background, letter) in [(20, 200), (230, 60)] {
            let mut picture = image::GrayImage::from_fn(10, 10, |x, _| image::Luma([if x == 0 { letter } else { background }]));
            super::prepare(&mut picture);
            assert_eq!((picture.get_pixel(0, 0).0[0], picture.get_pixel(5, 5).0[0]), (0, 255));
        }
        super::prepare(&mut image::GrayImage::new(3, 3));
    }

    #[test]
    fn keeps_scarce_text_apart_from_its_box() {
        // Fondo oscuro, un recuadro gris y dentro un texto claro que ocupa el 0,2 %.
        let light = |x, y| {
            if y == 50 && x < 20 {
                200
            } else if y > 30 && y < 70 {
                64
            } else {
                34
            }
        };
        let mut picture = image::GrayImage::from_fn(100, 100, |x, y| image::Luma([light(x, y)]));
        super::prepare(&mut picture);
        assert!(picture.get_pixel(50, 50).0[0] - picture.get_pixel(5, 50).0[0] > 150);
    }

    #[test]
    fn stops_a_stuck_program() {
        let start = Instant::now();
        let (stuck, args): (_, &[&str]) = if cfg!(windows) { ("ping", &["-n", "20", "127.0.0.1"]) } else { ("sleep", &["20"]) };
        let result = run(in_background(Path::new(stuck)).args(args), Vec::new(), Duration::from_millis(200));
        assert_eq!(result.unwrap_err().to_string(), "it took too long");
        assert!(start.elapsed() < Duration::from_secs(5));
        // `sort` está en los tres sistemas; más texto del que cabe en una tubería, para que no se atasquen entre sí.
        let line = "una línea cualquiera\n".repeat(20_000).into_bytes();
        let output = run(&mut in_background(Path::new("sort")), line, Duration::from_secs(10)).unwrap();
        assert_eq!(String::from_utf8_lossy(&output).lines().count(), 20_000);
    }
}
