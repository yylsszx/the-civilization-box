# Development · 开发

## 环境

- Rust stable（`rustup target add wasm32-unknown-unknown`）
- Node 20+ / npm

## 常用命令

```bash
# 引擎测试（37 个）
cargo test -p civ-core --release

# 构建 wasm 并拷贝到前端
cargo build -p civ-core --target wasm32-unknown-unknown --release
cp target/wasm32-unknown-unknown/release/civ_core.wasm apps/web/public/civ-engine.wasm

# 长程/扫掠验证
cargo run --release -p headless -- --seed 7 --ticks 15000
cargo run --release -p headless -- --seed 100 --sweep 8 --ticks 8000

# 前端
cd apps/web
npm install
npm run dev       # 0.0.0.0:3000
npm run build     # tsc --noEmit && vite build -> dist/
```

## 修改循环

- 改引擎后必须重编译 wasm 并拷贝（上面的命令）；帧格式变更需同步 `frame.rs` 与 `apps/web/src/engine/frame.ts`，并升 `FRAME_VERSION`。
- 新神明工具：`engine.rs::god()` 分支 + `GOD_NAMES` + 前端 `state.ts::GOD_IDS` + `SandboxToolbar` 图标。
- 新图层：`state.ts::LAYER_IDS` + `WorldMap.tsx` 绘制块 + i18n `view.*`。
- 硬规则：任何“看起来在学习”的东西必须有对应测试或 headless 指标证明。

## CI（.github/workflows/ci.yml）

push/PR 自动：Rust 测试 → wasm 构建 → web 类型检查 + 生产构建。
main 分支另有 deploy-cloudflare.yml（需要仓库 Secrets：`CLOUDFLARE_API_TOKEN`、`CLOUDFLARE_ACCOUNT_ID`）。

## 发布

```bash
cd apps/web && npm run build
CLOUDFLARE_API_TOKEN=... CLOUDFLARE_ACCOUNT_ID=... \
  npx wrangler pages deploy dist --project-name the-civilization-box
```
