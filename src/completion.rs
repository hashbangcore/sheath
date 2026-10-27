use std::collections::BTreeSet;
use std::ffi::OsStr;

use clap_complete::CompletionCandidate;

use crate::config::Config;
use crate::store::Store;

pub(crate) fn profile_candidates(current: &OsStr) -> Vec<CompletionCandidate> {
    let Some(current) = current.to_str() else {
        return Vec::new();
    };
    let Ok(config) = Config::load(None) else {
        return Vec::new();
    };
    let store = Store::new(config.store);
    let Ok(profiles) = store.list() else {
        return Vec::new();
    };

    let parent = current
        .rsplit_once('/')
        .map_or("", |(parent, _)| parent)
        .to_owned();
    let parent_prefix = if parent.is_empty() {
        String::new()
    } else {
        format!("{parent}/")
    };
    let mut candidates = BTreeSet::new();

    for profile in profiles {
        let Some(remainder) = profile.as_str().strip_prefix(&parent_prefix) else {
            continue;
        };

        let candidate = match remainder.split_once('/') {
            Some((directory, _)) => format!("{parent_prefix}{directory}/"),
            None => format!("{parent_prefix}{remainder}"),
        };

        if candidate.starts_with(current) {
            candidates.insert(candidate);
        }
    }

    candidates
        .into_iter()
        .map(CompletionCandidate::new)
        .collect()
}

pub(crate) fn print_completion_setup(shell: clap_complete::Shell) -> crate::error::Result<()> {
    let setup = match shell {
        clap_complete::Shell::Bash => "source <(COMPLETE=bash sheath)\n",
        clap_complete::Shell::Elvish => "eval (E:COMPLETE=elvish sheath | slurp)\n",
        clap_complete::Shell::Fish => "COMPLETE=fish sheath | source\n",
        clap_complete::Shell::PowerShell => {
            "$env:COMPLETE = \"powershell\"; sheath | Out-String | Invoke-Expression; Remove-Item Env:\\COMPLETE\n"
        }
        clap_complete::Shell::Zsh => "source <(COMPLETE=zsh sheath)\n",
        _ => return Err(crate::error::Error::msg("unsupported completion shell")),
    };

    std::io::Write::write_all(&mut std::io::stdout(), setup.as_bytes())
        .map_err(|error| crate::error::Error::msg(format!("could not write completions: {error}")))
}
