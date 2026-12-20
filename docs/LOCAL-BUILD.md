# Local source build

Use Python 3.11+ and a current Rust toolchain (rustc and Cargo). From the repository root:

```sh
python scripts/build_local.py --sdk python
python scripts/check_live.py --offline --packages out/local
```

The default SDK is Python. `--sdk node` requires Node 22+ and npm;
`--sdk dotnet` requires .NET SDK 8+; `--sdk all` requires both.
Cargo and package-manager dependencies may need network access. No account is connected.
Only the supported current host is built: Windows x64, macOS arm64, Linux x64 or arm64.
Linux wheel tags follow the release platform policy; build on a compatible glibc host.

Artifacts, LICENSE, third-party notices and SHA256SUMS go to `out/local`.
Move previous artifacts before rebuilding: the builder refuses nonempty output.
Cargo uses a temporary target directory that is removed after the build, unless
CARGO_TARGET_DIR is already configured, in which case that directory is respected.
Remove that external directory yourself when no longer needed. No full release matrix
is built or verified by this command; full release verification remains unchanged.

The live checker defaults to `out/packages`. Pass `--packages DIRECTORY` for local
or downloaded packages. Missing files and digest failures stop before installation.
Each successful check installs its wheel in a new temporary environment, avoiding
changes or downgrades to your existing Python installation. Without `--offline`,
real sign-in and inference still require separate interactive confirmations.
