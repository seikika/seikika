//! Markdown formatting shared by reports and compiled guidance.

use crate::manifest::Link;

/// Markdown inline code that survives backticks in the text: a fence one longer than the longest
/// run inside, padded with spaces when the text starts or ends with a backtick (CommonMark 6.1).
pub fn inline_code(text: &str) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest + 1);
    let pad = if text.starts_with('`') || text.ends_with('`') {
        " "
    } else {
        ""
    };
    format!("{fence}{pad}{text}{pad}{fence}")
}

/// Format a group of titled links.
pub fn md_links(links: &[Link]) -> String {
    links
        .iter()
        .map(|l| format!("[{}]({})", l.title.replace(['[', ']', '|'], ""), l.url))
        .collect::<Vec<_>>()
        .join(", ")
}
