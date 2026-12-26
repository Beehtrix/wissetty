#!/usr/bin/env node
// Starts the wissetty binary from the package for this system.
"use strict";

const { spawn } = require("node:child_process");

const windows = process.platform === "win32";
const name = `@wissetty/cli-${process.platform}-${process.arch}`;

let binary;
try {
  binary = require.resolve(`${name}/${windows ? "wissetty.exe" : "wissetty"}`);
} catch {
  console.error(`error: the package ${name} is not installed.
Either there is no binary for this system, or npm was told to skip optional dependencies.
Other ways to install wissetty: https://github.com/aigent-ist/wissetty`);
  process.exit(1);
}

const args = process.argv.slice(2);
if (process.execve && !windows) {
  // Replaces Node.js, so the terminal and signals work as without this script
  process.execve(binary, ["wissetty", ...args], process.env);
}

// Older Node.js versions and Windows: the binary decides what a signal does
const signals = ["SIGINT", "SIGTERM", "SIGHUP"];
const child = spawn(binary, args, { stdio: "inherit" });
for (const signal of signals) {
  // The terminal sends Ctrl+C to the binary as well, so it is not repeated
  process.on(signal, () => signal === "SIGINT" || child.kill(signal));
}
child.on("error", (error) => {
  console.error(`error: could not start ${binary}: ${error.message}`);
  process.exit(1);
});
child.on("exit", (code, signal) => {
  if (!signal) process.exit(code);
  for (const name of signals) process.removeAllListeners(name);
  process.kill(process.pid, signal);
});
