use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::process::{Command, ExitCode};

use crate::env::EnvPlan;
use crate::error::{Error, Result};
use crate::fs as fsutil;

/// Resolves and executes a program with the planned environment.
///
/// On Unix this replaces the current process with `exec`, so it only returns
/// when execution fails.
pub fn run(program: &OsStr, args: &[OsString], plan: &EnvPlan<'_>) -> Result<ExitCode> {
    let path = resolve(program, plan)?;
    let mut command = Command::new(&path);
    command.args(args);
    plan.apply(&mut command);

    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;

        let error = command.exec();
        Err(Error::io(path, error))
    }

    #[cfg(not(unix))]
    {
        let status = command.status().map_err(|err| Error::io(path, err))?;
        Ok(exit_code(status))
    }
}

/// Resolves a program against the profile `PATH`, or the parent `PATH` in clean mode.
pub fn resolve(program: &OsStr, plan: &EnvPlan<'_>) -> Result<PathBuf> {
    let path = PathBuf::from(program);

    if path.is_absolute() || path.components().count() > 1 {
        if !fsutil::is_executable(&path) {
            return Err(Error::ProgramNotExecutable(path.display().to_string()));
        }

        return Ok(path);
    }

    let paths = plan.effective_path().or_else(|| {
        if plan.is_clean() {
            std::env::var_os("PATH")
        } else {
            None
        }
    });
    let Some(paths) = paths else {
        return Err(Error::PathNotSet);
    };

    for directory in std::env::split_paths(&paths) {
        let directory = if directory.as_os_str().is_empty() {
            PathBuf::from(".")
        } else {
            directory
        };
        let candidate = directory.join(program);

        if fsutil::is_executable(&candidate) {
            return Ok(candidate);
        }
    }

    Err(Error::ProgramNotFound(
        program.to_string_lossy().into_owned(),
    ))
}

#[cfg(not(unix))]
fn exit_code(status: std::process::ExitStatus) -> ExitCode {
    match status.code() {
        Some(code) if (0..=255).contains(&code) => ExitCode::from(code as u8),
        _ => ExitCode::from(1),
    }
}
