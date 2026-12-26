// Prints what the system libbluray reports for a disc image, one record per
// line, for the bdj-player differential tests.
//
//   bdref <iso> info                      every playlist's title info
//   bdref <iso> main                      the main title guess
//   bdref <iso> read <playlist> <len> <pos>...    seek by byte, then read len
//   bdref <iso> time <playlist> <len> <tick90k>... seek by time, then read len
//   bdref <iso> dump <playlist> <len> <pos>       raw bytes on stdout

#include <inttypes.h>
#include <libbluray/bluray.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static uint64_t fnv1a(uint64_t h, const unsigned char *p, int n) {
    for (int i = 0; i < n; i++) {
        h = (h ^ p[i]) * 0x100000001b3ULL;
    }
    return h;
}

static void print_streams(const char *kind, const BLURAY_STREAM_INFO *s, int n) {
    for (int i = 0; i < n; i++) {
        printf("  stream %s %d pid=%u codec=%u format=%u rate=%u char=%u lang=%.3s aspect=%u "
               "range=%u space=%u cr=%u hdr10plus=%u\n",
               kind, i, s[i].pid, s[i].coding_type, s[i].format, s[i].rate, s[i].char_code,
               (const char *)s[i].lang, s[i].aspect, s[i].dynamic_range_type, s[i].color_space,
               s[i].cr_flag, s[i].hdr_plus_flag);
    }
}

static void print_info(const BLURAY_TITLE_INFO *t) {
    printf("playlist %u duration=%" PRIu64 " clips=%u angles=%u chapters=%u marks=%u mvc_right=%u sdr_notify=%u\n",
           t->playlist, t->duration, t->clip_count, t->angle_count, t->chapter_count, t->mark_count,
           t->mvc_base_view_r_flag, t->sdr_conversion_notification_flag);
    for (unsigned i = 0; i < t->chapter_count; i++) {
        const BLURAY_TITLE_CHAPTER *c = &t->chapters[i];
        printf(" chapter %u start=%" PRIu64 " duration=%" PRIu64 " offset=%" PRIu64 " clip=%u\n", i,
               c->start, c->duration, c->offset, c->clip_ref);
    }
    for (unsigned i = 0; i < t->mark_count; i++) {
        const BLURAY_TITLE_MARK *m = &t->marks[i];
        printf(" mark %u type=%d start=%" PRIu64 " offset=%" PRIu64 " clip=%u\n", i, m->type,
               m->start, m->offset, m->clip_ref);
    }
    for (unsigned i = 0; i < t->clip_count; i++) {
        const BLURAY_CLIP_INFO *c = &t->clips[i];
        printf(" clip %u id=%s packets=%u start=%" PRIu64 " in=%" PRIu64 " out=%" PRIu64
               " still=%u/%u\n",
               i, c->clip_id, c->pkt_count, c->start_time, c->in_time, c->out_time, c->still_mode,
               c->still_time);
        print_streams("video", c->video_streams, c->video_stream_count);
        print_streams("audio", c->audio_streams, c->audio_stream_count);
        print_streams("pg", c->pg_streams, c->pg_stream_count);
        print_streams("ig", c->ig_streams, c->ig_stream_count);
        print_streams("audio2", c->sec_audio_streams, c->sec_audio_stream_count);
        print_streams("video2", c->sec_video_streams, c->sec_video_stream_count);
        print_streams("dv", c->dv_streams, c->dv_stream_count);
    }
}

// Reads across item boundaries; timed stills are skipped, infinite ones end it.
static int read_all(BLURAY *bd, unsigned char *buf, int len) {
    int done = 0, idle = 0;
    BD_EVENT ev;
    while (done < len && idle < 4) {
        int n = bd_read(bd, buf + done, len - done);
        if (n < 0) break;
        done += n;
        idle = n ? 0 : idle + 1;
        while (bd_get_event(bd, &ev)) {
            if (ev.event == BD_EVENT_STILL_TIME && ev.param) bd_read_skip_still(bd);
        }
    }
    return done;
}

int main(int argc, char **argv) {
    if (argc < 3) return 2;
    BLURAY *bd = bd_open(argv[1], NULL);
    if (!bd) return 1;
    bd_get_event(bd, NULL);
    uint32_t count = bd_get_titles(bd, TITLES_ALL, 0);

    if (!strcmp(argv[2], "info")) {
        for (uint32_t i = 0; i < count; i++) {
            BLURAY_TITLE_INFO *t = bd_get_title_info(bd, i, 0);
            if (!t) return 1;
            print_info(t);
            bd_free_title_info(t);
        }
    } else if (!strcmp(argv[2], "main")) {
        bd_get_titles(bd, TITLES_RELEVANT, 0);
        BLURAY_TITLE_INFO *t = bd_get_title_info(bd, bd_get_main_title(bd), 0);
        printf("main %u\n", t->playlist);
        bd_free_title_info(t);
    } else if (argc >= 6) {
        int by_time = !strcmp(argv[2], "time"), dump = !strcmp(argv[2], "dump");
        int len = atoi(argv[4]);
        unsigned char *buf = malloc(len);
        if (!bd_select_playlist(bd, atoi(argv[3]))) return 1;
        printf(dump ? "" : "size %" PRIu64 "\n", bd_get_title_size(bd));
        for (int i = 5; i < argc; i++) {
            uint64_t at = strtoull(argv[i], NULL, 10);
            int64_t landed = by_time ? bd_seek_time(bd, at) : bd_seek(bd, at);
            uint64_t time = bd_tell_time(bd);
            int n = read_all(bd, buf, len);
            if (dump) {
                fwrite(buf, 1, n, stdout);
            } else {
                printf("at %" PRIu64 " landed=%" PRId64 " time=%" PRIu64 " end=%" PRIu64
                       " n=%d fnv=%016" PRIx64 "\n",
                       at, landed, time, bd_tell(bd), n, fnv1a(0xcbf29ce484222325ULL, buf, n));
            }
        }
        free(buf);
    }
    bd_close(bd);
    return 0;
}
