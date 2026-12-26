//! The disc is opened over HTTP while the local store keeps its own root.
//!
//! CONFORMANCE-CELL: family-bdlive
//! SPEC-SOURCE: bdj-disc's `DiscSource` contract, libbluray bluray.c:1174-1185
//! OBSERVABLES: lines,navcalls,media,psr31
//! REDS: HttpRangeSource dropping the Range header reddens the disc open
//! TICKET: not checked against a real disc served over HTTP

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;

use bdj_disc::{HttpRangeSource, UdfImage};
use bdj_disc::PlayerProfile;
use bdj_platform::navigator::NavCall;
use bdj_vm::Vfs;

#[path = "disc_factory.rs"]
mod disc_factory;
#[path = "conformance_harness.rs"]
mod conformance_harness;
#[path = "expectations.rs"]
mod expectations;
#[path = "../playback/fixture_disc.rs"]
mod fixture_disc;
#[path = "../services/fixture.rs"]
mod family_fixture;

use conformance_harness::ConformanceHarness;
use family_fixture::Family;

const FAMILY: Family = Family::Bdlive;

/// Bytes 1 to 32, so the sums below can be checked by hand.
const DISC_SEED: &[u8] = &[1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32];

const SEED_SUM: i32 = 528;
const LOCAL_SUM: i32 = 15;

/// Answers 400 without a `Range` header, so a source that drops it cannot open the disc.
fn spawn_strict_range_server(data: Vec<u8>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            let mut head = [0u8; 8192];
            let n = match stream.read(&mut head) {
                Ok(n) if n > 0 => n,
                _ => continue,
            };
            let req = String::from_utf8_lossy(&head[..n]).to_string();
            let range = req
                .lines()
                .find_map(|l| {
                    let lower = l.to_ascii_lowercase();
                    lower
                        .strip_prefix("range: bytes=")
                        .map(|r| r.trim().to_string())
                })
                .filter(|r| r.contains('-'));
            let Some(r) = range else {
                let resp = "HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
                continue;
            };
            let (a, b) = r.split_once('-').expect("split");
            let start: u64 = a.parse().unwrap_or(0);
            let end = b
                .parse::<u64>()
                .map(|e| e.min(data.len() as u64 - 1))
                .unwrap_or(data.len() as u64 - 1);
            if start > end {
                let resp = "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
                continue;
            }
            let body = data[start as usize..=end as usize].to_vec();
            let resp = format!(
                "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {start}-{end}/{}\r\nConnection: close\r\n\r\n",
                body.len(),
                data.len()
            );
            let _ = stream.write_all(resp.as_bytes()).and_then(|_| stream.write_all(&body));
            let _ = stream.flush();
        }
    });
    format!("http://{addr}/disc.iso")
}

#[test]
fn cell_header_is_machine_checked() {
    let header = expectations::parse_cell_header(include_str!("family_bdlive.rs"))
        .expect("this file carries a valid CONFORMANCE header");
    assert_eq!(header.cell, "family-bdlive");
    assert!(header.observes("lines") && header.observes("navcalls"));
    assert!(header.observes("media") && header.observes("psr31"));
    assert!(header.ticket.is_some(), "the cell names what is unchecked");
    assert!(!header.reds.is_empty());
}

#[test]
fn the_disc_tree_arrives_over_http_while_the_local_store_keeps_its_root() {
    let url = spawn_strict_range_server(FAMILY.disc_image());
    let source: Arc<dyn bdj_disc::DiscSource> =
        Arc::new(HttpRangeSource::new(&url).expect("the source constructs"));
    let ch = ConformanceHarness::new_source(Arc::clone(&source), FAMILY.fixture_classes())
        .expect("the disc opens through the HTTP range source");

    let udf = UdfImage::open(Arc::clone(&source)).expect("the UDF layer opens over HTTP");
    let index_bytes = udf.read("/BDMV/index.bdmv").expect("the control file reads over HTTP");

    let launch = FAMILY.drive(ch, false, &[("/BDMV/index.bdmv", DISC_SEED.to_vec())]);

    assert_eq!(launch.spec.oid, 0x001C, "the BDJO's org id, read back");
    assert_eq!(launch.spec.xlet_class, "services/BdliveXlet");

    let result = launch.ch.result();

    let expected = vec![
        format!("bl:disc-read:32:{SEED_SUM}"),
        "bl:disc-list:index.bdmv".to_string(),
        "bl:disc-delete:false".to_string(),
        "bl:local-root:/LOCAL".to_string(),
        format!("bl:local-roundtrip:3:{LOCAL_SUM}"),
        "bl:merged-list:extra.txt,index.bdmv".to_string(),
        format!("bl:disc-intact:32:{SEED_SUM}"),
        "bl:vp:0".to_string(),
        "bl:done".to_string(),
    ];
    assert_eq!(result.lines, expected, "captured:\n{:?}", result.lines);

    assert_eq!(
        result.nav_calls.expect("the in-process backend records the trace"),
        vec![
            NavCall::Bdjo { name: "00001".to_string() },
            NavCall::ListBdFiles { path: "/BDMV".to_string(), bd_rom_only: true },
            NavCall::ListBdFiles { path: "/BDMV".to_string(), bd_rom_only: false },
            NavCall::SetVirtualPackage { path: "/LOCAL/vp".to_string(), backup: true },
        ],
    );
    assert!(result.media_ring.is_empty(), "media: {:?}", result.media_ring);
    assert_eq!(launch.ch.profile, PlayerProfile::Profile2);
    assert_eq!(result.psr31, 0x0003_0200);

    assert_eq!(udf.read("/BDMV/index.bdmv").expect("the live source"), index_bytes);

    assert!(
        launch
            .ch
            .harness
            .platform_vfs()
            .overlay()
            .exists("/BDMV/extra.txt"),
        "the overlay write is the overlay's"
    );
}