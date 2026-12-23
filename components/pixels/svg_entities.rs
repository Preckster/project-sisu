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

/// The largest number of bytes that the entities of a file may add to it.
///
/// An old drawing with 50,000 shapes that each take their style from an entity of 300 bytes stays
/// below this.
pub const MAX_ENTITY_GROWTH: usize = 16 * 1024 * 1024;

/// How many entities one reference in the content of a file stands for at most, itself included.
/// `roxmltree` gives up at more than 255 references inside of one.
const MAX_ENTITIES_IN_REFERENCE: usize = 256;

/// Whether the entities of an SVG file cannot add more than [`MAX_ENTITY_GROWTH`] to it. To be asked
/// before the file is parsed. The source is in UTF-8.
pub fn svg_entities_are_within_limit(source: &[u8]) -> bool {
    svg_entity_growth(source) <= MAX_ENTITY_GROWTH
}

/// The number of bytes that the entities of a file add to it at most. This is never too small, but
/// it can be too large: it takes each entity to be as long as the longest one, and does not know
/// comments.
pub fn svg_entity_growth(source: &[u8]) -> usize {
    const DECLARATION: &[u8] = b"<!ENTITY";
    let mut longest = 0;
    let mut has_nested = false;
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
        let quote = declaration[start];
        let value = &declaration[start + 1..];
        let end = value.iter().position(|byte| *byte == quote);
        let value = &value[..end.unwrap_or(value.len())];
        longest = longest.max(value.len());
        has_nested |= entity_references(value) > 0;
    }
    if longest == 0 {
        return 0;
    }
    let entities_in_reference = if has_nested {
        MAX_ENTITIES_IN_REFERENCE
    } else {
        1
    };
    entity_references(source)
        .saturating_mul(entities_in_reference)
        .saturating_mul(longest)
}

/// The number of references to entities that the file itself declares.
fn entity_references(source: &[u8]) -> usize {
    const CHARACTERS: [&[u8]; 6] = [b"#", b"amp;", b"lt;", b"gt;", b"quot;", b"apos;"];
    source
        .iter()
        .enumerate()
        .filter(|(_, byte)| **byte == b'&')
        .filter(|(start, _)| {
            let name = &source[start + 1..];
            !CHARACTERS
                .iter()
                .any(|character| name.starts_with(character))
        })
        .count()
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
    fn broken_declarations_come_to_an_end() {
        let source = "<!ENTITY".repeat(200_000);
        assert_eq!(svg_entity_growth(source.as_bytes()), 0);
        assert_eq!(svg_entity_growth(b"<!ENTITY a \"xyz&a;"), 6 * 256);
    }
}
