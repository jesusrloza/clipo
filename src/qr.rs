//! Códigos QR con colores, forma y logotipo a elegir: corrección Q, versión 4 como mínimo, esquinas cuadradas y margen
//! de 2 módulos.
use crate::lang::tr;
use image::{Rgba, RgbaImage, imageops};
use qrcodegen::{QrCode, QrCodeEcc, QrSegment, Version};
use std::{fmt, io};

const MARGIN: f32 = 2.0;
/// Lado de la imagen que se copia, en píxeles.
pub const PIXELS: u32 = 1024;

/// Forma de los módulos: clave que se guarda en la configuración y nombre visible en inglés y español.
pub const SHAPES: [(&str, &str, &str); 4] = [
    ("square", "Square", "Cuadrado"),
    ("rounded", "Soft", "Suave"),
    ("extra-rounded", "Round", "Redondo"),
    ("dots", "Dots", "Puntos"),
];

/// Partes con color propio (marcos y centros son los de las tres esquinas), en el orden de `Style::colors`.
pub const PARTS: [(&str, &str); 4] =
    [("Modules", "Módulos"), ("Frames", "Marcos"), ("Centers", "Centros"), ("Background", "Fondo")];

#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    pub shape: String,
    pub colors: [[u8; 3]; 4],
    /// Imagen elegida por el usuario, o vacío si no lleva. Se guarda la ruta, no una copia.
    pub logo_file: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub name: String,
    pub style: Style,
}

impl Default for Style {
    fn default() -> Self {
        Style { shape: "square".into(), colors: [[0; 3], [0; 3], [0; 3], [255; 3]], logo_file: String::new() }
    }
}

impl Style {
    /// Lee lo que escribe `Display`: `forma|#módulos|#marco|#centro|#fondo|logotipo`.
    pub fn parse(text: &str) -> Option<Style> {
        let mut parts = text.splitn(6, '|');
        let shape = parts.next().filter(|shape| SHAPES.iter().any(|(key, ..)| key == shape))?.into();
        let mut colors = [[0; 3]; 4];
        for color in &mut colors {
            *color = parse_hex(parts.next()?)?;
        }
        Some(Style { shape, colors, logo_file: parts.next()?.into() })
    }

    /// Los lectores esperan un código oscuro sobre fondo claro.
    pub fn has_contrast(&self) -> bool {
        let light = |[r, g, b]: [u8; 3]| (r as u32 * 299 + g as u32 * 587 + b as u32 * 114) / 1000;
        let [parts @ .., background] = self.colors;
        parts.iter().all(|&color| light(color) + 80 <= light(background))
    }
}

impl fmt::Display for Style {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let [dots, frame, center, background] = self.colors.map(hex);
        write!(f, "{}|{dots}|{frame}|{center}|{background}|{}", self.shape, self.logo_file)
    }
}

pub fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Seis cifras hexadecimales, con o sin `#`.
pub fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let [_, r, g, b] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
    Some([r, g, b])
}

pub fn load_logo(path: &str) -> io::Result<RgbaImage> {
    let logo = image::open(path)
        .map_err(|e| io::Error::other(format!("{} {path}: {e}", tr("could not open the logo", "no pude abrir el logotipo"))))?;
    // El QR lo dibuja a unos 300 píxeles.
    Ok(if logo.width().max(logo.height()) > 1000 { logo.thumbnail(1000, 1000) } else { logo }.into_rgba8())
}

pub fn draw(text: &str, style: &Style, pixels: u32, logo: Option<&RgbaImage>) -> io::Result<RgbaImage> {
    let segments = [QrSegment::make_bytes(text.as_bytes())];
    let code = QrCode::encode_segments_advanced(&segments, QrCodeEcc::Quartile, Version::new(4), Version::MAX, None, false)
        .map_err(|_| io::Error::other(tr("the link is too long for a QR code", "el enlace es demasiado largo para un QR")))?;
    let modules = code.size();
    let hole = if logo.is_some() { logo_modules(modules) } else { 0 };
    let hole_start = (modules - hole) / 2;
    let in_hole = |v: i32| v >= hole_start && v < hole_start + hole;
    let is_dark = |x: i32, y: i32| code.get_module(x, y) && !(in_hole(x) && in_hole(y));

    let [dots, frame, center, background] = style.colors;
    let scale = pixels as f32 / (modules as f32 + 2.0 * MARGIN);
    let color_at = |px: f32, py: f32| {
        let (x, y) = (px / scale - MARGIN, py / scale - MARGIN);
        let (column, row) = (x.floor() as i32, y.floor() as i32);
        if !is_dark(column, row) {
            background
        } else if let Some(ring) = finder(column, row, modules) {
            if ring { frame } else { center }
        } else if inside(&style.shape, x - column as f32 - 0.5, y - row as f32 - 0.5, |dx, dy| is_dark(column + dx, row + dy)) {
            dots
        } else {
            background
        }
    };
    let mut image = RgbaImage::from_fn(pixels, pixels, |px, py| {
        // Promedio de 3 × 3 muestras por píxel, para que las curvas no salgan dentadas.
        let mut sum = [0u32; 3];
        for i in 0..9 {
            let offset = |n: u32| (n as f32 + 0.5) / 3.0;
            let sample = color_at(px as f32 + offset(i % 3), py as f32 + offset(i / 3));
            (0..3).for_each(|c| sum[c] += sample[c] as u32);
        }
        let [r, g, b] = sum.map(|c| (c / 9) as u8);
        Rgba([r, g, b, 255])
    });

    if let Some(logo) = logo {
        // Medio módulo de aire a cada lado.
        let room = (hole as f32 - 1.0) * scale;
        let ratio = room / logo.width().max(logo.height()) as f32;
        let size = |side: u32| ((side as f32 * ratio) as u32).max(1);
        let logo = imageops::resize(logo, size(logo.width()), size(logo.height()), imageops::FilterType::Triangle);
        let start = |side: u32| ((pixels - side) / 2) as i64;
        imageops::overlay(&mut image, &logo, start(logo.width()), start(logo.height()));
    }
    Ok(image)
}

/// Lado del hueco del logotipo: como mucho el 10 % de los módulos (0,4 × el 25 % que recupera la corrección Q),
/// e impar para que quede centrado.
fn logo_modules(modules: i32) -> i32 {
    let side = ((modules * modules) as f32 * 0.1).sqrt() as i32;
    side - (side % 2 == 0) as i32
}

/// Si el módulo es de una de las tres esquinas: `true` en el marco, `false` en el punto central.
fn finder(x: i32, y: i32, modules: i32) -> Option<bool> {
    let local = |v: i32| if v < 7 { v } else { v - (modules - 7) };
    let corner = (x < 7 && y < 7) || (x >= modules - 7 && y < 7) || (x < 7 && y >= modules - 7);
    corner.then(|| [local(x), local(y)].iter().any(|v| [0, 6].contains(v)))
}

/// Si el punto (`u`, `v`), medido desde el centro del módulo, cae dentro de su forma.
fn inside(shape: &str, u: f32, v: f32, neighbor: impl Fn(i32, i32) -> bool) -> bool {
    if shape == "dots" {
        return u * u + v * v <= 0.25;
    }
    if shape == "square" {
        return true;
    }
    // Solo se redondea la esquina que no toca a ningún vecino, así los módulos contiguos se funden.
    let (dx, dy) = (if u < 0.0 { -1 } else { 1 }, if v < 0.0 { -1 } else { 1 });
    if neighbor(dx, 0) || neighbor(0, dy) {
        return true;
    }
    let elbow = neighbor(-dx, 0) && neighbor(0, -dy);
    let radius = if shape == "extra-rounded" && elbow { 1.0 } else { 0.5 };
    let (a, b) = (u.abs() - (0.5 - radius), v.abs() - (0.5 - radius));
    a * a + b * b <= radius * radius
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_design_can_be_read() {
        let long = format!("https://ejemplo.com/{}", "a".repeat(300));
        let logo = RgbaImage::from_pixel(200, 160, Rgba([0, 40, 75, 255]));
        let two_colors = [[21, 47, 74], [192, 159, 119], [21, 47, 74], [255; 3]];
        for (shape, ..) in SHAPES {
            for colors in [Style::default().colors, two_colors] {
                for (text, logo) in [("https://a.mx", None), ("https://a.mx", Some(&logo)), (&long, Some(&logo))] {
                    let style = Style { shape: shape.into(), colors, ..Style::default() };
                    let picture = imageops::grayscale(&draw(text, &style, 600, logo).unwrap());
                    let (w, h) = (picture.width() as usize, picture.height() as usize);
                    // Blanco o no blanco: el umbral de rqrr toma por claro un marco dorado cuando está junto al azul.
                    let pixel = |x, y| if picture.get_pixel(x as u32, y as u32).0[0] < 200 { 0 } else { 255 };
                    let mut scanner = rqrr::PreparedImage::prepare_from_greyscale(w, h, pixel);
                    let grids = scanner.detect_grids();
                    assert_eq!(grids.len(), 1, "{style} {}", text.len());
                    assert_eq!(grids[0].decode().unwrap().1, text, "{style}");
                }
            }
        }
        assert!(draw(&"a".repeat(2000), &Style::default(), 600, None).is_err());
    }

    #[test]
    fn each_part_has_its_color() {
        let colors = [[10, 0, 0], [0, 20, 0], [0, 0, 30], [250, 240, 230]];
        let picture = draw("https://a.mx", &Style { colors, ..Style::default() }, 37 * 10, None).unwrap();
        // Versión 4: 33 módulos y 2 de margen por lado; el primer módulo empieza en el píxel 20.
        let at = |module: u32| picture.get_pixel(25 + module * 10, 25 + module * 10).0[..3].to_vec();
        assert_eq!([at(0), at(1), at(3)], [colors[1].to_vec(), colors[3].to_vec(), colors[2].to_vec()]);
        assert!(picture.pixels().any(|p| p.0[..3] == colors[0]));
    }

    #[test]
    fn style_survives_saving_and_rejects_bad_colors() {
        let colors = [[21, 47, 74], [192, 159, 119], [21, 47, 74], [255; 3]];
        let style = Style { shape: "dots".into(), colors, logo_file: "/tmp/a|b.png".into() };
        assert_eq!(style.to_string(), "dots|#152F4A|#C09F77|#152F4A|#FFFFFF|/tmp/a|b.png");
        assert_eq!(Style::parse(&style.to_string()), Some(style.clone()));
        assert_eq!(parse_hex("c09f77"), Some([192, 159, 119]));
        assert!(["#fff", "+12345", "#ñ1234", ""].iter().all(|bad| parse_hex(bad).is_none()));
        assert!(style.has_contrast());
        assert!(!Style { colors: [[255; 3], [0; 3], [0; 3], [0; 3]], ..style }.has_contrast());
    }
}
