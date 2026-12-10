// The world map: terrain baked once to an offscreen canvas, then 13 live
// overlay layers drawn every animation frame with pixelated nearest-neighbour
// scaling. Camera supports drag-pan and wheel-zoom.

import { useEffect, useRef } from 'react'
import type { FrameView, TerrainView } from '../engine/frame'
import { WORLD_W, WORLD_H } from '../engine/frame'
import type { Layers, GodId } from '../state'
import {
  BIOME_COLORS,
  RIVER_COLOR,
  tribeColor,
  GOLD,
  RED,
  GREEN_2,
  BLUE_2,
  PURPLE_2,
  GOLD_2,
  BRASS,
  RED_2,
  INK,
} from './palette'

export interface Camera {
  x: number
  y: number
  zoom: number
}

interface Props {
  frameRef: React.MutableRefObject<FrameView | null>
  terrainRef: React.MutableRefObject<TerrainView | null>
  layersRef: React.MutableRefObject<Layers>
  cameraRef: React.MutableRefObject<Camera>
  selectedRef: React.MutableRefObject<number>
  onPickAgent: (id: number) => void
  armedToolRef: React.MutableRefObject<GodId | null>
  brushRef: React.MutableRefObject<number>
  onToolClick: (x: number, y: number) => void
  photo: boolean
}

export function bakeTerrain(terrain: TerrainView): HTMLCanvasElement {
  const cv = document.createElement('canvas')
  cv.width = terrain.w
  cv.height = terrain.h
  const ctx = cv.getContext('2d')!
  const img = ctx.createImageData(terrain.w, terrain.h)
  for (let i = 0; i < terrain.w * terrain.h; i++) {
    const b = terrain.biome[i]
    // light source top-left: pixel itself + a lighter pixel up-left when the
    // neighbour is a different biome (cheap pixel-art rim light)
    const c = BIOME_COLORS[b % BIOME_COLORS.length]
    const hex = (s: string): [number, number, number] => [
      parseInt(s.slice(1, 3), 16),
      parseInt(s.slice(3, 5), 16),
      parseInt(s.slice(5, 7), 16),
    ]
    const upLeft = i > terrain.w ? terrain.biome[i - terrain.w - 1] : b
    const up = i > terrain.w ? terrain.biome[i - terrain.w] : b
    const useLight = b !== up || b !== upLeft
    const [r, g, bl] = hex(useLight ? c.light : c.base)
    img.data[i * 4] = r
    img.data[i * 4 + 1] = g
    img.data[i * 4 + 2] = bl
    img.data[i * 4 + 3] = 255
  }
  ctx.putImageData(img, 0, 0)
  // rivers as overlay pixels
  ctx.fillStyle = RIVER_COLOR
  for (let y = 0; y < terrain.h; y++) {
    for (let x = 0; x < terrain.w; x++) {
      if (terrain.river[y * terrain.w + x]) {
        ctx.fillRect(x, y, 1, 1)
      }
    }
  }
  return cv
}

export default function WorldMap(props: Props) {
  const {
    frameRef,
    terrainRef,
    layersRef,
    cameraRef,
    selectedRef,
    onPickAgent,
    armedToolRef,
    brushRef,
    onToolClick,
    photo,
  } = props

  const canvasRef = useRef<HTMLCanvasElement | null>(null)
  const bakedRef = useRef<HTMLCanvasElement | null>(null)
  const dragRef = useRef<{ x: number; y: number; moved: boolean } | null>(null)
  const rafRef = useRef(0)
  const timeRef = useRef(0)

  // bake terrain when it changes (engine swap / god terraform)
  useEffect(() => {
    const terrain = terrainRef.current
    if (!terrain) return
    const baked = bakedRef.current as (HTMLCanvasElement & { _src?: unknown }) | null
    if (baked && baked._src === terrain) return
    const cv = bakeTerrain(terrain) as HTMLCanvasElement & { _src?: unknown }
    cv._src = terrain
    bakedRef.current = cv
  })

  useEffect(() => {
    const canvas = canvasRef.current!
    const ctx = canvas.getContext('2d')!

    const resize = () => {
      const parent = canvas.parentElement!
      canvas.width = Math.floor(parent.clientWidth)
      canvas.height = Math.floor(parent.clientHeight)
    }
    resize()
    const ro = new ResizeObserver(resize)
    ro.observe(canvas.parentElement!)

    const draw = (ts: number) => {
      timeRef.current = ts
      const cam = cameraRef.current
      const frame = frameRef.current
      const layers = layersRef.current
      const W = canvas.width
      const H = canvas.height
      ctx.imageSmoothingEnabled = false
      ctx.fillStyle = '#0d0a07'
      ctx.fillRect(0, 0, W, H)

      const baked = bakedRef.current
      const zoom = cam.zoom
      const ox = cam.x
      const oy = cam.y

      // terrain
      if (baked) {
        if (layers.terrain) {
          ctx.drawImage(baked, ox, oy, WORLD_W * zoom, WORLD_H * zoom)
        } else {
          ctx.fillStyle = '#10100e'
          ctx.fillRect(ox, oy, WORLD_W * zoom, WORLD_H * zoom)
          // grid hint
          ctx.strokeStyle = 'rgba(176,141,87,0.15)'
          ctx.lineWidth = 1
          for (let gx = 0; gx <= 8; gx++) {
            ctx.beginPath()
            ctx.moveTo(ox + (gx * WORLD_W * zoom) / 8, oy)
            ctx.lineTo(ox + (gx * WORLD_W * zoom) / 8, oy + WORLD_H * zoom)
            ctx.stroke()
          }
          for (let gy = 0; gy <= 5; gy++) {
            ctx.beginPath()
            ctx.moveTo(ox, oy + (gy * WORLD_H * zoom) / 5)
            ctx.lineTo(ox + WORLD_W * zoom, oy + (gy * WORLD_H * zoom) / 5)
            ctx.stroke()
          }
        }
      }

      if (frame) {
        const sx = (wx: number) => ox + wx * zoom
        const sy = (wy: number) => oy + wy * zoom

        // water layer: highlight ocean/river tiles stronger
        if (layers.water && terrainRef.current && baked) {
          ctx.fillStyle = 'rgba(74,144,196,0.16)'
          const t = terrainRef.current
          for (let y = 0; y < t.h; y += 1) {
            for (let x = 0; x < t.w; x += 1) {
              if (t.water[y * t.w + x]) ctx.fillRect(sx(x), sy(y), zoom, zoom)
            }
          }
        }

        // food layer: dither dots where food is dense
        if (layers.food && terrainRef.current) {
          const t = terrainRef.current
          ctx.fillStyle = 'rgba(164,196,106,0.55)'
          for (let y = 0; y < t.h; y++) {
            for (let x = 0; x < t.w; x++) {
              // food density unknown from frame; approximate from biome fertility
              const b = t.biome[y * t.w + x]
              const fert = b === 6 ? 1 : b === 4 ? 0.75 : b === 3 || b === 5 ? 0.5 : b === 7 ? 0.35 : b === 9 ? 0.2 : 0
              if (fert > 0 && (x + y) % 2 === 0) {
                ctx.globalAlpha = 0.25 + 0.5 * fert
                ctx.fillRect(sx(x), sy(y), Math.max(1, zoom * 0.5), Math.max(1, zoom * 0.5))
              }
            }
          }
          ctx.globalAlpha = 1
        }

        // civ territory: tint tribe home circles by civ color
        if (layers.civs) {
          frame.tribes.forEach((tr) => {
            if (tr.civ === 255) return
            const civ = frame.civs[tr.civ]
            if (!civ) return
            const hue = (civ.id * 47) % 360
            ctx.fillStyle = `hsla(${hue}, 55%, 60%, 0.10)`
            const r = Math.max(6, Math.sqrt(tr.members) * 2.2) * zoom
            ctx.beginPath()
            ctx.arc(sx(tr.homeX), sy(tr.homeY), r, 0, Math.PI * 2)
            ctx.fill()
            ctx.strokeStyle = `hsla(${hue}, 70%, 65%, 0.5)`
            ctx.lineWidth = 2
            ctx.stroke()
          })
        }

        // social network: tribe home -> settlement links
        if (layers.network) {
          frame.settlements.forEach((s) => {
            s.links.forEach((l) => {
              const tr = frame.tribes[l.tribe]
              if (!tr) return
              ctx.strokeStyle = `rgba(212,175,120,${Math.min(0.8, l.strength / 2)})`
              ctx.lineWidth = 1 + l.strength
              ctx.beginPath()
              ctx.moveTo(sx(tr.homeX), sy(tr.homeY))
              ctx.lineTo(sx(s.x), sy(s.y))
              ctx.stroke()
            })
          })
        }

        // war lines
        if (layers.war) {
          // wars aren't in the frame; approximate by drawing red dashes between
          // tribes of different civs that are close together
          for (let a = 0; a < frame.tribes.length; a++) {
            for (let b = a + 1; b < frame.tribes.length; b++) {
              const ta = frame.tribes[a]
              const tb = frame.tribes[b]
              if (ta.civ !== 255 && ta.civ === tb.civ) continue
              const d = Math.abs(ta.homeX - tb.homeX) + Math.abs(ta.homeY - tb.homeY)
              if (d < 46) {
                ctx.strokeStyle = 'rgba(232,121,106,0.6)'
                ctx.lineWidth = 2
                ctx.setLineDash([4, 4])
                ctx.beginPath()
                ctx.moveTo(sx(ta.homeX), sy(ta.homeY))
                ctx.lineTo(sx(tb.homeX), sy(tb.homeY))
                ctx.stroke()
                ctx.setLineDash([])
              }
            }
          }
        }

        // settlements
        if (layers.settlements) {
          frame.settlements.forEach((s) => {
            const x = sx(s.x)
            const y = sy(s.y)
            const r = Math.max(3, 4 + Math.log2(1 + s.population) * 1.6) * Math.max(1, zoom * 0.6)
            // pixel hut
            ctx.fillStyle = BRASS
            ctx.fillRect(x - r / 2, y - r / 2, r, r)
            ctx.fillStyle = '#6b4f2e'
            ctx.fillRect(x - r / 2, y - r / 2, r, Math.max(1, r / 3))
            ctx.strokeStyle = INK
            ctx.lineWidth = 2
            ctx.strokeRect(x - r / 2, y - r / 2, r, r)
          })
        }

        // tribe markers (home flag)
        if (layers.tribes) {
          frame.tribes.forEach((tr) => {
            const x = sx(tr.homeX)
            const y = sy(tr.homeY)
            const c = tribeColor(tr.color)
            ctx.fillStyle = c
            const s = Math.max(3, 5 * Math.max(1, zoom * 0.7))
            ctx.fillRect(x - s / 2, y - s, s, s)
            ctx.fillStyle = INK
            ctx.fillRect(x - s / 2, y - s, Math.max(1, s / 4), s)
            ctx.strokeStyle = INK
            ctx.lineWidth = 2
            ctx.strokeRect(x - s / 2, y - s, s, s)
            ctx.beginPath()
            ctx.moveTo(x, y)
            ctx.lineTo(x, y + s)
            ctx.stroke()
          })
        }

        // agents
        if (layers.agents || layers.language) {
          const langMode = layers.language && !layers.agents
          const size = Math.max(1, Math.floor(zoom * 0.9))
          frame.agents.forEach((a) => {
            const px = sx(a.x)
            const py = sy(a.y)
            let color: string
            if (langMode) {
              // language richness proxy: agents in tribes with more words glow brighter
              const tr = a.tribe !== 255 ? frame.tribes[a.tribe] : null
              const words = tr ? tr.words : 0
              const v = Math.min(1, words / 16)
              color = `hsl(${50 - v * 20}, ${30 + v * 60}%, ${25 + v * 45}%)`
            } else if (a.tribe !== 255) {
              const tr = frame.tribes[a.tribe]
              color = tr ? tribeColor(tr.color) : PAPER_FALLBACK
            } else {
              color = '#c4b490'
            }
            if (a.infected && layers.plague) color = PURPLE_2
            if (a.teacher && layers.divine) color = GOLD_2
            ctx.fillStyle = color
            ctx.fillRect(px, py, size, size)
            if (zoom >= 3) {
              // tiny health shadow pixel for readability
              if (a.health < 0.4) {
                ctx.fillStyle = 'rgba(232,121,106,0.9)'
                ctx.fillRect(px, py + size, size, Math.max(1, size / 3))
              }
            }
          })
        }

        // selection ring
        if (selectedRef.current) {
          const sel = frame.agents.find((a) => a.id === selectedRef.current)
          if (sel) {
            const x = sx(sel.x)
            const y = sy(sel.y)
            const r = Math.max(5, zoom * 1.8)
            ctx.strokeStyle = GOLD
            ctx.lineWidth = 2
            ctx.setLineDash([3, 3])
            ctx.lineDashOffset = -(ts / 60) % 6
            ctx.strokeRect(x - r / 2, y - r / 2, r, r)
            ctx.setLineDash([])
          }
        }
      }

      rafRef.current = requestAnimationFrame(draw)
    }
    rafRef.current = requestAnimationFrame(draw)
    return () => {
      cancelAnimationFrame(rafRef.current)
      ro.disconnect()
    }
  }, [frameRef, layersRef, cameraRef, selectedRef, terrainRef])

  // pointer interaction: pan / pick / god tool
  useEffect(() => {
    const canvas = canvasRef.current!
    const worldPos = (e: PointerEvent | WheelEvent) => {
      const rect = canvas.getBoundingClientRect()
      const cam = cameraRef.current
      return {
        x: Math.floor(((e.clientX - rect.left) - cam.x) / cam.zoom),
        y: Math.floor(((e.clientY - rect.top) - cam.y) / cam.zoom),
      }
    }
    const onDown = (e: PointerEvent) => {
      if (e.button === 2) return
      dragRef.current = { x: e.clientX, y: e.clientY, moved: false }
      try {
        canvas.setPointerCapture(e.pointerId)
      } catch {
        /* synthetic / inactive pointer ids are fine to ignore */
      }
    }
    const onMove = (e: PointerEvent) => {
      const d = dragRef.current
      if (!d) return
      const dx = e.clientX - d.x
      const dy = e.clientY - d.y
      if (Math.abs(dx) + Math.abs(dy) > 3) d.moved = true
      cameraRef.current.x += dx
      cameraRef.current.y += dy
      d.x = e.clientX
      d.y = e.clientY
    }
    const onUp = (e: PointerEvent) => {
      const d = dragRef.current
      dragRef.current = null
      try {
        canvas.releasePointerCapture(e.pointerId)
      } catch {
        /* pointer already released */
      }
      if (!d || d.moved) return
      const pos = worldPos(e)
      if (pos.x < 0 || pos.y < 0 || pos.x >= WORLD_W || pos.y >= WORLD_H) return
      if (armedToolRef.current) {
        onToolClick(pos.x, pos.y)
        return
      }
      // pick nearest agent within a few tiles
      const frame = frameRef.current
      if (!frame) return
      let best = -1
      let bestD = 9
      for (const a of frame.agents) {
        const dd = Math.abs(a.x - pos.x) + Math.abs(a.y - pos.y)
        if (dd < bestD) {
          bestD = dd
          best = a.id
        }
      }
      if (best > 0) onPickAgent(best)
    }
    const onWheel = (e: WheelEvent) => {
      e.preventDefault()
      const cam = cameraRef.current
      const rect = canvas.getBoundingClientRect()
      const mx = e.clientX - rect.left
      const my = e.clientY - rect.top
      const oldZoom = cam.zoom
      const factor = e.deltaY < 0 ? 1.25 : 0.8
      const newZoom = Math.min(24, Math.max(0.5, oldZoom * factor))
      // keep the world point under the cursor stable
      cam.x = mx - ((mx - cam.x) / oldZoom) * newZoom
      cam.y = my - ((my - cam.y) / oldZoom) * newZoom
      cam.zoom = newZoom
    }
    const onCtx = (e: Event) => e.preventDefault()
    canvas.addEventListener('pointerdown', onDown)
    canvas.addEventListener('pointermove', onMove)
    canvas.addEventListener('pointerup', onUp)
    canvas.addEventListener('wheel', onWheel, { passive: false })
    canvas.addEventListener('contextmenu', onCtx)
    return () => {
      canvas.removeEventListener('pointerdown', onDown)
      canvas.removeEventListener('pointermove', onMove)
      canvas.removeEventListener('pointerup', onUp)
      canvas.removeEventListener('wheel', onWheel)
      canvas.removeEventListener('contextmenu', onCtx)
    }
  }, [armedToolRef, cameraRef, frameRef, onPickAgent, onToolClick])

  return (
    <div className="map-wrap" style={{ cursor: photo ? 'none' : undefined }}>
      <canvas ref={canvasRef} />
      {!photo && <div className="map-corners" />}
    </div>
  )
}

const PAPER_FALLBACK = '#c4b490'
