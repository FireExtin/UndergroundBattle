# Sites Worker 与 D1

Worker 调用当前 Rust WASM。HTTP 鉴权、请求与回执、D1 原子写入和内核路由分别在 `src/http.mjs`、`src/service.mjs`、`src/store.mjs`、`src/kernel-router.mjs`。

从产品仓库根目录执行本地构建与预览。

```sh
bash rust-game-wasm/build.sh
npm --prefix sites run build
npm --prefix sites run db:local
npm --prefix sites run dev -- --ip 127.0.0.1
```

构建运行 Wrangler dry-run，产物在 `sites/dist/client` 和 `sites/dist/server`。本地服务端口为 8102。完整 Worker 测试由根目录的 `scripts/check.sh` 生成 Native 输入和固定时钟测试入口后执行。

正式发布使用已登记的 Sites 项目和官方发布流程，需要单独授权。部署版本见[当前状态](../docs/STATUS.md)。

已有[现场生成的 Native 输入](../rust-game-wasm/README.md)并完成 Sites 构建时，可从产品仓库根目录单跑 Worker 测试。

```sh
worker_run="$(mktemp -d "$UNDERGROUNDBATTLE_BUILD_ROOT/worker.XXXXXX")"
node tools/build-current-clock-worker.mjs "$worker_run/clock"
node tools/build-next20-public-test-worker.mjs "$worker_run/seed"
export CURRENT_CLOCK_WORKER="$worker_run/clock/worker.js"
export NEXT20_PUBLIC_WORKER="$worker_run/seed/worker.js"
(cd sites && node --test --test-concurrency=4 test/*.test.mjs)
```
