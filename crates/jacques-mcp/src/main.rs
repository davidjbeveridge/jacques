//! Read-only JACQUES MCP server over stdio.

#![forbid(unsafe_code)]

use std::env;
use std::io;

use jacques_mcp::Server;

fn main() -> io::Result<()> {
    let root = env::current_dir()?;
    jacques_mcp::serve_stdio(&Server::new(root))
}
