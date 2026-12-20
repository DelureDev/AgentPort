# Contributing to AgentPort

Contributions are accepted under the [MIT license](LICENSE). Coordinate API changes with the maintainer. The scope is a reusable local connector, with an optional Electron adapter.

Use Node.js 24.15+ within the 24.x line and npm 11. Run `npm ci --ignore-scripts` and `npm run verify`. For Electron changes, also run `npm --prefix tests/electron ci` and `npm run test:electron` on Windows. See [verification](VERIFICATION.md).

- Keep the core independent of Electron, desktop interfaces and host-specific tools.
- Add a failing regression test for behavior changes. Use synthetic fixtures, loopback networking and disposable directories. Automated tests must never use live grants, paid requests or user files. The [manual release check](RELEASE.md#owner-operated-check-on-windows) is reserved for the owner.
- Keep secrets out of logs, fixtures, commits and issue reports. Follow [SECURITY.md](SECURITY.md) for private reports.
- Document changes to the public API, transmitted data, storage and supported versions. Run Prettier on edited TypeScript and JavaScript.
- Explain the observable change, the checks you ran and anything still unverified in your pull request.
