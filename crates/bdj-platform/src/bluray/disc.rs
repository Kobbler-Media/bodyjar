//! `org.bluray.ti.DiscManager` and the identity of the inserted disc.

use bdj_vm::vfs::Vfs;
use bdj_vm::Value;

use crate::bean::{string, STRING};
use crate::natutil::{self, fget_ref, fset, recv};
use crate::session::Session;
use crate::table::{abst, field, m, nop, stat, ClassDef};

const MANAGER: &str = "org/bluray/ti/DiscManager";
const DISC: &str = "org/bluray/ti/Disc";
const DISC_IMPL: &str = "org/bluray/ti/DiscImpl";
const LISTENER: &str = "(Lorg/bluray/ti/DiscStatusListener;)V";
/// Where the 128-bit disc id sits in `id.bdmv`: after the header and the organisation id.
const DISC_ID: std::ops::Range<usize> = 44..60;

/// A session plays one disc, so no status event is ever sent.
pub static CLASSES: [ClassDef; 3] = [
    ClassDef::interface(DISC).methods(&[abst("getId", "()Ljava/lang/String;")]),
    ClassDef::class(DISC_IMPL, "java/lang/Object")
        .implements(&[DISC])
        .fields(&[field("id", STRING)])
        .methods(&[m("getId", "()Ljava/lang/String;", |a, c, _| {
            Ok(Some(Value::Ref(fget_ref(c.machine(), recv(a, "getId")?, "id")?)))
        })]),
    ClassDef::class(MANAGER, "java/lang/Object").methods(&[
        stat("getDiscManager", "()Lorg/bluray/ti/DiscManager;", |_, c, _| {
            Ok(Some(Value::Ref(natutil::alloc(c.machine(), MANAGER)?)))
        }),
        m("getCurrentDisc", "()Lorg/bluray/ti/Disc;", |_, c, s| {
            let Some(Value::Ref(id)) = string(c, &disc_id(s))? else { return Ok(None) };
            let disc = natutil::alloc(c.machine(), DISC_IMPL)?;
            fset(c.machine(), disc, "id", STRING, Value::Ref(id))?;
            Ok(Some(Value::Ref(disc)))
        }),
        m("expectNextDisc", "([Ljava/lang/String;)V", nop),
        m("addDiscStatusEventListener", LISTENER, nop),
        m("removeDiscStatusEventListener", LISTENER, nop),
    ]),
];

/// The disc's identifier in hexadecimal without leading zeros; "0" when it has none.
fn disc_id(s: &Session) -> String {
    let file = s.platform_vfs().and_then(|v| v.read_file("/CERTIFICATE/id.bdmv").ok());
    let id = file.as_deref().and_then(parse_disc_id).unwrap_or(0);
    format!("{id:x}")
}

fn parse_disc_id(file: &[u8]) -> Option<u128> {
    if !file.starts_with(b"BDID") {
        return None;
    }
    Some(u128::from_be_bytes(file.get(DISC_ID)?.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_disc_id() {
        let mut file = vec![0u8; 60];
        file[..8].copy_from_slice(b"BDID0200");
        file[58] = 0x0A;
        file[59] = 0xBC;
        assert_eq!(parse_disc_id(&file), Some(0xABC));
        assert_eq!(parse_disc_id(&file[..50]), None);
        assert_eq!(parse_disc_id(&[0; 60]), None);
    }
}
