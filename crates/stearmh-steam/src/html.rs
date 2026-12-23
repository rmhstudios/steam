//! Small helpers for reading Steam Community pages.

use scraper::{ElementRef, Node, Selector};

/// How a run of text looks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    /// Heading level, 0 for body text.
    pub heading: u8,
    pub spoiler: bool,
    pub quiet: bool,
}

/// Formatted text, as people write it on Steam.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Span {
    Text {
        text: String,
        style: Style,
        url: Option<String>,
    },
    Image {
        src: String,
        url: Option<String>,
        emoticon: bool,
    },
    Break,
}

/// The formatting of a text as one plain string.
pub fn plain(spans: &[Span]) -> String {
    spans
        .iter()
        .map(|s| match s {
            Span::Text { text, .. } => text.as_str(),
            Span::Image { .. } => "",
            Span::Break => "\n",
        })
        .collect()
}

/// Parses a selector written in this crate.
fn selector(css: &str) -> Selector {
    // Every selector is a constant exercised by the tests.
    Selector::parse(css).unwrap_or_else(|e| panic!("bad selector {css}: {e}"))
}

pub fn all<'a>(el: ElementRef<'a>, css: &str) -> Vec<ElementRef<'a>> {
    el.select(&selector(css)).collect()
}

pub fn one<'a>(el: ElementRef<'a>, css: &str) -> Option<ElementRef<'a>> {
    el.select(&selector(css)).next()
}

/// Whether `el` has the class.
pub fn has(el: ElementRef<'_>, class: &str) -> bool {
    el.value().classes().any(|c| c == class)
}

/// All text inside `el`, with runs of white space made single spaces.
pub fn text(el: ElementRef<'_>) -> String {
    squash(&el.text().collect::<String>())
}

pub fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn text_of(el: ElementRef<'_>, css: &str) -> String {
    one(el, css).map(text).unwrap_or_default()
}

/// The text directly in `el`, without that of its children.
pub fn own_text(el: ElementRef<'_>) -> String {
    let s: String = el
        .children()
        .filter_map(|n| n.value().as_text().map(|t| format!("{} ", &**t)))
        .collect();
    squash(&s)
}

/// An `https` address from an attribute.
pub fn https(url: &str) -> Option<String> {
    let url = url.trim();
    if let Some(rest) = url.strip_prefix("http://") {
        return Some(format!("https://{rest}"));
    }
    url.starts_with("https://").then(|| url.to_owned())
}

/// Where a link goes; script links go nowhere.
pub fn href(el: ElementRef<'_>) -> Option<String> {
    el.value().attr("href").and_then(https)
}

pub fn href_of(el: ElementRef<'_>, css: &str) -> Option<String> {
    one(el, css).and_then(href)
}

/// The picture an `<img>` shows, also when it loads late or comes in sizes.
pub fn src(img: ElementRef<'_>) -> Option<String> {
    let v = img.value();
    v.attr("data-delayed-image")
        .or_else(|| v.attr("src"))
        .or_else(|| v.attr("srcset"))
        .and_then(|s| https(s.split_whitespace().next()?))
        .filter(|s| !s.ends_with("trans.gif"))
}

pub fn src_of(el: ElementRef<'_>, css: &str) -> Option<String> {
    all(el, css).into_iter().find_map(src)
}

/// The address in a `background-image: url(…)` style.
pub fn background(el: ElementRef<'_>) -> Option<String> {
    let style = el.value().attr("style")?;
    let rest = style.split_once("url(")?.1;
    let url = rest.split_once(')')?.0;
    https(url.trim_matches(|c: char| c.is_whitespace() || c == '\'' || c == '"'))
}

/// The number in a text such as "1,234 ratings"; `None` without one.
pub fn number(s: &str) -> Option<u64> {
    let digits: String = s
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit() || matches!(c, ',' | '.'))
        .filter(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// A width such as `64%` in a style, as a fraction.
pub fn percent(el: ElementRef<'_>) -> Option<f32> {
    let style = el.value().attr("style")?;
    let v = style.split_once("width:")?.1.split_once('%')?.0;
    v.trim()
        .parse::<f32>()
        .ok()
        .map(|p| (p / 100.0).clamp(0.0, 1.0))
}

/// Reads formatted text.
pub fn rich(el: ElementRef<'_>) -> Vec<Span> {
    let mut out = Vec::new();
    walk(el, Style::default(), None, &mut out, 0);
    // No blank lines at either end, and never more than one in a row.
    while matches!(out.last(), Some(Span::Break)) {
        out.pop();
    }
    let start = out
        .iter()
        .position(|s| !matches!(s, Span::Break))
        .unwrap_or(out.len());
    out.drain(..start);
    let mut breaks = 0;
    out.retain(|s| {
        breaks = if matches!(s, Span::Break) {
            breaks + 1
        } else {
            0
        };
        breaks <= 2
    });
    if let Some(Span::Text { text, .. }) = out.last_mut() {
        text.truncate(text.trim_end().len());
    }
    out
}

fn walk(el: ElementRef<'_>, style: Style, url: Option<&str>, out: &mut Vec<Span>, depth: u32) {
    // Nesting this deep is not something people write.
    if depth > 60 {
        return;
    }
    for node in el.children() {
        match node.value() {
            Node::Text(t) => {
                let mut s = squash(t);
                let fresh = matches!(out.last(), None | Some(Span::Break));
                if t.starts_with(char::is_whitespace) && !fresh {
                    s.insert(0, ' ');
                }
                if !s.trim().is_empty() && t.ends_with(char::is_whitespace) {
                    s.push(' ');
                }
                if s.is_empty() || (fresh && s.trim().is_empty()) {
                    continue;
                }
                out.push(Span::Text {
                    text: s,
                    style,
                    url: url.map(str::to_owned),
                });
            }
            Node::Element(e) => {
                let Some(child) = ElementRef::wrap(node) else {
                    continue;
                };
                let mut st = style;
                let mut block = false;
                let mut link = None;
                match e.name() {
                    "script" | "style" | "input" | "button" => continue,
                    "br" => {
                        out.push(Span::Break);
                        continue;
                    }
                    "img" => {
                        if let Some(src) = src(child) {
                            let emoticon = has(child, "emoticon") || src.contains("/emoticon");
                            out.push(Span::Image {
                                src,
                                url: url.map(str::to_owned),
                                emoticon,
                            });
                        }
                        continue;
                    }
                    "b" | "strong" => st.bold = true,
                    "i" | "em" => st.italic = true,
                    "u" => st.underline = true,
                    "s" | "strike" => st.strike = true,
                    "a" => link = href(child),
                    "h1" | "h2" | "h3" => {
                        st.heading = 1;
                        block = true;
                    }
                    "div" | "p" | "li" | "ul" | "ol" | "blockquote" | "table" | "tr" => {
                        block = true;
                    }
                    _ => {}
                }
                for (class, level) in [("bb_h1", 1), ("bb_h2", 2), ("bb_h3", 3)] {
                    if has(child, class) {
                        st.heading = level;
                    }
                }
                st.spoiler |= has(child, "bb_spoiler");
                st.quiet |= has(child, "bb_link_host");
                let started = matches!(out.last(), None | Some(Span::Break));
                if block && !started {
                    out.push(Span::Break);
                }
                if e.name() == "li" {
                    out.push(Span::Text {
                        text: "•  ".into(),
                        style: st,
                        url: None,
                    });
                }
                walk(child, st, link.as_deref().or(url), out, depth + 1);
                if block && !matches!(out.last(), None | Some(Span::Break)) {
                    out.push(Span::Break);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scraper::Html;

    #[test]
    fn rich_text_keeps_formatting_and_links() {
        let doc = Html::parse_fragment(
            r#"<div id="t">  Hi <b>there</b><br><br><br><br>
              <a href="https://example.com/">site</a> <span class="bb_link_host">[example.com]</span>
              <a href="javascript:void(0)">none</a>
              <div class="bb_h1">Title</div><ul><li>one</li></ul>
              <img class="emoticon" src="https://x/emoticon/a"><script>evil()</script></div>"#,
        );
        let spans = rich(one(doc.root_element(), "#t").unwrap());
        assert_eq!(
            plain(&spans),
            "Hi there\n\nsite [example.com] none \nTitle\n•  one\n"
        );
        assert!(spans.iter().any(|s| matches!(s,
            Span::Text { text, style, .. } if text == "there" && style.bold)));
        assert!(spans.iter().any(|s| matches!(s,
            Span::Text { text, url: Some(u), .. } if text == "site" && u == "https://example.com/")));
        assert!(matches!(
            spans.last(),
            Some(Span::Image { emoticon: true, .. })
        ));
    }

    #[test]
    fn reads_values() {
        assert_eq!(number("49,997 comments"), Some(49_997));
        assert_eq!(number("none"), None);
        let doc = Html::parse_fragment(
            r#"<i style="background-image: url( 'https://a/b.jpg' ); width: 64%"></i>
               <img src="https://a/trans.gif" data-delayed-image="http://a/c.png">"#,
        );
        let i = one(doc.root_element(), "i").unwrap();
        assert_eq!(background(i).as_deref(), Some("https://a/b.jpg"));
        assert_eq!(percent(i), Some(0.64));
        let img = one(doc.root_element(), "img").unwrap();
        assert_eq!(src(img).as_deref(), Some("https://a/c.png"));
    }
}
