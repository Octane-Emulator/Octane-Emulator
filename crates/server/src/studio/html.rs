//! What a text of a page may hold of HTML.
//!
//! The emulator has a library read the text as a browser would, leaves out what is not allowed, and writes
//! the rest down anew with its own line breaks and spaces. The same comes out here.

use std::borrow::Cow;
use std::cell::{Cell, Ref, RefCell};
use std::rc::Rc;

use html5ever::interface::{ElementFlags, NodeOrText, QuirksMode, TreeSink};
use html5ever::tendril::StrTendril;
use html5ever::tokenizer::{
    BufferQueue, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts,
};
use html5ever::tree_builder::{TreeBuilder, TreeBuilderOpts};
use html5ever::{Attribute, LocalName, QualName, local_name, ns};

/// What may stand in a text.
const TAGS: [&str; 11] = [
    "b", "i", "u", "br", "span", "div", "p", "a", "strong", "em", "img",
];

/// Elements whose text is not text but something else.
const DATA: [&str; 6] = ["iframe", "noembed", "noframes", "script", "style", "xmp"];

/// How far a line goes in at most.
const FURTHEST: usize = 30;

/// How many of the things in an element are looked at to see how to write it.
const LOOKED_AT: usize = 5;

/// Leaves out of a text what is not allowed in it.
#[must_use]
pub fn clean(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    let read = read(text);
    let page = Page::of(&read);
    page.write()
}

/// What stands somewhere in a text that is read.
enum Read {
    Document,
    Element {
        name: QualName,
        attributes: Vec<Attribute>,
        closes_itself: bool,
    },
    Text(String),
    Other,
}

struct ReadNode {
    what: Read,
    parent: Option<usize>,
    children: Vec<usize>,
}

/// What the reader of a text and its tokens tell each other.
#[derive(Default)]
struct Hints {
    closes_itself: Cell<bool>,
    begins_text: Cell<bool>,
}

struct Sink {
    nodes: RefCell<Vec<ReadNode>>,
    hints: Rc<Hints>,
}

impl Sink {
    fn new(hints: Rc<Hints>) -> Self {
        Self {
            nodes: RefCell::new(vec![ReadNode {
                what: Read::Document,
                parent: None,
                children: Vec::new(),
            }]),
            hints,
        }
    }

    fn make(&self, what: Read) -> usize {
        let mut nodes = self.nodes.borrow_mut();
        nodes.push(ReadNode {
            what,
            parent: None,
            children: Vec::new(),
        });
        nodes.len().saturating_sub(1)
    }

    fn let_go(&self, child: usize) {
        let mut nodes = self.nodes.borrow_mut();
        let parent = nodes.get_mut(child).and_then(|node| node.parent.take());
        if let Some(parent) = parent.and_then(|parent| nodes.get_mut(parent)) {
            parent.children.retain(|&of| of != child);
        }
    }

    /// Puts something among the children of an element, at a place among them.
    fn put(&self, parent: usize, at: usize, what: NodeOrText<usize>) {
        let child = match what {
            NodeOrText::AppendNode(child) => child,
            NodeOrText::AppendText(text) => {
                let is_new = self.hints.begins_text.replace(false);
                if !is_new && self.add_to_text(parent, at, &text) {
                    return;
                }
                self.make(Read::Text(text.to_string()))
            }
        };
        let mut nodes = self.nodes.borrow_mut();
        if let Some(node) = nodes.get_mut(child) {
            node.parent = Some(parent);
        }
        if let Some(parent) = nodes.get_mut(parent) {
            parent.children.insert(at.min(parent.children.len()), child);
        }
    }

    /// Goes on with the text that stands before a place, if there is one.
    fn add_to_text(&self, parent: usize, at: usize, more: &str) -> bool {
        let mut nodes = self.nodes.borrow_mut();
        let before = at.checked_sub(1);
        let before = before.and_then(|at| nodes.get(parent)?.children.get(at).copied());
        match before.and_then(|before| nodes.get_mut(before)) {
            Some(ReadNode {
                what: Read::Text(text),
                ..
            }) => {
                text.push_str(more);
                true
            }
            _ => false,
        }
    }

    fn length_of(&self, parent: usize) -> usize {
        let nodes = self.nodes.borrow();
        nodes.get(parent).map_or(0, |node| node.children.len())
    }
}

impl TreeSink for Sink {
    type Handle = usize;
    type Output = Vec<ReadNode>;
    type ElemName<'a> = Ref<'a, QualName>;

    fn finish(self) -> Vec<ReadNode> {
        self.nodes.into_inner()
    }

    fn parse_error(&self, _: Cow<'static, str>) {}

    fn get_document(&self) -> usize {
        0
    }

    fn elem_name<'a>(&'a self, target: &'a usize) -> Ref<'a, QualName> {
        const NAMELESS: &QualName = &QualName {
            prefix: None,
            ns: ns!(),
            local: local_name!(""),
        };
        Ref::map(self.nodes.borrow(), |nodes| match nodes.get(*target) {
            Some(ReadNode {
                what: Read::Element { name, .. },
                ..
            }) => name,
            _ => NAMELESS,
        })
    }

    fn create_element(&self, name: QualName, attrs: Vec<Attribute>, _: ElementFlags) -> usize {
        self.make(Read::Element {
            name,
            attributes: attrs,
            closes_itself: self.hints.closes_itself.get(),
        })
    }

    fn create_comment(&self, _: StrTendril) -> usize {
        self.make(Read::Other)
    }

    fn create_pi(&self, _: StrTendril, _: StrTendril) -> usize {
        self.make(Read::Other)
    }

    fn append(&self, parent: &usize, child: NodeOrText<usize>) {
        self.put(*parent, self.length_of(*parent), child);
    }

    fn append_based_on_parent_node(
        &self,
        element: &usize,
        before: &usize,
        child: NodeOrText<usize>,
    ) {
        let has_parent = {
            let nodes = self.nodes.borrow();
            nodes
                .get(*element)
                .is_some_and(|node| node.parent.is_some())
        };
        if has_parent {
            self.append_before_sibling(element, child);
        } else {
            self.append(before, child);
        }
    }

    fn append_doctype_to_document(&self, _: StrTendril, _: StrTendril, _: StrTendril) {}

    fn get_template_contents(&self, target: &usize) -> usize {
        *target
    }

    fn same_node(&self, one: &usize, other: &usize) -> bool {
        one == other
    }

    fn set_quirks_mode(&self, _: QuirksMode) {}

    fn append_before_sibling(&self, sibling: &usize, new: NodeOrText<usize>) {
        if let NodeOrText::AppendNode(child) = &new {
            self.let_go(*child);
        }
        let place = {
            let nodes = self.nodes.borrow();
            nodes
                .get(*sibling)
                .and_then(|node| node.parent)
                .and_then(|parent| {
                    let at = nodes
                        .get(parent)?
                        .children
                        .iter()
                        .position(|of| of == sibling)?;
                    Some((parent, at))
                })
        };
        if let Some((parent, at)) = place {
            self.put(parent, at, new);
        }
    }

    fn add_attrs_if_missing(&self, target: &usize, more: Vec<Attribute>) {
        let mut nodes = self.nodes.borrow_mut();
        if let Some(ReadNode {
            what: Read::Element { attributes, .. },
            ..
        }) = nodes.get_mut(*target)
        {
            for attribute in more {
                if attributes.iter().all(|has| has.name != attribute.name) {
                    attributes.push(attribute);
                }
            }
        }
    }

    fn remove_from_parent(&self, target: &usize) {
        self.let_go(*target);
    }

    fn reparent_children(&self, node: &usize, new_parent: &usize) {
        let mut nodes = self.nodes.borrow_mut();
        let children = nodes
            .get_mut(*node)
            .map(|node| std::mem::take(&mut node.children));
        let children = children.unwrap_or_default();
        for &child in &children {
            if let Some(child) = nodes.get_mut(child) {
                child.parent = Some(*new_parent);
            }
        }
        if let Some(parent) = nodes.get_mut(*new_parent) {
            parent.children.extend(children);
        }
    }
}

/// Stands between the tokens and the tree, and passes on what the tree is not told.
struct Between {
    tree: TreeBuilder<usize, Sink>,
    hints: Rc<Hints>,
}

impl TokenSink for Between {
    type Handle = usize;

    fn process_token(&self, token: Token, line: u64) -> TokenSinkResult<usize> {
        match &token {
            Token::TagToken(tag) => {
                self.hints.closes_itself.set(tag.self_closing);
                self.hints.begins_text.set(true);
            }
            Token::CommentToken(_) | Token::DoctypeToken(_) => self.hints.begins_text.set(true),
            _ => {}
        }
        self.tree.process_token(token, line)
    }

    fn end(&self) {
        self.tree.end();
    }

    fn adjusted_current_node_present_but_not_in_html_namespace(&self) -> bool {
        self.tree
            .adjusted_current_node_present_but_not_in_html_namespace()
    }
}

/// Reads a text as what stands in the body of a page.
fn read(text: &str) -> Vec<ReadNode> {
    let hints = Rc::new(Hints::default());
    let sink = Sink::new(Rc::clone(&hints));
    let body = sink.create_element(
        QualName::new(None, ns!(html), local_name!("body")),
        Vec::new(),
        ElementFlags::default(),
    );
    let options = TreeBuilderOpts {
        scripting_enabled: false,
        ..TreeBuilderOpts::default()
    };
    let tree = TreeBuilder::new_for_fragment(sink, body, None, options);
    let between = Between { tree, hints };
    let options = TokenizerOpts {
        discard_bom: false,
        ..TokenizerOpts::default()
    };
    let tokens = Tokenizer::new(between, options);
    let input = BufferQueue::default();
    input.push_back(StrTendril::from_slice(text));
    // Feeding it stops early for a script, of which nothing is run.
    while !input.is_empty() {
        let _ = tokens.feed(&input);
    }
    tokens.end();
    tokens.sink.tree.sink.finish()
}

/// What is left of something in a text.
enum Kept {
    Text(String),
    Element {
        name: LocalName,
        attributes: Vec<(&'static str, String)>,
        /// Whether it is an element of HTML, and not of a drawing or a formula.
        is_html: bool,
        closes_itself: bool,
    },
}

struct KeptNode {
    what: Kept,
    parent: Option<usize>,
    before: Option<usize>,
    after: Option<usize>,
    first: Option<usize>,
    last: Option<usize>,
}

/// What is left of a text. The first is the body it all stands in.
struct Page(Vec<KeptNode>);

/// A step through a text.
enum Step {
    Into(usize),
    OutOf,
}

impl Page {
    fn of(read: &[ReadNode]) -> Self {
        let mut page = Self(vec![KeptNode {
            what: Kept::Element {
                name: local_name!("body"),
                attributes: Vec::new(),
                is_html: true,
                closes_itself: false,
            },
            parent: None,
            before: None,
            after: None,
            first: None,
            last: None,
        }]);
        // What a fragment is read into stands in one element of the document.
        let mut within = vec![0];
        let root = read.first().and_then(|document| document.children.first());
        let mut steps: Vec<Step> = Vec::new();
        push_children(&mut steps, read, root.copied());
        while let Some(step) = steps.pop() {
            let Step::Into(at) = step else {
                within.pop();
                continue;
            };
            let Some(node) = read.get(at) else { continue };
            let parent = within.last().copied().unwrap_or_default();
            match &node.what {
                Read::Text(text) => {
                    if !is_in_data(read, node) {
                        page.add(parent, Kept::Text(text.clone()));
                    }
                }
                Read::Element {
                    name,
                    attributes,
                    closes_itself,
                } => {
                    if TAGS.iter().any(|tag| tag.eq_ignore_ascii_case(&name.local)) {
                        let kept = page.add(
                            parent,
                            Kept::Element {
                                name: name.local.clone(),
                                attributes: allowed(&name.local, attributes),
                                is_html: name.ns == ns!(html),
                                closes_itself: *closes_itself,
                            },
                        );
                        within.push(kept);
                        steps.push(Step::OutOf);
                    }
                    push_children(&mut steps, read, Some(at));
                }
                Read::Document | Read::Other => {}
            }
        }
        page
    }

    fn add(&mut self, parent: usize, what: Kept) -> usize {
        let at = self.0.len();
        let before = self.0.get(parent).and_then(|parent| parent.last);
        if let Some(before) = before.and_then(|before| self.0.get_mut(before)) {
            before.after = Some(at);
        }
        if let Some(parent) = self.0.get_mut(parent) {
            parent.first.get_or_insert(at);
            parent.last = Some(at);
        }
        self.0.push(KeptNode {
            what,
            parent: Some(parent),
            before,
            after: None,
            first: None,
            last: None,
        });
        at
    }

    fn node(&self, at: Option<usize>) -> Option<&KeptNode> {
        self.0.get(at?)
    }

    fn is_blank_text(&self, at: Option<usize>) -> bool {
        self.node(at).is_some_and(
            |node| matches!(&node.what, Kept::Text(text) if text.chars().all(is_space)),
        )
    }

    fn is_text(&self, at: Option<usize>) -> bool {
        self.node(at)
            .is_some_and(|node| matches!(node.what, Kept::Text(_)))
    }

    /// Whether something begins on a line of its own.
    fn is_block(&self, at: Option<usize>) -> bool {
        let Some(node) = self.node(at) else {
            return false;
        };
        match &node.what {
            Kept::Text(_) => false,
            Kept::Element { name, is_html, .. } => {
                is_block_name(name, *is_html)
                    || &**name == "br"
                    || !is_html && self.holds_blocks(node)
            }
        }
    }

    fn holds_blocks(&self, node: &KeptNode) -> bool {
        self.along(node.first)
            .filter_map(|at| match &self.node(Some(at))?.what {
                Kept::Text(_) => None,
                Kept::Element { name, is_html, .. } => Some((name, *is_html)),
            })
            .take(LOOKED_AT)
            .any(|(name, is_html)| is_block_name(name, is_html) || !is_html)
    }

    /// Everything from something on, among what stands beside it.
    fn along(&self, from: Option<usize>) -> impl Iterator<Item = usize> {
        std::iter::successors(from, |&at| self.node(Some(at))?.after)
    }

    fn after_blanks(&self, from: Option<usize>) -> Option<usize> {
        self.along(from).find(|&at| !self.is_blank_text(Some(at)))
    }

    /// Whether something is to begin on a new line.
    fn is_put_in(&self, at: Option<usize>) -> bool {
        let Some(node) = self.node(at) else {
            return false;
        };
        let begins_all = at == self.node(Some(0)).and_then(|body| body.first);
        if begins_all || self.is_blank_text(at) {
            return false;
        }
        if self.is_block(at) {
            return true;
        }
        let mut before = std::iter::successors(node.before, |&at| self.node(Some(at))?.before);
        let before = before.find(|&at| !self.is_blank_text(Some(at)));
        if self.is_block(before) {
            return true;
        }
        let Some(parent) = self.node(node.parent) else {
            return false;
        };
        let keeps_lines =
            matches!(&parent.what, Kept::Element { name, is_html: true, .. } if &**name == "p");
        let is_mixed = self
            .along(parent.first)
            .take(LOOKED_AT)
            .any(|at| !self.is_text(Some(at)));
        self.is_block(node.parent) && !keeps_lines && is_mixed && before.is_none()
    }

    fn write(&self) -> String {
        let mut text = String::new();
        let mut depth = 0_usize;
        let mut at = self.node(Some(0)).and_then(|body| body.first);
        while let Some(now) = at {
            let Some(node) = self.node(Some(now)) else {
                break;
            };
            self.write_head(&mut text, now, node, depth);
            if node.first.is_some() && !is_void(node) {
                depth = depth.saturating_add(1);
                at = node.first;
                continue;
            }
            let mut left = Some((now, node));
            at = None;
            while let Some((place, node)) = left {
                if place == 0 {
                    break;
                }
                if !is_void(node) {
                    self.write_tail(&mut text, node, depth);
                }
                if node.after.is_some() {
                    at = node.after;
                    break;
                }
                depth = depth.saturating_sub(1);
                left = node.parent.and_then(|up| Some((up, self.node(Some(up))?)));
            }
        }
        text.trim_matches(|sign| sign <= ' ').to_owned()
    }

    fn write_head(&self, to: &mut String, at: usize, node: &KeptNode, depth: usize) {
        match &node.what {
            Kept::Text(text) => {
                let in_block = self.is_block(node.parent);
                let is_blank = text.chars().all(is_space);
                if !is_blank && in_block && self.is_put_in(Some(at)) {
                    put_in(to, depth);
                }
                let (front, back) = if in_block {
                    self.trims(node)
                } else {
                    (false, false)
                };
                write_text(to, text, front, back);
            }
            Kept::Element {
                name,
                attributes,
                is_html,
                closes_itself,
            } => {
                if self.is_put_in(Some(at)) {
                    put_in(to, depth);
                }
                to.push('<');
                to.push_str(name);
                for (attribute, value) in attributes {
                    to.push(' ');
                    to.push_str(attribute);
                    to.push_str("=\"");
                    for sign in value.chars() {
                        write_sign(to, sign, true);
                    }
                    to.push('"');
                }
                if node.first.is_some() || is_void(node) {
                    to.push('>');
                } else if !is_html && *closes_itself {
                    to.push_str(" />");
                } else {
                    to.push_str("></");
                    to.push_str(name);
                    to.push('>');
                }
            }
        }
    }

    fn write_tail(&self, to: &mut String, node: &KeptNode, depth: usize) {
        let Kept::Element { name, .. } = &node.what else {
            return;
        };
        if self.is_put_in(self.after_blanks(node.first)) {
            put_in(to, depth);
        }
        if node.first.is_some() {
            to.push_str("</");
            to.push_str(name);
            to.push('>');
        }
    }

    /// Whether the blanks at the front and at the back of a text go.
    fn trims(&self, node: &KeptNode) -> (bool, bool) {
        let ends_line = |beside: Option<usize>| {
            beside.is_none() || !self.is_text(beside) && self.is_put_in(beside)
        };
        // Not when something stands before it that goes on with the line.
        let goes_on =
            node.before.is_some() && !self.is_text(node.before) && !self.is_block(node.before);
        let front = !goes_on && ends_line(node.before);
        let back = ends_line(node.after)
            || match self
                .node(self.after_blanks(node.after))
                .map(|node| &node.what)
            {
                Some(Kept::Text(text)) => text.chars().next().is_some_and(is_space),
                _ => false,
            };
        (front, back)
    }
}

fn push_children(steps: &mut Vec<Step>, read: &[ReadNode], of: Option<usize>) {
    let children = of.and_then(|of| read.get(of)).map(|node| &node.children);
    let children = children.into_iter().flatten().rev();
    steps.extend(children.map(|&child| Step::Into(child)));
}

/// Whether a text is what a script or a style is made of.
fn is_in_data(read: &[ReadNode], text: &ReadNode) -> bool {
    let parent = text.parent.and_then(|parent| read.get(parent));
    matches!(parent, Some(ReadNode { what: Read::Element { name, .. }, .. })
        if (name.ns == ns!(html) && DATA.contains(&&*name.local))
            || (name.ns == ns!(svg) && &*name.local == "script"))
}

fn is_block_name(name: &str, is_html: bool) -> bool {
    is_html && matches!(name, "p" | "div" | "body")
}

fn is_void(node: &KeptNode) -> bool {
    matches!(&node.what, Kept::Element { name, is_html: true, .. } if matches!(&**name, "br" | "img"))
}

const fn is_space(sign: char) -> bool {
    matches!(sign, ' ' | '\t' | '\n' | '\u{c}' | '\r')
}

fn put_in(to: &mut String, depth: usize) {
    to.push('\n');
    to.extend(std::iter::repeat_n(' ', depth.min(FURTHEST)));
}

fn write_text(to: &mut String, text: &str, trims_front: bool, trims_back: bool) {
    let (mut after_space, mut has_begun, mut is_owed) = (false, false, false);
    for sign in text.chars() {
        if is_space(sign) {
            if trims_front && !has_begun || after_space {
                continue;
            }
            if trims_back {
                is_owed = true;
                continue;
            }
            to.push(' ');
            after_space = true;
            continue;
        }
        (after_space, has_begun) = (false, true);
        if std::mem::take(&mut is_owed) {
            to.push(' ');
        }
        write_sign(to, sign, false);
    }
}

fn write_sign(to: &mut String, sign: char, in_attribute: bool) {
    match sign {
        '&' => to.push_str("&amp;"),
        '\u{a0}' => to.push_str("&nbsp;"),
        '<' => to.push_str("&lt;"),
        '>' => to.push_str("&gt;"),
        '"' if in_attribute => to.push_str("&quot;"),
        '\t' | '\n' | '\r' => to.push(sign),
        _ if sign < ' ' => {
            use std::fmt::Write as _;
            // A text takes whatever is written to it.
            let _ = write!(to, "&#x{:x};", u32::from(sign));
        }
        _ => to.push(sign),
    }
}

/// What may stay of what an element is given.
fn allowed(tag: &str, attributes: &[Attribute]) -> Vec<(&'static str, String)> {
    let mut kept: Vec<(&'static str, String)> = Vec::new();
    for attribute in attributes {
        let name = attribute.name.local.to_ascii_lowercase();
        let value = &*attribute.value;
        let (name, value) = match (tag.to_ascii_lowercase().as_str(), &*name) {
            (_, "class") => ("class", Some(value.to_owned())),
            (_, "style") => ("style", Some(value.to_owned())),
            ("a", "target") => ("target", Some(value.to_owned())),
            ("img", "alt") => ("alt", Some(value.to_owned())),
            ("a", "href") => (
                "href",
                link(value, &["http", "https", "mailto", "event"], true),
            ),
            ("img", "src") => ("src", link(value, &["http", "https", "data"], false)),
            _ => continue,
        };
        if let Some(value) = value {
            kept.push((name, value));
        }
    }
    kept
}

/// A link as it is kept, if it goes somewhere it may.
fn link(value: &str, schemes: &[&str], may_stay: bool) -> Option<String> {
    let whole = whole_link(value);
    let is_web = value
        .split_once(':')
        .is_some_and(|(scheme, _)| is_web_scheme(scheme));
    let judged = match &whole {
        Some(whole) => whole,
        None if is_web => return None,
        None => value,
    };
    let lower = judged.to_lowercase();
    let is_allowed = schemes.iter().any(|scheme| {
        lower
            .strip_prefix(scheme)
            .is_some_and(|rest| rest.starts_with(':'))
    }) || may_stay && is_anchor(judged);
    is_allowed.then(|| judged.to_owned())
}

fn is_web_scheme(scheme: &str) -> bool {
    scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
}

/// Whether something points at a place in the page. A blank spoils it, unless line breaks stand both before
/// and after every one, which the emulator overlooks.
fn is_anchor(value: &str) -> bool {
    let ends_line = |sign: char| matches!(sign, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}');
    value.starts_with('#')
        && !value.char_indices().any(|(at, sign)| {
            let (before, rest) = value.split_at_checked(at).unwrap_or_default();
            let after = rest.get(sign.len_utf8()..).unwrap_or_default();
            matches!(sign, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r')
                && !before.contains(ends_line)
                && !after.contains(ends_line)
        })
}

/// A link that says itself where it goes, as Java writes it down.
fn whole_link(value: &str) -> Option<String> {
    let value: String = value.chars().filter(|&sign| sign >= ' ').collect();
    if let Some(known) = known_link(&value) {
        return Some(known);
    }
    let (scheme, _) = value.split_once(':')?;
    let mut signs = scheme.chars();
    // The range from the plus to the point takes in the comma and the minus.
    let is_scheme = signs.next().is_some_and(|sign| sign.is_ascii_alphabetic())
        && signs.all(|sign| sign.is_ascii_alphanumeric() || ('+'..='.').contains(&sign));
    (is_scheme && !is_web_scheme(scheme)).then_some(value)
}

/// A link of a sort that Java knows, if it is a good one.
fn known_link(value: &str) -> Option<String> {
    let text = value.trim_matches(|sign| sign <= ' ');
    let text = match text.get(..4) {
        Some(front) if front.eq_ignore_ascii_case("url:") => text.get(4..)?,
        _ => text,
    };
    let (scheme, rest) = text.split_once(':')?;
    let scheme = scheme.to_ascii_lowercase();
    if scheme == "mailto" {
        // What comes after the sharp is lost.
        let whom = rest.split('#').next().unwrap_or_default();
        let is_blank = crate::soundboard::folder::is_blank(whom);
        return (!is_blank).then(|| format!("mailto:{whom}"));
    }
    if !is_web_scheme(&scheme) {
        return None;
    }
    let place = rest.split(['#', '?']).next().unwrap_or_default();
    let place = place
        .strip_prefix("//")
        .filter(|rest| !rest.starts_with("//"))?;
    let authority = place.split('/').next().unwrap_or_default();
    has_host(authority).then(|| format!("{scheme}:{rest}"))
}

/// Whether there is a computer in what stands between the slashes of a link.
fn has_host(authority: &str) -> bool {
    let host = match authority.split_once('@') {
        Some((_, rest)) if rest.contains('@') => return false,
        Some((whom, _)) if whom.contains(|sign: char| "[\\]\u{7f}".contains(sign)) => return false,
        Some((_, host)) => host,
        None => authority,
    };
    let is_port = |port: &str| port.is_empty() || port.parse::<i32>().is_ok_and(|port| port >= -1);
    if let Some(rest) = host.strip_prefix('[') {
        let Some((address, rest)) = rest.split_once(']') else {
            return false;
        };
        let (address, scope) = address.split_once('%').unwrap_or((address, ""));
        return !scope.contains(|sign: char| "[\\]\u{7f}".contains(sign))
            && address.parse::<std::net::Ipv6Addr>().is_ok()
            && (rest.is_empty() || rest.strip_prefix(':').is_some_and(is_port));
    }
    match host.split_once(':') {
        Some((host, port)) => is_host(host) && is_port(port),
        None => is_host(host),
    }
}

/// Whether something can be the name of a computer.
fn is_host(name: &str) -> bool {
    !name.is_empty() && !name.contains(|sign: char| NOT_IN_HOST.contains(sign))
}

/// What may not stand in the name of a computer, among which signs that look like others.
const NOT_IN_HOST: &str = " \"<>[\\]^`{|}\u{7f}\u{2047}\u{2048}\u{2049}\u{2100}\u{2101}\u{2105}\u{2106}\u{2a74}\
    \u{fe55}\u{fe56}\u{fe5f}\u{fe6b}\u{ff03}\u{ff0f}\u{ff1a}\u{ff1f}\u{ff20}";
