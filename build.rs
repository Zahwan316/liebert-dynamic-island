use std::collections::{BTreeSet, HashMap};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

struct RawCommit {
    full_hash: String,
    short_hash: String,
    date: String,
    group_name: String,
    is_owner: bool,
    subject: String,
    branches: String,
}

fn canonical_author(name: &str, email: &str) -> (&'static str, bool, Option<String>) {
    let n = name.trim().to_ascii_lowercase();
    let e = email.trim().to_ascii_lowercase();
    if n == "zahwan316" || n == "zahwan" || e.contains("zahwan") || e.contains("thewanes316") {
        ("Zahwan316", true, None)
    } else if n == "gjenbon"
        || n == "zjen"
        || n == "gjenius20"
        || e.contains("gjenius20")
        || e.contains("dafadhiyaulhaq")
    {
        ("Gjenius20 / Zjen", false, None)
    } else {
        let trimmed = name.trim();
        let owned = if trimmed.is_empty() {
            "Unknown".to_owned()
        } else {
            trimmed.to_owned()
        };
        ("", false, Some(owned))
    }
}

fn run_git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

fn clean_branch_name(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.is_empty() || s == "origin/HEAD" || s == "HEAD" {
        return None;
    }
    Some(s.strip_prefix("origin/").unwrap_or(s).to_owned())
}

fn collect_all_branch_commits() -> (usize, Vec<RawCommit>) {
    let mut branch_names: BTreeSet<String> = BTreeSet::new();
    let mut commit_branches: HashMap<String, BTreeSet<String>> = HashMap::new();

    if let Some(refs_out) = run_git(&[
        "for-each-ref",
        "--format=%(refname:short)",
        "refs/heads",
        "refs/remotes/origin",
    ]) {
        for raw_ref in refs_out.lines() {
            let trimmed = raw_ref.trim();
            if trimmed.is_empty() || trimmed.ends_with("/HEAD") || trimmed == "HEAD" {
                continue;
            }
            let Some(clean) = clean_branch_name(trimmed) else {
                continue;
            };
            branch_names.insert(clean.clone());
            if let Some(rev_out) = run_git(&["rev-list", trimmed]) {
                for sha in rev_out.lines() {
                    let sha = sha.trim();
                    if !sha.is_empty() {
                        commit_branches
                            .entry(sha.to_owned())
                            .or_default()
                            .insert(clean.clone());
                    }
                }
            }
        }
    }

    let Some(log_out) = run_git(&[
        "log",
        "--all",
        "--date=short",
        "--format=%H%x1f%h%x1f%ad%x1f%an%x1f%ae%x1f%s",
    ]) else {
        return (0, Vec::new());
    };

    let mut commits = Vec::new();
    for line in log_out.lines() {
        let mut parts = line.split('\x1f');
        let Some(full_hash) = parts.next() else {
            continue;
        };
        let Some(short_hash) = parts.next() else {
            continue;
        };
        let Some(date) = parts.next() else {
            continue;
        };
        let Some(aname) = parts.next() else {
            continue;
        };
        let Some(aemail) = parts.next() else {
            continue;
        };
        let Some(subject) = parts.next() else {
            continue;
        };
        let (canon, is_owner, custom) = canonical_author(aname, aemail);
        let group_name = custom.unwrap_or_else(|| canon.to_owned());

        let branches = commit_branches
            .get(full_hash.trim())
            .map(|set| {
                let list: Vec<&str> = set.iter().map(String::as_str).collect();
                if list.len() <= 3 {
                    list.join(", ")
                } else {
                    format!("{}, {} +{}", list[0], list[1], list.len() - 2)
                }
            })
            .unwrap_or_else(|| "all".to_owned());

        commits.push(RawCommit {
            full_hash: full_hash.trim().to_owned(),
            short_hash: short_hash.trim().to_owned(),
            date: date.trim().to_owned(),
            group_name,
            is_owner,
            subject: subject.trim().to_owned(),
            branches,
        });
    }

    (branch_names.len(), commits)
}

fn escape_rust_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

fn main() {
    println!("cargo:rerun-if-changed=.git/HEAD");
    println!("cargo:rerun-if-changed=.git/refs");
    println!("cargo:rerun-if-changed=.git/packed-refs");
    println!("cargo:rerun-if-changed=build.rs");

    let (branch_count, commits) = collect_all_branch_commits();
    let mut grouped: HashMap<(bool, String), Vec<usize>> = HashMap::new();
    for (idx, c) in commits.iter().enumerate() {
        grouped
            .entry((!c.is_owner, c.group_name.clone()))
            .or_default()
            .push(idx);
    }

    let mut groups: Vec<((bool, String), Vec<usize>)> = grouped.into_iter().collect();
    groups.sort_by(|a, b| {
        a.0.0
            .cmp(&b.0.0)
            .then_with(|| b.1.len().cmp(&a.1.len()))
            .then_with(|| a.0.1.cmp(&b.0.1))
    });

    let mut generated = String::new();
    generated.push_str("pub const EMBEDDED_BRANCH_COUNT: usize = ");
    generated.push_str(&branch_count.to_string());
    generated.push_str(";\n");

    generated.push_str("pub const EMBEDDED_COMMITS: &[EmbeddedCommit] = &[\n");
    for c in &commits {
        let _ = &c.full_hash;
        generated.push_str("    EmbeddedCommit {\n");
        generated.push_str(&format!(
            "        hash: \"{}\",\n",
            escape_rust_str(&c.short_hash)
        ));
        generated.push_str(&format!(
            "        date: \"{}\",\n",
            escape_rust_str(&c.date)
        ));
        generated.push_str(&format!(
            "        branches: \"{}\",\n",
            escape_rust_str(&c.branches)
        ));
        generated.push_str(&format!(
            "        subject: \"{}\",\n",
            escape_rust_str(&c.subject)
        ));
        generated.push_str("    },\n");
    }
    generated.push_str("];\n");

    generated.push_str("pub const EMBEDDED_CONTRIBUTORS: &[EmbeddedContributor] = &[\n");
    for ((not_owner, name), indices) in &groups {
        let is_owner = !not_owner;
        generated.push_str("    EmbeddedContributor {\n");
        generated.push_str(&format!("        name: \"{}\",\n", escape_rust_str(name)));
        generated.push_str(&format!("        is_owner: {is_owner},\n"));
        generated.push_str("        commit_indices: &[");
        for (k, idx) in indices.iter().enumerate() {
            if k > 0 {
                generated.push_str(", ");
            }
            generated.push_str(&idx.to_string());
        }
        generated.push_str("],\n");
        generated.push_str("    },\n");
    }
    generated.push_str("];\n");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR set"));
    fs::write(out_dir.join("git_commits.rs"), generated).expect("write git_commits.rs");
}
