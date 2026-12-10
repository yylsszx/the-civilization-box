// Society modal: civilizations -> tribes -> settlements with live links.

import Modal from './Modal'
import { t, eraName } from '../i18n'
import type { StatsSnapshot } from '../ui/copilot'
import { tribeColor } from '../render/palette'
import { techName } from '../i18n'

interface Props {
  stats: StatsSnapshot | null
  frame: { settlements: { id: number; x: number; y: number; population: number; activity: number; links: { tribe: number; strength: number }[] }[] } | null
  onClose(): void
  onFocus(x: number, y: number): void
}

export default function SocietyModal({ stats, frame, onClose, onFocus }: Props) {
  const s = stats
  return (
    <Modal title={t('society.title')} onClose={onClose} wide>
      {!s || s.tribeList.length === 0 ? (
        <div className="px-sub" style={{ lineHeight: 2 }}>{t('society.empty')}</div>
      ) : (
        <>
          {s.civList.length > 0 && (
            <section style={{ marginBottom: 16 }}>
              <div className="px-sub" style={{ marginBottom: 8 }}>{t('society.civ')}</div>
              <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(240px, 1fr))', gap: 10 }}>
                {s.civList.map((c) => (
                  <div key={c.id} className="px-inset" style={{ padding: 10 }}>
                    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'baseline' }}>
                      <b style={{ color: 'var(--px-gold)' }}>{c.name.toUpperCase()}</b>
                      <span className="px-sub">{eraName(c.era)}</span>
                    </div>
                    <div className="px-sub" style={{ margin: '6px 0', lineHeight: 1.8 }}>
                      {c.techNames.map((n) => techName(n)).join(' · ') || '—'}
                    </div>
                    <dl className="kv">
                      <dt>{t('society.research')}</dt><dd>{c.research.toFixed(1)}</dd>
                      <dt>{t('society.tribe')}</dt><dd>{c.tribes}</dd>
                      <dt>{t('society.techs')}</dt><dd>{c.techs}/24</dd>
                    </dl>
                  </div>
                ))}
              </div>
            </section>
          )}

          <section>
            <div className="px-sub" style={{ marginBottom: 8 }}>{t('society.tribe')}</div>
            <table className="table">
              <thead>
                <tr>
                  <th />
                  <th>name</th>
                  <th>{t('society.members')}</th>
                  <th>{t('society.words')}</th>
                  <th>{t('society.civ')}</th>
                  <th>shaping</th>
                  <th>obs(h, t, e, h)</th>
                </tr>
              </thead>
              <tbody>
                {s.tribeList.map((tr) => (
                  <tr key={tr.id}>
                    <td>
                      <i style={{ width: 10, height: 10, background: tribeColor(tr.color), display: 'inline-block' }} />
                    </td>
                    <td>
                      <button className="px-btn" style={{ padding: '2px 6px' }} onClick={() => onFocus(tr.home.x, tr.home.y)}>
                        {tr.name.toUpperCase()} ⌖
                      </button>
                    </td>
                    <td>{tr.members}</td>
                    <td>{tr.words}</td>
                    <td>{tr.civ ? `★${tr.civ}` : '—'}</td>
                    <td>{tr.shaping.map((v) => v.toFixed(1)).join(',')}</td>
                    <td className="px-sub">
                      {tr.obs.slice(0, 4).map((v) => v.toFixed(2)).join(' ')}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </section>

          {frame && frame.settlements.length > 0 && (
            <section style={{ marginTop: 14 }}>
              <div className="px-sub" style={{ marginBottom: 8 }}>{t('society.settlement')}</div>
              <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}>
                {frame.settlements.map((st) => (
                  <button key={st.id} className="px-btn" onClick={() => onFocus(st.x, st.y)}>
                    ◆#{st.id} · {st.population} · act {(st.activity * 100).toFixed(0)}% · {st.links.length} ⇄ ⌖
                  </button>
                ))}
              </div>
            </section>
          )}
        </>
      )}
    </Modal>
  )
}
