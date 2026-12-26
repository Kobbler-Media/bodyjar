//! A disc image read through two functions of the host.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use bdj_disc::DiscSource;

// `run.js` implements them. Offsets are f64, which JavaScript can pass and which is exact up to 2^53.
#[link(wasm_import_module = "env")]
extern "C" {
    /// The image's size in bytes, or NaN on failure.
    fn js_disc_total(url: *const u8, url_len: i32) -> f64;

    /// Reads the bytes from `start` to `end`, both included. Returns how many were written to
    /// `out`, or -1 on failure.
    fn js_fetch_range(
        url: *const u8,
        url_len: i32,
        start: f64,
        end: f64,
        out: *mut u8,
        out_cap: i32,
    ) -> i32;
}

pub struct FetchDiscSource {
    url: String,
    len: AtomicU64,
}

impl FetchDiscSource {
    /// Asks for the size once. Fails if the answer is negative or NaN.
    pub fn new(url: &str) -> bdj_disc::Result<Self> {
        let total = unsafe { js_disc_total(url.as_ptr(), url.len() as i32) };
        if total.is_nan() || total < 0.0 {
            return Err(bdj_disc::Error::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("js_disc_total({url}) answered {total} — not a size"),
            )));
        }
        Ok(Self {
            url: url.to_string(),
            len: AtomicU64::new(total as u64),
        })
    }
}

impl DiscSource for FetchDiscSource {
    /// Tries a failed or short read again up to three times.
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> bdj_disc::Result<()> {
        if buf.is_empty() {
            return Ok(());
        }
        let end = offset.saturating_add(buf.len() as u64 - 1);
        let backoffs = [50u64, 100, 200];
        let mut attempt = 0usize;
        loop {
            let written = unsafe {
                js_fetch_range(
                    self.url.as_ptr(),
                    self.url.len() as i32,
                    offset as f64,
                    end as f64,
                    buf.as_mut_ptr(),
                    buf.len() as i32,
                )
            };
            if written as usize == buf.len() {
                return Ok(());
            }
            let short = written >= 0;
            if attempt >= backoffs.len() {
                return Err(bdj_disc::Error::Io(std::io::Error::new(
                    if short {
                        std::io::ErrorKind::UnexpectedEof
                    } else {
                        std::io::ErrorKind::Other
                    },
                    format!(
                        "js_fetch_range({} ..={end}) answered {written} bytes, wanted {}",
                        offset,
                        buf.len()
                    ),
                )));
            }
            std::thread::sleep(Duration::from_millis(backoffs[attempt]));
            attempt += 1;
        }
    }

    fn len(&self) -> u64 {
        self.len.load(Ordering::Relaxed)
    }
}
