//! `tup ls`: the registered tools and how each one syncs. Reads only the tool list.

use anyhow::Result;

use crate::paths::Paths;
use crate::project::IconStyle;
use crate::table;
use crate::tools::{Tool, ToolList};
use crate::ui;

pub fn run(paths: &Paths, icons: IconStyle) -> Result<()> {
    let list = ToolList::load(paths)?;
    if list.tools.is_empty() {
        println!(
            "No tools registered. Run {} inside a repo.",
            ui::cmd("tup add")
        );
        return Ok(());
    }
    let mut table = table::new(["Tool", "Path", "Pull", "Install"]);
    for (name, tool) in &list.tools {
        table::row(
            &mut table,
            [
                table::tool(icons, name, tool.path.as_deref()),
                tool.path
                    .as_deref()
                    .map_or_else(|| ui::bad("not recorded").to_string(), table::path),
                command(tool.pull.as_deref(), "git fast-forward"),
                command(tool.install.as_deref(), "pull only"),
            ],
        );
    }
    println!("{table}");
    println!(
        "{}",
        ui::dim(format!(
            "{} tool(s) in {}",
            list.tools.len(),
            table::path(paths.tools_file())
        ))
    );
    Ok(())
}

/// Custom commands in magenta, built-in behaviour dimmed.
pub fn command(cmd: Option<&str>, builtin: &str) -> String {
    match cmd {
        Some(c) => ui::cmd(c).to_string(),
        None => ui::dim(builtin).to_string(),
    }
}

/// One tool's settings as a two-column table, for `tup add`.
pub fn details(tool: &Tool) -> comfy_table::Table {
    let mut table = table::details();
    table::row(&mut table, [ui::dim("url").to_string(), tool.url.clone()]);
    if let Some(path) = &tool.path {
        table::row(&mut table, [ui::dim("path").to_string(), table::path(path)]);
    }
    table::row(
        &mut table,
        [
            ui::dim("pull").to_string(),
            command(tool.pull.as_deref(), tool.pull_label()),
        ],
    );
    table::row(
        &mut table,
        [
            ui::dim("install").to_string(),
            command(tool.install.as_deref(), tool.install_label()),
        ],
    );
    table
}
