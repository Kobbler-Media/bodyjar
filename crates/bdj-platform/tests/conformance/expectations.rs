//! Parses the header every conformance file carries in its module comment. Tests read it, so each
//! entry must stay on one line.
//!
//! ```text
//! CONFORMANCE-CELL: kebab-case id
//! SPEC-SOURCE: where the expected values come from, never the code under test
//! OBSERVABLES: a subset of lines,navcalls,media,psr31
//! REDS: changes that must break a test, as "<change> reddens <assertion>", separated by ;
//! TICKET: an open question (optional)
//! ```
#![allow(dead_code)]

pub const OBSERVABLE_CHANNELS: [&str; 4] = ["lines", "navcalls", "media", "psr31"];

/// TICKET is optional.
pub const REQUIRED_KEYS: [&str; 4] = ["CONFORMANCE-CELL", "SPEC-SOURCE", "OBSERVABLES", "REDS"];

#[derive(Debug, Clone, PartialEq)]
pub struct CellHeader {
    pub cell: String,
    pub spec_source: String,
    pub observables: Vec<String>,
    /// Change and the assertion it breaks.
    pub reds: Vec<(String, String)>,
    pub ticket: Option<String>,
}

impl CellHeader {
    pub fn observes(&self, channel: &str) -> bool {
        self.observables.iter().any(|o| o == channel)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CellError {
    /// 1-based, or 0 when a key is missing.
    pub line: usize,
    pub what: String,
}

/// Reads the `//! KEY: value` lines and skips other text. An unknown key in capitals is an error.
pub fn parse_cell_header(src: &str) -> Result<CellHeader, CellError> {
    let mut cell: Option<(usize, String)> = None;
    let mut spec_source: Option<(usize, String)> = None;
    let mut observables: Option<(usize, String)> = None;
    let mut reds: Option<(usize, String)> = None;
    let mut ticket: Option<(usize, String)> = None;

    for (i, raw) in src.lines().enumerate() {
        let line_no = i + 1;
        let trimmed = raw.trim_start();
        let Some(rest) = trimmed.strip_prefix("//!") else {
            continue;
        };
        let rest = rest.strip_prefix(' ').unwrap_or(rest);
        // A key is capitals, digits and dashes.
        let Some(colon) = rest.find(':') else {
            continue;
        };
        let key = &rest[..colon];
        if key.is_empty() || !key.chars().all(|c| c.is_ascii_uppercase() || c == '-' || c.is_ascii_digit()) {
            continue;
        }
        let value = rest[colon + 1..].trim().to_string();
        let known = matches!(
            key,
            "CONFORMANCE-CELL" | "SPEC-SOURCE" | "OBSERVABLES" | "REDS" | "TICKET"
        );
        if !known {
            return Err(CellError {
                line: line_no,
                what: format!("unknown header key {key:?} (the known keys: CONFORMANCE-CELL, SPEC-SOURCE, OBSERVABLES, REDS, TICKET)"),
            });
        }
        if value.is_empty() {
            return Err(CellError {
                line: line_no,
                what: format!("{key} is empty"),
            });
        }
        match key {
            "CONFORMANCE-CELL" => cell = Some((line_no, value)),
            "SPEC-SOURCE" => spec_source = Some((line_no, value)),
            "OBSERVABLES" => observables = Some((line_no, value)),
            "REDS" => reds = Some((line_no, value)),
            _ => ticket = Some((line_no, value)),
        }
    }

    let (cell_line, cell) = cell.ok_or_else(|| CellError {
        line: 0,
        what: "missing CONFORMANCE-CELL".into(),
    })?;
    let (_src_line, spec_source) = spec_source.ok_or_else(|| CellError {
        line: 0,
        what: "missing SPEC-SOURCE".into(),
    })?;
    let (obs_line, obs) = observables.ok_or_else(|| CellError {
        line: 0,
        what: "missing OBSERVABLES".into(),
    })?;
    let (reds_line, reds) = reds.ok_or_else(|| CellError {
        line: 0,
        what: "missing REDS".into(),
    })?;

    let cell = validate_kebab(cell_line, &cell)?;
    let observables = validate_observables(obs_line, &obs)?;

    let mut red_pairs = Vec::new();
    for part in reds.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some(sep) = part.to_lowercase().find(" redden") else {
            return Err(CellError {
                line: reds_line,
                what: format!(
                    "REDS entry {part:?} is not in the \"<mutation> reddens <assertion>\" shape"
                ),
            });
        };
        let mutation = part[..sep].trim().to_string();
        let assertion = part[sep..].trim().to_string();
        if mutation.is_empty() || assertion.trim().len() < " redden".len() {
            return Err(CellError {
                line: reds_line,
                what: format!("REDS entry {part:?} has an empty half"),
            });
        }
        red_pairs.push((mutation, assertion));
    }
    if red_pairs.is_empty() {
        return Err(CellError {
            line: reds_line,
            what: "REDS names no mutations — every pin carries at least one".into(),
        });
    }

    Ok(CellHeader {
        cell,
        spec_source,
        observables,
        reds: red_pairs,
        ticket: ticket.map(|(_, t)| t),
    })
}

fn validate_kebab(line: usize, v: &str) -> Result<String, CellError> {
    let ok = !v.is_empty()
        && v
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
        && !v.starts_with('-')
        && !v.ends_with('-');
    if ok {
        Ok(v.to_string())
    } else {
        Err(CellError {
            line,
            what: format!("cell id {v:?} is not kebab/underscore-case"),
        })
    }
}

fn validate_observables(line: usize, v: &str) -> Result<Vec<String>, CellError> {
    let mut out = Vec::new();
    for part in v.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if !OBSERVABLE_CHANNELS.contains(&part) {
            return Err(CellError {
                line,
                what: format!(
                    "observable {part:?} is not one of the four channels: \
                    {:?}",
                    OBSERVABLE_CHANNELS
                ),
            });
        }
        if !out.iter().any(|o| o == part) {
            out.push(part.to_string());
        }
    }
    if out.is_empty() {
        return Err(CellError {
            line,
            what: "OBSERVABLES names no channel".into(),
        });
    }
    Ok(out)
}