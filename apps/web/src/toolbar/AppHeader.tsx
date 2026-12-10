// Top bar: logo, live stat chips, modal buttons, save/load, language.

import PixelIcon from '../ui/PixelIcon'
import { t, currentLang, setLang, eraName } from '../i18n'
import { fmtTick } from '../state'
import type { FrameView } from '../engine/frame'

interface Props {
  frame: FrameView | null
  speedIdx: number
  playing: boolean
  onSave(): void
  onLoad(): void
  saveState: string
  onModal(m: 'stats' | 'society' | 'language' | 'network' | 'copilot'): void
  onPhoto(): void
}

export default function AppHeader({
  frame,
  speedIdx,
  playing,
  onSave,
  onLoad,
  saveState,
  onModal,
  onPhoto,
}: Props) {
  const lang = currentLang()
  return (
    <header className="app-header px-panel">
      <div className="logo px-notch" style={{ background: 'var(--px-ink-2)', padding: '6px 12px 6px 8px', display: 'flex', alignItems: 'center', gap: 8 }}>
        <PixelIcon name="god" scale={2} color="#e8c56a" />
        <div>
          <div className="px-title">{t('app.title')}</div>
          <div className="px-sub">{t('app.tagline')}</div>
        </div>
      </div>

      <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', flex: 1 }}>
        <span className="px-chip">
          <span className="u">{t('header.pop')}</span>
          <b>{frame ? frame.pop : '-'}</b>
        </span>
        <span className="px-chip">
          <span className="u">{t('header.tick')}</span>
          <b>{frame ? fmtTick(frame.tick) : '-'}</b>
        </span>
        <span className="px-chip" title={t('header.reward')}>
          <span className="u">r</span>
          <b style={{ color: frame && frame.meanReward >= 0 ? 'var(--px-green-2)' : 'var(--px-red-2)' }}>
            {frame ? frame.meanReward.toFixed(3) : '-'}
          </b>
        </span>
        <span className="px-chip" title={t('header.wm')}>
          <span className="u">wm</span>
          <b>{frame ? frame.meanWm.toFixed(3) : '-'}</b>
        </span>
        <span className="px-chip" title={t('header.phi')}>
          <span className="u">φ</span>
          <b>{frame ? frame.phi.toFixed(3) : '-'}</b>
        </span>
        <span className="px-chip">
          <span className="u">{t('header.era')}</span>
          <b>{frame ? eraName(frame.eraMax) : '-'}</b>
        </span>
        <span className="px-chip">
          <span className="u">{t('header.tribes')}</span>
          <b>{frame ? frame.tribes.length : 0}</b>
          <span className="u">/</span>
          <span className="u">{t('header.civs')}</span>
          <b>{frame ? frame.civs.length : 0}</b>
        </span>
        <span className="px-chip" title={t('header.speed')}>
          <span className="u">{playing ? `${[0.25, 1, 4, 20, 100, 500, 2500, 5000][speedIdx]}×` : t('header.paused')}</span>
          <b>{playing ? '▶' : '‖'}</b>
        </span>
      </div>

      <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
        <button className="px-btn" onClick={() => onModal('stats')}>
          <PixelIcon name="stats" color="#e8c56a" /> {t('menu.stats')}
        </button>
        <button className="px-btn" onClick={() => onModal('society')}>
          <PixelIcon name="society" color="#e8c56a" /> {t('menu.society')}
        </button>
        <button className="px-btn" onClick={() => onModal('language')}>
          <PixelIcon name="lang" color="#e8c56a" /> {t('menu.language')}
        </button>
        <button className="px-btn" onClick={() => onModal('network')}>
          <PixelIcon name="net" color="#e8c56a" /> {t('menu.network')}
        </button>
        <button className="px-btn" onClick={() => onModal('copilot')}>
          <PixelIcon name="copilot" color="#a4c46a" /> {t('menu.copilot')}
        </button>
        <button className="px-btn" onClick={onSave} title="Ctrl+S">
          <PixelIcon name="save" /> {t('menu.save')}
        </button>
        <button className="px-btn" onClick={onLoad}>
          <PixelIcon name="load" /> {t('menu.load')}
        </button>
        <button className="px-btn" onClick={onPhoto} title="P">
          <PixelIcon name="camera" />
        </button>
        <button
          className="px-btn"
          onClick={() => {
            setLang(lang === 'zh' ? 'en' : 'zh')
            location.reload()
          }}
          title="language"
        >
          <PixelIcon name={lang === 'zh' ? 'zh' : 'en'} />
        </button>
      </div>

      {saveState && (
        <span className="px-chip" style={{ color: 'var(--px-green-2)' }}>
          <span className="blink">●</span> {saveState}
        </span>
      )}
    </header>
  )
}
