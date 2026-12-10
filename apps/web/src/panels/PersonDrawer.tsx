// Person inspector: live brain readout of a single agent - the observation
// vector, the real policy softmax, state value, world-model error, policy-head
// weights and their lexicon.

import { useEffect, useRef, useState } from 'react'
import { t, OBS_ZH, ACTION_ZH, conceptName, currentLang } from '../i18n'
import { BRASS, GREEN_2, RED_2, BLUE_2, GOLD } from '../render/palette'

export interface PersonDetail {
  id: number
  x: number
  y: number
  age: number
  maxAge: number
  gen: number
  parent: number
  children: number
  infected: boolean
  teacher: boolean
  hunger: number
  thirst: number
  energy: number
  health: number
  tribe: { id: number; members: number; name: string } | null
  obs: number[]
  act: number
  probs: number[]
  value: number
  wmErr: number
  policyW: number[][]
  words: { c: string; w: string; born: number }[]
}

interface Props {
  detail: PersonDetail | null
  onClose(): void
  onBless(): void
  onTeach(): void
  onFocus(x: number, y: number): void
}

export default function PersonDrawer({ detail, onClose, onBless, onTeach, onFocus }: Props) {
  const [tab, setTab] = useState<'vitals' | 'brain' | 'words'>('brain')
  if (!detail || !Array.isArray(detail.probs) || !Array.isArray(detail.obs)) return null
  const zh = currentLang() === 'zh'

  return (
    <div className="px-modal-backdrop" style={{ justifyContent: 'flex-end', alignItems: 'stretch', padding: 0 }} onClick={(e) => e.target === e.currentTarget && onClose()}>
      <div className="px-modal" style={{ maxWidth: 360, maxHeight: '100vh', margin: 0, height: '100%', borderRadius: 0 }}>
        <div className="modal-head">
          <span className="px-title">
            {t('person.title')} #{detail.id}
          </span>
          <button className="px-btn" onClick={onClose}>
            ✕
          </button>
        </div>

        <div className="px-tabs">
          <button className={`px-btn ${tab === 'vitals' ? 'on' : ''}`} onClick={() => setTab('vitals')}>
            {zh ? '状态' : 'vitals'}
          </button>
          <button className={`px-btn ${tab === 'brain' ? 'on' : ''}`} onClick={() => setTab('brain')}>
            {zh ? '大脑' : 'brain'}
          </button>
          <button className={`px-btn ${tab === 'words' ? 'on' : ''}`} onClick={() => setTab('words')}>
            {zh ? '词汇' : 'words'}
          </button>
        </div>

        <div className="modal-body" style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
          {tab === 'vitals' && (
            <>
              <dl className="kv">
                <dt>{t('person.age')}</dt>
                <dd>{detail.age} / {detail.maxAge}</dd>
                <dt>{t('person.gen')}</dt>
                <dd>{detail.gen}</dd>
                <dt>{t('person.parent')}</dt>
                <dd>{detail.parent ? `#${detail.parent}` : '—'}</dd>
                <dt>{t('person.children')}</dt>
                <dd>{detail.children}</dd>
                <dt>{t('person.tribe')}</dt>
                <dd>{detail.tribe ? `${detail.tribe.name.toUpperCase()} (${detail.tribe.members})` : '—'}</dd>
              </dl>
              <Bar label={t('person.hunger')} v={detail.hunger} color={RED_2} invert />
              <Bar label={t('person.thirst')} v={detail.thirst} color={BLUE_2} invert />
              <Bar label={t('person.energy')} v={detail.energy} color={GREEN_2} />
              <Bar label={t('person.health')} v={detail.health} color={GREEN_2} />
              {(detail.infected || detail.teacher) && (
                <div style={{ display: 'flex', gap: 6 }}>
                  {detail.infected && <span className="px-chip" style={{ color: 'var(--px-purple-2)' }}>{t('person.infected')}</span>}
                  {detail.teacher && <span className="px-chip" style={{ color: 'var(--px-gold)' }}>{t('person.teacher')}</span>}
                </div>
              )}
            </>
          )}

          {tab === 'brain' && (
            <>
              <div className="px-sub">{t('person.obs')}</div>
              <ObsGrid obs={detail.obs} zh={zh} />
              <div className="px-sub" style={{ marginTop: 6 }}>{t('person.policy')}</div>
              <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
                {detail.probs.map((p, i) => (
                  <div key={i} style={{ display: 'flex', alignItems: 'center', gap: 6, fontSize: 10 }}>
                    <span style={{ width: 44, color: i === detail.act ? GOLD : 'var(--px-paper-2)' }}>
                      {zh ? ACTION_ZH[i] : ['rest', 'eat', 'drink', 'move N', 'move S', 'move E', 'move W'][i]}
                    </span>
                    <div className="px-bar" style={{ flex: 1 }}>
                      <i style={{ width: `${p * 100}%`, background: i === detail.act ? GOLD : BRASS }} />
                    </div>
                    <span style={{ width: 36, textAlign: 'right', color: 'var(--px-gold)' }}>{p.toFixed(2)}</span>
                  </div>
                ))}
              </div>
              <dl className="kv" style={{ marginTop: 6 }}>
                <dt>{t('person.value')}</dt>
                <dd style={{ color: detail.value >= 0 ? GREEN_2 : RED_2 }}>{detail.value.toFixed(3)}</dd>
                <dt>{t('person.wmErr')}</dt>
                <dd>{detail.wmErr.toFixed(4)}</dd>
              </dl>
              <div className="px-sub" style={{ marginTop: 4 }}>{t('person.policyW')}</div>
              <PolicyHeatmap w={detail.policyW} />
            </>
          )}

          {tab === 'words' && (
            <>
              {detail.words.length === 0 ? (
                <div className="px-sub">{t('lang.empty')}</div>
              ) : (
                <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6 }}>
                  {detail.words.map((w) => (
                    <span key={w.c} className="px-chip">
                      <span className="u">{zh ? w.c : w.c}</span> <b>{w.w}</b>
                    </span>
                  ))}
                </div>
              )}
              <div className="px-sub">{t('lang.concepts')}</div>
              <div style={{ display: 'flex', flexWrap: 'wrap', gap: 4 }}>
                {detail.obs.slice(0, 0).map(() => null)}
                {['water', 'food', 'fire', 'danger', 'home', 'person', 'child', 'group', 'help', 'go', 'come', 'good', 'bad', 'big', 'small', 'cold', 'hot', 'tool', 'give', 'take', 'sleep', 'god', 'death', 'friend'].map((c) => (
                  <span key={c} className="px-sub" style={{ padding: '2px 4px' }}>
                    {conceptName(c)}
                  </span>
                ))}
              </div>
            </>
          )}
        </div>

        <div style={{ display: 'flex', gap: 6 }}>
          <button className="px-btn gold" onClick={() => onFocus(detail.x, detail.y)}>
            ⌖
          </button>
          <button className="px-btn" onClick={onBless}>
            <span style={{ color: 'var(--px-gold)' }}>+</span> {t('person.bless')}
          </button>
          <button className="px-btn" onClick={onTeach}>
            <span style={{ color: 'var(--px-blue-2)' }}>✦</span> {t('person.teach')}
          </button>
        </div>
      </div>
    </div>
  )
}

function Bar({ label, v, color, invert }: { label: string; v: number; color: string; invert?: boolean }) {
  return (
    <div>
      <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 10, marginBottom: 2 }}>
        <span className="px-sub">{label}</span>
        <span style={{ color: invert ? (v > 0.7 ? RED_2 : 'var(--px-paper)') : v < 0.3 ? RED_2 : 'var(--px-paper)' }}>
          {(v * 100).toFixed(0)}%
        </span>
      </div>
      <div className="px-bar">
        <i style={{ width: `${Math.max(2, v * 100)}%`, background: color }} />
      </div>
    </div>
  )
}

function ObsGrid({ obs, zh }: { obs: number[]; zh: boolean }) {
  return (
    <div style={{ display: 'grid', gridTemplateColumns: 'repeat(4, 1fr)', gap: 4 }}>
      {obs.map((v, i) => {
        const mag = Math.min(1, Math.abs(v))
        const positive = v >= 0
        return (
          <div key={i} className="px-inset" style={{ padding: '3px 4px' }}>
            <div className="px-sub" style={{ fontSize: 8 }}>
              {zh ? OBS_ZH[i] : `o${i}`}
            </div>
            <div
              style={{
                height: 4,
                background: positive ? `rgba(164,196,106,${0.25 + mag * 0.75})` : `rgba(232,121,106,${0.25 + mag * 0.75})`,
              }}
            />
            <div style={{ fontSize: 8, color: 'var(--px-gold)' }}>{v.toFixed(2)}</div>
          </div>
        )
      })}
    </div>
  )
}

function PolicyHeatmap({ w }: { w: number[][] }) {
  // w: [7][12] policy-head weights
  const canvasRef = useRef<HTMLCanvasElement | null>(null)
  useEffect(() => {
    const cv = canvasRef.current!
    const ctx = cv.getContext('2d')!
    cv.width = 12 * 10
    cv.height = 7 * 10
    let max = 0.0001
    w.forEach((row) => row.forEach((v) => (max = Math.max(max, Math.abs(v)))))
    for (let a = 0; a < 7; a++) {
      for (let i = 0; i < 12; i++) {
        const v = w[a][i] / max
        ctx.fillStyle = v >= 0 ? `rgba(164,196,106,${0.15 + Math.abs(v) * 0.85})` : `rgba(232,121,106,${0.15 + Math.abs(v) * 0.85})`
        ctx.fillRect(i * 10, a * 10, 10, 10)
      }
    }
  }, [w])
  return <canvas ref={canvasRef} style={{ width: '100%', imageRendering: 'pixelated', border: '2px solid var(--px-ink)' }} />
}
