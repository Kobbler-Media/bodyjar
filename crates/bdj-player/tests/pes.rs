mod common;

use bdj_player::PesPacket;
use common::{pes_packets, Mux, MENU, VIDEO};

fn mux(write: impl FnOnce(&mut Mux)) -> Vec<u8> {
    let mut mux = Mux {
        tag: 7,
        ..Default::default()
    };
    write(&mut mux);
    mux.out
}

fn sizes(source_packets: &[u8]) -> Vec<(Option<u64>, usize)> {
    pes_packets(source_packets, MENU)
        .iter()
        .map(|p: &PesPacket| (p.pts, p.data.len()))
        .collect()
}

#[test]
fn packets_of_other_streams_are_ignored() {
    let ts = mux(|m| {
        m.pes(VIDEO, Some(1), 5000);
        m.pes(MENU, Some(0x1_FFFF_FFFF), 1000);
        m.pes(VIDEO, Some(2), 10);
        m.pes(MENU, None, 3);
    });
    assert_eq!(sizes(&ts), [(Some(0x1_FFFF_FFFF), 1000), (None, 3)]);
}

#[test]
fn a_packet_of_unstated_length_ends_where_the_next_begins() {
    let ts = mux(|m| {
        m.pes_with_length(MENU, Some(1), 900, false);
        m.pes_with_length(MENU, Some(2), 400, false);
    });
    assert_eq!(sizes(&ts), [(Some(1), 900), (Some(2), 400)]);
}

#[test]
fn a_packet_with_a_gap_is_dropped_and_a_repeat_is_not() {
    let whole = mux(|m| {
        m.pes(MENU, Some(1), 1000);
        m.pes(MENU, Some(2), 1000);
    });
    let packet = |i: usize| &whole[i * 192..(i + 1) * 192];
    let count = whole.len() / 192;
    for missing in [0, 2, 5] {
        let damaged: Vec<_> = (0..count)
            .filter(|&i| i != missing)
            .flat_map(packet)
            .copied()
            .collect();
        assert_eq!(
            sizes(&damaged),
            [(Some(2), 1000)],
            "packet {missing} missing"
        );
    }
    let repeated: Vec<_> = (0..count)
        .flat_map(|i| [packet(i), packet(i)].concat())
        .collect();
    assert_eq!(sizes(&repeated), sizes(&whole));
}
