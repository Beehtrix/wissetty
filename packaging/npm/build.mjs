// Creates the npm packages from the files of a GitHub release.
//
// Usage: node build.mjs <tag> <directory with the release files> <output directory>
//
// npm blocks install scripts by default, so nothing is downloaded during the
// installation. Every system has its own package with the binary, and
// @wissetty/cli lists them as optional dependencies: npm installs only the one
// that matches.

import { createHash } from "node:crypto";
import { chmodSync, cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "../..");

// <process.platform>-<process.arch>: release file. The Linux binaries are
// statically linked, so they work with every libc.
const binaries = {
  "linux-x64": "wissetty-x86_64-unknown-linux-musl",
  "linux-arm64": "wissetty-aarch64-unknown-linux-musl",
  "darwin-x64": "wissetty-x86_64-apple-darwin",
  "darwin-arm64": "wissetty-aarch64-apple-darwin",
  "win32-x64": "wissetty-x86_64-pc-windows-msvc.exe",
  "win32-arm64": "wissetty-aarch64-pc-windows-msvc.exe",
  "android-arm64": "wissetty-aarch64-linux-android",
};

function fail(message) {
  console.error(`error: ${message}`);
  process.exit(1);
}

const [tag, files, out] = process.argv.slice(2);
if (!out) fail("usage: node build.mjs <tag> <release files> <output directory>");
if (!/^v\d+\.\d+\.\d+$/.test(tag)) fail(`the tag must look like v1.0.0, not ${tag}`);
if (existsSync(out)) fail(`${out} already exists`);
const version = tag.slice(1);

function checkedBinary(file) {
  const content = readFileSync(join(files, file));
  const expected = readFileSync(join(files, `${file}.sha256`), "utf8").split(" ")[0];
  const actual = createHash("sha256").update(content).digest("hex");
  if (actual !== expected) fail(`the SHA-256 sum of ${file} does not match`);
  return content;
}

function writePackage(dir, fields) {
  const manifest = {
    ...fields,
    version,
    license: "Apache-2.0",
    homepage: "https://github.com/aigent-ist/wissetty#readme",
    // npm compares this with the repository that publishes the package
    repository: { type: "git", url: "git+https://github.com/aigent-ist/wissetty.git" },
    publishConfig: { access: "public" },
  };
  writeFileSync(join(dir, "package.json"), `${JSON.stringify(manifest, null, 2)}\n`);
  for (const file of ["LICENSE", "NOTICE"]) cpSync(join(root, file), join(dir, file));
}

// All sums are checked before the first package is written
const contents = Object.entries(binaries).map(([system, file]) => [system, checkedBinary(file)]);

const optionalDependencies = {};
for (const [system, content] of contents) {
  const [os, cpu] = system.split("-");
  const name = `@wissetty/cli-${system}`;
  const dir = join(out, `cli-${system}`);
  const binary = os === "win32" ? "wissetty.exe" : "wissetty";
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, binary), content);
  chmodSync(join(dir, binary), 0o755);
  writeFileSync(
    join(dir, "README.md"),
    `# ${name}\n\nThe ${system} binary of [Wissetty](https://github.com/aigent-ist/wissetty). Install \`@wissetty/cli\` instead of this package.\n`,
  );
  writePackage(dir, { name, description: `The ${system} binary of Wissetty`, os: [os], cpu: [cpu], files: [binary, "NOTICE"] });
  optionalDependencies[name] = version;
}

const cli = join(out, "cli");
cpSync(join(here, "cli"), cli, { recursive: true });
writePackage(cli, {
  name: "@wissetty/cli",
  description: "An AI assistant for everyone who works in the terminal",
  keywords: ["ai", "assistant", "cli", "terminal", "zsh", "devops"],
  bin: { wissetty: "bin/wissetty.js" },
  files: ["bin", "NOTICE"],
  engines: { node: ">=18" },
  optionalDependencies,
});
console.log(`Created ${contents.length + 1} packages for ${version} in ${out}`);
