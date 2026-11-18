//! The `Text` helpers the rules used before the mod API merge, over the new component tree. Bring
//! [`TextExt`] into scope to call them on `Text`.

use mod_api::Text;
use mod_api::text::{TextContent, TextStyle};

pub trait TextExt: Sized {
    /// No text.
    fn empty() -> Self;
    /// `s` in the 0xRRGGBB `color`.
    fn colored(s: impl Into<String>, color: u32) -> Self;
    /// The translation of `key`, or `fallback` (a template with `%s` and `%1$s` places for `args`) where the
    /// reader's language has none.
    fn translate_with_fallback(key: &str, fallback: &str, args: &[Text]) -> Self;
    /// The text with its colour set to 0xRRGGBB `color`.
    fn with_color(self, color: u32) -> Self;
    /// The text in bold.
    fn bold(self) -> Self;
    /// The text as plain characters, with each translation's fallback filled in.
    fn plain(&self) -> String;
    /// The text's runs, each with the 0xRRGGBB colour it inherits (`None` for the reader's default).
    fn spans(&self) -> Vec<(String, Option<u32>)>;
}

impl TextExt for Text {
    fn empty() -> Self {
        Text::literal("")
    }

    fn colored(s: impl Into<String>, color: u32) -> Self {
        Text::literal(s).with_color(color)
    }

    fn translate_with_fallback(key: &str, fallback: &str, args: &[Text]) -> Self {
        Text::new(TextContent::Translatable {
            key: key.to_owned(),
            fallback: Some(fallback.to_owned()),
            arguments: args.to_vec(),
        })
    }

    fn with_color(self, color: u32) -> Self {
        let mut style: TextStyle = self.style.clone();
        style.color = Some(format!("#{:06X}", color & 0x00FF_FFFF));
        self.with_style(style)
    }

    fn bold(self) -> Self {
        let mut style: TextStyle = self.style.clone();
        style.bold = Some(true);
        self.with_style(style)
    }

    fn plain(&self) -> String {
        let mut out = String::new();
        push_plain(self, &mut out);
        out
    }

    fn spans(&self) -> Vec<(String, Option<u32>)> {
        let mut out = Vec::new();
        push_spans(self, None, &mut out);
        out
    }
}

fn push_spans(text: &Text, inherited: Option<u32>, out: &mut Vec<(String, Option<u32>)>) {
    let color = text.style.color.as_deref().and_then(hex).or(inherited);
    let run = |s: &str, out: &mut Vec<(String, Option<u32>)>| {
        if !s.is_empty() {
            out.push((s.to_owned(), color));
        }
    };
    match &text.content {
        TextContent::Literal(s) | TextContent::Keybind(s) => run(s, out),
        TextContent::Translatable {
            key,
            fallback,
            arguments,
        } => {
            // The template's own characters take this text's colour, each argument its own.
            for piece in pieces(fallback.as_deref().unwrap_or(key)) {
                match piece {
                    Piece::Literal(s) => run(&s, out),
                    Piece::Argument(i) => {
                        if let Some(arg) = arguments.get(i) {
                            push_spans(arg, color, out);
                        }
                    }
                }
            }
        }
        _ => {}
    }
    for child in &text.children {
        push_spans(child, color, out);
    }
}

fn hex(color: &str) -> Option<u32> {
    u32::from_str_radix(color.strip_prefix('#')?, 16).ok()
}

fn push_plain(text: &Text, out: &mut String) {
    match &text.content {
        TextContent::Literal(s) => out.push_str(s),
        TextContent::Translatable {
            key,
            fallback,
            arguments,
        } => out.push_str(&fill(fallback.as_deref().unwrap_or(key), arguments)),
        TextContent::Keybind(key) => out.push_str(key),
        _ => {}
    }
    for child in &text.children {
        push_plain(child, out);
    }
}

/// A translation template with its places filled: `%s` takes the next argument, `%2$s` the second, `%%` is `%`.
fn fill(template: &str, args: &[Text]) -> String {
    pieces(template)
        .into_iter()
        .map(|piece| match piece {
            Piece::Literal(s) => s,
            Piece::Argument(i) => args.get(i).map(Text::plain).unwrap_or_default(),
        })
        .collect()
}

enum Piece {
    Literal(String),
    Argument(usize),
}

/// A template's literal runs and argument places, in order.
fn pieces(template: &str) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut literal = String::new();
    let mut next = 0;
    let mut rest = template;
    while let Some(at) = rest.find('%') {
        literal.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        if let Some(tail) = after.strip_prefix('%') {
            literal.push('%');
            rest = tail;
            continue;
        }
        let digits = after.chars().take_while(char::is_ascii_digit).count();
        let (index, tail) = match after[digits..].strip_prefix("$s") {
            Some(tail) if digits > 0 => (
                after[..digits]
                    .parse::<usize>()
                    .ok()
                    .and_then(|n| n.checked_sub(1)),
                tail,
            ),
            _ => match after.strip_prefix('s') {
                Some(tail) => {
                    next += 1;
                    (Some(next - 1), tail)
                }
                None => {
                    literal.push('%');
                    rest = after;
                    continue;
                }
            },
        };
        if !literal.is_empty() {
            pieces.push(Piece::Literal(std::mem::take(&mut literal)));
        }
        if let Some(index) = index {
            pieces.push(Piece::Argument(index));
        }
        rest = tail;
    }
    literal.push_str(rest);
    if !literal.is_empty() {
        pieces.push(Piece::Literal(literal));
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_fills_the_fallback() {
        let text = Text::translate_with_fallback(
            "reskilled.x",
            "%s has %2$s%%",
            &[Text::literal("Alex"), Text::literal("50")],
        );
        assert_eq!(text.plain(), "Alex has 50%");
    }

    #[test]
    fn plain_reads_children_and_colour_keeps_text() {
        let text = Text::colored("a", 0xFF5555).append(Text::literal("b"));
        assert_eq!(text.plain(), "ab");
        assert_eq!(text.style.color.as_deref(), Some("#FF5555"));
    }
}
