# Verify an AgentPort release

[Download the 0.8.1 SDKs](https://github.com/DelureDev/AgentPort/releases/tag/v0.8.1) or [build locally](LOCAL-BUILD.md). GitHub source snapshots and automatic Actions artifacts are outside this signature.

A project signature covers one release manifest. It binds the version and package source commit to SHA-256 digests of all twelve SDK archives, `THIRD_PARTY_NOTICES.md`, `SHA256SUMS` and four native executables. Use a reviewed checkout for the release you expect. Never use a verification script or key supplied only by the download you are checking.

## Download and verify in one step

Start from a trusted checkout of the [current source](https://github.com/DelureDev/AgentPort) and check the key fingerprint below independently. The [helper](../scripts/get_sdk.mjs) pins the signed 0.8.1 SDKs. With Node.js 22+, choose `python`, `node` or `dotnet`. For example, the following command fetches the Python wheel for this computer.

```sh
node scripts/get_sdk.mjs python
```

The helper pins the release manifest digest and approved source revision, verifies the signature and checks both the archive and `SHA256SUMS`. It reuses matching local files. It never asks for credentials or runs the installer. If any file fails verification, stop and investigate in a clean checkout. For Python, [the pip alternative](../examples/requirements.txt) checks a pinned package hash but does not independently check the signature.

## Verify before installing

For manual verification, use a trusted checkout of the exact **release tag**. The verifier expects the version in that checkout. Run the 0.8.1 commands below from [`v0.8.1`](https://github.com/DelureDev/AgentPort/tree/v0.8.1). On a source branch with a newer version use [the pinned helper](#download-and-verify-in-one-step) for stable downloads. For a published candidate follow the [candidate procedure](RELEASE.md#verify-an-already-published-candidate) to check the tag, signed manifest, inventory and Core digests together.

1. Check the [reviewed public key](../keys/agentport-v1.pub) against a trusted copy or a fingerprint received independently. For v1 the SHA-256 of the DER SubjectPublicKeyInfo is `f5afb92f9455c325ef42c2618d002121d3f5d0bc04cf9ac0d67791a8e72bd443`. A fingerprint from the same untrusted source provides no additional assurance.
2. From the exact version on the [official releases page](https://github.com/DelureDev/AgentPort/releases), put `agentport-release.json` and `agentport-release.sig` in `out/proofs/`. Save your chosen SDK archive and `SHA256SUMS` in `out/packages/`. Keep original filenames and bytes.
3. With Node 22+ run the verifier from the checkout root. This example uses the Windows Python wheel. Substitute the exact filename you downloaded.

```sh
node scripts/verify_release.mjs --file out/packages/agentport-0.8.1-py3-none-win_amd64.whl
node scripts/verify_release.mjs --file out/packages/SHA256SUMS
```

Both commands must print `PASS` with the [approved package source](VERIFICATION.md). Stop on any mismatch. The script does not execute the downloaded files. Node is only needed for this verification route. It is not a Python or C# runtime dependency.

With all fourteen files in `out/packages/`, use `node scripts/verify_release.mjs --packages`. With the four original cores also in `out/cores/<RID>/`, omit the flag to check everything. To check a single extracted executable, run `node scripts/verify_release.mjs --core win-x64 PATH_TO_EXE` with its [RID](GUIDE.md#install-the-sdk).

## Independent verification with OpenSSL

```sh
openssl pkey -pubin -in keys/agentport-v1.pub -outform DER -out out/proofs/key.der
openssl dgst -sha256 out/proofs/key.der
openssl dgst -sha256 -verify keys/agentport-v1.pub -signature out/proofs/agentport-release.sig out/proofs/agentport-release.json
openssl dgst -sha256 out/packages/agentport-0.8.1-py3-none-win_amd64.whl
```

Check the key fingerprint above, require `Verified OK`, check the project, version and source in the authenticated JSON, then compare the last digest to the exact filename under `files`. Check each additional file the same way. The signature uses ECDSA P-256, SHA-256 and DER encoding.

## What this tells you

An approved signer endorsed these bytes and recorded the package source. The signer checks the approved CI runs and downloaded artifacts separately. This does not independently prove how the software was built or whether the app using it is safe. A compromised signer, trusted checkout or local machine can invalidate those assurances.

This is a detached project signature. Windows Authenticode, Apple Developer ID signing and macOS notarization are separate and are absent from this release. Follow your OS and organization policies. [Local builds](LOCAL-BUILD.md) and the [npm staging rehearsal](PACKAGING.md) are outside the signed release.
