//! Clipboard HTML is untrusted. It is reduced to a small formatting vocabulary before it is stored,
//! and the UI additionally shows it in a sandboxed frame.

use ammonia::Builder;
use std::{collections::HashSet, sync::LazyLock};

static CLEANER: LazyLock<Builder<'static>> = LazyLock::new(|| {
    let mut b = Builder::empty();
    b.tags(HashSet::from([
        "a",
        "b",
        "strong",
        "i",
        "em",
        "u",
        "s",
        "sub",
        "sup",
        "mark",
        "code",
        "pre",
        "kbd",
        "blockquote",
        "p",
        "br",
        "hr",
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "ul",
        "ol",
        "li",
        "table",
        "thead",
        "tbody",
        "tr",
        "th",
        "td",
        "span",
        "div",
    ]))
    .clean_content_tags(HashSet::from([
        "script", "style", "title", "noscript", "template", "iframe", "object", "svg", "math",
    ]))
    .tag_attributes(
        [
            ("a", HashSet::from(["href"])),
            ("td", HashSet::from(["colspan", "rowspan"])),
            ("th", HashSet::from(["colspan", "rowspan"])),
        ]
        .into(),
    )
    .url_schemes(HashSet::from(["http", "https", "mailto"]))
    .link_rel(Some("noopener noreferrer nofollow"));
    b
});

pub fn clean(html: &str) -> String {
    CLEANER.clean(html).to_string().trim().to_string()
}

/// True when cleaned HTML has formatting worth keeping next to the plain text.
pub fn has_formatting(clean: &str) -> bool {
    [
        "<a ",
        "<b>",
        "<strong",
        "<i>",
        "<em",
        "<u>",
        "<s>",
        "<h1",
        "<h2",
        "<h3",
        "<h4",
        "<ul",
        "<ol",
        "<table",
        "<blockquote",
        "<code",
        "<pre",
        "<mark",
    ]
    .iter()
    .any(|t| clean.contains(t))
}

/// Text content only, used to scan HTML for secrets the plain-text flavour doesn't show.
pub fn text_of(html: &str) -> String {
    static NONE: LazyLock<Builder<'static>> = LazyLock::new(Builder::empty);
    NONE.clean(html)
        .to_string()
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
}

/// Plain text with line breaks where the HTML has blocks, for apps that offer no plain version.
pub fn readable_text(clean_html: &str) -> String {
    let mut s = clean_html.replace(['\r', '\n'], " ");
    for tag in [
        "</p>",
        "</div>",
        "</li>",
        "</tr>",
        "</h1>",
        "</h2>",
        "</h3>",
        "</h4>",
        "</h5>",
        "</h6>",
        "</blockquote>",
        "</pre>",
        "<br>",
    ] {
        s = s.replace(tag, &format!("{tag}\n"));
    }
    s = s.replace("</td>", "</td>\t").replace("</th>", "</th>\t");
    text_of(&s)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_everything_executable_or_remote() {
        let dirty = r#"<p onclick="x()">Hi <b>there</b><script>alert(1)</script><img src=x onerror=alert(2)>
            <a href="javascript:alert(3)">a</a><a href="https://ok.dev" onmouseover="y()">ok</a>
            <iframe src="https://evil.dev"></iframe><style>*{background:url(https://evil.dev)}</style>
            <svg onload=alert(4)><use href="x"/></svg><span style="background:url(https://evil.dev)">s</span></p>"#;
        let c = clean(dirty);
        for bad in [
            "script",
            "onclick",
            "onerror",
            "onmouseover",
            "javascript",
            "iframe",
            "evil",
            "svg",
            "alert",
            "style",
            "img",
        ] {
            assert!(!c.contains(bad), "{bad} survived: {c}");
        }
        assert!(c.contains("<b>there</b>") && c.contains("https://ok.dev"));
    }

    #[test]
    fn recognises_real_formatting() {
        assert!(has_formatting(&clean("<b>x</b>")));
        assert!(!has_formatting(&clean(
            "<div><span style='color:red'>x</span></div>"
        )));
        assert_eq!(text_of("<p>a &amp; <b>b</b></p>"), "a & b");
        assert_eq!(
            readable_text(&clean(
                "<h2>Rota</h2><p>Doors at <b>17:30</b><br>Bring ID</p>"
            )),
            "Rota\nDoors at 17:30\nBring ID"
        );
    }
}
