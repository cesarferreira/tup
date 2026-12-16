//! `tup releases`: which tools have commits on remote `main` since their newest tag.

use std::collections::BTreeMap;
use std::path::Path;
use std::thread;

use anyhow::{Context, Result, bail};

use crate::git;
use crate::paths::Paths;
use crate::progress::Board;
use crate::project::IconStyle;
use crate::table;
use crate::tools::{Tool, ToolList};
use crate::ui;

const HEADER: [&str; 4] = ["Tool", "Latest tag", "Since tag", "Status"];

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

    let (board, rows) = Board::new(HEADER, table::tools(&list.tools, icons));
    let results: Vec<Result<Outcome>> = thread::scope(|s| {
        let handles: Vec<_> = list
            .tools
            .values()
            .zip(rows)
            .map(|(tool, row)| {
                s.spawn(move || {
                    row.stage("checking tags");
                    let result = check(tool);
                    row.done(cells(&result).1.to_vec());
                    result
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("releases thread panicked"))
            .collect()
    });
    board.finish();

    let mut counts = [0; 4];
    let mut details = Vec::new();
    let mut table = table::new(HEADER);
    for ((name, tool), result) in list.tools.iter().zip(&results) {
        let (kind, [tag, since, status]) = cells(result);
        counts[kind] += 1;
        if let Err(err) = result {
            details.push(format!(
                "{}: {}",
                ui::name(name),
                ui::dim(format!("{err:#}"))
            ));
        }
        table::row(
            &mut table,
            [
                table::tool(icons, name, tool.path.as_deref()),
                tag,
                since,
                status,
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

/// Which count the result goes in, and its Latest tag, Since tag and Status cells.
fn cells(result: &Result<Outcome>) -> (usize, [String; 3]) {
    let dash = || ui::dim("—".to_string()).to_string();
    match result {
        Ok(Outcome::Unreleased { tag, commits }) => (
            0,
            [
                tag.clone(),
                ui::warn(plural(*commits)).to_string(),
                ui::warn("unreleased").to_string(),
            ],
        ),
        Ok(Outcome::Released { tag }) => {
            (1, [tag.clone(), dash(), ui::good("released").to_string()])
        }
        Ok(Outcome::NoTags) => (
            2,
            ["—".into(), dash(), ui::dim("no release tags").to_string()],
        ),
        Err(_) => (
            3,
            ["—".into(), dash(), ui::bad("couldn't check").to_string()],
        ),
    }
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

/// Commits on the local checkout since its newest version tag, read without
/// contacting the remote. Sync calls this right after pulling, when `HEAD` is
/// remote `main` and fetching has brought along the tags that point into it.
/// `None` when the repo has no version tags, nothing is unreleased, or Git fails:
/// the sync hint is best-effort and `tup releases` is the accurate check.
pub fn local_unreleased(dir: &Path) -> Option<u64> {
    let tags = git::run(Some(dir), &["tag", "--list"]).ok()?;
    let tag = newest_tag(tags.lines())?;
    let range = format!("refs/tags/{tag}..HEAD");
    let commits: u64 = git::run(Some(dir), &["rev-list", "--count", &range])
        .ok()?
        .parse()
        .ok()?;
    (commits > 0).then_some(commits)
}

fn newest_tag<'a>(tags: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    tags.filter_map(|tag| Some((version_key(tag)?, tag)))
        .max()
        .map(|(_, tag)| tag)
}

/// The line sync prints under its totals, e.g.
/// `beta (3), gamma (1) have unreleased commits · run tup releases`.
pub fn hint(unreleased: &[(String, u64)]) -> Option<String> {
    if unreleased.is_empty() {
        return None;
    }
    let names: Vec<String> = unreleased
        .iter()
        .map(|(name, n)| format!("{} {}", ui::err_name(name), ui::err_dim(format!("({n})"))))
        .collect();
    let verb = if unreleased.len() == 1 { "has" } else { "have" };
    Some(format!(
        "{} {} {}",
        names.join(", "),
        ui::warn(format!("{verb} unreleased commits")).for_stderr(),
        ui::err_dim("· run tup releases")
    ))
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
    fn newest_local_tag_ignores_non_version_tags() {
        let tags = ["v0.9.1", "nightly-2026", "v0.10.0", "v0.10.0-rc.1", "notes"];
        assert_eq!(newest_tag(tags.into_iter()), Some("v0.10.0"));
        assert_eq!(newest_tag(["notes", "v1"].into_iter()), None);
    }

    #[test]
    fn hint_names_each_tool_with_its_commit_count() {
        assert_eq!(hint(&[]), None);
        let one = hint(&[("beta".into(), 3)]).unwrap();
        assert_eq!(
            console::strip_ansi_codes(&one),
            "beta (3) has unreleased commits · run tup releases"
        );
        let two = hint(&[("beta".into(), 3), ("gamma".into(), 1)]).unwrap();
        assert_eq!(
            console::strip_ansi_codes(&two),
            "beta (3), gamma (1) have unreleased commits · run tup releases"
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
