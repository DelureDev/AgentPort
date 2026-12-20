# Third-party notices

AgentPort source is [MIT licensed](../LICENSE). Each 0.3.1 release package contains a generated `THIRD_PARTY_NOTICES.md`. The same file is available as a separate [release asset](https://github.com/DelureDev/AgentPort/releases).

The [generator](../sdks/notices.py) walks the locked normal dependency union for Windows x64, macOS ARM64, Linux x64 and Linux ARM64. It retains license, attribution and notice files, including vendored libdbus headers. Duplicate texts share one section with all source references. Development-only and build-only edges are excluded. Normal proc-macro dependencies are included conservatively.

Six crate archives omit upstream notices. [Pinned supplements](../sdks/license-supplements/README.md) record their VCS revision, source and digest. The upstream objc2 declaration discusses uncertainty around Apple SDK-derived material. Separately labeled standard license references provide context. Review those terms before redistribution. The inventory is a technical record and offers no legal clearance.

Regenerate the inventory from an unchanged lockfile with the following command.

```sh
python sdks/notices.py --manifest core/Cargo.toml --output out/cores/THIRD_PARTY_NOTICES.md
```

The Python, Node and .NET wrappers use standard runtime libraries. The [historical package](../reference/v0.1/THIRD_PARTY_NOTICES.md) has its own dependency notices.
