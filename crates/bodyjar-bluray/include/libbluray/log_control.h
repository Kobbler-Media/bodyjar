/* SPDX-License-Identifier: MIT-0
 *
 * Part of bodyjar. Declares libbluray's interface, so that programs written for
 * it build against this library too. Names, values and layouts have to be the
 * same as libbluray's; the wording is bodyjar's own. */
#ifndef BODYJAR_LIBBLURAY_LOG_CONTROL_H
#define BODYJAR_LIBBLURAY_LOG_CONTROL_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* What to log. This library uses DBG_CRIT, DBG_BLURAY and DBG_BDJ (what BD-J
 * titles print); the others are accepted and ignored. */
typedef enum debug_mask_enum {
    DBG_RESERVED = 0x00001,
    DBG_CONFIGFILE = 0x00002,
    DBG_FILE = 0x00004,
    DBG_AACS = 0x00008,
    DBG_MKB = 0x00010,
    DBG_MMC = 0x00020,
    DBG_BLURAY = 0x00040,
    DBG_DIR = 0x00080,
    DBG_NAV = 0x00100,
    DBG_BDPLUS = 0x00200,
    DBG_DLX = 0x00400,
    DBG_CRIT = 0x00800, /* the default */
    DBG_HDMV = 0x01000,
    DBG_BDJ = 0x02000,
    DBG_STREAM = 0x04000,
    DBG_GC = 0x08000,
    DBG_DECODE = 0x10000,
    DBG_JNI = 0x20000
} debug_mask_t;

typedef void (*BD_LOG_FUNC)(const char *message);

/* Receives messages instead of stderr, from any thread. NULL restores stderr. */
void bd_set_debug_handler(BD_LOG_FUNC handler);

/* The BD_DEBUG_MASK environment variable sets the initial mask. */
void bd_set_debug_mask(uint32_t mask);
uint32_t bd_get_debug_mask(void);

#ifdef __cplusplus
}
#endif

#endif
