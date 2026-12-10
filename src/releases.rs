//! `tup releases`: which tools have commits on remote `main` since their newest tag.

use std::collections::BTreeMap;
use std::thread;

use anyhow::{Context, Result, bail};

use crate::git;
use crate::paths::Paths;
use crate::progress::Board;
use crate::project::IconStyle;
use crate::table;
use crate::tools::{Tool, ToolList};
use crate::ui;

enum Outcome {
    Released { tag: String },
    Unreleased { tag: String, commits: u64 },
    NoTags,
}

/// Print each tool's release state. Returns false when any tool couldn't be checked.
pub fn run(paths: &Paths, icons: IconStyle) -> Result<bool> {
    let list = ToolList::load(paths)?;
    if list.tools.is_empty() {
        println!(
            "No tools registered. Run {} inside a repo.",
            ui::cmd("tup add")
        );
        return Ok(true);
    }

    let (board, rows) = Board::new(&list.tools, icons);
    if board.is_live() {
        board.println(&ui::dim(format!("Checking {} tool(s)", list.tools.len())).to_string());
    }
    let results: Vec<Result<Outcome>> = thread::scope(|s| {
        let handles: Vec<_> = list
            .tools
            .values()
            .zip(rows)
            .map(|(tool, row)| {
                s.spawn(move || {
                    row.stage(ui::warn("checking tags").to_string());
                    let result = check(tool);
                    row.finish();
                    result
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("releases thread panicked"))
            .collect()
    });

    let mut counts = [0; 4];
    let mut details = Vec::new();
    let mut table = table::new(["Tool", "Latest tag", "Since tag", "Status"]);
    for ((name, tool), result) in list.tools.iter().zip(&results) {
        let (tag, since, status) = match result {
            Ok(Outcome::Unreleased { tag, commits }) => {
                counts[0] += 1;
                (
                    tag.as_str(),
                    ui::warn(plural(*commits)),
                    ui::warn("unreleased"),
                )
            }
            Ok(Outcome::Released { tag }) => {
                counts[1] += 1;
                (tag.as_str(), ui::dim("—".into()), ui::good("released"))
            }
            Ok(Outcome::NoTags) => {
                counts[2] += 1;
                ("—", ui::dim("—".into()), ui::dim("no release tags"))
            }
            Err(err) => {
                counts[3] += 1;
                details.push(format!(
                    "{}: {}",
                    ui::name(name),
                    ui::dim(format!("{err:#}"))
                ));
                ("—", ui::dim("—".into()), ui::bad("couldn't check"))
            }
        };
        table::row(
            &mut table,
            [
                table::tool(icons, name, tool.path.as_deref()),
                tag.to_string(),
                since.to_string(),
                status.to_string(),
            ],
        );
    }
    println!("{table}");
    if !details.is_empty() {
        println!();
        for d in &details {
            println!("{d}");
        }
    }
    let parts: Vec<String> = [
        (counts[0], ui::warn("unreleased").to_string()),
        (counts[1], ui::good("released").to_string()),
        (counts[2], ui::dim("without release tags").to_string()),
        (counts[3], ui::bad("couldn't check").to_string()),
    ]
    .into_iter()
    .filter(|(n, _)| *n > 0)
    .map(|(n, label)| format!("{n} {label}"))
    .collect();
    println!();
    println!("{}", parts.join(&ui::dim(" · ").to_string()));
    Ok(counts[3] == 0)
}

fn check(tool: &Tool) -> Result<Outcome> {
    let listing = git::run(
        None,
        &["ls-remote", &tool.url, "refs/heads/main", "refs/tags/*"],
    )?;
    let (main, tags) = parse_ls_remote(&listing);
    let main = main.with_context(|| format!("{} has no `main` branch", tool.url))?;
    let Some((_, tag, tag_sha)) = tags
        .into_iter()
        .filter_map(|(tag, sha)| Some((version_key(&tag)?, tag, sha)))
        .max()
    else {
        return Ok(Outcome::NoTags);
    };
    if tag_sha == main {
        return Ok(Outcome::Released { tag });
    }
    let dir = tool
        .path
        .as_deref()
        .context("no local repo recorded; run tup add inside it")?;
    let range = format!("{tag_sha}..{main}");
    let commits = match git::run(Some(dir), &["rev-list", "--count", &range]) {
        Ok(n) => n
            .parse()
            .context("unexpected `git rev-list --count` output")?,
        Err(_) => bail!("local repo doesn't have remote main yet; run tup to pull it"),
    };
    Ok(if commits == 0 {
        Outcome::Released { tag }
    } else {
        Outcome::Unreleased { tag, commits }
    })
}

/// Remote `main` and each tag's commit (annotated tags are peeled).
fn parse_ls_remote(listing: &str) -> (Option<String>, BTreeMap<String, String>) {
    let mut main = None;
    let mut tags = BTreeMap::new();
    for line in listing.lines() {
        let Some((sha, name)) = line.split_once('\t') else {
            continue;
        };
        if name == "refs/heads/main" {
            main = Some(sha.to_string());
        } else if let Some(tag) = name.strip_prefix("refs/tags/") {
            match tag.strip_suffix("^{}") {
                // The peeled line names the commit; it always follows the tag object.
                Some(tag) => {
                    tags.insert(tag.to_string(), sha.to_string());
                }
                None => {
                    tags.entry(tag.to_string())
                        .or_insert_with(|| sha.to_string());
                }
            }
        }
    }
    (main, tags)
}

/// Sort key for release tags like `v1.2.10` or `1.3.0-rc.1`: numbers compare
/// numerically, and a pre-release sorts below its release. `None` for any
/// other tag, such as `idc-2026` or `release/android-ui/v1.40.0`, so repos
/// with unrelated tags aren't mistaken for released projects.
fn version_key(tag: &str) -> Option<(Vec<u64>, bool)> {
    let version = tag.strip_prefix('v').unwrap_or(tag);
    let (core, suffix) = match version.find(['-', '+']) {
        Some(i) => (&version[..i], &version[i..]),
        None => (version, ""),
    };
    let numbers = core
        .split('.')
        .map(|part| {
            let digits = !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
            digits.then(|| part.parse().ok()).flatten()
        })
        .collect::<Option<Vec<u64>>>()?;
    let suffix_ok = suffix.get(1..).is_none_or(|rest| {
        !rest.is_empty()
            && rest
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
    });
    (numbers.len() >= 2 && suffix_ok).then_some((numbers, !suffix.starts_with('-')))
}

fn plural(n: u64) -> String {
    if n == 1 {
        "1 commit".into()
    } else {
        format!("{n} commits")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peels_annotated_tags() {
        let listing = "aaa\trefs/heads/main\n\
                       t01\trefs/tags/v0.1.0\n\
                       c01\trefs/tags/v0.1.0^{}\n\
                       c02\trefs/tags/v0.2.0\n";
        let (main, tags) = parse_ls_remote(listing);
        assert_eq!(main.as_deref(), Some("aaa"));
        assert_eq!(tags["v0.1.0"], "c01");
        assert_eq!(tags["v0.2.0"], "c02");
    }

    #[test]
    fn orders_tags_by_version() {
        let mut tags = vec!["v0.10.0", "v0.9.1", "v1.0.0-rc.1", "v1.0.0", "2.1.1"];
        tags.sort_by_key(|t| version_key(t));
        assert_eq!(
            tags,
            ["v0.9.1", "v0.10.0", "v1.0.0-rc.1", "v1.0.0", "2.1.1"]
        );
    }

    #[test]
    fn ignores_tags_that_are_not_versions() {
        for tag in [
            "notes",
            "v5-gear-ablations/dove",
            "20261007_nar12",
            "2026_6_16",
            "release/android-ui/v1.40.0",
            "idc-2026.01",
            "v1",
            "v1..2",
            "v1.2-",
        ] {
            assert_eq!(version_key(tag), None, "{tag}");
        }
    }
}
