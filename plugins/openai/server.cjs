const { spawn } = require("node:child_process");
const path = require("node:path");

const target = process.platform + "-" + process.arch;
const binary = {
  "win32-x64": "bykit.exe",
  "darwin-arm64": "darwin-arm64",
  "darwin-x64": "darwin-x64",
  "linux-arm64": "linux-arm64",
  "linux-x64": "linux-x64",
}[target];
if (!binary) throw new Error("Unsupported Bykit platform: " + target);

// Keep the workspace supplied by the host, even when installed elsewhere.
const server = spawn(path.join(__dirname, "server", binary), ["mcp"], {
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
