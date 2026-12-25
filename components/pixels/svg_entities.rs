/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A limit on what the entities of an SVG file can grow to.
//!
//! Drawing programs write short entities into their files, for namespaces and styles, so a file with
//! a document type cannot be refused as such. The parser, `roxmltree`, limits how deep entities are
//! nested, but not how often a long one is used: a file of 160 kB can become 500 MB in memory.

use std::collections::HashMap;

/// The largest number of bytes that the entities of a file may add to it.
///
/// An old drawing with 50,000 shapes that each take their style from an entity of 300 bytes stays
/// below this.
pub const MAX_ENTITY_GROWTH: usize = 16 * 1024 * 1024;

/// How deep entities may be nested. `roxmltree` gives up beyond this.
const MAX_ENTITY_DEPTH: usize = 10;

/// Whether the entities of an SVG file cannot add more than [`MAX_ENTITY_GROWTH`] to it. To be asked
/// before the file is parsed. The source is in UTF-8.
pub fn svg_entities_are_within_limit(source: &[u8]) -> bool {
    svg_entity_growth(source) <= MAX_ENTITY_GROWTH
}

/// The number of bytes that the entities of a file add to it at most. This is never too small, but
/// it can be a little too large: it does not know comments, and counts what is declared in them and
/// what the declarations themselves refer to. It is `usize::MAX` if entities are nested too deeply.
pub fn svg_entity_growth(source: &[u8]) -> usize {
    let mut entities = Entities::new(source);
    if entities.values.is_empty() {
        return 0;
    }
    entities.growth_of_references(source, 0)
}

/// The entities that a file declares.
struct Entities<'a> {
    /// The values of each name. There can be several, and one of them can be in a comment.
    values: HashMap<&'a [u8], Vec<&'a [u8]>>,
    /// The length of an entity with all that it refers to, once it is known.
    lengths: HashMap<&'a [u8], usize>,
}

impl<'a> Entities<'a> {
    fn new(source: &'a [u8]) -> Self {
        const DECLARATION: &[u8] = b"<!ENTITY";
        let mut values: HashMap<_, Vec<_>> = HashMap::new();
        for (start, _) in source.iter().enumerate().filter(|(_, byte)| **byte == b'<') {
            let Some(declaration) = source[start..].strip_prefix(DECLARATION) else {
                continue;
            };
            // There is no `<` before the value. Without this stop, very many declarations without a
            // value would each be read to the end of the file.
            let Some(start) = declaration
                .iter()
                .position(|byte| matches!(byte, b'"' | b'\'' | b'<'))
                .filter(|start| declaration[*start] != b'<')
            else {
                continue;
            };
            // `roxmltree` keeps a parameter entity (`<!ENTITY % a "...">`) like any other.
            let name = declaration[..start]
                .split(|byte| byte.is_ascii_whitespace() || *byte == b'%')
                .find(|name| !name.is_empty())
                .unwrap_or_default();
            let quote = declaration[start];
            let value = &declaration[start + 1..];
            let end = value.iter().position(|byte| *byte == quote);
            let value = &value[..end.unwrap_or(value.len())];
            values.entry(name).or_default().push(value);
        }
        Self {
            values,
            lengths: HashMap::new(),
        }
    }

    /// The length of all that a piece of the file refers to.
    fn growth_of_references(&mut self, text: &'a [u8], depth: usize) -> usize {
        let mut growth: usize = 0;
        for (start, _) in text.iter().enumerate().filter(|(_, byte)| **byte == b'&') {
            let name = &text[start + 1..];
            let end = name
                .iter()
                .position(|byte| matches!(byte, b';' | b'&' | b'<' | b'"' | b'\''));
            let name = &name[..end.unwrap_or(name.len())];
            // Characters such as `&amp;` and `&#10;` are not declared, and add nothing.
            if self.values.contains_key(name) {
                growth = growth.saturating_add(self.length(name, depth + 1));
            }
        }
        growth
    }

    fn length(&mut self, name: &'a [u8], depth: usize) -> usize {
        if let Some(length) = self.lengths.get(name) {
            return *length;
        }
        if depth > MAX_ENTITY_DEPTH {
            return usize::MAX;
        }
        let mut longest = 0;
        for value in self.values.get(name).cloned().unwrap_or_default() {
            let growth = self.growth_of_references(value, depth);
            longest = longest.max(growth.saturating_add(value.len()));
        }
        self.lengths.insert(name, longest);
        longest
    }
}

#[cfg(test)]
mod test {
    use super::{MAX_ENTITY_GROWTH, svg_entities_are_within_limit, svg_entity_growth};

    fn file(declarations: &str, content: &str) -> String {
        format!(
            "<!DOCTYPE svg [{declarations}]><svg xmlns=\"http://www.w3.org/2000/svg\">{content}</svg>"
        )
    }

    #[test]
    fn a_file_without_entities_does_not_grow() {
        let source = file("", &"<text>&amp;&#10;&lt;</text>".repeat(1000));
        assert_eq!(svg_entity_growth(source.as_bytes()), 0);
    }

    #[test]
    fn a_file_of_a_drawing_program_is_within_the_limit() {
        let declarations = "<!ENTITY ns_svg \"http://www.w3.org/2000/svg\">\n\
            <!ENTITY st0 \"fill:none;stroke:#000000;stroke-width:0.5;stroke-linecap:round;\">";
        let shapes = "<path style=\"&st0;\" d=\"M0,0\"/><text>&amp;&#10;</text>".repeat(50_000);
        assert!(svg_entities_are_within_limit(
            file(declarations, &shapes).as_bytes()
        ));
    }

    #[test]
    fn characters_are_not_counted_as_entities() {
        let source = file(
            "<!ENTITY a 'four'>",
            "&a;&a;&amp;&lt;&gt;&quot;&apos;&#38;&#x26;",
        );
        assert_eq!(svg_entity_growth(source.as_bytes()), 8);
    }

    #[test]
    fn a_long_entity_that_is_used_often_is_refused() {
        let declaration = format!("<!ENTITY a \"{}\">", "x".repeat(80_000));
        let source = file(&declaration, &"<g class=\"&a;\"/>".repeat(5_000));
        assert!(source.len() < 170_000);
        assert!(!svg_entities_are_within_limit(source.as_bytes()));
    }

    #[test]
    fn entities_in_entities_are_counted() {
        // These become 20 MB.
        let declarations = format!(
            "<!ENTITY a '{}'><!ENTITY b '{}'>",
            "x".repeat(1000),
            "&a;".repeat(200)
        );
        let source = file(&declarations, &"<g class=\"&b;\"/>".repeat(100));
        assert!(!svg_entities_are_within_limit(source.as_bytes()));
    }

    #[test]
    fn a_comment_does_not_hide_a_declaration() {
        let declarations = format!(
            "<!-- <!ENTITY b \" --><!ENTITY a '{}'>",
            "x".repeat(MAX_ENTITY_GROWTH)
        );
        let source = file(&declarations, "&a;&a;");
        assert!(!svg_entities_are_within_limit(source.as_bytes()));
    }

    #[test]
    fn a_parameter_entity_is_counted_like_any_other() {
        for declaration in ["<!ENTITY % a 'four'>", "<!ENTITY\n%\n a 'four'>"] {
            let source = file(declaration, "&a;&a;");
            assert_eq!(svg_entity_growth(source.as_bytes()), 8, "{declaration}");
        }
    }

    #[test]
    fn broken_declarations_come_to_an_end() {
        let source = "<!ENTITY".repeat(200_000);
        assert_eq!(svg_entity_growth(source.as_bytes()), 0);
        // This one has no end, and so holds a reference to itself.
        assert_eq!(svg_entity_growth(b"<!ENTITY a \"xyz&a;"), usize::MAX);
    }

    #[test]
    fn a_harmless_file_with_an_entity_in_another_is_within_the_limit() {
        // Forty groups written out by hand, about 80 kB.
        let group = format!("<g fill='&c;'>{}</g>", "<path d='M0 0h1v1z'/>".repeat(95));
        let declarations = format!("<!ENTITY c \"red\"><!ENTITY g \"{group}\">");
        let source = file(&declarations, &"<g>&g;</g>".repeat(40));
        // The declaration of `g` refers to `c` too.
        assert_eq!(
            svg_entity_growth(source.as_bytes()),
            40 * (group.len() + 3) + 3
        );
    }

    #[test]
    fn an_entity_that_is_declared_twice_counts_with_the_longer_value() {
        let source = file("<!ENTITY a 'four'><!ENTITY a 'eleven more'>", "&a;");
        assert_eq!(svg_entity_growth(source.as_bytes()), 11);
    }

    #[test]
    fn entities_that_are_nested_too_deeply_are_refused() {
        let nested = |levels: usize| {
            let declarations: String = (1..=levels)
                .map(|level| format!("<!ENTITY a{level} '&a{};'>", level - 1))
                .collect();
            file(
                &format!("<!ENTITY a0 'x'>{declarations}"),
                &format!("&a{levels};"),
            )
        };
        assert!(svg_entities_are_within_limit(nested(5).as_bytes()));
        assert!(!svg_entities_are_within_limit(nested(100_000).as_bytes()));
    }
}
