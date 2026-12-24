# Security Policy

## Supported versions

| Version | Supported |
|---|---|
| default branch (`main`) | yes |
| latest 0.x minor, once released | yes |
| anything else | no |

Security fixes ship in a patch release of the latest minor version.

## Reporting a vulnerability

Please report privately, not in a public issue: open a private security advisory at
<https://github.com/Avarok-Cybersecurity/leafmark/security/advisories/new>.

Include the leafmark version or commit, the binding (Rust, Python or WebAssembly) and its
version, and the PDF that shows the problem (or a way to generate it). Expect an acknowledgement
within a few days. Fixes are developed privately and disclosed with the patched release,
crediting the reporter unless you prefer otherwise.

## Threat model

leafmark parses untrusted PDFs. Every input byte is attacker-controlled. leafmark's own crates
contain no `unsafe` code (`#![forbid(unsafe_code)]`, checked in CI), and every parser is fuzzed.

**In scope:**

- memory unsafety of any kind, including in a dependency we rely on;
- a panic, abort or stack overflow on any input (a malformed document must return an error; a
  malformed object inside a page is skipped and reported as a warning);
- unbounded memory or time: recursion through form XObjects, outlines and page trees is bounded,
  and decompression is bounded relative to the document;
- output that differs between sequential and parallel extraction of the same document;
- decryption accepting a wrong password.

**Out of scope:**

- Output differences from pymupdf4llm or PyMuPDF that are documented in `docs/COMPAT.md`.
- Denial of service by documents that are simply very large.
