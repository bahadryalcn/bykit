# Bykit for Claude Code

This plugin connects Claude Code to Bykit on your computer. Both the
[Bykit CLI](https://bykit.bycoda.codes/) and a POSIX shell (`sh`) must be on
Claude Code's PATH. On Windows, Git for Windows supplies `sh.exe` in its
`bin` folder. Use only one Bykit integration per project.

```text
/plugin install bykit --marketplace bahadryalcn/bykit
```

The MCP server provides eight read-only tools. The PreToolUse hook receives
Bash, PowerShell and Grep requests. It can rewrite simple commands or redirect
supported searches. The host retains control of execution permissions.

Bykit processes requests locally. Results go back to Claude Code. Bykit
can store usage counts and command output logs on the machine. Set
`BYKIT_STATS=off` to disable statistics and `BYKIT_DISABLE_HOOK=1` to disable hooks.
The launchers do not download or install software.
