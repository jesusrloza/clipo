//! El historial es una carpeta: un archivo por copia, con nombre = hash del contenido y fecha = última copia.
//! Los textos no llevan extensión y las imágenes son `.png`. Lo guardado vive en `guardados/`, que nunca se
//! recorta, junto a un `.meta` con su icono, su alias y si se oculta. De una contraseña solo hay aquí una ficha
//! `.pass` con usuario, correo y URL; la contraseña está en el llavero (`secrets.rs`), con el mismo nombre.
//! Un QR hecho aquí es una imagen más, con su enlace en un `.qr` al lado. El texto que se
//! lee en una imagen (`ocr.rs`) va igual, en un `.txt`, y el formato de un texto, en un `.html`.
use crate::config::{Config, folder};
use image::{ImageFormat, RgbaImage};
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::hash::{BuildHasher, DefaultHasher, Hash, Hasher, RandomState};
use std::io::{self, Cursor, Write};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Las imágenes ocupan mucho más que el texto, así que tienen su propio límite.
pub const MAX_IMAGES: usize = 50;
const SAVED: &str = "guardados";

pub enum Content {
    Text(String),
    /// Con el enlace que contiene, si es un QR hecho con clipo.
    Image(Option<String>),
    Password(Login),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Login {
    pub user: String,
    pub email: String,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub icon: String,
    pub alias: String,
    pub hidden: bool,
}

pub struct Clip {
    pub path: PathBuf,
    pub content: Content,
    pub copied: SystemTime,
    pub label: Option<Label>,
    /// Texto leído en la imagen; `None` si no es una imagen o aún no se ha leído.
    pub image_text: Option<String>,
    /// El texto con su formato, si lo tenía al copiarlo.
    pub html: Option<String>,
}

pub fn open() -> io::Result<PathBuf> {
    let dir = folder("XDG_DATA_HOME", ".local/share")?;
    let mut builder = DirBuilder::new();
    // Solo el usuario puede leerlo: el historial puede contener datos privados. En Windows ya lo asegura su carpeta.
    #[cfg(unix)]
    builder.mode(0o700);
    builder.recursive(true).create(dir.join(SAVED))?;
    Ok(dir)
}

/// Sin `html` se conserva el formato que ya tuviera: es lo que pasa al copiar desde clipo sin él.
pub fn add_text(dir: &Path, text: &str, html: Option<&str>) -> io::Result<()> {
    let name = format!("{:016x}", hash(text));
    if let Some(html) = html {
        write(&place(dir, &name).with_extension("html"), html.as_bytes())?;
    }
    add(dir, name, text.as_bytes())
}

/// Donde está o irá una copia: entre las guardadas, si ya lo estaba.
fn place(dir: &Path, name: &str) -> PathBuf {
    let saved = dir.join(SAVED).join(name);
    if saved.exists() { saved } else { dir.join(name) }
}

pub fn add_image(dir: &Path, png: &[u8]) -> io::Result<()> {
    add(dir, format!("{:016x}.png", hash(png)), png)
}

/// Añade un QR y devuelve su ruta. Al copiarlo, el daemon verá los mismos bytes y no lo duplicará.
pub fn add_qr(dir: &Path, picture: &RgbaImage, link: &str) -> io::Result<PathBuf> {
    let png = encode_png(picture)?;
    let name = format!("{:016x}.png", hash(&png[..]));
    let path = place(dir, &name);
    write(&path.with_extension("qr"), link.as_bytes())?;
    add(dir, name, &png)?;
    Ok(path)
}

pub fn encode_png(picture: &RgbaImage) -> io::Result<Vec<u8>> {
    let mut png = Cursor::new(Vec::new());
    picture.write_to(&mut png, ImageFormat::Png).map_err(io::Error::other)?;
    Ok(png.into_inner())
}

// shortcut: DefaultHasher puede cambiar entre versiones de Rust, y entonces una copia vieja se duplicaría una vez.
fn hash(content: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    content.hash(&mut hasher);
    hasher.finish()
}

fn add(dir: &Path, name: String, bytes: &[u8]) -> io::Result<()> {
    match touch(&dir.join(SAVED).join(&name)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => write(&dir.join(name), bytes),
        result => result,
    }
}

/// La pone la primera, como recién copiada.
pub fn touch(path: &Path) -> io::Result<()> {
    // Windows no deja cambiar la fecha de un archivo abierto solo para leer.
    OpenOptions::new().write(true).open(path)?.set_modified(SystemTime::now())
}

/// Archivo nuevo que solo puede leer el usuario.
fn create(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    options.mode(0o600);
    options.write(true).create(true).truncate(true).open(path)
}

fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_file_name(format!(".tmp-{}", std::process::id()));
    let mut file = create(&tmp)?;
    file.write_all(bytes)?;
    fs::rename(tmp, path)
}

/// Borra lo que supere los límites. Lo guardado no se toca.
pub fn trim(dir: &Path, config: &Config) -> io::Result<()> {
    let mut images = 0;
    for (position, (copied, path)) in newest_first(dir)?.into_iter().enumerate() {
        images += is_image(&path) as usize;
        let expired = config.max_days > 0
            && copied.elapsed().unwrap_or_default() > Duration::from_secs(config.max_days.saturating_mul(86400));
        if position >= config.max_clips || expired || (is_image(&path) && images > MAX_IMAGES) {
            remove(&path)?;
        }
    }
    Ok(())
}

/// Borra todo lo que no está guardado y devuelve cuántas copias eran. Las contraseñas siempre están guardadas.
pub fn clear(dir: &Path) -> io::Result<usize> {
    let clips = newest_first(dir)?;
    for (_, path) in &clips {
        remove(path)?;
    }
    Ok(clips.len())
}

/// Todas las copias, guardadas o no, de la más reciente a la más antigua.
pub fn list(dir: &Path) -> io::Result<Vec<Clip>> {
    let mut files = newest_first(dir)?;
    files.extend(newest_first(&dir.join(SAVED))?);
    files.sort_by(|a, b| b.cmp(a));
    let clip = |(copied, path): (SystemTime, PathBuf)| {
        // Un archivo ilegible, o borrado mientras leemos, no debe ocultar el resto.
        let content = match path.extension().and_then(|e| e.to_str()) {
            Some("png") => Content::Image(fs::read_to_string(path.with_extension("qr")).ok()),
            Some("pass") => Content::Password(read_login(&path)),
            _ => Content::Text(fs::read_to_string(&path).ok()?),
        };
        let label = path.parent()?.ends_with(SAVED).then(|| read_label(&path));
        let image_text = is_image(&path).then(|| fs::read_to_string(path.with_extension("txt")).ok()).flatten();
        let html = matches!(content, Content::Text(_)).then(|| fs::read_to_string(path.with_extension("html")).ok()).flatten();
        Some(Clip { path, content, copied, label, image_text, html })
    };
    Ok(files.into_iter().filter_map(clip).collect())
}

/// Imágenes cuyo texto falta por leer, la más reciente primero. De un QR ya se sabe su enlace.
pub fn images_without_text(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = newest_first(dir)?;
    files.extend(newest_first(&dir.join(SAVED))?);
    let pending = |path: &PathBuf| is_image(path) && ["txt", "qr"].iter().all(|e| !path.with_extension(e).exists());
    Ok(files.into_iter().map(|(_, path)| path).filter(pending).collect())
}

pub fn add_image_text(image: &Path, text: &str) -> io::Result<()> {
    let target = image.with_extension("txt");
    // Nombre propio: el temporal de `write` puede estar usándolo a la vez el hilo que guarda las copias.
    let tmp = image.with_extension("txt-tmp");
    create(&tmp)?.write_all(text.as_bytes())?;
    fs::rename(tmp, &target)?;
    // Si mientras tanto se borró o se movió, su texto no debe quedarse atrás.
    if image.exists() { Ok(()) } else { remove_file(&target) }
}

pub fn count(dir: &Path) -> io::Result<usize> {
    Ok(newest_first(dir)?.len() + newest_first(&dir.join(SAVED))?.len())
}

fn is_image(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "png")
}

/// Las tres primeras líneas de un archivo; vacías si faltan.
fn three_lines(path: &Path) -> [String; 3] {
    let text = fs::read_to_string(path).unwrap_or_default();
    let mut lines = text.lines().map(String::from);
    std::array::from_fn(|_| lines.next().unwrap_or_default())
}

fn one_line(text: &str) -> String {
    text.replace(['\n', '\r'], " ").trim().into()
}

fn read_label(path: &Path) -> Label {
    let [icon, alias, hidden] = three_lines(&path.with_extension("meta"));
    Label { icon, alias, hidden: hidden == "oculto" }
}

fn write_label(path: &Path, label: &Label) -> io::Result<()> {
    let hidden = if label.hidden { "oculto" } else { "" };
    let text = format!("{}\n{}\n{hidden}\n", label.icon, one_line(&label.alias));
    write(&path.with_extension("meta"), text.as_bytes())
}

fn read_login(path: &Path) -> Login {
    let [user, email, url] = three_lines(path);
    Login { user, email, url }
}

/// Nombre al azar: un hash de la contraseña permitiría comprobar intentos sin abrir el llavero.
pub fn new_password_id() -> String {
    format!("{:016x}", RandomState::new().hash_one(SystemTime::now()))
}

/// Escribe la ficha de la contraseña `id` y borra la copia `source` de la que salió, si la hay, que está sin cifrar.
/// La contraseña ya debe estar en el llavero.
pub fn keep_password(dir: &Path, id: &str, source: Option<&Path>, label: &Label, login: &Login) -> io::Result<PathBuf> {
    let target = dir.join(SAVED).join(format!("{id}.pass"));
    write_label(&target, label)?;
    let [user, email, url] = [&login.user, &login.email, &login.url].map(|field| one_line(field));
    write(&target, format!("{user}\n{email}\n{url}\n").as_bytes())?;
    if let Some(source) = source.filter(|&source| source != target) {
        remove(source)?;
    }
    Ok(target)
}

/// Borra una copia junto con sus archivos acompañantes, si los tiene.
pub fn remove(path: &Path) -> io::Result<()> {
    remove_file(path)?;
    remove_file(&path.with_extension("meta"))?;
    remove_file(&path.with_extension("txt"))?;
    remove_file(&path.with_extension("html"))?;
    remove_file(&path.with_extension("qr"))
}

/// Mueve una copia, con su enlace o su texto si es una imagen, o con su formato.
fn rename(from: &Path, to: &Path) -> io::Result<()> {
    for extension in ["qr", "txt", "html"] {
        match fs::rename(from.with_extension(extension), to.with_extension(extension)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    fs::rename(from, to)
}

/// Guarda la copia (o cambia su etiqueta si ya lo estaba).
pub fn keep(dir: &Path, path: &Path, label: &Label) -> io::Result<()> {
    let target = dir.join(SAVED).join(path.file_name().ok_or(io::ErrorKind::InvalidInput)?);
    write_label(&target, label)?;
    if path != target { rename(path, &target) } else { Ok(()) }
}

/// Devuelve una copia guardada al historial normal, como recién copiada para que no caduque en el acto.
pub fn unkeep(dir: &Path, path: &Path) -> io::Result<()> {
    touch(path)?;
    rename(path, &dir.join(path.file_name().ok_or(io::ErrorKind::InvalidInput)?))?;
    remove_file(&path.with_extension("meta"))
}

fn remove_file(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

fn newest_first(dir: &Path) -> io::Result<Vec<(SystemTime, PathBuf)>> {
    let is_clip = |name: &str| {
        let hash = name.strip_suffix(".png").or(name.strip_suffix(".pass")).unwrap_or(name);
        hash.len() == 16 && hash.bytes().all(|b| b.is_ascii_hexdigit())
    };
    let mut files: Vec<_> = fs::read_dir(dir)?
        .flatten()
        .filter(|e| e.file_name().to_str().is_some_and(is_clip))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    files.sort_by(|a, b| b.cmp(a));
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread::sleep;

    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("clipo-{name}-{}", std::process::id()));
        fs::create_dir_all(dir.join(SAVED)).unwrap();
        dir
    }

    fn add(dir: &Path, text: &str) {
        add_text(dir, text, None).unwrap();
        sleep(Duration::from_millis(10)); // la fecha del archivo tiene precisión de milisegundos
    }

    fn texts(dir: &Path) -> Vec<String> {
        let text = |c: Clip| match c.content {
            Content::Text(text) => text,
            Content::Image(link) => link.unwrap_or("<imagen>".into()),
            Content::Password(login) => format!("<{}>", login.user),
        };
        list(dir).unwrap().into_iter().map(text).collect()
    }

    #[test]
    fn orders_dedupes_removes_and_trims() {
        let dir = test_dir("trim");
        add(&dir, "uno");
        add(&dir, "dos\nñ");
        add(&dir, "uno");
        assert_eq!(texts(&dir), ["uno", "dos\nñ"]);

        remove(&list(&dir).unwrap()[0].path).unwrap();
        assert_eq!(texts(&dir), ["dos\nñ"]);

        for text in ["a", "b", "c"] {
            add(&dir, text);
        }
        let config = Config { max_clips: 3, ..Config::default() };
        trim(&dir, &config).unwrap();
        assert_eq!(texts(&dir), ["c", "b", "a"]);

        let old = OpenOptions::new().write(true).open(&list(&dir).unwrap()[2].path).unwrap();
        old.set_modified(SystemTime::now() - Duration::from_secs(3 * 86400)).unwrap();
        trim(&dir, &config).unwrap();
        assert_eq!(texts(&dir).len(), 3);
        trim(&dir, &Config { max_days: 2, ..config }).unwrap();
        assert_eq!(texts(&dir), ["c", "b"]);

        for i in 0..=MAX_IMAGES {
            add_image(&dir, &[i as u8]).unwrap();
        }
        trim(&dir, &Config::default()).unwrap();
        assert_eq!(texts(&dir).iter().filter(|t| *t == "<imagen>").count(), MAX_IMAGES);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn saved_clips_survive_trimming_and_are_not_duplicated() {
        let dir = test_dir("keep");
        add(&dir, "prompt");
        let label = Label { icon: "bot".into(), alias: "Mi\nprompt".into(), hidden: true };
        keep(&dir, &list(&dir).unwrap()[0].path, &label).unwrap();
        add(&dir, "otra");
        trim(&dir, &Config { max_clips: 0, ..Config::default() }).unwrap();
        assert_eq!(texts(&dir), ["prompt"]);
        assert_eq!(list(&dir).unwrap()[0].label, Some(Label { alias: "Mi prompt".into(), ..label }));

        add(&dir, "otra");
        add(&dir, "prompt");
        assert_eq!(texts(&dir), ["prompt", "otra"]);

        unkeep(&dir, &list(&dir).unwrap()[0].path).unwrap();
        assert_eq!(list(&dir).unwrap()[0].label, None);
        assert_eq!(texts(&dir), ["prompt", "otra"]);
        assert_eq!(fs::read_dir(dir.join(SAVED)).unwrap().count(), 0);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn format_follows_its_text() {
        let dir = test_dir("html");
        let html = |dir: &Path| list(dir).unwrap()[0].html.clone();
        add_text(&dir, "hola", Some("<b>hola</b>")).unwrap();
        add(&dir, "hola"); // copiada sin formato: no lo pierde
        assert_eq!(html(&dir).as_deref(), Some("<b>hola</b>"));

        let label = Label { icon: "bot".into(), alias: "x".into(), hidden: false };
        keep(&dir, &list(&dir).unwrap()[0].path, &label).unwrap();
        assert_eq!(html(&dir).as_deref(), Some("<b>hola</b>"));
        add_text(&dir, "hola", Some("<i>hola</i>")).unwrap();
        assert_eq!((list(&dir).unwrap().len(), html(&dir).as_deref()), (1, Some("<i>hola</i>")));
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1); // solo la carpeta de guardados

        keep_password(&dir, &new_password_id(), Some(&list(&dir).unwrap()[0].path), &label, &Login::default()).unwrap();
        assert!(fs::read_dir(dir.join(SAVED)).unwrap().all(|f| f.unwrap().path().extension().is_some_and(|e| e != "html")));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn clearing_keeps_only_saved_clips_and_passwords() {
        let dir = test_dir("clear");
        let label = Label { icon: "bot".into(), alias: "x".into(), hidden: false };
        add(&dir, "guardada");
        keep(&dir, &list(&dir).unwrap()[0].path, &label).unwrap();
        let login = Login { user: "ana".into(), ..Login::default() };
        keep_password(&dir, &new_password_id(), None, &label, &login).unwrap();
        add(&dir, "suelta");
        add_qr(&dir, &RgbaImage::new(4, 4), "https://a.mx").unwrap();
        add_image(&dir, b"imagen").unwrap();
        add_image_text(&images_without_text(&dir).unwrap()[0], "hola").unwrap();

        assert_eq!(clear(&dir).unwrap(), 3);
        let mut left = texts(&dir);
        left.sort();
        assert_eq!(left, ["<ana>", "guardada"]);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1); // ni rastro del enlace ni del texto de las imágenes
        assert_eq!(clear(&dir).unwrap(), 0);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn password_replaces_the_plain_copy() {
        let dir = test_dir("password");
        add(&dir, "clave123");
        let label = Label { icon: "key-round".into(), alias: "Pruebas".into(), hidden: true };
        keep(&dir, &list(&dir).unwrap()[0].path, &label).unwrap();
        let login = Login { user: "ana".into(), email: "ana@a.com".into(), url: "a.com".into() };
        let id = new_password_id();
        let path = keep_password(&dir, &id, Some(&list(&dir).unwrap()[0].path), &label, &login).unwrap();

        let clips = list(&dir).unwrap();
        assert_eq!((clips.len(), &clips[0].path, &clips[0].label), (1, &path, &Some(label.clone())));
        assert!(matches!(&clips[0].content, Content::Password(l) if *l == login));
        for file in fs::read_dir(dir.join(SAVED)).unwrap() {
            assert!(!fs::read_to_string(file.unwrap().path()).unwrap().contains("clave123"));
        }

        keep_password(&dir, &id, Some(&path), &label, &Login::default()).unwrap();
        assert_eq!(texts(&dir), ["<>"]);
        remove(&path).unwrap();
        assert_eq!(fs::read_dir(dir.join(SAVED)).unwrap().count(), 0);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn qr_keeps_its_link_wherever_it_goes() {
        let dir = test_dir("qr");
        let picture = RgbaImage::from_pixel(4, 4, image::Rgba([1, 2, 3, 255]));
        let path = add_qr(&dir, &picture, "https://a.mx").unwrap();
        add_image(&dir, &encode_png(&picture).unwrap()).unwrap();
        assert_eq!(texts(&dir), ["https://a.mx"]);

        let label = Label { icon: "star".into(), alias: "x".into(), hidden: false };
        keep(&dir, &path, &label).unwrap();
        assert_eq!(texts(&dir), ["https://a.mx"]);
        assert_eq!(add_qr(&dir, &picture, "https://a.mx").unwrap(), list(&dir).unwrap()[0].path);
        unkeep(&dir, &list(&dir).unwrap()[0].path).unwrap();
        assert_eq!(texts(&dir), ["https://a.mx"]);

        trim(&dir, &Config { max_clips: 0, ..Config::default() }).unwrap();
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1); // solo queda la carpeta de guardados
        assert_eq!(fs::read_dir(dir.join(SAVED)).unwrap().count(), 0);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn image_text_follows_its_image() {
        let dir = std::env::temp_dir().join(format!("clipo-ocr-{}", std::process::id()));
        fs::create_dir_all(dir.join(SAVED)).unwrap();
        add_image(&dir, b"imagen").unwrap();
        let path = images_without_text(&dir).unwrap().remove(0);
        add_image_text(&path, "hola").unwrap();
        assert!(images_without_text(&dir).unwrap().is_empty());
        keep(&dir, &path, &Label { icon: "x".into(), alias: "a".into(), hidden: false }).unwrap();
        let saved = list(&dir).unwrap().remove(0);
        assert_eq!(saved.image_text.as_deref(), Some("hola"));
        remove(&saved.path).unwrap();
        // La lectura puede acabar después de borrar la imagen.
        add_image_text(&saved.path, "tarde").unwrap();
        assert_eq!(fs::read_dir(dir.join(SAVED)).unwrap().count(), 0);
        fs::remove_dir_all(dir).unwrap();
    }
}
