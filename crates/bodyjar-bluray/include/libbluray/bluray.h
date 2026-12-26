/* SPDX-License-Identifier: MIT-0
 *
 * Part of bodyjar. Declares libbluray's interface, so that programs written for
 * it build against this library too. Names, values and layouts have to be the
 * same as libbluray's; the wording is bodyjar's own. */
#ifndef BODYJAR_LIBBLURAY_BLURAY_H
#define BODYJAR_LIBBLURAY_BLURAY_H

/* libbluray's interface, as this library provides it. Times are in 90 kHz and
 * positions in bytes of the current playlist, unless stated otherwise. */

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct bluray BLURAY;

/* -- the disc ------------------------------------------------------------- */

/* An entry of the disc's title table. */
typedef struct {
    const char *name; /* NULL if the disc does not say */
    uint8_t interactive;
    uint8_t accessible; /* the user may choose it */
    uint8_t hidden;     /* not to be listed */
    uint8_t bdj;        /* a BD-J title, otherwise HDMV */
    uint32_t id_ref;    /* movie object or BDJO number */
} BLURAY_TITLE;

/* aacs_error_code; never set, as this library does not decrypt */
#define BD_AACS_CORRUPTED_DISC -1
#define BD_AACS_NO_CONFIG -2
#define BD_AACS_NO_PK -3
#define BD_AACS_NO_CERT -4
#define BD_AACS_CERT_REVOKED -5
#define BD_AACS_MMC_FAILED -6

typedef struct {
    uint8_t bluray_detected;
    const char *disc_name;
    const char *udf_volume_id;
    uint8_t disc_id[20];

    uint8_t no_menu_support; /* only playlists can be played */
    uint8_t first_play_supported;
    uint8_t top_menu_supported;

    uint32_t num_titles;
    const BLURAY_TITLE *const *titles; /* 0 is the top menu, num_titles + 1 first play */
    const BLURAY_TITLE *first_play;    /* NULL if there is none */
    const BLURAY_TITLE *top_menu;      /* NULL if there is none */

    uint32_t num_hdmv_titles;
    uint32_t num_bdj_titles;
    uint32_t num_unsupported_titles;

    /* The last three are always 1: BD-J needs nothing installed. */
    uint8_t bdj_detected;
    uint8_t bdj_supported;
    uint8_t libjvm_detected;
    uint8_t bdj_handled;
    char bdj_org_id[9];
    char bdj_disc_id[33];

    /* what the disc was made for */
    uint8_t video_format; /* bd_video_format_e */
    uint8_t frame_rate;   /* bd_video_rate_e */
    uint8_t content_exist_3D;
    uint8_t initial_output_mode_preference; /* 0 is 2D, 1 is 3D */
    uint8_t provider_data[32];

    /* always 0 */
    uint8_t aacs_detected;
    uint8_t libaacs_detected;
    uint8_t aacs_handled;
    int aacs_error_code;
    int aacs_mkbv;
    uint8_t bdplus_detected;
    uint8_t libbdplus_detected;
    uint8_t bdplus_handled;
    uint8_t bdplus_gen;
    uint32_t bdplus_date;

    uint8_t initial_dynamic_range_type; /* bd_dynamic_range_type_e */
} BLURAY_DISC_INFO;

struct bd_dir_s;
struct bd_file_s;
struct meta_dl;

void bd_get_version(int *major, int *minor, int *micro);

/* bd_init() and bd_open_disc() in one; NULL on failure. */
BLURAY *bd_open(const char *path, const char *key_file);

/* A handle without a disc, so that settings can come first. */
BLURAY *bd_init(void);

/* The path of a folder with a BDMV directory, an image, a drive, or the
 * http:// address of an image. The key file is ignored: discs have to be
 * decrypted. The open functions return 0 if there is no disc to play, else 1. */
int bd_open_disc(BLURAY *bd, const char *path, const char *key_file);

/* Reads the image through a callback, which reads sectors of 2048 bytes and
 * returns how many it got. It is called from other threads too, one at a time,
 * and no more once bd_close() has returned. */
int bd_open_stream(BLURAY *bd, void *handle,
                   int (*read_blocks)(void *handle, void *buf, int lba, int num_blocks));

/* Reads the disc's files through callbacks (see filesystem.h). Paths are
 * relative to the disc's root. */
int bd_open_files(BLURAY *bd, void *handle,
                  struct bd_dir_s *(*open_dir)(void *handle, const char *path),
                  struct bd_file_s *(*open_file)(void *handle, const char *path));

/* Ends playback. Calls that other threads are in return first. */
void bd_close(BLURAY *bd);

/* Valid until bd_close(). */
const BLURAY_DISC_INFO *bd_get_disc_info(BLURAY *bd);

/* The disc library entry (meta_data.h) in the menu language, or else in
 * English; NULL if there is none. Valid until bd_close(). */
const struct meta_dl *bd_get_meta(BLURAY *bd);

/* These read a whole file, which the caller frees with free(). 0 means that
 * there is no such file. */
int bd_get_meta_file(BLURAY *bd, const char *name, void **data, int64_t *size);
int bd_read_file(BLURAY *bd, const char *path, void **data, int64_t *size);

/* Files and directories of the disc (filesystem.h); NULL on failure. */
struct bd_dir_s *bd_open_dir(BLURAY *bd, const char *path);
struct bd_file_s *bd_open_file_dec(BLURAY *bd, const char *path);

/* -- playlists ------------------------------------------------------------ */

typedef enum {
    BLURAY_STREAM_TYPE_VIDEO_MPEG1 = 0x01,
    BLURAY_STREAM_TYPE_VIDEO_MPEG2 = 0x02,
    BLURAY_STREAM_TYPE_AUDIO_MPEG1 = 0x03,
    BLURAY_STREAM_TYPE_AUDIO_MPEG2 = 0x04,
    BLURAY_STREAM_TYPE_AUDIO_LPCM = 0x80,
    BLURAY_STREAM_TYPE_AUDIO_AC3 = 0x81,
    BLURAY_STREAM_TYPE_AUDIO_DTS = 0x82,
    BLURAY_STREAM_TYPE_AUDIO_TRUHD = 0x83,
    BLURAY_STREAM_TYPE_AUDIO_AC3PLUS = 0x84,
    BLURAY_STREAM_TYPE_AUDIO_DTSHD = 0x85,
    BLURAY_STREAM_TYPE_AUDIO_DTSHD_MASTER = 0x86,
    BLURAY_STREAM_TYPE_VIDEO_VC1 = 0xea,
    BLURAY_STREAM_TYPE_VIDEO_H264 = 0x1b,
    BLURAY_STREAM_TYPE_VIDEO_HEVC = 0x24,
    BLURAY_STREAM_TYPE_SUB_PG = 0x90,
    BLURAY_STREAM_TYPE_SUB_IG = 0x91,
    BLURAY_STREAM_TYPE_SUB_TEXT = 0x92,
    BLURAY_STREAM_TYPE_AUDIO_AC3PLUS_SECONDARY = 0xa1,
    BLURAY_STREAM_TYPE_AUDIO_DTSHD_SECONDARY = 0xa2
} bd_stream_type_e;

typedef enum {
    BLURAY_VIDEO_FORMAT_480I = 1,
    BLURAY_VIDEO_FORMAT_576I = 2,
    BLURAY_VIDEO_FORMAT_480P = 3,
    BLURAY_VIDEO_FORMAT_1080I = 4,
    BLURAY_VIDEO_FORMAT_720P = 5,
    BLURAY_VIDEO_FORMAT_1080P = 6,
    BLURAY_VIDEO_FORMAT_576P = 7,
    BLURAY_VIDEO_FORMAT_2160P = 8
} bd_video_format_e;

typedef enum {
    BLURAY_VIDEO_RATE_24000_1001 = 1,
    BLURAY_VIDEO_RATE_24 = 2,
    BLURAY_VIDEO_RATE_25 = 3,
    BLURAY_VIDEO_RATE_30000_1001 = 4,
    BLURAY_VIDEO_RATE_50 = 6,
    BLURAY_VIDEO_RATE_60000_1001 = 7
} bd_video_rate_e;

typedef enum {
    BLURAY_ASPECT_RATIO_4_3 = 2,
    BLURAY_ASPECT_RATIO_16_9 = 3
} bd_video_aspect_e;

typedef enum {
    BLURAY_AUDIO_FORMAT_MONO = 1,
    BLURAY_AUDIO_FORMAT_STEREO = 3,
    BLURAY_AUDIO_FORMAT_MULTI_CHAN = 6,
    BLURAY_AUDIO_FORMAT_COMBO = 12
} bd_audio_format_e;

typedef enum {
    BLURAY_AUDIO_RATE_48 = 1,
    BLURAY_AUDIO_RATE_96 = 4,
    BLURAY_AUDIO_RATE_192 = 5,
    BLURAY_AUDIO_RATE_192_COMBO = 12,
    BLURAY_AUDIO_RATE_96_COMBO = 14
} bd_audio_rate_e;

typedef enum {
    BLURAY_TEXT_CHAR_CODE_UTF8 = 0x01,
    BLURAY_TEXT_CHAR_CODE_UTF16BE = 0x02,
    BLURAY_TEXT_CHAR_CODE_SHIFT_JIS = 0x03,
    BLURAY_TEXT_CHAR_CODE_EUC_KR = 0x04,
    BLURAY_TEXT_CHAR_CODE_GB18030_20001 = 0x05,
    BLURAY_TEXT_CHAR_CODE_CN_GB = 0x06,
    BLURAY_TEXT_CHAR_CODE_BIG5 = 0x07
} bd_char_code_e;

typedef enum {
    BLURAY_STILL_NONE = 0x00,
    BLURAY_STILL_TIME = 0x01,
    BLURAY_STILL_INFINITE = 0x02
} bd_still_mode_e;

typedef enum {
    BLURAY_MARK_ENTRY = 0x01,
    BLURAY_MARK_LINK = 0x02
} bd_mark_type_e;

typedef enum {
    BLURAY_DYNAMIC_RANGE_SDR = 0,
    BLURAY_DYNAMIC_RANGE_HDR10 = 1,
    BLURAY_DYNAMIC_RANGE_DOLBY_VISION = 2
} bd_dynamic_range_type_e;

typedef enum {
    BLURAY_COLOR_SPACE_BT709 = 1,
    BLURAY_COLOR_SPACE_BT2020 = 2
} bd_color_space_e;

typedef struct bd_stream_info {
    uint8_t coding_type; /* bd_stream_type_e */
    uint8_t format;      /* bd_video_format_e or bd_audio_format_e */
    uint8_t rate;        /* bd_video_rate_e or bd_audio_rate_e */
    uint8_t char_code;   /* bd_char_code_e, for text subtitles */
    uint8_t lang[4];     /* ISO 639-2 */
    uint16_t pid;
    uint8_t aspect;     /* bd_video_aspect_e */
    uint8_t subpath_id; /* 0xff if it is in the main clip */
    uint8_t dynamic_range_type;
    uint8_t color_space;
    uint8_t cr_flag;
    uint8_t hdr_plus_flag;
} BLURAY_STREAM_INFO;

/* A play item. */
typedef struct bd_clip {
    uint32_t pkt_count;  /* packets of 192 bytes */
    uint8_t still_mode;  /* bd_still_mode_e */
    uint16_t still_time; /* seconds */
    uint8_t video_stream_count;
    uint8_t audio_stream_count;
    uint8_t pg_stream_count;
    uint8_t ig_stream_count;
    uint8_t sec_audio_stream_count;
    uint8_t sec_video_stream_count;
    uint8_t dv_stream_count;
    BLURAY_STREAM_INFO *video_streams;
    BLURAY_STREAM_INFO *audio_streams;
    BLURAY_STREAM_INFO *pg_streams;
    BLURAY_STREAM_INFO *ig_streams;
    BLURAY_STREAM_INFO *sec_audio_streams;
    BLURAY_STREAM_INFO *sec_video_streams;
    BLURAY_STREAM_INFO *dv_streams;

    uint64_t start_time; /* within the playlist */
    uint64_t in_time;    /* on the clip's own clock */
    uint64_t out_time;
    char clip_id[6]; /* BDMV/STREAM/<id>.m2ts */
} BLURAY_CLIP_INFO;

typedef struct bd_chapter {
    uint32_t idx;
    uint64_t start;
    uint64_t duration;
    uint64_t offset;
    unsigned clip_ref;
    const char *chapter_name; /* NULL if the disc does not say */
} BLURAY_TITLE_CHAPTER;

typedef struct bd_mark {
    uint32_t idx;
    int type; /* bd_mark_type_e */
    uint64_t start;
    uint64_t duration;
    uint64_t offset;
    unsigned clip_ref;
} BLURAY_TITLE_MARK;

/* A playlist. */
typedef struct bd_title_info {
    uint32_t idx;
    uint32_t playlist;
    uint64_t duration;
    uint32_t clip_count;
    uint8_t angle_count;
    uint32_t chapter_count;
    uint32_t mark_count;
    BLURAY_CLIP_INFO *clips;
    BLURAY_TITLE_CHAPTER *chapters;
    BLURAY_TITLE_MARK *marks;
    uint8_t mvc_base_view_r_flag; /* 3D: the main clips are the right eye */
    uint8_t sdr_conversion_notification_flag;
} BLURAY_TITLE_INFO;

/* Flags for bd_get_titles() */
#define TITLES_ALL 0
#define TITLES_FILTER_DUP_TITLE 0x01 /* no playlists that repeat another one */
#define TITLES_FILTER_DUP_CLIP 0x02  /* no playlists that loop over a clip */
#define TITLES_RELEVANT (TITLES_FILTER_DUP_TITLE | TITLES_FILTER_DUP_CLIP)

/* Lists the playlists of at least `min_length` seconds, and returns how many
 * there are. Functions that take a title index refer to this list. */
uint32_t bd_get_titles(BLURAY *bd, uint8_t flags, uint32_t min_length);

/* The index of what is most likely the film; -1 without a list. */
int bd_get_main_title(BLURAY *bd);

/* Free the result with bd_free_title_info(). Angles count from 0. */
BLURAY_TITLE_INFO *bd_get_title_info(BLURAY *bd, uint32_t title_idx, unsigned angle);
BLURAY_TITLE_INFO *bd_get_playlist_info(BLURAY *bd, uint32_t playlist, unsigned angle);
void bd_free_title_info(BLURAY_TITLE_INFO *info);

/* Play a playlist without the disc's menus. 0 means that it cannot be played. */
int bd_select_title(BLURAY *bd, uint32_t title_idx);
int bd_select_playlist(BLURAY *bd, uint32_t playlist);

/* The index last selected. */
uint32_t bd_get_current_title(BLURAY *bd);

/* -- reading -------------------------------------------------------------- */

/* Fills the buffer with source packets of 192 bytes and says how many bytes
 * they take: 0 at the end or in a still, -1 if reading fails. */
int bd_read(BLURAY *bd, unsigned char *buf, int len);

/* The seek functions return the position they reached, or -1 if the disc does
 * not allow seeking now. Chapters, marks and play items count from 0. */
int64_t bd_seek(BLURAY *bd, uint64_t position);
int64_t bd_seek_time(BLURAY *bd, uint64_t tick);
int64_t bd_seek_chapter(BLURAY *bd, unsigned chapter);
int64_t bd_seek_mark(BLURAY *bd, unsigned mark);
int64_t bd_seek_playitem(BLURAY *bd, unsigned item);

int64_t bd_chapter_pos(BLURAY *bd, unsigned chapter);
uint32_t bd_get_current_chapter(BLURAY *bd);
uint64_t bd_get_title_size(BLURAY *bd);
uint64_t bd_tell(BLURAY *bd);
uint64_t bd_tell_time(BLURAY *bd);

/* Angles count from 0. The second function waits for a point where the change
 * does not show. */
int bd_select_angle(BLURAY *bd, unsigned angle);
void bd_seamless_angle_change(BLURAY *bd, unsigned angle);
unsigned bd_get_current_angle(BLURAY *bd);

#define BLURAY_AUDIO_STREAM 0
#define BLURAY_PG_TEXTST_STREAM 1

/* Streams count from 1. Menus see the choice; the caller's demuxer has to
 * follow it. */
int bd_select_stream(BLURAY *bd, uint32_t stream_type, uint32_t stream_id, uint32_t enable_flag);

/* -- settings ------------------------------------------------------------- */

/* See player_settings.h for the values. */
typedef enum {
    BLURAY_PLAYER_SETTING_PARENTAL = 13, /* the viewer's age */
    BLURAY_PLAYER_SETTING_AUDIO_CAP = 15,
    BLURAY_PLAYER_SETTING_AUDIO_LANG = 16,
    BLURAY_PLAYER_SETTING_PG_LANG = 17,
    BLURAY_PLAYER_SETTING_MENU_LANG = 18,
    BLURAY_PLAYER_SETTING_COUNTRY_CODE = 19,
    BLURAY_PLAYER_SETTING_REGION_CODE = 20,
    BLURAY_PLAYER_SETTING_OUTPUT_PREFER = 21,
    BLURAY_PLAYER_SETTING_DISPLAY_CAP = 23,
    BLURAY_PLAYER_SETTING_3D_CAP = 24,
    BLURAY_PLAYER_SETTING_UHD_CAP = 25,
    BLURAY_PLAYER_SETTING_UHD_DISPLAY_CAP = 26,
    BLURAY_PLAYER_SETTING_HDR_PREFERENCE = 27,
    BLURAY_PLAYER_SETTING_SDR_CONV_PREFER = 28,
    BLURAY_PLAYER_SETTING_VIDEO_CAP = 29,
    BLURAY_PLAYER_SETTING_TEXT_CAP = 30,
    BLURAY_PLAYER_SETTING_PLAYER_PROFILE = 31,

    BLURAY_PLAYER_SETTING_DECODE_PG = 0x100, /* draw subtitles on the overlay */
    BLURAY_PLAYER_SETTING_PERSISTENT_STORAGE = 0x101,
    BLURAY_PLAYER_SETTING_UO_RESTRICTION_LEVEL = 0x102,

    /* for bd_set_player_setting_str() only */
    BLURAY_PLAYER_PERSISTENT_ROOT = 0x200, /* the folder BD-J titles save in */
    BLURAY_PLAYER_CACHE_ROOT = 0x201,      /* accepted, but no files are cached */
    BLURAY_PLAYER_JAVA_HOME = 0x202        /* accepted, unused */
} bd_player_setting;

/* 0 means that the setting or the value is not accepted. Languages are three
 * letters, countries two. */
int bd_set_player_setting(BLURAY *bd, uint32_t setting, uint32_t value);
int bd_set_player_setting_str(BLURAY *bd, uint32_t setting, const char *value);

/* -- events --------------------------------------------------------------- */

typedef enum {
    BD_EVENT_NONE = 0, /* the queue is empty */
    BD_EVENT_ERROR = 1, /* a title failed: BD_ERROR_* */
    BD_EVENT_READ_ERROR = 2, /* damaged data was skipped */
    BD_EVENT_ENCRYPTED = 3, /* the disc needs decryption */
    BD_EVENT_ANGLE = 4, /* 1 is the first angle */
    BD_EVENT_TITLE = 5, /* title number */
    BD_EVENT_PLAYLIST = 6, /* playlist number */
    BD_EVENT_PLAYITEM = 7, /* 0 is the first play item */
    BD_EVENT_CHAPTER = 8, /* 1 is the first chapter */
    BD_EVENT_PLAYMARK = 9, /* 0 is the first mark */
    BD_EVENT_END_OF_TITLE = 10, /* the playlist has no more data */
    BD_EVENT_AUDIO_STREAM = 11, /* 1 is the first stream, 0xff none */
    BD_EVENT_IG_STREAM = 12, /* 1 is the first stream */
    BD_EVENT_PG_TEXTST_STREAM = 13, /* 1 is the first stream, 0xfff none */
    BD_EVENT_PIP_PG_TEXTST_STREAM = 14,
    BD_EVENT_SECONDARY_AUDIO_STREAM = 15,
    BD_EVENT_SECONDARY_VIDEO_STREAM = 16,
    BD_EVENT_PG_TEXTST = 17, /* subtitles are 1 shown, 0 hidden */
    BD_EVENT_PIP_PG_TEXTST = 18,
    BD_EVENT_SECONDARY_AUDIO = 19,
    BD_EVENT_SECONDARY_VIDEO = 20,
    BD_EVENT_SECONDARY_VIDEO_SIZE = 21, /* 0xf is full screen */
    BD_EVENT_PLAYLIST_STOP = 22, /* the playlist was left early: drop buffered data */
    BD_EVENT_DISCONTINUITY = 23, /* the next clip starts at this time (45 kHz) */
    BD_EVENT_SEEK = 24, /* playback jumped to this title time (45 kHz) */
    BD_EVENT_STILL = 25, /* 1 the disc pauses, 0 it goes on */
    BD_EVENT_STILL_TIME = 26, /* hold the last picture: seconds, 0 for ever */
    BD_EVENT_SOUND_EFFECT = 27, /* play a sound: bd_get_sound_effect() */
    BD_EVENT_IDLE = 28, /* a BD-J title has nothing to read; wait a little */
    BD_EVENT_POPUP = 29, /* a pop-up menu is 1 available, 0 not; never sent for BD-J titles */
    BD_EVENT_MENU = 30, /* a menu, or anything a BD-J title draws, is 1 on screen, 0 not; see bodyjar.h */
    BD_EVENT_STEREOSCOPIC_STATUS = 31, /* 1 for 3D output */
    BD_EVENT_KEY_INTEREST_TABLE = 32, /* BLURAY_KIT_*: keys a BD-J title wants itself */
    BD_EVENT_UO_MASK_CHANGED = 33 /* BLURAY_UO_*: operations that are forbidden now */
} bd_event_e;

typedef struct {
    uint32_t event; /* bd_event_e */
    uint32_t param;
} BD_EVENT;

#define BD_ERROR_HDMV 1
#define BD_ERROR_BDJ 2
#define BD_ERROR_AACS 3
#define BD_ERROR_BDPLUS 4

#define BLURAY_TITLE_FIRST_PLAY 0xffff
#define BLURAY_TITLE_TOP_MENU 0

#define BLURAY_KIT_PLAY 0x1
#define BLURAY_KIT_STOP 0x2
#define BLURAY_KIT_FFW 0x4
#define BLURAY_KIT_REW 0x8
#define BLURAY_KIT_TRACK_NEXT 0x10
#define BLURAY_KIT_TRACK_PREV 0x20
#define BLURAY_KIT_PAUSE 0x40
#define BLURAY_KIT_STILL_OFF 0x80
#define BLURAY_KIT_SEC_AUDIO 0x100
#define BLURAY_KIT_SEC_VIDEO 0x200
#define BLURAY_KIT_PG_TEXTST 0x400

#define BLURAY_UO_MENU_CALL 0x1
#define BLURAY_UO_TITLE_SEARCH 0x2
#define BLURAY_UO_CHAPTER_SEARCH 0x4
#define BLURAY_UO_TIME_SEARCH_MASK 0x8
#define BLURAY_UO_SKIP_TO_NEXT_POINT_MASK 0x10
#define BLURAY_UO_SKIP_BACK_TO_PREVIOUS_POINT_MASK 0x20
#define BLURAY_UO_STOP_MASK 0x40
#define BLURAY_UO_PAUSE_ON_MASK 0x80
#define BLURAY_UO_STILL_OFF_MASK 0x100
#define BLURAY_UO_FORWARD_PLAY_MASK 0x200
#define BLURAY_UO_BACKWARD_PLAY_MASK 0x400
#define BLURAY_UO_RESUME_MASK 0x800
#define BLURAY_UO_MOVE_UP_SELECTED_BUTTON_MASK 0x1000
#define BLURAY_UO_MOVE_DOWN_SELECTED_BUTTON_MASK 0x2000
#define BLURAY_UO_MOVE_LEFT_SELECTED_BUTTON_MASK 0x4000
#define BLURAY_UO_MOVE_RIGHT_SELECTED_BUTTON_MASK 0x8000
#define BLURAY_UO_SELECT_BUTTON_MASK 0x10000
#define BLURAY_UO_ACTIVATE_BUTTON_MASK 0x20000
#define BLURAY_UO_SELECT_AND_ACTIVATE_MASK 0x40000
#define BLURAY_UO_PRIMARY_AUDIO_CHANGE_MASK 0x80000
#define BLURAY_UO_ANGLE_CHANGE_MASK 0x100000
#define BLURAY_UO_POPUP_ON_MASK 0x200000
#define BLURAY_UO_POPUP_OFF_MASK 0x400000
#define BLURAY_UO_PG_TEXTST_ENABLE_DISABLE_MASK 0x800000
#define BLURAY_UO_PG_TEXTST_CHANGE_MASK 0x1000000
#define BLURAY_UO_SECONDARY_VIDEO_ENABLE_DISABLE_MASK 0x2000000
#define BLURAY_UO_SECONDARY_VIDEO_CHANGE_MASK 0x4000000
#define BLURAY_UO_SECONDARY_AUDIO_ENABLE_DISABLE_MASK 0x8000000
#define BLURAY_UO_SECONDARY_AUDIO_CHANGE_MASK 0x10000000
#define BLURAY_UO_PIP_PG_TEXTST_CHANGE_MASK 0x20000000

/* Takes the next event; 0 if there is none. With NULL it only starts the event
 * queue, which begins with the player's present state. */
int bd_get_event(BLURAY *bd, BD_EVENT *event);

const char *bd_event_name(uint32_t event);

/* -- menus ---------------------------------------------------------------- */

struct bd_overlay_s;
struct bd_argb_overlay_s;
struct bd_argb_buffer_s;

typedef void (*bd_overlay_proc_f)(void *handle, const struct bd_overlay_s *const overlay);
typedef void (*bd_argb_overlay_proc_f)(void *handle, const struct bd_argb_overlay_s *const overlay);

/* Receive HDMV menus and subtitles, and BD-J graphics (overlay.h). Callbacks
 * come from any thread and must not call back into the library. NULL removes
 * one. The first gets a NULL overlay as its last call. */
void bd_register_overlay_proc(BLURAY *bd, void *handle, bd_overlay_proc_f proc);
void bd_register_argb_overlay_proc(BLURAY *bd, void *handle, bd_argb_overlay_proc_f proc,
                                   struct bd_argb_buffer_s *buffer);

/* Starts the disc as it wants to be started. This and the next two return 1 if
 * something starts, else 0. */
int bd_play(BLURAY *bd);

/* Starts a title of the disc's title table, after bd_play(). */
int bd_play_title(BLURAY *bd, unsigned title);

/* The menu button. `pts` is the timestamp on screen, or -1. */
int bd_menu_call(BLURAY *bd, int64_t pts);

/* Returns data like bd_read() or an event, never both. The event applies to
 * what is read next. */
int bd_read_ext(BLURAY *bd, unsigned char *buf, int len, BD_EVENT *event);

/* Moves on from a timed still. 1 if there was one. */
int bd_read_skip_still(BLURAY *bd);

/* Reports the timestamp on screen, a few times a second, also while paused.
 * Once called, menus wait for it instead of running on their own. */
void bd_set_scr(BLURAY *bd, int64_t pts);

#define BLURAY_RATE_PAUSED 0
#define BLURAY_RATE_NORMAL 90000

/* Tells BD-J titles about pausing. Negative on failure. */
int bd_set_rate(BLURAY *bd, uint32_t rate);

/* A key of keys.h. Returns -1 if no title with menus runs. */
int bd_user_input(BLURAY *bd, int64_t pts, uint32_t key);

/* The pointer moved. Follow it with BD_VK_MOUSE_ACTIVATE for a click. */
int bd_mouse_select(BLURAY *bd, int64_t pts, uint16_t x, uint16_t y);

/* 48 kHz, interleaved. */
typedef struct bd_sound_effect {
    uint8_t num_channels;
    uint32_t num_frames;
    const int16_t *samples; /* valid until bd_close() */
} BLURAY_SOUND_EFFECT;

/* 1 if `effect` was filled in, 0 if the disc has sounds but not this one, -1 if
 * it has none at all. */
int bd_get_sound_effect(BLURAY *bd, unsigned sound_id, struct bd_sound_effect *effect);

/* Starts the title that runs a BDJO file, named by its number. */
int bd_start_bdj(BLURAY *bd, const char *object);
void bd_stop_bdj(BLURAY *bd);

/* -- parsed files --------------------------------------------------------- */

struct clpi_cl;
struct mpls_pl;
struct bdjo_data;
struct mobj_objects;

/* The clip of a play item, or of a file (clpi_data.h). Free with
 * bd_free_clpi(). */
struct clpi_cl *bd_get_clpi(BLURAY *bd, unsigned clip_ref);
struct clpi_cl *bd_read_clpi(const char *path);
void bd_free_clpi(struct clpi_cl *clip);

/* The rest have no public structure and always return NULL. */
struct mpls_pl *bd_read_mpls(const char *path);
void bd_free_mpls(struct mpls_pl *playlist);
struct mobj_objects *bd_read_mobj(const char *path);
void bd_free_mobj(struct mobj_objects *objects);
struct bdjo_data *bd_read_bdjo(const char *path);
void bd_free_bdjo(struct bdjo_data *object);

#ifdef __cplusplus
}
#endif

#endif
