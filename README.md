# The Civilization Box · 文明盒子

**五层文明神经网络 · 纯涌现 · 真实强化学习**
*A five-layer civilization neural network. Pure emergence. Real reinforcement learning.*

[![CI](https://github.com/yylsszx/the-civilization-box/actions/workflows/ci.yml/badge.svg)](../../actions)
[![Deploy](https://github.com/yylsszx/the-civilization-box/actions/workflows/deploy-cloudflare.yml/badge.svg)](../../actions)

> 这不是模拟。48 个原始个体带着随机初始化的大脑醒来。它们用手写的反向传播**真正地**学会喝水、进食、结群；语言、部落、聚落、文明与超级有机体一层层自己长出来。引擎里没有一行脚本行为——每个数字都是真实的学习信号。
>
> This is not a simulation. 48 primitive agents wake with randomly initialized brains. Through hand-written backpropagation they *genuinely* learn to drink, eat and gather; language, tribes, settlements, civilizations and the superorganism grow layer by layer on their own. Nothing in the engine is scripted - every number is a real learning signal.

## 在线体验 · Live

- **Cloudflare Pages**: https://the-civilization-box.pages.dev
- 本地运行：`cd apps/web && npm install && npm run dev`

## 五层文明神经网络 · The Five Layers

| 层 | 名称 | 机制 | 真实性证明 |
|---|---|---|---|
| L1 | 个体脑 Individual brains | 16→16→12 tanh 主干 + 策略/价值/世界模型三头；每刻一次 actor-critic + MSE 回归联合梯度步（Adam, γ=0.97, lr=0.012, 熵 β=0.004, WM 尺度 0.2） | 数值梯度校验测试（`nn.rs`）与世界模型回归测试（`agent.rs`） |
| L2 | 部落集体脑 Tribal minds | 8×8 赫布联想记忆；文化通过 bandit 信号强化“奏效的价值观”——部落塑造成员奖励场 | 部落赫布学习测试（`layers.rs`） |
| L3 | 聚落连接 Settlement links | 共现赫布连接：到场部落增强链接，缺席者衰减至剪枝 | 聚落链接测试 |
| L4 | 文明记忆网 Civ memetics | 16 维文化向量 + 16×16 赫布记忆网；24 项科技、20 个纪元（PreStone→Omega）由研究点驱动涌现 | 文明科技/纪元顺序测试 |
| L5 | 超级有机体 Superorganism | 24→16→24 自编码器（真反向传播）重构全球社会统计；φ 整合指数 = 重构质量 × 文明间赫布耦合 × 参与度 | 自编码器收敛测试 |

**语言涌现**：24 个先天概念 × 4 维神经嵌入；CV 音节词在需求中诞生、接触中借用、遗传中变异。方言距离（编辑距离 × 语义向量）>0.62 的相邻部落爆发战争，<0.45 的部落共振成文明。

**神明工具**（12 项，全部作用于真实回路）：
`祝福/诅咒`（奖励场注入 RL 回路）、`启迪`（世界模型蒸馏，学习真实加速）、`陨石`、`降雨`、`丰饶`、`改造`、`造林`、`抹除`、`瘟疫`（可传染）、`创生`、`聚落`（直接催生部落）。

## 长程验证 · Long-run proof (seed 7, 15000 ticks)

```
tick 1500   pop 64    tribes 3   civs 0   reward +0.324   wm 0.0356
tick 6000   pop 420   tribes 13  civs 3   reward +1.405   wm 0.0027
tick 15000  pop 420   tribes 12  civs 4   reward +1.693   wm 0.0008   era 5 (EarlyBronze)   φ 0.551
```

世界模型损失从 0.0356 降到 0.0008（44×）——个体真的在学习预测未来。人口稳定在容量上限 420，出生 1315 / 死亡 943。

## 测试 · Tests (37/37)

```bash
cargo test -p civ-core --release
```

涵盖：数值梯度校验（数学证明手写反向传播正确）、actor-critic 学会进食、世界模型回归收敛、蒸馏加速、赫布可塑性、聚落链接、科技/纪元涌现、超有机体重构、语言创造/遗传/借用/距离、地形 12 群系、方向场下降性、位级存档往返（`save → load → tick` 指纹一致）、引擎确定性、神明工具真实作用、人口有界、社会结构涌现、WASM ABI 往返。

## 架构 · Architecture

```
crates/civ-core        零依赖 Rust 引擎（rlib + cdylib）
  src/rng.rs           xoroshiro128** 确定性随机（位级可恢复）
  src/nn.rs            Dense 层：手写反向传播 + Adam + 前向缓存
  src/noise.rs         值噪声 + fBm
  src/world.rs         320×180 世界：12 群系、下坡河流、BFS 方向场、食物再生
  src/language.rs      语言：概念嵌入、CV 音节词、遗传变异、方言距离
  src/agent.rs         L1 个体脑（三头网络 + 真实学习）
  src/layers.rs        L2 部落 / L3 聚落 / L4 文明 / L5 超级有机体
  src/chronicle.rs     编年史（15 类事件）
  src/engine.rs        tick 循环、12 神明工具、战争、结社、涌现
  src/frame.rs        CBF1 渲染帧 + 位级存档 + JSON 端点
  src/lib.rs           裸 wasm32 ABI（无 wasm-bindgen）
crates/headless        批量跑批 CLI（--seed/--ticks/--sweep）
apps/web               Vite + React 19 + TypeScript 前端
docs/                  ARCHITECTURE / LEARNING / OPEN_INTERFACES / ...
.github/workflows      CI（Rust 测试 + wasm + web 构建）与 Cloudflare 部署
```

详见 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)（架构）、[docs/LEARNING.md](docs/LEARNING.md)（学习原理）、[docs/OPEN_INTERFACES.md](docs/OPEN_INTERFACES.md)（全部开放接口）。

## 像素美术致谢 · Art direction

视觉语言采用 [The Human Box](https://github.com/1homsi/thehumanbox)（MIT © 1homsi）的像素主题：暗木/黄铜/金面板、左上光源、切口角。见 [docs/ART_DIRECTION.md](docs/ART_DIRECTION.md)。

## License

MIT © 2026 yylsszx
