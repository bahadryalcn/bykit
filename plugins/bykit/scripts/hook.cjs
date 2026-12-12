// Missing CLI or a failed hook leaves the original tool call unchanged.
const { spawnSync } = require("node:child_process");
const result = spawnSync("bykit", ["hook", "claude"], {
  stdio: ["inherit", "pipe", "ignore"],
  windowsHide: true,
  timeout: 5000
});
if (result.status === 0 && result.stdout) process.stdout.write(result.stdout);
