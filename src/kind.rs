//! Adivina qué es un texto para darle icono y nombre. Solo es orientativo: no cambia lo que se guarda ni se copia.
use crate::lang::tr;
use eframe::egui::Color32;
use lucide_icons::Icon;
use std::path::Path;

/// Sin palabras corrientes en inglés (`find`, `make`, `cat`…), que darían falsos avisos en textos normales.
const COMMANDS: [&str; 40] = [
    "apt",
    "awk",
    "bun",
    "cargo",
    "cd",
    "chmod",
    "chown",
    "claude",
    "cp",
    "curl",
    "dnf",
    "docker",
    "flatpak",
    "gh",
    "git",
    "grep",
    "gsettings",
    "journalctl",
    "kubectl",
    "ls",
    "mkdir",
    "mv",
    "node",
    "npm",
    "npx",
    "pip",
    "pnpm",
    "podman",
    "python3",
    "rg",
    "rm",
    "rsync",
    "rustup",
    "scp",
    "sed",
    "snap",
    "ssh",
    "sudo",
    "systemctl",
    "uv",
];

pub fn is_link(text: &str) -> bool {
    let text = text.trim();
    !text.contains(char::is_whitespace) && (text.starts_with("https://") || text.starts_with("http://"))
}

pub fn of(text: &str) -> (Icon, &'static str) {
    let text = text.trim();
    let one_word = !text.contains(char::is_whitespace);
    if is_link(text) {
        (Icon::Link, tr("Link", "Enlace"))
    } else if one_word && is_email(text) {
        (Icon::Mail, tr("Email", "Correo"))
    } else if color(text).is_some() {
        (Icon::Palette, "Color")
    } else if one_word && is_path(text) {
        (Icon::Folder, tr("Path", "Ruta"))
    } else if is_json(text) {
        (Icon::Braces, "JSON")
    } else if is_sql(text) {
        (Icon::Database, "SQL")
    } else if is_command(text) {
        (Icon::Terminal, tr("Command", "Comando"))
    } else if ["{", "};", "();", "::", "=>", "</", "&&"].iter().any(|mark| text.contains(mark)) {
        (Icon::Code, tr("Code", "Código"))
    } else {
        (Icon::TextAlignStart, tr("Text", "Texto"))
    }
}

/// Color hexadecimal de CSS. `#123` sin letras se descarta: suele ser el número de una incidencia.
pub fn color(text: &str) -> Option<Color32> {
    let text = text.trim();
    let digits = text.strip_prefix('#')?;
    if digits.len() < 6 && digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Color32::from_hex(text).ok()
}

fn is_email(word: &str) -> bool {
    let Some((user, domain)) = word.split_once('@') else { return false };
    let valid = |c: char| c.is_alphanumeric() || ".-".contains(c);
    !user.is_empty()
        && !user.contains(['/', ':'])
        && domain.chars().all(valid)
        && domain.split('.').count() > 1
        && domain.split('.').all(|part| !part.is_empty())
}

fn is_path(word: &str) -> bool {
    let relative = || {
        let extension = Path::new(word).extension().and_then(|e| e.to_str()).unwrap_or_default();
        word.contains('/') && extension.starts_with(|c: char| c.is_ascii_alphabetic())
    };
    ["/", "~/", "./", "../", "file://"].iter().any(|start| word.starts_with(start)) || relative()
}

fn is_json(text: &str) -> bool {
    let wrapped = |open, close| text.starts_with(open) && text.ends_with(close);
    (wrapped('{', '}') || wrapped('[', ']')) && (text.contains("\":") || text.contains("\" :"))
}

fn is_sql(text: &str) -> bool {
    let start: String = text.chars().take(2000).collect();
    let words: Vec<_> = start.split_whitespace().collect();
    let upper: Vec<_> = words.iter().map(|w| w.to_uppercase()).collect();
    let has = |word: &str| upper.iter().any(|w| w == word);
    let shape = match upper.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["SELECT", ..] => has("FROM"),
        ["WITH", ..] => has("AS") && has("SELECT"),
        ["UPDATE", ..] => has("SET"),
        ["INSERT", "INTO", ..] | ["DELETE", "FROM", ..] => true,
        ["CREATE" | "ALTER" | "DROP", "TABLE" | "VIEW" | "INDEX" | "DATABASE", ..] => true,
        _ => false,
    };
    // «Select one from the list» es una frase: en minúsculas se pide además algún símbolo.
    shape && (words[0] == upper[0] || start.contains(['*', ';', '=']))
}

fn is_command(text: &str) -> bool {
    // Copiado de la terminal con su indicador, aunque no esté en la primera línea.
    if text.lines().any(|line| line.starts_with("❯ ") || line.starts_with("$ ")) {
        return true;
    }
    let first = text.split_whitespace().next().unwrap_or_default();
    COMMANDS.contains(&first) && first != text || first.starts_with("./") || first.starts_with("../")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_each_kind() {
        let cases = [
            ("Link", &["https://a.b/c", " http://localhost:3000\n"][..]),
            ("Email", &["ana@ejemplo.com"]),
            ("Color", &["#2dd4bf", "#FFF", "#2dd4bf80"]),
            ("Path", &["./target/release/clipo", "../a", "/", "~/x", "file:///a/b", "src/window.rs"]),
            ("JSON", &["{\"a\": 1}", "[\n{\"a\" : 1}\n]"]),
            ("SQL", &["SELECT id\nFROM clientes", "select * from t", "INSERT INTO t VALUES (1)"]),
            ("Command", &["git status", "sudo apt update", "./clipo daemon", "clipo on main\n❯ ls"]),
            ("Code", &["fn main() {\n}", "std::fs", "</div>"]),
            ("Text", &["hola a todos", "y/o", "24/7", "#123", "git", "@ana", "Select one from the list", "a@b", ""]),
        ];
        for (expected, texts) in cases {
            for text in texts {
                assert_eq!(of(text).1, expected, "{text:?}");
            }
        }
    }
}
