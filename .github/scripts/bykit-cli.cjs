#!/usr/bin/env node
const { spawn } = require("node:child_process");
const { join } = require("node:path");
const { constants } = require("node:os");

const target = process.platform + "-" + process.arch;
const binary = {
  "win32-x64": "bykit.exe",
  "linux-x64": "linux-x64",
  "linux-arm64": "linux-arm64",
  "darwin-x64": "darwin-x64",
  "darwin-arm64": "darwin-arm64",
}[target];
if (!binary) {
  console.error("Unsupported Bykit platform: " + target);
  process.exit(1);
}

const cli = spawn(join(__dirname, "server", binary), process.argv.slice(2), {
  stdio: "inherit",
  windowsHide: true,
});
cli.on("error", (error) => {
  console.error(error.message);
  process.exitCode = 1;
});
cli.on("exit", (code, signal) => {
  process.exitCode = code ?? (128 + (constants.signals[signal] ?? 0));
});
for (const signal of ["SIGINT", "SIGTERM"]) {
  process.once(signal, () => cli.kill(signal));
}
