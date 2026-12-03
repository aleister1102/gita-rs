//! Completion requests answered by the binary. The requests use the fish protocol, which prints
//! one `value<TAB>help` line per candidate.

use std::fs;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

fn complete(home: &Path, words: &[&str]) -> Vec<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_gita"))
        .env("GITA_COMPLETE", "fish")
        .env("GITA_PROJECT_HOME", home)
        .args(["--", "gita"])
        .args(words)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "completion failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|line| line.split('\t').next().unwrap().to_string())
        .collect()
}

fn write_config(dir: &Path, repos: &[&str], groups: &str) {
    fs::create_dir_all(dir).unwrap();
    let rows: String = repos
        .iter()
        .map(|name| format!("/repos/{name},{name},,\n"))
        .collect();
    fs::write(dir.join("repos.csv"), rows).unwrap();
    fs::write(dir.join("groups.csv"), groups).unwrap();
}

#[test]
fn subcommands_include_builtin_and_custom_delegated_commands() {
    let tmp = TempDir::new().unwrap();
    let config = tmp.path().join("gita");
    write_config(&config, &[], "");
    fs::write(
        config.join("cmds.json"),
        r#"{"hello": {"cmd": "git status", "help": "say hello"}}"#,
    )
    .unwrap();

    assert_eq!(complete(tmp.path(), &["fe"]), ["fetch"]);
    assert_eq!(complete(tmp.path(), &["hel"]), ["hello"]);
    assert_eq!(complete(tmp.path(), &["works"]), ["workspace"]);
}

#[test]
fn arguments_complete_the_names_each_command_accepts() {
    let tmp = TempDir::new().unwrap();
    write_config(
        &tmp.path().join("gita"),
        &["beta", "alpha"],
        "grp:alpha beta:\n",
    );

    assert_eq!(
        complete(tmp.path(), &["fetch", ""]),
        ["grp", "alpha", "beta"]
    );
    assert_eq!(complete(tmp.path(), &["fetch", "alpha", "b"]), ["beta"]);
    assert_eq!(complete(tmp.path(), &["rm", ""]), ["alpha", "beta"]);
    assert_eq!(complete(tmp.path(), &["ll", "g"]), ["grp"]);
    assert_eq!(
        complete(tmp.path(), &["context", ""]),
        ["auto", "none", "grp"]
    );
}

#[test]
fn candidates_come_from_the_active_workspace() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path().join("gita");
    write_config(&root, &["alpha"], "");
    write_config(&root.join("workspaces/work"), &["omega"], "");
    fs::write(root.join("workspace"), "work").unwrap();

    assert_eq!(complete(tmp.path(), &["ls", ""]), ["omega"]);
    assert_eq!(
        complete(tmp.path(), &["workspace", "use", ""]),
        ["default", "work"]
    );
}
