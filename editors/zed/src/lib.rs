//! The Zed extension of the Subrosa editor preview. It starts `sr lsp` for Rust files, from the `sr` of the project's
//! shell, or from the `lsp.subrosa.binary` settings of Zed.

use zed_extension_api::{self as zed, LanguageServerId, Result, Worktree, settings::LspSettings};

/// Where a developer gets `sr`.
const INSTALL: &str = "https://github.com/rebasedinc/subrosa/releases";

struct Subrosa;

impl zed::Extension for Subrosa {
    fn new() -> Self {
        Self
    }

    fn language_server_command(&mut self, id: &LanguageServerId, worktree: &Worktree) -> Result<zed::Command> {
        let binary = LspSettings::for_worktree(id.as_ref(), worktree).ok().and_then(|settings| settings.binary);
        let configured = binary.as_ref().and_then(|binary| binary.path.clone());
        let command = configured.or_else(|| worktree.which("sr")).ok_or_else(|| {
            format!("Subrosa Rust needs `sr` 0.4.0 or later on the PATH of the project's shell. Install it from {INSTALL}.")
        })?;
        let args = binary.and_then(|binary| binary.arguments).unwrap_or_else(|| vec!["lsp".to_owned()]);
        Ok(zed::Command { command, args, env: worktree.shell_env() })
    }
}

zed::register_extension!(Subrosa);
