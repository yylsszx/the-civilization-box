// The Human Box-inspired palette + tribe colors. Biome indices match
// crates/civ-core/src/world.rs.

export const INK = '#14100b'
export const PAPER = '#e8dcc0'
export const GOLD = '#e8c56a'
export const GOLD_2 = '#f6e3a1'
export const BRASS = '#b08d57'
export const BRASS_2 = '#8a6b3f'
export const RED = '#c0563e'
export const RED_2 = '#e8796a'
export const GREEN = '#7a9a4a'
export const GREEN_2 = '#a4c46a'
export const BLUE = '#5a8ab0'
export const BLUE_2 = '#86b4d8'
export const PURPLE = '#8a6ab0'
export const PURPLE_2 = '#b094d8'

/** biome colors, light source top-left: each gets a base + a lighter dither pixel */
export const BIOME_COLORS: { base: string; light: string }[] = [
  { base: '#16303e', light: '#1d3c4c' }, // 0 deep ocean
  { base: '#1e4258', light: '#2a5470' }, // 1 ocean
  { base: '#d8c48a', light: '#e6d49e' }, // 2 beach
  { base: '#3e6a44', light: '#4c8054' }, // 3 wetland
  { base: '#6e9440', light: '#7eaa4e' }, // 4 grass
  { base: '#b0a04a', light: '#c4b25a' }, // 5 savanna
  { base: '#3e7038', light: '#4c8746' }, // 6 forest
  { base: '#38605c', light: '#46746e' }, // 7 taiga
  { base: '#d8b070', light: '#e6c082' }, // 8 desert
  { base: '#9aa48a', light: '#aeb8a0' }, // 9 tundra
  { base: '#dce4e8', light: '#eef4f6' }, // 10 snow
  { base: '#8a7a64', light: '#9a8a72' }, // 11 mountain
]

export const RIVER_COLOR = '#4a90c4'

/** 12 tribe colors, vivid on wood */
export const TRIBE_COLORS = [
  '#e8796a', // 0 red
  '#a4c46a', // 1 green
  '#86b4d8', // 2 blue
  '#b094d8', // 3 purple
  '#e8c56a', // 4 gold
  '#7ad4c0', // 5 teal
  '#e894b0', // 6 pink
  '#c4d47a', // 7 lime
  '#9a86d8', // 8 violet
  '#d88a5a', // 9 orange
  '#7abce8', // 10 sky
  '#d4c4a0', // 11 sand
]

export function tribeColor(i: number): string {
  return TRIBE_COLORS[i % TRIBE_COLORS.length]
}

export const LAYER_ICONS: Record<string, string> = {
  terrain: '#',
  food: '£',
  water: '~',
  agents: '@',
  tribes: '^',
  settlements: 'n',
  civs: 'C',
  language: 'A',
  reward: '+',
  network: '=',
  war: 'x',
  plague: '!',
  divine: '*',
}
