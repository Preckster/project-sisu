// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

onconnect = (event) => {
  const port = event.ports[0];
  port.onmessage = () => {
    port.postMessage("answered, 6 x 7 = " + 6 * 7);
  };
};
