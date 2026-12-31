//! Aspecto de la ventana: fondo oscuro con manchas
//! de color, tarjetas translúcidas, acento con degradado, letra Atkinson Hyperlegible e iconos Lucide.
use crate::config;
use crate::lang::tr;
use eframe::egui::{
    self, Button, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Mesh, Pos2, Rect, Response, RichText,
    Role, Stroke, WidgetInfo, pos2, vec2,
};
use lucide_icons::Icon;
use std::sync::Arc;

pub const BACKGROUND: Color32 = Color32::from_rgb(11, 20, 23);
pub const SURFACE: Color32 = Color32::from_rgba_premultiplied(9, 14, 14, 13);
pub const CHIP: Color32 = Color32::from_rgb(27, 43, 45);
pub const BORDER: Color32 = Color32::from_rgb(40, 62, 63);
pub const TEXT: Color32 = Color32::from_rgb(232, 245, 242);
pub const MUTED: Color32 = Color32::from_rgb(158, 182, 179);
pub const ACCENT: Color32 = Color32::from_rgb(45, 212, 191);
pub const ACCENT_2: Color32 = Color32::from_rgb(56, 189, 248);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(18, 58, 57);
pub const RADIUS: f32 = 14.0;

pub fn icons(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("lucide".into()))
}

/// La fuente que se guarda al pedir `wanted`: ella misma si está instalada; si no, la `last` que valía o la predeterminada.
/// Con el nombre vacío, la predeterminada. Devuelve también un aviso si no es la pedida.
pub fn choose_font(wanted: &str, last: &str) -> (String, Option<String>) {
    choose(wanted, last, |name| system_font(name).is_some())
}

fn choose(wanted: &str, last: &str, installed: impl Fn(&str) -> bool) -> (String, Option<String>) {
    let wanted = wanted.trim();
    if wanted.is_empty() || wanted.eq_ignore_ascii_case(config::FONT) {
        return (config::FONT.into(), None);
    }
    if installed(wanted) {
        return (wanted.into(), None);
    }
    let font = if installed(last) { last } else { config::FONT };
    let missing = tr("Font not found", "No encuentro la fuente");
    (font.into(), Some(format!("{missing}: {wanted}. {}: {font}", tr("Using", "Uso"))))
}

/// Instala letras e iconos. Devuelve un aviso si la fuente elegida no está instalada.
pub fn set_fonts(ctx: &egui::Context, font: &str) -> Option<String> {
    let mut fonts = FontDefinitions::default();
    let mut add = |name: &str, data: FontData, families: &[FontFamily]| {
        fonts.font_data.insert(name.into(), Arc::new(data));
        for family in families {
            fonts.families.entry(family.clone()).or_default().insert(0, name.into());
        }
    };
    let system = system_font(font);
    let missing = system.is_none();
    if let Some(bytes) = system.or_else(|| system_font(config::FONT)) {
        // También como respaldo de la letra de la interfaz, para que los símbolos de Nerd Fonts salgan en los alias.
        add("sistema", FontData::from_owned(bytes), &[FontFamily::Monospace, FontFamily::Proportional]);
    }
    let atkinson = FontData::from_static(include_bytes!("../assets/AtkinsonHyperlegibleNext.ttf"));
    add("atkinson", atkinson, &[FontFamily::Proportional]);
    let lucide = FontData::from_static(lucide_icons::LUCIDE_FONT_BYTES);
    add("lucide", lucide, &[FontFamily::Name("lucide".into())]);
    ctx.set_fonts(fonts);
    missing.then(|| {
        format!("{}: {font}", tr("Font not found, using the default one", "No encuentro la fuente, uso la predeterminada"))
    })
}

#[cfg(target_os = "linux")]
fn system_font(name: &str) -> Option<Vec<u8>> {
    let pattern = format!("{name}:style=Regular");
    let output = std::process::Command::new("fc-match").args(["-f", "%{family}\n%{file}", &pattern]).output().ok()?;
    let output = String::from_utf8(output.stdout).ok()?;
    let (family, file) = output.split_once('\n')?;
    // fc-match siempre contesta con algo: si no es la familia pedida, es que no está.
    family.split(',').any(|f| f.eq_ignore_ascii_case(name.trim())).then(|| std::fs::read(file).ok())?
}

#[cfg(not(target_os = "linux"))]
fn system_font(name: &str) -> Option<Vec<u8>> {
    let mut fonts = fontdb::Database::new();
    fonts.load_system_fonts();
    let id = fonts.query(&fontdb::Query { families: &[fontdb::Family::Name(name.trim())], ..Default::default() })?;
    // Un archivo con varias letras (`.ttc`) trae la normal en la posición `face`; egui usa la primera.
    fonts.with_face_data(id, |data, face| (face == 0).then(|| data.to_vec()))?
}

/// Icono de la ventana en la barra de tareas; en Linux lo pone `clipo.desktop`.
pub fn app_icon() -> egui::IconData {
    let picture = image::load_from_memory(include_bytes!("../assets/clipo.png")).expect("va en el ejecutable").into_rgba8();
    egui::IconData { width: picture.width(), height: picture.height(), rgba: picture.into_raw() }
}

pub fn set_style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        style.spacing.button_padding = vec2(10.0, 6.0);
        style.spacing.interact_size.y = 30.0;
        style.spacing.scroll = egui::style::ScrollStyle::thin();
        let visuals = &mut style.visuals;
        visuals.override_text_color = Some(TEXT);
        visuals.extreme_bg_color = BACKGROUND;
        visuals.selection.bg_fill = Color32::from_rgb(20, 92, 88);
        visuals.selection.stroke = Stroke::new(1.0, ACCENT);
        visuals.text_cursor.stroke = Stroke::new(2.0, ACCENT);
        let widgets = &mut visuals.widgets;
        for (widget, fill, border) in [
            (&mut widgets.inactive, CHIP, BORDER),
            (&mut widgets.hovered, ACCENT_SOFT, ACCENT),
            (&mut widgets.active, ACCENT_SOFT, ACCENT),
        ] {
            widget.weak_bg_fill = fill;
            widget.bg_fill = fill;
            widget.bg_stroke = Stroke::new(1.0, border);
            widget.corner_radius = CornerRadius::same(9);
            widget.expansion = 0.0;
        }
    });
}

pub fn icon_button(ui: &mut egui::Ui, icon: Icon, label: &str) -> Response {
    let button = Button::new(RichText::new(icon.unicode()).font(icons(16.0))).min_size(vec2(32.0, 32.0));
    let response = ui.add(button);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    response.on_hover_text(label)
}

/// Botón principal de un formulario.
pub fn primary_button(ui: &mut egui::Ui, label: &str) -> Response {
    ui.add(Button::new(RichText::new(label).color(BACKGROUND).strong()).fill(ACCENT).stroke(Stroke::NONE))
}

/// Fondo de la ventana: rectángulo redondeado con manchas suaves de los dos acentos.
pub fn backdrop(painter: &egui::Painter, rect: Rect) {
    const COLUMNS: u32 = 32;
    let corner = |i: u32| RADIUS * i as f32 / 8.0;
    let middle = rect.height() - 2.0 * RADIUS;
    let heights = (0..=8)
        .map(corner)
        .chain((1..24).map(|i| RADIUS + middle * i as f32 / 24.0))
        .chain((0..=8).map(|i| rect.height() - RADIUS + corner(i)));

    let mut mesh = Mesh::default();
    for (row, y) in (0..).zip(heights) {
        let into_corner = (RADIUS - y.min(rect.height() - y)).max(0.0);
        let inset = RADIUS - (RADIUS * RADIUS - into_corner * into_corner).max(0.0).sqrt();
        for column in 0..=COLUMNS {
            let x = inset + (rect.width() - 2.0 * inset) * column as f32 / COLUMNS as f32;
            let point = rect.min + vec2(x, y);
            mesh.colored_vertex(point, blob_color(rect, point));
            if row > 0 && column > 0 {
                let here = row * (COLUMNS + 1) + column;
                let above = here - COLUMNS - 1;
                mesh.add_triangle(above - 1, above, here - 1);
                mesh.add_triangle(above, here, here - 1);
            }
        }
    }
    painter.add(mesh);
    painter.rect_stroke(rect, RADIUS, Stroke::new(1.0, BORDER), egui::StrokeKind::Inside);
}

fn blob_color(rect: Rect, point: Pos2) -> Color32 {
    let at = (point - rect.min) / rect.size();
    let blobs = [(0.05, 0.0, 0.6, 0.30, ACCENT), (1.0, 0.0, 0.55, 0.24, ACCENT_2), (0.85, 1.05, 0.5, 0.14, ACCENT)];
    blobs.into_iter().fold(BACKGROUND, |color, (x, y, radius, strength, blob)| {
        let distance = (at - vec2(x, y)).length() / radius;
        color.lerp_to_gamma(blob, strength * (1.0 - distance).max(0.0).powi(2))
    })
}

/// Línea fina con degradado entre los dos acentos.
pub fn gradient_line(painter: &egui::Painter, rect: Rect) {
    let mut mesh = Mesh::default();
    for (x, color) in [(rect.left(), ACCENT), (rect.center().x, ACCENT_2), (rect.right(), Color32::TRANSPARENT)] {
        mesh.colored_vertex(pos2(x, rect.top()), color);
        mesh.colored_vertex(pos2(x, rect.bottom()), color);
    }
    for i in [0, 2] {
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i + 1, i + 3, i + 2);
    }
    painter.add(mesh);
}

/// Cristal esmerilado para tapar una contraseña. Son manchas inventadas y siempre las mismas: desenfocar las letras de
/// verdad delataría su longitud y se podría revertir a partir de una grabación de pantalla.
pub fn blurred_password(ui: &mut egui::Ui) {
    let (rect, response) = ui.allocate_exact_size(vec2(180.0, 30.0), egui::Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, tr("Hidden password", "Contraseña oculta")));
    let id = egui::Id::unique("blurred-password");
    let texture = ui.data(|d| d.get_temp::<egui::TextureHandle>(id)).unwrap_or_else(|| {
        let texture = ui.ctx().load_texture("blurred-password", frosted(), egui::TextureOptions::LINEAR);
        ui.data_mut(|d| d.insert_temp(id, texture.clone()));
        texture
    });
    egui::Image::new(&texture).paint_at(ui, rect);
}

/// Al doble de tamaño, para pantallas densas.
fn frosted() -> egui::ColorImage {
    let mut marks = image::GrayImage::new(360, 60);
    let mut x = 18;
    // Ancho y alto de cada letra inventada.
    for (width, height) in
        [(18, 26), (14, 18), (20, 28), (16, 18), (10, 28), (20, 20), (16, 26), (22, 18), (14, 26), (18, 20), (12, 28), (18, 18)]
    {
        let bottom = 43;
        for (dx, dy) in (0..width).flat_map(|dx| (0..height).map(move |dy| (dx, dy))) {
            marks.put_pixel(x + dx, bottom - dy, image::Luma([255]));
        }
        x += width + 7;
    }
    let soft = image::imageops::blur(&marks, 10.0);
    let pixels = soft.pixels().map(|p| TEXT.gamma_multiply(f32::from(p.0[0]) / 255.0 * 0.9)).collect();
    egui::ColorImage::new([360, 60], pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_font_keeps_the_last_valid_one() {
        let installed = |name: &str| ["Hack", "Monaco"].contains(&name);
        assert_eq!(choose(" Hack ", "Monaco", installed), ("Hack".into(), None));
        assert_eq!(choose("  ", "Monaco", installed), (config::FONT.into(), None));
        for (last, expected) in [("Monaco", "Monaco"), ("Borrada", config::FONT), ("", config::FONT)] {
            let (font, warning) = choose("asdf", last, installed);
            assert_eq!(font, expected);
            assert!(warning.unwrap().contains("asdf"));
        }
    }
}
