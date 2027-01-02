# Package manager preparation

No project packages have been published or reserved on PyPI, npm or NuGet as part of this release. Use [verified local files](GUIDE.md#install-the-sdk). A matching name on a registry is insufficient evidence of origin.

| Manager | Candidate identity | Platform selection |
| --- | --- | --- |
| pip | `deluredev-agentport` on PyPI, `agentport` in GitHub assets | Four Python 3 wheels. pip chooses the compatible tag. Both use `import agentport` and the `agentport` CLI. |
| npm | `@agentport/connector` | Each offline tarball includes one core. A separate staging step creates a small entry package and four optional platform dependencies. |
| NuGet | `AgentPort.<RID>` | Four package IDs. Reference just the one for the deployed app. The C# namespace stays `AgentPort`. |

## Python migration

The [PyPI project named `agentport`](https://pypi.org/project/agentport/) belongs to another project. Never use an unqualified `pip install agentport` to obtain this SDK. The proposed PyPI distribution is `deluredev-agentport`. Its availability, ownership and publisher are unverified. Keep using the exact [signed GitHub wheels](SIGNING.md) until an approved registry release is announced.

1. Keep the existing application environment intact. Create a fresh virtual environment for the new distribution. Installing the two distributions together would overwrite shared files. Recreate a mixed environment from a reviewed lockfile.
2. Update the distribution pin, artifact hash and any distribution metadata lookup in the new lockfile. Use `1.0.0rc1` as the Python spelling of `1.0.0-rc.1`. No import or CLI rename is needed.
3. Install only the authenticated wheel for the host with `python -m pip install --no-index --no-deps path/to/verified.whl`, using the actual filename. Check `python -m pip check` and `python -m agentport doctor`. Use an isolated profile before [testing the upgrade](COMPATIBILITY.md).
4. To revert, switch back to the original environment. Resolve pending external actions before changing clients. An older client cannot manage sessions written by a newer one.

## Rehearse locally

Use a complete, verified set in `out/packages`, Python 3.13, Node.js 24 and .NET SDK 8. Run from a reviewed checkout.

```sh
node scripts/verify_release.mjs --packages
npm --prefix sdks/typescript ci --ignore-scripts
python sdks/package_release.py --verify-only
python sdks/verify_install.py out/packages
python sdks/stage_npm.py out/packages out/npm-registry --smoke
python sdks/stage_python.py out/packages out/python-registry --smoke
```

For a host-only [local build](LOCAL-BUILD.md) of all SDKs, use `python sdks/stage_python.py out/local out/python-registry --local --smoke`. The output must be new and outside the input directory. The script stages `deluredev_agentport` wheels, rebuilds metadata and `RECORD`, checks the payload and writes new checksums. The smoke check installs the host wheel in a temporary environment and runs both doctor entry points. Staged bytes are unsigned and for local testing only.

The development dependency install can use the network. The consumer checks use local archives and temporary package caches. The npm rehearsal creates five tarballs and checksums in an empty `out/npm-registry` directory. The entry package pins all four optional dependencies to the same version. Each target has its own package name, OS and CPU. Keep optional dependencies enabled. The smoke check installs the entry and host packages together from disk, runs JavaScript and compiled TypeScript, and checks rejection of an unsupported host, a missing platform package and a missing executable.

The original four offline tarballs share the same package name and version. Do not send those four archives to a registry as separate versions. The staged names avoid this collision. The rehearsal does not test registry ownership, automatic remote resolution or publication.

## Before any future registry release

A missing public listing does not prove control. Keep the following items open until the registry operator confirms them for the intended owner.

| Registry | Required evidence before distribution |
| --- | --- |
| [PyPI](https://docs.pypi.org/trusted-publishers/creating-a-project-through-oidc/) | Confirm the owner and pending or existing publisher for `deluredev-agentport`. Bind the approved workflow, repository and protected environment. |
| [npm](https://docs.npmjs.com/trusted-publishers/) | Confirm control of the `@agentport` scope, entry package and four platform packages. Verify publisher settings for every name. |
| [NuGet](https://learn.microsoft.com/en-us/nuget/nuget-org/trusted-publishing) | Confirm package owners and authorized publisher policy for all four RID-specific IDs. |

Get explicit owner approval per registry. Verify namespace ownership, review each archive and license notice, configure protected publisher identities and test actual resolution in an authorized staging environment. Sign and verify the exact final bytes, including any separately staged npm archives. Document trusted registry links only after they exist. No workflow in this repository uploads to a package registry.
