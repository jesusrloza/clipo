//! Lee el formato de un texto copiado (HTML) para enseñarlo en la vista previa: negrita, cursiva, subrayado, títulos,
//! listas, enlaces y código. Es solo una vista: al pegar va el HTML original, con todo lo que aquí no se enseña.

/// Hasta dónde se lee: dibujar textos enormes congelaría la ventana.
const MAX_CHARS: usize = 20_000;
/// Un HTML retorcido no debe hacer crecer la pila sin fin.
const MAX_DEPTH: usize = 200;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub code: bool,
    pub link: bool,
    /// 1 a 6; 0 si no es un título.
    pub heading: u8,
}

#[derive(Debug, Default, PartialEq)]
pub struct Block {
    /// Niveles de sangría: listas y citas.
    pub indent: usize,
    /// «•» o el número, si es el comienzo de un elemento de lista.
    pub marker: String,
    /// Separado del anterior, como un párrafo.
    pub apart: bool,
    pub spans: Vec<(String, Style)>,
}

pub struct Rich {
    pub blocks: Vec<Block>,
    pub cut: bool,
}

struct Open {
    tag: String,
    style: Style,
    hidden: bool,
    pre: bool,
    /// Número del próximo elemento, si es una lista numerada.
    next: Option<usize>,
}

#[derive(Default)]
struct Reader {
    open: Vec<Open>,
    blocks: Vec<Block>,
    block: Block,
    marker: String,
    apart: bool,
    chars: usize,
}

/// `None` si no hay ningún formato que enseñar.
pub fn read(html: &str) -> Option<Rich> {
    let mut reader = Reader::default();
    let mut rest = html;
    while !rest.is_empty() && reader.chars < MAX_CHARS {
        if let Some(comment) = rest.strip_prefix("<!--") {
            rest = comment.split_once("-->").map_or("", |(_, after)| after);
        } else if rest.starts_with('<') && rest[1..].starts_with(|c: char| c.is_ascii_alphabetic() || "/!?".contains(c)) {
            let end = tag_end(rest);
            let tag = rest[1..end].trim_end_matches('>');
            rest = &rest[end..];
            if let Some(name) = tag.strip_prefix('/') {
                reader.close(&name.trim().to_ascii_lowercase());
            } else {
                let name: String = tag.chars().take_while(char::is_ascii_alphanumeric).collect();
                let name = name.to_ascii_lowercase();
                // Su contenido no es HTML.
                if ["script", "style", "title"].contains(&name.as_str()) {
                    let close = format!("</{name}");
                    let found = rest.char_indices().find(|(i, _)| {
                        rest.as_bytes()[*i..].get(..close.len()).is_some_and(|b| b.eq_ignore_ascii_case(close.as_bytes()))
                    });
                    rest = found.map_or("", |(i, _)| &rest[i..]);
                } else if !name.is_empty() {
                    reader.open(&name, tag);
                }
            }
        } else {
            let end = rest.char_indices().skip(1).find(|(_, c)| *c == '<').map_or(rest.len(), |(i, _)| i);
            reader.text(&decode(&rest[..end]));
            rest = &rest[end..];
        }
    }
    let cut = !rest.is_empty();
    reader.flush();
    let shown = |block: &Block| !block.marker.is_empty() || block.spans.iter().any(|(_, style)| *style != Style::default());
    reader.blocks.iter().any(shown).then_some(Rich { blocks: reader.blocks, cut })
}

/// Dónde acaba la etiqueta: un `>` entre comillas no cuenta.
fn tag_end(html: &str) -> usize {
    let mut quote = None;
    let mut before = ' ';
    for (i, c) in html.char_indices() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '>' => return i + 1,
            // Solo tras `=`: en `<!don't>` no abre nada.
            None if (c == '"' || c == '\'') && before == '=' => quote = Some(c),
            None => {}
        }
        if !c.is_whitespace() {
            before = c;
        }
    }
    html.len()
}

/// Valor de un atributo, entre comillas o no.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = tag.trim_start_matches(|c: char| c.is_ascii_alphanumeric());
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        let end = rest.find(|c: char| c.is_whitespace() || c == '=')?;
        let key = &rest[..end];
        rest = rest[end..].trim_start();
        let Some(value) = rest.strip_prefix('=') else { continue };
        let value = value.trim_start();
        let (value, after) = match value.chars().next() {
            Some(q @ ('"' | '\'')) => value[1..].split_once(q)?,
            _ => value.split_at(value.find(char::is_whitespace).unwrap_or(value.len())),
        };
        if key.eq_ignore_ascii_case(name) {
            return Some(value);
        }
        rest = after;
    }
}

fn decode(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.bytes().take(12).position(|b| b == b';');
        let letter = end.and_then(|end| {
            let name = &rest[1..end];
            if let Some(number) = name.strip_prefix('#') {
                let hex = number.strip_prefix(['x', 'X']);
                return hex.map_or(number.parse().ok(), |hex| u32::from_str_radix(hex, 16).ok()).and_then(char::from_u32);
            }
            Some(match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => '\u{a0}',
                _ => return None,
            })
        });
        // Los navegadores copian las demás letras tal cual; una entidad desconocida se deja como está.
        match (letter, end) {
            (Some(letter), Some(end)) => {
                out.push(letter);
                rest = &rest[end + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

fn is_block(tag: &str) -> bool {
    [
        "address",
        "article",
        "blockquote",
        "body",
        "dd",
        "div",
        "dl",
        "dt",
        "footer",
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "header",
        "hr",
        "li",
        "main",
        "nav",
        "ol",
        "p",
        "pre",
        "section",
        "table",
        "tr",
        "ul",
    ]
    .contains(&tag)
}

/// Los que llevan aire alrededor.
fn is_apart(tag: &str) -> bool {
    ["blockquote", "dl", "h1", "h2", "h3", "h4", "h5", "h6", "hr", "ol", "p", "pre", "table", "ul"].contains(&tag)
}

impl Reader {
    fn open(&mut self, tag: &str, source: &str) {
        if is_block(tag) {
            self.flush();
            // Una lista dentro de otra va pegada a ella.
            self.apart |= is_apart(tag) && !(["ul", "ol"].contains(&tag) && self.open.iter().any(|o| o.tag == "li"));
        }
        match tag {
            "br" => {
                self.push("\n");
                return;
            }
            "area" | "base" | "col" | "embed" | "hr" | "img" | "input" | "link" | "meta" | "source" | "track" | "wbr" => return,
            // `</li>` es opcional.
            "li" => {
                let list = self.open.iter().rposition(|o| o.tag == "ul" || o.tag == "ol").map_or(0, |i| i + 1);
                if let Some(i) = self.open[list..].iter().position(|o| o.tag == "li") {
                    self.open.truncate(list + i);
                }
                self.marker = match self.open.last_mut().and_then(|list| list.next.as_mut()) {
                    Some(next) => {
                        *next += 1;
                        format!("{}.", *next - 1)
                    }
                    None => "•".into(),
                };
            }
            _ => {}
        }
        if self.open.len() >= MAX_DEPTH {
            return;
        }
        let parent = self.open.last();
        let mut style = parent.map_or(Style::default(), |o| o.style);
        let mut hidden = parent.is_some_and(|o| o.hidden);
        let mut pre = parent.is_some_and(|o| o.pre);
        match tag {
            "b" | "strong" | "th" => style.bold = true,
            "i" | "em" | "cite" => style.italic = true,
            "u" | "ins" => style.underline = true,
            "s" | "del" | "strike" => style.strike = true,
            "code" | "kbd" | "samp" | "tt" => style.code = true,
            "pre" => (style.code, pre) = (true, true),
            "a" => style.link = attribute(source, "href").is_some(),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => (style.heading, style.bold) = (tag.as_bytes()[1] - b'0', true),
            _ => {}
        }
        for rule in attribute(source, "style").unwrap_or_default().split(';') {
            let Some((name, value)) = rule.split_once(':') else { continue };
            let value = value.trim().to_ascii_lowercase();
            match name.trim().to_ascii_lowercase().as_str() {
                "font-weight" => {
                    style.bold = value.starts_with("bold") || value.parse::<f32>().is_ok_and(|weight| weight >= 600.0)
                }
                "font-style" => style.italic = value == "italic",
                "text-decoration" | "text-decoration-line" => {
                    style.underline |= value.contains("underline");
                    style.strike |= value.contains("line-through");
                }
                "display" => hidden |= value == "none",
                "white-space" => pre = value.starts_with("pre") && value != "pre-line",
                _ => {}
            }
        }
        let next = (tag == "ol").then(|| attribute(source, "start").and_then(|n| n.parse().ok()).unwrap_or(1));
        self.open.push(Open { tag: tag.into(), style, hidden, pre, next });
    }

    fn close(&mut self, tag: &str) {
        if is_block(tag) {
            self.flush();
            self.apart |= is_apart(tag);
        } else if tag == "td" || tag == "th" {
            self.push("    ");
        }
        if let Some(i) = self.open.iter().rposition(|o| o.tag == tag) {
            self.open.truncate(i);
        }
        if tag == "li" {
            self.marker.clear();
        }
    }

    fn text(&mut self, text: &str) {
        if self.open.last().is_some_and(|o| o.hidden) {
            return;
        }
        if self.open.last().is_some_and(|o| o.pre) {
            self.push(&text.replace('\r', ""));
            return;
        }
        for (i, word) in text.split([' ', '\t', '\n', '\r', '\u{c}']).enumerate() {
            // Varios espacios seguidos valen por uno, y al comienzo de una línea no cuentan.
            if i > 0 && self.block.spans.last().is_some_and(|(text, _)| !text.ends_with([' ', '\n'])) {
                self.push(" ");
            }
            if !word.is_empty() {
                self.push(word);
            }
        }
    }

    fn push(&mut self, text: &str) {
        let style = self.open.last().map_or(Style::default(), |o| o.style);
        self.chars += text.chars().count();
        match self.block.spans.last_mut() {
            Some((last, same)) if *same == style => last.push_str(text),
            _ => self.block.spans.push((text.into(), style)),
        }
    }

    /// Termina el bloque en curso, si tiene algo.
    fn flush(&mut self) {
        let mut block = std::mem::take(&mut self.block);
        // El último salto de línea de un bloque no se ve; si no hay nada más, es una línea en blanco.
        if let Some((last, _)) = block.spans.last_mut() {
            let end = last.trim_end_matches([' ', '\n']).len();
            last.truncate(end);
        } else {
            return;
        }
        let blank = block.spans.iter().all(|(text, _)| text.trim().is_empty());
        if blank {
            block.spans = vec![(String::new(), Style::default())];
        } else {
            block.marker = std::mem::take(&mut self.marker);
        }
        block.spans.retain(|(text, _)| blank || !text.is_empty());
        block.indent = self.open.iter().filter(|o| ["ul", "ol", "blockquote"].contains(&o.tag.as_str())).count();
        block.apart = std::mem::take(&mut self.apart) && !self.blocks.is_empty();
        self.blocks.push(block);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Una línea por bloque: `**negrita**`, `_cursiva_`, `[enlace]`, sangría con `>`.
    fn outline(html: &str) -> Vec<String> {
        let span = |(text, style): &(String, Style)| match style {
            Style { heading: 1..=6, .. } => format!("# {text}"),
            Style { bold: true, .. } => format!("**{text}**"),
            Style { italic: true, .. } => format!("_{text}_"),
            Style { link: true, .. } => format!("[{text}]"),
            Style { code: true, .. } => format!("`{text}`"),
            _ => text.clone(),
        };
        let line = |b: &Block| format!("{}{}{}", ">".repeat(b.indent), b.marker, b.spans.iter().map(span).collect::<String>());
        read(html).map(|rich| rich.blocks.iter().map(line).collect()).unwrap_or_default()
    }

    #[test]
    fn reads_an_email() {
        let html = "<meta charset='utf-8'><!--StartFragment--><p>Se anexan la(s)&nbsp;<b>carta(s)\n  responsiva(s)</b> aquí.</p>\
            <ol><li>El acuse.</li><li><p>La carta &amp; más.</p></li></ol><div>Sin <i>otro</i></div><div><br></div><div>fin</div><!--EndFragment-->";
        assert_eq!(
            outline(html),
            [
                "Se anexan la(s)\u{a0}**carta(s) responsiva(s)** aquí.",
                ">1.El acuse.",
                ">2.La carta & más.",
                "Sin _otro_",
                "",
                "fin"
            ]
        );
    }

    #[test]
    fn inline_styles_win_over_tags() {
        // Google Docs envuelve todo en un <b> que no es negrita.
        let html = r#"<b style="font-weight:normal;" id="x"><span style="font-weight: 700">sí</span><span> no</span></b>"#;
        assert_eq!(outline(html), ["**sí** no"]);
        assert_eq!(outline(r#"<span style='font-style:italic'>a</span><span style="display:none">b</span>"#), ["_a_"]);
    }

    #[test]
    fn lists_headings_links_and_code() {
        let html = "<h2>Título</h2><ul><li>uno<li>dos<ul><li>tres</ul></ul><a title='a > b' href=x>ir</a><pre>a\n  b</pre>";
        assert_eq!(outline(html), ["# Título", ">•uno", ">•dos", ">>•tres", "[ir]", "`a\n  b`"]);
    }

    #[test]
    fn plain_or_broken_html_is_harmless() {
        assert!(read("<meta charset='utf-8'><span style=\"color: red; font-weight: 400\">hola</span>").is_none());
        for html in [
            "",
            "<",
            "<b",
            "<b>é",
            "</b></b>",
            "<b style='",
            "a < b & c &#xZZ; &ñañañañañañ; <b>",
            "<style>é",
            "<b =>ñ</b>",
            "<!--",
        ] {
            read(html);
        }
        assert_eq!(outline("<script>if (a<b) é</script><b>x</b>"), ["**x**"]);
        let deep = read(&"<b><div>x".repeat(50_000)).unwrap();
        assert!(deep.cut && deep.blocks.len() <= MAX_CHARS);
    }
}
