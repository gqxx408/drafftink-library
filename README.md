# 图书管理系统

基于「可插拔识别层」的借阅系统：Rust + Tauri 2 + Vue 3 + Vite 6 + **PostgreSQL 17**。
条码与 NFC 借书卡 / NFC 书籍标签共用同一套业务内核，切换识别方式业务代码零改动。

详细设计见 [`图书管理系统设计文档.md`](./图书管理系统设计文档.md)（原始设计稿采用 SQLite，
本实现已将存储层替换为 PostgreSQL，其余架构保持一致）。

## 快速开始

```bash
# 1. 启动 PostgreSQL（本机 podman，用户 myuser / 密码 mypassword / 库 mydb）
podman start postgres

# 2. 前端依赖
npm install

# 3. 开发运行（Tauri）
npm run tauri dev
```

数据库连接默认 `host=localhost port=5432 user=myuser password=mypassword dbname=mydb`，
可用环境变量覆盖：

| 变量 | 用途 | 示例 |
| --- | --- | --- |
| `DATABASE_URL` | 运行期连接串 | `postgresql://myuser:mypassword@localhost:5432/mydb` |
| `TEST_DATABASE_URL` | 测试库连接串（CI 指向 service 容器） | 同上 |

## 构建与验证（全部 release）

```bash
# Rust 后端（需先启动 PG；测试用独立 schema 隔离，可重复运行）
cd src-tauri
cargo clippy --release --all-targets -- -D warnings
cargo test --release
cargo build --release
cd ..

# 前端
npm run build    # vue-tsc --noEmit && vite build
npm test         # vitest
```

## 里程碑状态

| 里程碑 | 内容 | 状态 |
| --- | --- | --- |
| M0 骨架 | Tauri2+Vue3 工程、PG DDL/迁移、AppState、日志 | ✅ |
| M1 条码闭环 | 键盘楔适配器、事件总线去重、Resolver、会话状态机、借还续、借书台 | ✅ |
| M2 管理功能 | 图书/读者 CRUD、CSV 导入、查询统计、逾期清单、设置页、音效 | ✅ |
| M3 交付 | 备份恢复（pg_dump 7 份滚动）、审计、README | ✅ |
| M4 NFC 升级 | `nfc` feature + `nfc_pcsc.rs`、UID 绑定导入、配置切换 | ✅（接口与骨架就绪，真机待验） |
| PG 迁移 | SQLite → PostgreSQL 17：同步 `postgres` crate、泛型 repo、逻辑备份、PG 集成测试 | ✅ |

## 核心设计

- **识别与业务解耦**：适配器只产出 `IdentificationEvent`（原始码 + 来源元数据），不解释业务含义；
  `CodeResolver` 才是码→实体的唯一判定点。
- **事件驱动**：扫码枪 / 摄像头 / NFC 统一为推送事件；去重在总线层按 `(source, raw_code)` 窗口完成。
- **可替换**：切换识别方式 = `switch_reader(kind)` + 配置；领域层（`src-tauri/src/loan`、`resolver.rs`）零改动。
- **约束下沉**：`uq_loan_open_book`（部分唯一索引）保证一本书同时最多一条 OPEN；
  `UNIQUE(code, code_type)` 防一码多主。
- **事务闭合**：借还续全部在 PG 事务内重读校验，不信任会话快照。
- **瘦前端**：Vue 不写业务规则、不直连数据库；所有写操作经 Rust 命令校验。
- **数据层泛型化**：repo 函数接受 `impl GenericClient`，同一份代码既能传 `Client` 也能传 `Transaction`，
  命令层保持同步签名（同步 `postgres::Client` 内部封装 tokio runtime）。

## 数据位置与备份

数据存于 PostgreSQL 服务端 `mydb` 库（本机 podman 容器 `postgres`）。应用启动时执行幂等迁移
（`schema_migration` 版本表），并在 Tauri `app_data_dir/backup/` 下用 `pg_dump -Fc` 保留最近 7 份
逻辑备份（迁移前强制备份）。设置页提供「立即备份 / 从备份恢复」（`pg_restore --clean`），
恢复后建议重启应用。执行备份需本机安装 `postgresql-client`（提供 `pg_dump` / `pg_restore`）。

## NFC 迁移（M4）

1. 编译时开启 feature：`cargo build --release --features nfc`（依赖 `pcsc` 2.x）
2. 设置页切换识别方式到 `nfc-pcsc`，或在 `app_config` 置 `reader.mode = "nfc-pcsc"`
3. 导入 UID 绑定 CSV（`uid,entity_type,entity_id`），identifier 表允许条码与 NFC UID 共存
4. 回退：`switch_reader("barcode-keyboard")` 即刻生效，数据无需回滚

## 错误码

统一为 `E_<域>_<语义>`（如 `E_IDENT_UNKNOWN`、`E_QUOTA_EXCEEDED`），命令层返回
`{ code, message, kind, detail }`，前端在 `src/api/client.ts` 集中映射中文文案。
