//! `sci_anim skill install` writes the skill the binary was built with into a skills folder,
//! replaces an earlier install atomically, writes `VERSION` matching `sci_anim --version`, and
//! never writes through a link or into global home directories by default.

mod common;

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::sci_anim;
use serde_json::json;

const SKILL: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/skills/sci-anim");

fn files_under(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, files: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, files);
            } else {
                files.insert(
                    path.strip_prefix(root).unwrap().to_path_buf(),
                    std::fs::read(&path).unwrap(),
                );
            }
        }
    }
    let mut files = BTreeMap::new();
    walk(dir, dir, &mut files);
    files
}

fn expected_skill_files() -> BTreeMap<PathBuf, Vec<u8>> {
    let mut expected = files_under(Path::new(SKILL));
    let out = Command::new(env!("CARGO_BIN_EXE_sci_anim"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(out.status.success());
    let first_line = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .next()
        .unwrap()
        .to_string();
    expected.insert(
        PathBuf::from("VERSION"),
        format!("{first_line}\n").into_bytes(),
    );
    expected
}

fn entries(dir: &Path) -> Vec<String> {
    let mut listed: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    listed.sort();
    listed
}

#[test]
fn installs_the_skill_byte_for_byte_and_again_over_an_earlier_install() {
    let dir = tempfile::tempdir().unwrap();
    let skills_folder = dir.path().join("bundle/skills");
    let skill = skills_folder.join("sci-anim");

    let first = sci_anim(&["skill", "install", "--to", skills_folder.to_str().unwrap()]);

    assert_eq!(first.exit_code, 0, "{}", first.stdout);
    assert_eq!(
        first.json,
        json!({ "status": "ok", "command": "skill_install", "installed": [skill], "version": env!("CARGO_PKG_VERSION") })
    );
    let expected = expected_skill_files();
    assert_eq!(
        files_under(&skill),
        expected,
        "the installed skill matches skills/sci-anim plus VERSION"
    );
    let skill_md = std::fs::read_to_string(skill.join("SKILL.md")).unwrap();
    assert!(
        skill_md
            .lines()
            .take(15)
            .any(|line| line == "disable-model-invocation: true"),
        "SKILL.md frontmatter must disable implicit model invocation"
    );
    let openai_yaml = std::fs::read_to_string(skill.join("agents/openai.yaml")).unwrap();
    assert!(openai_yaml.contains("allow_implicit_invocation: false"));
    assert_eq!(
        std::fs::metadata(skill.join("scripts/fields"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o755
    );
    assert_eq!(
        std::fs::metadata(skill.join("SKILL.md"))
            .unwrap()
            .permissions()
            .mode()
            & 0o111,
        0
    );

    std::fs::write(skill.join("mine.md"), "added by hand").unwrap();
    std::fs::remove_file(skill.join("references/math.md")).unwrap();
    let second = sci_anim(&["skill", "install", "--to", skills_folder.to_str().unwrap()]);

    assert_eq!(second.exit_code, 0, "{}", second.stdout);
    assert_eq!(second.json, first.json);
    assert_eq!(
        files_under(&skill),
        expected,
        "a second install puts back the skill as it was built"
    );
    assert_eq!(entries(&skills_folder), ["sci-anim"]);
}

#[test]
fn installs_into_each_skills_folder_given() {
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (dir.path().join("a"), dir.path().join("b"));

    let run = sci_anim(&[
        "skill",
        "install",
        "--to",
        a.to_str().unwrap(),
        "--to",
        b.to_str().unwrap(),
    ]);

    assert_eq!(run.exit_code, 0, "{}", run.stdout);
    assert_eq!(
        run.json["installed"],
        json!([a.join("sci-anim"), b.join("sci-anim")])
    );
    assert_eq!(files_under(&b.join("sci-anim")), expected_skill_files());
}

#[test]
fn refuses_a_symlink_and_leaves_its_target_alone() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("checkout/skills/sci-anim");
    std::fs::create_dir_all(&target).unwrap();
    std::fs::write(
        target.join("SKILL.md"),
        "---\nname: sci-anim\n---\nworking copy\n",
    )
    .unwrap();
    let skills_folder = dir.path().join("skills");
    std::fs::create_dir(&skills_folder).unwrap();
    std::os::unix::fs::symlink(&target, skills_folder.join("sci-anim")).unwrap();

    let run = sci_anim(&["skill", "install", "--to", skills_folder.to_str().unwrap()]);

    assert_eq!(run.exit_code, 2, "{}", run.stdout);
    assert_eq!(
        run.json,
        json!({ "status": "error", "errors": [{
            "kind": "io",
            "file": skills_folder.join("sci-anim"),
            "message": format!("the skill folder is a link to {}, which sci_anim skill install never writes through; remove the link, or pass --to <skills folder> to install somewhere else", target.display()),
        }]})
    );
    assert_eq!(entries(&target), ["SKILL.md"]);
    assert_eq!(
        std::fs::read_to_string(target.join("SKILL.md")).unwrap(),
        "---\nname: sci-anim\n---\nworking copy\n"
    );
    assert_eq!(entries(&skills_folder), ["sci-anim"]);
}

#[test]
fn refuses_a_folder_or_file_that_is_not_the_sci_anim_skill() {
    let dir = tempfile::tempdir().unwrap();
    let other = dir.path().join("sci-anim");
    std::fs::create_dir(&other).unwrap();
    std::fs::write(other.join("SKILL.md"), "---\nname: something-else\n---\n").unwrap();

    let run = sci_anim(&["skill", "install", "--to", dir.path().to_str().unwrap()]);

    assert_eq!(run.exit_code, 2, "{}", run.stdout);
    assert_eq!(run.json["errors"][0]["kind"], "io");
    assert_eq!(run.json["errors"][0]["file"], json!(other));
    assert_eq!(entries(&other), ["SKILL.md"]);
    assert_eq!(
        std::fs::read_to_string(other.join("SKILL.md")).unwrap(),
        "---\nname: something-else\n---\n"
    );
}

#[test]
fn with_no_to_uses_vid_tool_skill_dir_and_never_touches_home_or_repo() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    let repo = dir.path().join("repo");
    let bundle = dir.path().join("vid_tool_skill");
    std::fs::create_dir_all(home.join("dot_dir")).unwrap();
    std::fs::create_dir_all(repo.join(".git")).unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_sci_anim"))
        .args(["skill", "install"])
        .current_dir(&repo)
        .env("HOME", &home)
        .env("VID_TOOL_SKILL_DIR", &bundle)
        .output()
        .unwrap();

    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let installed_skill = bundle.join("skills/sci-anim");
    assert_eq!(report["installed"], json!([installed_skill]));
    assert_eq!(files_under(&installed_skill), expected_skill_files());
    assert_eq!(entries(&home), ["dot_dir"]);
    assert_eq!(entries(&repo), [".git"]);
}
