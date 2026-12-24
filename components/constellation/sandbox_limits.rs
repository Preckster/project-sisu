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

use content_security_policy::sandboxing_directive::SandboxingFlagSet;

/// The flags of a page in a frame: those stated, and all that the page that embeds it has.
pub(crate) fn of_nested_page(
    parent: SandboxingFlagSet,
    stated: SandboxingFlagSet,
) -> SandboxingFlagSet {
    stated | parent
}

/// The flags of a window that a page opened: those stated, and all that the opener has, unless
/// its sandbox does not reach the windows it opens (`allow-popups-to-escape-sandbox`).
/// <https://html.spec.whatwg.org/multipage/#sandbox-propagates-to-auxiliary-browsing-contexts-flag>
pub(crate) fn of_auxiliary_window(
    opener: SandboxingFlagSet,
    stated: SandboxingFlagSet,
) -> SandboxingFlagSet {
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
            of_nested_page(SCRIPTS, SandboxingFlagSet::empty()),
            SCRIPTS
        );
        assert_eq!(of_nested_page(SCRIPTS, FORMS), SCRIPTS | FORMS);
    }

    #[test]
    fn a_window_has_what_is_stated_and_what_its_opener_passes_on() {
        let opener = SCRIPTS | PROPAGATES;
        assert_eq!(
            of_auxiliary_window(opener, SandboxingFlagSet::empty()),
            opener
        );
        assert_eq!(of_auxiliary_window(opener, FORMS), opener | FORMS);
    }

    #[test]
    fn a_window_that_escapes_the_sandbox_takes_nothing_from_its_opener() {
        assert_eq!(
            of_auxiliary_window(SCRIPTS, SandboxingFlagSet::empty()),
            SandboxingFlagSet::empty()
        );
        assert_eq!(of_auxiliary_window(SCRIPTS, FORMS), FORMS);
    }
}
