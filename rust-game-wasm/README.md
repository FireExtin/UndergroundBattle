# WASM 接口与对照

在仓库根目录运行 `bash rust-game-wasm/build.sh`，当前绑定和模块写入 `rust-game-wasm/pkg`。接口导出 catalog、创建与加入房间、命令、计时、报价和席位投影。宿主把房间状态作为原始字符串保存。

`bash rust-game-wasm/verify.sh` 构建 WASM，用 Native 当场生成输入，比对命令结果、完整状态、逐席位视图以及 XQ24 恢复边界。`scripts/check.sh` 同时运行 Web 和 Worker 回归。[本地门禁](../README.md)

## 单跑场景回归

门禁自动清理临时目录。要保留一份可在多个测试命令之间复用的现场输入，从产品仓库根目录加载工作区工具链，然后执行以下命令。内核或卡池变化后新建目录重新生成。

```sh
export CARGO_TARGET_DIR="$UNDERGROUNDBATTLE_BUILD_ROOT/target"
export NATIVE_FIXTURE_DIR="$(mktemp -d "$UNDERGROUNDBATTLE_BUILD_ROOT/native.XXXXXX")"
python3 scripts/native-inputs.py workspace
bash rust-game-wasm/build.sh
python3 scripts/native-inputs.py selectors
python3 scripts/assemble-inputs.py
npm --prefix web test -- --maxWorkers=4
```

最后的组装步骤也会运行逐卡场景共用的 WASM 命令、报价、四席位和损坏状态对照。通用对照的完整场景集可运行 `bash rust-game-wasm/verify.sh --full`。
