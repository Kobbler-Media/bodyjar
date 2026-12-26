//! Xlets for the JMF, register, storage, BD-Live and signing conformance tests, each launched from
//! a disc image built in memory. gen.sh rebuilds the class files from src/.
#![allow(dead_code)]

use bdj_platform::lifecycle::AppSpec;

use crate::conformance_harness::ConformanceHarness;
use crate::disc_factory;
use crate::fixture_disc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Jmf,
    Psr,
    Storage,
    Bdlive,
    Signing,
}

impl Family {
    pub fn xlet(self) -> &'static str {
        match self {
            Family::Jmf => "services/JmfXlet",
            Family::Psr => "services/PsrXlet",
            Family::Storage => "services/StoreXlet",
            Family::Bdlive => "services/BdliveXlet",
            Family::Signing => "services/SigXlet",
        }
    }

    pub fn pfx(self) -> &'static str {
        match self {
            Family::Jmf => "jm",
            Family::Psr => "ps",
            Family::Storage => "st",
            Family::Bdlive => "bl",
            Family::Signing => "sg",
        }
    }

    /// The last line the xlet prints.
    pub fn done_line(self) -> String {
        format!("{}:done", self.pfx())
    }

    pub fn disc_bits(self) -> disc_factory::DiscProfileBits {
        disc_factory::DiscProfileBits::standard_2_0()
    }

    pub fn fixture_classes(self) -> Vec<(&'static str, Vec<u8>)> {
        let jmf = || {
            vec![(
                "services/JmfXlet",
                include_bytes!("classes/services/JmfXlet.class").to_vec(),
            )]
        };
        match self {
            Family::Jmf => jmf(),
            Family::Psr => vec![
                (
                    "services/PsrXlet",
                    include_bytes!("classes/services/PsrXlet.class").to_vec(),
                ),
                // The status listener.
                (
                    "services/PsrXlet$1",
                    include_bytes!("classes/services/PsrXlet$1.class").to_vec(),
                ),
            ],
            Family::Storage => vec![(
                "services/StoreXlet",
                include_bytes!("classes/services/StoreXlet.class").to_vec(),
            )],
            Family::Bdlive => vec![(
                "services/BdliveXlet",
                include_bytes!("classes/services/BdliveXlet.class").to_vec(),
            )],
            Family::Signing => vec![(
                "services/SigXlet",
                include_bytes!("classes/services/SigXlet.class").to_vec(),
            )],
        }
    }

    pub fn unsigned_jar(self) -> Vec<u8> {
        include_bytes!("jars/unsigned.jar").to_vec()
    }

    /// The JMF disc has the two-item playlist 00800 and five one-item titles, 00250 to 00254. The
    /// others have one title.
    pub fn disc_image(self) -> Vec<u8> {
        self.disc_image_with_class(self.xlet())
    }

    pub fn disc_image_with_class(self, class: &str) -> Vec<u8> {
        match self {
            Family::Jmf => {
                let index = disc_factory::index_bytes_ex(
                    &self.disc_bits(),
                    "00001",
                    "00001",
                    &["00002", "00003", "00004", "00005", "00006"],
                );
                let mut files: Vec<(&str, Vec<u8>)> = vec![
                    ("BDMV/index.bdmv", index),
                    ("BDMV/MovieObject.bdmv", disc_factory::movie_object_bytes()),
                ];
                // Every title names the same xlet; only First Playback is launched.
                let entries = [
                    ("00001", vec!["00800"]),
                    ("00002", vec!["00250"]),
                    ("00003", vec!["00251"]),
                    ("00004", vec!["00252"]),
                    ("00005", vec!["00253"]),
                    ("00006", vec!["00254"]),
                ];
                for (name, pls) in entries {
                    let path: String = format!("BDMV/BDJO/{name}.bdjo");
                    files.push((
                        Box::leak(path.into_boxed_str()) as &str,
                        fixture_disc::bdjo_bytes(name, &pls, class, 1),
                    ));
                }
                let mpls_800 = fixture_disc::mpls_bytes(
                    &[("00800", 0, 45_000), ("00801", 45_000, 495_000)],
                    2,
                );
                files.push((
                    Box::leak("BDMV/PLAYLIST/00800.mpls".to_string().into_boxed_str()) as &str,
                    mpls_800,
                ));
                for (name, pl) in [("00250", 250), ("00251", 251), ("00252", 252), ("00253", 253), ("00254", 254)] {
                    let _ = pl;
                    let path: String = format!("BDMV/PLAYLIST/{name}.mpls");
                    files.push((
                        Box::leak(path.into_boxed_str()) as &str,
                        fixture_disc::mpls_bytes(&[(name, 0, 450_000)], 1),
                    ));
                }
                disc_factory::build_image(&files)
            }
            _ => {
                let index = disc_factory::index_bytes_ex(
                    &self.disc_bits(),
                    "00001",
                    "00001",
                    &["00001"],
                );
                let bdjo = fixture_disc::bdjo_bytes("00001", &["00800"], class, 1);
                let mpls = fixture_disc::mpls_bytes(&[("00800", 0, 45_000)], 1);
                let files: Vec<(&str, Vec<u8>)> = vec![
                    ("BDMV/index.bdmv", index),
                    ("BDMV/MovieObject.bdmv", disc_factory::movie_object_bytes()),
                    (
                        Box::leak("BDMV/BDJO/00001.bdjo".to_string().into_boxed_str()) as &str,
                        bdjo,
                    ),
                    (
                        Box::leak("BDMV/PLAYLIST/00800.mpls".to_string().into_boxed_str()) as &str,
                        mpls,
                    ),
                ];
                disc_factory::build_image(&files)
            }
        }
    }

    /// Launches the app that the disc's own BDJO names. `seed_prf` puts a permission request file
    /// next to the app before it loads.
    pub fn launch(self, seed_prf: bool) -> DiscLaunch {
        let ch = ConformanceHarness::new(&self.disc_image(), self.fixture_classes())
            .expect("the factory-minted image opens through the full path");
        self.drive(ch, seed_prf, &[])
    }

    /// Like `launch`, on a given world, with extra files written to the disc view before the app
    /// loads.
    pub fn drive(
        self,
        mut ch: ConformanceHarness,
        seed_prf: bool,
        disc_view: &[(&str, Vec<u8>)],
    ) -> DiscLaunch {
        for (path, bytes) in disc_view {
            ch.harness
                .platform_vfs()
                .disc()
                .write_file(path, bytes.as_slice())
                .expect("disc-view seed");
        }
        if seed_prf {
            ch.harness
                .platform_vfs()
                .disc()
                .write_file(
                    &bdj_platform::permissions::prf_path("/bd/home"),
                    include_bytes!("../rights/prf/request.prf"),
                )
                .expect("disc seed");
        }
        let (oid, aid, xlet_class) = ch
            .disc_app("00001")
            .expect("the disc's BDJO inventory carries the app");
        let spec = AppSpec {
            oid,
            aid,
            xlet_class,
            home: "/bd/home".to_string(),
            args: vec![],
            scope: None,
        };
        let ctx = ch
            .load_app_disc_policy(&spec, &self.unsigned_jar(), &bdj_platform::signing::TrustList::empty())
            .expect("the app loads from the disc launch");
        self.finish(ch, ctx, spec)
    }

    /// Like `drive`, with another JAR and trust list. The JAR only decides the signature status;
    /// the classes still come from this fixture.
    pub fn drive_with(
        self,
        mut ch: ConformanceHarness,
        seed_prf: bool,
        jar: &[u8],
        trust: &bdj_platform::signing::TrustList,
    ) -> DiscLaunch {
        if seed_prf {
            ch.harness
                .platform_vfs()
                .disc()
                .write_file(
                    &bdj_platform::permissions::prf_path("/bd/home"),
                    include_bytes!("../rights/prf/request.prf"),
                )
                .expect("disc seed");
        }
        let (oid, aid, xlet_class) = ch
            .disc_app("00001")
            .expect("the disc's BDJO inventory carries the app");
        let spec = AppSpec {
            oid,
            aid,
            xlet_class,
            home: "/bd/home".to_string(),
            args: vec![],
            scope: None,
        };
        let ctx = ch
            .load_app_disc_policy(&spec, jar, trust)
            .expect("the app loads from the disc launch");
        self.finish(ch, ctx, spec)
    }

    fn finish(self, mut ch: ConformanceHarness, ctx: bdj_vm::mem::JRef, spec: AppSpec) -> DiscLaunch {
        ch.harness.init_app(ctx);
        assert!(
            ch.harness.wait_state(ctx, 3, std::time::Duration::from_secs(60)),
            "init did not reach PAUSED"
        );
        ch.harness.start_app(ctx);
        assert!(
            ch.harness.wait_for(
                |h| h.captured().lines().any(|l| l == self.done_line()),
                std::time::Duration::from_secs(60)
            ),
            "the xlet never finished; captured:\n{:?}",
            ch.harness.captured().lines().collect::<Vec<_>>()
        );
        DiscLaunch { ch, ctx, spec }
    }

    /// Launches the app with PSR 31 set by hand. A disc can raise the player profile but never
    /// lower it, so profile 1.x needs this.
    pub fn launch_seeded(self, psr31: i32) -> DiscLaunch {
        self.launch_seeded_with(psr31, &self.unsigned_jar(), &[])
    }

    pub fn launch_seeded_with(
        self,
        psr31: i32,
        jar: &[u8],
        disc_view: &[(&str, Vec<u8>)],
    ) -> DiscLaunch {
        let mut ch = ConformanceHarness::new(&self.disc_image(), self.fixture_classes())
            .expect("the factory-minted image opens through the full path");
        for (path, bytes) in disc_view {
            ch.harness
                .platform_vfs()
                .disc()
                .write_file(path, bytes.as_slice())
                .expect("disc-view seed");
        }
        ch.seed_psr_setting(31, psr31);
        let spec = AppSpec {
            oid: 0x0000_110B,
            aid: 0x01,
            xlet_class: self.xlet().to_string(),
            home: "/bd/home".to_string(),
            args: vec![],
            scope: None,
        };
        let ctx = ch
            .harness
            .load_app_derived(&spec, jar, &bdj_platform::signing::TrustList::empty(), psr31)
            .expect("the app loads under the seeded profile");
        self.finish(ch, ctx, spec)
    }
}

pub struct DiscLaunch {
    pub ch: ConformanceHarness,
    pub ctx: bdj_vm::mem::JRef,
    /// What the disc's BDJO says about the app.
    pub spec: AppSpec,
}