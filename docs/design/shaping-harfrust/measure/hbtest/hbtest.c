/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* Shapes texts with the HarfBuzz it is linked with and prints the glyphs in the form
 * of hb-shape: glyph=cluster@x_advance,y_advance+x_offset,y_offset, in font units.
 * Used with a HarfBuzz built from a release tarball (see build_hbtest.sh) to say what a
 * given HarfBuzz version does with a font, without Servo and without HarfRust.
 *
 * Usage: [HB_SCALE=N] [HB_VARIATIONS=wght=700] hbtest FONT.ttf TEXT [FEATURE ...]
 * (a feature as in hb-shape: kern, -kern, liga=0) */

#include <hb.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(int argc, char **argv) {
    if (argc < 3) {
        fprintf(stderr, "usage: hbtest FONT.ttf TEXT [FEATURE ...]\n");
        return 2;
    }
    hb_blob_t *blob = hb_blob_create_from_file(argv[1]);
    hb_face_t *face = hb_face_create(blob, 0);
    hb_font_t *font = hb_font_create(face);
    /* HB_SCALE=N sets the font's scale to N (Servo uses the size in pixels times 65536, a
     * 16.16 fixed point number); without it the font's own units per em apply. */
    const char *scale = getenv("HB_SCALE");
    if (scale) hb_font_set_scale(font, atoi(scale), atoi(scale));
    /* HB_VARIATIONS="wght=700" sets one variation axis of a variable font. */
    const char *variations = getenv("HB_VARIATIONS");
    if (variations) {
        hb_variation_t variation;
        if (hb_variation_from_string(variations, -1, &variation)) hb_font_set_variations(font, &variation, 1);
    }
    hb_buffer_t *buffer = hb_buffer_create();
    hb_buffer_add_utf8(buffer, argv[2], -1, 0, -1);
    hb_buffer_set_cluster_level(buffer, HB_BUFFER_CLUSTER_LEVEL_MONOTONE_CHARACTERS);
    hb_buffer_guess_segment_properties(buffer);
    hb_feature_t features[16];
    unsigned count = 0;
    for (int i = 3; i < argc && count < 16; i++) {
        if (hb_feature_from_string(argv[i], -1, &features[count])) count++;
    }
    hb_shape(font, buffer, features, count);
    unsigned n;
    hb_glyph_info_t *info = hb_buffer_get_glyph_infos(buffer, &n);
    hb_glyph_position_t *pos = hb_buffer_get_glyph_positions(buffer, &n);
    printf("HarfBuzz %s [", hb_version_string());
    for (unsigned i = 0; i < n; i++) {
        printf("%s%u=%u@%d,%d+%d,%d", i ? "|" : "", info[i].codepoint, info[i].cluster, pos[i].x_advance,
               pos[i].y_advance, pos[i].x_offset, pos[i].y_offset);
    }
    printf("]\n");
    hb_buffer_destroy(buffer);
    hb_font_destroy(font);
    hb_face_destroy(face);
    hb_blob_destroy(blob);
    return 0;
}
