/* SPDX-License-Identifier: MIT-0
 *
 * Part of bodyjar. Declares libbluray's interface, so that programs written for
 * it build against this library too. Names, values and layouts have to be the
 * same as libbluray's; the wording is bodyjar's own. */
#ifndef BODYJAR_LIBBLURAY_META_DATA_H
#define BODYJAR_LIBBLURAY_META_DATA_H

#include <stdint.h>

/* A cover image; read it with bd_get_meta_file(). */
typedef struct meta_thumbnail {
    char *path;
    uint32_t xres; /* 0 if unknown */
    uint32_t yres;
} META_THUMBNAIL;

typedef struct meta_title {
    uint32_t title_number;
    char *title_name;
} META_TITLE;

/* The disc library entry in one language. */
typedef struct meta_dl {
    char language_code[4]; /* ISO 639-2 */
    char *filename;
    char *di_name; /* the disc's name */
    char *di_alternative;
    uint8_t di_num_sets;
    uint8_t di_set_number;
    uint32_t toc_count;
    META_TITLE *toc_entries;
    uint8_t thumb_count;
    META_THUMBNAIL *thumbnails;
} META_DL;

#endif
