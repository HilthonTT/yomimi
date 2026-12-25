//! Reads the text out of ASS subtitle lines, for places that can't draw their styling.

#[derive(Clone, Debug, PartialEq)]
pub struct AssLine {
    pub start: f64,
    pub end: f64,
    pub text: String,
    /// Placed somewhere on the picture, like the translation of a sign.
    pub placed: bool,
}

fn parse_time(s: &str) -> Option<f64> {
    s.trim().split(':').try_fold(0.0, |total, part| {
        Some(total * 60.0 + part.parse::<f64>().ok()?)
    })
}

fn is_drawing(tags: &str) -> bool {
    tags.split('\\').any(|t| {
        t.strip_prefix('p')
            .is_some_and(|n| n.starts_with(|c: char| ('1'..='9').contains(&c)))
    })
}

impl AssLine {
    /// The text of a `Dialogue:` line. None for drawings and empty lines.
    pub fn parse(line: &str) -> Option<Self> {
        let mut fields = line.strip_prefix("Dialogue:")?.splitn(10, ',').skip(1);
        let (start, end) = (parse_time(fields.next()?)?, parse_time(fields.next()?)?);
        let mut rest = fields.nth(6)?;
        let mut text = String::with_capacity(rest.len());
        let mut placed = false;
        while let Some((before, after)) = rest.split_once('{') {
            let Some((tags, after)) = after.split_once('}') else {
                break;
            };
            if is_drawing(tags) {
                return None;
            }
            placed |= tags.contains("\\pos(") || tags.contains("\\move(");
            text.push_str(before);
            rest = after;
        }
        text.push_str(rest);
        let text = text
            .replace("\\N", "\n")
            .replace("\\n", " ")
            .replace("\\h", " ");
        let text = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        (!text.is_empty()).then_some(Self {
            start,
            end,
            text,
            placed,
        })
    }
}

/// Whether placed lines are extras to leave out. Subtitles made from TV captions place every line,
/// so there they are the dialogue.
pub fn placed_are_signs(lines: &[AssLine]) -> bool {
    let plain = lines.iter().filter(|l| !l.placed).count();
    plain >= 100 || plain * 2 >= lines.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_the_text() {
        let parse = AssLine::parse;
        let l = parse(r"Dialogue: 0,0:01:02.50,1:00:04.00,Default,,0,0,0,,{\i1\an8}Well,{\i0} hello\Nthere\hyou {\pub}").unwrap();
        assert_eq!(
            (l.start, l.end, l.text.as_str(), l.placed),
            (62.5, 3604.0, "Well, hello\nthere you", false)
        );
        assert!(
            parse(r"Dialogue: 0,0:00:01.00,0:00:02.00,S,,0,0,0,,{\pos(1,2)}SHOP")
                .unwrap()
                .placed
        );
        assert_eq!(
            parse(r"Dialogue: 0,0:00:01.00,0:00:02.00,S,,0,0,0,,{\an7\p1}m 0 0 l 5 5"),
            None
        );
        assert_eq!(
            parse(r"Dialogue: 0,0:00:01.00,0:00:02.00,S,,0,0,0,,{\an7}\N "),
            None
        );
        assert_eq!(parse("Dialogue: 0,0:00:01.00"), None);
        assert_eq!(
            parse("Dialogue: 0,0:00:01.00,0:00:02.00,S,,0,0,0,,a { b")
                .unwrap()
                .text,
            "a { b"
        );
    }
}
