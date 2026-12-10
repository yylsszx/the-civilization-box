// The right-side sandbox rail: six tabs - time, gods, view, society, tongue,
// system.

import { useState } from 'react'
import PixelIcon from '../ui/PixelIcon'
import { t, eraName } from '../i18n'
import {
  SPEED_STEPS,
  LAYER_IDS,
  LAYER_I18N,
  GOD_IDS,
  type GodId,
  type Layers,
  type LayerId,
} from '../state'
import type { FrameView } from '../engine/frame'
import { tribeColor } from '../render/palette'
import type { IconName } from '../ui/PixelIcon'

const GOD_ICONS: Record<GodId, IconName> = {
  bless: 'bless', curse: 'curse', teach: 'teach', meteor: 'meteor', rain: 'rain',
  food: 'food', terraform: 'terraform', forest: 'forest', erase: 'erase',
  plague: 'plague', spawn: 'spawn', genesis: 'genesis',
}

const GOD_COLORS: Record<GodId, string> = {
  bless: '#e8c56a', curse: '#e8796a', teach: '#86b4d8', meteor: '#e8796a',
  rain: '#86b4d8', food: '#a4c46a', terraform: '#d4af78', forest: '#7a9a4a',
  erase: '#c0563e', plague: '#b094d8', spawn: '#f6e3a1', genesis: '#d8b070',
}

type Tab = 'time' | 'god' | 'view' | 'society' | 'lang' | 'system'

interface Props {
  frame: FrameView | null
  playing: boolean
  speedIdx: number
  selectedTool: GodId | null
  brush: number
  layers: Layers
  autosave: boolean
  seed: number
  onPlayPause(): void
  onSpeed(idx: number): void
  onStep(): void
  onTool(tool: GodId | null): void
  onBrush(r: number): void
  onLayer(id: LayerId, v: boolean): void
  onAutosave(v: boolean): void
  onNewWorld(seed: number): void
  onReset(): void
  onFocus(x: number, y: number): void
}

export default function SandboxToolbar(props: Props) {
  const { frame } = props
  const [tab, setTab] = useState<Tab>('time')
  const [seedInput, setSeedInput] = useState(String(props.seed))

  const tabs: { id: Tab; label: string; icon: IconName }[] = [
    { id: 'time', label: t('tab.time'), icon: 'forward' },
    { id: 'god', label: t('tab.god'), icon: 'god' },
    { id: 'view', label: t('tab.view'), icon: 'net' },
    { id: 'society', label: t('tab.society'), icon: 'society' },
    { id: 'lang', label: t('tab.lang'), icon: 'lang' },
    { id: 'system', label: t('tab.system'), icon: 'seed' },
  ]

  return (
    <div className="side-rail">
      <div className="px-tabs">
        {tabs.map((tb) => (
          <button
            key={tb.id}
            className={`px-btn ${tab === tb.id ? 'on' : ''}`}
            onClick={() => setTab(tb.id)}
          >
            <PixelIcon name={tb.icon} scale={2} color={tab === tb.id ? '#14100b' : '#e8dcc0'} />
            <span>{tb.label}</span>
          </button>
        ))}
      </div>

      {tab === 'time' && (
        <div className="px-panel px-notch" style={{ padding: 10, display: 'flex', flexDirection: 'column', gap: 10 }}>
          <div className="px-title">{t('tab.time')}</div>
          <div style={{ display: 'flex', gap: 6 }}>
            <button className={`px-btn gold ${props.playing ? '' : 'on'}`} onClick={props.onPlayPause} style={{ flex: 1, justifyContent: 'center' }}>
              <PixelIcon name={props.playing ? 'pause' : 'play'} scale={2} color="#14100b" />
              {props.playing ? t('time.pause') : t('time.play')}
            </button>
            <button className="px-btn" onClick={props.onStep}>
              +100
            </button>
          </div>
          <div className="px-sub">{t('time.speed')}</div>
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(4, 1fr)', gap: 4 }}>
            {SPEED_STEPS.map((s, i) => (
              <button
                key={i}
                className={`px-btn ${props.speedIdx === i ? 'on' : ''}`}
                style={{ justifyContent: 'center', padding: '4px 2px', fontSize: 10 }}
                onClick={() => props.onSpeed(i)}
              >
                {s < 1 ? '¼×' : `${s}×`}
              </button>
            ))}
          </div>
          <div className="px-sub" style={{ lineHeight: 1.7 }}>{t('time.speedNote')}</div>
          <dl className="kv">
            <dt>{t('header.tick')}</dt>
            <dd>{frame ? frame.tick : 0}</dd>
            <dt>{t('stats.births')}</dt>
            <dd>{frame ? frame.totalBirths : 0}</dd>
            <dt>{t('stats.deaths')}</dt>
            <dd>{frame ? frame.totalDeaths : 0}</dd>
            <dt>{t('stats.wars')}</dt>
            <dd>{frame ? frame.wars : 0}</dd>
          </dl>
        </div>
      )}

      {tab === 'god' && (
        <div className="px-panel px-notch" style={{ padding: 10, display: 'flex', flexDirection: 'column', gap: 10 }}>
          <div className="px-title">{t('god.title')}</div>
          <div className="px-sub" style={{ lineHeight: 1.6 }}>{t('god.hint')}</div>
          <div className="tool-grid">
            {GOD_IDS.map((g) => (
              <button
                key={g}
                className={`px-btn ${props.selectedTool === g ? 'on' : ''}`}
                onClick={() => props.onTool(props.selectedTool === g ? null : g)}
                title={t(`god.desc.${g}`)}
              >
                <PixelIcon name={GOD_ICONS[g]} scale={2} color={props.selectedTool === g ? '#14100b' : GOD_COLORS[g]} />
                <span>{t(`god.${g}`)}</span>
              </button>
            ))}
          </div>
          <div className="px-sub">{t('god.radius')}: {props.brush}</div>
          <input
            type="range"
            className="px-range"
            min={1}
            max={30}
            value={props.brush}
            onChange={(e) => props.onBrush(Number(e.target.value))}
          />
          {props.selectedTool && (
            <div className="px-inset" style={{ padding: 8, fontSize: 10, lineHeight: 1.7, color: 'var(--px-paper-2)' }}>
              <b style={{ color: 'var(--px-gold)' }}>{t(`god.${props.selectedTool}`)}</b>
              {' '}{t(`god.desc.${props.selectedTool}`)}
            </div>
          )}
        </div>
      )}

      {tab === 'view' && (
        <div className="px-panel px-notch" style={{ padding: 10 }}>
          <div className="px-title" style={{ marginBottom: 8 }}>{t('view.title')}</div>
          {LAYER_IDS.map((id) => (
            <label className="layer-row" key={id}>
              <input
                type="checkbox"
                checked={props.layers[id]}
                onChange={(e) => props.onLayer(id, e.target.checked)}
                style={{ accentColor: '#b08d57', width: 14, height: 14 }}
              />
              <span style={{ color: props.layers[id] ? 'var(--px-gold)' : 'var(--px-paper-2)' }}>
                {t(LAYER_I18N[id])}
              </span>
            </label>
          ))}
        </div>
      )}

      {tab === 'society' && (
        <div className="px-panel px-notch" style={{ padding: 10, display: 'flex', flexDirection: 'column', gap: 8, minHeight: 0 }}>
          <div className="px-title">{t('society.title')}</div>
          {!frame || frame.tribes.length === 0 ? (
            <div className="px-sub" style={{ lineHeight: 1.8 }}>{t('society.empty')}</div>
          ) : (
            <div style={{ overflowY: 'auto', display: 'flex', flexDirection: 'column', gap: 6 }}>
              {frame.civs.map((c) => (
                <div key={c.id} className="px-inset" style={{ padding: 8 }}>
                  <div style={{ display: 'flex', justifyContent: 'space-between' }}>
                    <b style={{ color: 'var(--px-gold)' }}>{c.name.toUpperCase()}</b>
                    <span className="px-sub">{t('society.era')}: {eraName(c.era)}</span>
                  </div>
                  <div className="px-sub">
                    {t('society.techs')}: {c.techs.toString(2).split('').filter((x) => x === '1').length} ·{' '}
                    {t('society.research')}: {c.research.toFixed(1)}
                  </div>
                </div>
              ))}
              {frame.tribes.map((tr) => (
                <button
                  key={tr.id}
                  className="px-btn"
                  style={{ justifyContent: 'space-between', textAlign: 'left' }}
                  onClick={() => props.onFocus(tr.homeX, tr.homeY)}
                >
                  <span style={{ display: 'flex', gap: 6, alignItems: 'center' }}>
                    <i style={{ width: 8, height: 8, background: tribeColor(tr.color), display: 'inline-block' }} />
                    {tr.name.toUpperCase()}
                  </span>
                  <span className="px-sub">
                    {tr.members}·{t('society.words').slice(0, 1)}{tr.words}
                  </span>
                </button>
              ))}
              {frame.settlements.map((s) => (
                <div key={s.id} className="px-sub" style={{ padding: '4px 8px' }}>
                  ◆ {t('society.settlement')} #{s.id} · {s.population}
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      {tab === 'lang' && (
        <div className="px-panel px-notch" style={{ padding: 10 }}>
          <div className="px-title" style={{ marginBottom: 8 }}>{t('lang.title')}</div>
          <div className="px-sub" style={{ marginBottom: 10 }}>{t('lang.concepts')}</div>
          {frame && frame.tribes.length > 0 ? (
            <div className="px-inset" style={{ padding: 8, display: 'flex', flexWrap: 'wrap', gap: 6, maxHeight: 200, overflowY: 'auto' }}>
              {frame.tribes.slice(0, 6).map((tr) => (
                <span key={tr.id} className="px-chip" style={{ color: tribeColor(tr.color) }}>
                  {tr.name.toUpperCase()}·{t('society.words').slice(0, 1)}
                  <b style={{ color: tribeColor(tr.color) }}>{tr.words}</b>
                </span>
              ))}
            </div>
          ) : (
            <div className="px-sub">{t('lang.empty')}</div>
          )}
          <div style={{ marginTop: 10, display: 'flex', gap: 6 }}>
            <button className="px-btn gold" onClick={() => window.dispatchEvent(new CustomEvent('civ-open-language'))}>
              <PixelIcon name="lang" color="#14100b" scale={2} /> {t('menu.language')}
            </button>
          </div>
        </div>
      )}

      {tab === 'system' && (
        <div className="px-panel px-notch" style={{ padding: 10, display: 'flex', flexDirection: 'column', gap: 10 }}>
          <div className="px-title">{t('system.title')}</div>
          <div className="px-sub">{t('system.seed')}</div>
          <div style={{ display: 'flex', gap: 6 }}>
            <input
              className="px-input"
              type="number"
              value={seedInput}
              onChange={(e) => setSeedInput(e.target.value)}
            />
            <button
              className="px-btn gold"
              onClick={() => props.onNewWorld(Number(seedInput) || Math.floor(Math.random() * 99999))}
            >
              <PixelIcon name="seed" color="#14100b" scale={2} />
            </button>
          </div>
          <label className="layer-row">
            <input
              type="checkbox"
              checked={props.autosave}
              onChange={(e) => props.onAutosave(e.target.checked)}
              style={{ accentColor: '#b08d57', width: 14, height: 14 }}
            />
            <span>{t('system.autosave')}</span>
          </label>
          <button className="px-btn danger" onClick={() => confirm(t('system.resetConfirm')) && props.onReset()}>
            {t('system.reset')}
          </button>
          <div className="px-sub" style={{ lineHeight: 1.9 }}>
            {t('system.aboutText')}
          </div>
          <a
            className="px-btn"
            href="https://github.com/yylsszx/the-civilization-box"
            target="_blank"
            rel="noreferrer"
          >
            GitHub ↗
          </a>
        </div>
      )}
    </div>
  )
}
