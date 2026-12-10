//! Live per-tool spinners when stderr is a terminal; plain lines otherwise.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::time::Duration;

use console::{Alignment, Term, measure_text_width, pad_str, strip_ansi_codes, truncate_str};
use indicatif::{MultiProgress, ProgressBar, ProgressDrawTarget, ProgressState, ProgressStyle};

use crate::project::IconStyle;
use crate::tools::Tool;
use crate::ui;

/// Columns left free at the end of each row, in case the terminal draws some
/// characters wider than expected.
const MARGIN: usize = 4;

const TICK: Duration = Duration::from_millis(80);
const SPINNER: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏", "✔"];

pub struct Board {
    multi: MultiProgress,
    live: bool,
}

/// One tool's line on the board while it works.
pub struct Row {
    bar: ProgressBar,
    width: usize,
}

impl Board {
    pub fn new(tools: &BTreeMap<String, Tool>, icons: IconStyle) -> (Self, Vec<Row>) {
        let multi = MultiProgress::with_draw_target(ProgressDrawTarget::stderr());
        let live = !multi.is_hidden();
        let labels: Vec<_> = tools
            .iter()
            .map(|(name, tool)| {
                if live {
                    icons.label(name, tool.path.as_deref())
                } else {
                    name.clone()
                }
            })
            .collect();
        let width = labels
            .iter()
            .map(|label| measure_text_width(label))
            .max()
            .unwrap_or(0);
        let style =
            ProgressStyle::with_template("{spinner:.cyan} {prefix:.bold.cyan}  {t:.dim}  {msg}")
                .expect("valid template")
                .with_key("t", |state: &ProgressState, w: &mut dyn std::fmt::Write| {
                    let _ = w.write_str(&elapsed(state.elapsed()));
                })
                .tick_strings(SPINNER);

        let rows = labels
            .into_iter()
            .map(|label| {
                let bar = multi.add(ProgressBar::new_spinner());
                bar.set_style(style.clone());
                let label = pad_str(&label, width, Alignment::Left, None).into_owned();
                bar.set_prefix(label);
                bar.set_message(ui::dim("waiting").to_string());
                if live {
                    bar.enable_steady_tick(TICK);
                }
                Row { bar, width }
            })
            .collect();
        (Self { multi, live }, rows)
    }

    pub fn is_live(&self) -> bool {
        self.live
    }

    /// Print above the bars without tearing them.
    pub fn println(&self, line: &str) {
        if self.live {
            let _ = self.multi.println(line);
        } else {
            eprintln!("{line}");
        }
    }
}

impl Row {
    /// Show what this tool is doing right now. The message is cut short of the
    /// terminal edge: a row that wraps makes the redraw lose count of its lines
    /// and leave stale rows behind.
    pub fn stage(&self, msg: impl Into<Cow<'static, str>>) {
        let msg = msg.into();
        // spinner, name, elapsed, the gaps between them, and a safety margin.
        let used = 2 + self.width + 2 + 6 + 2 + MARGIN;
        let room = term_width().saturating_sub(used).max(10);
        self.bar
            .set_message(truncate_str(&msg, room, "...").into_owned());
    }

    pub fn activity(&self, what: &str, line: &str) {
        let line = strip_ansi_codes(line.trim()).to_string();
        self.stage(format!(
            "{} {}",
            ui::warn(what),
            ui::dim(format!("- {line}"))
        ));
    }

    /// Remove the row; the command prints its results in a table afterwards.
    pub fn finish(&self) {
        self.bar.finish_and_clear();
    }

    pub fn elapsed(&self) -> String {
        elapsed(self.bar.elapsed()).trim().to_string()
    }
}

/// Fixed-width elapsed time so running and finished rows line up.
fn elapsed(d: Duration) -> String {
    let secs = d.as_secs_f64();
    let mut out = String::new();
    if secs < 60.0 {
        let _ = write!(out, "{secs:>5.1}s");
    } else {
        let s = secs as u64;
        let _ = write!(out, "{:>2}m{:02}s", s / 60, s % 60);
    }
    out
}

fn term_width() -> usize {
    Term::stderr()
        .size_checked()
        .map(|(_, cols)| usize::from(cols))
        .unwrap_or(80)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_messages_never_reach_the_terminal_edge() {
        let tools = BTreeMap::from([(
            "cesarferreira.github.io".into(),
            Tool {
                url: String::new(),
                path: None,
                install: None,
                pull: None,
            },
        )]);
        let (_board, rows) = Board::new(&tools, IconStyle::None);
        let row = &rows[0];
        let long = format!("Compiling {}", "x".repeat(500));
        row.activity("installing", &long);
        let shown = console::measure_text_width(&row.bar.message());
        let fixed = 2 + row.width + 2 + 6 + 2;
        assert!(shown + fixed + MARGIN <= term_width(), "{shown}");
        assert!(row.bar.message().contains("..."));
    }
}
