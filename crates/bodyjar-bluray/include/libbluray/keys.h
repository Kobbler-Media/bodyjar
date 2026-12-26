/* SPDX-License-Identifier: MIT-0
 *
 * Part of bodyjar. Declares libbluray's interface, so that programs written for
 * it build against this library too. Names, values and layouts have to be the
 * same as libbluray's; the wording is bodyjar's own. */
#ifndef BODYJAR_LIBBLURAY_KEYS_H
#define BODYJAR_LIBBLURAY_KEYS_H

/* Remote keys for bd_user_input(). */
typedef enum {
    BD_VK_NONE = 0xffff, /* only updates the position */

    BD_VK_0 = 0,
    BD_VK_1 = 1,
    BD_VK_2 = 2,
    BD_VK_3 = 3,
    BD_VK_4 = 4,
    BD_VK_5 = 5,
    BD_VK_6 = 6,
    BD_VK_7 = 7,
    BD_VK_8 = 8,
    BD_VK_9 = 9,

    BD_VK_ROOT_MENU = 10, /* the disc's top menu */
    BD_VK_POPUP = 11,     /* shows or hides the pop-up menu */
    BD_VK_UP = 12,
    BD_VK_DOWN = 13,
    BD_VK_LEFT = 14,
    BD_VK_RIGHT = 15,
    BD_VK_ENTER = 16,
    BD_VK_MOUSE_ACTIVATE = 17, /* a click where bd_mouse_select() pointed */

    BD_VK_RED = 403,
    BD_VK_GREEN = 404,
    BD_VL_YELLOW = 405,
    BD_VK_BLUE = 406
} bd_vk_key_e;

/* Optional flags for the key code. A key without any is a whole click. Send
 * TYPED again for as long as a key is held. */
#define BD_VK_KEY_PRESSED 0x80000000
#define BD_VK_KEY_TYPED 0x40000000
#define BD_VK_KEY_RELEASED 0x20000000

#endif
