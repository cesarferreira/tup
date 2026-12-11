//! Bordered tables for every command's results. Cells carry their own colors,
//! which switch off when stdout is not a terminal.

use std::collections::BTreeMap;
use std::fmt::Display;
use std::io::IsTerminal;
use std::path::Path;

use comfy_table::presets::UTF8_FULL_CONDENSED;
use comfy_table::{Cell, ContentArrangement, ContentLineStyle, Table};

use crate::project::IconStyle;
use crate::tools::Tool;
use crate::ui;

pub fn new<const N: usize>(header: [&str; N]) -> Table {
    let mut table = details();
    table.set_header(header.map(|h| Cell::new(ui::bold(h))));
    table
}

/// A table without a header, e.g. one entry's details as key/value rows.
pub fn details() -> Table {
    let mut table = Table::new();
    table
        .load_style(
            UTF8_FULL_CONDENSED
                .with_rounded_corners()
                .header_lines(ContentLineStyle::new('│', '│', '│'))
                .content_lines(ContentLineStyle::new('│', '│', '│')),
        )
        // Wrap long cells to the terminal width; piped output is never wrapped.
        .set_content_arrangement(ContentArrangement::Dynamic);
    table
}

pub fn row<const N: usize>(table: &mut Table, cells: [impl Display; N]) {
    table.add_row(cells.map(|c| Cell::new(c.to_string())));
}

/// Tool name cell, with its project icon when stdout is a terminal.
pub fn tool(icons: IconStyle, name: &str, path: Option<&Path>) -> String {
    let label = if std::io::stdout().is_terminal() {
        icons.label(name, path)
    } else {
        name.to_string()
    };
    ui::name(label).to_string()
}

/// Tool name cells for every registered tool, in table order.
pub fn tools(tools: &BTreeMap<String, Tool>, icons: IconStyle) -> Vec<String> {
    tools
        .iter()
        .map(|(name, t)| tool(icons, name, t.path.as_deref()))
        .collect()
}

/// A path with the home directory shortened to `~`.
pub fn path(path: &Path) -> String {
    match dirs::home_dir().and_then(|home| path.strip_prefix(home).ok().map(Path::to_path_buf)) {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}
