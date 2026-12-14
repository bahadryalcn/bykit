#!/usr/bin/env node
const { spawn, spawnSync } = require("node:child_process");
const { realpathSync } = require("node:fs");
const { join, isAbsolute } = require("node:path");
const { constants } = require("node:os");

const target = process.platform + "-" + process.arch;
const binary = {
  "win32-x64": "bykit.exe",
  "linux-x64": "linux-x64/bykit",
  "linux-arm64": "linux-arm64/bykit",
  "darwin-x64": "darwin-x64/bykit",
  "darwin-arm64": "darwin-arm64/bykit",
}[target];
if (!binary) {
  console.error("Unsupported Bykit platform: " + target);
  process.exit(1);
}

const executable = join(__dirname, "server", binary);

// Only a direct global install may write agent settings. npm can also run a
// dependency's postinstall with global=true, so verify its location too.
if (process.argv[2] === "--npm-postinstall" && process.env.npm_lifecycle_event === "postinstall") {
  const env = process.env;
  const prefix = env.npm_config_global_prefix || env.npm_config_prefix;
  const home = process.platform === "win32" ? env.USERPROFILE : env.HOME;
  if (env.npm_config_global !== "true" || env.BYKIT_NO_SETUP === "1" ||
      env.BYKIT_READ_ONLY === "1" || !home || !prefix || !isAbsolute(home) || !isAbsolute(prefix)) return;
  const modules = join(prefix, process.platform === "win32" ? "" : "lib", "node_modules");
  try {
    if (join(realpathSync(modules), "bykit") !== realpathSync(__dirname)) return;
    const result = spawnSync(executable, ["setup", "--global", "--binary", executable], {
      cwd: home, windowsHide: true, timeout: 30000, encoding: "utf8",
      env: { ...env, BYKIT_STATS: "off" },
    });
    if (result.status === 0) {
      process.stderr.write(result.stdout);
      return;
    }
  } catch {
    // Setup is best-effort. The CLI remains usable without any agents.
  }
  console.warn("Bykit agent setup skipped. Run bykit setup --global to retry.");
  return;
}

const cli = spawn(executable, process.argv.slice(2), {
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
