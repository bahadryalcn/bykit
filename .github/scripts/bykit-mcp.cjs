#!/usr/bin/env node
const { spawn } = require("node:child_process");
const { join } = require("node:path");

const target = process.platform + "-" + process.arch;
const binary = {
  "win32-x64": "bykit.exe",
  "linux-x64": "linux-x64",
  "linux-arm64": "linux-arm64",
  "darwin-x64": "darwin-x64",
  "darwin-arm64": "darwin-arm64",
}[target];
if (!binary) throw new Error("Unsupported Bykit platform: " + target);

// Inherit the host's workspace. Never forward arguments to other CLI commands.
const server = spawn(join(__dirname, "server", binary), ["mcp"], {
  stdio: "inherit",
  windowsHide: true,
});
server.on("error", (error) => {
  console.error(error.message);
  process.exitCode = 1;
});
server.on("exit", (code) => { process.exitCode = code ?? 1; });
for (const signal of ["SIGINT", "SIGTERM"]) {
  process.once(signal, () => server.kill(signal));
}
