// Builds the website into dist/ from home.html, the README, docs/ and the installer.
// It stops with an error when a link points to a page or heading that does not exist.
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, posix } from "node:path";
import { fileURLToPath } from "node:url";
import { Marked } from "marked";

const site = dirname(fileURLToPath(import.meta.url));
const root = dirname(site);
const dist = join(site, "dist");
const origin = "https://wissetty.dev";
const repo = "https://github.com/aigent-ist/wissetty";

const read = (path) => readFileSync(join(root, path), "utf8");
const escape = (text) =>
  text.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);

/** Repository files that have a page of their own on the site */
const pages = {
  "README.md": "/docs/",
  "docs/moving-from-forgecode.md": "/docs/moving-from-forgecode/",
};

/** Returns the lines of the README from one `## ` heading up to another */
function section(markdown, from, to) {
  const start = markdown.indexOf(`\n## ${from}\n`);
  const end = markdown.indexOf(`\n## ${to}\n`);
  if (start < 0 || end < start) throw new Error(`README: no part from "${from}" to "${to}"`);
  return markdown.slice(start, end);
}

/** Same heading ids as on GitHub, so that links work in both places */
function slugger() {
  const used = new Map();
  return (text) => {
    const slug = text.toLowerCase().replace(/[^\p{L}\p{N}\s_-]/gu, "").trim().replace(/\s/g, "-");
    const count = used.get(slug) ?? 0;
    used.set(slug, count + 1);
    return count ? `${slug}-${count}` : slug;
  };
}

/** Renders a Markdown file, whose links are relative to `source` */
function render(markdown, source) {
  const slug = slugger();
  const headings = [];
  const marked = new Marked();
  const tokens = marked.lexer(markdown);
  marked.walkTokens(tokens, (token) => {
    if (token.type === "heading") {
      token.id = slug(token.text.replace(/`/g, ""));
      headings.push(token);
    }
  });
  const ids = new Set(headings.map((h) => h.id));

  marked.walkTokens(tokens, (token) => {
    if (token.type !== "link" || /^[a-z]+:/i.test(token.href)) return;
    const [path, hash = ""] = token.href.split("#");
    if (!path) {
      // Parts of the README that are left out here are still on GitHub
      if (!ids.has(hash)) token.href = `${repo}/blob/main/${source}#${hash}`;
      return;
    }
    const target = posix.normalize(posix.join(posix.dirname(source), path));
    token.href = (pages[target] ?? `${repo}/blob/main/${target}`) + (hash && `#${hash}`);
  });
  marked.use({
    renderer: {
      heading(token) {
        return `<h${token.depth} id="${token.id}">${this.parser.parseInline(token.tokens)}</h${token.depth}>\n`;
      },
    },
  });
  const html = marked
    .parser(tokens)
    .replaceAll("<table>", '<div class="table"><table>')
    .replaceAll("</table>", "</table></div>");
  return { html, headings };
}

function contents(headings) {
  let html = "";
  let open = false;
  for (const { depth, id, text } of headings) {
    const link = `<a href="#${id}">${escape(text.replace(/`/g, ""))}</a>`;
    if (depth === 2) {
      html += `${open ? "</ul></li>" : ""}<li>${link}<ul>`;
      open = true;
    } else if (depth === 3 && open) {
      html += `<li>${link}</li>`;
    }
  }
  html = `<ul>${html}${open ? "</ul></li>" : ""}</ul>`.replaceAll("<ul></ul>", "");
  return `<nav class="toc" aria-label="On this page">${html}</nav>`;
}

function page(path, title, description, body) {
  const html = `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${escape(title)}</title>
<meta name="description" content="${escape(description)}">
${path === "/404.html" ? "" : `<link rel="canonical" href="${origin}${path}">\n`}<link rel="icon" href="/icon.svg" type="image/svg+xml">
<link rel="stylesheet" href="/style.css">
</head>
<body>
<header class="top"><a class="name" href="/"><picture><source media="(prefers-color-scheme: dark)" srcset="/logo-dark.svg"><img src="/logo.svg" width="180" height="36" alt="Wissetty"></picture></a><a href="/#install">Install</a><a href="/docs/">Guide</a><a href="/docs/moving-from-forgecode/">From ForgeCode</a><a href="${repo}">GitHub</a></header>
${body}
<footer class="foot">Wissetty is open source under the <a href="${repo}/blob/main/LICENSE">Apache License 2.0</a>. It is based on ForgeCode, original work Copyright 2025 Tailcall. The original authors do not endorse or support Wissetty.</footer>
</body>
</html>
`;
  const file = join(dist, path.endsWith("/") ? `${path}index.html` : path);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, html);
  return { path, html };
}

function documentPage(path, title, description, { html, headings }) {
  const heading = html.startsWith("<h1") ? "" : `<h1>${escape(title)}</h1>`;
  return page(
    path,
    `${title} | Wissetty`,
    description,
    `<div class="page with-toc">${contents(headings)}<main class="doc">${heading}${html}</main></div>`,
  );
}

/** Every link to this site must lead to a file and, with a `#`, to an id in it */
function checkLinks(built, files) {
  const ids = new Map(
    built.map(({ path, html }) => [path, new Set([...html.matchAll(/ id="([^"]+)"/g)].map((m) => m[1]))]),
  );
  for (const { path, html } of built) {
    for (const [, href] of html.matchAll(/ href="([^"]*)"/g)) {
      const url = new URL(href, origin + path);
      if (url.origin !== origin) continue;
      const hash = decodeURIComponent(url.hash.slice(1));
      const known = ids.has(url.pathname) || files.includes(url.pathname);
      if (!known || (hash && !ids.get(url.pathname)?.has(hash))) {
        throw new Error(`${path}: broken link ${href}`);
      }
    }
  }
}

rmSync(dist, { recursive: true, force: true });
cpSync(join(site, "static"), dist, { recursive: true });
for (const logo of ["logo.svg", "logo-dark.svg"]) cpSync(join(root, "docs/images", logo), join(dist, logo));
cpSync(join(root, "scripts/install.sh"), join(dist, "install.sh"));

const built = [
  page(
    "/",
    "Wissetty: an AI assistant for the terminal",
    "An open source AI assistant for developers, DevOps, SysOps, SRE and everyone else who works in the terminal.",
    `<main class="page">${readFileSync(join(site, "home.html"), "utf8")}</main>`,
  ),
  documentPage(
    "/docs/",
    "Guide",
    "How to use and configure Wissetty: modes, ZSH commands, agents, skills, providers and MCP servers.",
    render(section(read("README.md"), "How Wissetty Works: Three Modes", "Documentation"), "README.md"),
  ),
  documentPage(
    "/docs/moving-from-forgecode/",
    "Moving from ForgeCode",
    "Move an existing ForgeCode setup to Wissetty step by step.",
    render(read("docs/moving-from-forgecode.md"), "docs/moving-from-forgecode.md"),
  ),
  page(
    "/404.html",
    "Page not found | Wissetty",
    "This page does not exist.",
    '<main class="page doc"><h1>Page not found</h1><p>Go to the <a href="/">start page</a> or the <a href="/docs/">guide</a>.</p></main>',
  ),
];
checkLinks(built, ["/install.sh", "/style.css", "/icon.svg"]);
console.log(`Built ${built.length} pages in ${dist}`);
