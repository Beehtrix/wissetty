# Website

The source of `wissetty.dev`: the start page, the guide (from the main README), the pages in `docs/` that `build.mjs` lists, and `scripts/install.sh`.

```bash
npm ci
npm run dev     # build and serve it locally
npm run build   # only build it into dist/
```

There is no script in the pages and nothing is loaded from other sites. The build fails when a link inside the site is broken.

## Publishing

Cloudflare Workers Builds publishes every change on `main`. Its settings are in the Cloudflare dashboard:

| Setting | Value |
| --- | --- |
| Worker name | `wissetty-site` |
| Production branch | `main` |
| Builds for other branches | off |
| Root directory | `site` |
| Build command | `npm run build` |
| Deploy command | `npm run deploy` |
| Build watch paths | `site/*`, `docs/*`, `README.md`, `scripts/install.sh` |

The domain is set in `wrangler.jsonc`, so its DNS has to be at Cloudflare before the first deployment.
