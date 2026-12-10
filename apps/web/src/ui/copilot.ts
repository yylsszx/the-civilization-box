// Autonomous research copilot: least-squares trend fitting over the engine's
// real history series, insight generation, and god-tool suggestions. Ships
// with a fully local statistical brain; an LLM chat-completions endpoint can
// be plugged in as an optional backend slot.

import type { FrameView } from '../engine/frame'

export interface StatsSnapshot {
  tick: number
  pop: number
  meanReward: number
  rewardEma: number
  meanWm: number
  wmEma: number
  phi: number
  reconErr: number
  tribes: number
  settlements: number
  civs: number
  wars: number
  births: number
  deaths: number
  wordsBorrowed: number
  meanHunger: number
  meanThirst: number
  meanEnergy: number
  meanHealth: number
  meanGen: number
  meanKnownWords: number
  global: number[]
  coupling: number[][]
  civList: { id: number; name: string; era: number; eraName: string; techs: number; research: number; tribes: number; techNames: string[] }[]
  tribeList: { id: number; name: string; members: number; home: { x: number; y: number }; civ: number; words: number; color: number; lex: { c: string; w: string }[]; obs: number[]; shaping: number[] }[]
  dist: number[][]
  hist: [number, number, number, number, number, number, number, number, number][]
}

export interface Insight {
  kind: 'trend' | 'risk' | 'milestone' | 'learn' | 'question'
  text: string
  suggestion?: { tool: string; why: string }
}

/** Ordinary least squares: returns [slope, intercept, r2]. */
export function fitTrend(ys: number[]): { slope: number; intercept: number; r2: number } {
  const n = ys.length
  if (n < 3) return { slope: 0, intercept: ys[n - 1] ?? 0, r2: 0 }
  const xs = ys.map((_, i) => i)
  const mx = xs.reduce((a, b) => a + b, 0) / n
  const my = ys.reduce((a, b) => a + b, 0) / n
  let num = 0
  let den = 0
  for (let i = 0; i < n; i++) {
    num += (xs[i] - mx) * (ys[i] - my)
    den += (xs[i] - mx) ** 2
  }
  const slope = den === 0 ? 0 : num / den
  const intercept = my - slope * mx
  let ssTot = 0
  let ssRes = 0
  for (let i = 0; i < n; i++) {
    ssTot += (ys[i] - my) ** 2
    ssRes += (ys[i] - (slope * xs[i] + intercept)) ** 2
  }
  const r2 = ssTot === 0 ? 1 : 1 - ssRes / ssTot
  return { slope, intercept, r2 }
}

function direction(slope: number): string {
  if (Math.abs(slope) < 1e-6) return 'flat'
  return slope > 0 ? 'rising' : 'falling'
}

/** Analyze a stats snapshot; returns human-readable insights. */
export function analyze(s: StatsSnapshot, zh: boolean): Insight[] {
  const out: Insight[] = []
  const hist = s.hist.map((h) => h)
  const pops = hist.map((h) => h[1])
  const rewards = hist.map((h) => h[2])
  const wms = hist.map((h) => h[3])
  const phis = hist.map((h) => h[4])

  if (hist.length > 8) {
    const popFit = fitTrend(pops)
    out.push({
      kind: 'trend',
      text: zh
        ? `人口趋势 ${direction(popFit.slope)}（斜率 ${popFit.slope.toFixed(3)}/刻，R²=${popFit.r2.toFixed(2)}）。当前 ${s.pop}。`
        : `Population trend ${direction(popFit.slope)} (slope ${popFit.slope.toFixed(3)}/tick, R²=${popFit.r2.toFixed(2)}). Now ${s.pop}.`,
    })
    const rewardFit = fitTrend(rewards)
    out.push({
      kind: 'learn',
      text: zh
        ? `平均奖励 ${direction(rewardFit.slope)}：${rewards[0].toFixed(3)} → ${rewards[rewards.length - 1].toFixed(3)}。这是真实 actor-critic 信号，不是装饰。`
        : `Mean reward ${direction(rewardFit.slope)}: ${rewards[0].toFixed(3)} -> ${rewards[rewards.length - 1].toFixed(3)}. This is the real actor-critic signal.`,
    })
    const wmFit = fitTrend(wms)
    out.push({
      kind: 'learn',
      text: zh
        ? `世界模型 MSE ${direction(wmFit.slope)}：${wms[0].toFixed(4)} → ${wms[wms.length - 1].toFixed(4)}——个体真的在预测未来。`
        : `World-model MSE ${direction(wmFit.slope)}: ${wms[0].toFixed(4)} -> ${wms[wms.length - 1].toFixed(4)} - individuals genuinely predict the future.`,
    })
    const phiFit = fitTrend(phis)
    if (s.phi > 0.01) {
      out.push({
        kind: 'trend',
        text: zh
          ? `φ 整合指数 ${s.phi.toFixed(3)}（${direction(phiFit.slope)}）：超级有机体对全球统计的重构误差 ${s.reconErr.toFixed(4)}。`
          : `Phi integration at ${s.phi.toFixed(3)} (${direction(phiFit.slope)}): superorganism reconstruction error ${s.reconErr.toFixed(4)}.`,
      })
    }

    // extinction risk
    const recent = pops.slice(-Math.min(30, pops.length))
    if (recent.every((p) => p <= recent[0] * 1.02) && recent[recent.length - 1] < 12) {
      out.push({
        kind: 'risk',
        text: zh ? '⚠ 种群逼近灭绝阈值。' : 'WARN: population near extinction.',
        suggestion: { tool: 'food', why: zh ? '在残存个体附近施放丰饶与降雨，立刻改善生存压力' : 'cast food and rain around the survivors' },
      })
    }
    if (s.meanThirst > 0.6) {
      out.push({
        kind: 'risk',
        text: zh ? `全体平均口渴 ${s.meanThirst.toFixed(2)}——水源方向场不够用了。` : `Mean thirst ${s.meanThirst.toFixed(2)} - water fields insufficient.`,
        suggestion: { tool: 'rain', why: zh ? '施放降雨制造新水源' : 'cast rain to open new water' },
      })
    }
    if (s.meanHunger > 0.6) {
      out.push({
        kind: 'risk',
        text: zh ? `全体平均饥饿 ${s.meanHunger.toFixed(2)}。` : `Mean hunger ${s.meanHunger.toFixed(2)}.`,
        suggestion: { tool: 'food', why: zh ? '丰饶工具直接补满食物' : 'the food tool refills to cap' },
      })
    }
    if (s.wars > 0) {
      out.push({
        kind: 'risk',
        text: zh ? `${s.wars} 场战争进行中。语言距离过远的部落难以共存。` : `${s.wars} active wars. Distant dialects rarely coexist.`,
      })
    }
    if (s.civs > 0) {
      const lead = s.civList[0]
      if (lead) {
        out.push({
          kind: 'milestone',
          text: zh
            ? `领先文明 ${lead.name.toUpperCase()}：${lead.eraName} 纪元、${lead.techs} 项科技（${lead.techNames.slice(0, 4).join(', ')}${lead.techs > 4 ? '…' : ''}）。`
            : `Leading civ ${lead.name.toUpperCase()}: ${lead.eraName} era, ${lead.techs} techs (${lead.techNames.slice(0, 4).join(', ')}${lead.techs > 4 ? '...' : ''}).`,
        })
      }
    } else if (s.tribes > 0) {
      out.push({
        kind: 'question',
        text: zh
          ? `已有 ${s.tribes} 个部落但还没有文明。观察部落词汇量：词汇 >10 的部落更容易通过语言共振结成文明。`
          : `${s.tribes} tribes but no civ yet. Watch word counts: tribes with >10 words resonate into civilizations more easily.`,
      })
    }
    if (s.meanGen > 3) {
      out.push({
        kind: 'learn',
        text: zh
          ? `平均第 ${s.meanGen.toFixed(1)} 代：大脑权重经由世代传递（文化遗传），语言经由音节变异分化。`
          : `Generation ${s.meanGen.toFixed(1)} on average: brains pass by memetic heredity while syllables mutate.`,
      })
    }
  } else {
    out.push({
      kind: 'question',
      text: zh ? '历史太短——让世界先跑几千刻再回来。' : 'History too short - let it run a few thousand ticks.',
    })
  }
  return out
}

/** Local Q&A: keyword routing over the same analyses. */
export function answer(question: string, s: StatsSnapshot, zh: boolean): string {
  const q = question.toLowerCase()
  const insights = analyze(s, zh)
  const has = (...keys: string[]) => keys.some((k) => q.includes(k))
  if (has('灭绝', 'extinct', 'die', 'survive', '存活', 'survive')) {
    const pops = s.hist.map((h) => h[1])
    const fit = fitTrend(pops)
    const projected = fit.slope * 40 + pops[pops.length - 1]
    return zh
      ? `最小二乘外推 40 个采样点后人口 ≈ ${projected.toFixed(0)}（斜率 ${fit.slope.toFixed(2)}，R²=${fit.r2.toFixed(2)}）。当前 ${s.pop} 人，出生/死亡 = ${s.births}/${s.deaths}。${projected < 8 ? '风险高。建议立即丰饶+祝福。' : '趋势健康。'}`
      : `OLS projects population at ${projected.toFixed(0)} in 40 samples (slope ${fit.slope.toFixed(2)}, R²=${fit.r2.toFixed(2)}). Now ${s.pop}, births/deaths = ${s.births}/${s.deaths}. ${projected < 8 ? 'High risk: bless and feed now.' : 'Healthy trend.'}`
  }
  if (has('学习', 'learn', 'reward', '奖励', 'loss', '损失', 'wm')) {
    return insights
      .filter((i) => i.kind === 'learn')
      .map((i) => i.text)
      .join('\n') || (zh ? '暂无学习数据。' : 'No learning data yet.')
  }
  if (has('phi', 'φ', '整合', 'super', '超级')) {
    return zh
      ? `φ = ${s.phi.toFixed(3)}，超级有机体重构误差 ${s.reconErr.toFixed(4)}。耦合矩阵平均 ${avgCoupling(s).toFixed(3)}。φ 由重构质量 × 耦合 × 参与度定义，多文明语言对齐时上升。`
      : `phi = ${s.phi.toFixed(3)}, reconstruction error ${s.reconErr.toFixed(4)}, mean coupling ${avgCoupling(s).toFixed(3)}. phi = reconstruction quality x coupling x participation.`
  }
  if (has('war', '战争', '冲突')) {
    return zh
      ? `${s.wars} 场战争进行中。战争在语言距离 >0.62 且相邻时爆发——这是真实方言距离驱动的涌现行为，不是随机事件。`
      : `${s.wars} active wars. Wars ignite when dialect distance exceeds 0.62 between neighbours - driven by the real distance metric.`
  }
  if (has('部落', 'tribe', '社会', 'society', '文明', 'civ')) {
    return zh
      ? `${s.tribes} 个部落、${s.settlements} 个聚落、${s.civs} 个文明。部落由 ≥3 个语言共振的个体自发结成；聚落需要 ≥12 人部落；文明需要聚落内 ≥2 个共振部落。`
      : `${s.tribes} tribes, ${s.settlements} settlements, ${s.civs} civilizations. Tribes form from 3+ resonating agents; settlements need a 12+ tribe; civs need 2+ resonant tribes in one settlement.`
  }
  if (has('语言', 'lang', 'word', '词')) {
    return zh
      ? `人均词汇 ${s.meanKnownWords.toFixed(1)}/24，累计借词 ${s.wordsBorrowed}。词汇在需求驱动下被创造，在接触中被借用，在代际遗传中变异。`
      : `${s.meanKnownWords.toFixed(1)}/24 words per agent, ${s.wordsBorrowed} borrowed. Words are coined by need, borrowed on contact, and mutated across generations.`
  }
  if (has('建议', 'suggest', 'help', '怎么办', '做什么')) {
    const sug = insights.find((i) => i.suggestion)
    return sug?.suggestion
      ? (zh ? `建议：${sug.suggestion.tool} —— ${sug.suggestion.why}` : `Try: ${sug.suggestion.tool} - ${sug.suggestion.why}`)
      : zh ? '当前没有紧急建议；世界运转良好。' : 'Nothing urgent; the world is doing fine.'
  }
  // default: full report
  return insights.map((i) => `• ${i.text}`).join('\n')
}

function avgCoupling(s: StatsSnapshot): number {
  let sum = 0
  let n = 0
  s.coupling.forEach((row) => row.forEach((v) => (sum += Math.abs(v), ++n)))
  return n ? sum / n : 0
}

/** Optional LLM backend slot: POST {endpoint} with an OpenAI-compatible
 *  chat-completions body; falls back to local answers on any failure. */
export async function askLlm(
  endpoint: string,
  question: string,
  frame: FrameView | null,
  s: StatsSnapshot | null,
): Promise<string | null> {
  if (!endpoint) return null
  try {
    const context = JSON.stringify({
      question,
      frame: frame
        ? {
            tick: frame.tick,
            pop: frame.pop,
            tribes: frame.tribes.length,
            settlements: frame.settlements.length,
            civs: frame.civs.length,
            meanReward: frame.meanReward,
            meanWm: frame.meanWm,
            phi: frame.phi,
          }
        : null,
      stats: s,
    })
    const res = await fetch(endpoint, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        model: 'gpt-4o-mini',
        messages: [
          {
            role: 'system',
            content:
              'You are the research copilot of a civilization-emergence engine. Answer briefly and quantitatively using the attached live statistics.',
          },
          { role: 'user', content: context },
        ],
      }),
    })
    if (!res.ok) return null
    const data = await res.json()
    return data?.choices?.[0]?.message?.content ?? null
  } catch {
    return null
  }
}
