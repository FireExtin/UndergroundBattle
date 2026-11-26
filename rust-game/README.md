# Rust 规则内核与 Native 服务

`src/catalog.rs` 导出目录及身份，`data/cards.json` 保存卡牌定义。`src/engine.rs` 和各机制模块执行规则，`src/room.rs` 负责房间协议，`src/service.rs` 提供 SQLite 存储与 HTTP 入口。

在仓库根目录运行 `cargo test --locked --workspace -j 12`。用 `npm --prefix web run build` 构建静态客户端，再运行 `cargo run --locked -j 12 -p hegemony-server`。默认端口为 8090。[完整门禁及环境](../README.md)
