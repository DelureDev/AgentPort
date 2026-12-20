# Legacy regression fixture

The v0.1 directory preserves the previous TypeScript-only package, its original package documentation and its offline regression suite. It is isolated from the Rust runtime and the SDKs. Applications integrating 0.2 should use the [current guide](../GUIDE.md). The release workflow never copies these files into a 0.2 artifact.
