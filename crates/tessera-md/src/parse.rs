//! Markdown → documento, recordando el texto original de cada bloque de primer nivel.

use crate::{Original, Parsed};
use comrak::nodes::{AlertType, ListType, NodeValue, TableAlignment};
use comrak::{Arena, Options, parse_document};
use indexmap::IndexMap;
use std::collections::HashMap;
use tessera_model::document::Align;
use tessera_model::{Block, BlockKind, CalloutKind, Document, Inline, Mark, Value};

type Node<'a> = comrak::nodes::Node<'a>;

/// Opciones de comrak: CommonMark + GFM + extras de Tessera.
pub(crate) fn options() -> Options<'static> {
    let mut o = Options::default();
    let e = &mut o.extension;
    e.strikethrough = true;
    e.table = true;
    e.tasklist = true;
    e.footnotes = true;
    e.front_matter_delimiter = Some("---".into());
    e.alerts = true;
    e.math_dollars = true;
    e.math_dollars_block = true;
    e.wikilinks_title_after_pipe = true;
    o
}

/// Posiciones de inicio de cada línea, para convertir `sourcepos` (línea/columna en bytes) en
/// desplazamientos.
struct Lines<'s> {
    src: &'s str,
    starts: Vec<usize>,
}

impl<'s> Lines<'s> {
    fn new(src: &'s str) -> Self {
        let mut starts = vec![0];
        starts.extend(src.match_indices('\n').map(|(i, _)| i + 1));
        Self { src, starts }
    }

    /// Inicio de la línea `line` (1-based).
    fn line_start(&self, line: usize) -> usize {
        self.starts
            .get(line.saturating_sub(1))
            .copied()
            .unwrap_or(self.src.len())
    }

    /// Fin de la línea `line` (1-based), sin el salto de línea.
    fn line_end(&self, line: usize) -> usize {
        let next = self.starts.get(line).copied().unwrap_or(self.src.len());
        let mut end = next;
        let b = self.src.as_bytes();
        if end > 0 && end <= b.len() && end > self.line_start(line) && b[end - 1] == b'\n' {
            end -= 1;
        }
        if end > self.line_start(line) && b.get(end.wrapping_sub(1)) == Some(&b'\r') {
            end -= 1;
        }
        end.max(self.line_start(line))
    }

    /// Desplazamiento de (línea, columna) 1-based.
    fn offset(&self, line: usize, col: usize) -> usize {
        (self.line_start(line) + col.saturating_sub(1)).min(self.src.len())
    }

    /// Líneas completas de un nodo de bloque.
    fn block_range(&self, n: Node<'_>) -> (usize, usize) {
        let sp = n.data().sourcepos;
        let start = self.line_start(sp.start.line);
        let end = self.line_end(sp.end.line.max(sp.start.line));
        (start, end.max(start))
    }

    /// Texto exacto de un nodo en línea.
    fn inline_text(&self, n: Node<'_>) -> Option<&'s str> {
        let sp = n.data().sourcepos;
        if sp.start.line == 0 {
            return None;
        }
        let a = self.offset(sp.start.line, sp.start.column);
        let b = (self.offset(sp.end.line, sp.end.column) + 1).min(self.src.len());
        (a < b && self.src.is_char_boundary(a) && self.src.is_char_boundary(b))
            .then(|| &self.src[a..b])
    }
}

/// Lee Markdown y devuelve el documento junto con lo necesario para guardarlo sin pérdidas.
pub fn parse(src: &str) -> Parsed {
    let arena = Arena::new();
    let opts = options();
    let root = parse_document(&arena, src, &opts);
    let lines = Lines::new(src);

    let mut frontmatter = None;
    let mut fm_end = 0;
    // Segmentos de primer nivel: (nodo, rango, padre-lista si es ítem).
    let mut segs: Vec<(Node<'_>, (usize, usize))> = Vec::new();
    for child in root.children() {
        let value = child.data().value.clone();
        match value {
            NodeValue::FrontMatter(literal) => {
                let end = if src.starts_with(&literal) {
                    literal.len()
                } else {
                    0
                };
                fm_end = end;
                frontmatter = Some((src[..end].to_string(), parse_frontmatter(&literal)));
            }
            NodeValue::List(_) => {
                for item in child.children() {
                    segs.push((item, lines.block_range(item)));
                }
            }
            _ => segs.push((child, lines.block_range(child))),
        }
    }

    // comrak mueve las definiciones de notas al pie al final del árbol: se reordena por posición
    // en el texto para que el documento siga el orden del archivo.
    segs.sort_by_key(|s| s.1.0);
    let mut originals = Vec::with_capacity(segs.len());
    let mut index = HashMap::with_capacity(segs.len());
    let mut blocks = Vec::with_capacity(segs.len());
    let first_start = segs.first().map(|s| s.1.0.max(fm_end)).unwrap_or(src.len());
    let prefix = src[fm_end.min(first_start)..first_start].to_string();
    for (i, (node, (start, end))) in segs.iter().enumerate() {
        let start = (*start).max(fm_end);
        let next_start = segs.get(i + 1).map(|s| s.1.0).unwrap_or(src.len());
        let end = (*end).clamp(start, next_start.max(start));
        let node: Node<'_> = node;
        let block = convert_block(
            node,
            &lines,
            i == 0 || !is_same_list(segs[i - 1].0, node),
            false,
        );
        let gap = if i + 1 < segs.len() {
            src[end..next_start.max(end)].to_string()
        } else {
            String::new()
        };
        index.insert(block.id, i);
        blocks.push(block.clone());
        originals.push(Original {
            block,
            text: src[start..end].to_string(),
            gap,
        });
    }
    let suffix = segs
        .last()
        .map(|s| src[s.1.1.clamp(s.1.0.max(fm_end), src.len())..].to_string())
        .unwrap_or_default();

    let mut doc = Document::new();
    if let Some((_, props)) = &frontmatter {
        doc.properties = props.clone();
    }
    doc.blocks = blocks;
    Parsed {
        doc,
        source: src.to_string(),
        frontmatter,
        prefix: if segs.is_empty() {
            src[fm_end..].to_string()
        } else {
            prefix
        },
        originals,
        index,
        suffix,
    }
}

fn is_same_list<'a>(a: Node<'a>, b: Node<'a>) -> bool {
    match (a.parent(), b.parent()) {
        (Some(pa), Some(pb)) => {
            std::ptr::eq(pa, pb) && matches!(pa.data().value, NodeValue::List(_))
        }
        _ => false,
    }
}

/// YAML del frontmatter → propiedades. Si no es un mapa válido, devuelve vacío (el texto original
/// se conserva igualmente al guardar).
fn parse_frontmatter(literal: &str) -> IndexMap<String, Value> {
    let mut inner = Vec::new();
    let mut dentro = false;
    for l in literal.lines() {
        if l.trim_end() == "---" {
            if dentro {
                break;
            }
            dentro = true;
            continue;
        }
        if dentro {
            inner.push(l);
        }
    }
    let yaml = inner.join("\n");
    match serde_saphyr::from_str::<serde_json::Value>(&yaml) {
        Ok(serde_json::Value::Object(m)) => {
            m.into_iter().map(|(k, v)| (k, json_to_value(v))).collect()
        }
        _ => IndexMap::new(),
    }
}

pub(crate) fn json_to_value(v: serde_json::Value) -> Value {
    match v {
        serde_json::Value::Null => Value::Null,
        serde_json::Value::Bool(b) => Value::Bool(b),
        serde_json::Value::Number(n) => Value::Number(n.as_f64().unwrap_or(0.0)),
        serde_json::Value::String(s) => Value::Text(s),
        serde_json::Value::Array(a) => Value::List(a.into_iter().map(json_to_value).collect()),
        serde_json::Value::Object(m) => {
            Value::Map(m.into_iter().map(|(k, v)| (k, json_to_value(v))).collect())
        }
    }
}

/// Convierte un nodo de bloque. `first_in_list` decide si un ítem ordenado guarda su número.
fn convert_block(n: Node<'_>, lines: &Lines<'_>, first_in_list: bool, nested: bool) -> Block {
    let value = n.data().value.clone();
    match value {
        NodeValue::Paragraph => {
            let mut kids = n.children();
            if let (Some(only), None) = (kids.next(), kids.next())
                && let NodeValue::Image(link) = &only.data().value
            {
                let alt = plain(only);
                if link.url.ends_with(".tdraw") {
                    return Block::new(
                        BlockKind::Diagram {
                            scene: link.url.clone(),
                        },
                        "",
                    );
                }
                let title = (!link.title.is_empty()).then(|| link.title.clone());
                return Block::new(
                    BlockKind::Image {
                        src: link.url.clone(),
                        alt,
                        title,
                    },
                    "",
                );
            }
            with_inlines(BlockKind::Paragraph, inlines(n, lines))
        }
        NodeValue::Heading(h) => {
            // Un título es una sola línea: los saltos suaves (títulos setext) pasan a espacios.
            let content = inlines(n, lines)
                .into_iter()
                .map(|i| match i {
                    Inline::Text { text, marks } => Inline::Text {
                        text: text.replace('\n', " "),
                        marks,
                    },
                    o => o,
                })
                .collect();
            with_inlines(BlockKind::Heading { level: h.level }, normalize(content))
        }
        NodeValue::Item(_) | NodeValue::TaskItem(_) => {
            let kind = item_kind(n, first_in_list);
            container(kind, n, lines)
        }
        NodeValue::BlockQuote => container(BlockKind::Quote, n, lines),
        NodeValue::Alert(a) => {
            let callout = match a.alert_type {
                AlertType::Note => CalloutKind::Note,
                AlertType::Tip => CalloutKind::Tip,
                AlertType::Important => CalloutKind::Important,
                AlertType::Warning => CalloutKind::Warning,
                _ => CalloutKind::Caution,
            };
            if a.title.is_some() {
                return raw(n, lines, nested);
            }
            container(BlockKind::Callout { callout }, n, lines)
        }
        NodeValue::CodeBlock(cb) => {
            let lang = cb.info.split_whitespace().next().map(str::to_string);
            let mut code = cb.literal.clone();
            if code.ends_with('\n') {
                code.pop();
            }
            if cb.info.split_whitespace().count() > 1 {
                return raw(n, lines, nested);
            }
            Block::new(BlockKind::Code { lang, code }, "")
        }
        NodeValue::MathBlock(m) => {
            let mut tex = m.literal.clone();
            if tex.ends_with('\n') {
                tex.pop();
            }
            Block::new(BlockKind::Math { tex }, "")
        }
        NodeValue::ThematicBreak(_) => Block::new(BlockKind::Divider, ""),
        NodeValue::Table(t) => {
            let align = t
                .alignments
                .iter()
                .map(|a| match a {
                    TableAlignment::Left => Align::Left,
                    TableAlignment::Center => Align::Center,
                    TableAlignment::Right => Align::Right,
                    _ => Align::None,
                })
                .collect();
            let rows = n
                .children()
                .map(|row| row.children().map(|cell| inlines(cell, lines)).collect())
                .collect();
            Block::new(BlockKind::Table { align, rows }, "")
        }
        _ => raw(n, lines, nested),
    }
}

fn item_kind(n: Node<'_>, first_in_list: bool) -> BlockKind {
    let list = match &n.data().value {
        NodeValue::Item(l) => Some((l.list_type, l.start)),
        _ => n.parent().and_then(|p| match &p.data().value {
            NodeValue::List(l) => Some((l.list_type, l.start)),
            _ => None,
        }),
    };
    if let NodeValue::TaskItem(t) = &n.data().value {
        let checked = matches!(t.symbol, Some(c) if !c.is_whitespace());
        return BlockKind::TaskItem { checked };
    }
    match list {
        Some((ListType::Ordered, start)) => BlockKind::OrderedItem {
            start: (first_in_list && start != 1).then_some(start as u64),
        },
        _ => BlockKind::BulletItem,
    }
}

/// Bloque contenedor (ítem, cita, aviso): el primer párrafo es su contenido y el resto, hijos.
fn container(kind: BlockKind, n: Node<'_>, lines: &Lines<'_>) -> Block {
    let mut block = Block::new(kind, "");
    let mut kids = n.children().peekable();
    if let Some(first) = kids.peek()
        && matches!(first.data().value, NodeValue::Paragraph)
    {
        let p = convert_block(first, lines, true, true);
        if matches!(p.kind, BlockKind::Paragraph) {
            block.content = p.content;
            kids.next();
        }
    }
    for k in kids {
        match &k.data().value {
            NodeValue::List(_) => {
                let mut first = true;
                for item in k.children() {
                    block.children.push(convert_block(item, lines, first, true));
                    first = false;
                }
            }
            _ => block.children.push(convert_block(k, lines, true, true)),
        }
    }
    block
}

fn with_inlines(kind: BlockKind, content: Vec<Inline>) -> Block {
    let mut b = Block::new(kind, "");
    b.content = content;
    b
}

/// Bloque no modelado. En primer nivel, el texto original sin la sangría común; anidado (dentro de
/// una cita o un ítem), el Markdown que genera comrak para ese nodo, sin prefijos del contenedor.
fn raw(n: Node<'_>, lines: &Lines<'_>, nested: bool) -> Block {
    if nested {
        let mut md = String::new();
        if comrak::format_commonmark(n, &options(), &mut md).is_ok() {
            let markdown = md.trim_end_matches('\n').to_string();
            return Block::new(BlockKind::Raw { markdown }, "");
        }
    }
    let (a, b) = lines.block_range(n);
    let text = &lines.src[a..b];
    let indent = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start_matches(' ').len())
        .min()
        .unwrap_or(0);
    let markdown = text
        .lines()
        .map(|l| {
            if l.len() >= indent {
                &l[indent..]
            } else {
                l.trim_start()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    Block::new(BlockKind::Raw { markdown }, "")
}

fn plain(n: Node<'_>) -> String {
    let mut s = String::new();
    for d in n.descendants() {
        match &d.data().value {
            NodeValue::Text(t) => s.push_str(t),
            NodeValue::Code(c) => s.push_str(&c.literal),
            NodeValue::SoftBreak | NodeValue::LineBreak => s.push(' '),
            _ => {}
        }
    }
    s
}

/// Contenido en línea de un nodo, con marcas acumuladas.
fn inlines(n: Node<'_>, lines: &Lines<'_>) -> Vec<Inline> {
    let mut out = Vec::new();
    for c in n.children() {
        walk_inline(c, lines, &mut Vec::new(), &mut out);
    }
    normalize(out)
}

fn walk_inline(n: Node<'_>, lines: &Lines<'_>, marks: &mut Vec<Mark>, out: &mut Vec<Inline>) {
    let value = n.data().value.clone();
    let push_text = |out: &mut Vec<Inline>, t: &str, marks: &[Mark]| {
        out.push(Inline::Text {
            text: t.to_string(),
            marks: marks.to_vec(),
        })
    };
    match value {
        NodeValue::Text(t) => push_text(out, &t, marks),
        NodeValue::SoftBreak => push_text(out, "\n", marks),
        NodeValue::LineBreak => out.push(Inline::LineBreak),
        NodeValue::Code(c) => out.push(Inline::Code {
            code: c.literal.clone(),
        }),
        NodeValue::Math(m) => out.push(Inline::Math {
            tex: m.literal.clone(),
        }),
        NodeValue::WikiLink(w) => {
            let alias = plain(n);
            let alias = (!alias.is_empty() && alias != w.url).then_some(alias);
            out.push(Inline::WikiLink {
                target: w.url.clone(),
                alias,
            });
        }
        NodeValue::Emph(_) => with_mark(n, lines, marks, out, Mark::Italic),
        NodeValue::Strong(_) => with_mark(n, lines, marks, out, Mark::Bold),
        NodeValue::Strikethrough(_) => with_mark(n, lines, marks, out, Mark::Strike),
        NodeValue::Link(l) => {
            let title = (!l.title.is_empty()).then(|| l.title.clone());
            let href = l.url.clone();
            // Autoenlaces `<https://...>` y enlaces vacíos: literales.
            // Enlaces que contienen imágenes u otra sintaxis no modelada: literales completos.
            let complejo = n.descendants().skip(1).any(|d| {
                !matches!(
                    d.data().value,
                    NodeValue::Text(_)
                        | NodeValue::Emph(_)
                        | NodeValue::Strong(_)
                        | NodeValue::Strikethrough(_)
                        | NodeValue::Code(_)
                        | NodeValue::SoftBreak
                        | NodeValue::LineBreak
                )
            });
            if n.first_child().is_none()
                || complejo
                || lines.inline_text(n).is_some_and(|t| t.starts_with('<'))
            {
                out.push(raw_inline(n, lines));
                return;
            }
            with_mark(n, lines, marks, out, Mark::Link { href, title })
        }
        NodeValue::HtmlInline(h) => out.push(Inline::Raw {
            markdown: h.clone(),
        }),
        _ => out.push(raw_inline(n, lines)),
    }
}

fn raw_inline(n: Node<'_>, lines: &Lines<'_>) -> Inline {
    let markdown = lines
        .inline_text(n)
        .map(str::to_string)
        .unwrap_or_else(|| plain(n));
    Inline::Raw { markdown }
}

fn with_mark(
    n: Node<'_>,
    lines: &Lines<'_>,
    marks: &mut Vec<Mark>,
    out: &mut Vec<Inline>,
    m: Mark,
) {
    let ya = marks.contains(&m);
    if !ya {
        marks.push(m);
    }
    for c in n.children() {
        walk_inline(c, lines, marks, out);
    }
    if !ya {
        marks.pop();
    }
}

/// Orden canónico de marcas y fusión de textos contiguos con las mismas marcas.
pub(crate) fn normalize(v: Vec<Inline>) -> Vec<Inline> {
    let mut out: Vec<Inline> = Vec::with_capacity(v.len());
    for i in v {
        let i = match i {
            Inline::Text { text, mut marks } => {
                marks.sort_by_key(mark_rank);
                marks.dedup();
                Inline::Text { text, marks }
            }
            o => o,
        };
        if let (Some(Inline::Text { text: a, marks: ma }), Inline::Text { text: b, marks: mb }) =
            (out.last_mut(), &i)
            && ma == mb
        {
            a.push_str(b);
            continue;
        }
        if matches!(&i, Inline::Text { text, .. } if text.is_empty()) {
            continue;
        }
        out.push(i);
    }
    out
}

/// Link fuera, luego negrita, cursiva y tachado.
pub(crate) fn mark_rank(m: &Mark) -> u8 {
    match m {
        Mark::Link { .. } => 0,
        Mark::Bold => 1,
        Mark::Italic => 2,
        Mark::Strike => 3,
    }
}
