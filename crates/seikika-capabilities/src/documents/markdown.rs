//! Markdown as a tree of typed nodes. The browser builds elements from the node types it knows
//! and puts every string in a text node, so nothing an author writes is ever parsed as HTML.
//!
//! Beside CommonMark it reads what MkDocs pages use: tables, footnotes, task lists, heading
//! anchors, admonitions (`!!! note`), collapsible blocks (`???`) and content tabs (`===`).

use super::is_web;
use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use serde_json::{Map, Value, json};
use std::collections::HashMap;

/// Containers nested deeper than this are flattened into the one that reached it, so a hostile
/// page cannot exhaust the stack of whatever walks the tree.
const MAX_DEPTH: usize = 48;

/// Brackets the number of a block this module rewrote as a quote. Private-use characters in the
/// page itself are removed first, so an author cannot write one.
const MARK: char = '\u{E000}';

/// How many values of front matter show, and how much of each.
const MAX_PROPERTIES: usize = 20;
const MAX_VALUE: usize = 300;
/// How far into a page its status and date are looked for.
const MAX_LINES: usize = 60;
/// The words a decision's status starts with (MADR, Nygard and what teams add to them).
const STATUSES: [&str; 9] = [
    "accepted",
    "approved",
    "deprecated",
    "draft",
    "obsolete",
    "proposed",
    "rejected",
    "replaced",
    "superseded",
];

/// Where a relative link or image in a page leads.
pub(super) enum Target {
    /// Another page of the same entity.
    Page(String),
    /// An image, as a `data:` address.
    Image(String),
}

/// Resolves a relative address, without its fragment, to something this reader may open.
pub(super) type Resolve<'a> = dyn Fn(&str) -> Option<Target> + 'a;

/// A parsed page.
pub(super) struct Page {
    pub(super) body: Vec<Value>,
    pub(super) sections: Vec<Section>,
    /// What its front matter says, as `{name, value}` with nodes for the value.
    pub(super) properties: Vec<Value>,
}

/// The text under one heading. The first has no heading when the page opens with text.
#[derive(Default)]
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(super) struct Section {
    pub(super) level: u8,
    pub(super) id: String,
    pub(super) title: String,
    pub(super) text: String,
}

/// What a page says about itself, for the list of an entity's pages.
#[derive(Debug, Default)]
pub(super) struct About {
    /// Its front matter's title, else its first top-level heading.
    pub(super) title: Option<String>,
    /// Whether a decision holds, such as `accepted` or `superseded by ADR-0002`.
    pub(super) status: Option<String>,
    pub(super) date: Option<String>,
}

pub(super) fn about(text: &str) -> About {
    let (front, body) = front_matter(text);
    let front = front.map(simple_values).unwrap_or_default();
    let given = |name: &str| {
        let mut values = front.iter();
        let (_, value) = values.find(|(key, _)| key.eq_ignore_ascii_case(name))?;
        Some(value.as_str()).filter(|v| !v.is_empty())
    };
    let shown = |name: &str| given(name).map(|value| cut(&plain_text(value)));
    About {
        title: given("title").map(str::to_owned).or_else(|| {
            let sections = outline(body);
            sections.into_iter().find(|s| s.level == 1).map(|s| s.title)
        }),
        status: shown("status").or_else(|| written(body, "status")),
        date: shown("date").or_else(|| written(body, "date")),
    }
}

/// Front matter's simple values as a page shows them, each a list of nodes: a value can link to
/// another page. Left out are the title, which stands above the page, and what tells a site
/// generator how to draw it.
fn properties(front: &str, resolve: &Resolve<'_>) -> Vec<Value> {
    let shown = simple_values(front).into_iter().filter(|(name, value)| {
        !value.trim().is_empty() && !matches!(name.as_str(), "title" | "hide" | "template" | "icon")
    });
    shown
        .take(MAX_PROPERTIES)
        .map(
            |(name, value)| json!({"name": cut(&name), "value": parse(&cut(&value), resolve).body}),
        )
        .collect()
}

/// The strings, numbers and lists of them in front matter, in its order. A page whose front matter
/// cannot be read shows without it.
fn simple_values(front: &str) -> Vec<(String, String)> {
    use serde_norway::Value::{Bool, Mapping, Number, Sequence, String as Text};
    fn one(value: &serde_norway::Value) -> Option<String> {
        match value {
            Text(text) => Some(text.clone()),
            Number(number) => Some(number.to_string()),
            Bool(flag) => Some(flag.to_string()),
            _ => None,
        }
    }
    let Ok(Mapping(front)) = serde_norway::from_str(front) else {
        return Vec::new();
    };
    let value = |value: &serde_norway::Value| match value {
        Sequence(list) => {
            let list: Option<Vec<String>> = list.iter().map(one).collect();
            Some(list?.join(", "))
        }
        other => one(other),
    };
    let given = front.iter();
    given
        .filter_map(|(name, held)| Some((name.as_str()?.to_owned(), value(held)?)))
        .collect()
}

/// A decision's status or date where it has no front matter: a line `* Status: accepted` before the
/// second heading, as MADR 2 has it, or the first line under a heading `Status`. A status counts
/// only when it starts with a word that decisions use, because other pages have such a line too.
fn written(body: &str, name: &str) -> Option<String> {
    let bare = |line: &str| {
        line.trim_matches(['*', '-', '_', ' ', '\t', '\r'])
            .to_owned()
    };
    let mut headings = 0;
    let mut under = false;
    for line in body.lines().take(MAX_LINES) {
        if let Some(heading) = line.strip_prefix('#') {
            headings += 1;
            under = headings > 1 && heading.trim_matches(['#', ' ']).eq_ignore_ascii_case(name);
            continue;
        }
        let line = bare(line);
        let value = match line.split_once(':') {
            _ if under && !line.is_empty() => line,
            Some((key, value)) if headings < 2 && bare(key).eq_ignore_ascii_case(name) => {
                bare(value)
            }
            _ => continue,
        };
        let value = plain_text(&value);
        let known = if name == "date" {
            let day = value.get(..10).unwrap_or_default();
            day.len() == 10 && day.split('-').map(str::len).eq([4, 2, 2])
        } else {
            let word = value.split_whitespace().next().unwrap_or_default();
            let word = word.trim_end_matches([',', '.', ';']).to_lowercase();
            STATUSES.contains(&word.as_str())
        };
        return known.then(|| cut(&value));
    }
    None
}

/// The first characters of a value that is shown beside a page.
fn cut(text: &str) -> String {
    text.chars().take(MAX_VALUE).collect()
}

/// YAML between `---` lines at the very start, and the rest.
fn front_matter(text: &str) -> (Option<&str>, &str) {
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let Some(rest) = text
        .strip_prefix("---\n")
        .or_else(|| text.strip_prefix("---\r\n"))
    else {
        return (None, text);
    };
    let mut at = 0;
    for line in rest.split_inclusive('\n') {
        if matches!(line.trim_end(), "---" | "...") {
            return (Some(&rest[..at]), &rest[at + line.len()..]);
        }
        at += line.len();
    }
    (None, text)
}

/// Read a page.
pub(super) fn page(text: &str, resolve: &Resolve<'_>) -> Page {
    let (front, body) = front_matter(text);
    let mut page = parse(body, resolve);
    page.properties = front.map_or_else(Vec::new, |front| properties(front, resolve));
    page
}

fn parse(text: &str, resolve: &Resolve<'_>) -> Page {
    let (source, blocks) = rewrite_blocks(&text.replace(MARK, ""));
    read(&source, blocks, Some(resolve))
}

/// The sections of a page alone. Its nodes would take hundreds of times the space of its text.
pub(super) fn sections(text: &str) -> Vec<Section> {
    outline(front_matter(text).1)
}

fn outline(text: &str) -> Vec<Section> {
    let (source, blocks) = rewrite_blocks(&text.replace(MARK, ""));
    read(&source, blocks, None).sections
}

/// Read a page whose MkDocs blocks are rewritten as `blocks`. Without `resolve` it gets no body.
fn read(source: &str, blocks: Vec<Block>, resolve: Option<&Resolve<'_>>) -> Page {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_HEADING_ATTRIBUTES
        | Options::ENABLE_GFM;
    let mut builder = Builder {
        resolve: resolve.unwrap_or(&|_| None),
        whole: resolve.is_some(),
        blocks,
        stack: vec![Node::default()],
        sections: vec![Section::default()],
        ids: HashMap::new(),
        skipped: 0,
        hidden_html: None,
        html: String::new(),
    };
    for event in Parser::new_ext(source, options) {
        builder.event(event);
    }
    builder.finish()
}

/// A block MkDocs extensions add, found by its opening line.
struct Block {
    kind: String,
    title: Option<String>,
    /// `false` for a `???` block, which starts closed.
    open: Option<bool>,
}

/// `!!! kind "Title"`, `??? kind`, `???+ kind` or `=== "Tab"`.
fn opening(line: &str) -> Option<Block> {
    let quoted = |s: &str| -> Option<String> {
        let s = s.trim();
        let inner = s.strip_prefix('"')?.strip_suffix('"')?;
        Some(inner.to_owned())
    };
    if let Some(rest) = line.strip_prefix("=== ") {
        let title = quoted(rest.trim_start_matches(['!', '+']))?;
        return Some(Block {
            kind: "tab".into(),
            title: Some(title),
            open: None,
        });
    }
    let (open, rest) = if let Some(rest) = line.strip_prefix("!!! ") {
        (None, rest)
    } else if let Some(rest) = line.strip_prefix("???+ ") {
        (Some(true), rest)
    } else {
        (Some(false), line.strip_prefix("??? ")?)
    };
    let (kinds, title) = match rest.find('"') {
        Some(at) => (&rest[..at], Some(quoted(&rest[at..])?)),
        None => (rest, None),
    };
    let kind = kinds.split_whitespace().next().unwrap_or("note");
    kind.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        .then(|| Block {
            kind: kind.to_ascii_lowercase(),
            title,
            open,
        })
}

/// Rewrite each such block, whose content is indented by four spaces, as a block quote that
/// opens with its number, so one CommonMark parse reads the whole page: links defined at the end
/// work inside blocks, and blocks nest.
///
/// The result is at most a few times as long as `text`. A line with content is indented at least as
/// far as the blocks around it, but a blank one is not, so `spare` limits what blank lines may add.
fn rewrite_blocks(text: &str) -> (String, Vec<Block>) {
    let mut out = String::with_capacity(text.len());
    let mut spare = 2 * text.len();
    let mut blocks = Vec::new();
    // The indentation each open block's content has in the source, outermost first.
    let mut open: Vec<usize> = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    for line in text.lines() {
        let blank = line.trim().is_empty();
        let indent = line.len() - line.trim_start_matches(' ').len();
        if !blank {
            let before = open.len();
            open.retain(|content| indent >= *content);
            if open.len() < before {
                fence = None;
                quote(&mut out, &open, "");
            }
        }
        if blank {
            let before = out.len();
            if spare > 0 {
                quote(&mut out, &open, "");
            } else {
                out.push('\n');
            }
            spare = spare.saturating_sub(out.len() - before);
            continue;
        }
        let taken = open.last().copied().unwrap_or(0).min(indent);
        let rest = &line[taken..];
        let body = rest.trim_start_matches(' ');
        if let Some((mark, length)) = fence {
            let run = body.chars().take_while(|c| *c == mark).count();
            if run >= length && body[run..].trim().is_empty() {
                fence = None;
            }
        } else if let Some(mark) = body.chars().next().filter(|c| matches!(c, '`' | '~')) {
            let run = body.chars().take_while(|c| *c == mark).count();
            if run >= 3 && !(mark == '`' && body[run..].contains('`')) {
                fence = Some((mark, run));
            }
        } else if open.len() < MAX_DEPTH
            && let Some(block) = opening(body.trim_end())
        {
            quote(&mut out, &open, "");
            open.push(indent + 4);
            quote(&mut out, &open, &format!("{MARK}{}{MARK}", blocks.len()));
            quote(&mut out, &open, "");
            blocks.push(block);
            continue;
        }
        quote(&mut out, &open, rest);
    }
    (out, blocks)
}

/// Write one line inside the open blocks. A block inside a list item keeps the item's indentation.
fn quote(out: &mut String, open: &[usize], line: &str) {
    let mut from = 0;
    for content in open {
        out.extend(std::iter::repeat_n(' ', (content - 4).saturating_sub(from)));
        out.push_str("> ");
        from = *content;
    }
    out.push_str(line);
    out.push('\n');
}

/// An element being built: its type and properties, and what it holds so far.
#[derive(Default)]
struct Node {
    kind: &'static str,
    props: Map<String, Value>,
    children: Vec<Value>,
}

impl Node {
    fn new(kind: &'static str) -> Self {
        Node {
            kind,
            ..Node::default()
        }
    }

    fn with(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.props.insert(key.into(), value.into());
        self
    }

    fn build(self) -> Value {
        let mut node = self.props;
        node.insert("type".into(), self.kind.into());
        node.insert("children".into(), Value::Array(self.children));
        Value::Object(node)
    }
}

struct Builder<'a> {
    resolve: &'a Resolve<'a>,
    /// Whether the nodes are kept, and not only the sections.
    whole: bool,
    blocks: Vec<Block>,
    stack: Vec<Node>,
    sections: Vec<Section>,
    ids: HashMap<String, usize>,
    /// Containers open below the depth limit, whose ends are to be ignored.
    skipped: usize,
    /// Inside a `<script>` or `<style>` element: its name.
    hidden_html: Option<&'static str>,
    /// Lines of the HTML block being read. A tag may span several.
    html: String,
}

impl Builder<'_> {
    fn top(&mut self) -> &mut Node {
        self.stack.last_mut().expect("the root is never closed")
    }

    /// Whether nodes are needed here. A heading makes its title from them.
    fn keeps(&self) -> bool {
        self.whole || self.stack.iter().any(|node| node.kind == "heading")
    }

    fn push(&mut self, node: Value) {
        if self.keeps() {
            self.top().children.push(node);
        }
    }

    fn event(&mut self, event: Event<'_>) {
        if let Event::Html(line) = &event {
            self.html.push_str(line);
            return;
        }
        if !self.html.is_empty() {
            let html = std::mem::take(&mut self.html);
            let text = self.html_text(&html);
            self.text(&text);
        }
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => self.text(&text),
            Event::Code(text) => {
                self.index(&text);
                let node = Node::new("code").with("text", &*text).build();
                self.push(node);
            }
            Event::SoftBreak => self.text("\n"),
            Event::HardBreak => {
                self.index("\n");
                self.push(json!({"type": "break"}));
            }
            Event::Rule => self.push(json!({"type": "rule"})),
            Event::TaskListMarker(done) => {
                self.push(json!({"type": "task", "done": done}));
            }
            Event::FootnoteReference(name) => {
                let node = json!({"type": "footnoteRef", "name": &*name});
                self.push(node);
            }
            // Block HTML was gathered above.
            Event::Html(html) | Event::InlineHtml(html) => {
                let text = self.html_text(&html);
                self.text(&text);
            }
            Event::InlineMath(text) | Event::DisplayMath(text) => self.text(&text),
        }
    }

    fn text(&mut self, text: &str) {
        if text.is_empty() || self.hidden_html.is_some() {
            return;
        }
        self.index(text);
        if !self.keeps() {
            return;
        }
        let children = &mut self.top().children;
        // Adjacent text is one node, so a page of soft breaks stays small.
        if let Some(Value::String(last)) = children
            .last_mut()
            .filter(|n| n["type"] == "text")
            .and_then(|n| n.get_mut("text"))
        {
            last.push_str(text);
            return;
        }
        children.push(json!({"type": "text", "text": text}));
    }

    /// Add to the searchable text of the section being read.
    fn index(&mut self, text: &str) {
        if !text.contains(MARK) {
            self.sections
                .last_mut()
                .expect("a page has a section")
                .text
                .push_str(text);
        }
    }

    /// The text an HTML fragment would show: without its tags, comments, scripts and styles.
    fn html_text(&mut self, html: &str) -> String {
        let mut out = String::new();
        let mut rest = html;
        while !rest.is_empty() {
            if let Some(name) = self.hidden_html {
                let close = rest
                    .match_indices("</")
                    .find(|(at, _)| begins_with(&rest[at + 2..], name));
                let Some((at, _)) = close else { return out };
                self.hidden_html = None;
                rest = &rest[at..];
            }
            let Some(at) = rest.find('<') else {
                out.push_str(rest);
                break;
            };
            out.push_str(&rest[..at]);
            rest = &rest[at..];
            if let Some(comment) = rest.strip_prefix("<!--") {
                rest = comment.find("-->").map_or("", |end| &comment[end + 3..]);
                continue;
            }
            self.hidden_html = ["script", "style"]
                .into_iter()
                .find(|name| begins_with(&rest[1..], name));
            rest = rest.find('>').map_or("", |end| &rest[end + 1..]);
        }
        out
    }

    fn start(&mut self, tag: Tag<'_>) {
        if self.skipped > 0 || self.stack.len() >= MAX_DEPTH {
            self.skipped += 1;
            return;
        }
        let node = match tag {
            Tag::Paragraph => Node::new("paragraph"),
            Tag::Heading { level, id, .. } => {
                self.sections.push(Section {
                    level: level_of(level),
                    id: id.map(|i| i.to_string()).unwrap_or_default(),
                    ..Section::default()
                });
                Node::new("heading").with("level", level_of(level))
            }
            Tag::BlockQuote(None) => Node::new("quote"),
            Tag::BlockQuote(Some(kind)) => {
                Node::new("admonition").with("kind", format!("{kind:?}").to_ascii_lowercase())
            }
            Tag::CodeBlock(kind) => Node::new("codeBlock").with("language", language(&kind)),
            Tag::List(start) => Node::new("list")
                .with("ordered", start.is_some())
                .with("start", start.unwrap_or(1)),
            Tag::Item => Node::new("item"),
            Tag::FootnoteDefinition(name) => Node::new("footnote").with("name", &*name),
            Tag::Table(columns) => Node::new("table").with("align", alignments(&columns)),
            Tag::Link { dest_url, .. } => self.link(&dest_url),
            Tag::Image { dest_url, .. } => self.image(&dest_url),
            other => Node::new(plain_kind(&other)),
        };
        self.stack.push(node);
    }

    fn link(&self, url: &str) -> Node {
        let node = Node::new("link");
        if is_web(url)
            || url
                .get(..7)
                .is_some_and(|s| s.eq_ignore_ascii_case("mailto:"))
        {
            return node.with("href", url);
        }
        let (path, focus) = url.split_once('#').unwrap_or((url, ""));
        if path.is_empty() {
            return node.with("focus", focus);
        }
        match (self.resolve)(path) {
            Some(Target::Page(page)) => node.with("page", page).with("focus", focus),
            // Its text stays, without an address: nothing here opens it.
            Some(Target::Image(_)) | None => Node::new("group"),
        }
    }

    fn image(&self, url: &str) -> Node {
        // Loading an image from elsewhere would tell that host who reads the page.
        if is_web(url) {
            return Node::new("link").with("href", url).with("image", true);
        }
        match (self.resolve)(url.split(['#', '?']).next().unwrap_or_default()) {
            Some(Target::Image(src)) => Node::new("image").with("src", src),
            Some(Target::Page(_)) | None => Node::new("group"),
        }
    }

    fn end(&mut self, tag: TagEnd) {
        if self.skipped > 0 {
            self.skipped -= 1;
            return;
        }
        if self.stack.len() < 2 {
            return;
        }
        let mut node = self.stack.pop().expect("checked above");
        match node.kind {
            "heading" => {
                let title = plain(&node.children);
                let given = self.sections.last().map_or("", |s| &s.id).to_owned();
                let id = self.unique(if given.is_empty() {
                    slug(&title)
                } else {
                    given
                });
                node.props.insert("id".into(), id.clone().into());
                let section = self.sections.last_mut().expect("a heading opened one");
                section.id = id;
                section.title = title.trim().to_owned();
                section.text.clear();
            }
            "quote" => self.rewritten(&mut node),
            "codeBlock" => {
                let text = plain(&node.children);
                node.props
                    .insert("text".into(), text.trim_end_matches('\n').into());
                node.children.clear();
            }
            "image" => {
                node.props
                    .insert("alt".into(), plain(&node.children).into());
                node.children.clear();
            }
            _ => {}
        }
        if matches!(
            tag,
            TagEnd::Paragraph | TagEnd::CodeBlock | TagEnd::Item | TagEnd::TableCell
        ) {
            self.index("\n");
        }
        if !self.keeps() {
            return;
        }
        if node.kind == "group" {
            self.top().children.extend(node.children);
        } else {
            let built = node.build();
            self.top().children.push(built);
        }
    }

    /// Turn a quote this module wrote back into the block it stands for.
    fn rewritten(&mut self, node: &mut Node) {
        let mark = node
            .children
            .first()
            .and_then(|p| p["children"][0]["text"].as_str())
            .and_then(|t| {
                t.strip_prefix(MARK)?
                    .strip_suffix(MARK)?
                    .parse::<usize>()
                    .ok()
            });
        let Some(block) = mark.and_then(|n| self.blocks.get(n)) else {
            return;
        };
        node.kind = "admonition";
        node.props.insert("kind".into(), block.kind.clone().into());
        if let Some(title) = &block.title {
            node.props.insert("title".into(), title_text(title).into());
        }
        if let Some(open) = block.open {
            node.props.insert("open".into(), open.into());
        }
        node.children.remove(0);
    }

    /// The first heading with a slug keeps it; the next get `_1`, `_2`, as MkDocs numbers them.
    fn unique(&mut self, id: String) -> String {
        let mut candidate = id.clone();
        while self.ids.contains_key(&candidate) {
            let n = self.ids.get_mut(&id).expect("its base was seen");
            *n += 1;
            candidate = format!("{id}_{n}");
        }
        self.ids.insert(candidate.clone(), 0);
        candidate
    }

    fn finish(mut self) -> Page {
        while self.stack.len() > 1 {
            let node = self.stack.pop().expect("checked above").build();
            self.top().children.push(node);
        }
        self.sections
            .retain(|s| s.level > 0 || !s.text.trim().is_empty());
        Page {
            properties: Vec::new(),
            body: self.stack.remove(0).children,
            sections: self.sections,
        }
    }
}

/// The node type of an element without properties.
fn plain_kind(tag: &Tag<'_>) -> &'static str {
    match tag {
        Tag::TableHead => "tableHead",
        Tag::TableRow => "tableRow",
        Tag::TableCell => "tableCell",
        Tag::Emphasis => "emphasis",
        Tag::Strong => "strong",
        Tag::Strikethrough => "strike",
        // HTML and metadata blocks, and syntax this parser is not asked for: their text only.
        _ => "group",
    }
}

/// The language a fence names: `sh` in ```` ```sh title="x" ```` and ```` ```{.sh} ````.
fn language(kind: &CodeBlockKind<'_>) -> String {
    let CodeBlockKind::Fenced(info) = kind else {
        return String::new();
    };
    let named = info.trim_start_matches(['{', '.', ' ']);
    let end = named.find([' ', ',', '}', '{']).unwrap_or(named.len());
    named[..end].to_owned()
}

fn alignments(columns: &[Alignment]) -> Vec<&'static str> {
    let name = |a: &Alignment| match a {
        Alignment::Left => "left",
        Alignment::Center => "center",
        Alignment::Right => "right",
        Alignment::None => "",
    };
    columns.iter().map(name).collect()
}

/// Whether `text` begins with `name` in any ASCII case.
fn begins_with(text: &str, name: &str) -> bool {
    text.get(..name.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(name))
}

/// Markdown as the text a reader sees.
pub(super) fn plain_text(text: &str) -> String {
    text_of(outline(text))
}

/// The text of a block's title. A title holds no blocks, whatever it looks like: reading one inside
/// another would go as deep as an author likes.
fn title_text(title: &str) -> String {
    text_of(read(title, Vec::new(), None).sections)
}

fn text_of(sections: Vec<Section>) -> String {
    let parts = sections.into_iter().flat_map(|s| [s.title, s.text]);
    parts
        .map(|part| part.trim().to_owned())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn level_of(level: HeadingLevel) -> u8 {
    level as u8
}

/// The text of some nodes, without their markup.
fn plain(nodes: &[Value]) -> String {
    let mut out = String::new();
    for node in nodes {
        if let Some(text) = node["text"].as_str().or_else(|| node["alt"].as_str()) {
            out.push_str(text);
        }
        if let Some(children) = node["children"].as_array() {
            out.push_str(&plain(children));
        }
    }
    out
}

/// A heading's anchor as MkDocs writes it: lowercase words joined by hyphens.
pub(super) fn slug(title: &str) -> String {
    let kept: String = title
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '_' | '-') || c.is_whitespace())
        .collect();
    let words: Vec<&str> = kept
        .split(|c: char| c.is_whitespace() || c == '-')
        .filter(|w| !w.is_empty())
        .collect();
    if words.is_empty() {
        "section".into()
    } else {
        words.join("-")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn title(text: &str) -> Option<String> {
        about(text).title
    }

    fn nodes(text: &str) -> Vec<Value> {
        page(text, &|to| match to {
            "other.md" => Some(Target::Page("other.md".into())),
            "a.png" => Some(Target::Image("data:image/png;base64,AA==".into())),
            _ => None,
        })
        .body
    }

    #[test]
    fn sections_are_those_of_the_whole_page() {
        let mut texts = vec![
            "Opens with text ![a *chart*](a.png)\n\n# One `code` ![logo](a.png) <b>x</b>\n\n\
             !!! note \"A *title*\"\n    ## Inside\n    body\n\n> - [ ] ## Deep [link](other.md)\n\n\
             | a | b |\n|---|---|\n| 1 | `2` |\n\n# One `code`\n\n<div>\nhtml\n</div>\n\n\
             ```sh\ncode\n```\n\n[^1]: Foot\n"
                .to_owned(),
        ];
        let design = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/design");
        for entry in std::fs::read_dir(design).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "md") {
                texts.push(std::fs::read_to_string(path).unwrap());
            }
        }
        assert!(texts.len() > 10);
        for text in texts {
            assert_eq!(sections(&text), page(&text, &|_| None).sections);
        }
    }

    /// Every address anywhere in a page.
    fn addresses(value: &Value, out: &mut Vec<String>) {
        match value {
            Value::Array(items) => items.iter().for_each(|v| addresses(v, out)),
            Value::Object(map) => {
                for (key, value) in map {
                    if matches!(key.as_str(), "href" | "src") {
                        out.push(value.as_str().unwrap().to_owned());
                    }
                    addresses(value, out);
                }
            }
            _ => {}
        }
    }

    #[test]
    fn a_decision_says_whether_it_holds() {
        let of = |text: &str| {
            let about = about(text);
            (about.status, about.date)
        };
        let some = |status: &str, date: &str| (Some(status.to_owned()), Some(date.to_owned()));
        // MADR 3 and later, MADR 2, and Nygard's form.
        assert_eq!(
            of("---\nstatus: superseded by [ADR-2](0002-b.md)\ndate: 2026-02-01\n---\n# A\n"),
            some("superseded by ADR-2", "2026-02-01")
        );
        assert_eq!(
            of("# A\n\n* Status: accepted\n* Date: 2026-02-01\n\n## Context\n"),
            some("accepted", "2026-02-01")
        );
        assert_eq!(
            of("# A\n\n**Date:** 2026-02-01\n\n## Status\n\nDeprecated, use B.\n"),
            some("Deprecated, use B.", "2026-02-01")
        );
        // Another page's status is its own affair.
        assert_eq!(
            of("# API\n\n## Status\n\nSee the dashboard.\n"),
            (None, None)
        );
        assert_eq!(
            of("# API\n\nText\n\n## Fields\n\nStatus: accepted\n"),
            (None, None)
        );
        assert_eq!(of("---\nstatus: [\n---\n# A\n"), (None, None));
        // A title is text already.
        assert_eq!(
            title("---\ntitle: 1. Start here\n---\n").as_deref(),
            Some("1. Start here")
        );
    }

    #[test]
    fn front_matter_shows_as_text_and_links() {
        let front = "---\ntitle: A\nhide: [toc]\nstatus: superseded by [B](other.md)\ndeciders: [Ann, Ben]\n\
                     order: 3\nnested: {a: 1}\nbad: <b onclick=x>[z](javascript:alert(1))</b>\n---\n# A\n";
        let page = page(front, &|to| {
            (to == "other.md").then(|| Target::Page("other.md".into()))
        });
        let names: Vec<&str> = page
            .properties
            .iter()
            .map(|p| p["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["status", "deciders", "order", "bad"]);
        let all = Value::Array(page.properties.clone()).to_string();
        assert!(
            all.contains(r#""page":"other.md""#) && all.contains("Ann, Ben"),
            "{all}"
        );
        assert!(
            !all.contains("onclick") && !all.contains("javascript"),
            "{all}"
        );
    }

    #[test]
    fn html_leaves_only_its_text() {
        let text = "Before\n\n<div>\n  <iframe\n    src=\"https://evil.example\"\n    \
             onload=\"steal()\"\n  ></iframe>\nInside\n</div>\n\n<script>\nsteal()\n\nmore()\n\
             </script>\n\n<STYLE>p{}</STYLE>\n\nA <b onclick=\"steal()\">bold</b> <img src=x \
             onerror=steal()>end<!-- hidden -->";
        let page = page(text, &|_| None);
        let shown = plain(&page.body);
        for word in ["Before", "Inside", "A bold end"] {
            assert!(shown.contains(word), "{word}: {shown}");
        }
        let all = Value::Array(page.body).to_string();
        for word in ["steal", "evil", "more()", "p{}", "hidden", "<"] {
            assert!(!all.contains(word), "{word}: {all}");
        }
        assert!(!page.sections[0].text.contains("steal"));
    }

    #[test]
    fn only_web_and_mail_addresses_and_known_files_are_kept() {
        let text = "[a](javascript:alert(1)) [b](JaVaScRiPt:alert(1)) [c](data:text/html,x)\n\
             [d](vbscript:x) [e](file:///etc/passwd) [f](//evil.example/x) [g](missing.md)\n\
             <javascript:alert(1)> [h](&#106;avascript:alert(1)) ![i](https://track.example/p.png)\n\
             ![j](a.png) ![k](javascript:alert(1)) [l](https://ok.example) [m](mailto:a@b.example)\n\
             [n](other.md#part) [o](#here)\n\n[p][ref]\n\n[ref]: javascript:alert(1)\n";
        let body = Value::Array(nodes(text));
        let mut found = Vec::new();
        addresses(&body, &mut found);
        assert_eq!(
            found,
            [
                "https://track.example/p.png",
                "data:image/png;base64,AA==",
                "https://ok.example",
                "mailto:a@b.example"
            ]
        );
        let all = body.to_string();
        assert!(all.contains(r#""page":"other.md""#) && all.contains(r#""focus":"part""#));
        // An image elsewhere is a link: showing it would tell that host who reads the page.
        assert!(all.contains(r#""image":true"#));
    }

    #[test]
    fn hostile_nesting_and_size_stay_bounded() {
        fn depth(value: &Value) -> usize {
            match value {
                Value::Array(items) => items.iter().map(depth).max().unwrap_or(0),
                Value::Object(map) => 1 + map.values().map(depth).max().unwrap_or(0),
                _ => 0,
            }
        }
        let admonitions: String = (0..500)
            .map(|n| format!("{}!!! note\n\n", "    ".repeat(n)))
            .collect();
        let wide = |n: usize| format!("{}!!! note\n{}", " ".repeat(n), "\n".repeat(n));
        let titles = "!!! a \"".repeat(20_000) + &"\"".repeat(20_000);
        let deep: String = (0..MAX_DEPTH)
            .map(|n| format!("{}!!! note\n", "    ".repeat(n)))
            .collect();
        let size = 1 << 18;
        let started = std::time::Instant::now();
        for text in [
            "> ".repeat(20_000) + "x",
            "[".repeat(size),
            "*a ".repeat(size / 3),
            "<a>".repeat(size / 3),
            "<script></script>".repeat(size / 17),
            "x <script>".repeat(size / 10),
            "<!--".repeat(size / 4),
            "# a\n".repeat(size / 4),
            admonitions,
            wide(100_000),
            deep + &"\n".repeat(size),
            titles,
        ] {
            let (source, _) = rewrite_blocks(&text);
            assert!(source.len() <= 8 * text.len(), "{}", source.len());
            let page = page(&text, &|_| None);
            let deep = depth(&Value::Array(page.body));
            assert!(deep <= MAX_DEPTH + 1, "{deep}");
        }
        // Far above what these take, and far below what quadratic work would.
        assert!(started.elapsed().as_secs() < 60, "{:?}", started.elapsed());
    }

    #[test]
    fn mkdocs_blocks_nest_and_share_the_pages_links() {
        let body = nodes(
            "!!! warning \"Mind `this`\"\n    Text with [a link][l].\n\n    ??? tip\n        \
             Closed.\n\n=== \"One\"\n\n    ```sh\n    !!! note\n    ```\n\nAfter.\n\n\
             [l]: https://ok.example\n",
        );
        assert_eq!(body[0]["type"], "admonition");
        assert_eq!(body[0]["kind"], "warning");
        assert_eq!(body[0]["title"], "Mind this");
        assert!(body[0].get("open").is_none());
        assert_eq!(
            body[0]["children"][0]["children"][1]["href"],
            "https://ok.example"
        );
        let inner = &body[0]["children"][1];
        assert_eq!(
            (&inner["kind"], &inner["open"]),
            (&json!("tip"), &json!(false))
        );
        assert_eq!(
            plain(inner["children"].as_array().unwrap()).trim(),
            "Closed."
        );
        assert_eq!(body[1]["kind"], "tab");
        assert_eq!(body[1]["children"][0]["text"], "!!! note");
        assert_eq!(plain(&body[2..]).trim(), "After.");
    }

    #[test]
    fn a_page_cannot_forge_a_rewritten_block() {
        let body = nodes("!!! note\n    Real.\n\n> \u{E000}0\u{E000}\n>\n> quoted\n");
        assert_eq!(body[0]["type"], "admonition");
        assert_eq!(body[1]["type"], "quote");
    }

    #[test]
    fn titles_and_anchors_follow_mkdocs() {
        assert_eq!(
            title("---\ntitle: Front\n---\n# Heading\n").as_deref(),
            Some("Front")
        );
        assert_eq!(
            title("Intro\n\n# The `name`\n").as_deref(),
            Some("The name")
        );
        assert_eq!(title("## Only a section\n"), None);
        // A page that opens with a rule has no front matter.
        assert_eq!(
            title("---\n\n# After a rule\n").as_deref(),
            Some("After a rule")
        );
        let page = page(
            "## Set up\n\n## Set up\n\n## Named {#given}\n\nWords.\n",
            &|_| None,
        );
        let ids: Vec<&str> = page.sections.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["set-up", "set-up_1", "given"]);
        assert_eq!(page.sections[2].text.trim(), "Words.");
    }
}
