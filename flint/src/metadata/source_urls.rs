use std::{collections::HashMap, path::Path, time::Duration};

use serde::Deserialize;

use crate::{
    command::run_command_with_timeout,
    errors::{CommandError, FetchError},
    modified_time::RemoteInput,
};

const URL_CMD: &str = r"nix eval --json --impure --expr '
 builtins.mapAttrs (_: v: {
   url = v.url or null;
   flake = v.flake or true;
 }) ((import {PATH}).inputs)
'
";

#[derive(Debug, Deserialize)]
struct InputMetadata {
    url:   String,
    flake: bool,
}

/// Get URL-backed inputs declared in `flake.nix`.
///
/// Evaluates the flake's `inputs` attribute and extracts each input's `url`
/// and `flake` fields. Inputs without an explicit `flake` field default to
/// flakes, matching Nix's behavior.
///
/// # Arguments
///
/// * `timeout` - Maximum time allowed for the Nix evaluation.
/// * `flake_dir_path` - Path to the flake directory.
///
/// # Returns
///
/// Returns a vector of `RemoteInput` values containing each input name, URL,
/// and flake classification.
///
/// # Errors
///
/// Returns `FetchError` if the Nix command fails, exits with a non-zero status,
/// or returns JSON that cannot be parsed into the expected input metadata map.
pub fn get_input_urls(
    timeout: Duration,
    flake_dir_path: &Path,
) -> Result<Vec<RemoteInput>, FetchError> {
    let flake_path = flake_dir_path.join("flake.nix");
    let cmd = URL_CMD.replace("{PATH}", &flake_path.display().to_string());

    let output = run_command_with_timeout(&cmd, timeout)?;

    if output.status.success() {
        let mut inputs = Vec::<RemoteInput>::new();
        let input_map: HashMap<String, InputMetadata> =
            serde_json::from_slice(&output.stdout)?;

        for (input_name, metadata) in input_map {
            inputs.push(RemoteInput {
                input_name,
                input_url: metadata.url,
                is_flake: metadata.flake,
            });
        }

        tracing::trace!(
            "Successfully fetched metadata for {} flake inputs",
            inputs.len()
        );

        Ok(inputs)
    } else {
        let stdout_str = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr_str = String::from_utf8_lossy(&output.stderr).to_string();
        let code = output.status.code().unwrap_or(1);
        Err(FetchError::CommandError(CommandError::NonZeroExitCode(
            code, stderr_str, stdout_str,
        )))
    }
}
