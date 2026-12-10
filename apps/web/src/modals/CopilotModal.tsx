// Research copilot modal: insight feed + local/LLM question answering.

import { useState } from 'react'
import Modal from './Modal'
import { t, currentLang } from '../i18n'
import { analyze, answer, askLlm, type StatsSnapshot, type Insight } from '../ui/copilot'
import type { FrameView } from '../engine/frame'

interface Props {
  stats: StatsSnapshot | null
  frame: FrameView | null
  onClose(): void
}

export default function CopilotModal({ stats, frame, onClose }: Props) {
  const [feed, setFeed] = useState<Insight[] | null>(null)
  const [chat, setChat] = useState<{ q: string; a: string }[]>([])
  const [question, setQuestion] = useState('')
  const [endpoint, setEndpoint] = useState('')
  const zh = currentLang() === 'zh'

  const refresh = () => {
    if (!stats) return
    setFeed(analyze(stats, zh))
  }

  const ask = async () => {
    const q = question.trim()
    if (!q || !stats) return
    setQuestion('')
    const local = answer(q, stats, zh)
    setChat((c) => [...c, { q, a: local }])
    const llm = await askLlm(endpoint, q, frame, stats)
    if (llm) {
      setChat((c) => {
        const copy = [...c]
        const last = copy[copy.length - 1]
        if (last && last.q === q) last.a = `${llm}\n\n(backend)` 
        return copy
      })
    }
  }

  return (
    <Modal title={t('copilot.title')} onClose={onClose} wide>
      <div style={{ display: 'flex', gap: 8, marginBottom: 10 }}>
        <button className="px-btn gold" onClick={refresh}>
          ⟳ {t('copilot.refresh')}
        </button>
        <span className="px-sub" style={{ alignSelf: 'center' }}>
          tick {stats?.tick ?? 0}
        </span>
      </div>

      <div className="copilot-feed">
        {feed === null && <div className="px-sub">{t('copilot.empty')}</div>}
        {feed?.map((ins, i) => (
          <div
            key={i}
            className="px-inset copilot-msg hint"
            style={{
              borderColor: ins.kind === 'risk' ? 'var(--px-red)' : undefined,
            }}
          >
            {ins.kind === 'risk' ? '⚠ ' : ins.kind === 'milestone' ? '★ ' : ins.kind === 'learn' ? '∑ ' : ins.kind === 'question' ? '? ' : '↗ '}
            {ins.text}
            {ins.suggestion && (
              <div style={{ marginTop: 6, color: 'var(--px-gold)' }}>
                → {t(`god.${ins.suggestion.tool}`)}: {ins.suggestion.why}
              </div>
            )}
          </div>
        ))}

        {chat.map((m, i) => (
          <div key={i} style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
            <div className="px-chip" style={{ alignSelf: 'flex-end' }}>
              <b>{m.q}</b>
            </div>
            <div className="px-inset copilot-msg hint" style={{ whiteSpace: 'pre-wrap' }}>
              {m.a}
            </div>
          </div>
        ))}
      </div>

      <div style={{ display: 'flex', gap: 6 }}>
        <input
          className="px-input"
          placeholder={t('copilot.ask')}
          value={question}
          onChange={(e) => setQuestion(e.target.value)}
          onKeyDown={(e) => e.key === 'Enter' && ask()}
        />
        <button className="px-btn gold" onClick={ask}>
          {t('copilot.send')}
        </button>
      </div>

      <div>
        <div className="px-sub">{t('copilot.backend')}</div>
        <input
          className="px-input"
          placeholder="https://…/v1/chat/completions"
          value={endpoint}
          onChange={(e) => setEndpoint(e.target.value)}
        />
        <div className="px-sub" style={{ marginTop: 4 }}>{t('copilot.backendHint')}</div>
      </div>
    </Modal>
  )
}
