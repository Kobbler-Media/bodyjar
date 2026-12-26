//! Readable descriptions of the codes in a stream table.

use bdj_disc::StreamAttributes;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamInfo {
    Video {
        codec: VideoCodec,
        width: u16,
        height: u16,
        interlaced: bool,
        /// Frames per second as a fraction.
        frame_rate: (u32, u32),
        dynamic_range: DynamicRange,
        hdr10_plus: bool,
        bt2020: bool,
    },
    Audio {
        codec: AudioCodec,
        layout: AudioLayout,
        /// The highest rate the stream offers, in Hz.
        sample_rate: u32,
        lang: String,
    },
    Subtitles {
        lang: String,
    },
    TextSubtitles {
        lang: String,
        charset: u8,
    },
    Menu {
        lang: String,
    },
    Unknown {
        coding_type: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoCodec {
    Mpeg1,
    Mpeg2,
    H264,
    /// The dependent view of a 3D stream.
    H264Mvc,
    Hevc,
    Vc1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioCodec {
    Mpeg1,
    Mpeg2,
    Lpcm,
    Ac3,
    Dts,
    TrueHd,
    Eac3,
    DtsHd,
    DtsHdMasterAudio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioLayout {
    Mono,
    Stereo,
    Multichannel,
    /// A stereo core with a multichannel extension.
    StereoAndMultichannel,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicRange {
    Sdr,
    Hdr10,
    DolbyVision,
}

impl VideoCodec {
    pub fn from_coding_type(coding_type: u8) -> Option<Self> {
        Some(match coding_type {
            0x01 => Self::Mpeg1,
            0x02 => Self::Mpeg2,
            0x1B => Self::H264,
            0x20 => Self::H264Mvc,
            0x24 => Self::Hevc,
            0xEA => Self::Vc1,
            _ => return None,
        })
    }
}

impl AudioCodec {
    pub fn from_coding_type(coding_type: u8) -> Option<Self> {
        Some(match coding_type {
            0x03 => Self::Mpeg1,
            0x04 => Self::Mpeg2,
            0x80 => Self::Lpcm,
            0x81 => Self::Ac3,
            0x82 => Self::Dts,
            0x83 => Self::TrueHd,
            0x84 | 0xA1 => Self::Eac3,
            0x85 | 0xA2 => Self::DtsHd,
            0x86 => Self::DtsHdMasterAudio,
            _ => return None,
        })
    }

    pub fn is_lossless(self) -> bool {
        matches!(self, Self::Lpcm | Self::TrueHd | Self::DtsHdMasterAudio)
    }
}

impl From<&StreamAttributes> for StreamInfo {
    fn from(a: &StreamAttributes) -> Self {
        let lang = a.lang.clone();
        if let Some(codec) = VideoCodec::from_coding_type(a.coding_type) {
            let (width, height, interlaced) = resolution(a.format);
            return StreamInfo::Video {
                codec,
                width,
                height,
                interlaced,
                frame_rate: frame_rate(a.rate),
                dynamic_range: match a.dynamic_range {
                    1 => DynamicRange::Hdr10,
                    2 => DynamicRange::DolbyVision,
                    _ => DynamicRange::Sdr,
                },
                hdr10_plus: a.hdr10_plus,
                bt2020: a.color_space == 2,
            };
        }
        if let Some(codec) = AudioCodec::from_coding_type(a.coding_type) {
            return StreamInfo::Audio {
                codec,
                layout: match a.format {
                    1 => AudioLayout::Mono,
                    3 => AudioLayout::Stereo,
                    6 => AudioLayout::Multichannel,
                    12 => AudioLayout::StereoAndMultichannel,
                    _ => AudioLayout::Unknown,
                },
                sample_rate: match a.rate {
                    1 => 48_000,
                    4 | 14 => 96_000,
                    5 | 12 => 192_000,
                    _ => 0,
                },
                lang,
            };
        }
        match a.coding_type {
            0x90 => StreamInfo::Subtitles { lang },
            0x91 => StreamInfo::Menu { lang },
            0x92 => StreamInfo::TextSubtitles {
                lang,
                charset: a.char_code,
            },
            coding_type => StreamInfo::Unknown { coding_type },
        }
    }
}

fn resolution(format: u8) -> (u16, u16, bool) {
    match format {
        1 => (720, 480, true),
        2 => (720, 576, true),
        3 => (720, 480, false),
        4 => (1920, 1080, true),
        5 => (1280, 720, false),
        6 => (1920, 1080, false),
        7 => (720, 576, false),
        8 => (3840, 2160, false),
        _ => (0, 0, false),
    }
}

fn frame_rate(rate: u8) -> (u32, u32) {
    match rate {
        1 => (24_000, 1001),
        2 => (24, 1),
        3 => (25, 1),
        4 => (30_000, 1001),
        6 => (50, 1),
        7 => (60_000, 1001),
        _ => (0, 1),
    }
}
