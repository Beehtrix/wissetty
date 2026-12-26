# Use the `[http]` settings for web pages and sign-in

## Objective

Behind a company proxy that replaces certificates, only requests to model providers work today, because only they read the `[http]` settings. The `fetch` tool and the OAuth sign-in build their own client and ignore `root_cert_paths`, the DNS choice, timeouts and TLS versions. After this change all three use the same settings, so one certificate entry is enough.

## Out of Scope

- Amazon Bedrock, the AWS and Google sign-in and MCP servers: their libraries build their own clients.
- New settings, and reading certificates from the operating system.
- Settings per tool or per provider.

## Status

- Done: nothing yet
- Next: task 1
- Open questions: none

## Implementation Plan

- [ ] 1. Add a small TLS server with its own certificate authority to `forge_test_kit`, behind a feature, so that tests can prove that a certificate is really used.
- [ ] 2. Move applying the `[http]` settings from `ForgeHttpInfra::new` into `forge_app::http_client_builder`, which takes the optional settings. Proof: a client reaches the test server only with the certificate configured.
- [ ] 3. Read certificate files correctly: every certificate of a PEM file, or one binary DER file. Today a DER file is silently ignored, and one broken certificate stops the program. Unusable files are skipped with a warning. Proof: tests for PEM, a bundle, DER, a file that is no certificate and a broken certificate.
- [ ] 4. Give `ForgeFetch` the settings from the application configuration. Proof: a fetch from the test server fails without the certificate and succeeds with it.
- [ ] 5. Pass the settings through `ForgeAuthStrategyFactory` to every sign-in client. Redirects stay disabled there. Proof: code exchange, device sign-in and token refresh against the test server, and a redirect that is not followed.
- [ ] 6. Update `docs/configuration.md`, `docs/troubleshooting.md` and the release notes.

## Verification Criteria

- The new tests fail on the old wiring and pass on the new one.
- All workspace tests and lints pass.
- No client in the program is built without the shared function.

## Decisions

- `accept_invalid_certs` also applies to web pages and sign-in. It is off by default, and API keys already go through clients that honour it. The documentation names the sign-in tokens in its warning.
- The settings come only from the application configuration, never from the page or provider.

## Potential Risks and Mitigations

1. **Fetch now has a time limit**
   Mitigation: the default allows 30 seconds to connect and 15 minutes without data, so only stalled requests end.

## Alternative Approaches

1. Reuse the provider's client in all places: sign-in must not follow redirects, and the provider client adds its own headers.
