/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The sandbox limits that a new window or nested frame cannot go below (issue #1029).
//!
//! The process of the opener, or of the parent page, states what the new page starts with. The
//! constellation adds to that what it has stored for that page, so that a process that states
//! less gains nothing. An honest process states at least as much, so nothing changes for it.
//!
//! A parent or opener of which there is no record (`None`) gives all the limits, not none. A
//! page that has no parent or opener at all is not asked about here.

use content_security_policy::sandboxing_directive::SandboxingFlagSet;

/// What a parent or opener has, going by what is stored for it.
fn of_record(stored: Option<SandboxingFlagSet>) -> SandboxingFlagSet {
    stored.unwrap_or(SandboxingFlagSet::all())
}

/// The flags of a page in a frame: those stated, and all that the page that embeds it has.
pub(crate) fn of_nested_page(
    parent: Option<SandboxingFlagSet>,
    stated: SandboxingFlagSet,
) -> SandboxingFlagSet {
    stated | of_record(parent)
}

/// Adds the embedding page's flags to both sets that a load into a frame states: those of the
/// load, which choose its event loop and become the document's creation flags, and those of its
/// target, which become the document's active flags.
pub(crate) fn add_to_nested_load(
    parent: Option<SandboxingFlagSet>,
    load: &mut SandboxingFlagSet,
    target: &mut SandboxingFlagSet,
) {
    *load = of_nested_page(parent, *load);
    *target = of_nested_page(parent, *target);
}

/// The flags of a window that a page opened: those stated, and all that the opener has, unless
/// its sandbox does not reach the windows it opens (`allow-popups-to-escape-sandbox`).
/// <https://html.spec.whatwg.org/multipage/#sandbox-propagates-to-auxiliary-browsing-contexts-flag>
pub(crate) fn of_auxiliary_window(
    opener: Option<SandboxingFlagSet>,
    stated: SandboxingFlagSet,
) -> SandboxingFlagSet {
    let opener = of_record(opener);
    if opener.contains(SandboxingFlagSet::SANDBOX_PROPOGATES_TO_AUXILIARY_BROWSING_CONTEXTS_FLAG) {
        stated | opener
    } else {
        stated
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCRIPTS: SandboxingFlagSet = SandboxingFlagSet::SANDBOXED_SCRIPTS_BROWSING_CONTEXT_FLAG;
    const FORMS: SandboxingFlagSet = SandboxingFlagSet::SANDBOXED_FORMS_BROWSING_CONTEXT_FLAG;
    const PROPAGATES: SandboxingFlagSet =
        SandboxingFlagSet::SANDBOX_PROPOGATES_TO_AUXILIARY_BROWSING_CONTEXTS_FLAG;

    #[test]
    fn a_nested_page_has_what_is_stated_and_what_its_parent_has() {
        assert_eq!(
            of_nested_page(Some(SCRIPTS), SandboxingFlagSet::empty()),
            SCRIPTS
        );
        assert_eq!(of_nested_page(Some(SCRIPTS), FORMS), SCRIPTS | FORMS);
    }

    #[test]
    fn a_nested_load_takes_the_parents_flags_into_both_sets() {
        let origin = SandboxingFlagSet::SANDBOXED_ORIGIN_BROWSING_CONTEXT_FLAG;
        let mut load = SandboxingFlagSet::empty();
        let mut target = SandboxingFlagSet::empty();
        add_to_nested_load(Some(origin), &mut load, &mut target);
        assert_eq!(load, origin);
        assert_eq!(target, origin);
    }

    #[test]
    fn a_parent_or_opener_without_a_record_gives_all_flags() {
        let all = SandboxingFlagSet::all();
        assert_eq!(of_nested_page(None, SandboxingFlagSet::empty()), all);
        assert_eq!(of_auxiliary_window(None, SandboxingFlagSet::empty()), all);
    }

    #[test]
    fn a_window_has_what_is_stated_and_what_its_opener_passes_on() {
        let opener = SCRIPTS | PROPAGATES;
        assert_eq!(
            of_auxiliary_window(Some(opener), SandboxingFlagSet::empty()),
            opener
        );
        assert_eq!(of_auxiliary_window(Some(opener), FORMS), opener | FORMS);
    }

    #[test]
    fn a_window_that_escapes_the_sandbox_takes_nothing_from_its_opener() {
        assert_eq!(
            of_auxiliary_window(Some(SCRIPTS), SandboxingFlagSet::empty()),
            SandboxingFlagSet::empty()
        );
        assert_eq!(of_auxiliary_window(Some(SCRIPTS), FORMS), FORMS);
    }
}
