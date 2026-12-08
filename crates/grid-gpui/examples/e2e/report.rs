// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a run leaves behind: `results.json`, `status.md`, a video of each
//! failure and the frames marked for a look.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

pub enum Outcome {
    Pass,
    Fail(String),
}

pub struct Record {
    pub name: &'static str,
    pub feature: &'static str,
    pub outcome: Outcome,
    pub steps: Vec<String>,
    pub millis: u128,
    /// The failure's video, or its frames when no encoder is there.
    pub video: Option<PathBuf>,
    pub looks: Vec<(PathBuf, String)>,
}

/// Turns a scenario's frames into `<folder>/<name>.mp4`, two
/// frames a second so each step can be read. Keeps the frames when no
/// encoder is installed, and says where they are.
pub fn video(out: &Path, folder: &str, name: &str, frames: &Path) -> Option<PathBuf> {
    let count = std::fs::read_dir(frames).ok()?.count();
    if count == 0 {
        return None;
    }
    let dir = out.join(folder);
    std::fs::create_dir_all(&dir).ok()?;
    let file = dir.join(format!("{name}.mp4"));
    let encoded = Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-framerate", "2", "-i"])
        .arg(frames.join("%04d.png"))
        .args(["-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2", "-pix_fmt", "yuv420p", "-c:v", "libx264"])
        .arg(&file)
        .status()
        .map(|status| status.success())
        .unwrap_or(false);
    if encoded {
        let _ = std::fs::remove_dir_all(frames);
        return Some(file);
    }
    let kept = dir.join(name);
    let _ = std::fs::remove_dir_all(&kept);
    std::fs::rename(frames, &kept).ok()?;
    Some(kept)
}

fn json(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn relative(out: &Path, path: &Path) -> String {
    path.strip_prefix(out).unwrap_or(path).to_string_lossy().replace('\\', "/")
}

pub struct Run<'a> {
    pub out: &'a Path,
    pub platform: String,
    pub renders: bool,
    pub results: &'a [Record],
}

impl Run<'_> {
    pub fn failed(&self) -> usize {
        self.results.iter().filter(|r| matches!(r.outcome, Outcome::Fail(_))).count()
    }

    pub fn write(&self) -> std::io::Result<()> {
        std::fs::write(self.out.join("results.json"), self.json())?;
        std::fs::write(self.out.join("status.md"), self.markdown())?;
        let mut looks = String::new();
        for r in self.results {
            for (image, question) in &r.looks {
                let image = json(&relative(self.out, image));
                let (name, question) = (json(r.name), json(question));
                let _ = writeln!(
                    looks,
                    "{{\"scenario\": {name}, \"image\": {image}, \"question\": {question}}}"
                );
            }
        }
        std::fs::write(self.out.join("looks.jsonl"), looks)
    }

    fn json(&self) -> String {
        let mut s = String::from("{\n");
        let _ = writeln!(s, "  \"platform\": {},", json(&self.platform));
        let _ = writeln!(s, "  \"renderer\": {},", self.renders);
        let _ = writeln!(s, "  \"passed\": {},", self.results.len() - self.failed());
        let _ = writeln!(s, "  \"failed\": {},", self.failed());
        s.push_str("  \"scenarios\": [\n");
        for (i, r) in self.results.iter().enumerate() {
            let (result, message) = match &r.outcome {
                Outcome::Pass => ("pass", String::new()),
                Outcome::Fail(m) => ("fail", m.clone()),
            };
            let steps: Vec<String> = r.steps.iter().map(|step| json(step)).collect();
            let video = r.video.as_ref().map(|v| json(&relative(self.out, v)));
            let looks: Vec<String> =
                r.looks.iter().map(|(p, _)| json(&relative(self.out, p))).collect();
            let _ = write!(
                s,
                "    {{\"name\": {}, \"feature\": {}, \"result\": \"{result}\", \"message\": {}, \
                 \"ms\": {}, \"video\": {}, \"looks\": [{}], \"steps\": [{}]}}",
                json(r.name),
                json(r.feature),
                json(&message),
                r.millis,
                video.unwrap_or_else(|| "null".into()),
                looks.join(", "),
                steps.join(", "),
            );
            s.push_str(if i + 1 < self.results.len() { ",\n" } else { "\n" });
        }
        s.push_str("  ]\n}\n");
        s
    }

    fn markdown(&self) -> String {
        let mut s = String::new();
        let renderer = if self.renders {
            "real renderer, frames saved"
        } else {
            "no offscreen renderer here: checks ran, no frames or videos"
        };
        let _ = writeln!(s, "Grid end-to-end on {} ({renderer}).", self.platform);
        let _ = writeln!(s);
        let _ = writeln!(
            s,
            "{} scenarios: {} pass, {} fail.",
            self.results.len(),
            self.results.len() - self.failed(),
            self.failed()
        );
        let _ = writeln!(s);
        let _ = writeln!(s, "| Scenario | Feature | Result | Time | Video |");
        let _ = writeln!(s, "| --- | --- | --- | --- | --- |");
        for r in self.results {
            let result = match &r.outcome {
                Outcome::Pass => "pass".to_owned(),
                Outcome::Fail(m) => format!("**fail**: {}", m.replace('|', "/").replace('\n', " ")),
            };
            let video = r.video.as_ref().map(|v| relative(self.out, v)).unwrap_or_default();
            let _ = writeln!(
                s,
                "| {} | {} | {result} | {} ms | {video} |",
                r.name, r.feature, r.millis
            );
        }
        s
    }
}
