# CodeGraph `<tag>` for Windows x64

Windows x64 server build for the `x86_64-pc-windows-msvc` target.

- Fork revision: `<full Git commit SHA>`
- Upstream base: `<upstream tag or commit>`
- Windows and toolchain tested: `<Windows version and rustc version>`

## Changes

- `<User-visible fix or improvement>`
- `<Indexing or compatibility change, including any need to reindex>`

## Downloads

| Asset | Purpose |
| --- | --- |
| `codegraph-server-win32-x64.exe` | CodeGraph MCP and LSP server |
| `onnxruntime.dll` | Matching Windows runtime for embeddings |
| `codegraph-server-win32-x64.exe.sha256` | Server checksum |
| `onnxruntime.dll.sha256` | Runtime checksum |

Keep the executable and DLL in the same directory. Run `Get-FileHash -Algorithm SHA256` on each file and compare the result with its published checksum.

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

1. Build from a clean Windows x64 checkout of the release commit.
   cargo build --release --locked -p codegraph-server --target x86_64-pc-windows-msvc
2. Copy target/x86_64-pc-windows-msvc/release/codegraph-server.exe to the staging directory
   under the name codegraph-server-win32-x64.exe. Stage the matching onnxruntime.dll beside it.
3. From the staging directory, create the checksum files in PowerShell:
   foreach ($asset in @('codegraph-server-win32-x64.exe', 'onnxruntime.dll')) {
       $sha256 = (Get-FileHash -LiteralPath $asset -Algorithm SHA256).Hash.ToLowerInvariant()
       "$sha256  $asset" | Set-Content -LiteralPath "$asset.sha256" -Encoding ascii
   }
4. Run the staged server with --info. Verify MCP startup and run the declared smoke checks.
   scripts/verify-dart-callgraph.ps1 can build and run the Dart and Java workspace checks.
5. Attach the executable, DLL, and both checksums to the fork release for that commit.
-->
