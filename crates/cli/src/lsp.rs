//! `trd lsp`: the language server over stdio, for editors such as VS Code, Neovim, Helix and Zed.
//! `trident-lsp` does the work; this file only frames its messages with `Content-Length`.

use std::io::{BufRead, Write};
use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::Args;
use serde_json::{Value, json};
use trident_lsp::Server;

#[derive(Debug, Args)]
pub struct LspArgs {
    /// Accepted for clients that pass it. Stdio is the only transport.
    #[arg(long)]
    stdio: bool,
}

const PARSE_ERROR: i64 = -32700;

pub fn run(_: LspArgs) -> Result<ExitCode> {
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    let mut server = Server::new();
    let mut shut_down = false;
    while let Some(body) = read_message(&mut input)? {
        let message: Value = match serde_json::from_slice(&body) {
            Ok(message) => message,
            Err(e) => {
                let reply = json!({ "jsonrpc": "2.0", "id": null, "error": { "code": PARSE_ERROR, "message": e.to_string() } });
                write_message(&mut output, &reply)?;
                continue;
            }
        };
        match message["method"].as_str() {
            // The protocol asks for exit code 1 when the client skipped `shutdown`.
            Some("exit") => return Ok(if shut_down { ExitCode::SUCCESS } else { ExitCode::FAILURE }),
            Some("shutdown") => shut_down = true,
            _ => {}
        }
        for reply in server.handle(message) {
            write_message(&mut output, &reply)?;
        }
    }
    // The client closed stdin without `exit`.
    Ok(if shut_down { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

/// The body of the next message, or `None` at the end of input.
fn read_message(input: &mut impl BufRead) -> Result<Option<Vec<u8>>> {
    let mut length = None;
    loop {
        let mut line = String::new();
        if input.read_line(&mut line).context("could not read stdin")? == 0 {
            return Ok(None);
        }
        let line = line.trim_end();
        if line.is_empty() {
            if length.is_some() {
                break;
            }
            continue;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.trim().eq_ignore_ascii_case("content-length")
        {
            length = Some(value.trim().parse::<usize>().with_context(|| format!("bad header {line:?}"))?);
        }
    }
    let mut body = vec![0; length.unwrap_or_default()];
    input.read_exact(&mut body).context("stdin ended inside a message")?;
    Ok(Some(body))
}

fn write_message(output: &mut impl Write, message: &Value) -> Result<()> {
    let body = serde_json::to_vec(message)?;
    write!(output, "Content-Length: {}\r\n\r\n", body.len())?;
    output.write_all(&body)?;
    output.flush().context("could not write to stdout")
}
