# Audited notice source supplements

These files supply notice sources omitted from six published crate archives.
This audit checks provenance and byte integrity; it is not a legal opinion.
`index.json` records every crate name/version, exact repository URL, manifest
license expression, `.cargo_vcs_info.json` revision/path, source URL and SHA-256
of the unmodified downloaded bytes. Identical source files are shared.

The generator only applies a record when the archive has no license/COPYING text.
It checks the archive's VCS revision/path, package version, repository and license
expression, verifies every local file hash and validates pinned source URLs.
New versions, unlisted crates and changed provenance are not covered implicitly.
Invalid supplements or otherwise missing texts keep generation at nonzero exit.
There is no supplement fetch or other non-Cargo network access at release time.

Sources reviewed:

- `uuid-simd` 0.8.0 and `vsimd` 0.8.0: official `Nugine/simd`, revision
  `d74c030d9dc4f3cae02146d1f497ff62726ef09a`, root `LICENSE`. Both archives
  record this revision and their respective `crates/...` paths. The original
  MIT text includes its copyright statement without modification.
- `objc2` 0.6.5: official `madsmtm/objc2`, revision
  `d7d2fa23ceaa5e6096c923b081040e5d81b3b9df`, root `LICENSE.md`.
- `objc2-encode` 4.1.0: same official repository, revision
  `8d214f5477365ffcbcbb7de058c86ed9a518efb7`, root `LICENSE.md`.
- `objc2-app-kit` and `objc2-core-foundation` 0.3.2: same official repository,
  revision `7b1abfd750a2cacaea71d6a56ecfb83cb7de560b`, root `LICENSE.md`.

The three pinned objc2 root declarations have identical bytes. They link to
standard license terms rather than including full terms or a copyright notice.
They also explicitly preserve upstream uncertainty about Apple SDK derived works.
The declaration, links and uncertainty are retained verbatim. No author names,
years, copyright grants, or legal conclusions have been invented.

Standard MIT, Zlib and Apache-2.0 texts are included separately as reference texts
from the official SPDX `license-list-data` repository at revision
`8ef412df51e71cd92dafdf837676973375627222`. They are labeled
`standard-reference`, not upstream notices or upstream copyright statements.
All alternatives declared for the affected crates are retained; none is selected.
The MIT standard's template copyright statement is a reference template, not an
assertion about objc2's holders. Provenance/hash matches and zero uncovered source
items do not establish compliance or resolve the upstream Apple SDK uncertainty.

For exact pinned raw URLs and SHA-256 values, see `index.json`. Supplement updates
require reviewing the new crate's archived VCS identity and the official source at
that exact revision, preserving bytes, updating hashes and running the notice tests.
