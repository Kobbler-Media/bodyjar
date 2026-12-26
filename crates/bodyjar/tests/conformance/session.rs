//! Performs a disc's script.

use std::collections::BTreeMap;
use std::time::Duration;

use bodyjar::{Key, KeyAction};

use crate::common::screen::Picture;
use crate::common::{describe, Host};
use crate::manifest::Entry;

#[derive(Default)]
pub struct Seen {
    pub completed: bool,
    pub trace: Vec<String>,
    pub xlet: Vec<String>,
    /// Everything the disc printed, and errors.
    pub printed: Vec<String>,
    pub frames: BTreeMap<String, Picture>,
}

pub fn perform(entry: &Entry, mut host: Host) -> Seen {
    let mut seen = Seen { completed: true, ..Seen::default() };
    for line in &entry.input {
        let words: Vec<&str> = line.split_whitespace().collect();
        if let Err(problem) = step(&mut host, &words, &mut seen) {
            seen.trace.push(problem);
            seen.completed = false;
            break;
        }
        collect(&mut host, &mut seen.trace);
    }
    seen.printed = host.printed();
    seen.xlet = seen.printed.iter().filter_map(|l| Some(l.split_once("TRACE ")?.1.into())).collect();
    seen
}

fn collect(host: &mut Host, trace: &mut Vec<String>) {
    let mut lines: Vec<_> = host.take_events().iter().filter_map(describe).collect();
    lines.dedup();
    trace.extend(lines);
}

fn step(host: &mut Host, words: &[&str], seen: &mut Seen) -> Result<(), String> {
    let number = |i: usize| words.get(i).and_then(|w| w.parse::<i64>().ok()).unwrap_or(-1);
    let seconds = |i: usize, default| {
        Duration::from_secs_f64(words.get(i).and_then(|w| w.parse().ok()).unwrap_or(default))
    };
    let player = host.player.clone();
    match words[0] {
        "play" => player.play().map_err(|e| e.to_string())?,
        "run" => host.run(seconds(1, 0.0)),
        "until" => {
            let wanted = |line: &str| match line.split_once(' ') {
                Some((name, param)) => name == words[1] && (number(2) < 0 || param == words[2]),
                None => false,
            };
            if !host.run_until(seconds(3, 20.0), |e| describe(e).is_some_and(|l| wanted(&l))) {
                return Err(format!("timeout: {}", words.join(" ")));
            }
        }
        "key" => {
            seen.trace.push(words.join(" "));
            let _ = player.key(key(words[1]), KeyAction::Click);
        }
        "mouse" => {
            player.pointer_move(number(1) as u32, number(2) as u32);
        }
        "click" => {
            let (x, y) = (number(1) as u32, number(2) as u32);
            let _ = player.pointer_press(x, y);
            let _ = player.pointer_release(x, y);
        }
        "menu" => seen.trace.push(format!("menu {}", u8::from(player.menu_call().is_ok()))),
        "title" => {
            let started = player.play_title(number(1) as u32).is_ok();
            seen.trace.push(format!("title {} {}", words[1], u8::from(started)));
        }
        "shot" => {
            seen.frames.insert(words[1].into(), host.screen.picture());
        }
        "frames" => {
            let changes = host.screen.take_changes();
            if number(1) > 0 {
                let enough = if changes >= number(1) as usize { "yes" } else { "no" };
                seen.trace.push(format!("frames >={} {enough}", words[1]));
            }
        }
        other => return Err(format!("unknown step: {other}")),
    }
    Ok(())
}

fn key(name: &str) -> Key {
    match name {
        "up" => Key::UP,
        "down" => Key::DOWN,
        "left" => Key::LEFT,
        "right" => Key::RIGHT,
        "enter" => Key::ENTER,
        "popup" => Key::POPUP,
        "red" => Key::RED,
        "green" => Key::GREEN,
        "blue" => Key::BLUE,
        digit => Key::digit(digit.parse().unwrap()),
    }
}
