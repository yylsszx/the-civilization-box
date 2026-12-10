// Chronicle panel: the last 64 events with per-kind filters.

import { useMemo, useState } from 'react'
import { t } from '../i18n'
import { EVENT_KEYS, EVENT_COLORS } from '../state'
import type { FrameView } from '../engine/frame'

interface Props {
  frame: FrameView | null
}

export default function EventLog({ frame }: Props) {
  const [hidden, setHidden] = useState<Set<number>>(new Set())

  const events = useMemo(() => {
    if (!frame) return []
    return frame.events.slice().reverse()
  }, [frame])

  const visible = events.filter((e) => !hidden.has(e.kind))

  return (
    <div className="px-panel event-log px-notch" style={{ minHeight: 150 }}>
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', padding: '6px 8px' }}>
        <span className="px-title">{t('events.title')}</span>
        <span className="px-sub" style={{ display: 'flex', alignItems: 'center', gap: 4 }}>
          <span className="pulse-dot" /> {visible.length}
        </span>
      </div>
      <div className="event-filters">
        {EVENT_KEYS.map((key, i) => (
          <button
            key={key}
            className={`px-btn ${hidden.has(i) ? '' : 'on'}`}
            style={{
              fontSize: 9,
              padding: '2px 4px',
              color: hidden.has(i) ? undefined : EVENT_COLORS[i],
            }}
            onClick={() => {
              const next = new Set(hidden)
              if (next.has(i)) next.delete(i)
              else next.add(i)
              setHidden(next)
            }}
            title={t(key)}
          >
            {t(key)}
          </button>
        ))}
      </div>
      <div className="event-list px-inset">
        {visible.length === 0 && <div className="px-sub">…</div>}
        {visible.map((e, i) => (
          <div className="event-row" key={`${e.tick}-${i}`}>
            <span className="t">{e.tick}</span>
            <span style={{ color: EVENT_COLORS[e.kind % EVENT_COLORS.length] }}>■</span>
            <span>{describeEvent(e)}</span>
          </div>
        ))}
      </div>
    </div>
  )
}

function describeEvent(e: { tick: number; kind: number; x: number; y: number; subject: number; object: number }): string {
  const kind = e.kind
  switch (kind) {
    case 0:
      return `#${e.subject} → #${e.object}`
    case 1:
      return e.object === 1 ? `#${e.subject}` : `#${e.subject}`
    case 2:
      return `「${e.subject}」`
    case 3:
      return `#${e.subject} → 「${e.object}」`
    case 4:
      return `◆${e.subject}`
    case 5:
      return `→ ${eraNameById(e.object)}`
    case 6:
      return `T+${e.object}`
    case 7:
      return `#${e.subject} ← #${e.object}`
    case 8:
      return `「${e.subject}」⚔「${e.object}」`
    case 9:
      return `「${e.subject}」⇔「${e.object}」`
    case 10:
      return `★ ${e.subject}`
    case 11:
      return `✝ ${e.subject}`
    case 12:
      return `+${e.subject}`
    case 13:
      return `×${e.subject}`
    case 14:
      return `# ${e.subject}${e.object ? ` (${e.object})` : ''}`
    default:
      return t(EVENT_KEYS[kind] ?? 'events.all')
  }
}

function eraNameById(i: number): string {
  const names = ['PreStone', 'OldStone', 'NewStone', 'Chalco', 'EarlyBronze', 'LateBronze', 'EarlyIron', 'LateIron', 'Classical', 'PostClassical', 'Medieval', 'LateMedieval', 'Renaissance', 'EarlyModern', 'Industrial', 'Electric', 'Atomic', 'Information', 'PostHuman', 'Omega']
  return names[i] ?? String(i)
}
