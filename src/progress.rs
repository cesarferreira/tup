//! The results table, drawn while a command works. Every tool's row is on screen
//! from the start and redrawn in place: a spinner and what the tool is doing,
//! then its final cells as soon as it finishes. Drawn only when stdout and
//! stderr are both terminals; otherwise nothing shows until the final table.

use std::io::{IsTerminal, Write as _};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use console::{Term, strip_ansi_codes, truncate_str};

use crate::table;
use crate::ui;

const TICK: Duration = Duration::from_millis(80);
const SPINNER: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
/// Longest progress message shown in a cell, so a row never wraps mid-run.
const MESSAGE_WIDTH: usize = 48;

pub struct Board {
    shared: Arc<Shared>,
    painter: Option<JoinHandle<()>>,
}

struct Shared {
    live: bool,
    header: Vec<String>,
    rows: Mutex<Vec<Line>>,
    stop: AtomicBool,
}

struct Line {
    tool: String,
    stage: Option<String>,
    started: Option<Instant>,
    ended: Option<Instant>,
    cells: Option<Vec<String>>,
}

/// One tool's row while it works.
pub struct Row {
    shared: Arc<Shared>,
    index: usize,
}

impl Board {
    /// `tools` are the first-column cells, in the order the final table uses.
    pub fn new<const N: usize>(header: [&str; N], tools: Vec<String>) -> (Self, Vec<Row>) {
        let shared = Arc::new(Shared {
            live: std::io::stdout().is_terminal() && std::io::stderr().is_terminal(),
            header: header.map(String::from).to_vec(),
            rows: Mutex::new(
                tools
                    .into_iter()
                    .map(|tool| Line {
                        tool,
                        stage: None,
                        started: None,
                        ended: None,
                        cells: None,
                    })
                    .collect(),
            ),
            stop: AtomicBool::new(false),
        });
        let count = shared.rows.lock().expect("board lock").len();
        let rows = (0..count)
            .map(|index| Row {
                shared: Arc::clone(&shared),
                index,
            })
            .collect();
        let painter = shared.live.then(|| {
            let shared = Arc::clone(&shared);
            thread::spawn(move || paint(&shared))
        });
        (Self { shared, painter }, rows)
    }

    /// Stop drawing and erase the live table, so the final one takes its place.
    pub fn finish(mut self) {
        self.stop();
    }

    fn stop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(painter) = self.painter.take() {
            painter.thread().unpark();
            let _ = painter.join();
        }
    }
}

impl Drop for Board {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Row {
    pub fn is_live(&self) -> bool {
        self.shared.live
    }

    /// Show what this tool is doing right now.
    pub fn stage(&self, msg: impl Into<String>) {
        let msg = strip_ansi_codes(&msg.into()).into_owned();
        self.update(|line| {
            line.started.get_or_insert_with(Instant::now);
            line.stage = Some(msg);
        });
    }

    pub fn activity(&self, what: &str, line: &str) {
        let line = strip_ansi_codes(line.trim()).to_string();
        self.stage(format!("{what} - {line}"));
    }

    /// The tool is finished; its row keeps a spinner-free "done" until `done`.
    pub fn finish(&self) {
        self.update(|line| {
            line.ended.get_or_insert_with(Instant::now);
        });
    }

    /// The tool is finished; show its final cells (after the tool column).
    pub fn done(&self, cells: Vec<String>) {
        self.update(|line| {
            line.ended.get_or_insert_with(Instant::now);
            line.cells = Some(cells);
        });
    }

    pub fn elapsed(&self) -> String {
        let rows = self.shared.rows.lock().expect("board lock");
        elapsed(&rows[self.index]).trim().to_string()
    }

    fn update(&self, f: impl FnOnce(&mut Line)) {
        f(&mut self.shared.rows.lock().expect("board lock")[self.index]);
    }
}

fn paint(shared: &Shared) {
    let term = Term::stderr();
    let mut drawn = 0;
    let mut frame = 0;
    loop {
        let stop = shared.stop.load(Ordering::Relaxed);
        let (rows, cols) = term.size();
        let mut out = String::new();
        if drawn > 0 {
            // Back to the top of the last frame, and clear it.
            out.push_str(&format!("\x1b[{drawn}A\r\x1b[J"));
        }
        drawn = 0;
        if !stop {
            // Redrawing in place only works while the frame fits on screen.
            let text = render(shared, frame, usize::from(cols), usize::from(rows))
                .unwrap_or_else(|| summary(shared, frame));
            drawn = text.lines().count();
            out.push_str(&text);
            out.push('\n');
        }
        let mut err = std::io::stderr().lock();
        let _ = err.write_all(out.as_bytes());
        let _ = err.flush();
        drop(err);
        if stop {
            return;
        }
        frame += 1;
        thread::park_timeout(TICK);
    }
}

/// The live table, shorter than `max_lines`. When every row doesn't fit, the
/// running tools come first, then waiting ones, then finished ones, and the
/// rest are folded into one "more" row. `None` if not even that fits.
fn render(shared: &Shared, frame: usize, cols: usize, max_lines: usize) -> Option<String> {
    let lines = shared.rows.lock().expect("board lock");
    let spinner = SPINNER[frame % SPINNER.len()];
    let width = shared.header.len();
    let rows: Vec<Vec<String>> = lines
        .iter()
        .map(|line| cells(line, spinner, width))
        .collect();
    let mut order: Vec<usize> = (0..lines.len()).collect();
    order.sort_by_key(|&i| match (lines[i].started, lines[i].ended) {
        (Some(_), None) => 0,
        (None, None) => 1,
        _ => 2,
    });
    let done = lines.iter().filter(|line| line.ended.is_some()).count();
    drop(lines);

    (0..=rows.len()).rev().find_map(|shown| {
        let mut picked = order[..shown].to_vec();
        picked.sort_unstable();
        let mut table = table::details();
        table.set_header(shared.header.iter().map(|h| ui::bold(h).to_string()));
        // One column short of the edge, in case the terminal draws a character wider.
        table.set_width(cols.saturating_sub(1).max(20) as u16);
        for i in picked {
            table.add_row(rows[i].clone());
        }
        let hidden = rows.len() - shown;
        if hidden > 0 {
            let mut more = vec![
                ui::dim(format!("… {hidden} more")).to_string(),
                ui::dim(format!("{done}/{} done", rows.len())).to_string(),
            ];
            more.resize(width, String::new());
            table.add_row(more);
        }
        let text = table.to_string();
        (text.lines().count() < max_lines).then_some(text)
    })
}

fn cells(line: &Line, spinner: &str, width: usize) -> Vec<String> {
    let mut cells = vec![line.tool.clone()];
    match (&line.cells, line.ended, &line.stage) {
        (Some(done), _, _) => cells.extend(done.iter().cloned()),
        (None, Some(_), _) => cells.push(format!("{} {}", ui::good("✔"), ui::dim("done"))),
        (None, None, Some(stage)) => cells.push(format!(
            "{} {} {}",
            ui::warn(spinner),
            truncate_str(stage, MESSAGE_WIDTH, "..."),
            ui::dim(elapsed(line).trim())
        )),
        (None, None, None) => cells.push(ui::dim("waiting").to_string()),
    }
    cells.resize(width, String::new());
    cells
}

fn summary(shared: &Shared, frame: usize) -> String {
    let rows = shared.rows.lock().expect("board lock");
    let done = rows.iter().filter(|line| line.ended.is_some()).count();
    format!(
        "{} {}",
        ui::warn(SPINNER[frame % SPINNER.len()]),
        ui::dim(format!("{done}/{} done", rows.len()))
    )
}

/// Fixed-width elapsed time, from the first stage to the finish (or now).
fn elapsed(line: &Line) -> String {
    let d = match line.started {
        Some(start) => line.ended.unwrap_or_else(Instant::now) - start,
        None => Duration::ZERO,
    };
    let secs = d.as_secs_f64();
    if secs < 60.0 {
        format!("{secs:>5.1}s")
    } else {
        let s = secs as u64;
        format!("{:>2}m{:02}s", s / 60, s % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use console::measure_text_width;

    #[test]
    fn rows_never_reach_the_terminal_edge() {
        let (board, rows) = Board::new(
            ["Tool", "Result", "Time"],
            vec!["cesarferreira.github.io".into(), "tup".into()],
        );
        rows[0].activity("installing", &format!("Compiling {}", "x".repeat(500)));
        rows[1].done(vec!["installed".into(), "1.0s".into()]);
        let text = render(&board.shared, 0, 80, 40).unwrap();
        assert!(text.contains("..."), "{text}");
        assert!(text.contains("installed"), "{text}");
        for line in text.lines() {
            assert!(measure_text_width(line) < 80, "{line}");
        }
    }

    #[test]
    fn a_short_terminal_shows_running_tools_first() {
        let names = (0..20).map(|i| format!("tool{i:02}")).collect();
        let (board, rows) = Board::new(["Tool", "Result"], names);
        for row in &rows[..15] {
            row.done(vec!["up to date".into()]);
        }
        rows[17].stage("installing");
        let text = render(&board.shared, 0, 80, 12).unwrap();
        assert!(text.lines().count() < 12, "{text}");
        assert!(text.contains("tool17"), "{text}");
        assert!(
            text.contains("more") && text.contains("15/20 done"),
            "{text}"
        );
        assert!(render(&board.shared, 0, 80, 3).is_none());
    }
}
