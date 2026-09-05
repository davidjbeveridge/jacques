//! Read-only UIS MCP server over stdio.

#![forbid(unsafe_code)]

use std::env;
use std::io;

use uis_mcp::Server;

fn main() -> io::Result<()> {
    let root = env::current_dir()?;
    uis_mcp::serve_stdio(&Server::new(root))
}
