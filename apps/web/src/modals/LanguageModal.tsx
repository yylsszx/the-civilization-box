// Language modal: per-tribe lexicons over the 24 innate concepts, plus the
// dialect-distance matrix (real edit+vector distance from the engine).

import Modal from './Modal'
import { t, conceptName, currentLang } from '../i18n'
import type { StatsSnapshot } from '../ui/copilot'
import { tribeColor } from '../render/palette'

interface Props {
  stats: StatsSnapshot | null
  onClose(): void
}

export default function LanguageModal({ stats, onClose }: Props) {
  const s = stats
  const zh = currentLang() === 'zh'
  return (
    <Modal title={t('lang.title')} onClose={onClose} wide>
      {!s || s.tribeList.length === 0 ? (
        <div className="px-sub" style={{ lineHeight: 2 }}>{t('lang.empty')}</div>
      ) : (
        <>
          <div className="px-sub" style={{ marginBottom: 10 }}>{t('lang.concepts')}</div>
          <div style={{ overflowX: 'auto' }}>
            <table className="table">
              <thead>
                <tr>
                  <th>tribe</th>
                  {Array.from({ length: 24 }, (_, i) => (
                    <th key={i} style={{ fontSize: 9 }}>
                      {conceptName(ALL_CONCEPTS[i])}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {s.tribeList.map((tr) => (
                  <tr key={tr.id}>
                    <td style={{ color: tribeColor(tr.color), whiteSpace: 'nowrap' }}>
                      <i style={{ width: 8, height: 8, background: tribeColor(tr.color), display: 'inline-block', marginRight: 4 }} />
                      {tr.name.toUpperCase()}
                    </td>
                    {Array.from({ length: 24 }, (_, i) => {
                      const word = tr.lex.find((w) => w.c === ALL_CONCEPTS[i])
                      return (
                        <td key={i} style={{ color: word ? 'var(--px-gold)' : 'rgba(196,180,144,0.25)' }}>
                          {word ? word.w : '·'}
                        </td>
                      )
                    })}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          {s.dist.length > 1 && (
            <section style={{ marginTop: 16 }}>
              <div className="px-sub" style={{ marginBottom: 8 }}>{t('lang.dialects')}</div>
              <table className="table" style={{ width: 'auto', minWidth: 300 }}>
                <thead>
                  <tr>
                    <th />
                    {s.dist.map((_, i) => (
                      <th key={i}>{s.tribeList[i]?.name.toUpperCase().slice(0, 4)}</th>
                    ))}
                  </tr>
                </thead>
                <tbody>
                  {s.dist.map((row, a) => (
                    <tr key={a}>
                      <td style={{ color: tribeColor(s.tribeList[a].color) }}>
                        {s.tribeList[a].name.toUpperCase().slice(0, 4)}
                      </td>
                      {row.map((v, b) => (
                        <td
                          key={b}
                          style={{
                            background: `hsla(${v > 0.6 ? 8 : v > 0.35 ? 38 : 100}, ${30 + v * 50}%, ${8 + (1 - v) * 18}%, 1)`,
                            color: v > 0.5 ? 'var(--px-red-2)' : v > 0.25 ? 'var(--px-gold)' : 'var(--px-green-2)',
                          }}
                        >
                          {v.toFixed(2)}
                        </td>
                      ))}
                    </tr>
                  ))}
                </tbody>
              </table>
              <div className="px-sub" style={{ marginTop: 6, lineHeight: 1.8 }}>
                {zh
                  ? '距离 >0.62 的相邻部落更可能爆发战争；<0.45 的部落能通过共振结成文明。绿=亲近，红=疏远。'
                  : 'Neighbouring tribes above 0.62 tend to war; below 0.45 they resonate into civilizations. Green=close, red=apart.'}
              </div>
            </section>
          )}

          <div className="px-sub" style={{ marginTop: 12 }}>
            {t('lang.borrowed')}: <b style={{ color: 'var(--px-gold)' }}>{s?.wordsBorrowed ?? 0}</b>
          </div>
        </>
      )}
    </Modal>
  )
}

const ALL_CONCEPTS = [
  'water', 'food', 'fire', 'danger', 'home', 'person', 'child', 'group', 'help', 'go', 'come',
  'good', 'bad', 'big', 'small', 'cold', 'hot', 'tool', 'give', 'take', 'sleep', 'god', 'death',
  'friend',
]
