#!/usr/bin/env bash
# 交叉编译 HarmonyOS NAPI 动态库（arm64-v8a）并复制到 ohos/entry/libs/arm64-v8a。
# 需要 Rust 的 aarch64-unknown-linux-ohos target 与 HarmonyOS 命令行工具（SDK/NDK）。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TARGET="aarch64-unknown-linux-ohos"

if [ -n "${OHOS_SDK_PATH:-}" ]; then
  SDK="$OHOS_SDK_PATH"
elif [ -n "${DEVECO_SDK_HOME:-}" ]; then
  SDK="$DEVECO_SDK_HOME/default/openharmony"
else
  echo "请设置 OHOS_SDK_PATH 或 DEVECO_SDK_HOME" >&2
  exit 1
fi

LLVM_BIN="$SDK/native/llvm/bin"
SYSROOT="$SDK/native/sysroot"

case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*)
    CLANG="$LLVM_BIN/clang.exe"
    LLVM_AR="$LLVM_BIN/llvm-ar.exe"
    ;;
  *)
    CLANG="$LLVM_BIN/clang"
    LLVM_AR="$LLVM_BIN/llvm-ar"
    ;;
esac

export CC_aarch64_unknown_linux_ohos="$CLANG"
export AR_aarch64_unknown_linux_ohos="$LLVM_AR"
export CFLAGS_aarch64_unknown_linux_ohos="--target=aarch64-linux-ohos --sysroot=$SYSROOT -D__MUSL__"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_OHOS_LINKER="$CLANG"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_OHOS_RUSTFLAGS="-C link-arg=--target=aarch64-linux-ohos -C link-arg=--sysroot=$SYSROOT"

cd "$ROOT"
cargo build --release --target "$TARGET" -p baguabazi-ohos "$@"
mkdir -p ohos/entry/libs/arm64-v8a
cp "target/$TARGET/release/libbaguabazi_ohos.so" ohos/entry/libs/arm64-v8a/libbaguabazi_ohos.so
echo "已复制 ohos/entry/libs/arm64-v8a/libbaguabazi_ohos.so"
