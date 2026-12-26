/* SPDX-License-Identifier: MIT-0
 *
 * Part of bodyjar. Declares libbluray's interface, so that programs written for
 * it build against this library too. Names, values and layouts have to be the
 * same as libbluray's; the wording is bodyjar's own. */
#ifndef BODYJAR_LIBBLURAY_VERSION_H
#define BODYJAR_LIBBLURAY_VERSION_H

/* The libbluray release whose interface these headers declare. */
#define BLURAY_VERSION_CODE(major, minor, micro) \
    (100 * (100 * (major) + (minor)) + (micro))

#define BLURAY_VERSION_MAJOR 1
#define BLURAY_VERSION_MINOR 5
#define BLURAY_VERSION_MICRO 1
#define BLURAY_VERSION_STRING "1.5.1"

#define BLURAY_VERSION \
    BLURAY_VERSION_CODE(BLURAY_VERSION_MAJOR, BLURAY_VERSION_MINOR, BLURAY_VERSION_MICRO)

#endif
