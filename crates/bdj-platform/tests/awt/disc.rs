use std::sync::{Arc, Mutex};

use bdj_platform::bluray::vfs::PlatformVfs;
use bdj_platform::harness::Harness;
use bdj_vm::MemoryVfs;

use crate::driver::{expect, launch};
use crate::fixture_disc::{bdjo_bytes_ex, disc_player, index_bytes, mpls_bytes};
use crate::support::harness;

const XLET: &str = "awt/DiscXlet";

fn on_disc(files: Vec<(&str, Vec<u8>)>) -> Harness {
    let mut h = harness();
    let disc = MemoryVfs::new();
    for (path, bytes) in files {
        disc.insert(path, bytes);
    }
    h.set_platform_vfs(Arc::new(PlatformVfs::new(Arc::new(disc))));
    h
}

#[test]
fn titles_describe_what_they_play() {
    let mut id = vec![0; 60];
    id[..4].copy_from_slice(b"BDID");
    id[59] = 0x2A;
    let mut h = on_disc(vec![
        ("/BDMV/index.bdmv", index_bytes("00001", "00001", &["00002"])),
        ("/BDMV/BDJO/00001.bdjo", bdjo_bytes_ex("00001", &["00800"], "x/Menu", 1, false, false)),
        ("/BDMV/BDJO/00002.bdjo", bdjo_bytes_ex("00002", &["00250"], "x/Extra", 2, false, true)),
        ("/BDMV/PLAYLIST/00800.mpls", mpls_bytes(&[("00010", 0, 45000), ("00011", 0, 45000)], 1)),
        ("/CERTIFICATE/id.bdmv", id),
    ]);
    h.open(Arc::new(Mutex::new(disc_player())));
    launch(&mut h, XLET, "titles", 2);
    for line in [
        "service Top Menu BDJ_MOVIE bd://0 false",
        "service Title 1 BDJ_MOVIE bd://1 true",
        "service First Playback BDJ_MOVIE bd://ffff false",
        "movies 3",
        "list 800 00800 2 bd://PLAYLIST:00800.ITEM:00001",
        "part VIDEO 1 MPEG4_AVC_VIDEO  -1 true",
        "part AUDIO 1 DOLBY_AC3_AUDIO eng -1 true",
        "title 9 javax.tv.locator.InvalidLocatorException",
        "playlist javax.tv.locator.InvalidLocatorException",
        "disc 2a",
    ] {
        expect(&mut h, line);
    }
}

#[test]
fn a_jar_attaches_as_a_service_domain() {
    let mut h = on_disc(vec![("/BDMV/JAR/00001.jar!/text/hello.txt", b"hello\n".to_vec())]);
    launch(&mut h, XLET, "domains", 2);
    for line in [
        "unattached org.dvb.dsmcc.NotLoadedException",
        "missing jar org.dvb.dsmcc.DSMCCException",
        "not a jar org.dvb.dsmcc.DSMCCException",
        "carousel org.dvb.dsmcc.MPEGDeliveryException",
        "attached true /BDMV/JAR/00001.jar!",
        "loaded truetrue",
        "read hello",
        "url true",
        "stream org.dvb.dsmcc.IllegalObjectTypeException",
        "stream org.dvb.dsmcc.NotLoadedException",
        "absent org.dvb.dsmcc.InvalidPathNameException",
        "abort org.dvb.dsmcc.NothingToAbortException",
        "detached true",
    ] {
        expect(&mut h, line);
    }
}
