use anyhow::{bail, Context, Result};
use std::path::Path;
use std::process::{Command, Output};

pub fn run(program: &str, args: &[&str], cwd: Option<&Path>) -> Result<Output> {
    let mut command = Command::new(program);
    command.args(args);
    if let Some(cwd) = cwd {
        command.current_dir(cwd);
    }
    let output = command
        .output()
        .with_context(|| format!("failed to execute {program}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = if stderr.trim().is_empty() {
            stdout.trim().to_string()
        } else {
            stderr.trim().to_string()
        };
        bail!(
            "command failed ({program} {}): {}\n{}",
            args.join(" "),
            output.status,
            detail
        );
    }
    Ok(output)
}

pub fn run_text(program: &str, args: &[&str], cwd: Option<&Path>) -> Result<String> {
    let output = run(program, args, cwd)?;
    String::from_utf8(output.stdout)
        .with_context(|| format!("{program} output was not valid UTF-8"))
}

pub fn run_bytes(program: &str, args: &[&str], cwd: Option<&Path>) -> Result<Vec<u8>> {
    let output = run(program, args, cwd)?;
    Ok(output.stdout)
}

pub fn succeeds(program: &str, args: &[&str], cwd: Option<&Path>) -> bool {
    let mut command = Command::new(program);
    command.args(args);
    if let Some(cwd) = cwd {
        command.current_dir(cwd);
    }
    command
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}
