//! Read-only JAQUES MCP server over stdio.

#![forbid(unsafe_code)]

use std::env;
use std::io;

use jaques_mcp::Server;

fn main() -> io::Result<()> {
    let root = env::current_dir()?;
    jaques_mcp::serve_stdio(&Server::new(root))
}
