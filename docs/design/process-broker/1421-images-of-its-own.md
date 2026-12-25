<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The images of a display list are its process's own (#1421)

Check 18 of [the first process checks what a content process asks for](../process-broker.md).

A display list names an image by a key in four places: an image, a repeating image, a border made of an image, and the mask of a clip. The keys of a window are one series of numbers for every process that holds a page of it, so a process could name the image of another process's page and have it drawn in its own.

**What the process may name.** Every key that the first process gave it, which [the record of the images](953-images.md) has already. A canvas, a WebGL context and a video draw under keys that their process was given and passed on. What became of the image does not matter: a list can name a key whose image is not there yet, or one that was deleted while the list was on its way, and painting draws nothing for it. A deleted key is forgotten after `MOST_DELETED_IMAGES` further deletions.

**What the gate does.** A list that names any other key is [not a whole list](1014-whole-display-lists.md): it is refused and counted, and painting gets none of it. Layout makes no such list, so nothing is taken out and passed on, as is done for text: a mask that is taken out would leave the clips and chains that follow it with the wrong numbers.

Tests: `check_18_a_list_names_only_the_images_of_its_process` (`preck/broker/src/display_list/tests.rs`, each of the four places), `check_18_a_display_list_names_only_the_images_of_its_process` (`preck/broker/tests/display_list.rs`, the keys of the process, of another and of none); honest pages in `components/servo/tests/multiprocess/images_of_its_own.rs`.
