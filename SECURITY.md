# Security Policy

## Reporting a vulnerability

Do not open a public issue. Use **Security > Report a vulnerability** in the [GitHub repository](https://github.com/aigent-ist/wissetty/security). If you cannot use GitHub, write to [hq@wissetty.dev](mailto:hq@wissetty.dev).

Include the affected version or commit, the steps to reproduce and the impact. Remove API keys and private code from logs before you send them.

## Supported versions

Fixes go to the latest release and to `main`.

## Scope

These are treated as vulnerabilities, not as ordinary bugs:

- source code, prompts or credentials sent anywhere other than the configured provider;
- any telemetry or background network call that the user did not start;
- commands or file access outside the limits the user set.

Vulnerabilities that also affect ForgeCode should be reported to its maintainers as well.
