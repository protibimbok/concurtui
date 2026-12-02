#!/usr/bin/env node
"use strict";

// Runs the prebuilt binary from the platform package that npm installed
// through optionalDependencies (only the one matching this os/cpu gets installed).

const { spawn } = require("node:child_process");

const SUPPORTED = ["linux-x64", "linux-arm64", "darwin-x64", "darwin-arm64", "win32-x64"];
const platform = `${process.platform}-${process.arch}`;
const pkg = `@concurtui/${platform}`;
const exe = process.platform === "win32" ? "concurtui.exe" : "concurtui";

function fail(message) {
  console.error(`concurtui: ${message}`);
  process.exit(1);
}

if (!SUPPORTED.includes(platform)) {
  fail(
    `no prebuilt binary for ${platform} (supported: ${SUPPORTED.join(", ")}).\n` +
      "You can build it from source with: cargo install concurtui"
  );
}

let binary;
try {
  binary = require.resolve(`${pkg}/bin/${exe}`);
} catch {
  fail(
    `the binary for ${platform} is missing (package ${pkg} is not installed).\n` +
      "This happens when optional dependencies are skipped (--no-optional, --omit=optional)\n" +
      "or when node_modules was copied from another platform. Try reinstalling:\n" +
      "  npm i -g concurtui"
  );
}

const child = spawn(binary, process.argv.slice(2), { stdio: "inherit" });

// Passed on rather than acted on, so this process stays until the binary
// has stopped its commands instead of leaving it running on its own.
const forwarded = ["SIGINT", "SIGTERM", "SIGHUP"];
for (const signal of forwarded) {
  process.on(signal, () => child.kill(signal));
}

child.on("error", (error) => fail(`failed to run ${binary}: ${error.message}`));
child.on("exit", (code, signal) => {
  if (signal) {
    // Die the same way the binary did, so the shell sees the signal.
    for (const name of forwarded) process.removeAllListeners(name);
    process.kill(process.pid, signal);
    return;
  }
  process.exit(code ?? 1);
});
