//! Writes a disc in the form the oracle reads.

use bdj_disc::bdmv::MovieObjectFile;

use crate::support::cmd;

const IG_PID: u16 = 0x1400;
const PACKETS_PER_UNIT: usize = 32;

pub fn movie_object_file(movie: &MovieObjectFile) -> Vec<u8> {
    let mut body = vec![0; 4];
    body.extend((movie.objects.len() as u16).to_be_bytes());
    for object in &movie.objects {
        body.extend([u8::from(object.resume_intention_flag) << 7, 0]);
        body.extend((object.commands.len() as u16).to_be_bytes());
        object.commands.iter().for_each(|c| body.extend(cmd::encode(c)));
    }
    let mut out = b"MOBJ0200".to_vec();
    out.resize(40, 0);
    out.extend((body.len() as u32).to_be_bytes());
    out.extend(body);
    out
}

/// Packs PES payloads into BDAV aligned units.
pub fn transport_stream(payloads: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    for payload in payloads {
        let header = [0x80, 0x80, 5, 0x21, 0, 1, 0, 1];
        let len = (payload.len() + header.len()) as u16;
        let mut pes = vec![0, 0, 1, 0xbd];
        pes.extend(len.to_be_bytes());
        pes.extend(header);
        pes.extend(payload);
        for (i, chunk) in pes.chunks(184).enumerate() {
            packet(&mut out, IG_PID, i == 0, chunk);
        }
    }
    while out.len() % (PACKETS_PER_UNIT * 192) != 0 {
        packet(&mut out, 0x1fff, false, &[0xff; 184]);
    }
    out
}

fn packet(out: &mut Vec<u8>, pid: u16, start: bool, data: &[u8]) {
    let stuffing = 184 - data.len();
    out.extend([0, 0, 0, 0, 0x47, u8::from(start) << 6 | (pid >> 8) as u8, pid as u8]);
    out.push(if stuffing > 0 { 0x30 } else { 0x10 });
    if stuffing > 0 {
        out.push(stuffing as u8 - 1);
        if stuffing > 1 {
            out.push(0);
            out.resize(out.len() + stuffing - 2, 0xff);
        }
    }
    out.extend(data);
}
