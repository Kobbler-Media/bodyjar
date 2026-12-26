//! The `bd://` locator grammar the player routes by. Applications see it through
//! `java/src/org/bluray/net/BDLocator.java`, which accepts the same addresses:
//!
//! ```text
//! bd://[<32-hex-disc>.]<title-hex>[.PLAYLIST:<n>[.ITEM:<i>][.MARK:<m>][.A1:<x>&P:<y>]]
//! bd://SOUND:<hex>
//! bd://JAR:<nnnnn>[<path>]
//! ```

pub const BD_LOCATOR: &str = "org/bluray/net/BDLocator";

/// The parts of a `bd://` locator; numbers are -1 when absent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BdParts {
    /// The disc id, 32 hexadecimal digits.
    pub disc: Option<String>,
    /// Hexadecimal in the address.
    pub title: i32,
    pub playlist: i32,
    pub playitem: i32,
    pub mark: i32,
    pub jar: i32,
    /// Hexadecimal in the address.
    pub sound: i32,
}

impl Default for BdParts {
    fn default() -> BdParts {
        BdParts { disc: None, title: -1, playlist: -1, playitem: -1, mark: -1, jar: -1, sound: -1 }
    }
}

/// "Resume" and First Playback.
const SPECIAL_TITLES: [i32; 2] = [65534, 65535];

/// Parse a `bd://` locator; `None` when it is malformed or a number is out of range.
pub fn parse(url: &str) -> Option<BdParts> {
    let address = url.strip_prefix("bd://")?;
    let mut parts = BdParts::default();
    if let Some(id) = address.strip_prefix("SOUND:") {
        parts.sound = number(id, 16, 127)?;
        return Some(parts);
    }
    if let Some(file) = address.strip_prefix("JAR:") {
        parts.jar = number(file.get(..5)?, 10, 99_999)?;
        return Some(parts);
    }

    let mut elements = address.split('.').peekable();
    parts.disc = elements.next_if(|e| is_disc_id(e)).map(str::to_string);
    if let Some(title) = elements.next_if(|e| e.len() <= 4) {
        parts.title = number(title, 16, i32::MAX)?;
        if parts.title > 999 && !SPECIAL_TITLES.contains(&parts.title) {
            return None;
        }
    }
    if let Some(playlist) = elements.next() {
        parts.playlist = number(playlist.strip_prefix("PLAYLIST:")?, 10, 1999)?;
    }
    for element in elements {
        match element.split_once(':')? {
            ("ITEM", index) => parts.playitem = number(index, 10, 998)?,
            ("MARK", index) => parts.mark = number(index, 10, 998)?,
            // Which streams to present: the player keeps its own choice.
            _ if element.split('&').all(is_component) => {}
            _ => return None,
        }
    }
    (parts.title >= 0 || parts.playlist >= 0).then_some(parts)
}

fn number(digits: &str, radix: u32, max: i32) -> Option<i32> {
    i32::from_str_radix(digits, radix).ok().filter(|n| (0..=max).contains(n))
}

fn is_disc_id(element: &str) -> bool {
    element.len() == 32 && element.chars().all(|c| c.is_ascii_hexdigit())
}

fn is_component(tag: &str) -> bool {
    tag.split_once(':').is_some_and(|(kind, n)| {
        matches!(kind, "A1" | "A2" | "V1" | "V2" | "P") && n.parse::<u32>().is_ok()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn component_tags_follow_a_playlist() {
        let parts = parse("bd://2.PLAYLIST:00010.ITEM:00001.A1:2&P:3").expect("tagged playlist");
        assert_eq!((parts.title, parts.playlist, parts.playitem), (2, 10, 1));
        assert_eq!(parse("bd://A1:2"), None);
        assert_eq!(parse("bd://PLAYLIST:00010.A3:2"), None);
    }

    #[test]
    fn a_title_may_follow_a_disc_id() {
        let disc = "0123456789abcdef0123456789ABCDEF";
        let parts = parse(&format!("bd://{disc}.ffff.PLAYLIST:00001.MARK:00002")).expect("full address");
        assert_eq!((parts.disc.as_deref(), parts.title, parts.playlist, parts.mark), (Some(disc), 65535, 1, 2));
        assert_eq!(parse(&format!("bd://{disc}")), None);
    }

    #[test]
    fn numbers_out_of_range_are_refused() {
        for bad in ["3e8", "PLAYLIST:02000", "1.PLAYLIST:1.ITEM:999", "1.PLAYLIST:1.MARK:-1", "SOUND:80", "JAR:0001", "1.2", ""] {
            assert_eq!(parse(&format!("bd://{bad}")), None, "{bad}");
        }
    }
}
