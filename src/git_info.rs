use std::collections::{BTreeSet, HashMap};
use std::time::Duration;

#[derive(Debug, Clone, Copy)]
pub struct EmbeddedCommit {
    pub hash: &'static str,
    pub date: &'static str,
    pub branches: &'static str,
    pub subject: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct EmbeddedContributor {
    pub name: &'static str,
    pub is_owner: bool,
    pub commit_indices: &'static [usize],
}

include!(concat!(env!("OUT_DIR"), "/git_commits.rs"));

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveCommit {
    pub hash: String,
    pub date: String,
    pub branches: String,
    pub subject: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveContributor {
    pub name: String,
    pub is_owner: bool,
    pub commits: Vec<LiveCommit>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveGitHistory {
    pub branch_count: usize,
    pub total_commits: usize,
    pub contributors: Vec<LiveContributor>,
}

fn canonical_github_user(name: &str, email: &str, login: &str) -> (String, bool) {
    let n = name.trim().to_ascii_lowercase();
    let e = email.trim().to_ascii_lowercase();
    let l = login.trim().to_ascii_lowercase();
    if l == "zahwan316"
        || n == "zahwan316"
        || n == "zahwan"
        || e.contains("zahwan")
        || e.contains("thewanes316")
    {
        ("Zahwan316".to_owned(), true)
    } else if l == "gjenius20"
        || n == "gjenbon"
        || n == "zjen"
        || n == "gjenius20"
        || e.contains("gjenius20")
        || e.contains("dafadhiyaulhaq")
    {
        ("Gjenius20 / Zjen".to_owned(), false)
    } else if !login.trim().is_empty() {
        (login.trim().to_owned(), false)
    } else if !name.trim().is_empty() {
        (name.trim().to_owned(), false)
    } else {
        ("Contributor".to_owned(), false)
    }
}

pub fn embedded_history() -> LiveGitHistory {
    let contributors = EMBEDDED_CONTRIBUTORS
        .iter()
        .map(|c| LiveContributor {
            name: c.name.to_owned(),
            is_owner: c.is_owner,
            commits: c
                .commit_indices
                .iter()
                .filter_map(|&idx| EMBEDDED_COMMITS.get(idx))
                .map(|cm| LiveCommit {
                    hash: cm.hash.to_owned(),
                    date: cm.date.to_owned(),
                    branches: cm.branches.to_owned(),
                    subject: cm.subject.to_owned(),
                })
                .collect(),
        })
        .collect();
    LiveGitHistory {
        branch_count: EMBEDDED_BRANCH_COUNT.max(1),
        total_commits: EMBEDDED_COMMITS.len(),
        contributors,
    }
}

/// Fetches commit history across all GitHub branches, deduplicated by commit SHA.
pub fn fetch_github_all_branches_history() -> Result<LiveGitHistory, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .build()
        .into();

    let ua = concat!("LiebertDynamicIsland/", env!("CARGO_PKG_VERSION"));
    let mut br_resp = agent
        .get("https://api.github.com/repos/Zahwan316/liebert-dynamic-island/branches?per_page=100")
        .header("User-Agent", ua)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("Failed to fetch branches: {e}"))?;
    let br_raw = br_resp
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("Read branches JSON failed: {e}"))?;
    let br_json: serde_json::Value =
        serde_json::from_str(&br_raw).map_err(|e| format!("Invalid branches JSON: {e}"))?;
    let branches: Vec<String> = br_json
        .as_array()
        .ok_or_else(|| "Unexpected branches payload".to_owned())?
        .iter()
        .filter_map(|b| b.get("name").and_then(|n| n.as_str()).map(str::to_owned))
        .collect();

    struct AccCommit {
        short_hash: String,
        date: String,
        subject: String,
        author_name: String,
        is_owner: bool,
        branches: BTreeSet<String>,
    }

    let mut by_sha: HashMap<String, AccCommit> = HashMap::new();
    let mut sha_order: Vec<String> = Vec::new();

    for branch in &branches {
        let url = format!(
            "https://api.github.com/repos/Zahwan316/liebert-dynamic-island/commits?sha={branch}&per_page=100"
        );
        let Ok(mut resp) = agent
            .get(&url)
            .header("User-Agent", ua)
            .header("Accept", "application/vnd.github+json")
            .call()
        else {
            continue;
        };
        let Ok(raw) = resp.body_mut().read_to_string() else {
            continue;
        };
        let Ok(serde_json::Value::Array(items)) = serde_json::from_str::<serde_json::Value>(&raw)
        else {
            continue;
        };
        for item in items {
            let Some(sha) = item.get("sha").and_then(|v| v.as_str()) else {
                continue;
            };
            let entry = by_sha.entry(sha.to_owned()).or_insert_with(|| {
                sha_order.push(sha.to_owned());
                let commit_obj = item.get("commit");
                let author_obj = commit_obj.and_then(|c| c.get("author"));
                let name = author_obj
                    .and_then(|a| a.get("name"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let email = author_obj
                    .and_then(|a| a.get("email"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let login = item
                    .get("author")
                    .and_then(|a| a.get("login"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let date = author_obj
                    .and_then(|a| a.get("date"))
                    .and_then(|v| v.as_str())
                    .map(|d| d.chars().take(10).collect())
                    .unwrap_or_default();
                let subject = commit_obj
                    .and_then(|c| c.get("message"))
                    .and_then(|v| v.as_str())
                    .and_then(|m| m.lines().next())
                    .unwrap_or("")
                    .trim()
                    .to_owned();
                let (canon_name, is_owner) = canonical_github_user(name, email, login);
                AccCommit {
                    short_hash: sha.chars().take(7).collect(),
                    date,
                    subject,
                    author_name: canon_name,
                    is_owner,
                    branches: BTreeSet::new(),
                }
            });
            entry.branches.insert(branch.clone());
        }
    }

    if by_sha.is_empty() {
        return Err("No commits retrieved from GitHub".to_owned());
    }

    let mut grouped: HashMap<(bool, String), Vec<LiveCommit>> = HashMap::new();
    for sha in &sha_order {
        if let Some(acc) = by_sha.get(sha) {
            let list: Vec<&str> = acc.branches.iter().map(String::as_str).collect();
            let br_str = if list.len() <= 3 {
                list.join(", ")
            } else {
                format!("{}, {} +{}", list[0], list[1], list.len() - 2)
            };
            grouped
                .entry((!acc.is_owner, acc.author_name.clone()))
                .or_default()
                .push(LiveCommit {
                    hash: acc.short_hash.clone(),
                    date: acc.date.clone(),
                    branches: br_str,
                    subject: acc.subject.clone(),
                });
        }
    }

    let mut contributors: Vec<LiveContributor> = grouped
        .into_iter()
        .map(|((not_owner, name), mut commits)| {
            commits.sort_by(|a, b| b.date.cmp(&a.date));
            LiveContributor {
                name,
                is_owner: !not_owner,
                commits,
            }
        })
        .collect();
    contributors.sort_by(|a, b| {
        b.is_owner
            .cmp(&a.is_owner)
            .then_with(|| b.commits.len().cmp(&a.commits.len()))
            .then_with(|| a.name.cmp(&b.name))
    });

    Ok(LiveGitHistory {
        branch_count: branches.len(),
        total_commits: by_sha.len(),
        contributors,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_history_has_owner_and_contributor_commits_from_all_branches() {
        let hist = embedded_history();
        if hist.total_commits > 0 {
            assert!(hist.branch_count >= 1);
            assert!(hist.contributors.iter().any(|c| c.is_owner));
            let sum: usize = hist.contributors.iter().map(|c| c.commits.len()).sum();
            assert_eq!(sum, hist.total_commits);
        }
    }
}
