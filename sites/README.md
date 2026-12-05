# Sites Worker 与 D1

Worker 调用当前 Rust WASM。HTTP 鉴权、请求与回执、D1 原子写入分别在 `src/http.mjs`、`src/service.mjs`和 `src/store.mjs`。

从产品仓库根目录执行本地构建与预览。

```sh
bash rust-game-wasm/build.sh
npm --prefix sites run build
npm --prefix sites run db:local
npm --prefix sites run dev -- --ip 127.0.0.1
```

构建运行 Wrangler dry-run，产物在 `sites/dist/client` 和 `sites/dist/server`。本地服务端口为 8102。完整 Worker 测试由根目录的 `scripts/check.sh` 执行。

正式发布使用已登记的 Sites 项目和官方发布流程，需要单独授权。部署版本见[当前状态](../docs/STATUS.md)。
