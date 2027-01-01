# Offline SDK/Core compatibility QA

From a trusted checkout, with Python 3.11+, Node 22+ and .NET SDK 8 installed:

```powershell
python scripts/check_compat.py PATH_TO_SIGNED_0.8.1_ROOT --sdk PATH_TO_TRUSTED_LOCAL_CANDIDATES
```

This owner QA command never downloads or signs in. It accepts a signed legacy root containing `proofs/` and `packages/`, authenticates the manifest with the project's trusted key through `verify_release.mjs` (`authenticate(..., '0.8.1')`), checks the frozen 0.8.1 source and manifest pins in [authenticate.mjs](authenticate.mjs) and verifies required package hashes before executing content. The candidate must be a complete host build accepted by `package_release.verify_local`; candidate names/version come from that module. Local candidates are trusted QA inputs, not signed public releases.

For temporary downloads of the three signed 0.8.1 host packages and their proofs, run `python scripts/check_previous.py` with a trusted host build in `out/local`. This separate command contacts GitHub, then delegates to the same offline verifier. No registry or ChatGPT access is needed.

The script snapshots the needed legacy archives, checks their hashes again, and verifies a private copy of the complete candidate set before running probes. Extraction selects fixed regular members only, rejects duplicates/links and never uses archive-provided output paths. The very first subprocess (manifest authentication) and every consumer use an allowlisted environment with temporary home/cache paths; inherited Node/Python/.NET loader settings and provider/cloud credentials are excluded. Each runtime is checked for identical bytes across its wheel, npm and NuGet archives. Temporary installations, caches and synthetic profile paths are removed on exit; inputs are never modified.

Both Python/JavaScript SDK directions check signed-out state, the protected model-catalog barrier and ordinary team context-budget preflight/inspection. Candidate SDKs with the legacy Core must reject activity checks, Vision, search and sessions locally. C# compiles an old consumer, executes it before and after assembly replacement with both Cores, then compiles a candidate consumer that exercises team preflight and new feature guards against the legacy Core. All model prompts are stopped by an explicit context budget of one byte before generation; no account or model calls are permitted.

Only safe stage names, versions and hashes are printed. Consumer output and raw subprocess diagnostics are suppressed on failure. A nonzero exit is a failed check, never a successful compatibility verdict. Platform selection supports the project's four host RIDs. A Windows pass does not establish a macOS/Linux result; run the same command with matching signed fixtures and local candidates there. This synthetic check establishes local compatibility/guards, not model availability or live account behavior.

Focused tests: `python -m unittest discover -s sdks/tests -p test_compat.py`.
