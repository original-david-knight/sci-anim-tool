//! No tracked file names a path in someone's home folder, which would publish the layout of one
//! person's machine and work on no other.

use std::path::Path;
use std::process::Command;

const HOMES: [&str; 2] = ["/home/", "/Users/"];

/// Whether `line` holds a path such as a user's folder under `/home`. A `/home/` inside a longer
/// path or a web address, such as `example.org/home/about`, is not one.
fn names_a_home_folder(line: &str) -> bool {
    HOMES.into_iter().any(|home| {
        line.match_indices(home).any(|(at, _)| {
            let before = line[..at].chars().next_back();
            let after = line[at + home.len()..].chars().next();
            !before.is_some_and(|c| c.is_alphanumeric() || "_-.>}".contains(c))
                && after.is_some_and(|c| c.is_alphanumeric() || c == '_')
        })
    })
}

#[test]
fn no_tracked_file_names_a_home_folder() {
    let repo = env!("CARGO_MANIFEST_DIR");
    let listed = Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(repo)
        .output()
        .expect("git lists the tracked files");
    assert!(listed.status.success(), "git ls-files failed");
    let mut found = Vec::new();
    for path in String::from_utf8(listed.stdout)
        .unwrap()
        .split_terminator('\0')
    {
        // This file names the paths it looks for.
        if path == "tests/no_local_paths.rs" {
            continue;
        }
        let Ok(bytes) = std::fs::read(Path::new(repo).join(path)) else {
            continue;
        };
        for (index, line) in String::from_utf8_lossy(&bytes).lines().enumerate() {
            if names_a_home_folder(line) {
                found.push(format!("{path}:{}", index + 1));
            }
        }
    }
    assert!(
        found.is_empty(),
        "write `~`, a placeholder or an environment variable, not a path in someone's home \
         folder:\n{}",
        found.join("\n")
    );
}

#[test]
fn a_home_folder_is_told_from_other_paths() {
    for line in [
        "const REPO: &str = \"/home/ada/work\";",
        "such as `/Users/ada/skills`",
        "/home/ada",
    ] {
        assert!(names_a_home_folder(line), "{line}");
    }
    for line in [
        "https://example.org/home/about/policies/",
        "$RUN/work/home/.claude",
        "~/.claude/skills",
        "folders under /home/",
    ] {
        assert!(!names_a_home_folder(line), "{line}");
    }
}
