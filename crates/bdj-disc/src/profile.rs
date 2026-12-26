//! Chooses the player profile from `index.bdmv` when a disc is opened, and the register values that
//! go with it. Discs read these registers, so the values are the ones libbluray gives them.

use crate::bdmv::IndexFile;

/// The player profile a disc needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlayerProfile {
    /// Profile 2, version 2.0: the default, also for 1.x discs.
    #[default]
    Profile2,
    /// Profile 5, version 2.4: a 2.x index that declares 3D content.
    Profile3D,
    /// Profile 6, version 3.1: an index of version `0300` or later.
    ProfileUHD,
}

pub const PSR31_PROFILE_2_V2_0: i32 = (0x03 << 16) | 0x0200;
pub const PSR31_PROFILE_5_V2_4: i32 = (0x13 << 16) | 0x0240;
/// The profile code in the high half is zero.
#[allow(clippy::identity_op)]
pub const PSR31_PROFILE_6_V3_1: i32 = (0x00 << 16) | 0x0310;

/// The profile for a disc's index.
pub fn player_profile(index: &IndexFile) -> PlayerProfile {
    let [_, major, ..] = index.version.to_be_bytes();
    match (major, index.app_info.content_exist_flag) {
        (b'3'.., _) => PlayerProfile::ProfileUHD,
        (b'2', true) => PlayerProfile::Profile3D,
        _ => PlayerProfile::Profile2,
    }
}

impl PlayerProfile {
    pub fn psr31(self) -> i32 {
        match self {
            PlayerProfile::Profile2 => PSR31_PROFILE_2_V2_0,
            PlayerProfile::Profile3D => PSR31_PROFILE_5_V2_4,
            PlayerProfile::ProfileUHD => PSR31_PROFILE_6_V3_1,
        }
    }

    /// The profile family: 2 for profile 2.0 and 3D, 3 for UHD, which PSR31's profile code does not
    /// reveal.
    pub fn profile_family(self) -> u16 {
        match self {
            PlayerProfile::Profile2 | PlayerProfile::Profile3D => 2,
            PlayerProfile::ProfileUHD => 3,
        }
    }
}

/// The registers to set for a disc with this index, as `(PSR number, value)`. A value of -1 claims
/// every capability of the register.
pub fn disc_open_registers(index: &IndexFile) -> Vec<(i32, i32)> {
    const ALL: i32 = -1;
    let profile = player_profile(index);
    let capabilities: &[(i32, i32)] = match profile {
        PlayerProfile::Profile2 => &[],
        // Prefer 3D output; 1080p, 720p and 720p 50 Hz 3D without glasses, and interlaced 3D; any 3D.
        PlayerProfile::Profile3D => &[(21, 1), (23, 0b1111), (24, ALL)],
        // UHD capabilities, display capabilities and HDR preference; no SDR conversion preference.
        PlayerProfile::ProfileUHD => &[(25, ALL), (26, ALL), (27, ALL), (28, 0)],
    };
    let mut registers = capabilities.to_vec();
    if profile == PlayerProfile::Profile3D {
        registers.push((22, index.app_info.initial_output_mode_preference.into()));
    }
    registers.push((31, profile.psr31()));
    registers
}
