# Build an SDK for this computer

Use this route if you have the source tree and no release downloads. Work from the checkout root. To start from scratch, clone `https://github.com/DelureDev/AgentPort.git` and enter the `AgentPort` directory. The first build can fetch dependencies. It never signs in or contacts a model.

## Prerequisites

- Python 3.11+ with `venv` and `pip`, current Rust and Cargo (CI uses 1.100.1), a C compiler and a linker. On Windows the examples can use `py -3.13` in place of `python`. On macOS and Linux you may need `python3`.
- Windows x64 with Visual Studio C++ Build Tools and Windows SDK or a working Rust GNU toolchain. On Apple Silicon install Xcode Command Line Tools. On x64 or ARM64 Linux use glibc 2.35+ with a native build toolchain and `pkg-config`. Durable Linux storage needs an unlocked Secret Service session.
- For `--sdk node` install Node.js 22+ and npm. For `--sdk dotnet` install .NET SDK 8.0.x as specified by [global.json](../global.json). For `--sdk all` install both.

## Choose a build

For the shortest path run the following in a fresh checkout.

```sh
python scripts/build_local.py --sdk python
python scripts/check_live.py --offline --packages out/local
```

The check installs the wheel into a temporary environment. Expect a refused call followed by one approved lookup of 12 pencils. Neither step calls a model.

To exercise all languages in one build use a separate clean checkout or move the previous `out/local` directory first.

```sh
python scripts/build_local.py --sdk all
python sdks/verify_install.py --local --agent out/local
```

The `--agent` checks exercise progress, structured context limits, inspection, cancellation and deletion against each installed SDK without contacting a model. The source candidate uses `1.0.0-rc.1` (Python `1.0.0rc1`). Keep its packages, caches and test profiles separate from stable 0.8.1. The Node build installs the development compiler from the lockfile. The [examples](../examples/README.md) run in temporary consumer projects. Local verification requires all three SDKs. Full release verification checks twelve archives across the four supported platforms.

## Extended checks

For signed-out stress and independent [MCP servers](MCP-TRANSPORT.md), use Node 24+ and all three local packages.

```sh
python sdks/verify_install.py --local --agent --runtime-stress --mcp-interop out/local
```

The standard verifier cancels an MCP request during approval in each SDK. The old approval returns while the host refuses the next request. Only a separate, newly approved call may reach the local server. The verifier checks the server's ordered dispatch log after each client exits.

With `--runtime-stress` this check runs 100 times per SDK. The verifier also starts four temporary Cores, samples memory and handles or file descriptors, sends synthetic image requests and checks profile locking.

The MCP interoperability check downloads locked test dependencies with install scripts disabled, starts local servers and exercises refusal, explicit approval and rediscovery on disposable data. Omit `--mcp-interop` when test dependency downloads are unavailable. For old-client and storage tests follow the [compatibility checklist](COMPATIBILITY.md#reproduce-the-offline-matrix).

## Output and cleanup

`out/local` contains the selected packages, license, third-party notices and `SHA256SUMS`. Install from this directory using the [SDK guide](GUIDE.md#install-the-sdk). A local build has no project release signature. Use it on the build host only. In particular, a local Linux wheel can depend on the host's newer glibc.

The builder refuses a nonempty output directory. It uses a temporary Cargo target directory unless you set `CARGO_TARGET_DIR` to keep a build cache. npm development files remain under `sdks/typescript`. A temporary environment keeps the verification install separate from your application.

You can also run the Rust protocol test without installing an SDK.

```sh
cargo test --manifest-path core/Cargo.toml --locked --release --test mcp_stdio
```

Look for `PASS native MCP stdio handshake, isolated environment, approval and call`.
