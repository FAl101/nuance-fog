//! Small, dependency-free HTML document pipeline for the Nuance Fog experiment.
//! This is intentionally a forgiving subset parser, not a WHATWG HTML parser.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Element {
        name: String,
        attrs: Vec<(String, String)>,
        children: Vec<Node>,
    },
    Text(String),
}

impl Node {
    fn element(name: impl Into<String>, attrs: Vec<(String, String)>) -> Self {
        Self::Element {
            name: name.into(),
            attrs,
            children: Vec::new(),
        }
    }
    fn name(&self) -> Option<&str> {
        match self {
            Self::Element { name, .. } => Some(name),
            Self::Text(_) => None,
        }
    }
    fn children_mut(&mut self) -> &mut Vec<Node> {
        match self {
            Self::Element { children, .. } => children,
            Self::Text(_) => unreachable!(),
        }
    }
}

/// Parses useful HTML into a small DOM-like tree. Handles quoted attributes,
/// comments, void elements, common implicit closes, and raw-text elements.
pub fn parse(input: &str) -> Node {
    let mut stack = vec![Node::element("document", Vec::new())];
    let mut pos = 0;
    while pos < input.len() {
        let rest = &input[pos..];
        let Some(open_rel) = rest.find('<') else {
            push_text(&mut stack, rest);
            break;
        };
        if open_rel > 0 {
            push_text(&mut stack, &rest[..open_rel]);
            pos += open_rel;
        }
        let rest = &input[pos..];
        if rest.starts_with("<!--") {
            if let Some(end) = rest.find("-->") {
                pos += end + 3;
                continue;
            }
            break;
        }
        let Some(end) = tag_end(rest) else {
            push_text(&mut stack, rest);
            break;
        };
        let raw = rest[1..end].trim();
        pos += end + 1;
        if raw.is_empty() || raw.starts_with('!') || raw.starts_with('?') {
            continue;
        }
        if let Some(closing) = raw.strip_prefix('/') {
            let name = first_name(closing);
            close_element(&mut stack, &name);
            continue;
        }
        let self_closing = raw.ends_with('/');
        let (name, attrs) = parse_start_tag(raw.trim_end_matches('/'));
        if name.is_empty() {
            continue;
        }
        // A small subset of the browser's implied end-tag behavior.
        if name == "li" {
            close_element(&mut stack, "li");
        }
        if name == "p" || is_block(&name) {
            close_element(&mut stack, "p");
        }
        if name == "tr" {
            close_element(&mut stack, "tr");
        }
        if name == "td" || name == "th" {
            close_element(&mut stack, "td");
            close_element(&mut stack, "th");
        }
        let void = is_void(&name);
        if void || self_closing {
            if let Some(parent) = stack.last_mut() {
                parent
                    .children_mut()
                    .push(Node::element(name.clone(), attrs));
            }
        } else {
            stack.push(Node::element(name.clone(), attrs));
        }

        if matches!(name.as_str(), "script" | "style" | "textarea" | "title") {
            let marker = format!("</{name}");
            if let Some(rel) = input[pos..].to_ascii_lowercase().find(&marker) {
                let raw_text = &input[pos..pos + rel];
                if !raw_text.is_empty()
                    && let Some(parent) = stack.last_mut()
                {
                    parent.children_mut().push(Node::Text(
                        if name == "textarea" || name == "title" {
                            decode_entities(raw_text)
                        } else {
                            raw_text.to_owned()
                        },
                    ));
                }
                pos += rel;
                if let Some(close_end) = input[pos..].find('>') {
                    pos += close_end + 1;
                }
                if let Some(node) = stack.pop()
                    && let Some(parent) = stack.last_mut()
                {
                    parent.children_mut().push(node);
                }
            } else {
                break;
            }
        }
    }
    while stack.len() > 1 {
        if let Some(node) = stack.pop()
            && let Some(parent) = stack.last_mut()
        {
            parent.children_mut().push(node);
        }
    }
    stack
        .pop()
        .unwrap_or_else(|| Node::element("html", Vec::new()))
}

/// Returns external stylesheet URLs in document order. URL resolution is left
/// to the network layer, which knows the page's final redirected URL.
pub fn stylesheet_urls(root: &Node) -> Vec<String> {
    fn visit(node: &Node, result: &mut Vec<String>) {
        if let Node::Element {
            name,
            attrs,
            children,
        } = node
        {
            if name == "link" {
                let rel = attrs
                    .iter()
                    .find(|(k, _)| k == "rel")
                    .map(|(_, v)| v.as_str())
                    .unwrap_or("");
                let href = attrs
                    .iter()
                    .find(|(k, _)| k == "href")
                    .map(|(_, v)| v.as_str())
                    .unwrap_or("");
                if rel
                    .split_whitespace()
                    .any(|token| token.eq_ignore_ascii_case("stylesheet"))
                    && !href.is_empty()
                    && !href.starts_with("data:")
                {
                    result.push(href.to_owned());
                }
            }
            for child in children {
                visit(child, result);
            }
        }
    }
    let mut result = Vec::new();
    visit(root, &mut result);
    result
}

/// Returns inline classic scripts in tree order. External and module scripts
/// are kept out until the loader and module graph are implemented.
pub fn inline_classic_scripts(root: &Node) -> Vec<String> {
    fn visit(node: &Node, result: &mut Vec<String>) {
        if let Node::Element {
            name,
            attrs,
            children,
        } = node
        {
            if name == "script" {
                let has_src = attrs.iter().any(|(key, _)| key == "src");
                let kind = attrs
                    .iter()
                    .find(|(key, _)| key == "type")
                    .map(|(_, value)| value.trim().to_ascii_lowercase())
                    .unwrap_or_default();
                if !has_src
                    && (kind.is_empty()
                        || kind == "text/javascript"
                        || kind == "application/javascript")
                {
                    let code = children
                        .iter()
                        .filter_map(|n| match n {
                            Node::Text(text) => Some(text.as_str()),
                            _ => None,
                        })
                        .collect::<String>();
                    if !code.trim().is_empty() {
                        result.push(code);
                    }
                }
            }
            for child in children {
                visit(child, result);
            }
        }
    }
    let mut result = Vec::new();
    visit(root, &mut result);
    result
}

pub fn external_classic_script_urls(root: &Node) -> Vec<String> {
    fn visit(node: &Node, result: &mut Vec<String>) {
        if let Node::Element {
            name,
            attrs,
            children,
        } = node
        {
            if name == "script" {
                let kind = attrs
                    .iter()
                    .find(|(key, _)| key == "type")
                    .map(|(_, value)| value.trim().to_ascii_lowercase())
                    .unwrap_or_default();
                if kind.is_empty() || kind == "text/javascript" || kind == "application/javascript"
                {
                    if let Some((_, src)) = attrs.iter().find(|(key, _)| key == "src") {
                        result.push(src.clone());
                    }
                }
            }
            for child in children {
                visit(child, result);
            }
        }
    }
    let mut result = Vec::new();
    visit(root, &mut result);
    result
}

/// Returns image URLs in document order. Includes <img> src and srcset.
pub fn image_urls(root: &Node) -> Vec<String> {
    fn visit(node: &Node, result: &mut Vec<String>) {
        if let Node::Element {
            name,
            attrs,
            children,
        } = node
        {
            if name == "img" {
                if let Some((_, src)) = attrs.iter().find(|(key, _)| key == "src") {
                    if !src.is_empty() && !src.starts_with("data:") {
                        result.push(src.clone());
                    }
                }
                if let Some((_, srcset)) = attrs.iter().find(|(key, _)| key == "srcset") {
                    for entry in srcset.split(',') {
                        let src = entry.trim().split_whitespace().next().unwrap_or("");
                        if !src.is_empty() && !src.starts_with("data:") {
                            result.push(src.to_owned());
                        }
                    }
                }
            }
            for child in children {
                visit(child, result);
            }
        }
    }
    let mut result = Vec::new();
    visit(root, &mut result);
    result
}

pub fn fill_external_script(root: &mut Node, src: &str, code: String) -> bool {
    if let Node::Element {
        name,
        attrs,
        children,
    } = root
    {
        if name == "script"
            && attrs
                .iter()
                .any(|(key, value)| key == "src" && value == src)
        {
            attrs.retain(|(key, _)| key != "src");
            *children = vec![Node::Text(code)];
            return true;
        }
        for child in children {
            if fill_external_script(child, src, code.clone()) {
                return true;
            }
        }
    }
    false
}

/// Replaces an <img> element's src with base64-encoded image data.
pub fn fill_image_data(root: &mut Node, src: &str, data: Vec<u8>) -> bool {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    let b64 = STANDARD.encode(&data);
    let mime = infer_mime_from_bytes(&data);
    let data_uri = format!("data:{mime};base64,{b64}");
    fn replace(root: &mut Node, target_src: &str, data_uri: &str) -> bool {
        if let Node::Element {
            name,
            attrs,
            children,
        } = root
        {
            if name == "img" {
                if attrs
                    .iter()
                    .any(|(key, value)| key == "src" && value == target_src)
                {
                    for (_, value) in attrs.iter_mut() {
                        if value == target_src {
                            *value = data_uri.to_owned();
                        }
                    }
                    return true;
                }
            }
            for child in children {
                if replace(child, target_src, data_uri) {
                    return true;
                }
            }
        }
        false
    }
    replace(root, src, &data_uri)
}

fn infer_mime_from_bytes(data: &[u8]) -> &'static str {
    if data.len() < 12 {
        return "image/png";
    }
    // PNG
    if data[0..8] == [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A] {
        return "image/png";
    }
    // JPEG
    if data[0..2] == [0xFF, 0xD8] {
        return "image/jpeg";
    }
    // GIF
    if data[0..6] == *b"GIF87a" || data[0..6] == *b"GIF89a" {
        return "image/gif";
    }
    // WebP
    if data[0..4] == *b"RIFF" && data[8..12] == *b"WEBP" {
        return "image/webp";
    }
    // BMP
    if data[0..2] == *b"BM" {
        return "image/bmp";
    }
    // ICO
    if data[0..4] == [0x00, 0x00, 0x01, 0x00] {
        return "image/x-icon";
    }
    "image/png"
}

/// Replaces the body's text content after the limited document scripting hook.
pub fn set_body_text(root: &mut Node, text: String) -> bool {
    if let Node::Element { name, children, .. } = root {
        if name == "body" {
            *children = vec![Node::Text(text)];
            return true;
        }
        for child in children {
            if set_body_text(child, text.clone()) {
                return true;
            }
        }
    }
    false
}

pub fn set_body_html(root: &mut Node, html: &str) -> bool {
    let fragment = parse(html);
    let replacement = match fragment {
        Node::Element { children, .. } => children,
        Node::Text(_) => unreachable!(),
    };
    fn replace(node: &mut Node, replacement: &[Node]) -> bool {
        if let Node::Element { name, children, .. } = node {
            if name == "body" {
                *children = replacement.to_vec();
                return true;
            }
            for child in children {
                if replace(child, replacement) {
                    return true;
                }
            }
        }
        false
    }
    replace(root, &replacement)
}

fn tag_end(s: &str) -> Option<usize> {
    let mut quote = None;
    for (i, ch) in s.char_indices().skip(1) {
        match (quote, ch) {
            (Some(q), c) if q == c => quote = None,
            (None, '\'' | '"') => quote = Some(ch),
            (None, '>') => return Some(i),
            _ => {}
        }
    }
    None
}
fn first_name(s: &str) -> String {
    s.split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
}
fn parse_start_tag(raw: &str) -> (String, Vec<(String, String)>) {
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let name = raw[..i].to_ascii_lowercase();
    let mut attrs = Vec::new();
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        if i == bytes.len() {
            break;
        }
        let start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && !matches!(bytes[i], b'=' | b'/')
        {
            i += 1;
        }
        if start == i {
            i += 1;
            continue;
        }
        let key = raw[start..i].to_ascii_lowercase();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let mut value = String::new();
        if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && matches!(bytes[i], b'\'' | b'"') {
                let quote = bytes[i];
                i += 1;
                let start = i;
                while i < bytes.len() && bytes[i] != quote {
                    i += 1;
                }
                value = raw[start..i].to_owned();
                if i < bytes.len() {
                    i += 1;
                }
            } else {
                let start = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                value = raw[start..i].trim_end_matches('/').to_owned();
            }
        }
        if !attrs.iter().any(|(k, _)| k == &key) {
            attrs.push((key, decode_entities(&value)));
        }
    }
    (name, attrs)
}
fn close_element(stack: &mut Vec<Node>, name: &str) {
    if name.is_empty() {
        return;
    }
    if let Some(index) = stack.iter().rposition(|node| node.name() == Some(name)) {
        while stack.len() > index {
            if let Some(node) = stack.pop()
                && let Some(parent) = stack.last_mut()
            {
                parent.children_mut().push(node);
            }
        }
    }
}
fn push_text(stack: &mut [Node], text: &str) {
    if !text.is_empty()
        && let Some(parent) = stack.last_mut()
    {
        parent
            .children_mut()
            .push(Node::Text(decode_entities(text)));
    }
}
fn is_void(s: &str) -> bool {
    matches!(
        s,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}
fn is_block(s: &str) -> bool {
    matches!(
        s,
        "address"
            | "article"
            | "aside"
            | "blockquote"
            | "div"
            | "dl"
            | "fieldset"
            | "footer"
            | "form"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "header"
            | "hr"
            | "main"
            | "nav"
            | "ol"
            | "p"
            | "pre"
            | "section"
            | "table"
            | "ul"
    )
}

fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';').filter(|&n| n <= 16) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let entity = &rest[1..end];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" | "#39" => Some('\''),
            "nbsp" => Some(' '),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                u32::from_str_radix(&entity[2..], 16)
                    .ok()
                    .and_then(char::from_u32)
            }
            _ if entity.starts_with('#') => {
                entity[1..].parse::<u32>().ok().and_then(char::from_u32)
            }
            _ => None,
        };
        if let Some(ch) = decoded {
            out.push(ch);
        } else {
            out.push_str(&rest[..=end]);
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

/// Emits a readable, line-oriented text view; useful as the first layout backend.
pub fn render_text(root: &Node, width: usize) -> String {
    render_text_with_css(root, width)
}

#[derive(Clone)]
struct CssRule {
    selector: String,
    declarations: Vec<(String, String)>,
    order: usize,
}

/// Applies a deliberately small CSS subset: tag, `.class`, `#id`, tag.class,
/// `display`, and `visibility`. Inline declarations take precedence.
pub fn render_text_with_css(root: &Node, width: usize) -> String {
    let mut rules = Vec::new();
    collect_styles(root, &mut rules);
    let mut out = String::new();
    render_node(root, &mut out, &rules);
    let lines = wrap(&out, width.max(12));
    lines.trim().to_owned()
}

/// Runs the block-flow and SVG paint passes for the supported HTML/CSS subset.
pub fn render_svg(root: &Node, width: usize) -> String {
    let width = width.clamp(160, 4096);
    let mut rules = Vec::new();
    collect_styles(root, &mut rules);
    let mut painter = SvgPainter {
        body: String::new(),
        y: 16,
        viewport_width: width,
        rules: &rules,
    };
    painter.paint_children(root);
    let height = painter.y.saturating_add(16).clamp(64, 16384);
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\"><rect width=\"100%\" height=\"100%\" fill=\"#fff\"/>{}</svg>",
        painter.body
    )
}

struct SvgPainter<'a> {
    body: String,
    y: usize,
    viewport_width: usize,
    rules: &'a [CssRule],
}
impl SvgPainter<'_> {
    fn paint_children(&mut self, node: &Node) {
        let Node::Element { children, .. } = node else {
            return;
        };
        let mut inline = String::new();
        for child in children {
            if let Node::Element { name, attrs, .. } = child {
                if self.is_hidden(name, attrs) {
                    continue;
                }
                if self.is_block(name, attrs) {
                    self.paint_text(&inline, "#202124", 16, None, 0, 0);
                    inline.clear();
                    self.paint_block(child);
                    continue;
                }
            }
            inline.push_str(&inline_text(child, self.rules));
        }
        self.paint_text(&inline, "#202124", 16, None, 0, 0);
    }
    fn paint_block(&mut self, node: &Node) {
        let Node::Element {
            name,
            attrs,
            children,
        } = node
        else {
            return;
        };
        let font_size = css_px(style_value(name, attrs, self.rules, "font-size").as_deref())
            .unwrap_or_else(|| match name.as_str() {
                "h1" => 32,
                "h2" => 26,
                "h3" => 22,
                "h4" => 19,
                "h5" => 17,
                "h6" => 16,
                _ => 16,
            });
        let margin = css_px(style_value(name, attrs, self.rules, "margin").as_deref())
            .unwrap_or(12)
            .min(128);
        let padding = css_px(style_value(name, attrs, self.rules, "padding").as_deref())
            .unwrap_or(0)
            .min(128);
        let color =
            style_value(name, attrs, self.rules, "color").unwrap_or_else(|| "#202124".into());
        let background = style_value(name, attrs, self.rules, "background-color")
            .or_else(|| style_value(name, attrs, self.rules, "background"))
            .filter(|v| is_safe_color(v));
        self.y = self.y.saturating_add(margin);
        let mut inline = String::new();
        for child in children {
            if let Node::Element { name, attrs, .. } = child {
                if !self.is_hidden(name, attrs) && self.is_block(name, attrs) {
                    self.paint_text(
                        &inline,
                        &color,
                        font_size,
                        background.as_deref(),
                        0,
                        padding,
                    );
                    inline.clear();
                    self.paint_block(child);
                    continue;
                }
            }
            inline.push_str(&inline_text(child, self.rules));
        }
        self.paint_text(
            &inline,
            &color,
            font_size,
            background.as_deref(),
            0,
            padding,
        );
        self.y = self.y.saturating_add(margin);
    }
    fn is_hidden(&self, name: &str, attrs: &[(String, String)]) -> bool {
        style_value(name, attrs, self.rules, "display").as_deref() == Some("none")
            || style_value(name, attrs, self.rules, "visibility").as_deref() == Some("hidden")
    }
    fn is_block(&self, name: &str, attrs: &[(String, String)]) -> bool {
        element_is_block(name, attrs, self.rules)
    }
    fn paint_text(
        &mut self,
        text: &str,
        color: &str,
        font_size: usize,
        background: Option<&str>,
        margin: usize,
        padding: usize,
    ) {
        let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if normalized.is_empty() {
            return;
        }
        let width = self.viewport_width.saturating_sub(32 + padding * 2);
        let lines = wrap(
            &normalized,
            (width / ((font_size * 56 / 100).max(1))).max(1),
        );
        let lh = (font_size * 3 / 2).max(20);
        let top = self.y + margin;
        let height = lines.lines().count() * lh + padding * 2;
        if let Some(bg) = background {
            self.body.push_str(&format!(
                "<rect x=\"16\" y=\"{top}\" width=\"{}\" height=\"{height}\" fill=\"{}\"/>",
                self.viewport_width.saturating_sub(32),
                escape_xml(bg)
            ));
        }
        for (i, line) in lines.lines().enumerate() {
            self.body.push_str(&format!("<text x=\"{}\" y=\"{}\" fill=\"{}\" font-family=\"Arial, sans-serif\" font-size=\"{font_size}\">{}</text>", 16 + padding, top + padding + font_size + i * lh, escape_xml(color), escape_xml(line)));
        }
        self.y = top + height + margin;
    }
}
fn inline_text(node: &Node, rules: &[CssRule]) -> String {
    match node {
        Node::Text(text) => text.clone(),
        Node::Element {
            name,
            attrs,
            children,
        } => {
            if matches!(
                name.as_str(),
                "head" | "script" | "style" | "noscript" | "template"
            ) || style_value(name, attrs, rules, "display").as_deref() == Some("none")
            {
                return String::new();
            }
            if name == "img" {
                return attrs
                    .iter()
                    .find(|(k, _)| k == "alt")
                    .map(|(_, v)| v.clone())
                    .unwrap_or_default();
            }
            children
                .iter()
                .map(|n| inline_text(n, rules))
                .collect::<Vec<_>>()
                .join(" ")
        }
    }
}
fn element_is_block(name: &str, attrs: &[(String, String)], rules: &[CssRule]) -> bool {
    match style_value(name, attrs, rules, "display").as_deref() {
        Some("block" | "flex" | "grid" | "table") => true,
        Some("inline" | "inline-block" | "contents" | "none") => false,
        _ => is_block(name) || name == "li" || name == "br",
    }
}
fn css_px(value: Option<&str>) -> Option<usize> {
    let value = value?.trim();
    let digits: String = value.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}
fn is_safe_color(value: &str) -> bool {
    value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '#' | '(' | ')' | ',' | '%' | ' ' | '.'))
}

fn escape_xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
fn collect_styles(node: &Node, rules: &mut Vec<CssRule>) {
    if let Node::Element { name, children, .. } = node {
        if name == "style" {
            let mut css = String::new();
            for child in children {
                if let Node::Text(text) = child {
                    css.push_str(text);
                }
            }
            for (order, rule) in css.split('}').enumerate() {
                let Some((selectors, declarations)) = rule.split_once('{') else {
                    continue;
                };
                let declarations: Vec<_> = declarations
                    .split(';')
                    .filter_map(|pair| {
                        let (key, value) = pair.split_once(':')?;
                        Some((
                            key.trim().to_ascii_lowercase(),
                            value.trim().to_ascii_lowercase(),
                        ))
                    })
                    .collect();
                for selector in selectors
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && !s.contains([' ', ':', '[', '>']))
                {
                    rules.push(CssRule {
                        selector: selector.to_owned(),
                        declarations: declarations.clone(),
                        order: rules.len() + order,
                    });
                }
            }
        }
        for child in children {
            collect_styles(child, rules);
        }
    }
}
fn style_value(
    name: &str,
    attrs: &[(String, String)],
    rules: &[CssRule],
    property: &str,
) -> Option<String> {
    let mut result: Option<((u8, u8, usize), String)> = None;
    for rule in rules {
        if selector_matches(&rule.selector, name, attrs) {
            if let Some((_, value)) = rule.declarations.iter().find(|(key, _)| key == property) {
                let rank = (0, selector_specificity(&rule.selector), rule.order);
                if result.as_ref().is_none_or(|(old, _)| rank >= *old) {
                    result = Some((rank, value.clone()));
                }
            }
        }
    }
    for (_, value) in attrs.iter().filter(|(k, _)| k == "style") {
        for declaration in value.split(';') {
            if let Some((k, v)) = declaration.split_once(':') {
                if k.trim().eq_ignore_ascii_case(property) {
                    result = Some(((1, 0, usize::MAX), v.trim().to_ascii_lowercase()));
                }
            }
        }
    }
    result.map(|(_, value)| value)
}
fn selector_specificity(selector: &str) -> u8 {
    (selector.matches('#').count().min(10) as u8) * 100
        + (selector.matches('.').count().min(10) as u8) * 10
        + u8::from(!selector.starts_with(['.', '#']))
}
fn selector_matches(selector: &str, name: &str, attrs: &[(String, String)]) -> bool {
    if selector == name {
        return true;
    }
    if let Some(id) = selector.strip_prefix('#') {
        return attrs.iter().any(|(k, v)| k == "id" && v == id);
    }
    if let Some(class) = selector.strip_prefix('.') {
        return attrs
            .iter()
            .any(|(k, v)| k == "class" && v.split_whitespace().any(|c| c == class));
    }
    if let Some((tag, class)) = selector.split_once('.') {
        return tag == name
            && attrs
                .iter()
                .any(|(k, v)| k == "class" && v.split_whitespace().any(|c| c == class));
    }
    false
}
fn render_node(node: &Node, out: &mut String, rules: &[CssRule]) {
    match node {
        Node::Text(text) => append_inline(out, text),
        Node::Element {
            name,
            attrs,
            children,
        } => {
            if matches!(
                name.as_str(),
                "head" | "script" | "style" | "noscript" | "template"
            ) {
                return;
            }
            if style_value(name, attrs, rules, "display").as_deref() == Some("none")
                || style_value(name, attrs, rules, "visibility").as_deref() == Some("hidden")
            {
                return;
            }
            let block = match style_value(name, attrs, rules, "display").as_deref() {
                Some("block" | "flex" | "grid" | "table") => true,
                Some("inline" | "inline-block" | "contents") => false,
                _ => is_block(name) || name == "li" || name == "br",
            };
            if block {
                ensure_blank_line(out);
            }
            if name.starts_with('h') && name.len() == 2 && name.as_bytes()[1].is_ascii_digit() {
                let level = (name.as_bytes()[1] - b'0') as usize;
                out.push_str(&"#".repeat(7 - level));
                out.push(' ');
            }
            if name == "li" {
                out.push_str("• ");
            }
            if name == "img" {
                if let Some((_, alt)) = attrs.iter().find(|(k, _)| k == "alt") {
                    append_inline(out, alt);
                }
            } else {
                for child in children {
                    render_node(child, out, rules);
                }
            }
            if name == "a" {
                if let Some((_, href)) = attrs.iter().find(|(k, _)| k == "href") {
                    if !href.is_empty() {
                        out.push_str(" <");
                        out.push_str(href);
                        out.push('>');
                    }
                }
            }
            if block {
                trim_spaces(out);
                if !out.ends_with('\n') {
                    out.push('\n');
                }
            }
        }
    }
}
fn append_inline(out: &mut String, s: &str) {
    let normalized = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.is_empty() {
        return;
    }
    if !out.is_empty() && !out.ends_with([' ', '\n']) {
        out.push(' ');
    }
    out.push_str(&normalized);
}
fn ensure_blank_line(out: &mut String) {
    trim_spaces(out);
    if !out.is_empty() && !out.ends_with("\n\n") {
        if out.ends_with('\n') {
            out.push('\n');
        } else {
            out.push_str("\n\n");
        }
    }
}
fn trim_spaces(out: &mut String) {
    while out.ends_with(' ') {
        out.pop();
    }
}
/// Text wrapping utilities.
pub mod text_wrap {
    /// Wrap a string to the given width, returning a single string with newlines.
    pub fn wrap(s: &str, width: usize) -> String {
        let mut result = String::new();
        for paragraph in s.split('\n') {
            if paragraph.is_empty() {
                result.push('\n');
                continue;
            }
            let mut col = 0;
            for word in paragraph.split_whitespace() {
                let len = word.chars().count();
                if col > 0 && col + 1 + len > width {
                    result.push('\n');
                    col = 0;
                }
                if col > 0 {
                    result.push(' ');
                    col += 1;
                }
                result.push_str(word);
                col += len;
            }
            result.push('\n');
        }
        result
    }

    /// Wrap a string to the given width, returning a vector of lines.
    /// Long words are hard-wrapped if they exceed the column width.
    pub fn wrap_lines(text: &str, columns: usize) -> Vec<String> {
        let mut output = Vec::new();
        for paragraph in text.lines() {
            if paragraph.is_empty() {
                output.push(String::new());
                continue;
            }
            let mut line = String::new();
            for word in paragraph.split_whitespace() {
                if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > columns {
                    output.push(std::mem::take(&mut line));
                }
                if !line.is_empty() {
                    line.push(' ');
                }
                line.push_str(word);
                while line.chars().count() > columns {
                    let tail = line.chars().skip(columns).collect::<String>();
                    line = line.chars().take(columns).collect();
                    output.push(std::mem::take(&mut line));
                    line = tail;
                }
            }
            output.push(line);
        }
        output
    }
}

// Re-export the old function for backwards compatibility
fn wrap(s: &str, width: usize) -> String {
    text_wrap::wrap(s, width)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comments_and_quoted_gt_do_not_break_tokens() {
        let dom = parse("<p title=\"a > b\">one<!-- ignore -->two</p>");
        assert_eq!(render_text(&dom, 80), "one two");
    }

    #[test]
    fn finds_stylesheet_links_case_insensitively() {
        let dom =
            parse("<link REL='alternate stylesheet' href='/a.css'><link rel='icon' href='/i.ico'>");
        assert_eq!(stylesheet_urls(&dom), vec!["/a.css"]);
    }

    #[test]
    fn inline_script_collection_skips_modules_and_external_scripts() {
        let dom = parse(
            "<script>one()</script><script src='/a.js'></script><script type='module'>two()</script><script type='text/javascript'>three()</script>",
        );
        assert_eq!(inline_classic_scripts(&dom), vec!["one()", "three()"]);
    }

    #[test]
    fn external_script_filling_preserves_tree_position() {
        let mut dom = parse("<body><script src='/a.js'></script><script>after()</script></body>");
        assert_eq!(external_classic_script_urls(&dom), vec!["/a.js"]);
        assert!(fill_external_script(&mut dom, "/a.js", "before()".into()));
        assert_eq!(inline_classic_scripts(&dom), vec!["before()", "after()"]);
    }
    #[test]
    fn raw_script_text_is_not_visible() {
        let dom = parse("<p>before</p><script>if (a < b) x()</script><p>after</p>");
        assert_eq!(render_text(&dom, 80), "before\n\nafter");
    }
    #[test]
    fn links_entities_and_wrapping_work() {
        let dom = parse("<h1>A &amp; B</h1><a href='/x'>Read</a>");
        assert_eq!(render_text(&dom, 12), "###### A & B\nRead </x>");
    }

    #[test]
    fn css_hides_content_and_changes_display_flow() {
        let dom = parse(
            "<style>.gone { display:none } span { display:block }</style><p>one <span>two</span><b class='gone'>secret</b></p>",
        );
        assert_eq!(render_text(&dom, 80), "one\n\ntwo");
    }

    #[test]
    fn css_cascade_prefers_id_over_later_class_rule() {
        let dom = parse(
            "<style>#keep { display:inline } .item { display:none }</style><span id='keep' class='item'>shown</span>",
        );
        assert_eq!(render_text(&dom, 80), "shown");
    }

    #[test]
    fn svg_painter_escapes_text_and_respects_viewport_width() {
        let dom = parse("<p>left &lt; right</p>");
        let svg = render_svg(&dom, 640);
        assert!(svg.contains("width=\"640\""));
        assert!(svg.contains("left &lt; right"));
    }

    #[test]
    fn svg_painter_uses_basic_css_box_and_color_properties() {
        let dom = parse(
            "<style>p { color:#123456; background-color:#eee; padding:4px }</style><p>painted</p>",
        );
        let svg = render_svg(&dom, 640);
        assert!(svg.contains("fill=\"#eee\""));
        assert!(svg.contains("fill=\"#123456\""));
    }

    #[test]
    fn svg_painter_preserves_nested_block_order() {
        let dom = parse("<div>outer<section>inner</section>tail</div>");
        let svg = render_svg(&dom, 640);
        let outer = svg.find("outer").unwrap();
        let inner = svg.find("inner").unwrap();
        let tail = svg.find("tail").unwrap();
        assert!(outer < inner && inner < tail);
    }
}
