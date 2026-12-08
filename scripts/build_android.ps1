param(
    [string]$NdkHome = $env:ANDROID_NDK_HOME,
    [int]$ApiLevel = 24,
    [string[]]$Targets = @("aarch64-linux-android", "armv7-linux-androideabi", "x86_64-linux-android")
)

$ErrorActionPreference = "Stop"
$RootDir = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $RootDir

if (-not $NdkHome) {
    $sdkNdkRoot = Join-Path $env:LOCALAPPDATA "Android\Sdk\ndk"
    if (Test-Path $sdkNdkRoot) {
        $latest = Get-ChildItem $sdkNdkRoot -Directory | Sort-Object Name -Descending | Select-Object -First 1
        if ($latest) { $NdkHome = $latest.FullName }
    }
}

if (-not $NdkHome -or -not (Test-Path $NdkHome)) {
    throw "Android NDK not found. Set -NdkHome or ANDROID_NDK_HOME."
}

$Toolchain = Join-Path $NdkHome "toolchains\llvm\prebuilt\windows-x86_64\bin"
if (-not (Test-Path $Toolchain)) {
    throw "NDK LLVM prebuilt toolchain missing at $Toolchain"
}

$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
$env:RUSTFLAGS = "-C link-arg=-Wl,-z,max-page-size=16384"

$abiMap = @{
    "aarch64-linux-android"   = @{ abi = "arm64-v8a";   clang = "aarch64-linux-android${ApiLevel}-clang.cmd"; linkerVar = "CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER";   ccVar = "CC_aarch64_linux_android" }
    "armv7-linux-androideabi" = @{ abi = "armeabi-v7a"; clang = "armv7a-linux-androideabi${ApiLevel}-clang.cmd"; linkerVar = "CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER"; ccVar = "CC_armv7_linux_androideabi" }
    "x86_64-linux-android"    = @{ abi = "x86_64";      clang = "x86_64-linux-android${ApiLevel}-clang.cmd";   linkerVar = "CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER";    ccVar = "CC_x86_64_linux_android" }
}

$JniOut = Join-Path $RootDir "android\mobilecore-android\src\main\jniLibs"
New-Item -ItemType Directory -Force -Path $JniOut | Out-Null

foreach ($t in $Targets) {
    $cfg = $abiMap[$t]
    if (-not $cfg) { throw "Unsupported target: $t" }
    $clangPath = Join-Path $Toolchain $cfg.clang
    [Environment]::SetEnvironmentVariable($cfg.linkerVar, $clangPath, "Process")
    [Environment]::SetEnvironmentVariable($cfg.ccVar, $clangPath, "Process")

    Write-Host "==> Building $t ($($cfg.abi)) using $clangPath (16KB aligned)"
    cargo build -p mobile_core --release --target $t
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $abiDir = Join-Path $JniOut $cfg.abi
    New-Item -ItemType Directory -Force -Path $abiDir | Out-Null
    Copy-Item "target\$t\release\libmobile_core.so" (Join-Path $abiDir "libmobile_core.so") -Force
}

Write-Host "==> Refreshing Kotlin UniFFI bindings"
$env:RUSTFLAGS = $null
cargo build -p mobile_core --release
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo run -p uniffi_bindgen_cli -- generate --library "target\release\mobile_core.dll" --language kotlin --out-dir "android\mobilecore-android\src\main\kotlin"
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Get-ChildItem -Recurse $JniOut -Filter "*.so" | Select-Object FullName, Length
