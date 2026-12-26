/* Plays a disc with the system libbluray under a script, and records what a player would see.
 *
 *   player <disc> <script> <output directory>
 *
 * Reads are paced to real time. The output directory receives trace.txt (events, keys, shots) and one
 * <name>.rgba file per shot: the PG and IG planes composed to 1920x1080 straight-alpha RGBA. */

#include <libbluray/bluray.h>
#include <libbluray/keys.h>
#include <libbluray/overlay.h>

#include <pthread.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

enum { WIDTH = 1920, HEIGHT = 1080, PLANES = 2, LEAD = 9000 };

static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
typedef uint32_t plane_t[HEIGHT][WIDTH]; /* ARGB */
static plane_t drawing[PLANES], planes[PLANES]; /* being drawn, and on screen */
/* Subtitles are handed over ahead of time, with the timestamp they belong to. */
static struct pending { int64_t pts; plane_t pixels; struct pending *next; } *subtitles;
static unsigned flushes;
static uint64_t last_hash;
static FILE *trace;
static const char *directory;

static double now(void)
{
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec + t.tv_nsec / 1e9;
}

static void note(const char *format, ...)
{
    va_list arguments;
    va_start(arguments, format);
    vfprintf(trace, format, arguments);
    va_end(arguments);
    fputc('\n', trace);
    fflush(trace);
}

static int clamp(double v)
{
    return v < 0 ? 0 : v > 255 ? 255 : (int)(v + 0.5);
}

/* BT.709 limited range. */
static uint32_t to_argb(BD_PG_PALETTE_ENTRY p)
{
    double y = (p.Y - 16) * 255.0 / 219, cb = (p.Cb - 128) * 255.0 / 224, cr = (p.Cr - 128) * 255.0 / 224;
    if (!p.T)
        return 0;
    return (uint32_t)p.T << 24 | clamp(y + 1.5748 * cr) << 16 | clamp(y - 0.1873 * cb - 0.4681 * cr) << 8 |
           clamp(y + 1.8556 * cb);
}

static uint32_t over(uint32_t top, uint32_t bottom)
{
    unsigned ta = top >> 24, ba = bottom >> 24, a = ta * 255 + ba * (255 - ta), out;
    if (ta == 255 || !ba)
        return top;
    if (!ta)
        return bottom;
    out = (a + 127) / 255 << 24;
    for (int shift = 0; shift < 24; shift += 8) {
        unsigned t = top >> shift & 255, b = bottom >> shift & 255;
        out |= (t * ta * 255 + b * ba * (255 - ta) + a / 2) / a << shift;
    }
    return out;
}

static void hash_frame(void)
{
    uint64_t hash = 0xcbf29ce484222325u;
    const uint32_t *pixels = &planes[0][0][0];
    for (size_t i = 0; i < sizeof planes / sizeof *pixels; i++)
        hash = (hash ^ pixels[i]) * 0x100000001b3u;
    if (hash != last_hash)
        flushes++;
    last_hash = hash;
}

static void fill(int plane, int x, int y, int w, int h)
{
    for (int row = y; row < y + h && row < HEIGHT; row++)
        for (int column = x; column < x + w && column < WIDTH; column++)
            drawing[plane][row][column] = 0;
}

static void reset(int plane)
{
    memset(drawing[plane], 0, sizeof drawing[plane]);
    memset(planes[plane], 0, sizeof planes[plane]);
    while (!plane && subtitles) {
        struct pending *first = subtitles;
        subtitles = first->next;
        free(first);
    }
    hash_frame();
}

static void flush(int plane, int64_t pts)
{
    if (plane == BD_OVERLAY_PG && pts > 0) {
        struct pending **last = &subtitles, *added = malloc(sizeof *added);
        while (*last)
            last = &(*last)->next;
        added->pts = pts;
        added->next = NULL;
        memcpy(added->pixels, drawing[plane], sizeof added->pixels);
        *last = added;
        return;
    }
    memcpy(planes[plane], drawing[plane], sizeof planes[plane]);
    hash_frame();
}

static void show_subtitles(int64_t now_pts)
{
    pthread_mutex_lock(&lock);
    while (subtitles && subtitles->pts <= now_pts) {
        struct pending *first = subtitles;
        memcpy(planes[BD_OVERLAY_PG], first->pixels, sizeof first->pixels);
        subtitles = first->next;
        free(first);
        hash_frame();
    }
    pthread_mutex_unlock(&lock);
}

static void on_overlay(void *handle, const BD_OVERLAY *o)
{
    (void)handle;
    pthread_mutex_lock(&lock);
    if (!o) {
        reset(BD_OVERLAY_PG);
        reset(BD_OVERLAY_IG);
    } else if (o->plane < PLANES) {
        switch (o->cmd) {
        case BD_OVERLAY_INIT:
        case BD_OVERLAY_CLOSE:
            reset(o->plane);
            break;
        case BD_OVERLAY_CLEAR:
        case BD_OVERLAY_HIDE:
            memset(drawing[o->plane], 0, sizeof drawing[0]);
            break;
        case BD_OVERLAY_WIPE:
            fill(o->plane, o->x, o->y, o->w, o->h);
            break;
        case BD_OVERLAY_DRAW: {
            const BD_PG_RLE_ELEM *run = o->img;
            unsigned left = run ? run->len : 0;
            for (int y = 0; run && y < o->h; y++)
                for (int x = 0; x < o->w; x++) {
                    while (!left)
                        left = (++run)->len;
                    if (o->y + y < HEIGHT && o->x + x < WIDTH)
                        drawing[o->plane][o->y + y][o->x + x] = to_argb(o->palette[run->color & 255]);
                    if (!--left && x + 1 == o->w) {
                        /* libbluray separates lines with a zero-length element */
                        run++;
                        left = run->len;
                        if (!left && y + 1 < o->h) {
                            run++;
                            left = run->len;
                        }
                    }
                }
            break;
        }
        case BD_OVERLAY_FLUSH:
            flush(o->plane, o->pts);
            break;
        }
    }
    pthread_mutex_unlock(&lock);
}

static void on_argb(void *handle, const BD_ARGB_OVERLAY *o)
{
    (void)handle;
    pthread_mutex_lock(&lock);
    if (o->plane < PLANES) {
        if (o->cmd == BD_ARGB_OVERLAY_INIT || o->cmd == BD_ARGB_OVERLAY_CLOSE)
            reset(o->plane);
        if (o->cmd == BD_ARGB_OVERLAY_DRAW)
            for (int y = 0; y < o->h && o->y + y < HEIGHT; y++)
                for (int x = 0; x < o->w && o->x + x < WIDTH; x++)
                    drawing[o->plane][o->y + y][o->x + x] = o->argb[y * o->stride + x];
        if (o->cmd == BD_ARGB_OVERLAY_FLUSH)
            flush(o->plane, 0);
    }
    pthread_mutex_unlock(&lock);
}

static void shot(const char *name)
{
    char path[1024];
    snprintf(path, sizeof path, "%s/%s.rgba", directory, name);
    FILE *file = fopen(path, "wb");
    if (!file)
        return;
    pthread_mutex_lock(&lock);
    for (int y = 0; y < HEIGHT; y++) {
        uint8_t row[WIDTH * 4];
        for (int x = 0; x < WIDTH; x++) {
            uint32_t p = over(planes[1][y][x], planes[0][y][x]);
            if (!(p >> 24))
                p = 0;
            row[4 * x] = p >> 16, row[4 * x + 1] = p >> 8, row[4 * x + 2] = p, row[4 * x + 3] = p >> 24;
        }
        fwrite(row, 1, sizeof row, file);
    }
    pthread_mutex_unlock(&lock);
    fclose(file);
    note("shot %s", name);
}

/* Only in our library. Without it a player counts as one that shows every film at full size. */
void bodyjar_enable_events(BLURAY *bd, int enable) __attribute__((weak));

struct session {
    BLURAY *bd;
    double base_time, still_until;
    uint64_t base_position;
    int64_t base_pts;
    unsigned playlist, item;
    BD_EVENT last;
    int seen_event;
    unsigned seen_param;
};

static void rebase(struct session *s)
{
    s->base_time = now();
    s->base_position = bd_tell_time(s->bd);
    BLURAY_TITLE_INFO *info = bd_get_playlist_info(s->bd, s->playlist, 0);
    if (info && s->item < info->clip_count) {
        const BLURAY_CLIP_INFO *clip = &info->clips[s->item];
        s->base_pts = (int64_t)(clip->in_time + s->base_position - clip->start_time);
    }
    if (info)
        bd_free_title_info(info);
}

static void on_event(struct session *s, BD_EVENT e)
{
    if (e.event == BD_EVENT_NONE || !bd_event_name(e.event))
        return;
    if (e.event == BD_EVENT_IDLE) {
        usleep(10000);
        return;
    }
    if (e.event == BD_EVENT_STILL_TIME) {
        if (!s->still_until) {
            s->still_until = e.param ? now() + e.param : -1;
            note("%s %u", bd_event_name(e.event), e.param);
        } else if (s->still_until > 0 && now() >= s->still_until) {
            bd_read_skip_still(s->bd);
            s->still_until = 0;
        }
        usleep(10000);
    } else if (e.event != s->last.event || e.param != s->last.param) {
        note("%s %u", bd_event_name(e.event), e.param);
    }
    s->last = e;
    if (e.event == BD_EVENT_PLAYLIST)
        s->playlist = e.param, s->item = 0;
    if (e.event == BD_EVENT_PLAYITEM)
        s->item = e.param;
    switch (e.event) {
    case BD_EVENT_PLAYLIST:
    case BD_EVENT_SEEK:
    case BD_EVENT_PLAYITEM:
    case BD_EVENT_DISCONTINUITY:
        s->still_until = 0;
        rebase(s);
        break;
    }
    s->seen_event = e.event;
    s->seen_param = e.param;
}

/* Returns non-zero when the awaited event (or -1 for none) arrived before the time ran out. */
static int play_for(struct session *s, double seconds, int event, long param)
{
    static unsigned char buffer[6144];
    double end = now() + seconds;
    while (now() < end) {
        BD_EVENT e = {BD_EVENT_NONE, 0};
        double played = (double)(bd_tell_time(s->bd) - s->base_position);
        double elapsed = (now() - s->base_time) * 90000;
        int ahead = played > elapsed + LEAD;
        int64_t pts = s->base_pts + (int64_t)(elapsed < played ? elapsed : played);
        show_subtitles(pts);
        bd_set_scr(s->bd, pts);
        s->seen_event = -1;
        int got = bd_read_ext(s->bd, buffer, ahead ? 0 : (int)sizeof buffer, &e);
        on_event(s, e);
        if (s->seen_event == event && event >= 0 && (param < 0 || s->seen_param == (unsigned)param))
            return 1;
        if (ahead || got <= 0)
            usleep(2000);
    }
    return 0;
}

static const struct { const char *name; unsigned code; } keys[] = {
    {"up", BD_VK_UP}, {"down", BD_VK_DOWN}, {"left", BD_VK_LEFT}, {"right", BD_VK_RIGHT}, {"enter", BD_VK_ENTER},
    {"popup", BD_VK_POPUP}, {"red", BD_VK_RED}, {"green", BD_VK_GREEN}, {"blue", BD_VK_BLUE},
};

static int key_code(const char *name)
{
    if (name[0] >= '0' && name[0] <= '9')
        return name[0] - '0';
    for (size_t i = 0; i < sizeof keys / sizeof *keys; i++)
        if (!strcmp(keys[i].name, name))
            return (int)keys[i].code;
    return -1;
}

static int event_code(const char *name)
{
    for (int i = 0; i < 64; i++) {
        const char *known = bd_event_name((uint32_t)i);
        if (known && !strcmp(known, name))
            return i;
    }
    return -1;
}

static int step(struct session *s, char *line)
{
    char verb[32] = "", word[128] = "";
    long a = -1, b = -1;
    if (sscanf(line, "%31s %127s", verb, word) < 1 || verb[0] == '#')
        return 1;
    if (!strcmp(verb, "play")) {
        int ok = bd_play(s->bd);
        rebase(s);
        note("play %d", ok);
        return ok;
    } else if (!strcmp(verb, "run")) {
        play_for(s, atof(word), -1, -1);
    } else if (!strcmp(verb, "until")) {
        double limit = 20;
        sscanf(line, "%*s %*s %ld %lf", &a, &limit);
        if (event_code(word) < 0 || !play_for(s, limit, event_code(word), a)) {
            note("timeout waiting for %s %ld", word, a);
            return 0;
        }
    } else if (!strcmp(verb, "key")) {
        note("key %s", word);
        bd_user_input(s->bd, -1, (uint32_t)key_code(word));
    } else if (!strcmp(verb, "mouse") || !strcmp(verb, "click")) {
        sscanf(line, "%*s %ld %ld", &a, &b);
        note("%s %ld %ld", verb, a, b);
        bd_mouse_select(s->bd, -1, (uint16_t)a, (uint16_t)b);
        if (verb[0] == 'c')
            bd_user_input(s->bd, -1, BD_VK_MOUSE_ACTIVATE);
    } else if (!strcmp(verb, "menu")) {
        note("menu %d", bd_menu_call(s->bd, -1));
    } else if (!strcmp(verb, "title")) {
        note("title %s %d", word, bd_play_title(s->bd, (unsigned)atoi(word)));
    } else if (!strcmp(verb, "shot")) {
        shot(word);
    } else if (!strcmp(verb, "frames")) {
        /* the number of distinct overlay frames shown since the last count, at least the given minimum */
        pthread_mutex_lock(&lock);
        unsigned count = flushes;
        flushes = 0;
        pthread_mutex_unlock(&lock);
        if (atoi(word))
            note("frames >=%s %s", word, count >= (unsigned)atoi(word) ? "yes" : "no");
    } else {
        fprintf(stderr, "unknown step: %s\n", line);
        return 0;
    }
    return 1;
}

static void list_titles(BLURAY *bd)
{
    const BLURAY_DISC_INFO *info = bd_get_disc_info(bd);
    note("disc first_play=%d top_menu=%d hdmv_titles=%u bdj_titles=%u", info->first_play_supported,
         info->top_menu_supported, info->num_hdmv_titles, info->num_bdj_titles);
    unsigned count = bd_get_titles(bd, 0, 0);
    for (unsigned i = 0; i < count; i++) {
        BLURAY_TITLE_INFO *t = bd_get_title_info(bd, i, 0);
        if (!t)
            continue;
        note("playlist %05u ms=%lu clips=%u angles=%u chapters=%u", t->playlist,
             (unsigned long)(t->duration / 90), t->clip_count, t->angle_count, t->chapter_count);
        bd_free_title_info(t);
    }
}

int main(int argc, char **argv)
{
    char line[256], path[1024];
    if (argc != 4)
        return 2;
    directory = argv[3];
    snprintf(path, sizeof path, "%s/trace.txt", directory);
    FILE *script = fopen(argv[2], "r");
    trace = fopen(path, "w");
    struct session s = {.bd = bd_open(argv[1], NULL)};
    if (!s.bd || !script || !trace)
        return 2;
    list_titles(s.bd);
    bd_set_player_setting_str(s.bd, BLURAY_PLAYER_SETTING_AUDIO_LANG, "eng");
    bd_set_player_setting_str(s.bd, BLURAY_PLAYER_SETTING_PG_LANG, "eng");
    bd_set_player_setting_str(s.bd, BLURAY_PLAYER_SETTING_MENU_LANG, "eng");
    bd_set_player_setting_str(s.bd, BLURAY_PLAYER_SETTING_COUNTRY_CODE, "us");
    bd_set_player_setting(s.bd, BLURAY_PLAYER_SETTING_DECODE_PG, 1);
    bd_register_overlay_proc(s.bd, &s, on_overlay);
    bd_register_argb_overlay_proc(s.bd, &s, on_argb, NULL);
    if (bodyjar_enable_events)
        bodyjar_enable_events(s.bd, 1);
    int ok = 1;
    while (ok && fgets(line, sizeof line, script))
        ok = step(&s, line);
    note(ok ? "done" : "failed");
    /* tearing the JVM down can hang on a misbehaving xlet, and the trace is already written */
    if (!getenv("REFERENCE_CLOSE"))
        _exit(!ok);
    bd_close(s.bd);
    return !ok;
}
