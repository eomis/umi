# Only pinned, read-only CI runs this. Never execute either installer.
$ErrorActionPreference = 'Stop'
$version = $env:TAG.Substring(1)
$exe = "candidate/UMI-$version-windows-x86_64-setup.exe"
if ((Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash -ne $env:EXE_HASH) {
  throw 'Unexpected installer digest'
}
$info = (Get-Item -LiteralPath $exe).VersionInfo
if ($info.ProductName -ne 'UMI' -or $info.ProductVersion -notin @($version, "$version.0")) {
  throw 'Unexpected product or installer version'
}
$signature = Get-AuthenticodeSignature -LiteralPath $exe
if ($env:WINDOWS_CERT) {
  if ($signature.Status -ne 'Valid' -or $signature.SignatureType -ne 'Authenticode' -or
      !$signature.TimeStamperCertificate -or
      $signature.SignerCertificate.GetCertHashString([System.Security.Cryptography.HashAlgorithmName]::SHA256) -ne $env:WINDOWS_CERT) {
    throw 'Expected a trusted, timestamped Authenticode signature from the pinned publisher'
  }
} elseif ($signature.Status -ne 'NotSigned') {
  throw 'Unexpected Windows signature state'
}
node --input-type=module -e "
  import { compareInstaller } from './scripts/release-core.mjs'
  import { readFileSync as read } from 'node:fs'
  compareInstaller(read('desktop/UMI-setup.exe'),read(process.argv[1]),Boolean(process.env.WINDOWS_CERT))
" $exe
if ($LASTEXITCODE -ne 0) { throw 'Installer differs from Desktop' }
