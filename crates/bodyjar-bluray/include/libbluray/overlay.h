/* SPDX-License-Identifier: MIT-0
 *
 * Part of bodyjar. Declares libbluray's interface, so that programs written for
 * it build against this library too. Names, values and layouts have to be the
 * same as libbluray's; the wording is bodyjar's own. */
#ifndef BODYJAR_LIBBLURAY_OVERLAY_H
#define BODYJAR_LIBBLURAY_OVERLAY_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define BD_OVERLAY_INTERFACE_VERSION 3

typedef enum {
    BD_OVERLAY_PG = 0, /* subtitles */
    BD_OVERLAY_IG = 1, /* menus, HDMV and BD-J */
    BD_OVERLAY_BG = 2
} bd_overlay_plane_e;

/* Changes take effect with FLUSH. */
typedef enum {
    BD_OVERLAY_INIT = 0,  /* opens a plane of size w, h */
    BD_OVERLAY_CLOSE = 1, /* the plane is gone */
    BD_OVERLAY_CLEAR = 2, /* empties the plane */
    BD_OVERLAY_DRAW = 3,  /* shows a picture at x, y */
    BD_OVERLAY_WIPE = 4,  /* empties an area */
    BD_OVERLAY_HIDE = 5,  /* empties the plane until something is drawn */
    BD_OVERLAY_FLUSH = 6
} bd_overlay_cmd_e;

/* Limited-range YCbCr; T is the opacity. */
typedef struct bd_pg_palette_entry_s {
    uint8_t Y;
    uint8_t Cr;
    uint8_t Cb;
    uint8_t T;
} BD_PG_PALETTE_ENTRY;

/* A run of pixels. The runs of a row add up to its width, and are followed by
 * one of length 0. */
typedef struct bd_pg_rle_elem_s {
    uint16_t len;
    uint16_t color; /* index into the palette */
} BD_PG_RLE_ELEM;

typedef struct bd_overlay_s {
    int64_t pts;   /* when to show it (90 kHz), or -1 for at once */
    uint8_t plane; /* bd_overlay_plane_e */
    uint8_t cmd;   /* bd_overlay_cmd_e */
    uint8_t palette_update_flag;
    uint16_t x;
    uint16_t y;
    uint16_t w;
    uint16_t h;
    const BD_PG_PALETTE_ENTRY *palette; /* 256 entries, valid during the call */
    const BD_PG_RLE_ELEM *img;          /* valid during the call, or as below */
} BD_OVERLAY;

/* Keep BD_OVERLAY.img beyond the callback, and let go of it. */
const void *bd_refcnt_inc(const void *object);
void bd_refcnt_dec(const void *object);

typedef enum {
    BD_ARGB_OVERLAY_INIT = 0,  /* opens the plane with size w, h */
    BD_ARGB_OVERLAY_CLOSE = 1, /* the plane is gone */
    BD_ARGB_OVERLAY_DRAW = 3,  /* replaces the pixels of an area */
    BD_ARGB_OVERLAY_FLUSH = 6
} bd_argb_overlay_cmd_e;

typedef struct bd_argb_overlay_s {
    int64_t pts;   /* always -1 */
    uint8_t plane; /* bd_overlay_plane_e */
    uint8_t cmd;   /* bd_argb_overlay_cmd_e */
    uint16_t x;
    uint16_t y;
    uint16_t w;
    uint16_t h;
    uint16_t stride;      /* pixels from one row to the next */
    const uint32_t *argb; /* 0xAARRGGBB, straight alpha, valid during the call */
} BD_ARGB_OVERLAY;

/* Memory of the application's that BD-J graphics are copied into, if it is at
 * least as large as the plane. */
typedef struct bd_argb_buffer_s {
    void (*lock)(struct bd_argb_buffer_s *);   /* optional */
    void (*unlock)(struct bd_argb_buffer_s *); /* optional */
    uint32_t *buf[6];                          /* by plane; NULL where unused */
    int width;
    int height;
    struct {
        uint16_t x0;
        uint16_t y0;
        uint16_t x1;
        uint16_t y1;
    } dirty[3]; /* the area drawn last, corners included */
} BD_ARGB_BUFFER;

#ifdef __cplusplus
}
#endif

#endif
