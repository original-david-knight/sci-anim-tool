//! The sci-anim skill this binary was built with, and `sci_anim skill install`, which writes it
//! into skills folders given with `--to` or into `$VID_TOOL_SKILL_DIR/skills`.

use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::cli::{ToolError, VERSION_LINE};

struct SkillFile {
    path: &'static str,
    bytes: &'static [u8],
    executable: bool,
}

const SKILL_FILES: &[SkillFile] = include!(concat!(env!("OUT_DIR"), "/skill_files.rs"));

const SKILL_FOLDER: &str = "sci-anim";

pub(crate) fn default_or_given(given: Vec<PathBuf>) -> Result<Vec<PathBuf>, ToolError> {
    resolve_skills_folders(given, std::env::var_os("VID_TOOL_SKILL_DIR").as_deref())
}

pub(crate) fn resolve_skills_folders(
    given: Vec<PathBuf>,
    vid_tool_skill_dir: Option<&OsStr>,
) -> Result<Vec<PathBuf>, ToolError> {
    if !given.is_empty() {
        return Ok(given);
    }
    if let Some(dir) = vid_tool_skill_dir.filter(|v| !v.to_string_lossy().trim().is_empty()) {
        return Ok(vec![PathBuf::from(dir).join("skills")]);
    }
    Err(ToolError::Usage {
        message:
            "no target skills folder given; pass --to <SKILLS_FOLDER> or set VID_TOOL_SKILL_DIR"
                .into(),
    })
}

pub(crate) fn install(skills_folders: &[PathBuf]) -> Result<Vec<PathBuf>, Vec<ToolError>> {
    let mut installed = Vec::new();
    let mut errors = Vec::new();
    for skills_folder in skills_folders {
        match install_into(skills_folder) {
            Ok(skill) => installed.push(skill),
            Err(error) => errors.push(error),
        }
    }
    if errors.is_empty() {
        Ok(installed)
    } else {
        Err(errors)
    }
}

fn install_into(skills_folder: &Path) -> Result<PathBuf, ToolError> {
    let skill = skills_folder.join(SKILL_FOLDER);
    let refuse = |message: String| ToolError::Io {
        file: skill.clone(),
        message,
    };
    let earlier_install = match fs::symlink_metadata(&skill) {
        Err(e) if e.kind() == ErrorKind::NotFound => false,
        Err(e) => return Err(io_error(&skill, e)),
        Ok(meta) if meta.file_type().is_symlink() => {
            let target = fs::read_link(&skill).map_err(|e| io_error(&skill, e))?;
            return Err(refuse(format!(
                "the skill folder is a link to {}, which sci_anim skill install never writes through; remove the link, or pass --to <skills folder> to install somewhere else",
                target.display()
            )));
        }
        Ok(meta) if meta.is_dir() && is_sci_anim_skill(&skill) => true,
        Ok(_) => {
            return Err(refuse(
                "the skill folder is in the way and is not a sci-anim skill, since it has no SKILL.md that says `name: sci-anim`; move it, or pass --to <skills folder> to install somewhere else"
                    .into(),
            ));
        }
    };
    let pid = std::process::id();
    let installing = skills_folder.join(format!(".{SKILL_FOLDER}.installing-{pid}"));
    remove(&installing)?;
    for file in SKILL_FILES {
        write_skill_file(&installing, file)?;
    }
    let version_path = installing.join("VERSION");
    fs::write(&version_path, format!("{VERSION_LINE}\n"))
        .map_err(|e| io_error(&version_path, e))?;

    if earlier_install {
        let replacing = skills_folder.join(format!(".{SKILL_FOLDER}.replacing-{pid}"));
        remove(&replacing)?;
        fs::rename(&skill, &replacing).map_err(|e| io_error(&skill, e))?;
        if let Err(e) = fs::rename(&installing, &skill) {
            let _ = fs::rename(&replacing, &skill);
            let _ = remove(&installing);
            return Err(io_error(&skill, e));
        }
        remove(&replacing)?;
    } else {
        fs::rename(&installing, &skill).map_err(|e| io_error(&skill, e))?;
    }
    Ok(skill)
}

fn is_sci_anim_skill(folder: &Path) -> bool {
    let path = folder.join("SKILL.md");
    if !fs::symlink_metadata(&path).is_ok_and(|meta| meta.file_type().is_file()) {
        return false;
    }
    let Ok(text) = fs::read_to_string(&path) else {
        return false;
    };
    let mut lines = text.lines().map(|l| l.trim_end_matches('\r'));
    lines.next() == Some("---")
        && lines
            .take_while(|line| *line != "---")
            .any(|line| line.trim() == "name: sci-anim")
}

fn remove(path: &Path) -> Result<(), ToolError> {
    let removing = match fs::symlink_metadata(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => Err(e),
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
    };
    removing.map_err(|e| io_error(path, e))
}

fn write_skill_file(installing: &Path, file: &SkillFile) -> Result<(), ToolError> {
    let path = installing.join(file.path);
    fs::create_dir_all(path.parent().expect("a skill file is in a folder"))
        .map_err(|e| io_error(&path, e))?;
    fs::write(&path, file.bytes).map_err(|e| io_error(&path, e))?;
    #[cfg(unix)]
    if file.executable {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755))
            .map_err(|e| io_error(&path, e))?;
    }
    Ok(())
}

fn io_error(file: &Path, error: std::io::Error) -> ToolError {
    ToolError::Io {
        file: file.to_path_buf(),
        message: error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folders(paths: &[&str]) -> Vec<PathBuf> {
        paths.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn resolves_given_then_env_else_usage_error() {
        let env = Some(OsStr::new("/env/bundle"));
        assert_eq!(
            resolve_skills_folders(folders(&["/tmp/a", "/tmp/b"]), env).unwrap(),
            folders(&["/tmp/a", "/tmp/b"])
        );
        assert_eq!(
            resolve_skills_folders(vec![], env).unwrap(),
            folders(&["/env/bundle/skills"])
        );
        for unset in [None, Some(OsStr::new("")), Some(OsStr::new("  "))] {
            assert!(matches!(
                resolve_skills_folders(vec![], unset),
                Err(ToolError::Usage { .. })
            ));
        }
    }
}
