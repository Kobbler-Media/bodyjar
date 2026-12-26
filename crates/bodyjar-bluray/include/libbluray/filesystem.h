/* SPDX-License-Identifier: MIT-0
 *
 * Part of bodyjar. Declares libbluray's interface, so that programs written for
 * it build against this library too. Names, values and layouts have to be the
 * same as libbluray's; the wording is bodyjar's own. */
#ifndef BODYJAR_LIBBLURAY_FILESYSTEM_H
#define BODYJAR_LIBBLURAY_FILESYSTEM_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* An open file. Functions return a negative number on failure. */
typedef struct bd_file_s BD_FILE_H;
struct bd_file_s {
    void *internal; /* the implementation's */

    void (*close)(BD_FILE_H *file);
    int64_t (*seek)(BD_FILE_H *file, int64_t offset, int32_t origin); /* SEEK_SET and so on */
    int64_t (*tell)(BD_FILE_H *file);
    int (*eof)(BD_FILE_H *file);
    int64_t (*read)(BD_FILE_H *file, uint8_t *buf, int64_t size);
    int64_t (*write)(BD_FILE_H *file, const uint8_t *buf, int64_t size);
};

typedef struct {
    char d_name[256];
} BD_DIRENT;

/* An open directory. */
typedef struct bd_dir_s BD_DIR_H;
struct bd_dir_s {
    void *internal; /* the implementation's */

    void (*close)(BD_DIR_H *dir);
    int (*read)(BD_DIR_H *dir, BD_DIRENT *entry); /* 0 while there are entries */
};

typedef BD_FILE_H *(*BD_FILE_OPEN)(const char *path, const char *mode);
typedef BD_DIR_H *(*BD_DIR_OPEN)(const char *path);

/* Replace how bd_open_disc() reaches files. NULL restores the default. They
 * return the function that was in use. */
BD_FILE_OPEN bd_register_file(BD_FILE_OPEN open);
BD_DIR_OPEN bd_register_dir(BD_DIR_OPEN open);

#ifdef __cplusplus
}
#endif

#endif
