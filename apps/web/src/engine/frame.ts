// Decoder for the engine's compact CBF1 render frame.
// Layout is defined in crates/civ-core/src/frame.rs - keep in sync.

export const WORLD_W = 320
export const WORLD_H = 180

export interface AgentView {
  id: number
  x: number
  y: number
  tribe: number // index into tribes, 255 = none
  infected: boolean
  teacher: boolean
  hunger: number
  thirst: number
  energy: number
  health: number
}

export interface TribeView {
  id: number
  homeX: number
  homeY: number
  members: number
  color: number
  civ: number // index into civs, 255 = none
  shaping: number
  words: number
  name: string
}

export interface SettlementView {
  id: number
  x: number
  y: number
  population: number
  activity: number
  links: { tribe: number; strength: number }[]
}

export interface CivView {
  id: number
  era: number
  techs: number
  research: number
  tribes: number
  name: string
  culture: number[]
}

export interface EventView {
  tick: number
  kind: number
  x: number
  y: number
  subject: number
  object: number
}

export interface HistPoint {
  tick: number
  pop: number
  reward: number
  wm: number
  phi: number
}

export interface FrameView {
  tick: number
  pop: number
  meanReward: number
  meanWm: number
  rewardEma: number
  phi: number
  eraMax: number
  wars: number
  totalBirths: number
  totalDeaths: number
  agents: AgentView[]
  tribes: TribeView[]
  settlements: SettlementView[]
  civs: CivView[]
  events: EventView[]
  hist: HistPoint[]
}

const CONSONANTS = ['b', 'd', 'g', 'h', 'k', 'l', 'm', 'n', 'p', 'r', 's', 't', 'v', 'z']
const VOWELS = ['a', 'e', 'i', 'o', 'u']

export function decodeFrame(data: Uint8Array): FrameView {
  const dv = new DataView(data.buffer, data.byteOffset, data.byteLength)
  let p = 0
  const u8 = () => dv.getUint8(p++)
  const u16 = () => {
    const v = dv.getUint16(p, true)
    p += 2
    return v
  }
  const u32 = () => {
    const v = dv.getUint32(p, true)
    p += 4
    return v
  }
  const f32 = () => {
    const v = dv.getFloat32(p, true)
    p += 4
    return v
  }
  const magic = u32()
  if (magic !== 0x31464243) throw new Error('bad frame magic')
  const version = u32()
  if (version !== 1) throw new Error(`unsupported frame version ${version}`)
  const tick = u32()
  const nAgents = u16()
  const nTribes = u16()
  const nSettle = u16()
  const nCivs = u16()
  const nEvents = u16()
  const nHist = u16()
  const pop = u16()
  const meanReward = f32()
  const meanWm = f32()
  const rewardEma = f32()
  const phi = f32()
  const eraMax = u8()
  const wars = u8()
  const totalBirths = u32()
  const totalDeaths = u32()

  const agents: AgentView[] = []
  for (let i = 0; i < nAgents; i++) {
    const id = u32()
    const x = u16()
    const y = u16()
    const tribe = u8()
    const flags = u8()
    agents.push({
      id,
      x,
      y,
      tribe,
      infected: (flags & 1) !== 0,
      teacher: (flags & 2) !== 0,
      hunger: f32(),
      thirst: f32(),
      energy: f32(),
      health: f32(),
    })
  }

  const tribes: TribeView[] = []
  for (let i = 0; i < nTribes; i++) {
    const id = u32()
    const homeX = u16()
    const homeY = u16()
    const members = u16()
    const color = u8()
    const civ = u8()
    const shaping = f32()
    const words = u8()
    const nameLen = u8()
    let name = ''
    for (let k = 0; k < nameLen; k++) {
      name += CONSONANTS[u8() % 14]
      name += VOWELS[u8() % 5]
    }
    tribes.push({ id, homeX, homeY, members, color, civ, shaping, words, name })
  }

  const settlements: SettlementView[] = []
  for (let i = 0; i < nSettle; i++) {
    const id = u32()
    const x = u16()
    const y = u16()
    const population = u16()
    const activity = f32()
    const nLinks = u8()
    const links: { tribe: number; strength: number }[] = []
    for (let k = 0; k < nLinks; k++) {
      const tribe = u8()
      const strength = f32()
      links.push({ tribe, strength })
    }
    settlements.push({ id, x, y, population, activity, links })
  }

  const civs: CivView[] = []
  for (let i = 0; i < nCivs; i++) {
    const id = u32()
    const era = u8()
    const techs = u32()
    const research = f32()
    const tribes = u16()
    const nameLen = u8()
    let name = ''
    for (let k = 0; k < nameLen; k++) {
      name += CONSONANTS[u8() % 14]
      name += VOWELS[u8() % 5]
    }
    const culture: number[] = []
    for (let k = 0; k < 16; k++) culture.push(f32())
    civs.push({ id, era, techs, research, tribes, name, culture })
  }

  const events: EventView[] = []
  for (let i = 0; i < nEvents; i++) {
    events.push({
      tick: u32(),
      kind: u8(),
      x: u16(),
      y: u16(),
      subject: u32(),
      object: u32(),
    })
  }

  const hist: HistPoint[] = []
  for (let i = 0; i < nHist; i++) {
    hist.push({
      tick: u32(),
      pop: u16(),
      reward: f32(),
      wm: f32(),
      phi: f32(),
    })
  }

  return {
    tick,
    pop,
    meanReward,
    meanWm,
    rewardEma,
    phi,
    eraMax,
    wars,
    totalBirths,
    totalDeaths,
    agents,
    tribes,
    settlements,
    civs,
    events,
    hist,
  }
}

/** Decode terrain bytes: w u32 | h u32 | per tile (biome | river<<4 | water<<5). */
export interface TerrainView {
  w: number
  h: number
  biome: Uint8Array
  river: Uint8Array
  water: Uint8Array
}

export function decodeTerrain(data: Uint8Array): TerrainView {
  const dv = new DataView(data.buffer, data.byteOffset, data.byteLength)
  const w = dv.getUint32(0, true)
  const h = dv.getUint32(4, true)
  const n = w * h
  const biome = new Uint8Array(n)
  const river = new Uint8Array(n)
  const water = new Uint8Array(n)
  for (let i = 0; i < n; i++) {
    const b = data[8 + i]
    biome[i] = b & 15
    river[i] = (b >> 4) & 1
    water[i] = (b >> 5) & 1
  }
  return { w, h, biome, river, water }
}
