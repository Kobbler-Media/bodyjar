//! `sound.bdmv`, the disc's interactive sounds, as far as their players need it.

const HEADER: usize = 40;
const TABLE: usize = HEADER + 6;
const ENTRY: usize = 10;
const SAMPLES_PER_SECOND: u64 = 48_000;
const BYTES_PER_SAMPLE: u64 = 2;
const STEREO: u8 = 3;

/// How long a sound lasts in milliseconds; 0 if the file has no such sound.
pub fn length(file: &[u8], id: u8) -> i32 {
    let entry = TABLE + usize::from(id) * ENTRY;
    let known = file.get(HEADER + 5).is_some_and(|count| id < *count);
    let Some(entry) = file.get(entry..entry + ENTRY).filter(|_| known) else { return 0 };
    let channels = if entry[0] >> 4 == STEREO { 2 } else { 1 };
    let bytes = u32::from_be_bytes([entry[6], entry[7], entry[8], entry[9]]);
    let ms = u64::from(bytes) * 1000 / (SAMPLES_PER_SECOND * BYTES_PER_SAMPLE * channels);
    i32::try_from(ms).unwrap_or(i32::MAX)
}

#[cfg(test)]
mod tests {
    use super::length;

    #[test]
    fn lengths_follow_the_channel_count_and_unknown_sounds_have_none() {
        let mut file = vec![0; 40];
        file.extend([0, 0, 0, 22, 0, 2]);
        file.extend([0x11, 0x40, 0, 0, 0, 0, 0, 1, 0x77, 0]);
        file.extend([0x31, 0x40, 0, 0, 0, 0, 0, 1, 0x77, 0]);
        let cases = [(0, 1000), (1, 500), (2, 0), (255, 0)];
        for (id, ms) in cases {
            assert_eq!(length(&file, id), ms, "sound {id}");
        }
        assert_eq!(length(&file[..50], 0), 0, "a cut table");
        assert_eq!(length(&[], 0), 0);
    }
}
