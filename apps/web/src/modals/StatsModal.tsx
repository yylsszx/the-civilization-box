// Statistics modal: live charts of population / reward / world-model / phi,
// vitals, and structure counters. Charts are hand-drawn on canvas - no chart
// library, consistent with the pixel aesthetic.

import { useEffect, useRef, useState } from 'react'
import Modal from './Modal'
import { t, eraName } from '../i18n'
import type { StatsSnapshot } from '../ui/copilot'
import { GOLD, GREEN_2, RED_2, BLUE_2, PURPLE_2, BRASS } from '../render/palette'

interface Props {
  stats: StatsSnapshot | null
  onClose(): void
  onRefresh(): void
}

function Chart({
  data,
  color,
  height = 90,
  zeroLine = false,
}: {
  data: number[]
  color: string
  height?: number
  zeroLine?: boolean
}) {
  const ref = useRef<HTMLCanvasElement | null>(null)
  useEffect(() => {
    const cv = ref.current!
    const ctx = cv.getContext('2d')!
    const w = (cv.width = cv.clientWidth * 2)
    const h = (cv.height = height * 2)
    ctx.fillStyle = '#14100b'
    ctx.fillRect(0, 0, w, h)
    if (data.length < 2) {
      ctx.fillStyle = BRASS
      ctx.font = '20px monospace'
      ctx.fillText('…', 12, h / 2)
      return
    }
    let mn = Math.min(...data)
    let mx = Math.max(...data)
    if (zeroLine) {
      mn = Math.min(mn, 0)
      mx = Math.max(mx, 0)
    }
    if (mx - mn < 1e-9) {
      mx = mn + 1
    }
    const px = (i: number) => (i / (data.length - 1)) * (w - 8) + 4
    const py = (v: number) => h - 6 - ((v - mn) / (mx - mn)) * (h - 12)
    if (zeroLine && mn < 0 && mx > 0) {
      ctx.strokeStyle = 'rgba(196,180,144,0.25)'
      ctx.beginPath()
      ctx.moveTo(0, py(0))
      ctx.lineTo(w, py(0))
      ctx.stroke()
    }
    ctx.strokeStyle = color
    ctx.lineWidth = 4
    ctx.beginPath()
    data.forEach((v, i) => (i === 0 ? ctx.moveTo(px(i), py(v)) : ctx.lineTo(px(i), py(v))))
    ctx.stroke()
    // last point pulse
    ctx.fillStyle = color
    const lastX = px(data.length - 1)
    const lastY = py(data[data.length - 1])
    ctx.fillRect(lastX - 6, lastY - 6, 12, 12)
    // min/max labels
    ctx.fillStyle = 'rgba(232,220,192,0.7)'
    ctx.font = '16px monospace'
    ctx.fillText(mx.toFixed(2), 6, 20)
    ctx.fillText(mn.toFixed(2), 6, h - 8)
  }, [data, color, height, zeroLine])
  return <canvas ref={ref} style={{ width: '100%', height, imageRendering: 'pixelated' }} />
}

export default function StatsModal({ stats, onClose, onRefresh }: Props) {
  const [, force] = useState(0)
  useEffect(() => {
    const iv = setInterval(() => force((x) => x + 1), 800)
    return () => clearInterval(iv)
  }, [])
  const s = stats
  const hist = s?.hist ?? []
  return (
    <Modal title={t('stats.title')} onClose={onClose} wide>
      <div style={{ display: 'flex', gap: 8, marginBottom: 10 }}>
        <button className="px-btn gold" onClick={onRefresh}>
          ⟳ {t('stats.refresh')}
        </button>
        <span className="px-sub" style={{ alignSelf: 'center' }}>
          tick {s?.tick ?? 0}
        </span>
      </div>

      {!s || hist.length < 2 ? (
        <div className="px-sub">{t('stats.noData')}</div>
      ) : (
        <>
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(280px, 1fr))', gap: 12 }}>
            <section>
              <div className="px-sub">{t('stats.pop')}</div>
              <Chart data={hist.map((h) => h[1])} color={GOLD} />
            </section>
            <section>
              <div className="px-sub">{t('stats.reward')}</div>
              <Chart data={hist.map((h) => h[2])} color={GREEN_2} zeroLine />
            </section>
            <section>
              <div className="px-sub">{t('stats.wm')}</div>
              <Chart data={hist.map((h) => h[3])} color={RED_2} />
            </section>
            <section>
              <div className="px-sub">{t('stats.phi')}</div>
              <Chart data={hist.map((h) => h[4])} color={PURPLE_2} />
            </section>
            <section>
              <div className="px-sub">{t('header.tribes')} / {t('header.civs')} / {t('society.settlement')}</div>
              <Chart data={hist.map((h) => h[5] + h[6] * 3 + h[7] * 6)} color={BLUE_2} />
            </section>
            <section>
              <div className="px-sub">{t('header.era')}</div>
              <Chart data={hist.map((h) => h[8])} color={BRASS} />
            </section>
          </div>

          <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 14, marginTop: 14 }}>
            <section>
              <div className="px-sub" style={{ marginBottom: 6 }}>{t('stats.vitals')}</div>
              <dl className="kv">
                <dt>{t('stats.hunger')}</dt><dd>{s.meanHunger.toFixed(3)}</dd>
                <dt>{t('stats.thirst')}</dt><dd>{s.meanThirst.toFixed(3)}</dd>
                <dt>{t('stats.energy')}</dt><dd>{s.meanEnergy.toFixed(3)}</dd>
                <dt>{t('stats.health')}</dt><dd>{s.meanHealth.toFixed(3)}</dd>
                <dt>{t('stats.gen')}</dt><dd>{s.meanGen.toFixed(2)}</dd>
                <dt>{t('stats.words')}</dt><dd>{s.meanKnownWords.toFixed(2)}</dd>
              </dl>
            </section>
            <section>
              <div className="px-sub" style={{ marginBottom: 6 }}>{t('stats.structures')}</div>
              <dl className="kv">
                <dt>{t('header.pop')}</dt><dd>{s.pop}</dd>
                <dt>{t('header.tribes')}</dt><dd>{s.tribes}</dd>
                <dt>{t('society.settlement')}</dt><dd>{s.settlements}</dd>
                <dt>{t('header.civs')}</dt><dd>{s.civs}</dd>
                <dt>{t('stats.wars')}</dt><dd>{s.wars}</dd>
                <dt>{t('lang.borrowed')}</dt><dd>{s.wordsBorrowed}</dd>
                <dt>{t('stats.births')}</dt><dd>{s.births}</dd>
                <dt>{t('stats.deaths')}</dt><dd>{s.deaths}</dd>
                <dt>φ</dt><dd>{s.phi.toFixed(4)}</dd>
              </dl>
            </section>
          </div>

          {s.civList.length > 0 && (
            <section style={{ marginTop: 12 }}>
              <div className="px-sub" style={{ marginBottom: 6 }}>{t('society.civ')}</div>
              <table className="table">
                <thead>
                  <tr>
                    <th>name</th><th>{t('society.era')}</th><th>{t('society.techs')}</th><th>{t('society.research')}</th><th>{t('society.tribe')}</th>
                  </tr>
                </thead>
                <tbody>
                  {s.civList.map((c) => (
                    <tr key={c.id}>
                      <td style={{ color: 'var(--px-gold)' }}>{c.name.toUpperCase()}</td>
                      <td>{eraName(c.era)}</td>
                      <td>{c.techs}</td>
                      <td>{c.research.toFixed(1)}</td>
                      <td>{c.tribes}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </section>
          )}
        </>
      )}
    </Modal>
  )
}
