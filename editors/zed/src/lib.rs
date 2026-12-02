//! Starts `trd lsp` for Trident files. The highlighting comes from the Tree-sitter grammar in
//! `editors/tree-sitter-trident`; everything else comes from the language server.

use zed_extension_api::settings::LspSettings;
use zed_extension_api::{self as zed, LanguageServerId, Result};

struct Trident;

impl zed::Extension for Trident {
    fn new() -> Self {
        Trident
    }

    /// `trd` from `lsp.trd.binary.path` in the settings, or else from `PATH`.
    fn language_server_command(&mut self, id: &LanguageServerId, worktree: &zed::Worktree) -> Result<zed::Command> {
        let binary = LspSettings::for_worktree(id.as_ref(), worktree).ok().and_then(|s| s.binary);
        let command = match binary.as_ref().and_then(|b| b.path.clone()) {
            Some(path) => path,
            None => worktree.which("trd").ok_or_else(|| {
                "`trd` is not on PATH. Install it with `cargo install --path crates/cli` from the Trident repository, \
                 or set `lsp.trd.binary.path` in the settings."
                    .to_string()
            })?,
        };
        let args = binary.and_then(|b| b.arguments).unwrap_or_else(|| vec!["lsp".into()]);
        Ok(zed::Command { command, args, env: worktree.shell_env() })
    }
}

zed::register_extension!(Trident);
