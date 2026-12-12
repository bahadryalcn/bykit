// The installed CLI owns the MCP protocol. Pass stdio through without a shell.
const { spawn } = require("node:child_process");
const server = spawn("bykit", ["mcp"], { stdio: "inherit", windowsHide: true });
server.on("error", () => {
  console.error("Could not start Bykit. Check that the Bykit CLI is on PATH.");
  process.exitCode = 1;
});
server.on("exit", code => { process.exitCode = code ?? 1; });
for (const signal of ["SIGTERM", "SIGINT"]) {
  process.on(signal, () => { if (server.exitCode === null) server.kill(signal); });
}
