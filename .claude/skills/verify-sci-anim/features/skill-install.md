# Install the skill

`sci_anim skill install` writes the sci-anim skill the binary was built with into the `sci-anim` folder of a skills folder, with a `VERSION` file, so an agent with no checkout gets the skill that matches its binary. `--to` gives the skills folder, once for each. With no `--to` it installs into `$VID_TOOL_SKILL_DIR/skills`, and with that unset or blank it installs nothing and exits 2. It prints one ok report with each skill folder it wrote, under `installed`, and the `version`. It replaces a sci-anim skill installed there before, and refuses a link or any other folder in the way with exit 2.

## Sub-features

- `skill-install-to` writes every file of `skills/sci-anim/` byte for byte into `<skills folder>/sci-anim`, with `scripts/fields` executable, making the skills folder if needed. It adds `VERSION`, whose one line is what `sci_anim --version` prints.
- `skill-install-again` replaces an earlier install, dropping files added to it and putting back files removed from it, with the same report.
- `skill-install-env` installs, with no `--to`, into `$VID_TOOL_SKILL_DIR/skills`, and writes nothing under `HOME` or the current repository. `--to` wins over the variable.
- `skill-install-no-target` refuses, with no `--to` and `VID_TOOL_SKILL_DIR` unset or blank, with a `usage` error, exit 2, and installs nothing.
- `skill-install-link` refuses a link at `<skills folder>/sci-anim` with an `io` error naming the link's target, exit 2, and leaves the target untouched.
- `skill-install-foreign` refuses a folder there whose `SKILL.md` does not say `name: sci-anim`, exit 2, and leaves it untouched.

## How to get to it (user POV)

- Run `sci_anim skill install --to <skills folder>`, with `--to` once per skills folder, or set `VID_TOOL_SKILL_DIR` and run `sci_anim skill install`. The sci-anim skill and the README tell agents to run it after every upgrade. `sci_anim --version` names 0.30.0 or later.

## Driving it with the run helper

Preconditions:

- Baseline preconditions from the README hold, with `RUN` set.
- Never install into your real home folder: a developer's `~/.claude/skills/sci-anim` may be a link into this checkout. Give `HOME` and `VID_TOOL_SKILL_DIR` folders under `$RUN/work/`.

- **Given skills folder.** Run `$SKILL/scripts/run "$RUN" skill-install-to skill install --to "$RUN/work/project/.claude/skills"`. Exit 0. `jq -c .` prints `{"status":"ok","command":"skill_install","installed":["<RUN>/work/project/.claude/skills/sci-anim"],"version":"<the version in Cargo.toml>"}`. `diff -r skills/sci-anim "$RUN/work/project/.claude/skills/sci-anim"` prints only `Only in <RUN>/work/project/.claude/skills/sci-anim: VERSION`, and that file holds the line `sci_anim --version` prints. `stat -c %a "$RUN/work/project/.claude/skills/sci-anim/scripts/fields"` prints `755`.
- **The installed skill works.** Run `"$RUN/work/project/.claude/skills/sci-anim/scripts/fields" arrow | head -3` with `target/release` first on `PATH`. It prints arrow's fields.
- **Again.** Add a file with `echo mine > "$RUN/work/project/.claude/skills/sci-anim/mine.md"` and remove `references/math.md` from the install. Run `$SKILL/scripts/run "$RUN" skill-install-again skill install --to "$RUN/work/project/.claude/skills"`. Exit 0, the same report. `diff -r` against `skills/sci-anim` prints only the `VERSION` line, and `ls -A "$RUN/work/project/.claude/skills"` prints only `sci-anim`.
- **From the environment.** `mkdir -p "$RUN/work/home/.claude"`. Run `HOME="$RUN/work/home" VID_TOOL_SKILL_DIR="$RUN/work/bundle" $SKILL/scripts/run "$RUN" skill-install-env skill install`. Exit 0, `.installed` is `["<RUN>/work/bundle/skills/sci-anim"]`, and `$RUN/work/home/.claude` is still empty.
- **No target.** Run `env -u VID_TOOL_SKILL_DIR HOME="$RUN/work/home" $SKILL/scripts/run "$RUN" skill-install-no-target skill install`, and again with `VID_TOOL_SKILL_DIR=" "`. Exit 2, `.errors[0].kind` is `usage`, the message names `--to` and `VID_TOOL_SKILL_DIR`, and `$RUN/work/home/.claude` is still empty.
- **Link refused.** Make a folder with a `SKILL.md` that says `name: sci-anim` and link `<skills folder>/sci-anim` to it. Run `$SKILL/scripts/run "$RUN" skill-install-link skill install --to <skills folder>`. Exit 2. `jq -c '.errors[]|[.kind,.file]'` prints `["io","<skills folder>/sci-anim"]`, and `.message` names the target. The target's files are unchanged (`sha256sum` before and after), and the link is still a link.
- **Foreign folder refused.** Put a folder `sci-anim` with `SKILL.md` saying `name: other` in a skills folder and install into it. Exit 2, kind `io`, the folder unchanged.
- **Proof.** The `.stdout.json` and `.exit` files of each check, the `diff -r` and `stat` output, and the checksums of the link's target, in `$RUN`.

## Gotchas

- Never install into the checkout's own `.claude/skills`, and never commit an installed skill.

- The report's paths are as `--to` gave them, so a relative `--to` gives a relative path.
- The binary carries the skill from its build. After editing `skills/sci-anim/`, rebuild before you install, or the install is the old skill. doctor flags a skill file newer than the binary.
- An install that stops part way can leave `<skills folder>/.sci-anim.installing-<pid>`. No later install removes it, so delete it yourself.
