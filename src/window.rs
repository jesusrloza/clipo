use crate::config::{self, Config};
use crate::history::{self, Clip, Content, Label, Login};
use crate::lang::tr;
#[cfg(target_os = "linux")]
use crate::offer;
use crate::rich::{self, Rich};
use crate::secrets::Recipe;
use crate::theme::{
    self, ACCENT, ACCENT_SOFT, BACKGROUND, BORDER, CHIP, MUTED, SURFACE, TEXT, icon_button, icons, primary_button,
};
use crate::{kind, ocr, qr, secrets, service};
#[cfg(target_os = "macos")]
use arboard::SetExtApple;
#[cfg(target_os = "linux")]
use arboard::SetExtLinux;
#[cfg(windows)]
use arboard::SetExtWindows;
use eframe::egui::{
    self, Align, Align2, Button, Checkbox, Color32, ColorImage, DragValue, FontId, Frame, Id, Key, Layout, Margin, Modifiers,
    Panel, Rect, RichText, Role, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, TextureHandle, UiBuilder, ViewportCommand,
    WidgetInfo, pos2, vec2,
};
use image::RgbaImage;
use lucide_icons::Icon;
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::error::Error;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
#[cfg(target_os = "linux")]
use std::time::Instant;
use std::time::{Duration, SystemTime};

const ROW_HEIGHT: f32 = 54.0;
/// Miniaturas grandes y enteras, para distinguir dos capturas parecidas sin tener que seleccionarlas.
const THUMBNAIL: egui::Vec2 = vec2(148.0, 88.0);
const LARGE_THUMBNAIL: egui::Vec2 = vec2(236.0, 140.0);
/// Lo que dura una contraseña en el portapapeles.
const PASSWORD_LIFETIME: Duration = Duration::from_secs(30);
/// Textos enormes: dibujarlos enteros congelaría la ventana. Al copiar siempre va el texto completo.
const PREVIEW_CHARS: usize = 20_000;
/// Iconos para marcar lo guardado. Para ofrecer otro basta con añadirlo: la letra incluye todos los de lucide.dev.
const ICONS: [Icon; 40] = [
    Icon::Bookmark,
    Icon::Star,
    Icon::Heart,
    Icon::Pin,
    Icon::Flag,
    Icon::Sparkles,
    Icon::Bot,
    Icon::MessageSquareText,
    Icon::Lightbulb,
    Icon::Rocket,
    Icon::KeyRound,
    Icon::Lock,
    Icon::User,
    Icon::Mail,
    Icon::Phone,
    Icon::CreditCard,
    Icon::Terminal,
    Icon::Code,
    Icon::GitBranch,
    Icon::Bug,
    Icon::Database,
    Icon::Server,
    Icon::Globe,
    Icon::Link,
    Icon::Package,
    Icon::Zap,
    Icon::Settings,
    Icon::Hash,
    Icon::FileText,
    Icon::Folder,
    Icon::Clipboard,
    Icon::ClipboardList,
    Icon::Image,
    Icon::Palette,
    Icon::Calendar,
    Icon::Clock,
    Icon::MapPin,
    Icon::Check,
    Icon::Eye,
    Icon::History,
];

/// Con mipmaps, porque las imágenes se ven muy reducidas y sin ellos salen con dientes.
const SMOOTH: egui::TextureOptions = egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    All,
    Saved,
    Images,
    Passwords,
}

const TABS: [(Tab, Icon, &str, &str); 4] = [
    (Tab::All, Icon::History, "All", "Todo"),
    (Tab::Saved, Icon::Bookmark, "Saved", "Guardados"),
    (Tab::Passwords, Icon::KeyRound, "Passwords", "Contraseñas"),
    (Tab::Images, Icon::Image, "Images", "Imágenes"),
];

/// Lo que ocupa el lado derecho.
enum Pane {
    Preview,
    Label {
        path: PathBuf,
        icon: Icon,
        alias: String,
        hidden: bool,
        saved: bool,
    },
    Password(PasswordForm),
    Qr(QrForm),
    Settings(Config),
    /// Confirmar que se borra todo lo no guardado; con cuántas copias son.
    Clear(usize),
}

const SAMPLE_LINK: &str = "https://example.com";
const PROFILE_NAME: &str = "qr-profile-name";

struct QrForm {
    /// `None` cuando solo se editan los perfiles.
    link: Option<String>,
    style: qr::Style,
    /// Lo que se está escribiendo como código de cada color.
    hex: [String; 4],
    /// Nombre con el que se guarda o borra el perfil.
    profile: String,
    logo: Option<RgbaImage>,
    /// Por donde llega la ruta elegida en el selector de archivos.
    picker: Option<Receiver<PathBuf>>,
    /// Dibujo de muestra y el diseño al que corresponde.
    sample: Option<(qr::Style, TextureHandle)>,
}

struct PasswordForm {
    /// La copia de la que sale; si ya era una contraseña, su propia ficha. `None` si es nueva.
    source: Option<PathBuf>,
    /// `None` si aún no está en el llavero.
    id: Option<String>,
    icon: Icon,
    alias: String,
    login: Login,
    password: String,
    show: bool,
    /// Campos opcionales a la vista: usuario, correo y URL.
    shown: [bool; 3],
    confirm_delete: bool,
}

#[derive(Clone, Copy)]
enum Field {
    User,
    Email,
    Url,
}

#[derive(Clone, Copy)]
enum Action {
    Select(usize),
    Copy,
    /// Sin formato.
    CopyPlain,
    Delete,
    CopyField(Field),
    CopyImageText,
    EditLabel,
    EditPassword,
    DeletePassword,
    /// Lleva al generador o, si ya está a la vista, genera otra.
    Generate,
    CopyGenerated,
    EditQr,
    QrProfiles,
    PickLogo,
    SaveProfile,
    DeleteProfile,
    Reveal,
    Submit,
    Unkeep,
    Clear,
    Settings,
    Back,
    Tab(Tab),
}

enum Chosen {
    /// Con su HTML, para pegarlo con formato.
    Text(String, Option<String>),
    Password(String),
    Image(PathBuf),
}

struct Picture {
    name: OsString,
    pixels: ColorImage,
    size: [u32; 2],
}

struct Window {
    dir: PathBuf,
    config: Config,
    clips: Vec<Clip>,
    /// Posiciones en `clips` que pasan el filtro.
    visible: Vec<usize>,
    /// Posición en `visible`.
    selected: usize,
    query: String,
    tab: Tab,
    pane: Pane,
    revealed: bool,
    /// La contraseña seleccionada, solo mientras está a la vista.
    password: Option<String>,
    /// La que ofrece el generador; vacía hasta que se ve.
    generated: String,
    recipe: Recipe,
    had_focus: bool,
    message: Option<String>,
    /// Formato ya leído de cada copia, para no repetirlo en cada fotograma.
    formats: RefCell<HashMap<OsString, Option<Rc<Rich>>>>,
    pictures: HashMap<OsString, (TextureHandle, [u32; 2])>,
    incoming: (Sender<Picture>, Receiver<Picture>),
    chosen: Rc<RefCell<Option<Chosen>>>,
    /// Lo seleccionado con el ratón y copiado con Ctrl+C.
    copied: Receiver<String>,
    /// Dueño de lo copiado desde un formulario.
    #[cfg(not(target_os = "linux"))]
    clipboard: Option<arboard::Clipboard>,
    /// En los ajustes, se espera a que se pulse el atajo nuevo.
    #[cfg(not(target_os = "linux"))]
    recording: bool,
}

/// Se queda con lo que egui iba a copiar: desaparecería al cerrar la ventana, y una contraseña iría al historial.
struct CopyCatcher(Mutex<Sender<String>>);

impl egui::Plugin for CopyCatcher {
    fn debug_name(&self) -> &'static str {
        "clipo-copy"
    }

    fn output_hook(&mut self, ctx: &egui::Context, output: &mut egui::FullOutput) {
        let before = output.platform_output.commands.len();
        output.platform_output.commands.retain(|command| match command {
            egui::OutputCommand::CopyText(text) => self.0.lock().is_ok_and(|sender| sender.send(text.clone()).is_err()),
            _ => true,
        });
        if output.platform_output.commands.len() < before {
            ctx.request_repaint(); // se atiende al dibujar
        }
    }
}

pub fn run(dir: PathBuf) -> Result<(), Box<dyn Error>> {
    let chosen = Rc::new(RefCell::new(None));
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("clipo")
            .with_icon(theme::app_icon())
            .with_inner_size([920.0, 660.0])
            .with_min_inner_size([720.0, 420.0])
            .with_decorations(false)
            .with_transparent(true),
        // Sin icono en el Dock: es una ventana de paso, como un menú.
        #[cfg(target_os = "macos")]
        event_loop_builder: Some(Box::new(|builder| {
            use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
            builder.with_activation_policy(ActivationPolicy::Accessory);
        })),
        ..Default::default()
    };
    let result = chosen.clone();
    // Mientras está abierta, `clipo toggle` la encuentra por este nombre.
    let name = service::claim(service::WINDOW)?;
    eframe::run_native("clipo", options, Box::new(|cc| Ok(Box::new(Window::new(dir, result, &cc.egui_ctx)?))))?;
    // Desde aquí el proceso solo conserva lo copiado: `toggle` no debe cerrarlo.
    drop(name);

    chosen.take().map_or(Ok(()), copy)
}

/// En Linux lo copiado desaparece si muere su dueño: esperamos, ya sin ventana, hasta la próxima copia.
#[cfg(target_os = "linux")]
fn copy(chosen: Chosen) -> Result<(), Box<dyn Error>> {
    match chosen {
        Chosen::Text(text, html) => offer::text(&text, html.as_deref(), false, None)?,
        Chosen::Password(text) => offer::text(&text, None, true, Some(Instant::now() + PASSWORD_LIFETIME))?,
        Chosen::Image(path) => arboard::Clipboard::new()?.set().wait().image(load_image(&path)?)?,
    }
    Ok(())
}

/// Windows y macOS conservan lo copiado. De vaciar una contraseña se encarga otro proceso, para que este termine ya y el
/// foco vuelva a donde se va a pegar.
#[cfg(not(target_os = "linux"))]
fn copy(chosen: Chosen) -> Result<(), Box<dyn Error>> {
    let mut clipboard = arboard::Clipboard::new()?;
    match chosen {
        Chosen::Text(text, Some(html)) => clipboard.set().html(html, Some(text))?,
        Chosen::Text(text, None) => clipboard.set_text(text)?,
        Chosen::Password(text) => {
            private(clipboard.set()).text(text)?;
            let count = crate::pasteboard::change_count().to_string();
            std::process::Command::new(std::env::current_exe()?).args(["forget", &count]).spawn()?;
        }
        Chosen::Image(path) => clipboard.set_image(load_image(&path)?)?,
    }
    Ok(())
}

/// Vacía el portapapeles cuando pasa la vida de una contraseña, salvo que se haya copiado otra cosa.
#[cfg(not(target_os = "linux"))]
pub fn forget(count: i64) -> Result<(), Box<dyn Error>> {
    std::thread::sleep(PASSWORD_LIFETIME);
    if crate::pasteboard::change_count() == count {
        arboard::Clipboard::new()?.clear()?;
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
/// Con la marca de secreto, ni clipo ni otros gestores lo guardan en su historial.
pub fn private(set: arboard::Set) -> arboard::Set {
    #[cfg(windows)]
    let set = set.exclude_from_monitoring().exclude_from_cloud();
    set.exclude_from_history()
}

fn load_image(path: &Path) -> Result<arboard::ImageData<'static>, image::ImageError> {
    let image = image::open(path)?.into_rgba8();
    let (width, height) = (image.width() as usize, image.height() as usize);
    Ok(arboard::ImageData { width, height, bytes: Cow::Owned(image.into_raw()) })
}

/// Para buscar sin distinguir mayúsculas ni acentos: «codigo» encuentra «Código» y «contrasena», «contraseña».
fn fold(text: &str) -> String {
    let plain = |c| match c {
        'á' | 'à' | 'â' | 'ä' | 'ã' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        c => c,
    };
    // Algunas apps escriben el acento como un carácter aparte, detrás de la letra.
    text.to_lowercase().chars().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).map(plain).collect()
}

/// Si `word` aparece en el texto con una errata como mucho: una letra de más, de menos o cambiada.
fn nearly(text: &str, word: &str) -> bool {
    let word: Vec<char> = word.chars().collect();
    // Erratas mínimas para cada comienzo de la palabra, si acaba justo en esta letra del texto.
    let mut errors: Vec<usize> = (0..=word.len()).collect();
    text.chars().any(|letter| {
        let mut diagonal = 0;
        for i in 1..=word.len() {
            let change = diagonal + usize::from(word[i - 1] != letter);
            diagonal = errors[i];
            errors[i] = change.min(errors[i] + 1).min(errors[i - 1] + 1);
        }
        errors[word.len()] <= 1
    })
}

/// Cada palabra de `query` tiene que estar en algún campo. Con `typos` vale una errata en las largas, pero solo en los
/// nombres y datos: en los textos copiados saldría cualquier cosa.
fn matches(clip: &Clip, tab: Tab, query: &str, typos: bool) -> bool {
    let in_tab = match tab {
        Tab::All => true,
        Tab::Saved => clip.label.is_some(),
        Tab::Images => matches!(clip.content, Content::Image(_)),
        Tab::Passwords => matches!(clip.content, Content::Password(_)),
    };
    if !in_tab || query.is_empty() {
        return in_tab;
    }
    let label = clip.label.as_ref();
    let mut names: Vec<&str> = label.map(|l| l.alias.as_str()).into_iter().collect();
    let mut texts = Vec::new();
    match &clip.content {
        Content::Password(login) => names.extend([login.user.as_str(), &login.email, &login.url]),
        Content::Image(link) => names.extend(link.as_deref()),
        Content::Text(text) => texts.push(text.as_str()),
    }
    texts.extend(clip.image_text.as_deref());
    // Lo oculto no se delata al buscar su contenido.
    if label.is_some_and(|l| l.hidden) {
        texts.clear();
    }
    let names: Vec<String> = names.into_iter().map(fold).collect();
    let texts: Vec<String> = texts.into_iter().map(fold).collect();
    query.split_whitespace().all(|word| {
        names.iter().chain(&texts).any(|text| text.contains(word))
            || typos && word.chars().count() >= 5 && names.iter().any(|name| nearly(name, word))
    })
}

/// Primera parte del texto en una sola línea.
fn one_line(text: &str) -> String {
    let start: String = text.trim_start().chars().take(300).collect();
    start.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn age(copied: SystemTime) -> String {
    match copied.elapsed().unwrap_or_default().as_secs() / 60 {
        0 => tr("now", "ahora").into(),
        m => {
            let time = match m {
                1..60 => format!("{m} min"),
                60..1440 => format!("{} h", m / 60),
                _ => format!("{} d", m / 1440),
            };
            format!("{}{time}{}", tr("", "hace "), tr(" ago", ""))
        }
    }
}

fn describe(content: &Content) -> (Icon, &'static str) {
    match content {
        Content::Text(text) => kind::of(text),
        Content::Image(None) => (Icon::Image, tr("Image", "Imagen")),
        Content::Image(Some(_)) => (Icon::QrCode, tr("QR code", "Código QR")),
        Content::Password(_) => (Icon::KeyRound, tr("Password", "Contraseña")),
    }
}

/// Un enlace sin lo que no ayuda a distinguirlo.
fn short_link(link: &str) -> &str {
    let link = link.trim_start_matches("https://").trim_start_matches("http://");
    link.trim_start_matches("www.").trim_end_matches('/')
}

fn plural(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

impl Clip {
    fn name(&self) -> OsString {
        self.path.file_name().unwrap_or_default().into()
    }

    /// El enlace que contiene, sea texto o QR.
    fn link(&self) -> Option<&str> {
        match &self.content {
            Content::Text(text) if kind::is_link(text) && !self.hidden() => Some(text.trim()),
            Content::Image(link) => link.as_deref(),
            _ => None,
        }
    }

    /// Texto leído en la imagen, si hay alguno y no está oculta.
    fn shown_text(&self) -> Option<&str> {
        self.image_text.as_deref().filter(|text| !text.is_empty() && !self.hidden())
    }

    /// Nombre sin extensión: identifica una contraseña en el llavero.
    fn id(&self) -> String {
        self.path.file_stem().unwrap_or_default().to_string_lossy().into()
    }

    fn icon(&self) -> Icon {
        let chosen = self.label.as_ref().map(|l| Icon::try_from(l.icon.as_str()).unwrap_or(Icon::Bookmark));
        chosen.unwrap_or_else(|| describe(&self.content).0)
    }

    /// El color que contiene la copia, si es un color y está a la vista.
    fn color(&self) -> Option<Color32> {
        match &self.content {
            Content::Text(text) if !self.hidden() => kind::color(text),
            _ => None,
        }
    }

    fn hidden(&self) -> bool {
        self.label.as_ref().is_some_and(|l| l.hidden)
    }

    /// Título de la fila y si es un alias (letra de interfaz) o contenido (letra de terminal).
    fn title(&self) -> (String, bool) {
        match (&self.label, &self.content) {
            (Some(label), _) if !label.alias.is_empty() => (label.alias.clone(), true),
            (_, Content::Password(login)) => {
                let known = [&login.url, &login.user, &login.email].into_iter().find(|field| !field.is_empty());
                (known.cloned().unwrap_or(tr("Unnamed password", "Contraseña sin nombre").into()), true)
            }
            _ if self.hidden() => ("••••••••".into(), true),
            (_, Content::Image(None)) => (tr("Image", "Imagen").into(), true),
            (_, Content::Image(Some(link))) => (short_link(link).into(), true),
            (_, Content::Text(text)) => (one_line(text), false),
        }
    }
}

impl PasswordForm {
    fn new() -> Self {
        PasswordForm {
            source: None,
            id: None,
            icon: Icon::KeyRound,
            alias: String::new(),
            login: Login::default(),
            password: String::new(),
            show: false,
            shown: [false; 3],
            confirm_delete: false,
        }
    }
}

impl QrForm {
    fn use_logo(&mut self, path: &Path) -> io::Result<()> {
        // La configuración guarda la ruta en una línea.
        let path = path.to_str().filter(|path| !path.contains('\n')).ok_or_else(|| {
            io::Error::other(tr("the logo path has invalid characters", "la ruta del logotipo tiene caracteres no válidos"))
        })?;
        self.logo = Some(qr::load_logo(path)?);
        self.style.logo_file = path.into();
        self.sample = None;
        Ok(())
    }

    fn use_style(&mut self, style: qr::Style) -> io::Result<()> {
        self.style = style;
        self.logo = None;
        self.sample = None;
        if !self.style.logo_file.is_empty() {
            self.logo = Some(qr::load_logo(&self.style.logo_file)?);
        }
        Ok(())
    }

    /// Muestra del QR con el diseño actual; solo se vuelve a dibujar si cambia.
    fn sample(&mut self, ctx: &egui::Context) -> io::Result<&TextureHandle> {
        if self.sample.as_ref().is_none_or(|(style, _)| *style != self.style) {
            let picture = qr::draw(self.link.as_deref().unwrap_or(SAMPLE_LINK), &self.style, 480, self.logo.as_ref())?;
            let pixels = ColorImage::from_rgba_unmultiplied([480, 480], &picture);
            self.sample = Some((self.style.clone(), ctx.load_texture("qr", pixels, SMOOTH)));
        }
        Ok(&self.sample.as_ref().expect("se acaba de dibujar").1)
    }
}

impl Window {
    /// Copia un trozo seleccionado: desde la vista se cierra, como al copiar entero; desde un formulario, no.
    fn copy_selection(&mut self, ctx: &egui::Context, text: String) -> Result<(), arboard::Error> {
        if matches!(self.pane, Pane::Preview) {
            let secret = matches!(self.current(), Some(Clip { content: Content::Password(_), .. }));
            *self.chosen.borrow_mut() = Some(if secret { Chosen::Password(text) } else { Chosen::Text(text, None) });
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return Ok(());
        }
        let secret = matches!(self.pane, Pane::Password(_));
        #[cfg(target_os = "linux")]
        {
            // Lo entrega un hilo mientras la ventana siga abierta.
            std::thread::spawn(move || {
                if let Err(e) = offer::text(&text, None, secret, None) {
                    eprintln!("clipo: {}: {e}", tr("could not copy it", "no pude copiarlo"));
                }
            });
            Ok(())
        }
        #[cfg(not(target_os = "linux"))]
        {
            let clipboard = match &mut self.clipboard {
                Some(clipboard) => clipboard,
                empty => empty.insert(arboard::Clipboard::new()?),
            };
            let set = clipboard.set();
            if secret { private(set).text(text) } else { set.text(text) }
        }
    }

    fn new(dir: PathBuf, chosen: Rc<RefCell<Option<Chosen>>>, ctx: &egui::Context) -> io::Result<Self> {
        let (config, mut message) = match config::load() {
            Ok(config) => {
                history::trim(&dir, &config)?;
                (config, None)
            }
            Err(e) => {
                (Config::default(), Some(format!("{}: {e}", tr("Could not read the settings", "No pude leer los ajustes"))))
            }
        };
        theme::set_style(ctx);
        let loaded = theme::set_fonts(ctx, &config.font);
        message = message.or(loaded);
        let (sender, copied) = channel();
        ctx.add_plugin(CopyCatcher(Mutex::new(sender)));
        let mut window = Window {
            dir,
            config,
            clips: Vec::new(),
            visible: Vec::new(),
            selected: 0,
            query: String::new(),
            tab: Tab::All,
            pane: Pane::Preview,
            revealed: false,
            password: None,
            generated: String::new(),
            recipe: Recipe::default(),
            had_focus: false,
            message,
            formats: RefCell::default(),
            pictures: HashMap::new(),
            incoming: channel(),
            chosen,
            copied,
            #[cfg(not(target_os = "linux"))]
            clipboard: None,
            #[cfg(not(target_os = "linux"))]
            recording: false,
        };
        window.reload(ctx, None)?;
        // Sin daemon no se guardaría nada nuevo, y desde la ventana no se notaría.
        if let Err(e) = service::start() {
            window.message =
                Some(format!("{}: {e}", tr("clipo is not watching the clipboard", "clipo no está vigilando el portapapeles")));
        }
        Ok(window)
    }

    /// Vuelve a leer el historial y deja seleccionada la copia `keep`, si sigue a la vista.
    fn reload(&mut self, ctx: &egui::Context, keep: Option<OsString>) -> io::Result<()> {
        self.clips = history::list(&self.dir)?;
        self.formats.borrow_mut().clear();
        self.filter();
        if let Some(position) = self.visible.iter().position(|&i| Some(self.clips[i].name()) == keep) {
            self.selected = position;
        }

        let images =
            self.clips.iter().filter(|c| matches!(c.content, Content::Image(_)) && !self.pictures.contains_key(&c.name()));
        let images: Vec<_> = images.map(|c| (c.name(), c.path.clone())).collect();
        let (sender, ctx) = (self.incoming.0.clone(), ctx.clone());
        // En otro hilo: descomprimir capturas grandes tarda y congelaría la ventana.
        std::thread::spawn(move || {
            for (name, path) in images {
                let Ok(image) = image::open(&path) else { continue };
                let size = [image.width(), image.height()];
                let small = if size[0].max(size[1]) > 1000 { image.thumbnail(1000, 1000) } else { image }.into_rgba8();
                let pixels = ColorImage::from_rgba_unmultiplied([small.width() as usize, small.height() as usize], &small);
                if sender.send(Picture { name, pixels, size }).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
        Ok(())
    }

    fn filter(&mut self) {
        let query = fold(&self.query);
        let find = |typos| (0..self.clips.len()).filter(|&i| matches(&self.clips[i], self.tab, &query, typos)).collect();
        self.visible = find(false);
        if self.visible.is_empty() {
            self.visible = find(true);
        }
        self.selected = self.selected.min(self.visible.len().saturating_sub(1));
        self.cover();
    }

    fn cover(&mut self) {
        self.revealed = false;
        self.password = None;
    }

    /// El formato de una copia, si tiene alguno que se note y está a la vista.
    fn format(&self, clip: &Clip) -> Option<Rc<Rich>> {
        let html = clip.html.as_ref().filter(|_| !clip.hidden() || self.revealed)?;
        self.formats.borrow_mut().entry(clip.name()).or_insert_with(|| rich::read(html).map(Rc::new)).clone()
    }

    /// Los datos de la contraseña seleccionada, si lo es.
    fn login(&self) -> Option<&Login> {
        match &self.current()?.content {
            Content::Password(login) => Some(login),
            _ => None,
        }
    }

    fn current(&self) -> Option<&Clip> {
        self.visible.get(self.selected).map(|&i| &self.clips[i])
    }

    /// Mientras se graba un atajo, se queda con todas las teclas: ninguna debe guardar, cerrar ni escribir. Esc lo deja.
    #[cfg(not(target_os = "linux"))]
    fn record(&mut self, ui: &mut egui::Ui) {
        use egui::Event;
        let Pane::Settings(config) = &mut self.pane else { return };
        if !self.recording {
            return;
        }
        let (now, events) = ui.input_mut(|i| {
            let keys = i.events.extract_if(.., |event| {
                matches!(
                    event,
                    Event::Key { .. } | Event::Text(_) | Event::Copy | Event::Cut | Event::Paste(_) | Event::PasteImage(_)
                )
            });
            let keys: Vec<_> = keys.collect();
            (i.modifiers, keys)
        });
        let Some(pressed) = events.iter().find_map(|event| crate::shortcuts::pressed(event, now)) else { return };
        self.message = None;
        if pressed == Key::Escape.name() {
            self.recording = false;
            return;
        }
        match crate::shortcuts::add(&config.shortcuts, &pressed) {
            Ok(shortcuts) => {
                config.shortcuts = shortcuts;
                self.recording = false;
            }
            // Se sigue esperando: basta con pulsar otro.
            Err(e) => self.message = Some(e.to_string()),
        }
    }

    fn keyboard(&self, ui: &mut egui::Ui) -> Option<Action> {
        // Las teclas se consumen antes de dibujar el buscador, que si no se las quedaría.
        let key = |modifiers, key| ui.input_mut(|i| i.consume_key(modifiers, key));
        if !matches!(self.pane, Pane::Preview) {
            // Con el selector de color abierto, Esc lo cierra a él y no al formulario.
            if egui::Popup::is_any_open(ui.ctx()) {
                return None;
            }
            let naming = matches!(&self.pane, Pane::Qr(form) if form.link.is_none())
                || ui.memory(|m| m.has_focus(Id::unique(PROFILE_NAME)));
            return if key(Modifiers::NONE, Key::Enter) {
                Some(if naming { Action::SaveProfile } else { Action::Submit })
            } else if matches!(self.pane, Pane::Label { .. }) && key(Modifiers::CTRL, Key::P) {
                Some(Action::EditPassword)
            } else {
                key(Modifiers::NONE, Key::Escape).then_some(Action::Back)
            };
        }
        let tab = TABS.iter().position(|t| t.0 == self.tab).unwrap_or(0);
        if key(Modifiers::NONE, Key::Escape) {
            Some(Action::Back)
        } else if self.tab == Tab::Passwords && !self.generated.is_empty() && key(Modifiers::CTRL, Key::Enter) {
            Some(Action::CopyGenerated)
        } else if key(Modifiers::SHIFT, Key::Enter) {
            Some(Action::CopyPlain)
        } else if key(Modifiers::NONE, Key::Enter) {
            Some(Action::Copy)
        } else if key(Modifiers::CTRL | Modifiers::SHIFT, Key::Delete)
            || cfg!(target_os = "macos") && key(Modifiers::CTRL | Modifiers::SHIFT, Key::Backspace)
        {
            Some(Action::Clear)
        } else if key(Modifiers::SHIFT, Key::Delete) || cfg!(target_os = "macos") && key(Modifiers::SHIFT, Key::Backspace) {
            Some(Action::Delete)
        } else if key(Modifiers::CTRL, Key::S) {
            Some(Action::EditLabel)
        } else if key(Modifiers::CTRL, Key::P) {
            Some(Action::EditPassword)
        } else if key(Modifiers::CTRL, Key::G) {
            Some(Action::Generate)
        } else if key(Modifiers::CTRL, Key::Q) {
            Some(Action::EditQr)
        } else if key(Modifiers::CTRL, Key::T) {
            Some(Action::CopyImageText)
        } else if self.login().is_some() && key(Modifiers::CTRL, Key::B) {
            // Los mismos atajos que KeePassXC. `Ctrl+C` se mira al final de `ui`.
            let by_email = self.login().is_some_and(|login| login.user.is_empty() && !login.email.is_empty());
            Some(Action::CopyField(if by_email { Field::Email } else { Field::User }))
        } else if self.login().is_some() && key(Modifiers::CTRL, Key::U) {
            Some(Action::CopyField(Field::Url))
        } else if key(Modifiers::CTRL, Key::H) {
            Some(Action::Reveal)
        } else if key(Modifiers::CTRL, Key::Comma) {
            Some(Action::Settings)
        } else if key(Modifiers::SHIFT, Key::Tab) {
            Some(Action::Tab(TABS[(tab + TABS.len() - 1) % TABS.len()].0))
        } else if key(Modifiers::NONE, Key::Tab) {
            Some(Action::Tab(TABS[(tab + 1) % TABS.len()].0))
        } else if key(Modifiers::NONE, Key::ArrowDown) {
            Some(Action::Select(self.selected + 1))
        } else if key(Modifiers::NONE, Key::ArrowUp) {
            Some(Action::Select(self.selected.saturating_sub(1)))
        } else {
            None
        }
    }

    fn apply(&mut self, ctx: &egui::Context, action: Action) -> io::Result<()> {
        self.message = None;
        #[cfg(not(target_os = "linux"))]
        {
            self.recording = false;
        }
        if matches!(
            action,
            Action::EditLabel | Action::EditPassword | Action::EditQr | Action::QrProfiles | Action::Settings | Action::Clear
        ) {
            // El buscador suelta el foco; si no, se quedaría con lo que se escriba en el formulario.
            ctx.memory_mut(|m| m.focused().inspect(|&id| m.surrender_focus(id)));
        }
        match action {
            Action::Select(position) => {
                self.selected = position.min(self.visible.len().saturating_sub(1));
                self.cover();
                self.pane = Pane::Preview;
            }
            Action::Copy | Action::CopyPlain => {
                let plain = matches!(action, Action::CopyPlain);
                if let Some(clip) = self.current() {
                    let chosen = match &clip.content {
                        Content::Text(text) => Chosen::Text(text.clone(), clip.html.clone().filter(|_| !plain)),
                        Content::Image(_) => Chosen::Image(clip.path.clone()),
                        Content::Password(_) => {
                            let password = secrets::load(&clip.id())?;
                            let _ = history::touch(&clip.path); // sin esto se copia igual
                            Chosen::Password(password)
                        }
                    };
                    *self.chosen.borrow_mut() = Some(chosen);
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
            Action::CopyField(field) => {
                if let Some(Clip { content: Content::Password(login), path, .. }) = self.current() {
                    let (text, missing) = match field {
                        Field::User => (&login.user, tr("This password has no user", "Esta contraseña no tiene usuario")),
                        Field::Email => (&login.email, tr("This password has no email", "Esta contraseña no tiene correo")),
                        Field::Url => (&login.url, tr("This password has no URL", "Esta contraseña no tiene URL")),
                    };
                    if text.is_empty() {
                        self.message = Some(missing.into());
                        return Ok(());
                    }
                    // La cuenta queda la primera y el dato no entra en el historial: al volver, `Ctrl+C` da su contraseña.
                    let _ = history::touch(path);
                    *self.chosen.borrow_mut() = Some(Chosen::Password(text.clone()));
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
            Action::CopyImageText => {
                if let Some(text) = self.current().and_then(Clip::shown_text) {
                    *self.chosen.borrow_mut() = Some(Chosen::Text(text.into(), None));
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
            Action::Reveal => match self.current() {
                Some(_) if self.revealed => self.cover(),
                Some(clip) if clip.hidden() => {
                    if let Content::Password(_) = clip.content {
                        self.password = Some(secrets::load(&clip.id())?);
                    }
                    self.revealed = true;
                }
                _ => {}
            },
            Action::EditPassword => self.pane = Pane::Password(self.password_form()?),
            Action::Generate => {
                if self.tab == Tab::Passwords {
                    self.generated = secrets::generate(&self.recipe)?;
                } else {
                    self.apply(ctx, Action::Tab(Tab::Passwords))?;
                }
            }
            // Se guarda sin datos: el nombre, el usuario o la URL se completan después, con la cuenta ya creada.
            Action::CopyGenerated => {
                let id = history::new_password_id();
                let label = Label { icon: Icon::KeyRound.to_string(), alias: String::new(), hidden: true };
                secrets::save(&id, &label.alias, &self.generated)?;
                history::keep_password(&self.dir, &id, None, &label, &Login::default())?;
                *self.chosen.borrow_mut() = Some(Chosen::Password(std::mem::take(&mut self.generated)));
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Action::EditQr | Action::QrProfiles => {
                let clip = self.current().filter(|_| matches!(action, Action::EditQr));
                let link = clip.and_then(Clip::link).map(str::to_string);
                let style = self.config.qr.clone();
                let profile = self.config.qr_profiles.iter().find(|p| p.style == style).map(|p| p.name.clone());
                let mut form = QrForm {
                    link,
                    style: qr::Style::default(),
                    hex: Default::default(),
                    profile: profile.unwrap_or_default(),
                    logo: None,
                    picker: None,
                    sample: None,
                };
                // Si el logotipo se movió, se avisa y se puede elegir otro.
                self.message = form.use_style(style).err().map(|e| e.to_string());
                self.pane = Pane::Qr(form);
            }
            Action::PickLogo => {
                if let Pane::Qr(form) = &mut self.pane {
                    let (sender, receiver) = channel();
                    form.picker = Some(receiver);
                    let ctx = ctx.clone();
                    // En otro hilo, para que la ventana siga viva mientras se elige.
                    std::thread::spawn(move || {
                        let images = ["png", "jpg", "jpeg", "webp"];
                        let dialog = rfd::FileDialog::new()
                            .set_title(tr("Logo for the QR code", "Logotipo para el QR"))
                            .add_filter(tr("Images", "Imágenes"), &images);
                        if let Some(path) = dialog.pick_file() {
                            let _ = sender.send(path); // solo falla si ya se cerró el formulario
                            ctx.request_repaint();
                        }
                    });
                }
            }
            Action::SaveProfile | Action::DeleteProfile => {
                if let Pane::Qr(form) = &mut self.pane {
                    // `|` separa los campos en la configuración.
                    let name = form.profile.replace('|', " ").trim().to_string();
                    if name.is_empty() {
                        return Err(io::Error::other(tr("give the profile a name", "ponle un nombre al perfil")));
                    }
                    let mut config = config::load()?;
                    let position = config.qr_profiles.iter().position(|p| p.name == name);
                    if matches!(action, Action::SaveProfile) {
                        let profile = qr::Profile { name: name.clone(), style: form.style.clone() };
                        match position {
                            Some(position) => config.qr_profiles[position] = profile,
                            None => config.qr_profiles.push(profile),
                        }
                        form.profile = name;
                    } else if let Some(position) = position {
                        config.qr_profiles.remove(position);
                        form.profile.clear();
                    }
                    config::save(&config)?;
                    self.config.qr_profiles = config.qr_profiles;
                }
            }
            Action::DeletePassword => {
                if let Pane::Password(PasswordForm { source: Some(source), id: Some(id), .. }) = &self.pane {
                    secrets::delete(id)?;
                    history::remove(source)?;
                    self.reload(ctx, None)?;
                }
                self.pane = Pane::Preview;
            }
            Action::Delete => match self.current() {
                Some(clip) if clip.label.is_some() => {
                    self.message = Some(
                        tr("It is saved: open it with Ctrl+S to remove it.", "Está guardada: ábrela con Ctrl+S para quitarla.")
                            .into(),
                    );
                }
                Some(clip) => {
                    history::remove(&clip.path)?;
                    self.reload(ctx, None)?;
                }
                None => {}
            },
            Action::EditLabel if matches!(self.current(), Some(Clip { content: Content::Password(_), .. })) => {
                self.pane = Pane::Password(self.password_form()?);
            }
            Action::EditLabel => {
                if let Some(clip) = self.current() {
                    let label = clip.label.as_ref();
                    self.pane = Pane::Label {
                        path: clip.path.clone(),
                        icon: if label.is_some() { clip.icon() } else { Icon::Bookmark },
                        alias: label.map(|l| l.alias.clone()).unwrap_or_default(),
                        hidden: clip.hidden(),
                        saved: label.is_some(),
                    };
                }
            }
            Action::Submit => {
                match &self.pane {
                    Pane::Label { path, icon, alias, hidden, .. } => {
                        let label = Label { icon: icon.to_string(), alias: alias.clone(), hidden: *hidden };
                        history::keep(&self.dir, path, &label)?;
                        let name = path.file_name().map(Into::into);
                        self.reload(ctx, name)?;
                    }
                    Pane::Password(form) => {
                        if form.password.is_empty() {
                            return Err(io::Error::other(tr("the password is missing", "falta la contraseña")));
                        }
                        let id = form.id.clone().unwrap_or_else(history::new_password_id);
                        let label = Label { icon: form.icon.to_string(), alias: form.alias.clone(), hidden: true };
                        // Primero el llavero: si falla, la copia original sigue en su sitio.
                        secrets::save(&id, &form.alias, &form.password)?;
                        let path = history::keep_password(&self.dir, &id, form.source.as_deref(), &label, &form.login)?;
                        self.reload(ctx, path.file_name().map(Into::into))?;
                    }
                    Pane::Qr(form) => {
                        let Some(link) = &form.link else { return Ok(()) };
                        let picture = qr::draw(link, &form.style, qr::PIXELS, form.logo.as_ref())?;
                        let path = history::add_qr(&self.dir, &picture, link)?;
                        // Unos ajustes ilegibles no se pisan con los de por defecto: solo no se recuerda el diseño.
                        if let Ok(config) = config::load() {
                            config::save(&Config { qr: form.style.clone(), ..config })?;
                        }
                        *self.chosen.borrow_mut() = Some(Chosen::Image(path));
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                    Pane::Settings(config) => {
                        #[cfg(not(target_os = "linux"))]
                        crate::shortcuts::parse(&config.shortcuts)?;
                        let mut config = config.clone();
                        let mut warning = None;
                        // En Windows y macOS, buscar una fuente recorre todas las del sistema: solo si cambió.
                        if config.font != self.config.font {
                            (config.font, warning) = theme::choose_font(&config.font, &self.config.font);
                        }
                        config::save(&config)?;
                        if config.font != self.config.font {
                            let loaded = theme::set_fonts(ctx, &config.font);
                            warning = warning.or(loaded);
                        }
                        self.message = warning;
                        self.config = config;
                    }
                    Pane::Clear(_) => {
                        let count = history::clear(&self.dir)?;
                        self.reload(ctx, None)?;
                        self.message = Some(format!("{}: {count}", tr("Copies deleted", "Copias borradas")));
                    }
                    Pane::Preview => {}
                }
                self.pane = Pane::Preview;
            }
            Action::Unkeep => {
                if let Pane::Label { path, .. } = &self.pane {
                    history::unkeep(&self.dir, path)?;
                    let name = path.file_name().map(Into::into);
                    self.reload(ctx, name)?;
                }
                self.pane = Pane::Preview;
            }
            Action::Clear => {
                self.reload(ctx, None)?;
                match self.clips.iter().filter(|clip| clip.label.is_none()).count() {
                    0 => {
                        self.message =
                            Some(tr("Nothing to clear: everything is saved.", "Nada que limpiar: todo está guardado.").into())
                    }
                    count => self.pane = Pane::Clear(count),
                }
            }
            Action::Settings => self.pane = Pane::Settings(self.config.clone()),
            Action::Back => match self.pane {
                Pane::Preview => ctx.send_viewport_cmd(ViewportCommand::Close),
                _ => self.pane = Pane::Preview,
            },
            Action::Tab(tab) => {
                self.tab = tab;
                self.selected = 0;
                self.pane = Pane::Preview;
                self.filter();
            }
        }
        Ok(())
    }

    /// Formulario para la copia seleccionada. Conserva lo ya escrito en el de guardar, si estaba abierto.
    fn password_form(&self) -> io::Result<PasswordForm> {
        let clip =
            self.current().ok_or_else(|| io::Error::other(tr("no copy is selected", "no hay ninguna copia seleccionada")))?;
        let mut form = PasswordForm::new();
        form.source = Some(clip.path.clone());
        if let Some(label) = &clip.label {
            form.icon = clip.icon();
            form.alias = label.alias.clone();
        }
        match &clip.content {
            Content::Text(text) => form.password = text.trim_end_matches(['\n', '\r']).into(),
            Content::Image(_) => {
                return Err(io::Error::other(tr("an image cannot be a password", "una imagen no puede ser una contraseña")));
            }
            Content::Password(login) => {
                form.id = Some(clip.id());
                form.login = login.clone();
                form.shown = [&login.user, &login.email, &login.url].map(|value| !value.is_empty());
                form.password = secrets::load(&clip.id())?;
            }
        }
        if form.password.contains('\n') {
            return Err(io::Error::other(tr(
                "a password cannot have several lines",
                "una contraseña no puede tener varias líneas",
            )));
        }
        if let Pane::Label { alias, icon, saved, .. } = &self.pane {
            form.alias = alias.clone();
            if *saved || icon.unicode() != Icon::Bookmark.unicode() {
                form.icon = *icon;
            }
        }
        Ok(form)
    }

    fn header(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        let mut action = None;
        ui.horizontal(|ui| {
            ui.label(RichText::new(Icon::Search.unicode()).font(icons(20.0)).color(ACCENT));
            let hint = RichText::new(tr("Search what you copied…", "Buscar en lo copiado…")).color(MUTED).size(20.0);
            let edit = TextEdit::singleline(&mut self.query).hint_text(hint).font(FontId::proportional(20.0));
            let search = ui.add(edit.frame(Frame::NONE).desired_width(ui.available_width() - 132.0));
            if matches!(self.pane, Pane::Preview) {
                search.request_focus();
            }
            if search.changed() {
                self.selected = 0;
                self.pane = Pane::Preview;
                self.filter();
            }
            if icon_button(ui, Icon::Settings, tr("Settings (Ctrl+,)", "Ajustes (Ctrl+,)")).clicked() {
                action = Some(Action::Settings);
            }
            if icon_button(ui, Icon::QrCode, tr("QR profiles", "Perfiles de QR")).clicked() {
                action = Some(Action::QrProfiles);
            }
            if icon_button(
                ui,
                Icon::BrushCleaning,
                tr("Clear history (Ctrl+Shift+Del)", "Limpiar el historial (Ctrl+Mayús+Supr)"),
            )
            .clicked()
            {
                action = Some(Action::Clear);
            }
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            for (tab, icon, english, spanish) in TABS {
                let name = tr(english, spanish);
                let active = tab == self.tab;
                let count = self.clips.iter().filter(|c| matches(c, tab, "", false)).count();
                let color = if active { ACCENT } else { MUTED };
                let mut text = egui::text::LayoutJob::default();
                let format = |font| egui::TextFormat { font_id: font, color, valign: Align::Center, ..Default::default() };
                text.append(&icon.unicode().to_string(), 0.0, format(icons(14.0)));
                text.append(&format!("{name}  {count}"), 7.0, format(FontId::proportional(14.0)));
                let button = Button::new(text).corner_radius(15).fill(if active { ACCENT_SOFT } else { CHIP });
                let button = ui.add(button.stroke(Stroke::new(1.0, if active { ACCENT } else { BORDER })));
                button.widget_info(|| WidgetInfo::selected(Role::Tab, true, active, format!("{name}, {count}")));
                if button.clicked() {
                    action = Some(Action::Tab(tab));
                }
            }
        });
        action
    }

    fn list(&self, ui: &mut egui::Ui, scroll: bool) -> Option<Action> {
        if self.visible.is_empty() {
            let text = match (self.clips.is_empty(), self.query.is_empty(), self.tab) {
                (true, ..) => tr(
                    "No copies yet.\nCopy something and it will show up here.",
                    "Aún no hay copias.\nCopia algo y aparecerá aquí.",
                ),
                (_, true, Tab::Saved) => tr(
                    "Mark a copy with Ctrl+S\nand it will stay here for good.",
                    "Marca una copia con Ctrl+S\ny se quedará aquí para siempre.",
                ),
                (_, true, Tab::Passwords) => tr(
                    "No passwords yet.\nMark a copy with Ctrl+P\nor use the generator.",
                    "Aún no hay contraseñas.\nMarca una copia con Ctrl+P\no usa el generador.",
                ),
                (_, true, Tab::Images) => tr(
                    "No images yet.\nCopy a screenshot and it will show up here.",
                    "Aún no hay imágenes.\nCopia una captura y aparecerá aquí.",
                ),
                _ => tr("No results.", "Sin resultados."),
            };
            ui.add_space(60.0);
            ui.vertical_centered(|ui| ui.label(RichText::new(text).color(MUTED)));
            return None;
        }
        let mut action = None;
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for (position, &i) in self.visible.iter().enumerate() {
                let row = self.row(ui, &self.clips[i], position == self.selected);
                if scroll && position == self.selected {
                    row.scroll_to_me(None);
                }
                if row.double_clicked() {
                    action = Some(Action::Copy);
                } else if row.clicked() {
                    action = Some(Action::Select(position));
                }
            }
        });
        action
    }

    fn row(&self, ui: &mut egui::Ui, clip: &Clip, selected: bool) -> egui::Response {
        let is_image = matches!(clip.content, Content::Image(_));
        let thumbnail = if self.tab == Tab::Images { LARGE_THUMBNAIL } else { THUMBNAIL };
        let height = if is_image { thumbnail.y + 18.0 } else { ROW_HEIGHT };
        let (rect, row) = ui.allocate_exact_size(vec2(ui.available_width() - 6.0, height), Sense::click());
        if !ui.is_rect_visible(rect) {
            return row;
        }
        let (title, is_alias) = match &self.pane {
            // Mientras se guarda como contraseña, la fila tampoco la enseña.
            Pane::Password(form) if form.source.as_ref() == Some(&clip.path) && form.id.is_none() => ("••••••••".into(), true),
            _ => clip.title(),
        };
        row.widget_info(|| WidgetInfo::selected(Role::ListBoxOption, true, selected, &title));
        let painter = ui.painter();
        if selected {
            painter.rect(rect, 11.0, ACCENT_SOFT, Stroke::new(1.0, ACCENT.gamma_multiply(0.6)), StrokeKind::Inside);
        } else if row.hovered() {
            painter.rect_filled(rect, 11.0, SURFACE);
        }

        let chip = if is_image { thumbnail } else { vec2(36.0, 36.0) };
        let chip = Rect::from_min_size(rect.min + vec2(9.0, 9.0), chip);
        let saved = clip.label.is_some();
        let picture = self.pictures.get(&clip.name());
        if is_image {
            painter.rect_filled(chip, 9.0, BACKGROUND);
            if let Some((texture, _)) = picture {
                let size = texture.resolution_vec2();
                let fit = size * (chip.size() / size).min_elem().min(1.0);
                egui::Image::new(texture).corner_radius(6).paint_at(ui, Rect::from_center_size(chip.center(), fit));
            }
            painter.rect_stroke(chip, 9.0, Stroke::new(1.0, BORDER), StrokeKind::Inside);
        } else if let Some(color) = clip.color().filter(|_| !saved) {
            painter.rect(chip, 9.0, color, Stroke::new(1.0, BORDER), StrokeKind::Inside);
        } else {
            painter.rect(chip, 9.0, CHIP, Stroke::new(1.0, BORDER), StrokeKind::Inside);
            let color = if saved { ACCENT } else { MUTED };
            painter.text(chip.center(), Align2::CENTER_CENTER, clip.icon().unicode(), icons(17.0), color);
        }

        let detail = match &clip.content {
            Content::Image(_) => match picture {
                Some((_, [width, height])) => format!("{} · {width} × {height}", describe(&clip.content).1),
                None => describe(&clip.content).1.into(),
            },
            Content::Password(login) => {
                let user = if login.user.is_empty() { &login.email } else { &login.user };
                let name = describe(&clip.content).1;
                if user.is_empty() { name.into() } else { format!("{name} · {user}") }
            }
            Content::Text(text) => match text.lines().count() {
                0 | 1 => describe(&clip.content).1.into(),
                lines => format!("{} · {lines} {}", describe(&clip.content).1, tr("lines", "líneas")),
            },
        };
        let detail = if self.format(clip).is_some() { format!("{detail} · {}", tr("formatted", "con formato")) } else { detail };
        let text = Rect::from_min_max(pos2(chip.right() + 11.0, rect.top() + 7.0), rect.max - vec2(10.0, 7.0));
        // `new_child` y no `scope`: la fila ya reservó su sitio y no debe mover a la siguiente.
        let mut ui = ui.new_child(UiBuilder::new().max_rect(text).layout(Layout::top_down(Align::Min)));
        ui.spacing_mut().item_spacing.y = 2.0;
        if is_image {
            // La miniatura ocupa el sitio del icono, así que este va encima del título.
            let color = if saved || clip.link().is_some() { ACCENT } else { MUTED };
            ui.add(egui::Label::new(RichText::new(clip.icon().unicode()).font(icons(16.0)).color(color)).selectable(false));
        }
        let title = RichText::new(title).color(TEXT);
        let title = if is_alias { title.size(15.5) } else { title.font(FontId::monospace(13.5)) };
        ui.add(egui::Label::new(title).truncate().selectable(false));
        let details = if is_image { vec![detail, age(clip.copied)] } else { vec![format!("{detail} · {}", age(clip.copied))] };
        for detail in details {
            ui.add(egui::Label::new(RichText::new(detail).color(MUTED).size(12.5)).truncate().selectable(false));
        }
        row
    }

    fn preview(&self, ui: &mut egui::Ui) -> Option<Action> {
        let clip = self.current()?;
        let (title, hidden) = (clip.title(), clip.hidden());
        let mut action = None;
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_button(ui, Icon::Trash2, tr("Delete (Shift+Del)", "Borrar (Mayús+Supr)")).clicked() {
                    action = Some(Action::Delete);
                }
                let save = if clip.label.is_some() {
                    tr("Edit (Ctrl+S)", "Editar (Ctrl+S)")
                } else {
                    tr("Save (Ctrl+S)", "Guardar (Ctrl+S)")
                };
                if icon_button(ui, Icon::Bookmark, save).clicked() {
                    action = Some(Action::EditLabel);
                }
                if icon_button(ui, Icon::Copy, tr("Copy (Enter)", "Copiar (Enter)")).clicked() {
                    action = Some(Action::Copy);
                }
                if self.format(clip).is_some() {
                    let name = tr("Copy without format (Shift+Enter)", "Copiar sin formato (Mayús+Enter)");
                    if icon_button(ui, Icon::RemoveFormatting, name).clicked() {
                        action = Some(Action::CopyPlain);
                    }
                }
                if clip.link().is_some()
                    && icon_button(ui, Icon::QrCode, tr("Make a QR code (Ctrl+Q)", "Crear un QR (Ctrl+Q)")).clicked()
                {
                    action = Some(Action::EditQr);
                }
                if hidden {
                    let (icon, name) = if self.revealed {
                        (Icon::EyeOff, tr("Hide (Ctrl+H)", "Ocultar (Ctrl+H)"))
                    } else {
                        (Icon::Eye, tr("Show (Ctrl+H)", "Mostrar (Ctrl+H)"))
                    };
                    if icon_button(ui, icon, name).clicked() {
                        action = Some(Action::Reveal);
                    }
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.label(RichText::new(clip.icon().unicode()).font(icons(18.0)).color(ACCENT));
                    let name = if title.1 { title.0.as_str() } else { describe(&clip.content).1 };
                    ui.add(egui::Label::new(RichText::new(name).size(17.0)).truncate());
                });
            });
        });
        ui.add_space(8.0);
        ScrollArea::vertical().id_salt(&clip.path).auto_shrink(false).show(ui, |ui| {
            if let Content::Password(login) = &clip.content {
                ui.label(RichText::new(tr("Password", "Contraseña")).color(MUTED).size(13.0));
                match &self.password {
                    Some(password) => {
                        ui.add(egui::Label::new(RichText::new(password).font(FontId::monospace(17.0))).wrap());
                    }
                    None => theme::blurred_password(ui),
                }
                for (field, name, value) in [
                    (Field::User, tr("User", "Usuario"), &login.user),
                    (Field::Email, tr("Email", "Correo"), &login.email),
                    (Field::Url, "URL", &login.url),
                ] {
                    let key = match field {
                        Field::User => " (Ctrl+B)",
                        Field::Email if login.user.is_empty() => " (Ctrl+B)",
                        Field::Email => "",
                        Field::Url => " (Ctrl+U)",
                    };
                    if value.is_empty() {
                        continue;
                    }
                    ui.add_space(8.0);
                    ui.label(RichText::new(name).color(MUTED).size(13.0));
                    ui.horizontal(|ui| {
                        if icon_button(ui, Icon::Copy, &format!("{} {name}{key}", tr("Copy", "Copiar"))).clicked() {
                            action = Some(Action::CopyField(field));
                        }
                        ui.add(egui::Label::new(RichText::new(value).size(15.5)).truncate());
                    });
                }
                return;
            }
            if hidden && !self.revealed {
                ui.label(RichText::new("••••••••••••").color(MUTED).size(20.0));
                return;
            }
            match &clip.content {
                Content::Password(_) => {}
                Content::Image(link) => {
                    if let Some(link) = link {
                        ui.label(RichText::new(link).font(FontId::monospace(13.5)));
                        ui.add_space(6.0);
                    }
                    if let Some((texture, _)) = self.pictures.get(&clip.name()) {
                        // Con texto, la imagen le deja sitio para que se vea sin desplazarse.
                        let height = if clip.shown_text().is_some() { 230.0 } else { f32::INFINITY };
                        let size = vec2(ui.available_width(), height);
                        ui.add(egui::Image::new(texture).corner_radius(8).max_size(size).shrink_to_fit());
                    }
                    if let Some(text) = clip.shown_text() {
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if icon_button(ui, Icon::Copy, tr("Copy the text (Ctrl+T)", "Copiar el texto (Ctrl+T)")).clicked() {
                                action = Some(Action::CopyImageText);
                            }
                            ui.label(RichText::new(tr("Text in the image", "Texto de la imagen")).color(MUTED).size(13.0));
                        });
                        ui.add(egui::Label::new(RichText::new(text).font(FontId::monospace(13.0))).wrap());
                    } else if clip.image_text.is_some() {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(tr("No text found in the image.", "No se encontró texto en la imagen."))
                                .color(MUTED)
                                .size(13.0),
                        );
                    } else if link.is_none() && clip.image_text.is_none() && !ocr::available() {
                        ui.add_space(8.0);
                        let hint = format!(
                            "{}:\n{}",
                            tr(
                                "To search and copy the text in images, install Tesseract",
                                "Para buscar y copiar el texto de las imágenes, instala Tesseract"
                            ),
                            ocr::INSTALL
                        );
                        ui.label(RichText::new(hint).color(MUTED).size(13.0));
                    }
                }
                Content::Text(text) => {
                    if let Some(color) = clip.color() {
                        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 120.0), Sense::hover());
                        ui.painter().rect(rect, 10.0, color, Stroke::new(1.0, BORDER), StrokeKind::Inside);
                        ui.add_space(8.0);
                    }
                    let cut = if let Some(rich) = self.format(clip) {
                        formatted(ui, &rich);
                        rich.cut
                    } else {
                        let start: String = text.chars().take(PREVIEW_CHARS).collect();
                        let cut = start.len() < text.len();
                        ui.add(egui::Label::new(RichText::new(start).font(FontId::monospace(13.5))).wrap());
                        cut
                    };
                    if cut {
                        ui.label(
                            RichText::new(tr(
                                "Preview cut short; copying takes the whole text.",
                                "Vista previa recortada; al copiar va el texto completo.",
                            ))
                            .color(MUTED),
                        );
                    }
                }
            }
        });
        action
    }

    /// Generador siempre a mano en la pestaña de contraseñas.
    fn generator(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        let mut action = self.generated.is_empty().then_some(Action::Generate);
        ui.label(RichText::new(tr("Password generator", "Generador de contraseñas")).color(MUTED).size(13.0));
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_button(ui, Icon::RefreshCw, tr("Generate another (Ctrl+G)", "Generar otra (Ctrl+G)")).clicked() {
                    action = Some(Action::Generate);
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let password = RichText::new(&self.generated).font(FontId::monospace(16.0));
                    ui.add(egui::Label::new(password).truncate());
                });
            });
        });
        if recipe_controls(ui, &mut self.recipe) {
            action = Some(Action::Generate);
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if primary_button(ui, tr("Copy and save", "Copiar y guardar")).on_hover_text("Ctrl+Enter").clicked() {
                action = Some(Action::CopyGenerated);
            }
            let later = tr("Add the name, user or URL later with Ctrl+S.", "Añade después el nombre, usuario o URL con Ctrl+S.");
            ui.label(RichText::new(later).color(MUTED).size(12.5));
        });
        action
    }

    fn form(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        let mut action = None;
        let heading = |ui: &mut egui::Ui, icon: Icon, text: &str| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(icon.unicode()).font(icons(18.0)).color(ACCENT));
                ui.label(RichText::new(text).size(17.0));
            });
            ui.add_space(10.0);
        };
        let field = |ui: &mut egui::Ui, text: &str| ui.label(RichText::new(text).color(MUTED).size(13.0));
        match &mut self.pane {
            Pane::Preview => return None,
            Pane::Label { icon, alias, hidden, saved, .. } => {
                heading(
                    ui,
                    *icon,
                    if *saved { tr("Saved copy", "Copia guardada") } else { tr("Save this copy", "Guardar esta copia") },
                );
                let label = field(ui, tr("Alias (optional)", "Alias (opcional)"));
                let edit = TextEdit::singleline(alias)
                    .hint_text(tr("Review prompt, test key…", "Prompt de revisión, clave de pruebas…"));
                let edit = ui.add(edit.margin(Margin::symmetric(10, 8)).desired_width(f32::INFINITY)).labelled_by(label.id);
                if ui.memory(|m| m.focused().is_none()) {
                    edit.request_focus();
                }
                ui.add_space(10.0);
                field(ui, tr("Icon", "Icono"));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    for option in ICONS {
                        let chosen = option.unicode() == icon.unicode();
                        let glyph = RichText::new(option.unicode()).font(icons(17.0)).color(if chosen { ACCENT } else { TEXT });
                        let button = Button::new(glyph).min_size(vec2(36.0, 36.0)).fill(if chosen { ACCENT_SOFT } else { CHIP });
                        let button = ui.add(button.stroke(Stroke::new(1.0, if chosen { ACCENT } else { BORDER })));
                        button.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, chosen, option.to_string()));
                        if button.clicked() {
                            *icon = option;
                        }
                    }
                });
                ui.add_space(10.0);
                ui.add(Checkbox::new(hidden, tr("Hide the content on screen", "Ocultar el contenido en pantalla")));
                field(
                    ui,
                    tr(
                        "This only covers it on screen: on disk it stays unencrypted. To encrypt it, use Ctrl+P.",
                        "Solo lo tapa a la vista: en el disco sigue sin cifrar. Para cifrarla, usa Ctrl+P.",
                    ),
                );
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, tr("Save", "Guardar")).clicked() {
                        action = Some(Action::Submit);
                    }
                    if ui.button(tr("Cancel", "Cancelar")).clicked() {
                        action = Some(Action::Back);
                    }
                    if *saved && ui.button(tr("Remove from saved", "Quitar de guardados")).clicked() {
                        action = Some(Action::Unkeep);
                    }
                });
            }
            Pane::Password(form) => {
                heading(
                    ui,
                    form.icon,
                    if form.id.is_some() {
                        tr("Saved password", "Contraseña guardada")
                    } else {
                        tr("Save as a password", "Guardar como contraseña")
                    },
                );
                let text_field = |ui: &mut egui::Ui, name: &str, value: &mut String, hint: &str| {
                    let label = field(ui, name);
                    let edit = TextEdit::singleline(value).hint_text(hint).margin(Margin::symmetric(10, 7));
                    let edit = ui.add(edit.desired_width(f32::INFINITY)).labelled_by(label.id);
                    ui.add_space(4.0);
                    edit
                };
                let first = text_field(ui, tr("Name", "Nombre"), &mut form.alias, tr("Test dashboard", "Panel de pruebas"));
                if ui.memory(|m| m.focused().is_none()) {
                    first.request_focus();
                }
                let label = field(ui, tr("Password", "Contraseña"));
                ui.horizontal(|ui| {
                    let edit = TextEdit::singleline(&mut form.password).password(!form.show).margin(Margin::symmetric(10, 7));
                    ui.add(edit.desired_width(ui.available_width() - 44.0)).labelled_by(label.id);
                    let (icon, name) =
                        if form.show { (Icon::EyeOff, tr("Hide", "Ocultar")) } else { (Icon::Eye, tr("Show", "Mostrar")) };
                    if icon_button(ui, icon, name).clicked() {
                        form.show = !form.show;
                    }
                });
                ui.add_space(4.0);
                let mut fields = [
                    (tr("User", "Usuario"), &mut form.login.user, ""),
                    (tr("Email", "Correo"), &mut form.login.email, ""),
                    ("URL", &mut form.login.url, "https://"),
                ];
                for (shown, (name, value, hint)) in form.shown.iter_mut().zip(&mut fields) {
                    if !*shown {
                        continue;
                    }
                    let label = field(ui, name);
                    ui.horizontal(|ui| {
                        let edit = TextEdit::singleline(*value).hint_text(*hint).margin(Margin::symmetric(10, 7));
                        let edit = ui.add(edit.desired_width(ui.available_width() - 44.0)).labelled_by(label.id);
                        if ui.memory(|m| m.data.get_temp::<&str>(Id::unique("new-field"))) == Some(*name) {
                            ui.memory_mut(|m| m.data.remove_temp::<&str>(Id::unique("new-field")));
                            edit.request_focus();
                        }
                        // Se borra de verdad al guardar; al cancelar queda como estaba.
                        if icon_button(ui, Icon::X, &format!("{} {name}", tr("Remove", "Quitar"))).clicked() {
                            *shown = false;
                            value.clear();
                        }
                    });
                    ui.add_space(4.0);
                }
                ui.horizontal(|ui| {
                    for (shown, (name, ..)) in form.shown.iter_mut().zip(&fields) {
                        if !*shown && ui.button(format!("+ {name}")).clicked() {
                            *shown = true;
                            ui.memory_mut(|m| m.data.insert_temp(Id::unique("new-field"), *name));
                        }
                    }
                });
                ui.add_space(4.0);
                field(
                    ui,
                    tr(
                        "It is stored encrypted in the system keychain. The rest stays unencrypted.",
                        "Se guarda cifrada en el llavero del sistema. Lo demás queda sin cifrar.",
                    ),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, tr("Save", "Guardar")).clicked() {
                        action = Some(Action::Submit);
                    }
                    if ui.button(tr("Cancel", "Cancelar")).clicked() {
                        action = Some(Action::Back);
                    }
                    let delete = if form.confirm_delete {
                        tr("Delete for good?", "¿Borrar para siempre?")
                    } else {
                        tr("Delete", "Borrar")
                    };
                    if form.id.is_some() && ui.button(delete).clicked() {
                        if form.confirm_delete {
                            action = Some(Action::DeletePassword);
                        }
                        form.confirm_delete = true;
                    }
                });
            }
            Pane::Qr(form) => {
                heading(
                    ui,
                    Icon::QrCode,
                    if form.link.is_some() { tr("QR code", "Código QR") } else { tr("QR profiles", "Perfiles de QR") },
                );
                ui.horizontal(|ui| {
                    match form.sample(ui.ctx()) {
                        Ok(texture) => {
                            let size = vec2(156.0, 156.0);
                            ui.add(
                                egui::Image::new(texture)
                                    .corner_radius(10)
                                    .fit_to_exact_size(size)
                                    .alt_text(tr("QR code sample", "Muestra del QR")),
                            )
                        }
                        Err(e) => ui.label(RichText::new(e.to_string()).color(ui.visuals().warn_fg_color)),
                    };
                    ui.vertical(|ui| {
                        field(ui, if form.link.is_some() { tr("Contains", "Contiene") } else { tr("Sample", "Muestra") });
                        let link = form.link.as_deref().unwrap_or(SAMPLE_LINK);
                        ui.add(egui::Label::new(RichText::new(link).font(FontId::monospace(12.5))).truncate());
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui.button(tr("Choose a logo…", "Elegir logotipo…")).clicked() {
                                action = Some(Action::PickLogo);
                            }
                            if !form.style.logo_file.is_empty() && ui.button(tr("Remove", "Quitar")).clicked() {
                                form.style.logo_file.clear();
                                form.logo = None;
                            }
                        });
                        let name = Path::new(&form.style.logo_file).file_name().unwrap_or(tr("No logo", "Sin logotipo").as_ref());
                        ui.add(egui::Label::new(RichText::new(name.to_string_lossy()).color(MUTED).size(12.5)).truncate());
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if form.link.is_some() && primary_button(ui, tr("Copy QR", "Copiar QR")).clicked() {
                                action = Some(Action::Submit);
                            }
                            if ui
                                .button(if form.link.is_some() { tr("Cancel", "Cancelar") } else { tr("Back", "Volver") })
                                .clicked()
                            {
                                action = Some(Action::Back);
                            }
                        });
                    });
                });
                ui.add_space(8.0);
                field(ui, tr("Profile", "Perfil"));
                ui.horizontal_wrapped(|ui| {
                    let basic = qr::Profile { name: String::new(), style: qr::Style::default() };
                    for profile in std::iter::once(&basic).chain(&self.config.qr_profiles) {
                        let mut text = egui::text::LayoutJob::default();
                        for [r, g, b] in &profile.style.colors[..2] {
                            let background = Color32::from_rgb(*r, *g, *b);
                            text.append("   ", 0.0, egui::TextFormat { background, color: TEXT, ..Default::default() });
                        }
                        let format = egui::TextFormat { font_id: FontId::proportional(14.0), color: TEXT, ..Default::default() };
                        text.append(if profile.name.is_empty() { tr("Black", "Negro") } else { &profile.name }, 7.0, format);
                        if choice(ui, text.into(), form.style == profile.style) {
                            form.profile = profile.name.clone();
                            self.message = form.use_style(profile.style.clone()).err().map(|e| e.to_string());
                        }
                    }
                });
                ui.add_space(6.0);
                field(ui, tr("Shape", "Forma"));
                ui.horizontal(|ui| {
                    for (key, english, spanish) in qr::SHAPES {
                        if choice(ui, tr(english, spanish).into(), form.style.shape == key) {
                            form.style.shape = key.into();
                        }
                    }
                });
                ui.add_space(6.0);
                field(ui, tr("Colors", "Colores"));
                egui::Grid::new("qr-colors").spacing(vec2(8.0, 6.0)).show(ui, |ui| {
                    for (part, (english, spanish)) in qr::PARTS.into_iter().enumerate() {
                        let (color, hex) = (&mut form.style.colors[part], &mut form.hex[part]);
                        ui.color_edit_button_srgb(color);
                        let label = ui.label(RichText::new(tr(english, spanish)).size(13.0));
                        let id = Id::unique(("qr-hex", part));
                        if !ui.memory(|m| m.has_focus(id)) {
                            *hex = qr::hex(*color);
                        }
                        let edit = TextEdit::singleline(hex).id(id).font(FontId::monospace(13.0)).min_size(vec2(92.0, 0.0));
                        if ui.add_sized([92.0, 28.0], edit).labelled_by(label.id).changed()
                            && let Some(typed) = qr::parse_hex(hex)
                        {
                            *color = typed;
                        }
                        if part % 2 == 1 {
                            ui.end_row();
                        }
                    }
                });
                if !form.style.has_contrast() {
                    let warning = tr(
                        "Low contrast with the background: it may not scan.",
                        "Poco contraste con el fondo: puede que no se lea.",
                    );
                    ui.label(RichText::new(warning).color(ui.visuals().warn_fg_color).size(13.0));
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let edit = TextEdit::singleline(&mut form.profile).id(Id::unique(PROFILE_NAME)).char_limit(30);
                    let edit = edit
                        .hint_text(tr("Profile name", "Nombre del perfil"))
                        .margin(Margin::symmetric(10, 6))
                        .desired_width(150.0);
                    ui.add(edit);
                    let exists = self.config.qr_profiles.iter().any(|p| p.name == form.profile.trim());
                    if ui.button(if exists { tr("Update", "Actualizar") } else { tr("Save profile", "Guardar perfil") }).clicked()
                    {
                        action = Some(Action::SaveProfile);
                    }
                    if exists && ui.button(tr("Delete profile", "Borrar perfil")).clicked() {
                        action = Some(Action::DeleteProfile);
                    }
                });
            }
            Pane::Clear(count) => {
                heading(ui, Icon::BrushCleaning, tr("Clear history", "Limpiar el historial"));
                let copies = plural(*count, tr("copy", "copia"), tr("copies", "copias"));
                ui.label(format!("{} {copies}.", tr("This will delete", "Se borrarán")));
                ui.add_space(6.0);
                field(
                    ui,
                    tr(
                        "Saved copies and passwords stay. This cannot be undone.",
                        "Lo guardado y las contraseñas se quedan. No se puede deshacer.",
                    ),
                );
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, &format!("{} {copies}", tr("Delete", "Borrar"))).clicked() {
                        action = Some(Action::Submit);
                    }
                    if ui.button(tr("Cancel", "Cancelar")).clicked() {
                        action = Some(Action::Back);
                    }
                });
            }
            Pane::Settings(config) => {
                heading(ui, Icon::Settings, tr("Settings", "Ajustes"));
                field(ui, "Language / Idioma");
                ui.horizontal(|ui| {
                    for (spanish, name) in [(false, "English"), (true, "Español")] {
                        if choice(ui, name.into(), config.spanish == spanish) {
                            config.spanish = spanish;
                        }
                    }
                });
                ui.add_space(8.0);
                let label = field(ui, tr("Copies to keep", "Copias que se conservan"));
                ui.add(DragValue::new(&mut config.max_clips).range(10..=10_000)).labelled_by(label.id);
                ui.add_space(8.0);
                let label = field(ui, tr("Days to keep them (0 = no expiry)", "Días que se conservan (0 = sin caducidad)"));
                ui.add(DragValue::new(&mut config.max_days).range(0..=3650)).labelled_by(label.id);
                ui.add_space(8.0);
                let label = field(ui, tr("Content font", "Letra del contenido"));
                let edit = TextEdit::singleline(&mut config.font).margin(Margin::symmetric(10, 8));
                ui.add(edit.desired_width(f32::INFINITY)).labelled_by(label.id);
                ui.add_space(8.0);
                #[cfg(target_os = "linux")]
                {
                    field(ui, tr("Shortcut to open and close", "Atajo para abrir y cerrar"));
                    ui.label(tr("Set it in your desktop, with the command \"clipo toggle\". On GNOME: Settings, Keyboard, Custom Shortcuts.", "Se pone en el escritorio, con la orden «clipo toggle». En GNOME: Configuración, Teclado, Atajos personalizados."));
                }
                #[cfg(not(target_os = "linux"))]
                {
                    let label = field(
                        ui,
                        tr("Shortcuts to open and close, separated by commas", "Atajos para abrir y cerrar, separados por comas"),
                    );
                    let edit = TextEdit::singleline(&mut config.shortcuts).margin(Margin::symmetric(10, 8));
                    let edit = edit.hint_text(crate::shortcuts::EXAMPLE).desired_width(f32::INFINITY);
                    ui.add(edit).labelled_by(label.id);
                    ui.add_space(4.0);
                    let text = if self.recording {
                        tr("Press the keys… (Esc to cancel)", "Pulsa las teclas… (Esc para cancelar)")
                    } else {
                        tr("Record shortcut", "Grabar atajo")
                    };
                    if ui.add(Button::new(text).selected(self.recording)).clicked() {
                        self.recording = !self.recording;
                    }
                }
                ui.add_space(10.0);
                let images = history::MAX_IMAGES;
                field(
                    ui,
                    &format!(
                        "{} {images} {}",
                        tr("At most", "Se conservan como máximo"),
                        tr(
                            "images are kept. If you lower a limit, whatever exceeds it is deleted.",
                            "imágenes. Si bajas un límite, lo que sobre se borra."
                        )
                    ),
                );
                field(
                    ui,
                    tr(
                        "What you save with Ctrl+S does not count and is never deleted.",
                        "Lo guardado con Ctrl+S no cuenta ni se borra nunca.",
                    ),
                );
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, tr("Save", "Guardar")).clicked() {
                        action = Some(Action::Submit);
                    }
                    if ui.button(tr("Cancel", "Cancelar")).clicked() {
                        action = Some(Action::Back);
                    }
                });
            }
        }
        action
    }

    fn footer(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if let Some(message) = &self.message {
                ui.label(RichText::new(message).color(ui.visuals().warn_fg_color).size(13.0));
                return;
            }
            let mut keys = match self.pane {
                Pane::Preview => vec![
                    ("Enter", tr("Copy", "Copiar")),
                    ("Ctrl+S", tr("Save", "Guardar")),
                    ("Ctrl+P", tr("Password", "Contraseña")),
                ],
                Pane::Label { .. } => {
                    vec![("Enter", tr("Save", "Guardar")), ("Ctrl+P", tr("It is a password", "Es una contraseña"))]
                }
                Pane::Qr(QrForm { link: Some(_), .. }) => vec![("Enter", tr("Copy QR", "Copiar QR"))],
                Pane::Qr(_) => vec![("Enter", tr("Save profile", "Guardar perfil"))],
                Pane::Clear(_) => vec![("Enter", tr("Delete", "Borrar"))],
                _ => vec![("Enter", tr("Save", "Guardar"))],
            };
            if matches!(self.current(), Some(Clip { content: Content::Image(_), .. })) {
                keys.retain(|(key, _)| *key != "Ctrl+P");
            }
            if matches!(self.pane, Pane::Preview) {
                if let Some(login) = self.login() {
                    keys = vec![("Ctrl+C", tr("Password", "Contraseña"))];
                    if !login.user.is_empty() || !login.email.is_empty() {
                        keys.push(("Ctrl+B", tr("User", "Usuario")));
                    }
                    if !login.url.is_empty() {
                        keys.push(("Ctrl+U", "URL"));
                    }
                    keys.push(("Ctrl+S", tr("Edit", "Editar")));
                } else if self.tab == Tab::Passwords {
                    keys.push(("Ctrl+Enter", tr("Copy new", "Copiar nueva")));
                } else if self.current().is_some_and(|clip| clip.link().is_some()) {
                    keys.push(("Ctrl+Q", "QR"));
                } else if self.current().is_some_and(|clip| self.format(clip).is_some()) {
                    keys.push((tr("Shift+Enter", "Mayús+Enter"), tr("No format", "Sin formato")));
                } else if self.current().is_some_and(|clip| clip.shown_text().is_some()) {
                    keys.push(("Ctrl+T", tr("Text", "Texto")));
                }
                keys.extend([
                    (tr("Shift+Del", "Mayús+Supr"), tr("Delete", "Borrar")),
                    ("Tab", tr("Filter", "Filtro")),
                    ("Esc", tr("Close", "Cerrar")),
                ]);
            } else {
                keys.push(("Esc", tr("Back", "Volver")));
            }
            for (key, name) in keys {
                let frame = Frame::new().fill(CHIP).stroke(Stroke::new(1.0, BORDER)).corner_radius(5);
                frame.inner_margin(Margin::symmetric(7, 2)).show(ui, |ui| ui.label(RichText::new(key).size(12.0)));
                ui.label(RichText::new(name).color(MUTED).size(13.0));
                ui.add_space(8.0);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(plural(self.visible.len(), tr("copy", "copia"), tr("copies", "copias")))
                        .color(MUTED)
                        .size(13.0),
                );
            });
        });
    }
}

/// Texto con su formato. Los colores del original no se usan: sobre fondo oscuro muchos no se leerían.
fn formatted(ui: &mut egui::Ui, rich: &Rich) {
    ui.spacing_mut().item_spacing.y = 3.0;
    for block in &rich.blocks {
        if block.apart {
            ui.add_space(8.0);
        }
        let mut job = egui::text::LayoutJob::default();
        for (text, style) in &block.spans {
            let size = [15.0, 22.0, 19.5, 17.5, 16.0, 15.0, 15.0][usize::from(style.heading)];
            let color = if style.link { ACCENT } else { TEXT };
            let line = |on| if on { Stroke::new(1.0, color) } else { Stroke::NONE };
            let format = egui::TextFormat {
                font_id: if style.code { FontId::monospace(size - 1.5) } else { FontId::proportional(size) },
                color,
                background: if style.code { CHIP } else { Color32::TRANSPARENT },
                coords: egui::epaint::text::VariationCoords::new(style.bold.then_some((b"wght", 700.0))),
                italics: style.italic,
                underline: line(style.underline || style.link),
                strikethrough: line(style.strike),
                ..Default::default()
            };
            job.append(text, 0.0, format);
        }
        if job.text.is_empty() {
            ui.add_space(12.0);
            continue;
        }
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let marker = if block.marker.is_empty() { 0.0 } else { 20.0 };
            ui.add_space(22.0 * block.indent as f32 - marker);
            if !block.marker.is_empty() {
                ui.label(RichText::new(&block.marker).color(MUTED).size(15.0));
            }
            ui.add(egui::Label::new(job).wrap());
        });
    }
}

/// Longitud y tipos de carácter. Devuelve si cambió algo.
fn recipe_controls(ui: &mut egui::Ui, recipe: &mut Recipe) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let name = ui.label(tr("Length", "Longitud"));
        ui.spacing_mut().slider_width = ui.available_width() - 40.0;
        let slider = egui::Slider::new(&mut recipe.length, secrets::LENGTHS).show_value(false).trailing_fill(true);
        changed |= ui.add(slider).labelled_by(name.id).changed();
        ui.label(recipe.length.to_string());
    });
    let kinds = [recipe.upper, recipe.lower, recipe.digits, recipe.symbols].iter().filter(|on| **on).count();
    ui.horizontal_wrapped(|ui| {
        for (on, name) in [
            (&mut recipe.upper, tr("Uppercase", "Mayúsculas")),
            (&mut recipe.lower, tr("Lowercase", "Minúsculas")),
            (&mut recipe.digits, tr("Numbers", "Números")),
            (&mut recipe.symbols, tr("Symbols", "Símbolos")),
        ] {
            // El último tipo no se puede quitar.
            let enabled = !*on || kinds > 1;
            changed |= ui.add_enabled(enabled, Checkbox::new(on, name)).changed();
        }
        let readable = tr("Avoid look-alikes (0 O, 1 l I)", "Evitar parecidos (0 O, 1 l I)");
        changed |= ui.checkbox(&mut recipe.readable, readable).changed();
    });
    changed
}

/// Botón de una opción entre varias. Devuelve si se ha elegido.
fn choice(ui: &mut egui::Ui, text: egui::WidgetText, chosen: bool) -> bool {
    let name = text.text().trim().to_string();
    let button = Button::new(text).fill(if chosen { ACCENT_SOFT } else { CHIP });
    let button = ui.add(button.stroke(Stroke::new(1.0, if chosen { ACCENT } else { BORDER })));
    button.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, chosen, &name));
    button.clicked()
}

impl eframe::App for Window {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        Color32::TRANSPARENT.to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        while let Ok(Picture { name, pixels, size }) = self.incoming.1.try_recv() {
            let texture = ctx.load_texture(tr("copy", "copia"), pixels, SMOOTH);
            self.pictures.insert(name, (texture, size));
        }
        let focused = ui.input(|i| i.viewport().focused).unwrap_or(false);
        self.had_focus |= focused;
        // Con un formulario abierto no se cierra sola: se perdería lo escrito.
        if self.had_focus && !focused && matches!(self.pane, Pane::Preview) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }

        if let Pane::Qr(form) = &mut self.pane
            && let Some(path) = form.picker.as_ref().and_then(|picker| picker.try_recv().ok())
        {
            self.message = form.use_logo(&path).err().map(|e| e.to_string());
        }
        while let Ok(text) = self.copied.try_recv() {
            if let Err(e) = self.copy_selection(&ctx, text) {
                self.message = Some(format!("{}: {e}", tr("Could not copy it", "No pude copiarlo")));
            }
        }
        #[cfg(not(target_os = "linux"))]
        self.record(ui);
        let mut action = self.keyboard(ui);
        let moved = matches!(action, Some(Action::Select(_)));
        if let Some(Action::Select(position)) = action.take_if(|_| moved) {
            self.selected = position.min(self.visible.len().saturating_sub(1));
            self.cover();
        }

        theme::backdrop(ui.painter(), ui.max_rect());
        let bar = |vertical| Frame::new().inner_margin(Margin::symmetric(20, vertical));
        let header = Panel::top("search").frame(bar(14)).show_separator_line(false).show(ui, |ui| self.header(ui));
        action = action.or(header.inner);
        let line = header.response.rect;
        theme::gradient_line(ui.painter(), Rect::from_x_y_ranges(line.x_range(), line.bottom() - 2.0..=line.bottom()));
        Panel::bottom("keys").frame(bar(10)).show_separator_line(false).show(ui, |ui| self.footer(ui));

        let margin = Frame::new().inner_margin(Margin { left: 12, right: 4, top: 10, bottom: 0 });
        let list = Panel::left("list").frame(margin).resizable(false).exact_size(ui.available_width() * 0.45);
        let list = list.show_separator_line(false).show(ui, |ui| self.list(ui, moved));
        action = action.or(list.inner);

        let margin = Frame::new().inner_margin(Margin { left: 4, right: 14, top: 10, bottom: 0 });
        let pane = egui::CentralPanel::default().frame(margin).show(ui, |ui| {
            let card = Frame::new().fill(SURFACE).stroke(Stroke::new(1.0, BORDER)).corner_radius(12).inner_margin(16);
            let mut generator = None;
            if self.tab == Tab::Passwords && matches!(self.pane, Pane::Preview) {
                let bottom = Panel::bottom("generator").frame(Frame::new().inner_margin(Margin { top: 10, ..Margin::ZERO }));
                let bottom = bottom.resizable(false).show_separator_line(false);
                generator = bottom.show(ui, |ui| card.show(ui, |ui| self.generator(ui)).inner).inner;
            }
            let shown = card.show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                if matches!(self.pane, Pane::Preview) {
                    self.preview(ui)
                } else {
                    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.form(ui)).inner
                }
            });
            generator.or(shown.inner)
        });
        action = action.or(pane.inner);
        // `Ctrl+C` copia lo seleccionado con el ratón o en el buscador; si no hay nada, la contraseña.
        if matches!(self.pane, Pane::Preview)
            && self.login().is_some()
            && ui.input(|i| i.events.contains(&egui::Event::Copy))
            && !ctx.plugin::<egui::text_selection::LabelSelectionState>().lock().has_selection()
            && !ctx.output(|o| o.commands.iter().any(|c| matches!(c, egui::OutputCommand::CopyText(_))))
        {
            action = Some(Action::Copy);
        }

        if let Some(action) = action {
            if let Err(e) = self.apply(&ctx, action) {
                self.message = Some(format!("{}: {e}", tr("Could not do it", "No pude hacerlo")));
            }
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(text: &str, label: Option<(&str, bool)>) -> Clip {
        let label = label.map(|(alias, hidden)| Label { icon: "bot".into(), alias: alias.into(), hidden });
        Clip {
            path: "x".into(),
            content: Content::Text(text.into()),
            copied: SystemTime::now(),
            label,
            image_text: None,
            html: None,
        }
    }

    #[test]
    fn search_covers_text_and_alias_but_not_hidden_text() {
        assert!(matches(&clip("Hola Ñandú", None), Tab::All, &fold("ñan"), false));
        assert!(!matches(&clip("Hola", None), Tab::Saved, "", false));
        assert!(matches(&clip("x", Some(("Mi Prompt", false))), Tab::Saved, "prompt", false));
        let secret = clip("clave123", Some(("pruebas", true)));
        assert!(matches(&secret, Tab::All, "pruebas", false));
        assert!(!matches(&secret, Tab::All, "clave", false));
        assert_eq!(clip("clave123", Some(("", true))).title().0, "••••••••");
    }

    #[test]
    fn search_finds_passwords_by_any_field_and_forgives_a_typo() {
        let mut saved = clip("", Some(("Correo Institucional", true)));
        saved.content = Content::Password(Login { user: "ana".into(), email: "ana@a.mx".into(), url: "https://b.org".into() });
        for query in ["institucional", "institucional correo", "ana", "a.mx", "b.org", "correo b.org"] {
            assert!(matches(&saved, Tab::Passwords, query, false), "{query}");
        }
        for query in ["intitucional", "insttitucional", "institucionel", "nstitucional"] {
            assert!(matches(&saved, Tab::All, query, true), "{query}");
        }
        assert!(!matches(&saved, Tab::All, "intitucional", false));
        for query in ["intitucionel", "anb", "correo banco"] {
            assert!(!matches(&saved, Tab::All, query, true), "{query}");
        }
    }

    #[test]
    fn describes_clips() {
        assert_eq!(one_line("\n  fn main()\n\t{ }"), "fn main() { }");
        let ago = |minutes: u64| age(SystemTime::now() - std::time::Duration::from_secs(minutes * 60));
        assert_eq!([0, 59, 60, 1440].map(ago), ["now", "59 min ago", "1 h ago", "1 d ago"]);
        assert!(ICONS.iter().all(|&icon| Icon::try_from(icon.to_string().as_str()).is_ok()));
    }

    #[test]
    fn search_ignores_accents_and_case() {
        for text in ["El CÓDIGO y la contraseña", "el co\u{301}digo y la contrasen\u{303}a"] {
            let clip = clip(text, None);
            for query in ["codigo", "Código", "contrasena", "CONTRASEÑA"] {
                assert!(matches(&clip, Tab::All, &fold(query), false), "{query} en {text}");
            }
            assert!(!matches(&clip, Tab::All, &fold("codiga"), false));
        }
    }
}
