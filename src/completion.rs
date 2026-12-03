//! Shell completion: candidate values read from the active workspace, and the command tree that
//! the `clap_complete` engine walks. The shell runs gita again on each Tab press, so names always
//! match the current config.

use std::collections::HashMap;
use std::io::Write;

use anyhow::{Context, Result};
use clap::{Arg, ArgAction, Command, CommandFactory};
use clap_complete::engine::{ArgValueCandidates, CompletionCandidate};
use clap_complete::env::Shells;
use clap_complete::CompleteEnv;

use crate::cli::Cli;
use crate::config::{self, GroupProp, RepoProp};
use crate::{delegate, info};

/// Environment variable that marks a run as a completion request from a shell.
const VAR: &str = "GITA_COMPLETE";

/// Answers a completion request and exits. Returns on a normal run.
/// Call this before anything writes to stdout.
pub fn handle_request() {
    CompleteEnv::with_factory(command).var(VAR).complete();
}

pub fn shell_names() -> Vec<&'static str> {
    Shells::builtins().names().collect()
}

/// Writes the script that registers gita's completer with `shell`.
pub fn write_registration(shell: &str, out: &mut dyn Write) -> Result<()> {
    let shells = Shells::builtins();
    let completer = shells
        .completer(shell)
        .with_context(|| format!("unsupported shell: {shell}"))?;
    completer.write_registration(VAR, "gita", "gita", "gita", out)?;
    Ok(())
}

/// The built-in commands plus one subcommand per `cmds.json` entry.
pub fn command() -> Command {
    let mut cmd = Cli::command()
        // gita handles `-v` and `--version` itself and has no help flags, so offer only those.
        .disable_help_flag(true)
        .disable_help_subcommand(true)
        .disable_version_flag(true)
        .arg(
            Arg::new("print-version")
                .short('v')
                .long("version")
                .action(ArgAction::SetTrue)
                .help("print version"),
        );
    for (name, help) in delegated() {
        let sub = Command::new(name.clone()).about(help).arg(
            Arg::new("repo")
                .num_args(0..)
                .add(ArgValueCandidates::new(repos_and_groups)),
        );
        // A `cmds.json` entry replaces a built-in command of the same name at run time.
        cmd = if cmd.find_subcommand(&name).is_some() {
            cmd.mut_subcommand(name, |_| sub)
        } else {
            cmd.subcommand(sub)
        };
    }
    cmd
}

fn delegated() -> Vec<(String, String)> {
    let mut cmds: Vec<_> = delegate::load_cmds()
        .unwrap_or_default()
        .into_iter()
        .map(|(name, def)| (name, def.help))
        .collect();
    cmds.sort();
    cmds
}

fn load() -> (HashMap<String, RepoProp>, HashMap<String, GroupProp>) {
    // Skip the per-repo git check: it costs one filesystem probe per repo on every Tab press.
    let repos = config::load_repos(true).unwrap_or_default();
    let groups = config::load_groups(&repos).unwrap_or_default();
    (repos, groups)
}

fn candidate(value: impl Into<String>, help: impl Into<String>) -> CompletionCandidate {
    let help = help.into();
    CompletionCandidate::new(value.into()).help((!help.is_empty()).then(|| help.into()))
}

/// Shells that keep the given order show the candidates sorted by name.
fn sorted(mut pairs: Vec<(String, String)>) -> Vec<CompletionCandidate> {
    pairs.sort();
    pairs
        .into_iter()
        .map(|(value, help)| candidate(value, help))
        .collect()
}

fn repo_candidates(repos: HashMap<String, RepoProp>) -> Vec<CompletionCandidate> {
    sorted(repos.into_iter().map(|(n, prop)| (n, prop.path)).collect())
}

fn group_candidates(groups: HashMap<String, GroupProp>) -> Vec<CompletionCandidate> {
    sorted(
        groups
            .into_iter()
            .map(|(n, prop)| (n, format!("group of {} repo(s)", prop.repos.len())))
            .collect(),
    )
}

pub fn repos() -> Vec<CompletionCandidate> {
    repo_candidates(load().0)
}

pub fn groups() -> Vec<CompletionCandidate> {
    group_candidates(load().1)
}

pub fn repos_and_groups() -> Vec<CompletionCandidate> {
    let (repos, groups) = load();
    let mut all = group_candidates(groups);
    all.extend(repo_candidates(repos));
    all
}

pub fn contexts() -> Vec<CompletionCandidate> {
    let mut all = vec![
        candidate(
            "auto",
            "use the group whose path holds the current directory",
        ),
        candidate("none", "remove the context"),
    ];
    all.extend(groups());
    all
}

pub fn delegated_cmds() -> Vec<CompletionCandidate> {
    delegated()
        .into_iter()
        .map(|(name, help)| candidate(name, help))
        .collect()
}

pub fn workspaces() -> Vec<CompletionCandidate> {
    config::list_workspaces()
        .unwrap_or_default()
        .into_iter()
        .map(|name| candidate(name, ""))
        .collect()
}

/// Workspaces that `gita workspace use` accepts.
pub fn usable_workspaces() -> Vec<CompletionCandidate> {
    let mut all = vec![candidate("default", "root workspace")];
    all.extend(workspaces());
    all
}

fn info_items(in_use: bool) -> Vec<CompletionCandidate> {
    let used = info::load_info_items();
    info::ALL_INFO_ITEMS
        .iter()
        .filter(|item| used.iter().any(|u| u == *item) == in_use)
        .map(|item| candidate(*item, ""))
        .collect()
}

pub fn used_info_items() -> Vec<CompletionCandidate> {
    info_items(true)
}

pub fn unused_info_items() -> Vec<CompletionCandidate> {
    info_items(false)
}

pub fn situations() -> Vec<CompletionCandidate> {
    sorted(info::load_color_encoding().into_iter().collect())
}

pub fn colors() -> Vec<CompletionCandidate> {
    info::color_names()
        .into_iter()
        .map(|name| candidate(name, ""))
        .collect()
}
