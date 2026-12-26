/* SPDX-License-Identifier: MIT-0
 *
 * Part of bodyjar. Declares libbluray's interface, so that programs written for
 * it build against this library too. Names, values and layouts have to be the
 * same as libbluray's; the wording is bodyjar's own. */
#ifndef BODYJAR_LIBBLURAY_CLPI_DATA_H
#define BODYJAR_LIBBLURAY_CLPI_DATA_H

#include <stdint.h>

/* A clip's description (.clpi), as bd_get_clpi() returns it. Times are 45 kHz,
 * positions are source packets of 192 bytes. */

typedef struct {
    uint16_t pcr_pid;
    uint32_t spn_stc_start;
    uint32_t presentation_start_time;
    uint32_t presentation_end_time;
} CLPI_STC_SEQ;

typedef struct {
    uint32_t spn_atc_start;
    uint8_t num_stc_seq;
    uint8_t offset_stc_id;
    CLPI_STC_SEQ *stc_seq;
} CLPI_ATC_SEQ;

typedef struct {
    uint8_t num_atc_seq;
    CLPI_ATC_SEQ *atc_seq;
} CLPI_SEQ_INFO;

typedef struct {
    uint8_t validity; /* 0: not filled in by this library */
    char format_id[5];
} CLPI_TS_TYPE;

typedef struct {
    uint32_t delta;
    char file_id[6];
    char file_code[5];
} CLPI_ATC_DELTA;

typedef struct {
    char file_id[6];
} CLPI_FONT;

typedef struct {
    uint8_t font_count;
    CLPI_FONT *font;
} CLPI_FONT_INFO;

typedef struct {
    uint8_t clip_stream_type;
    uint8_t application_type; /* 1 film, 2 timed and 3 browsable slideshow, 4-7 sub-paths */
    uint8_t is_atc_delta;
    uint32_t ts_recording_rate; /* bytes per second */
    uint32_t num_source_packets;
    CLPI_TS_TYPE ts_type_info;
    uint8_t atc_delta_count; /* 0: not filled in by this library */
    CLPI_ATC_DELTA *atc_delta;
    CLPI_FONT_INFO font_info;
} CLPI_CLIP_INFO;

/* The fields are coded as in BLURAY_STREAM_INFO. */
typedef struct {
    uint16_t pid;
    uint8_t coding_type;
    uint8_t format;
    uint8_t rate;
    uint8_t aspect;
    uint8_t oc_flag;
    uint8_t char_code;
    char lang[4];
    uint8_t cr_flag;
    uint8_t dynamic_range_type;
    uint8_t color_space;
    uint8_t hdr_plus_flag;
    uint8_t isrc[12];
} CLPI_PROG_STREAM;

typedef struct {
    uint32_t spn_program_sequence_start;
    uint16_t program_map_pid;
    uint8_t num_streams;
    uint8_t num_groups;
    CLPI_PROG_STREAM *streams;
} CLPI_PROG;

typedef struct {
    uint8_t num_prog;
    CLPI_PROG *progs;
} CLPI_PROG_INFO;

/* The upper bits of an entry point's time, and the position it starts at. */
typedef struct {
    int ref_ep_fine_id; /* the first fine entry it applies to */
    int pts_ep;
    uint32_t spn_ep;
} CLPI_EP_COARSE;

/* The lower bits of an entry point's time and position. */
typedef struct {
    uint8_t is_angle_change_point;
    uint8_t i_end_position_offset;
    int pts_ep;
    int spn_ep;
} CLPI_EP_FINE;

typedef struct {
    uint16_t pid;
    uint8_t ep_stream_type;
    int num_ep_coarse;
    int num_ep_fine;
    uint32_t ep_map_stream_start_addr;
    CLPI_EP_COARSE *coarse;
    CLPI_EP_FINE *fine;
} CLPI_EP_MAP_ENTRY;

typedef struct {
    uint8_t type;
    uint8_t num_stream_pid;
    CLPI_EP_MAP_ENTRY *entry;
} CLPI_CPI;

typedef struct {
    uint32_t num_point;
    uint32_t *point;
} CLPI_EXTENT_START;

typedef struct clpi_cl {
    uint32_t type_indicator;
    uint32_t type_indicator2;
    uint32_t sequence_info_start_addr;
    uint32_t program_info_start_addr;
    uint32_t cpi_start_addr;
    uint32_t clip_mark_start_addr;
    uint32_t ext_data_start_addr;
    CLPI_CLIP_INFO clip;
    CLPI_SEQ_INFO sequence;
    CLPI_PROG_INFO program;
    CLPI_CPI cpi;
    CLPI_EXTENT_START extent_start; /* 3D: extents in the interleaved file */
    CLPI_PROG_INFO program_ss;      /* 3D: the dependent view */
    CLPI_CPI cpi_ss;
} CLPI_CL;

#endif
