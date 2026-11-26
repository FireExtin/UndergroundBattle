# WASM 接口与对照

在仓库根目录运行 `bash rust-game-wasm/build.sh`，当前绑定和模块写入 `rust-game-wasm/pkg`。接口导出 catalog、创建与加入房间、命令、计时、报价和席位投影。宿主把房间状态作为原始字符串保存。

`bash rust-game-wasm/verify.sh` 构建 WASM，用 Native 当场生成输入，比对命令结果、完整状态、逐席位视图以及 XQ24 恢复边界。`scripts/check.sh` 同时运行 Web 和 Worker 回归。[本地门禁](../README.md)
