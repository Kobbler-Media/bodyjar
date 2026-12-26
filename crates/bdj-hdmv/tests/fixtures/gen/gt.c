// Runs libbluray's HDMV machine from first play, or from the top menu, to title 3: gt <disc> [top].
// The machine only moves when the disc is read. BD_DEBUG_MASK=0x1000 makes libbluray log every command.
#include <libbluray/bluray.h>
#include <stdio.h>

int main(int argc, char **argv) {
    BLURAY *bd = bd_open(argv[1], NULL);
    if (!bd || bd_play(bd) <= 0) { fprintf(stderr, "cannot play %s\n", argv[1]); return 1; }
    // Before the first read no command has run, and the registers are fresh.
    if (argc > 2 && bd_play_title(bd, BLURAY_TITLE_TOP_MENU) <= 0) { fprintf(stderr, "no top menu\n"); return 1; }
    unsigned char buf[64];
    for (int i = 0; i < 1000000; i++) {
        BD_EVENT ev = {0};
        bd_read_ext(bd, buf, 0, &ev);
        if (ev.event == BD_EVENT_TITLE && ev.param == 3) { bd_close(bd); return 0; }
        if (ev.event == BD_EVENT_ERROR) break;
    }
    fprintf(stderr, "never reached title 3\n");
    return 1;
}
