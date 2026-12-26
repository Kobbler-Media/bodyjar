//! A disc whose BD-J and HDMV titles start each other.

mod common;

use std::sync::Arc;
use std::time::Duration;

use bdj_disc::{DirEntry, DiscFiles, DiscSource, FolderFiles};
use bodyjar::{Event, Key, KeyAction};
use common::{disc_image, Host};

/// Where the index keeps its second title.
const SECOND_TITLE: usize = 0x78;
const HDMV_OBJECT_1: [u8; 12] = [0x40, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0];

const JUMP_TITLE: u32 = 0x2181_0000;
const PLAY_PLAYLIST: u32 = 0x2280_0000;
const ADD: u32 = 0x5040_0003;
/// Where the titles of `bdj-titles` count their visits.
const VISITS: u32 = 20;

/// `bdj-titles` with an HDMV title in place of its second one.
struct Mixed(FolderFiles);

impl DiscFiles for Mixed {
    fn open(&self, path: &str) -> bdj_disc::Result<Box<dyn DiscSource>> {
        match path.rsplit('/').next() {
            Some("index.bdmv") => {
                let mut index = self.0.read(path)?;
                index[SECOND_TITLE..][..12].copy_from_slice(&HDMV_OBJECT_1);
                Ok(Box::new(Bytes(index)))
            }
            Some("MovieObject.bdmv") => Ok(Box::new(Bytes(movie_objects(&[
                &[[JUMP_TITLE, 1, 0]],
                &[[ADD, VISITS, 10], [PLAY_PLAYLIST, 1, 0], [JUMP_TITLE, 3, 0]],
            ])))),
            _ => self.0.open(path),
        }
    }

    fn list(&self, dir: &str) -> bdj_disc::Result<Vec<DirEntry>> {
        self.0.list(dir)
    }
}

struct Bytes(Vec<u8>);

impl DiscSource for Bytes {
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> bdj_disc::Result<()> {
        buf.copy_from_slice(&self.0[offset as usize..][..buf.len()]);
        Ok(())
    }

    fn len(&self) -> u64 {
        self.0.len() as u64
    }
}

fn movie_objects(objects: &[&[[u32; 3]]]) -> Vec<u8> {
    let mut body = vec![0; 4];
    body.extend((objects.len() as u16).to_be_bytes());
    for commands in objects {
        body.extend([0, 0]);
        body.extend((commands.len() as u16).to_be_bytes());
        body.extend(commands.iter().flatten().flat_map(|word| word.to_be_bytes()));
    }
    let mut file = b"MOBJ0200".to_vec();
    file.resize(40, 0);
    file.extend((body.len() as u32).to_be_bytes());
    file.extend(body);
    file
}

fn mixed_disc() -> Host {
    let folder = disc_image("bdj-titles").with_extension("");
    Host::with_files(Arc::new(Mixed(FolderFiles::open(&folder).unwrap())))
}

fn said(host: &Host) -> Vec<String> {
    host.printed().iter().filter_map(|line| Some(line.split_once("TRACE ")?.1.into())).collect()
}

fn says(host: &mut Host, line: &str) {
    for _ in 0..100 {
        if said(host).iter().any(|l| l == line) {
            return;
        }
        host.run(Duration::from_millis(100));
    }
    panic!("not said: {line}; but {:#?}", said(host));
}

#[test]
#[ignore = "needs the built test discs"]
fn titles_of_both_kinds_start_each_other_and_share_registers() {
    let mut host = mixed_disc();
    host.player.play().unwrap();
    says(&mut host, "title 1 visit 1");
    host.player.key(Key::RIGHT, KeyAction::Click).unwrap();
    says(&mut host, "title 3 visit 12");
    let mut order = host.take_events();
    order.retain(|e| matches!(e, Event::Title(_) | Event::Playlist(_)));
    // Like libbluray, titles are announced on the way in and once they run.
    order.dedup();
    assert_eq!(order, [Event::Title(0xffff), Event::Title(1), Event::Title(2), Event::Playlist(1), Event::Title(3)]);
}

#[test]
#[ignore = "needs the built test discs"]
fn the_menu_key_leaves_an_hdmv_film_for_a_bdj_menu() {
    let mut host = mixed_disc();
    host.player.play().unwrap();
    says(&mut host, "title 1 visit 1");
    host.player.play_title(2).unwrap();
    assert!(host.run_until(Duration::from_secs(5), |e| *e == Event::Playlist(1)));
    host.player.menu_call().unwrap();
    says(&mut host, "title 0 visit 12");
}
