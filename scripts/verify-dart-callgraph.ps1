param(
    [string]$FlutterProject,
    [string]$DartWorkspace,
    [string]$JavaWorkspace
)

$ErrorActionPreference = 'Stop'
if ($FlutterProject) {
    $FlutterProject = (Resolve-Path -LiteralPath $FlutterProject).Path
}
if ($DartWorkspace) {
    $DartWorkspace = (Resolve-Path -LiteralPath $DartWorkspace).Path
}
if ($JavaWorkspace) {
    $JavaWorkspace = (Resolve-Path -LiteralPath $JavaWorkspace).Path
}

function Invoke-CodeGraphTool([string[]]$Workspaces, [string]$Name, [hashtable]$ToolArguments) {
    $workspaceArguments = foreach ($workspace in $Workspaces) { '-w'; $workspace }
    $messages = @(
        @{ jsonrpc = '2.0'; id = 1; method = 'initialize'; params = @{
            protocolVersion = '2024-11-05'; capabilities = @{}; clientInfo = @{
                name = 'codegraph-regression-check'; version = '1'
            }
        } }
        @{ jsonrpc = '2.0'; method = 'notifications/initialized' }
        @{ jsonrpc = '2.0'; id = 2; method = 'tools/call'; params = @{
            name = $Name; arguments = $ToolArguments
        } }
    )
    $response = $messages | ForEach-Object { $_ | ConvertTo-Json -Depth 8 -Compress } |
        & '.\target\release\codegraph-server.exe' --mcp --graph-only @workspaceArguments |
        ForEach-Object { $_ | ConvertFrom-Json } | Where-Object { $_.id -eq 2 }
    if ($LASTEXITCODE -ne 0 -or -not $response.result.content -or $response.result.isError) {
        throw "CodeGraph query $Name did not complete."
    }
    $response.result.content[0].text | ConvertFrom-Json
}

function Assert-ImportEdge([string[]]$Workspaces, [string]$From, [string]$To) {
    $graph = Invoke-CodeGraphTool $Workspaces 'codegraph_get_dependency_graph' @{
        uri = ([Uri]$From).AbsoluteUri; direction = 'imports'; depth = 1
    }
    $source = $graph.nodes | Where-Object { $_.path -eq $From }
    $target = $graph.nodes | Where-Object { $_.path -eq $To }
    $edge = $graph.edges | Where-Object { $_.from -eq $source.id -and $_.to -eq $target.id }
    if (-not $edge) {
        throw "Expected an import edge from $From to $To."
    }
    Write-Output "Verified import from $From to $To."
}

Push-Location (Join-Path $PSScriptRoot '..')
try {
    cargo test --release -p codegraph-dart --test integration_tests
    if ($LASTEXITCODE -ne 0) {
        throw "Dart integration tests failed with exit code $LASTEXITCODE."
    }

    cargo build --release -p codegraph-server
    if ($LASTEXITCODE -ne 0) {
        throw "CodeGraph server build failed with exit code $LASTEXITCODE."
    }

    if ($FlutterProject) {
        $library = Join-Path $FlutterProject 'lib'
        $tests = Join-Path $FlutterProject 'test'
        Assert-ImportEdge @($library, $tests) (Join-Path $tests 'widget_test.dart') (Join-Path $library 'main.dart')
    }
    if ($DartWorkspace) {
        Assert-ImportEdge @($DartWorkspace) (Join-Path $DartWorkspace 'd.dart') (Join-Path $DartWorkspace 'c.dart')
        Assert-ImportEdge @($DartWorkspace) (Join-Path $DartWorkspace 'sls/bin/sls.dart') (Join-Path $DartWorkspace 'sls/lib/sls.dart')
    }
    if ($JavaWorkspace) {
        $world = Join-Path $JavaWorkspace 'CellWorld.java'
        $step = Select-String -LiteralPath $world -Pattern '\bvoid step\(' | Select-Object -First 1
        if (-not $step) { throw "Could not find the step declaration in $world." }
        $graph = Invoke-CodeGraphTool @($JavaWorkspace) 'codegraph_get_callees' @{
            uri = ([Uri]$world).AbsoluteUri; line = $step.LineNumber - 1; depth = 2
        }
        if ($graph.symbol_name -ne 'step' -or 'advancePositionsAndRadii' -notin $graph.callees.symbol.name) {
            throw 'Expected the step declaration to reach CellMotion.advancePositionsAndRadii.'
        }
        Write-Output 'Verified Java lookup by declaration line and a cross-file static call.'
    }
} finally {
    Pop-Location
}
