# Bykit

Search code, inspect Git changes and query structured data from a terminal or an MCP client.

```sh
npm install -g bykit --allow-scripts=bykit
bykit --version
bykit map --depth 2
bykit read README.md:1-20
```

When npm permits install scripts, a direct global install runs `bykit setup --global` for detected agents. This adds MCP connections, supported hooks and marked instructions. Start a new agent session to load them. If scripts were blocked or you installed an agent later, run `bykit setup --global`.

For CLI only, use `npm install -g --ignore-scripts bykit` or set `BYKIT_NO_SETUP=1` before installation. Local dependencies and one-off runs such as `npx -y bykit --help` skip setup. To remove agent settings, run `bykit setup --global --uninstall` before uninstalling the package.

Setup records the installed executable path. If switching Node versions moves your global packages, install Bykit under the new version, run `bykit setup --global` and reconnect your agents.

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

The eight MCP tools inspect files in the host environment. The full CLI also supports changes and command execution.

The package includes native binaries for Windows x64, Linux x64 and ARM64, and macOS x64 and ARM64. Requires Node.js 18 or newer. No runtime downloads.

[Documentation](https://github.com/bahadryalcn/bykit#readme) · [Website](https://bykit.bycoda.codes/) · [MIT license](https://github.com/bahadryalcn/bykit/blob/main/LICENSE)
