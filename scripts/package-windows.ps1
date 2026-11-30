param(
    [string]$Target = 'x86_64-pc-windows-msvc',
    [string]$Bundles = 'nsis,msi',
    [switch]$NoSign
)

$ErrorActionPreference = 'Stop'
$buildArgs = @('exec', 'tauri', 'build', '--ci', '--target', $Target, '--bundles', $Bundles)
$signConfig = $null

Push-Location (Join-Path $PSScriptRoot '..')
try {
    if ($NoSign) {
        $buildArgs += '--no-sign'
    } else {
        $required = @(
            'AZURE_CLIENT_ID'
            'AZURE_CLIENT_SECRET'
            'AZURE_TENANT_ID'
            'AZURE_ARTIFACT_SIGNING_ENDPOINT'
            'AZURE_ARTIFACT_SIGNING_ACCOUNT'
            'AZURE_ARTIFACT_SIGNING_CERTIFICATE_PROFILE'
        )
        $missing = @($required | Where-Object {
            [string]::IsNullOrWhiteSpace([Environment]::GetEnvironmentVariable($_))
        })
        if ($missing.Count) {
            throw "Missing Azure Artifact Signing configuration: $($missing -join ', ')"
        }

        $signer = Get-Command artifact-signing-cli -CommandType Application
        if (!$env:AZURE_CLI_PATH) {
            $env:AZURE_CLI_PATH = (Get-Command az -CommandType Application).Source
        }
        if (!$env:SIGNTOOL_PATH) {
            $sdk = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits/10/bin'
            $signTool = Get-ChildItem $sdk -Directory |
                Where-Object { $_.Name -as [version] } |
                Sort-Object { [version]$_.Name } -Descending |
                ForEach-Object { Join-Path $_.FullName 'x64/signtool.exe' } |
                Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } |
                Select-Object -First 1
            if (!$signTool) { throw 'Install the Windows SDK or set SIGNTOOL_PATH' }
            $env:SIGNTOOL_PATH = $signTool
        }

        $config = @{
            bundle = @{
                windows = @{
                    signCommand = @{
                        cmd = $signer.Source
                        args = @(
                            '-e', $env:AZURE_ARTIFACT_SIGNING_ENDPOINT
                            '-a', $env:AZURE_ARTIFACT_SIGNING_ACCOUNT
                            '-c', $env:AZURE_ARTIFACT_SIGNING_CERTIFICATE_PROFILE
                            '-d', 'dlazy'
                            '%1'
                        )
                    }
                }
            }
        }
        $signConfig = Join-Path ([IO.Path]::GetTempPath()) "dlazy-sign-$(New-Guid).json"
        $config | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $signConfig -Encoding utf8NoBOM
        $buildArgs += @('--config', $signConfig)
    }

    & pnpm @buildArgs -- --locked
    if ($LASTEXITCODE -ne 0) { throw "Tauri build failed with exit code $LASTEXITCODE" }
} finally {
    if ($signConfig) { Remove-Item -LiteralPath $signConfig -ErrorAction SilentlyContinue }
    Pop-Location
}
