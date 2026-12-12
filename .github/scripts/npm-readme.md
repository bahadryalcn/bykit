# Bykit

Search code, inspect Git changes and query structured data from a terminal or an MCP client.

```sh
npm install -g bykit
bykit --version
bykit map --depth 2
bykit read README.md:1-20
```

For one-off use, run `npx -y bykit --help`.

## MCP

Start the read-only stdio server with `bykit mcp` or configure a client to launch it with npx.

```json
{
  "mcpServers": {
    "bykit": {
      "command": "npx",
      "args": ["-y", "bykit", "mcp"]
    }
  }
}
```

The eight MCP tools inspect files in the host environment. The full CLI also supports changes and command execution. Installing the package does not change agent settings.

The package includes native binaries for Windows x64, Linux x64 and ARM64, and macOS x64 and ARM64. Requires Node.js 18 or newer. No install scripts or runtime downloads.

[Documentation](https://github.com/bahadryalcn/bykit#readme) · [Website](https://bykit.bycoda.codes/) · [MIT license](https://github.com/bahadryalcn/bykit/blob/main/LICENSE)
