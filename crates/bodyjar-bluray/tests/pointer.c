/* Points at a BD-J menu as a player would. Without a disc it only makes calls
 * that have to fail cleanly. */

#include <bodyjar.h>

#include <stdio.h>
#include <unistd.h>

#define CHECK(what)                                                     \
    do {                                                                \
        if (!(what)) {                                                  \
            fprintf(stderr, "%s:%d: %s\n", __FILE__, __LINE__, #what);  \
            return 1;                                                   \
        }                                                               \
    } while (0)

enum { PATIENCE_MS = 20000, MAX_TARGETS = 16 };

static const BODYJAR_RECT UNTOUCHED = {-1, -2, -3, -4};

static int same(BODYJAR_RECT a, BODYJAR_RECT b)
{
    return a.x == b.x && a.y == b.y && a.w == b.w && a.h == b.h;
}

/* No BD-J title runs on `bd`, which may be NULL. */
static int refuses(BLURAY *bd)
{
    BODYJAR_RECT item = UNTOUCHED;
    CHECK(bodyjar_pointer_event(bd, BODYJAR_POINTER_TAP, 1, 1) == 0);
    CHECK(bodyjar_pointer_status(bd, 0, &item) == BODYJAR_POINTER_UNKNOWN);
    CHECK(bodyjar_pointer_status(bd, 1, NULL) == BODYJAR_POINTER_UNKNOWN);
    CHECK(bodyjar_targets(bd, &item, 1) == 0);
    CHECK(bodyjar_targets(bd, NULL, 0) == 0);
    CHECK(same(item, UNTOUCHED));
    return 0;
}

static void play_on(BLURAY *bd)
{
    static unsigned char buffer[6144];
    BD_EVENT event;
    bd_read_ext(bd, buffer, sizeof buffer, &event);
    usleep(1000);
}

static int points_at_buttons(BLURAY *bd)
{
    BODYJAR_RECT all[MAX_TARGETS], item = UNTOUCHED, some[2] = {UNTOUCHED, UNTOUCHED};
    int count = 0, waited = 0, found = 0, status;
    while ((count = bodyjar_targets(bd, NULL, 0)) < 5 && waited++ < PATIENCE_MS)
        play_on(bd);
    CHECK(count == 5);
    CHECK(bodyjar_targets(bd, some, 1) == count);
    CHECK(!same(some[0], UNTOUCHED) && same(some[1], UNTOUCHED));
    CHECK(bodyjar_targets(bd, some, -1) == count);
    CHECK(bodyjar_targets(bd, all, MAX_TARGETS) == count);

    uint32_t tap = bodyjar_pointer_event(bd, BODYJAR_POINTER_TAP, 400, 420);
    CHECK(tap != 0);
    waited = 0;
    while ((status = bodyjar_pointer_status(bd, tap, &item)) == BODYJAR_POINTER_PENDING && waited++ < PATIENCE_MS)
        play_on(bd);
    CHECK(status == BODYJAR_POINTER_SELECTED);
    CHECK(item.x <= 400 && 400 < item.x + item.w && item.y <= 420 && 420 < item.y + item.h);
    for (int i = 0; i < count; i++)
        found += same(all[i], item);
    CHECK(found == 1);
    CHECK(bodyjar_pointer_status(bd, tap, NULL) == BODYJAR_POINTER_SELECTED);

    CHECK(bodyjar_pointer_event(bd, 8, 400, 420) == 0);
    item = UNTOUCHED;
    CHECK(bodyjar_pointer_status(bd, tap + 1000, &item) == BODYJAR_POINTER_UNKNOWN);
    CHECK(same(item, UNTOUCHED));
    return 0;
}

int main(int argc, char **argv)
{
    CHECK(bodyjar_interface_version() == BODYJAR_INTERFACE_VERSION);
    CHECK(refuses(NULL) == 0);
    BLURAY *bd = bd_init();
    CHECK(bd);
    CHECK(refuses(bd) == 0);
    if (argc > 1) {
        CHECK(bd_open_disc(bd, argv[1], NULL));
        CHECK(refuses(bd) == 0);
        CHECK(bd_play(bd));
        CHECK(points_at_buttons(bd) == 0);
    }
    bd_close(bd);
    return 0;
}
