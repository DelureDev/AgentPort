#Requires -Version 7.4
# Windows owner operation. Nothing here publishes, changes trust stores or exports a private key.
[CmdletBinding(DefaultParameterSetName='Sign')]
param(
    [Parameter(Mandatory, ParameterSetName='Initialize')][switch]$InitializeKey,
    [Parameter(Mandatory, ParameterSetName='Sign')][ValidatePattern('^[0-9a-f]{40}$')][string]$SourceCommit
)
$ErrorActionPreference = 'Stop'
if (-not $IsWindows) { throw 'Signing requires the Windows owner profile' }
$root = Split-Path -Parent $PSScriptRoot
$public = Join-Path $root 'keys/agentport-v1.pub'
$proofs = Join-Path $root 'out/proofs'
$keyName = 'AgentPort.Release.v1'
$provider = [Security.Cryptography.CngProvider]::MicrosoftSoftwareKeyStorageProvider
if ($InitializeKey) {
    if ((Test-Path -LiteralPath $public) -or [Security.Cryptography.CngKey]::Exists($keyName, $provider)) {
        throw 'Release identity already exists. Never silently replace the key.'
    }
    $options = [Security.Cryptography.CngKeyCreationParameters]::new()
    $options.Provider = $provider
    $options.ExportPolicy = [Security.Cryptography.CngExportPolicies]::None
    $options.KeyUsage = [Security.Cryptography.CngKeyUsages]::Signing
    $key = [Security.Cryptography.CngKey]::Create([Security.Cryptography.CngAlgorithm]::ECDsaP256, $keyName, $options)
} else {
    $key = [Security.Cryptography.CngKey]::Open($keyName, $provider)
}
try {
    if ($key.IsMachineKey -or $key.ExportPolicy -ne 0 -or $key.KeyUsage -ne [Security.Cryptography.CngKeyUsages]::Signing) {
        throw 'Expected a non-exportable, user-scoped signing key'
    }
    $signer = [Security.Cryptography.ECDsaCng]::new($key)
    try {
        $pem = $signer.ExportSubjectPublicKeyInfoPem()
        if ($InitializeKey) {
            [IO.Directory]::CreateDirectory((Split-Path -Parent $public)) | Out-Null
            $stream = [IO.File]::Open($public, 'CreateNew', 'Write')
            try { $stream.Write([Text.Encoding]::ASCII.GetBytes($pem + [char]10)) } finally { $stream.Dispose() }
            Write-Output 'Created the project public key. Review and commit it before signing.'
            return
        }
        if ([IO.File]::ReadAllText($public).ReplaceLineEndings().Trim() -cne $pem.ReplaceLineEndings().Trim()) {
            throw 'Signing identity does not match the repository public key'
        }
        if ((Test-Path -LiteralPath $proofs) -and (Get-ChildItem -LiteralPath $proofs -Force)) {
            throw 'Choose a clean out/proofs directory before signing'
        }
        py -3.13 (Join-Path $PSScriptRoot 'release_manifest.py') $SourceCommit
        if ($LASTEXITCODE) { throw 'Manifest verification failed' }
        $bytes = [IO.File]::ReadAllBytes((Join-Path $proofs 'agentport-release.json'))
        $sig = $signer.SignData($bytes, [Security.Cryptography.HashAlgorithmName]::SHA256,
                               [Security.Cryptography.DSASignatureFormat]::Rfc3279DerSequence)
        $stream = [IO.File]::Open((Join-Path $proofs 'agentport-release.sig'), 'CreateNew', 'Write')
        try { $stream.Write($sig) } finally { $stream.Dispose() }
        node (Join-Path $PSScriptRoot 'verify_release.mjs')
        if ($LASTEXITCODE) { throw 'Independent signature or file verification failed' }
    } finally { $signer.Dispose() }
} finally { $key.Dispose() }
