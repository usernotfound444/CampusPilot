param([ValidateSet('check','test','build','dev','fmt','clippy')][string]$Action='check')
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
Set-Location $root
$tools="$root\.tools"
$env:CARGO_HOME="$tools\cargo"
if (Test-Path "$tools\toolchain\bin\rustc.exe") { $env:PATH="$tools\toolchain\bin;$env:PATH" }
if (Test-Path "$tools\bin\lld-link.exe") {
  $sdk="$tools\winsdk2"
  $env:PATH="$tools\bin;$env:PATH"
  $env:LIB="$sdk\crt\lib\x86_64;$sdk\sdk\lib\ucrt\x86_64;$sdk\sdk\lib\um\x86_64"
  $env:INCLUDE="$sdk\crt\include;$sdk\sdk\include\ucrt;$sdk\sdk\include\shared;$sdk\sdk\include\um"
  $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER='lld-link.exe'
  $env:CC='clang-cl.exe'; $env:CXX='clang-cl.exe'; $env:AR='lib.exe'; $env:RC='rc.exe'
}
switch ($Action) {
 'check' { cargo check --manifest-path src-tauri/Cargo.toml }
 'test' { cargo test --manifest-path src-tauri/Cargo.toml }
 'fmt' { cargo fmt --manifest-path src-tauri/Cargo.toml }
 'clippy' { cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings }
 'build' { npm run tauri -- build --target x86_64-pc-windows-msvc }
 'dev' { npm run tauri -- dev }
}
exit $LASTEXITCODE
