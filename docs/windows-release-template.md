# CodeGraph `<tag>` for Windows

Windows server builds for `x86_64-pc-windows-msvc` and `aarch64-pc-windows-msvc`.

To create a draft using existing CI artifacts, run **Draft Windows release** in GitHub Actions with the successful **Windows builds** run ID. The workflow checks the source revision and checksums, then attaches the x64 files and ARM64 ZIP to a prerelease draft.

- Fork revision: `<full Git commit SHA>`
- Upstream base: `<upstream tag or commit>`
- Windows and toolchain tested: `<Windows version and rustc version>`
- ONNX Runtime: `<version used for this build>`

## Changes

- `<User-visible fix or improvement>`
- `<Indexing or compatibility change, including any need to reindex>`

## Downloads

| Asset | Purpose |
| --- | --- |
| `codegraph-server-win32-x64.exe` | CodeGraph MCP and LSP server |
| `codegraph-<version>-windows-arm64.zip` | Native ARM64 executable, matching runtime, checksums and notices |
| `onnxruntime.dll` | x64 runtime for the standalone x64 download |
| `codegraph-server-win32-x64.exe.sha256` | Server checksum |
| `onnxruntime.dll.sha256` | Runtime checksum |
| `LICENSE-CodeGraph.txt`, `NOTICE-CodeGraph.txt`, `LICENSE-onnxruntime.txt`, `ThirdPartyNotices-onnxruntime.txt` | License and attribution notices |

Keep each executable next to the DLL from its own package. Extract the ARM64 archive to a separate directory from the x64 installation. Run `Get-FileHash -Algorithm SHA256` on each file and compare it with the matching checksum.

## Upgrade

Close clients using the old server, put the files from this release in the installation directory, and update the MCP configuration if the executable path changed. Run the new server with `--info` to check the revision, then restart the client. For releases that change the indexer or parsers, run `codegraph_reindex_workspace` with `force: true` in each affected workspace.

## Verification

- `<Parser tests, Windows build result, and MCP startup result>`
- `<Project used to verify indexing, imports, and calls>`
- `<Embedding mode result if included in the verification>`

## Known limitations

- `<Unverified functionality or known limitations relevant to this release>`

<!--
Maintainer notes. Remove this comment when filling out a release.

1. Set the workspace version in Cargo.toml and refresh the matching entries in Cargo.lock.
   Set the ENGINE_VERSION pins in mcp-package/bin/fetch-engine.js and the JetBrains
   CodeGraphServerResolver.kt to that version. Prepare the CHANGELOG.md entry.
   The tag is v followed by the workspace version, for example v0.21.3-win.1.
2. Run Windows builds in GitHub Actions for the release commit, or push the matching tag.
   Download the artifact for each successful architecture. For a local x64 build, use:
   cargo build --release --locked -p codegraph-server --target x86_64-pc-windows-msvc
   ./scripts/package-windows.ps1 -ServerPath ./target/x86_64-pc-windows-msvc/release/codegraph-server.exe -OutputDirectory ./dist/windows-x64
   For a local ARM64 build, substitute aarch64-pc-windows-msvc and pass -Architecture arm64.
3. Run each staged executable with --info and match the revision to the release commit.
   The workflow verifies the DLL loads and graph-only MCP startup and indexing on each runner.
   Record any further verification, including embeddings, from the checks actually run.
4. Attach the x64 files for managed downloads and the ARM64 ZIP for manual installation.
   Keep the ARM64 DLL in its archive so it cannot replace the x64 release asset of the same name.
-->
