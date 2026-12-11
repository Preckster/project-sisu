/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* Times the HarfBuzz it is linked with on the texts of preck-shaping-bench, in the same way
 * and with the same output lines, so that a HarfBuzz built from a release tarball (see
 * build_hbbench.sh) can be put next to HarfRust and next to the HarfBuzz in harfbuzz-sys.
 *
 * Usage: hbbench CASES_DIR [--mode warm|cold|plan|both|all] [--reps N] [--ms M] [--only TEXT] [--label L]
 *
 * CASES_DIR is the directory that `preck-shaping-bench --write-cases` wrote.
 * The output is one line for each sample, tab separated:
 * label, library, mode, text, group, rep, ns per call, glyphs, characters. */

#include <hb.h>
#include <hb-ot.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#define SCALE (16 * 65536) /* 16 px in 16.16 fixed point, as Servo passes it */
#define MAX_CASES 64

struct workload {
    char name[96], group[16], font[512], script[8], dir[4], lang[16], features[128], file[512];
    char *text;
    size_t length, characters;
    char *font_data;
    size_t font_length;
    hb_feature_t features_parsed[16];
    unsigned feature_count;
};

struct shaper {
    hb_face_t *face;
    hb_font_t *font;
};

static volatile long sink;

static double now_ns(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return ts.tv_sec * 1e9 + ts.tv_nsec;
}

static char *read_file(const char *path, size_t *length) {
    FILE *f = fopen(path, "rb");
    if (!f) {
        fprintf(stderr, "cannot read %s\n", path);
        exit(1);
    }
    fseek(f, 0, SEEK_END);
    long size = ftell(f);
    fseek(f, 0, SEEK_SET);
    char *data = malloc(size + 1);
    if (fread(data, 1, size, f) != (size_t)size) exit(1);
    data[size] = 0;
    fclose(f);
    *length = size;
    return data;
}

static void make_shaper(const struct workload *w, struct shaper *s) {
    hb_blob_t *blob = hb_blob_create(w->font_data, w->font_length, HB_MEMORY_MODE_READONLY, NULL, NULL);
    s->face = hb_face_create(blob, 0);
    hb_blob_destroy(blob);
    s->font = hb_font_create(s->face);
    hb_ot_font_set_funcs(s->font);
    hb_font_set_scale(s->font, SCALE, SCALE);
}

static void free_shaper(struct shaper *s) {
    hb_font_destroy(s->font);
    hb_face_destroy(s->face);
}

static unsigned shape(const struct workload *w, const struct shaper *s) {
    hb_buffer_t *buffer = hb_buffer_create();
    hb_buffer_set_cluster_level(buffer, HB_BUFFER_CLUSTER_LEVEL_MONOTONE_CHARACTERS);
    hb_buffer_set_direction(buffer, strcmp(w->dir, "rtl") == 0 ? HB_DIRECTION_RTL : HB_DIRECTION_LTR);
    hb_buffer_set_script(buffer, hb_script_from_string(w->script, -1));
    hb_buffer_add_utf8(buffer, w->text, (int)w->length, 0, (int)w->length);
    if (strcmp(w->lang, "-") != 0) hb_buffer_set_language(buffer, hb_language_from_string(w->lang, -1));
    hb_shape(s->font, buffer, w->features_parsed, w->feature_count);
    unsigned n, m;
    hb_buffer_get_glyph_infos(buffer, &n);
    hb_glyph_position_t *pos = hb_buffer_get_glyph_positions(buffer, &m);
    long advance = 0;
    for (unsigned i = 0; i < m; i++) advance += pos[i].x_advance;
    sink += advance;
    hb_buffer_destroy(buffer);
    return n;
}

static unsigned make_plan(const struct workload *w, const struct shaper *s) {
    hb_segment_properties_t props = HB_SEGMENT_PROPERTIES_DEFAULT;
    props.direction = strcmp(w->dir, "rtl") == 0 ? HB_DIRECTION_RTL : HB_DIRECTION_LTR;
    props.script = hb_script_from_string(w->script, -1);
    if (strcmp(w->lang, "-") != 0) props.language = hb_language_from_string(w->lang, -1);
    hb_shape_plan_t *plan = hb_shape_plan_create(s->face, &props, w->features_parsed, w->feature_count, NULL);
    sink += (long)(size_t)plan;
    hb_shape_plan_destroy(plan);
    return 1;
}

/* One call, as the mode says: warm uses the shaper made once, cold makes it each time, plan makes only
 * the shape plan each time. */
static unsigned run(const struct workload *w, const struct shaper *warm, int cold) {
    if (cold == 2) return make_plan(w, warm);
    if (!cold) return shape(w, warm);
    struct shaper s;
    make_shaper(w, &s);
    unsigned n = shape(w, &s);
    free_shaper(&s);
    return n;
}

static double per_call(const struct workload *w, const struct shaper *warm, int cold, unsigned long calls) {
    double start = now_ns();
    for (unsigned long i = 0; i < calls; i++) sink += run(w, warm, cold);
    return (now_ns() - start) / (double)calls;
}

static unsigned long calibrate(const struct workload *w, const struct shaper *warm, int cold, long target_ms) {
    double target = target_ms * 1e6;
    unsigned long calls = 1;
    for (;;) {
        double each = per_call(w, warm, cold, calls);
        if (each * calls >= target / 8 || calls >= (1ul << 24)) {
            unsigned long n = (unsigned long)(target / each);
            return n ? n : 1;
        }
        calls *= 4;
    }
}

static size_t utf8_characters(const char *text, size_t length) {
    size_t n = 0;
    for (size_t i = 0; i < length; i++)
        if (((unsigned char)text[i] & 0xC0) != 0x80) n++;
    return n;
}

int main(int argc, char **argv) {
    if (argc < 2) {
        fprintf(stderr, "usage: hbbench CASES_DIR [--mode warm|cold|plan|both|all] [--reps N] [--ms M] [--only TEXT] [--label L]\n");
        return 2;
    }
    const char *mode = "both", *only = NULL, *label = "hbbench";
    int reps = 7;
    long ms = 100;
    for (int i = 2; i + 1 < argc; i += 2) {
        if (!strcmp(argv[i], "--mode")) mode = argv[i + 1];
        else if (!strcmp(argv[i], "--reps")) reps = atoi(argv[i + 1]);
        else if (!strcmp(argv[i], "--ms")) ms = atol(argv[i + 1]);
        else if (!strcmp(argv[i], "--only")) only = argv[i + 1];
        else if (!strcmp(argv[i], "--label")) label = argv[i + 1];
        else {
            fprintf(stderr, "unknown argument %s\n", argv[i]);
            return 2;
        }
    }

    char path[600];
    snprintf(path, sizeof path, "%s/cases.tsv", argv[1]);
    FILE *tsv = fopen(path, "r");
    if (!tsv) {
        fprintf(stderr, "cannot read %s\n", path);
        return 1;
    }
    static struct workload cases[MAX_CASES];
    int count = 0;
    char line[2048];
    while (count < MAX_CASES && fgets(line, sizeof line, tsv)) {
        struct workload *w = &cases[count];
        line[strcspn(line, "\r\n")] = 0;
        if (sscanf(line, "%95[^\t]\t%15[^\t]\t%511[^\t]\t%7[^\t]\t%3[^\t]\t%15[^\t]\t%127[^\t]\t%511[^\t]", w->name,
                   w->group, w->font, w->script, w->dir, w->lang, w->features, w->file) != 8) {
            fprintf(stderr, "bad line: %s\n", line);
            return 1;
        }
        w->text = read_file(w->file, &w->length);
        w->characters = utf8_characters(w->text, w->length);
        w->font_data = read_file(w->font, &w->font_length);
        if (strcmp(w->features, "-") != 0) {
            char copy[128];
            strcpy(copy, w->features);
            for (char *f = strtok(copy, ","); f && w->feature_count < 16; f = strtok(NULL, ",")) {
                if (!hb_feature_from_string(f, -1, &w->features_parsed[w->feature_count])) {
                    fprintf(stderr, "bad feature %s\n", f);
                    return 1;
                }
                w->feature_count++;
            }
        }
        count++;
    }
    fclose(tsv);

    char library[64];
    snprintf(library, sizeof library, "harfbuzz-%s", hb_version_string());
    fprintf(stderr, "hbbench: %s, %d samples of about %ld ms\n", library, reps, ms);
    for (int c = 0; c < count; c++) {
        struct workload *w = &cases[c];
        if (only && !strstr(w->name, only)) continue;
        for (int cold = 0; cold < 3; cold++) {
            const char *mode_name = cold == 2 ? "plan" : cold ? "cold" : "warm";
            int wanted = !strcmp(mode, mode_name) || (!strcmp(mode, "both") && cold < 2) || !strcmp(mode, "all");
            if (!wanted) continue;
            struct shaper warm;
            make_shaper(w, &warm);
            for (int i = 0; i < 3; i++) sink += run(w, &warm, cold);
            unsigned long calls = calibrate(w, &warm, cold, ms);
            unsigned glyphs = run(w, &warm, cold);
            for (int rep = 0; rep < reps; rep++) {
                double ns = per_call(w, &warm, cold, calls);
                printf("%s\t%s\t%s\t%s\t%s\t%d\t%.1f\t%u\t%zu\n", label, library, mode_name, w->name, w->group, rep, ns,
                       glyphs, w->characters);
            }
            free_shaper(&warm);
        }
    }
    return 0;
}
