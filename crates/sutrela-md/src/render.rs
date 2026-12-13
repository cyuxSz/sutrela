//! Documento → Markdown limpio y determinista.

use crate::parse::{mark_rank, normalize};
use indexmap::IndexMap;
use sutrela_model::document::Align;
use sutrela_model::{Block, BlockKind, CalloutKind, Document, Inline, Mark, Value};

/// Markdown completo de un documento, generado desde cero.
pub fn to_markdown(doc: &Document) -> String {
    let mut out = String::new();
    if !doc.properties.is_empty() {
        out.push_str(&frontmatter(&doc.properties));
        if !doc.blocks.is_empty() {
            out.push('\n');
        }
    }
    out.push_str(&render_blocks(&doc.blocks, doc.properties.is_empty()));
    if !doc.blocks.is_empty() {
        out.push('\n');
    }
    out
}

/// Un bloque suelto (ítems ordenados empiezan en su `start` o en 1).
pub fn render_block(b: &Block) -> String {
    let m = ListState::default().next(None, b);
    render_top_at(b, m, false)
}

/// Contenido en línea como Markdown.
pub fn render_inlines(v: &[Inline]) -> String {
    inline_md(v, false)
}

/// Un bloque de primer nivel. `at_doc_start`: es lo primero del archivo (sin frontmatter), donde
/// un separador `---` se confundiría con el inicio de un frontmatter.
pub(crate) fn render_top_at(b: &Block, m: Marker, at_doc_start: bool) -> String {
    if at_doc_start && matches!(b.kind, BlockKind::Divider) {
        return "***".into();
    }
    block_lines(b, m).join("\n")
}

fn render_blocks(blocks: &[Block], at_doc_start: bool) -> String {
    let mut out = String::new();
    let mut prev: Option<&Block> = None;
    let mut list = ListState::default();
    for (i, b) in blocks.iter().enumerate() {
        if let Some(p) = prev {
            out.push_str(separator(p, b));
        }
        let m = list.next(prev, b);
        out.push_str(&render_top_at(b, m, at_doc_start && i == 0));
        prev = Some(b);
    }
    out
}

/// Número y delimitador de un ítem ordenado.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Marker {
    ordinal: u64,
    delim: char,
}

/// Numeración de ítems ordenados entre bloques hermanos. Una lista nueva justo después de otra
/// cambia de delimitador (`.` y `)`) para que no se fusionen al volver a leerla.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct ListState {
    ord: u64,
    paren: bool,
}

impl ListState {
    pub(crate) fn next(&mut self, prev: Option<&Block>, b: &Block) -> Marker {
        let prev_ord = matches!(prev.map(|p| &p.kind), Some(BlockKind::OrderedItem { .. }));
        match &b.kind {
            BlockKind::OrderedItem { start: Some(s) } => {
                self.paren = prev_ord && !self.paren;
                self.ord = *s;
            }
            BlockKind::OrderedItem { start: None } if prev_ord => self.ord += 1,
            BlockKind::OrderedItem { start: None } => {
                self.ord = 1;
                self.paren = false;
            }
            _ => *self = Self::default(),
        }
        Marker {
            ordinal: self.ord,
            delim: if self.paren { ')' } else { '.' },
        }
    }
}

fn is_item(b: &Block) -> bool {
    matches!(
        b.kind,
        BlockKind::BulletItem | BlockKind::OrderedItem { .. } | BlockKind::TaskItem { .. }
    )
}

fn family(b: &Block) -> u8 {
    match b.kind {
        BlockKind::OrderedItem { .. } => 2,
        BlockKind::BulletItem | BlockKind::TaskItem { .. } => 1,
        _ => 0,
    }
}

/// Separador entre dos bloques de primer nivel generados.
pub(crate) fn separator(prev: &Block, next: &Block) -> &'static str {
    if is_item(prev) && is_item(next) && family(prev) == family(next) {
        "\n"
    } else {
        "\n\n"
    }
}

/// Frontmatter YAML con delimitadores.
pub(crate) fn frontmatter(props: &IndexMap<String, Value>) -> String {
    let json = serde_json::Value::Object(
        props
            .iter()
            .map(|(k, v)| (k.clone(), value_to_json(v)))
            .collect(),
    );
    let mut yaml = serde_saphyr::to_string(&json).unwrap_or_default();
    if !yaml.ends_with('\n') {
        yaml.push('\n');
    }
    format!("---\n{yaml}---\n")
}

fn value_to_json(v: &Value) -> serde_json::Value {
    match v {
        Value::Null => serde_json::Value::Null,
        Value::Bool(b) => serde_json::Value::Bool(*b),
        Value::Number(n) => {
            if n.fract() == 0.0 && n.abs() < 9.0e15 {
                serde_json::Value::from(*n as i64)
            } else {
                serde_json::Number::from_f64(*n)
                    .map_or(serde_json::Value::Null, serde_json::Value::Number)
            }
        }
        Value::Text(s) => serde_json::Value::String(s.clone()),
        Value::List(l) => serde_json::Value::Array(l.iter().map(value_to_json).collect()),
        Value::Map(m) => serde_json::Value::Object(
            m.iter()
                .map(|(k, v)| (k.clone(), value_to_json(v)))
                .collect(),
        ),
    }
}

/// Líneas de un bloque (sin separador final).
fn block_lines(b: &Block, m: Marker) -> Vec<String> {
    let text = || inline_md(&b.content, false);
    match &b.kind {
        BlockKind::Paragraph => para_lines(&text()),
        BlockKind::Heading { level } => {
            let mut t = text().replace('\n', " ");
            // Un `#` final se leería como cierre del título.
            if t.ends_with('#') {
                let core = t.trim_end_matches('#').len();
                t.insert(core, '\\');
            }
            vec![
                format!("{} {}", "#".repeat((*level).clamp(1, 6) as usize), t)
                    .trim_end()
                    .to_string(),
            ]
        }
        BlockKind::BulletItem => item_lines(b, "- ".into()),
        BlockKind::TaskItem { checked } => {
            item_lines(b, if *checked { "- [x] " } else { "- [ ] " }.into())
        }
        BlockKind::OrderedItem { .. } => item_lines(b, format!("{}{} ", m.ordinal, m.delim)),
        BlockKind::Quote => quoted(container_lines(b), None),
        BlockKind::Callout { callout } => {
            let tag = match callout {
                CalloutKind::Note => "NOTE",
                CalloutKind::Tip => "TIP",
                CalloutKind::Important => "IMPORTANT",
                CalloutKind::Warning => "WARNING",
                CalloutKind::Caution => "CAUTION",
            };
            quoted(container_lines(b), Some(format!("[!{tag}]")))
        }
        BlockKind::Code { lang, code } => {
            let run = longest_run(code, '`');
            let fence = "`".repeat(run.max(2) + 1);
            let mut v = vec![format!("{fence}{}", lang.as_deref().unwrap_or(""))];
            if !code.is_empty() {
                v.extend(code.split('\n').map(str::to_string));
            }
            v.push(fence);
            v
        }
        BlockKind::Math { tex } => {
            let mut v = vec!["$$".to_string()];
            v.extend(tex.split('\n').map(str::to_string));
            v.push("$$".into());
            v
        }
        BlockKind::Divider => vec!["---".into()],
        BlockKind::Image { src, alt, title } => vec![image(alt, src, title.as_deref())],
        BlockKind::Diagram { scene } => vec![image("", scene, None)],
        BlockKind::Table { align, rows } => table_lines(align, rows),
        BlockKind::Raw { markdown } => markdown.split('\n').map(str::to_string).collect(),
    }
}

fn image(alt: &str, src: &str, title: Option<&str>) -> String {
    let t = title
        .map(|t| format!(" \"{}\"", t.replace('"', "\\\"")))
        .unwrap_or_default();
    format!("![{}]({}{t})", escape(alt, false), destination(src))
}

fn destination(url: &str) -> String {
    if url.is_empty() || url.contains([' ', '(', ')', '<', '>']) {
        format!("<{}>", url.replace('<', "\\<").replace('>', "\\>"))
    } else {
        url.to_string()
    }
}

fn longest_run(s: &str, c: char) -> usize {
    let mut best = 0;
    let mut cur = 0;
    for ch in s.chars() {
        if ch == c {
            cur += 1;
            best = best.max(cur);
        } else {
            cur = 0;
        }
    }
    best
}

fn para_lines(t: &str) -> Vec<String> {
    t.split('\n').map(str::to_string).collect()
}

/// Contenido + hijos de un contenedor, con separadores.
fn container_lines(b: &Block) -> Vec<String> {
    let mut v = Vec::new();
    if !b.content.is_empty() {
        v.extend(para_lines(&inline_md(&b.content, false)));
    }
    let mut prev: Option<&Block> = None;
    let mut list = ListState::default();
    for (i, c) in b.children.iter().enumerate() {
        let sep_blank = match prev {
            Some(p) => separator(p, c) != "\n",
            None => !(i == 0 && is_item(c) && !b.content.is_empty()) && !v.is_empty(),
        };
        if sep_blank {
            v.push(String::new());
        }
        let m = list.next(prev, c);
        v.extend(block_lines(c, m));
        prev = Some(c);
    }
    v
}

fn item_lines(b: &Block, marker: String) -> Vec<String> {
    let indent = if marker.starts_with('-') {
        2
    } else {
        marker.len()
    };
    let body = container_lines(b);
    if body.is_empty() {
        return vec![marker.trim_end().to_string()];
    }
    let pad = " ".repeat(indent);
    let mut v = Vec::with_capacity(body.len());
    for (i, l) in body.into_iter().enumerate() {
        if i == 0 {
            if b.content.is_empty() {
                v.push(marker.trim_end().to_string());
                v.push(format!("{pad}{l}"));
            } else {
                v.push(format!("{marker}{l}"));
            }
        } else if l.is_empty() {
            v.push(String::new());
        } else {
            v.push(format!("{pad}{l}"));
        }
    }
    v
}

fn quoted(body: Vec<String>, head: Option<String>) -> Vec<String> {
    let mut v = Vec::new();
    if let Some(h) = head {
        v.push(format!("> {h}"));
    }
    if body.is_empty() && v.is_empty() {
        v.push(">".into());
    }
    for l in body {
        v.push(if l.is_empty() {
            ">".into()
        } else {
            format!("> {l}")
        });
    }
    v
}

fn table_lines(align: &[Align], rows: &[Vec<Vec<Inline>>]) -> Vec<String> {
    let cols = rows
        .iter()
        .map(Vec::len)
        .max()
        .unwrap_or(0)
        .max(align.len())
        .max(1);
    let fila = |r: &[Vec<Inline>]| {
        let cells: Vec<String> = (0..cols)
            .map(|i| {
                r.get(i)
                    .map(|c| inline_md(c, true).replace('\n', " "))
                    .unwrap_or_default()
            })
            .collect();
        format!("| {} |", cells.join(" | "))
    };
    let empty = Vec::new();
    let mut v = vec![fila(rows.first().unwrap_or(&empty))];
    v.push(format!(
        "|{}|",
        (0..cols)
            .map(|i| match align.get(i).copied().unwrap_or(Align::None) {
                Align::None => " --- ",
                Align::Left => " :-- ",
                Align::Center => " :-: ",
                Align::Right => " --: ",
            })
            .collect::<Vec<_>>()
            .join("|")
    ));
    for r in rows.iter().skip(1) {
        v.push(fila(r));
    }
    v
}

// ---------- en línea ----------

fn open(m: &Mark) -> &'static str {
    match m {
        Mark::Link { .. } => "[",
        Mark::Bold => "**",
        Mark::Italic => "*",
        Mark::Strike => "~~",
    }
}

fn close(m: &Mark) -> String {
    match m {
        Mark::Link { href, title } => {
            let t = title
                .as_ref()
                .map(|t| format!(" \"{}\"", t.replace('"', "\\\"")))
                .unwrap_or_default();
            format!("]({}{t})", destination(href))
        }
        o => open(o).to_string(),
    }
}

/// Markdown en línea. Las marcas se abren y cierran por transiciones; los espacios se dejan fuera
/// de los delimitadores para que sigan siendo válidos.
fn inline_md(v: &[Inline], in_table: bool) -> String {
    let v = normalize(v.to_vec());
    let mut out = String::new();
    let mut stack: Vec<Mark> = Vec::new();
    let mut pending_ws = String::new();
    for i in &v {
        match i {
            Inline::Text { text, marks } => {
                let mut marks = marks.clone();
                marks.sort_by_key(mark_rank);
                let core_start = text.len() - text.trim_start().len();
                let core_end = text.trim_end().len();
                if core_end <= core_start {
                    // Solo espacios: no cambian el formato, salvo que salgan de un enlace.
                    while stack
                        .iter()
                        .any(|m| matches!(m, Mark::Link { .. }) && !marks.contains(m))
                    {
                        out.push_str(&close(&stack.pop().unwrap()));
                    }
                    pending_ws.push_str(text);
                    continue;
                }
                let lead = &text[..core_start];
                let core = &text[core_start..core_end];
                let trail = &text[core_end..];
                // Se mantienen abiertas las marcas que siguen activas (el prefijo de la pila que
                // está entero en `marks`) y se abren las que faltan, en orden canónico.
                let common = stack.iter().take_while(|m| marks.contains(m)).count();
                while stack.len() > common {
                    out.push_str(&close(&stack.pop().unwrap()));
                }
                out.push_str(&pending_ws);
                pending_ws.clear();
                out.push_str(lead);
                for m in marks
                    .iter()
                    .filter(|m| !stack.contains(m))
                    .cloned()
                    .collect::<Vec<_>>()
                {
                    out.push_str(open(&m));
                    stack.push(m);
                }
                out.push_str(&escape(core, in_table));
                pending_ws.push_str(trail);
            }
            other => {
                out.push_str(&pending_ws);
                pending_ws.clear();
                match other {
                    Inline::Code { code } => {
                        let run = longest_run(code, '`');
                        let ticks = "`".repeat(run + 1);
                        let pad = if code.starts_with('`')
                            || code.ends_with('`')
                            || code.starts_with(' ')
                                && code.ends_with(' ')
                                && !code.trim().is_empty()
                        {
                            " "
                        } else {
                            ""
                        };
                        out.push_str(&format!("{ticks}{pad}{code}{pad}{ticks}"));
                    }
                    Inline::Math { tex } => out.push_str(&format!("${tex}$")),
                    Inline::WikiLink { target, alias } => match alias {
                        Some(a) => out.push_str(&format!("[[{target}|{a}]]")),
                        None => out.push_str(&format!("[[{target}]]")),
                    },
                    Inline::LineBreak => out.push_str("\\\n"),
                    Inline::Raw { markdown } => out.push_str(markdown),
                    Inline::Text { .. } => unreachable!(),
                }
            }
        }
    }
    while let Some(m) = stack.pop() {
        out.push_str(&close(&m));
    }
    out.push_str(pending_ws.trim_end_matches([' ', '\t']));
    escape_line_starts(&out)
}

/// Escapa lo mínimo para que el texto no se lea como sintaxis.
fn escape(s: &str, in_table: bool) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    let chars: Vec<char> = s.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        let prev = i.checked_sub(1).map(|j| chars[j]);
        let next = chars.get(i + 1).copied();
        let need = match c {
            '\\' | '`' | '*' | '[' | ']' | '<' | '~' | '$' => true,
            '_' => {
                !(prev.is_some_and(char::is_alphanumeric)
                    && next.is_some_and(char::is_alphanumeric))
            }
            '!' => next == Some('['),
            '&' => next.is_some_and(|n| n.is_alphanumeric() || n == '#'),
            '|' => in_table,
            _ => false,
        };
        if c == '\n' && (i == 0 || i + 1 == chars.len() || prev == Some('\n') || next == Some('\n'))
        {
            // Un salto que no es un salto suave de párrafo (p. ej. venía de `&#10;`).
            out.push_str("&#10;");
            continue;
        }
        if need {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Escapa los caracteres que al inicio de una línea abrirían un bloque.
fn escape_line_starts(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    for (k, line) in s.split('\n').enumerate() {
        if k > 0 {
            out.push('\n');
        }
        let trimmed = line.trim_start_matches(' ');
        let ind = &line[..line.len() - trimmed.len()];
        // Sangría ≥ 4 sería un bloque de código: se elimina (el analizador la ignora en párrafos).
        out.push_str(if ind.len() >= 4 { "" } else { ind });
        let first = trimmed.chars().next();
        let digits = trimmed.chars().take_while(char::is_ascii_digit).count();
        let after_digits = trimmed[digits..].chars().next();
        if matches!(first, Some('#' | '>' | '-' | '+' | '=')) {
            out.push('\\');
            out.push_str(trimmed);
        } else if digits > 0 && digits < 10 && matches!(after_digits, Some('.' | ')')) {
            out.push_str(&trimmed[..digits]);
            out.push('\\');
            out.push_str(&trimmed[digits..]);
        } else {
            out.push_str(trimmed);
        }
    }
    out
}
