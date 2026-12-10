# Architecture · 架构

## 总览

引擎（Rust，零第三方依赖）编译为裸 `wasm32-unknown-unknown`，通过手写 C ABI 与前端（React 19 + TypeScript + Canvas2D）通信。没有 wasm-bindgen、没有序列化框架、没有 ML 库——每一个梯度都是本项目自己推导、自己实现、自己测试的。

```
┌────────────────────────── apps/web (Vite + React 19) ─────────────────────────┐
│ App.tsx  tick 循环（rAF + 后台 setInterval 兜底，11ms/帧预算）                    │
│   ├ engine/wasm.ts    加载 civ-engine.wasm，包装 ABI                            │
│   ├ engine/frame.ts   解码 CBF1 二进制帧（每帧 ~15KB）                           │
│   ├ engine/persist.ts IndexedDB 位级存档（含 Adam 矩与前向缓存）                  │
│   ├ render/WorldMap.tsx  地形烘焙 + 13 图层像素渲染（相机拖拽缩放）              │
│   ├ toolbar/           6 标签工具栏（时间/神明/视图/社会/语言/系统）             │
│   ├ panels/            编年史、个体大脑检视器                                    │
│   └ modals/            统计、社会、语言、五层网络图、研究 Copilot                 │
└──────────────────────────────────┬─────────────────────────────────────────────┘
                        extern "C" │ 线性内存指针/长度编组
┌──────────────────────────────────▼─────────────────────────────────────────────┐
│ crates/civ-core  引擎（同一份代码编译 rlib 供测试 + cdylib 供 wasm）              │
│  engine.step():                                                               │
│   1. 每个 agent: build_obs → learn(prev transition) → act → apply → reward    │
│   2. 语言接触（45 刻）：造词/借词                                               │
│   3. 部落（30 刻）：成员重建、集体脑 forward+learn、结社、形成、分裂             │
│   4. 聚落（90 刻）：建立、共现强化、消亡                                         │
│   5. 文明+战争（120 刻）：研究→科技、纪元跃迁、战争爆发/战斗/结束、瘟疫传染      │
│   6. 超有机体（60 刻）：全球向量重构学习 + 文明间耦合 + φ                        │
│   7. 统计（10 刻）：环形历史                                                     │
└────────────────────────────────────────────────────────────────────────────────┘
```

## 状态与数据流

- **世界** 320×180（57,600 格），12 群系，`fbm` 高程×乘性穹顶（保证边缘是海洋）、下坡河流、湿地水=1。BFS 多源距离变换生成水/食方向场（O(1) 查询，agent 靠它导航，但导航策略本身是学出来的）。
- **智能体** 16 维观测（饥饿、口渴、精力、健康、此处食物、此处水、方向场×4、拥挤、舒适、年龄、部落信号、危险、偏置）× 7 动作（休息/进食/饮水/四向移动）。
- **传递语义**：t 刻先学 `(s_{t-1}, a_{t-1}, r_{t-1}) → s_t` 再行动；t 刻奖励存入 `pending_reward` 供 t+1 刻引导（bootstrap 真实延迟结构）。死亡时以 `alive=false` 做终点学习并附加 −1。

## 渲染帧 CBF1（二进制，小端）

```
u32 magic "CBF1" | u32 version=1 | u32 tick
u16×6 计数（agents/tribes/settlements/civs/events/hist）
全局: u16 pop, f32 meanReward, f32 meanWm, f32 rewardEma, f32 phi,
      u8 eraMax, u8 wars, u32 births, u32 deaths
agents: u32 id, u16 x, u16 y, u8 tribeIdx, u8 flags, f32×4 vitals   (26B/个)
tribes: u32 id, u16 home, u16 members, u8 color, u8 civIdx, f32 shaping, u8 words, name 音节
settlements: u32 id, u16 pos, u16 pop, f32 activity, links[(u8, f32)]
civs: u32 id, u8 era, u32 techs, f32 research, u16 tribes, name, f32×16 culture
events(64): u32 tick, u8 kind, u16 x, u16 y, u32 subject, u32 object
hist(192): u32 tick, u16 pop, f32 reward, f32 wm, f32 phi
```

## 存档（位级精确）

`frame::save` 序列化一切影响未来的状态：RNG 128 位、世界全部数组、每个 agent 的完整大脑（权重、梯度、Adam 一二阶矩、时间步、前向缓存）、词典逐音节、部落赫布矩阵、聚落链接、文明文化/科技/研究、超有机体编码解码器、编年史、统计窗口。`load` 后 `fingerprint()` 逐位一致，继续 tick 的未来也逐位一致（有测试）。

## WASM ABI（lib.rs）

`engine_new(seed)→*Engine`、`engine_free`、`engine_tick(ptr,n)`、`engine_god(ptr,tool,x,y,r,arg)`、`engine_frame_len/ptr`、`engine_terrain_len/ptr`、`engine_stats_len/ptr`（JSON）、`engine_detail_len/ptr(agent_id)`（JSON）、`engine_save_len/ptr`、`engine_load(ptr,len)`、`engine_fingerprint`、`engine_seed`、`engine_pop`。输出写入三个静态缓冲区（长度与指针分两次调用返回）。完整文档见 [OPEN_INTERFACES.md](OPEN_INTERFACES.md)。

## 性能

- 每刻每 agent：~2 次前向 + 1 次反向 + Adam 步（≈5 层 Dense）。420 人口 ≈ 每刻 ~8.4M 次浮点运算，wasm 下数百刻/秒；前端按 11ms/帧预算批量推进，`tps` 实时显示。
- 食物再生每 4 刻一次 4× 步长；语言接触 O(n²) 有 64 上限；战争用空间网格（4×4 格桶）。
