/* SPDX-License-Identifier: MIT-0 */
#ifndef BODYJAR_H
#define BODYJAR_H

/* What this library offers beyond libbluray's interface.
 * Overlay callbacks must not call back into the library: that can deadlock.
 * The background of a BD-J title is drawn on the overlay wherever no film shows;
 * without graphics on it, it counts for BD_EVENT_MENU only while no film plays. */

#include <stdint.h>

#include <libbluray/bluray.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Counts changes to this header. */
#define BODYJAR_INTERFACE_VERSION 2

/* The interface version of the library in use, to compare with the above. */
int bodyjar_interface_version(void);

/* The library's own version, such as "0.1.0". */
const char *bodyjar_version(void);

/* Pointer input, in pixels of the overlay plane. The functions return 1 if
 * something reacted, 0 if nothing did and -1 if no title with menus runs. BD-J
 * titles react later, so for them 1 says that the input was passed on. */

/* A tap or click: selects and activates what is there. */
int bodyjar_tap(BLURAY *bd, uint16_t x, uint16_t y);

/* The pointer moved without a button down. */
int bodyjar_pointer_move(BLURAY *bd, uint16_t x, uint16_t y);

/* A button or finger went down and up. The release activates what the press
 * selected, unless it is somewhere else by then. */
int bodyjar_pointer_press(BLURAY *bd, uint16_t x, uint16_t y);
int bodyjar_pointer_release(BLURAY *bd, uint16_t x, uint16_t y);

/* A place on the overlay plane, in pixels. */
typedef struct {
    int32_t x;
    int32_t y;
    int32_t w;
    int32_t h;
} BODYJAR_RECT;

/* What a pointer did, for BD-J menus. */
enum {
    BODYJAR_POINTER_MOVE = 0, /* with or without a button or finger down */
    BODYJAR_POINTER_DOWN = 1,
    BODYJAR_POINTER_UP = 2,
    BODYJAR_POINTER_CANCEL = 3, /* the system took the gesture over */
    BODYJAR_POINTER_SECOND_DOWN = 4, /* another finger joined in */
    /* From players that recognise gestures themselves: */
    BODYJAR_POINTER_TAP = 5,
    BODYJAR_POINTER_POPUP = 6, /* the gesture for the pop-up menu */
    BODYJAR_POINTER_BACK = 7
};

/* What became of it. */
enum {
    BODYJAR_POINTER_PENDING = 0,
    BODYJAR_POINTER_SELECTED = 1,
    BODYJAR_POINTER_HANDLED = 2, /* the menu has it, or a gesture goes on */
    BODYJAR_POINTER_NOTHING = 3, /* nothing there, or no reaction */
    BODYJAR_POINTER_UNSURE = 4, /* the menu does not show what is selected */
    BODYJAR_POINTER_TOO_SLOW = 5, /* the menu took too long */
    BODYJAR_POINTER_CANCELLED = 6, /* something else came first */
    BODYJAR_POINTER_UNKNOWN = 7 /* no such event, or too long ago */
};

/* Passes pointer input to a BD-J title, which reacts later. Down, move and up
 * make taps, swipes and long presses. Returns a number to ask for the result
 * with, or 0 if no BD-J title runs: HDMV menus take the functions above. */
uint32_t bodyjar_pointer_event(BLURAY *bd, uint32_t kind, uint16_t x, uint16_t y);

/* What became of an event, and in `item` (may be NULL) what it selected. */
int bodyjar_pointer_status(BLURAY *bd, uint32_t event, BODYJAR_RECT *item);

/* Fills in up to `room` of the places known to be selectable, in menus of both
 * kinds, and returns how many there are. BD-J menus that only know keys reveal
 * theirs one by one, as they are tapped. May wait for the title's program. */
int bodyjar_targets(BLURAY *bd, BODYJAR_RECT *targets, int room);

/* A button of an HDMV menu, in pixels of the overlay plane. */
typedef struct {
    uint16_t id;
    uint16_t x;
    uint16_t y;
    uint16_t w;
    uint16_t h;
    uint8_t selected;
} BODYJAR_BUTTON;

/* Fills in up to `room` of the buttons on screen and returns how many there
 * are. BD-J menus have none: see bodyjar_targets(). */
int bodyjar_buttons(BLURAY *bd, BODYJAR_BUTTON *buttons, int room);

/* A rectangle in fractions of the picture's or the screen's size. */
typedef struct {
    float x;
    float y;
    float w;
    float h;
} BODYJAR_AREA;

/* Some BD-J menus shrink the film into a part of the screen. Fills in the part
 * of the picture to show and the part of the screen it goes to (either may be
 * NULL). Returns 1 if that is not simply all of both. Players that ignore this
 * show the film at full size behind the menu. */
int bodyjar_video_window(BLURAY *bd, BODYJAR_AREA *source, BODYJAR_AREA *destination);

/* The video window changed: call bodyjar_video_window(). */
#define BODYJAR_EVENT_VIDEO_WINDOW 0x1000

/* Lets bd_get_event() and bd_read_ext() return the BODYJAR_EVENT_* events too.
 * They are off at first, as players may not expect unknown events.
 * Without them no background is drawn around a shrunk film, only when none plays. */
void bodyjar_enable_events(BLURAY *bd, int enable);

#ifdef __cplusplus
}
#endif

#endif
