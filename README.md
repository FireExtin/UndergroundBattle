# 隐秘世界 · 霸权

《隐秘世界》霸权模式的数字牌桌，支持双人、四人组队和只读观战。React 客户端接收当前席位投影或观战公开投影。Rust 内核负责组牌、合法动作、时序、结算与房间恢复，两种宿主共用同一套规则。

| 目录 | 内容 |
| --- | --- |
| `rust-game/` | 规则、卡牌目录、房间协议和 Axum/SQLite 服务 |
| `rust-game-wasm/` | 同一内核的 WASM 接口 |
| `web/` | Vite/React 客户端。静态产物在 `web/dist` |
| `sites/` | Worker HTTP、D1 存储、迁移与本地部署包构建 |
| `resource/`、`organized_content/` | 原图、规则 PDF 与整理文本 |
| `docs/` | [内核、阵营清单与部署状态](docs/STATUS.md)、[规则与资料来源](docs/README.md) |
| `tools/`、`scripts/` | 来源检查、自对弈及本地门禁 |

## 运行

本工作区已准备 Node 24、Rust 1.90、wasm32、wasm-bindgen 和两个 npm 依赖目录。从产品仓库根目录执行以下命令。

```sh
. ~/Documents/Codex/hidden-world/toolchains/env.sh
export CARGO_TARGET_DIR="$UNDERGROUNDBATTLE_BUILD_ROOT/target"
npm --prefix web run build
cargo run --locked -j 12 -p hegemony-server
```

打开 `http://127.0.0.1:8091`。可用 `HEGEMONY_DB`、`PORT`、`WEB_DIST` 指定数据库、端口及静态目录。开发时另开终端执行 `npm --prefix web run dev`，Vite 将 API 请求转给本地 Native 服务。

## 分享牌组

在「卡牌收藏」里复制通过校验的牌组码。接收方先保存手头的编辑，再点「粘贴导入牌组码」。浏览器按当前目录校验，成功后生成独立草稿。UW 文件仍可单独导入。

格式为 `HW1:秘社ID:独立核心ID:卡ID*张数,卡ID*张数,…`。没有秘社或核心时对应位置留空，例如 `HW1:::JC125*50`。牌组码仅在本地编解码，省略草稿名称、说明和存储标识。

大厅共 13 套预组。以下四套各 50 张，构筑思路参考 **UnderWorldPro（UWPro）** 的 `Decks/` BOT 牌表，按本项目卡池重新选牌。

| 预组 | 徽记 | 参考方向 |
| --- | --- | --- |
| 黄白·帷幕圣盾 | JC012 帷幕守望徽记 ×3 | 黄白法术 |
| 绿黑·不死猎团 | JC025 猎手论坛徽记 ×2、XQ39 方碑印记 ×2 | 绿黑速攻 |
| 蓝紫·雾羽夜宴 | JC039 王座会徽记 ×3 | 纯蓝龙之欢宴 |
| 红灰·午夜戒严 | JC053 鸣钟教派徽记 ×3 | 纯红隐修会 |

## 观战与同步

在等待入席页或牌桌顶部会话菜单复制观战链接。打开 `?spectate=<房间号>&invite=<邀请码>` 可查看各席手牌数量、公开牌面、响应链和战报。点「翻转视角」切换下方团队。链接含房间邀请码，持有人也能在仍有空席的大厅另行申请入席，请只分享给受邀者。

- 观战端只读 `GET /api/rooms/{roomId}/spectate?invite=…`，不恢复本机席位，也不推进计时或执行人机行动。两种宿主均支持 `afterVersion`，版本未变返回 204，旧内核房间返回 410。
- Axum 的 `GET /api/rooms/{roomId}/events` 通过 Bearer 请求头鉴权。SSE 只发送已提交的版本号，客户端获知新版本后立即读取 `/state?afterVersion=…`。常规轮询继续运行，断流不影响同步。Sites 声明只支持轮询时跳过订阅。
- 正常前台轮询间隔为 1.5 秒。后台观战或进行中启用自动让过时为 10 秒，其余后台席位为 12 秒。切回前台立即同步。已暂停且无待确认命令的席位停止定时轮询，可手动查看最新状态。

## 终局回放与留存

终局点「回放本局」，可逐手查看、播放暂停、跳转回合、切换全视野和席位视角。回放条可导出 JSON，在终局面板或大厅「玩家会话」中导入。**回放文件包含各席手牌和暗牌**，分享时请先征得同桌玩家同意。

- `GET /api/rooms/{roomId}/replay` 接受座位 Bearer 令牌或观战邀请码 `?invite=…`。仅已结束房间开放，重开后请等新一局结束。服务端用初始状态和日志重演，返回本局的首帧、后续逐手变化和编年史。
- 新建房间时最多清理 4 个超过 30 天未更新的大厅或终局房间，保留进行中的房间和时间戳为零的旧记录。请在重开或清理前导出想保留的回放。
- SQLite 启动自动补列。已有 D1 在切换 Worker 前须应用 `sites/drizzle/0003_room_age.sql`，包含列、索引及清理触发器。

## 构建与测试

```sh
scripts/check.sh
```

门禁依次执行 Cargo workspace 测试、WASM 构建、Web 测试、Sites 构建和本地 Worker/D1 测试。

单独构建时执行 `bash rust-game-wasm/build.sh`，然后执行 `npm --prefix sites run build`。后者同时生成 Native 可托管的 Web 静态文件和 Sites 的客户端、Worker 包。卡图使用随 Git 保存的相对符号链接，检出环境须支持符号链接。原图来源见[卡牌资料](docs/factions/README.md)。

## 持续约定

只交付最新内核。旧桌身份返回 HTTP 410，需要新开牌桌，无旧桌迁移或兼容路由。房间状态原样传递以保留 u64 精度。读取和操作均鉴权，席位分别投影；写入以 CAS 提交，最近 50 个版本内的有效命令重传返回原回执，过期回执返回 `version_conflict`，支付只结算一次。禁止 GitHub CI。构建、验证与发布分开，本地通过后仍须另行授权发布。
