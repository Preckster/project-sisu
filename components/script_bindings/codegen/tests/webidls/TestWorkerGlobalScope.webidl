/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// A second kind of global (https://html.spec.whatwg.org/multipage/#the-workerglobalscope-common-interface), which a worker is: its own name, exposed as nothing but itself (the interfaces that
// say `Exposed=*` are in it, the ones that say `Exposed=Window` are not). It has no parent, so that the test build
// needs no more than a struct of its own (issue 22 of docs/design/boa-swap/milestone-3.md).
[Global=(Worker,TestWorker), Exposed=TestWorker]
interface TestWorkerGlobalScope {
  readonly attribute DOMString label;
};
