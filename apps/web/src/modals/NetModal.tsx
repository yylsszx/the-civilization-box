// The five-layer civilization network graph, drawn live on canvas with
// animated flowing pulses along the real edges.

import { useEffect, useRef } from 'react'
import Modal from './Modal'
import { t } from '../i18n'
import type { FrameView } from '../engine/frame'
import type { StatsSnapshot } from '../ui/copilot'
import { tribeColor, GOLD, BRASS, BLUE_2, PURPLE_2, GREEN_2 } from '../render/palette'

interface Props {
  frame: FrameView | null
  stats: StatsSnapshot | null
  onClose(): void
}

export default function NetModal({ frame, stats, onClose }: Props) {
  const ref = useRef<HTMLCanvasElement | null>(null)
  const rafRef = useRef(0)
  const frameRef = useRef(frame)
  const statsRef = useRef(stats)
  frameRef.current = frame
  statsRef.current = stats

  useEffect(() => {
    const cv = ref.current!
    const ctx = cv.getContext('2d')!
    const draw = (ts: number) => {
      const W = (cv.width = cv.clientWidth * 2)
      const H = (cv.height = 760)
      ctx.fillStyle = '#12100c'
      ctx.fillRect(0, 0, W, H)
      const f = frameRef.current
      const s = statsRef.current
      if (!f) {
        rafRef.current = requestAnimationFrame(draw)
        return
      }

      // column x positions for the five layers
      const colX = [0.09, 0.31, 0.53, 0.75, 0.93].map((p) => p * W)
      const centerY = H / 2

      // L1: agent dots (sample up to 120)
      const sample = f.agents.filter((_, i) => i % Math.max(1, Math.ceil(f.agents.length / 120)))
      const l1Ys = sample.map((a, i) => {
        const spread = Math.min(1, sample.length / 120)
        return 60 + ((i + 0.5) / sample.length) * (H - 120)
      })
      // L2 tribes
      const tribes = f.tribes.slice(0, 12)
      const l2Ys = tribes.map((_, i) => 90 + ((i + 0.5) / Math.max(1, tribes.length)) * (H - 180))
      // L3 settlements
      const settle = f.settlements.slice(0, 8)
      const l3Ys = settle.map((_, i) => 140 + ((i + 0.5) / Math.max(1, settle.length)) * (H - 280))
      // L4 civs
      const civs = f.civs.slice(0, 6)
      const l4Ys = civs.map((_, i) => 200 + ((i + 0.5) / Math.max(1, civs.length)) * (H - 400))
      // L5: single superorganism node
      const l5 = { x: colX[4], y: centerY }

      // edges L1 -> L2
      sample.forEach((a, i) => {
        if (a.tribe === 255 || !tribes[a.tribe]) return
        edge(ctx, colX[0], l1Ys[i], colX[1], l2Ys[a.tribe], tribeColor(tribes[a.tribe].color), 0.16, ts)
      })
      // edges L2 -> L3 (settlement links store tribe indices)
      settle.forEach((st, si) => {
        st.links.forEach((l) => {
          if (l.tribe === 255 || !tribes[l.tribe]) return
          edge(ctx, colX[1], l2Ys[l.tribe], colX[2], l3Ys[si], BRASS, Math.min(0.85, 0.15 + l.strength * 0.4), ts)
        })
      })
      // edges L2 -> L4 (tribe -> its civ)
      tribes.forEach((tr, i) => {
        if (tr.civ === 255 || !civs[tr.civ]) return
        edge(ctx, colX[1], l2Ys[i], colX[3], l4Ys[tr.civ], `hsl(${(civs[tr.civ].id * 47) % 360},60%,65%)`, 0.3, ts)
      })
      // edges L3 -> L4 (settlement hosts civ via linked tribes)
      settle.forEach((st, si) => {
        const host = st.links.find((l) => tribes[l.tribe] && tribes[l.tribe]!.civ !== 255)
        if (host === undefined || !tribes[host.tribe] || !civs[tribes[host.tribe]!.civ]) return
        const ci = tribes[host.tribe]!.civ
        edge(ctx, colX[2], l3Ys[si], colX[3], l4Ys[ci], BLUE_2, 0.22, ts)
      })
      // edges L4 -> L5
      civs.forEach((_, i) => {
        edge(ctx, colX[3], l4Ys[i], l5.x, l5.y, PURPLE_2, 0.5, ts)
      })

      // nodes
      ctx.imageSmoothingEnabled = false
      sample.forEach((a, i) => {
        const c = a.tribe !== 255 && tribes[a.tribe] ? tribeColor(tribes[a.tribe]!.color) : '#c4b490'
        node(ctx, colX[0], l1Ys[i], 7, c, a.infected ? PURPLE_2 : undefined)
      })
      tribes.forEach((tr, i) => {
        const size = 14 + Math.min(22, Math.sqrt(tr.members) * 3.2)
        node(ctx, colX[1], l2Ys[i], size, tribeColor(tr.color), tr.civ !== 255 ? GOLD : undefined)
        label(ctx, colX[1] + size + 8, l2Ys[i] + 8, `${tr.name.toUpperCase()} ${tr.members}`)
      })
      settle.forEach((st, i) => {
        node(ctx, colX[2], l3Ys[i], 12 + Math.min(18, Math.sqrt(st.population) * 2.6), BRASS)
        label(ctx, colX[2] + 24, l3Ys[i] + 8, `${st.population}`)
      })
      civs.forEach((c, i) => {
        node(ctx, colX[3], l4Ys[i], 16 + Math.min(20, c.techs * 0.6), `hsl(${(c.id * 47) % 360},60%,65%)`, GOLD)
        label(ctx, colX[3] + 30, l4Ys[i] + 8, `${c.name.toUpperCase()} T${c.techs}`)
      })
      // L5 superorganism with phi gauge
      const phi = f.phi
      node(ctx, l5.x, l5.y, 30, PURPLE_2, GOLD)
      ctx.fillStyle = GOLD
      ctx.font = 'bold 22px monospace'
      ctx.textAlign = 'center'
      ctx.fillText(`φ ${phi.toFixed(3)}`, l5.x, l5.y - 50)
      // phi ring
      ctx.strokeStyle = 'rgba(176,141,87,0.35)'
      ctx.lineWidth = 6
      ctx.beginPath()
      ctx.arc(l5.x, l5.y, 54, 0, Math.PI * 2)
      ctx.stroke()
      ctx.strokeStyle = GREEN_2
      ctx.beginPath()
      ctx.arc(l5.x, l5.y, 54, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * Math.max(0.01, phi))
      ctx.stroke()
      ctx.textAlign = 'left'

      // layer captions
      const caps = [t('net.l1'), t('net.l2'), t('net.l3'), t('net.l4'), t('net.l5')]
      caps.forEach((c, i) => {
        ctx.fillStyle = 'rgba(232,220,192,0.75)'
        ctx.font = '20px monospace'
        ctx.fillText(c, colX[i] - 60, 34)
      })

      rafRef.current = requestAnimationFrame(draw)
    }
    rafRef.current = requestAnimationFrame(draw)
    return () => cancelAnimationFrame(rafRef.current)
  }, [])

  return (
    <Modal title={t('net.title')} onClose={onClose} wide>
      <canvas ref={ref} style={{ width: '100%', height: 380, imageRendering: 'pixelated' }} />
      <div className="px-sub" style={{ lineHeight: 1.9, marginTop: 8 }}>{t('net.hint')}</div>
    </Modal>
  )
}

function edge(
  ctx: CanvasRenderingContext2D,
  x1: number,
  y1: number,
  x2: number,
  y2: number,
  color: string,
  alpha: number,
  ts: number,
) {
  ctx.strokeStyle = color
  ctx.globalAlpha = alpha
  ctx.lineWidth = 2.5
  ctx.beginPath()
  ctx.moveTo(x1 + 8, y1)
  ctx.lineTo(x2 - 14, y2)
  ctx.stroke()
  // flowing pulse
  const t = ((ts / 1400 + y1 * 0.0007) % 1)
  const px = x1 + 8 + (x2 - 14 - x1 - 8) * t
  const py = y1 + (y2 - y1) * t
  ctx.fillStyle = color
  ctx.globalAlpha = Math.min(1, alpha * 2.2)
  ctx.fillRect(px - 3, py - 3, 7, 7)
  ctx.globalAlpha = 1
}

function node(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  r: number,
  color: string,
  ring?: string,
) {
  ctx.fillStyle = '#0c0a07'
  ctx.fillRect(x - r / 2 - 5, y - r / 2 - 5, r + 10, r + 10)
  ctx.fillStyle = color
  ctx.fillRect(x - r / 2, y - r / 2, r, r)
  if (ring) {
    ctx.strokeStyle = ring
    ctx.lineWidth = 4
    ctx.strokeRect(x - r / 2 - 5, y - r / 2 - 5, r + 10, r + 10)
  }
}

function label(ctx: CanvasRenderingContext2D, x: number, y: number, text: string) {
  ctx.fillStyle = 'rgba(232,220,192,0.8)'
  ctx.font = '17px monospace'
  ctx.fillText(text, x, y)
}
