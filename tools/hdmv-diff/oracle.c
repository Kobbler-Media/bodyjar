/* Drives libbluray's HDMV VM and graphics controller from a script, playing the
 * part that bluray.c has in the library. Usage: oracle DISC_DIR SCRIPT LOG
 *
 * Script: first | feed N | key K | mouse X Y | end | time TICKS
 * The log gets one text line per script line, then the raw plane.
 */
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "file/file.h"
#include "libbluray/decoders/graphics_controller.h"
#include "libbluray/decoders/overlay.h"
#include "libbluray/hdmv/hdmv_vm.h"
#include "libbluray/keys.h"
#include "libbluray/register.h"

#define PLANE_W 160
#define PLANE_H 96
#define IG_PID 0x1400
#define NUM_TITLES 3

static const char *disc_dir;
static uint64_t now;
static uint32_t plane[PLANE_H][PLANE_W];
static HDMV_VM *vm;
static GRAPHICS_CONTROLLER *gc;
static BD_REGISTERS *regs;
static int playlist_open, restored;
static char events[4096], sounds[1024];

uint64_t bd_get_scr(void) { return now; }

static void note(char *list, const char *fmt, ...)
{
    size_t len = strlen(list);
    va_list ap;
    va_start(ap, fmt);
    vsnprintf(list + len, (list == events ? sizeof(events) : sizeof(sounds)) - len, fmt, ap);
    va_end(ap);
}

/* ---- files ---- */

static void    f_close(BD_FILE_H *f) { fclose(f->internal); free(f); }
static int64_t f_tell(BD_FILE_H *f) { return ftello(f->internal); }
static int64_t f_seek(BD_FILE_H *f, int64_t o, int32_t w) { return fseeko(f->internal, o, w); }
static int64_t f_read(BD_FILE_H *f, uint8_t *b, int64_t n) { return fread(b, 1, n, f->internal); }

static BD_FILE_H *open_file(const char *name, const char *mode)
{
    FILE *fp = fopen(name, mode);
    if (!fp) return NULL;
    BD_FILE_H *f = calloc(1, sizeof(*f));
    f->internal = fp;
    f->close = f_close;
    f->tell = f_tell;
    f->seek = f_seek;
    f->read = f_read;
    return f;
}
BD_FILE_H *(*file_open)(const char *, const char *) = open_file;

int64_t file_size(BD_FILE_H *f)
{
    int64_t at = f_tell(f), end;
    f_seek(f, 0, SEEK_END);
    end = f_tell(f);
    f_seek(f, at, SEEK_SET);
    return end;
}

BD_FILE_H *disc_open_path(void *disc, const char *path)
{
    char name[1024];
    snprintf(name, sizeof(name), "%s/%s", disc_dir, path);
    return open_file(name, "rb");
}

/* ---- plane ---- */

static void fill(int x, int y, int w, int h, uint32_t v)
{
    for (int j = y; j < y + h && j < PLANE_H; j++)
        for (int i = x; i < x + w && i < PLANE_W; i++)
            plane[j][i] = v;
}

static void overlay(void *handle, const BD_OVERLAY *ov)
{
    if (!ov) return;
    switch (ov->cmd) {
    case BD_OVERLAY_INIT:
    case BD_OVERLAY_CLOSE:
    case BD_OVERLAY_CLEAR:
        fill(0, 0, PLANE_W, PLANE_H, 0);
        break;
    case BD_OVERLAY_WIPE:
        fill(ov->x, ov->y, ov->w, ov->h, 0);
        break;
    case BD_OVERLAY_DRAW: {
        const BD_PG_RLE_ELEM *run = ov->img;
        for (int y = 0; y < ov->h; y++) {
            for (int x = 0; x < ov->w; x += run++->len) {
                BD_PG_PALETTE_ENTRY e = ov->palette[run->color & 0xff];
                fill(ov->x + x, ov->y + y, run->len, 1,
                     e.T ? (uint32_t)e.T << 24 | e.Y << 16 | e.Cr << 8 | e.Cb : 0);
            }
            run++; /* end of line */
        }
        break;
    }
    }
}

/* ---- the player loop ---- */

static void run_gc(gc_ctrl_e msg, uint32_t param)
{
    GC_NAV_CMDS cmds;
    memset(&cmds, 0, sizeof(cmds));
    gc_run(gc, msg, param, &cmds);
    if (cmds.num_nav_cmds > 0)
        hdmv_vm_set_object(vm, cmds.num_nav_cmds, cmds.nav_cmds);
    if (cmds.sound_id_ref >= 0 && cmds.sound_id_ref < 0xff)
        note(sounds, " %d", cmds.sound_id_ref);
}

static void close_playlist(void)
{
    gc_run(gc, GC_CTRL_RESET, 0, NULL);
}

static void stop(void)
{
    close_playlist();
    if (playlist_open) note(events, " stop");
    playlist_open = 0;
}

static void on_psr(void *handle, const BD_PSR_EVENT *ev)
{
    if (ev->ev_type == BD_PSR_RESTORE) restored = 1;
}

static void on_event(const HDMV_EVENT *e)
{
    switch (e->event) {
    case HDMV_EVENT_TITLE:
        stop();
        bd_psr_write(regs, PSR_TITLE_NUMBER, e->param);
        hdmv_vm_select_object(vm, e->param == 0 ? 1 : e->param == 0xffff ? 0 : e->param - 1);
        break;
    case HDMV_EVENT_PLAY_PL:
    case HDMV_EVENT_PLAY_PL_PI:
    case HDMV_EVENT_PLAY_PL_PM:
        close_playlist();
        bd_psr_write(regs, PSR_PLAYLIST, e->param);
        playlist_open = 1;
        note(events, " play:%u", e->param);
        if (e->event == HDMV_EVENT_PLAY_PL_PI) note(events, ":item%u", e->param2);
        if (e->event == HDMV_EVENT_PLAY_PL_PM) note(events, ":mark%u", e->param2);
        break;
    case HDMV_EVENT_PLAY_PI: note(events, " item%u", e->param); break;
    case HDMV_EVENT_PLAY_PM: note(events, " mark%u", e->param); break;
    case HDMV_EVENT_PLAY_STOP: stop(); break;
    case HDMV_EVENT_STILL: note(events, " still%u", e->param); break;
    case HDMV_EVENT_ENABLE_BUTTON: run_gc(GC_CTRL_ENABLE_BUTTON, e->param); break;
    case HDMV_EVENT_DISABLE_BUTTON: run_gc(GC_CTRL_DISABLE_BUTTON, e->param); break;
    case HDMV_EVENT_SET_BUTTON_PAGE: run_gc(GC_CTRL_SET_BUTTON_PAGE, e->param); break;
    case HDMV_EVENT_POPUP_OFF: run_gc(GC_CTRL_POPUP, 0); break;
    case HDMV_EVENT_IG_END: run_gc(GC_CTRL_IG_END, 0); break;
    default: break;
    }
}

static void settle(void)
{
    for (int i = 0; i < 2000 && hdmv_vm_running(vm); i++) {
        HDMV_EVENT e;
        if (hdmv_vm_run(vm, &e) < 0) {
            note(events, " error");
            return;
        }
        if (restored && !hdmv_vm_running(vm)) {
            close_playlist();
            note(events, " resume:%u", bd_psr_read(regs, PSR_PLAYLIST));
            playlist_open = 1;
        }
        restored = 0;
        do on_event(&e);
        while (!hdmv_vm_get_event(vm, &e));
    }
}

static void feed(int number)
{
    static uint8_t block[6144];
    char name[1024];
    snprintf(name, sizeof(name), "%s/%05d.m2ts", disc_dir, number);
    FILE *f = fopen(name, "rb");
    if (!f) exit(3);
    while (fread(block, 1, sizeof(block), f) == sizeof(block)) {
        if (gc_decode_ts(gc, IG_PID, block, 1, -1) > 0) run_gc(GC_CTRL_INIT_MENU, 0);
    }
    fclose(f);
}

int main(int argc, char **argv)
{
    char line[256];
    disc_dir = argv[1];
    FILE *script = fopen(argv[2], "r"), *log = fopen(argv[3], "wb");
    if (!script || !log) return 2;
    regs = bd_registers_init();
    vm = hdmv_vm_init(NULL, regs, NUM_TITLES, 1, 1);
    gc = gc_init(regs, NULL, overlay);
    if (!vm || !gc) return 2;
    bd_psr_register_cb(regs, on_psr, NULL);

    while (fgets(line, sizeof(line), script)) {
        unsigned a = 0, b = 0;
        events[0] = sounds[0] = 0;
        if (!strncmp(line, "first", 5)) {
            hdmv_vm_select_object(vm, 0);
        } else if (sscanf(line, "feed %u", &a) == 1) {
            feed(a);
        } else if (sscanf(line, "key %u", &a) == 1) {
            run_gc(GC_CTRL_VK_KEY, a);
        } else if (sscanf(line, "mouse %u %u", &a, &b) == 2) {
            run_gc(GC_CTRL_MOUSE_MOVE, a << 16 | b);
        } else if (!strncmp(line, "end", 3)) {
            playlist_open = 0;
            hdmv_vm_resume(vm);
        } else if (sscanf(line, "time %u", &a) == 1) {
            for (uint64_t end = now + a; now < end;) {
                now += end - now < 500 ? end - now : 500;
                run_gc(GC_CTRL_NOP, 0);
                settle();
            }
        }
        settle();

        fprintf(log, "events%s sounds%s psr", events, sounds);
        static const int psrs[] = {0, 1, 2, 3, 4, 6, 10, 11, 14, 22, 36, 38, 42, 43, 103};
        for (unsigned i = 0; i < sizeof(psrs) / sizeof(psrs[0]); i++)
            fprintf(log, " %x", bd_psr_read(regs, psrs[i]) & (psrs[i] % 32 == 10 ? 0xffff : ~0u));
        fprintf(log, " gpr");
        for (int i = 0; i < 8; i++) fprintf(log, " %x", bd_gpr_read(regs, i));
        fprintf(log, "\n");
        fwrite(plane, 1, sizeof(plane), log);
    }
    fclose(log);
    return 0;
}
