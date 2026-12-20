# Package manager preparation

**Private preview.** No project packages have been published or reserved on PyPI, npm or NuGet as part of this release. Use [verified local files](GUIDE.md#install-the-sdk). A matching name on a registry is insufficient evidence of origin.

| Manager | Candidate identity | Platform selection |
| --- | --- | --- |
| pip | `agentport` | Four Python 3 wheels. pip chooses the compatible tag. |
| npm | `@agentport/connector` | Each offline tarball includes one core. A separate staging step creates a small entry package and four optional platform dependencies. |
| NuGet | `AgentPort.<RID>` | Four package IDs. Reference just the one for the deployed app. The C# namespace stays `AgentPort`. |

## Rehearse locally

Use a complete, verified set in `out/packages`, Python 3.13, Node.js 24 and .NET SDK 8. Run from a reviewed checkout.

```sh
node scripts/verify_release.mjs --packages
npm --prefix sdks/typescript ci --ignore-scripts
python sdks/package_release.py --verify-only
python sdks/verify_install.py out/packages
python sdks/stage_npm.py out/packages out/npm-registry --smoke
```

The development dependency install can use the network. The consumer checks use local archives and temporary package caches. The npm rehearsal creates five tarballs and checksums in an empty `out/npm-registry` directory. The entry package pins all four optional dependencies to the same version. Each target has its own package name, OS and CPU. Keep optional dependencies enabled. The smoke check installs the entry and host packages together from disk, runs JavaScript and compiled TypeScript, and checks rejection of an unsupported host, a missing platform package and a missing executable.

The original four offline tarballs share the same package name and version. Do not send those four archives to a registry as separate versions. The staged names avoid this collision. The rehearsal does not test registry ownership, automatic remote resolution or publication.

## Before any future registry release

Get explicit owner approval per registry. Verify namespace ownership, review each archive and license notice, configure protected publisher identities and test actual resolution in an authorized staging environment. Sign and verify the exact final bytes, including any separately staged npm archives. Document trusted registry links only after they exist. No workflow in this repository uploads to a package registry.
