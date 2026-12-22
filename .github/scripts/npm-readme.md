# Bykit

Bykit is a local CLI and read-only MCP server for coding agents. Keep test logs on disk, find failures, read individual functions, check Git patches and query local data. Use the CLI directly or connect the server to an MCP client.

[Website](https://bykit.bycoda.codes/) · [Commands](https://bykit.bycoda.codes/commands.html) · [Agent setup](https://bykit.bycoda.codes/coding-agents.html) · [Benchmarks](https://bykit.bycoda.codes/benchmarks.html)

## Try it

In a project with an npm test script, run `npx -y bykit run -- npm test`. The summary points to the saved log. This command leaves agent settings alone.

## Install

```sh
npm install -g bykit --allow-scripts=bykit
bykit --version
bykit map --depth 2
bykit read README.md:1-20
```

When npm permits install scripts, a direct global install runs `bykit setup --global` for detected agents. This adds MCP connections, supported hooks and marked instructions. Claude Code uses the CLI and gets an MCP connection only with `bykit setup --global --mcp`. Start a new agent session to load them. If scripts were blocked or you installed an agent later, run `bykit setup --global`.

For CLI only, use `npm install -g --ignore-scripts bykit` or set `BYKIT_NO_SETUP=1` before installation. Local dependencies and one-off runs such as `npx -y bykit --help` skip setup. To remove agent settings, run `bykit setup --global --uninstall` before uninstalling the package.

Setup records the installed executable path. If switching Node versions moves your global packages, install Bykit under the new version, run `bykit setup --global` and reconnect your agents.

## MCP

Start the read-only stdio server with `bykit mcp` or configure a client to launch it with npx.

```json
{
  "mcpServers": {
    "bykit": {
      "command": "npx",
      "args": ["-y", "bykit@VERSION", "mcp"]
    }
  }
}
```

The default MCP server can read files available to the host process. The CLI also supports file changes and command execution. See the [MCP guide](https://github.com/bahadryalcn/bykit/blob/main/docs/mcp.md) for request examples.

If a relative path resolves in the wrong project, append `"--cwd", "/absolute/project/path"` to `args` and reconnect the client. This sets the starting directory for relative paths. A client on a remote machine sees files on that machine.

For automatic setup, run `bykit doctor` to check the local configuration. Use one setup method per client to avoid duplicate servers. You can also [install a desktop bundle](https://github.com/bahadryalcn/bykit/releases/latest) without Node.js.

The package includes native binaries for Windows x64, Linux x64 and ARM64, and macOS x64 and ARM64. Requires Node.js 18 or newer. No runtime downloads.

## Tools

<!-- tools -->

## Benchmarks

Compare [commands with verified equivalent output](https://bykit.bycoda.codes/benchmarks.html#by-command) or explore [saved logs and summaries](https://bykit.bycoda.codes/benchmarks.html#run-logs). The first comparison counts commands and output. The second counts output only. Neither measures a full agent session.

[Documentation](https://github.com/bahadryalcn/bykit#readme) · [Website](https://bykit.bycoda.codes/) · [MIT license](https://github.com/bahadryalcn/bykit/blob/main/LICENSE)
