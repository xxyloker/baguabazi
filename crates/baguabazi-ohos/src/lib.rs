//! HarmonyOS Node-API 桥接：向 ArkTS 暴露排盘、批语与 SQLite 存取。
//!
//! 平台无关逻辑在 [`api`] 模块（可在主机上测试）；`napi` 模块仅在 HarmonyOS 目标编译。

#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
mod api;

#[cfg(target_env = "ohos")]
mod napi;
