// App shell: engine lifecycle, the tick loop (rAF with a hidden-tab
// setInterval fallback), keyboard shortcuts, god tools, save/load, modals,
// photo mode and the welcome gate.

import { useCallback, useEffect, useRef, useState } from 'react'
import AppHeader from './toolbar/AppHeader'
import SandboxToolbar from './toolbar/SandboxToolbar'
import WorldMap from './render/WorldMap'
import EventLog from './panels/EventLog'
import PersonDrawer, { PersonDetail } from './panels/PersonDrawer'
import StatsModal from './modals/StatsModal'
import SocietyModal from './modals/SocietyModal'
import LanguageModal from './modals/LanguageModal'
import NetModal from './modals/NetModal'
import CopilotModal from './modals/CopilotModal'
import PixelIcon from './ui/PixelIcon'
import { Engine } from './engine/wasm'
import { decodeFrame, decodeTerrain, type FrameView, type TerrainView } from './engine/frame'
import { putSave, getSave, clearSaves } from './engine/persist'
import { t, currentLang } from './i18n'
import {
  BASE_TPS,
  SPEED_STEPS,
  DEFAULT_SPEED_IDX,
  DEFAULT_LAYERS,
  type Layers,
  type LayerId,
  type GodId,
} from './state'
import type { StatsSnapshot } from './ui/copilot'
import { GOLD } from './render/palette'

const GOD_TOOL_IDS: Record<GodId, number> = {
  bless: 0, curse: 1, teach: 2, meteor: 3, rain: 4, food: 5,
  terraform: 6, forest: 7, erase: 8, plague: 9, spawn: 10, genesis: 11,
}

type ModalId = 'stats' | 'society' | 'language' | 'network' | 'copilot' | null

export default function App() {
  const engineRef = useRef<Engine | null>(null)
  const frameRef = useRef<FrameView | null>(null)
  const terrainRef = useRef<TerrainView | null>(null)
  const layersRef = useRef<Layers>({ ...DEFAULT_LAYERS })
  const cameraRef = useRef({ x: 40, y: 40, zoom: 4 })
  const selectedRef = useRef(0)
  const armedToolRef = useRef<GodId | null>(null)
  const brushRef = useRef(6)
  const speedIdxRef = useRef(DEFAULT_SPEED_IDX)
  const playingRef = useRef(true)
  const lastTimeRef = useRef(0)
  const lastTickRef = useRef(0)
  const tpsRef = useRef(0)

  const [frame, setFrame] = useState<FrameView | null>(null)
  const [layers, setLayers] = useState<Layers>({ ...DEFAULT_LAYERS })
  const [speedIdx, setSpeedIdx] = useState(DEFAULT_SPEED_IDX)
  const [playing, setPlaying] = useState(true)
  const [selectedTool, setSelectedTool] = useState<GodId | null>(null)
  const [brush, setBrush] = useState(6)
  const [modal, setModal] = useState<ModalId>(null)
  const [stats, setStats] = useState<StatsSnapshot | null>(null)
  const [detail, setDetail] = useState<PersonDetail | null>(null)
  const [photo, setPhoto] = useState(false)
  const [saveState, setSaveState] = useState('')
  const [welcome, setWelcome] = useState(true)
  const [autosave, setAutosave] = useState(true)
  const [seed, setSeed] = useState(() => Math.floor(Math.random() * 99999))

  const refreshFrame = useCallback(() => {
    const e = engineRef.current
    if (!e) return
    try {
      const f = decodeFrame(e.frame())
      frameRef.current = f
      setFrame(f)
    } catch {
      // frame layout mismatch: skip this frame
    }
  }, [])

  const refreshStats = useCallback(() => {
    const e = engineRef.current
    if (!e) return
    try {
      setStats(JSON.parse(e.statsJson()))
    } catch {
      /* ignore */
    }
  }, [])

  const refreshDetail = useCallback((id: number) => {
    const e = engineRef.current
    if (!e) return
    try {
      const d = JSON.parse(e.detailJson(id))
      // a vanished agent returns {error:...}; close the drawer instead of
      // feeding a malformed person to the inspector
      if (typeof d?.id === 'number') setDetail(d)
      else {
        selectedRef.current = 0
        setDetail(null)
      }
    } catch {
      selectedRef.current = 0
      setDetail(null)
    }
  }, [])

  const fitCamera = useCallback(() => {
    const cv = document.querySelector('.map-wrap') as HTMLElement | null
    if (!cv) return
    const zoom = Math.min((cv.clientWidth - 24) / 320, (cv.clientHeight - 24) / 180)
    cameraRef.current = {
      zoom,
      x: (cv.clientWidth - 320 * zoom) / 2,
      y: (cv.clientHeight - 180 * zoom) / 2,
    }
  }, [])

  const bootEngine = useCallback(
    (newSeed: number, restore?: Uint8Array) => {
      engineRef.current?.free()
      engineRef.current = null
      const start = async () => {
        let e: Engine
        if (restore) {
          e = (await Engine.fromSave(restore))!
          if (!e) {
            e = await Engine.create(newSeed)
          }
        } else {
          e = await Engine.create(newSeed)
        }
        engineRef.current = e
        terrainRef.current = decodeTerrain(e.terrain())
        fitCamera()
        refreshFrame()
        refreshStats()
      }
      void start()
    },
    [fitCamera, refreshFrame, refreshStats],
  )

  // boot once
  useEffect(() => {
    setSeed((s) => s)
    bootEngine(seed)
    // try restoring the autosave on first visit
    void (async () => {
      const auto = await getSave('auto')
      if (auto) {
        // offer resume via welcome gate instead of overwriting
        setWelcome(true)
      }
    })()
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  // the tick loop: rAF when visible, setInterval fallback when hidden
  useEffect(() => {
    let running = true
    const loop = (ts: number) => {
      if (!running) return
      const dt = lastTimeRef.current ? (ts - lastTimeRef.current) / 1000 : 0.016
      lastTimeRef.current = ts
      const e = engineRef.current
      if (e && playingRef.current && !document.hidden) {
        const target = BASE_TPS * SPEED_STEPS[speedIdxRef.current]
        let want = Math.min(4000, Math.max(1, Math.floor(target * dt)))
        const budgetStart = performance.now()
        let done = 0
        while (want > 0 && performance.now() - budgetStart < 11) {
          const batch = Math.min(want, 64)
          e.tick(batch)
          done += batch
          want -= batch
        }
        if (done > 0) {
          const elapsed = Math.max(1, performance.now() - budgetStart) / 1000
          tpsRef.current = done / elapsed
          refreshFrame()
        }
      }
      requestAnimationFrame(loop)
    }
    requestAnimationFrame(loop)
    // hidden-tab fallback: browsers throttle rAF to ~0 in background tabs,
    // so the simulation keeps a slow heartbeat through setInterval.
    const fallback = setInterval(() => {
      const e = engineRef.current
      if (e && playingRef.current && document.hidden) {
        e.tick(BASE_TPS)
        refreshFrame()
      }
    }, 500)
    return () => {
      running = false
      clearInterval(fallback)
    }
  }, [refreshFrame])

  // stats polling
  useEffect(() => {
    const iv = setInterval(refreshStats, 3000)
    return () => clearInterval(iv)
  }, [refreshStats])

  // toolbar "tongue" tab opens the language modal
  useEffect(() => {
    const openLang = () => setModal('language')
    window.addEventListener('civ-open-language', openLang)
    return () => window.removeEventListener('civ-open-language', openLang)
  }, [])

  // detail polling while a person is selected
  useEffect(() => {
    if (!selectedRef.current) return
    const iv = setInterval(() => refreshDetail(selectedRef.current), 700)
    return () => clearInterval(iv)
  }, [detail?.id, refreshDetail])

  // autosave
  useEffect(() => {
    if (!autosave) return
    const iv = setInterval(() => {
      const e = engineRef.current
      if (!e) return
      const data = e.save()
      void putSave('auto', data, {
        tick: frameRef.current?.tick ?? 0,
        seed,
        fingerprint: String(e.fingerprint()),
      })
    }, 600_000)
    return () => clearInterval(iv)
  }, [autosave, seed])

  // keyboard
  useEffect(() => {
    const onKey = (ev: KeyboardEvent) => {
      const target = ev.target as HTMLElement
      if (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA') return
      if (ev.code === 'Space') {
        ev.preventDefault()
        togglePlay()
      } else if (ev.key === 'p' || ev.key === 'P') {
        setPhoto((p) => !p)
      } else if (ev.key === '/') {
        ev.preventDefault()
        setSelectedTool((t) => (t ? null : 'bless'))
      } else if (ev.key === 'Escape') {
        if (photo) setPhoto(false)
        else if (modal) setModal(null)
        else if (selectedTool) setSelectedTool(null)
        else setSelectedTool(null)
      } else if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === 's') {
        ev.preventDefault()
        doSave()
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [photo, modal, selectedTool])

  const togglePlay = () => {
    setPlaying((p) => {
      playingRef.current = !p
      return !p
    })
  }

  const doSave = async () => {
    const e = engineRef.current
    if (!e) return
    const data = e.save()
    await putSave('auto', data, {
      tick: frameRef.current?.tick ?? 0,
      seed,
      fingerprint: String(e.fingerprint()),
    })
    setSaveState(t('menu.saved'))
    setTimeout(() => setSaveState(''), 1800)
  }

  const doLoad = async () => {
    const data = await getSave('auto')
    if (!data) return
    bootEngine(seed, data)
    setWelcome(false)
    setSaveState(t('menu.loaded'))
    setTimeout(() => setSaveState(''), 1800)
  }

  const applyTool = (x: number, y: number) => {
    const e = engineRef.current
    const tool = armedToolRef.current
    if (!e || !tool) return
    e.god(GOD_TOOL_IDS[tool], x, y, brushRef.current, tool === 'spawn' ? 6 : 0)
    if (tool === 'meteor' || tool === 'rain' || tool === 'terraform' || tool === 'forest') {
      terrainRef.current = decodeTerrain(e.terrain())
    }
    refreshFrame()
    refreshStats()
  }

  const onPickAgent = (id: number) => {
    selectedRef.current = id
    refreshDetail(id)
  }

  const focusOn = (x: number, y: number) => {
    const cv = document.querySelector('.map-wrap') as HTMLElement | null
    if (!cv) return
    const cam = cameraRef.current
    cam.x = cv.clientWidth / 2 - x * cam.zoom
    cam.y = cv.clientHeight / 2 - y * cam.zoom
  }

  const zh = currentLang() === 'zh'

  return (
    <div className="app">
      <AppHeader
        frame={frame}
        speedIdx={speedIdx}
        playing={playing}
        saveState={saveState}
        onSave={() => void doSave()}
        onLoad={() => void doLoad()}
        onModal={(m) => setModal(m)}
        onPhoto={() => setPhoto(true)}
      />
      <div className="app-body">
        <div className="map-wrap">
          <WorldMap
            frameRef={frameRef}
            terrainRef={terrainRef}
            layersRef={layersRef}
            cameraRef={cameraRef}
            selectedRef={selectedRef}
            onPickAgent={onPickAgent}
            armedToolRef={armedToolRef}
            brushRef={brushRef}
            onToolClick={applyTool}
            photo={photo}
          />
          {!photo && (
            <>
              <div className="hint-bar px-panel px-notch">
                {selectedTool ? (
                  <span style={{ color: 'var(--px-gold)' }}>
                    ⚡ {t(`god.${selectedTool}`)} · {t('god.hint')}
                  </span>
                ) : (
                  <span className="blink">▶ {t('map.pauseHint')}</span>
                )}
              </div>
              <div className="speed-badge px-chip">
                <span className="u">tps</span>
                <b>{Math.round(tpsRef.current)}</b>
              </div>
            </>
          )}
        </div>

        <div className="side-rail" style={{ width: photo ? 0 : undefined, padding: photo ? 0 : undefined, border: photo ? 'none' : undefined }}>
          {!photo && (
            <>
              <SandboxToolbar
                frame={frame}
                playing={playing}
                speedIdx={speedIdx}
                selectedTool={selectedTool}
                brush={brush}
                layers={layers}
                autosave={autosave}
                seed={seed}
                onPlayPause={togglePlay}
                onSpeed={(i) => {
                  setSpeedIdx(i)
                  speedIdxRef.current = i
                }}
                onStep={() => {
                  engineRef.current?.tick(100)
                  refreshFrame()
                }}
                onTool={(tool) => {
                  setSelectedTool(tool)
                  armedToolRef.current = tool
                }}
                onBrush={(r) => {
                  setBrush(r)
                  brushRef.current = r
                }}
                onLayer={(id: LayerId, v) =>
                  setLayers((ls) => {
                    const next = { ...ls, [id]: v }
                    layersRef.current = next
                    return next
                  })
                }
                onAutosave={setAutosave}
                onNewWorld={(s) => {
                  setSeed(s)
                  bootEngine(s)
                  setWelcome(false)
                }}
                onReset={() => {
                  void clearSaves()
                  const s = Math.floor(Math.random() * 99999)
                  setSeed(s)
                  bootEngine(s)
                }}
                onFocus={focusOn}
              />
              <EventLog frame={frame} />
            </>
          )}
        </div>
      </div>

      {/* welcome gate */}
      {welcome && (
        <div className="px-modal-backdrop">
          <div className="px-modal px-panel px-notch" style={{ maxWidth: 560 }}>
            <div className="welcome-hero">
              <PixelIcon name="god" scale={6} color={GOLD} />
              <h1>{t('app.title')}</h1>
              <p className="px-sub">{t('app.tagline')}</p>
              <p>{t('welcome.intro')}</p>
              <p className="px-sub blink">{t('welcome.hint')}</p>
            </div>
            <div style={{ display: 'flex', gap: 8, justifyContent: 'center', flexWrap: 'wrap' }}>
              <button
                className="px-btn gold"
                onClick={() => {
                  setWelcome(false)
                  void (async () => {
                    const auto = await getSave('auto')
                    if (auto) {
                      const e = await Engine.fromSave(auto)
                      if (e) {
                        engineRef.current?.free()
                        engineRef.current = e
                        terrainRef.current = decodeTerrain(e.terrain())
                        refreshFrame()
                      }
                    }
                  })()
                }}
              >
                ▶ {t('app.enter')}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* modals */}
      {modal === 'stats' && (
        <StatsModal stats={stats} onClose={() => setModal(null)} onRefresh={refreshStats} />
      )}
      {modal === 'society' && (
        <SocietyModal stats={stats} frame={frame} onClose={() => setModal(null)} onFocus={focusOn} />
      )}
      {modal === 'language' && <LanguageModal stats={stats} onClose={() => setModal(null)} />}
      {modal === 'network' && <NetModal frame={frame} stats={stats} onClose={() => setModal(null)} />}
      {modal === 'copilot' && <CopilotModal stats={stats} frame={frame} onClose={() => setModal(null)} />}

      {/* person drawer */}
      {detail && (
        <PersonDrawer
          detail={detail}
          onClose={() => {
            selectedRef.current = 0
            setDetail(null)
          }}
          onBless={() => {
            const e = engineRef.current
            if (e && detail) e.god(0, detail.x, detail.y, 4, 0)
            refreshFrame()
          }}
          onTeach={() => {
            const e = engineRef.current
            if (e && detail) e.god(2, detail.x, detail.y, 4, 0)
            refreshFrame()
          }}
          onFocus={() => focusOn(detail.x, detail.y)}
        />
      )}

      {/* photo mode exit */}
      {photo && (
        <button
          className="px-btn"
          style={{ position: 'fixed', bottom: 12, right: 12, zIndex: 99 }}
          onClick={() => setPhoto(false)}
        >
          {t('photo.exit')}
        </button>
      )}
      {photo && (
        <div
          style={{ position: 'fixed', top: 12, right: 12, zIndex: 99, color: 'var(--px-gold)', fontFamily: 'inherit', fontSize: 11 }}
          className="px-chip"
        >
          tick {frame?.tick ?? 0} · pop {frame?.pop ?? 0} · φ {frame?.phi.toFixed(3) ?? '-'}
        </div>
      )}
      <span style={{ display: 'none' }}>{zh ? '' : ''}</span>
    </div>
  )
}
