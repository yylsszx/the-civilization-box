// Shared UI state: speed steps, render layers, event kind metadata.

export const BASE_TPS = 2

/** 1/4x .. 5000x */
export const SPEED_STEPS = [0.25, 1, 4, 20, 100, 500, 2500, 5000]

export const DEFAULT_SPEED_IDX = 1

export type LayerId =
  | 'terrain'
  | 'food'
  | 'water'
  | 'agents'
  | 'tribes'
  | 'settlements'
  | 'civs'
  | 'language'
  | 'reward'
  | 'network'
  | 'war'
  | 'plague'
  | 'divine'

export const LAYER_IDS: LayerId[] = [
  'terrain',
  'food',
  'water',
  'agents',
  'tribes',
  'settlements',
  'civs',
  'language',
  'reward',
  'network',
  'war',
  'plague',
  'divine',
]

export const LAYER_I18N: Record<LayerId, string> = {
  terrain: 'view.terrain',
  food: 'view.food',
  water: 'view.water',
  agents: 'view.agents',
  tribes: 'view.tribes',
  settlements: 'view.settlements',
  civs: 'view.civs',
  language: 'view.language',
  reward: 'view.reward',
  network: 'view.network',
  war: 'view.war',
  plague: 'view.plague',
  divine: 'view.divine',
}

export type Layers = Record<LayerId, boolean>

export const DEFAULT_LAYERS: Layers = {
  terrain: true,
  food: false,
  water: true,
  agents: true,
  tribes: true,
  settlements: true,
  civs: true,
  language: false,
  reward: true,
  network: false,
  war: true,
  plague: true,
  divine: true,
}

/** chronicle event kind -> i18n key */
export const EVENT_KEYS = [
  'events.birth', 'events.death', 'events.tribeFormed', 'events.tribeJoined', 'events.settlement',
  'events.era', 'events.tech', 'events.borrow', 'events.warBegin', 'events.warEnd',
  'events.civBorn', 'events.civFell', 'events.plague', 'events.meteor', 'events.divine',
] as const

/** colors for event kinds in the log */
export const EVENT_COLORS = [
  '#a4c46a', '#e8796a', '#e8c56a', '#a4c46a', '#d4af78',
  '#f6e3a1', '#86b4d8', '#b094d8', '#e8796a', '#a4c46a',
  '#f6e3a1', '#e8796a', '#b094d8', '#e8796a', '#f6e3a1',
]

/** god tool ids (engine order) */
export const GOD_IDS = [
  'bless', 'curse', 'teach', 'meteor', 'rain', 'food',
  'terraform', 'forest', 'erase', 'plague', 'spawn', 'genesis',
] as const

export type GodId = (typeof GOD_IDS)[number]

export function fmtNum(n: number, digits = 0): string {
  if (!Number.isFinite(n)) return '-'
  return n.toFixed(digits)
}

export function fmtTick(tick: number): string {
  return tick >= 1000 ? `${(tick / 1000).toFixed(1)}k` : String(tick)
}
