#!/usr/bin/env bash
# 一键生成鸿蒙可安装包：交叉编译 NAPI 库 -> 构建 HAP -> 用 AGC 调试签名材料签名。
# 产物：dist/baguabazi-ohos-arm64-signed.hap
# 可用环境变量覆盖签名材料：OHOS_KEYSTORE / OHOS_KEY_ALIAS / OHOS_KEY_PWD / OHOS_STORE_PWD /
#   OHOS_CERT_CHAIN / OHOS_PROFILE / OHOS_HAP_OUT
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

if [ -n "${OHOS_SDK_PATH:-}" ]; then
  SDK="$OHOS_SDK_PATH"
elif [ -n "${DEVECO_SDK_HOME:-}" ]; then
  SDK="$DEVECO_SDK_HOME/default/openharmony"
else
  echo "请设置 OHOS_SDK_PATH 或 DEVECO_SDK_HOME" >&2
  exit 1
fi

KEYSTORE="${OHOS_KEYSTORE:-ohos/signing/app-keypair.p12}"
KEY_ALIAS="${OHOS_KEY_ALIAS:-baguabazi}"
KEY_PWD="${OHOS_KEY_PWD:-123456}"
STORE_PWD="${OHOS_STORE_PWD:-123456}"
CERT_CHAIN="${OHOS_CERT_CHAIN:-ohos/signing/agc-app-cert-chain.cer}"
PROFILE="${OHOS_PROFILE:-ohos/signing/baguabaziDebug.p7b}"
OUT_HAP="${OHOS_HAP_OUT:-dist/baguabazi-ohos-arm64-signed.hap}"
UNSIGNED_HAP="${OHOS_UNSIGNED_HAP:-ohos/entry/build/default/outputs/default/entry-default-unsigned.hap}"
SIGN_TOOL="${OHOS_SIGN_TOOL:-$SDK/toolchains/lib/hap-sign-tool.jar}"

for f in "$KEYSTORE" "$CERT_CHAIN" "$PROFILE" "$SIGN_TOOL"; do
  if [ ! -f "$f" ]; then
    echo "缺少文件：$f" >&2
    exit 1
  fi
done

echo "==> 1/3 交叉编译 NAPI 库"
bash scripts/build-ohos.sh

echo "==> 2/3 构建 HAP"
(
  cd ohos
  case "$(uname -s)" in
    MINGW*|MSYS*|CYGWIN*)
      cmd //c "ohpm install"
      cmd //c "hvigorw assembleHap --no-daemon"
      ;;
    *)
      ohpm install
      hvigorw assembleHap --no-daemon
      ;;
  esac
)

if [ ! -f "$UNSIGNED_HAP" ]; then
  echo "未找到 HAP 产物：$UNSIGNED_HAP" >&2
  exit 1
fi

echo "==> 3/3 签名 HAP"
mkdir -p "$(dirname "$OUT_HAP")"
java -jar "$SIGN_TOOL" sign-app \
  -mode localSign \
  -keyAlias "$KEY_ALIAS" -keyPwd "$KEY_PWD" \
  -appCertFile "$CERT_CHAIN" \
  -profileFile "$PROFILE" \
  -inFile "$UNSIGNED_HAP" \
  -signAlg SHA256withECDSA \
  -keystoreFile "$KEYSTORE" -keystorePwd "$STORE_PWD" \
  -outFile "$OUT_HAP" \
  -compatibleVersion 26 -signCode 1

echo "已生成安装包：$OUT_HAP"
echo "安装：hdc install -r $OUT_HAP"
