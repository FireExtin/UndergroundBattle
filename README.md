# 隐秘世界 · 霸权

《隐秘世界》霸权模式的数字牌桌，支持双人及四人组队。React 客户端只接收当前席位的投影。Rust 内核负责组牌、合法动作、时序、结算与房间恢复，两种宿主共用同一套规则。

| 目录 | 内容 |
| --- | --- |
| `rust-game/` | 规则、卡牌目录、房间协议和 Axum/SQLite 服务 |
| `rust-game-wasm/` | 同一内核的 WASM 接口与 Native 对照 |
| `web/` | Vite/React 客户端。静态产物在 `web/dist` |
| `sites/` | Worker HTTP、D1 存储、迁移与本地部署包构建 |
| `resource/`、`organized_content/` | 原图、规则 PDF 与整理文本 |
| `docs/` | [内核、阵营清单与部署状态](docs/STATUS.md)、[规则与资料来源](docs/README.md) |
| `tools/`、`scripts/` | 来源检查、Native 场景导出及本地门禁 |

## 运行

本工作区已准备 Node 24、Rust 1.90、wasm32、wasm-bindgen 和两个 npm 依赖目录。从产品仓库根目录执行以下命令。

```sh
. ~/Documents/Codex/hidden-world/toolchains/env.sh
export CARGO_TARGET_DIR="$UNDERGROUNDBATTLE_BUILD_ROOT/target"
npm --prefix web run build
cargo run --locked -j 12 -p hegemony-server
```

打开 `http://127.0.0.1:8090`。可用 `HEGEMONY_DB`、`PORT`、`WEB_DIST` 指定数据库、端口及静态目录。开发时另开终端执行 `npm --prefix web run dev`，Vite 将 API 请求转给本地 Native 服务。

## 构建与测试

```sh
scripts/check.sh
```

门禁依次执行 Cargo workspace 测试、生产 WASM 构建、当前 Native/WASM 冒烟与恢复对照、Web 测试、Sites 构建和本地 Worker/D1 测试、卡牌来源和工具测试。首个失败使脚本返回非零。每次运行在 `UNDERGROUNDBATTLE_BUILD_ROOT` 下创建独立目录，Rust 测试现场导出 Native 状态和逐席位视图。门禁结束时清理临时输入。需要反复单跑组件或 Worker 测试时，可以[生成并保留一份当前 Native 输入](rust-game-wasm/README.md)。

单独构建时执行 `bash rust-game-wasm/build.sh`，然后执行 `npm --prefix sites run build`。后者同时生成 Native 可托管的 Web 静态文件和 Sites 的客户端、Worker 包。单跑冒烟使用 `bash rust-game-wasm/verify.sh`，全量通用场景使用 `bash rust-game-wasm/verify.sh --full`。卡图使用随 Git 保存的相对符号链接，检出环境须支持符号链接。原图来源见[卡牌资料](docs/factions/README.md)。

## 持续约定

只交付最新内核。旧桌身份返回 HTTP 410，需要新开牌桌，无旧桌迁移或兼容路由。房间状态原样传递以保留 u64 精度，恢复时核对 schema 与完整性。读取和操作均鉴权，席位分别投影；写入以 CAS 提交，重复请求返回原回执，支付只结算一次。禁止 GitHub CI。构建、验证与发布分开，本地通过后仍须另行授权发布。
