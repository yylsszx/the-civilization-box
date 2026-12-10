# Open Interfaces · 全部开放底层

引擎没有私有 API。这一页是全部可编程入口，欢迎接自己的渲染器、跑批集群或 LLM。

## 1. WASM ABI（`crates/civ-core/src/lib.rs`）

所有函数 `extern "C"`，wasm32-unknown-unknown，无 wasm-bindgen。单线程契约。字符串/字节返回走三个静态缓冲区：**先调 `_len` 再调 `_ptr`**（`_len` 生成内容并返回长度，`_ptr` 拿指针）。

| 函数 | 签名 | 说明 |
|---|---|---|
| `engine_new` | `(seed: u64) -> *mut Engine` | 创造世界（seed=0..2³²） |
| `engine_free` | `(ptr)` | 释放引擎 |
| `engine_tick` | `(ptr, n: u32) -> u32` | 推进 n 刻，返回新刻号 |
| `engine_god` | `(ptr, tool: u8, x, y, r: u32, arg: f32)` | 神明工具（下表） |
| `engine_frame_len` | `(ptr) -> u32` | 生成 CBF1 帧到缓冲 A，返回长度 |
| `engine_frame_ptr` | `() -> *const u8` | 帧指针 |
| `engine_terrain_len` | `(ptr) -> u32` | 地形字节到缓冲 B |
| `engine_terrain_ptr` | `() -> *const u8` | `w u32 | h u32 | 每格 biome \| river<<4 \| water<<5` |
| `engine_stats_len` | `(ptr) -> u32` | 完整统计 JSON 到缓冲 C |
| `engine_stats_ptr` | `() -> *const u8` | |
| `engine_detail_len` | `(ptr, agent_id) -> u32` | 个体大脑 JSON 到缓冲 A |
| `engine_detail_ptr` | `() -> *const u8` | |
| `engine_save_len` | `(ptr) -> u32` | 位级存档到缓冲 B |
| `engine_save_ptr` | `() -> *const u8` | |
| `engine_load` | `(data: *const u8, len: u32) -> *mut Engine` | 读档；失败返回 0 |
| `engine_fingerprint` | `(ptr) -> u64` | 全状态 FNV-1a 指纹 |
| `engine_seed` / `engine_pop` | `(ptr)` | |

### 神明工具 id

```
0 bless 祝福(+奖励场)   1 curse 诅咒(−奖励场)   2 teach 启迪(WM蒸馏加速)
3 meteor 陨石           4 rain 降雨             5 food 丰饶
6 terraform 改造        7 forest 造林           8 erase 抹除
9 plague 瘟疫(可传染)   10 spawn 创生(arg=数量)  11 genesis 聚落(催生部落)
```

## 2. 统计 JSON（`engine_stats`）

```jsonc
{
  tick, pop, meanReward, rewardEma, meanWm, wmEma, phi, reconErr,
  tribes, settlements, civs, wars, births, deaths, wordsBorrowed,
  meanHunger, meanThirst, meanEnergy, meanHealth, meanGen, meanKnownWords,
  global: [24],            // L5 输入向量
  coupling: [[...]],       // 文明间赫布耦合（≤6×6）
  civList: [{ id, name, era, eraName, techs, research, tribes, techNames: [...] }],
  tribeList: [{ id, name, members, home{x,y}, civ, words, color,
               lex: [{c, w}], obs: [8], shaping: [8] }],
  dist: [[...]],           // 方言距离矩阵（≤8×8，语言涌现的因果变量）
  hist: [[tick, pop, reward, wm, phi, tribes, civs, settlements, era_max], ...]
}
```

## 3. 个体详情 JSON（`engine_detail`）

`{ id, x, y, age, maxAge, gen, parent, children, hunger, thirst, energy, health, infected, teacher, tribe{...}, obs[16], act, probs[7], value, wmErr, policyW[7][12], words[{c, w, born}] }`

## 4. Headless CLI（批量研究）

```bash
cargo run --release -p headless -- --seed 7 --ticks 15000     # 单种子
cargo run --release -p headless -- --seed 100 --sweep 8 --ticks 8000   # 8 种子扫掠
```

输出 TSV：`seed pop tribes settle civs maxera reward wmLoss phi words births deaths`。

## 5. Rust 库直接使用

```rust
use civ_core::engine::{Engine, GOD_BLESS};
let mut e = Engine::new(42);
e.tick_n(1000);
e.god(GOD_BLESS, 160, 90, 10, 0.0);
let frame = civ_core::frame::view_frame(&e);   // CBF1
let saved = civ_core::frame::save(&e);          // 位级
let e2 = civ_core::frame::load(&saved).unwrap();
assert_eq!(e.fingerprint(), e2.fingerprint());
```

## 6. 前端扩展槽

- **LLM 后端**（研究 Copilot）：设置面板填 OpenAI 兼容的 chat-completions 端点，`copilot.ts::askLlm` 会 POST 当前世界统计；留空则用本地最小二乘统计智能。
- **新图层**：`state.ts::LAYER_IDS` + `WorldMap.tsx` 一个绘制块。
- **新神明工具**：`engine.rs::god()` 加分支 + `state.ts::GOD_IDS` + 工具栏条目。

## 7. 帧格式版本

CBF1 v1。改格式请同步升 `FRAME_VERSION` 并更新 `frame.rs`/`frame.ts` 两侧。
