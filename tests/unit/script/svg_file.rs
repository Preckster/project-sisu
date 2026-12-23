/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use script::test::svg_file::source_of_elements;

#[test]
fn short_entities_are_read() {
    let file = r#"<!DOCTYPE svg [<!ENTITY ns "http://www.w3.org/2000/svg"><!ENTITY st0 "fill:red">]>
        <svg xmlns="&ns;"><path id="a" style="&st0;"/></svg>"#;
    let source = source_of_elements(file, ["a"]).expect("This file is read");
    assert_eq!(source, r#"<path id="svg-file-0" style="fill:red"></path>"#);
}

#[test]
fn a_file_whose_entities_fill_the_memory_is_refused() {
    // Well-formed, 32 MB with its entities.
    let file = format!(
        r#"<!DOCTYPE svg [<!ENTITY a "{}">]><svg xmlns="http://www.w3.org/2000/svg">{}</svg>"#,
        "x".repeat(32_000),
        r#"<g id="a" class="&a;"/>"#.repeat(1000)
    );
    assert!(source_of_elements(&file, ["a"]).is_none());
}

#[test]
fn a_long_attribute_is_not_written_without_end() {
    const LEVELS: usize = 100;
    let mut file = String::from(r#"<svg xmlns="http://www.w3.org/2000/svg">"#);
    let ids: Vec<_> = (0..LEVELS).map(|level| format!("level-{level}")).collect();
    for id in &ids {
        file.push_str(&format!(r#"<g id="{id}">"#));
    }
    file.push_str(&format!(r#"<path d="{}"/>"#, "M0,0".repeat(50_000)));
    file.push_str(&"</g>".repeat(LEVELS));
    file.push_str("</svg>");

    let source = |count: usize| {
        source_of_elements(&file, ids[..count].iter().map(String::as_str))
            .expect("This file is read")
    };
    assert!(source(10).len() > 2_000_000);
    // These would be 20 MB.
    assert_eq!(source(LEVELS), "");
}
