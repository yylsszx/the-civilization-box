// Tiny pixel icons: 5x5 grids rendered as inline canvas-ish box-shadows.
// No external image assets; everything is code.

export type IconName =
  | 'play' | 'pause' | 'forward' | 'stats' | 'society' | 'lang' | 'net'
  | 'copilot' | 'camera' | 'save' | 'load' | 'seed' | 'god' | 'close'
  | 'bless' | 'curse' | 'teach' | 'meteor' | 'rain' | 'food' | 'terraform'
  | 'forest' | 'erase' | 'plague' | 'spawn' | 'genesis' | 'heart' | 'brain'
  | 'zh' | 'en'

const P = (rows: string[]): string[] => rows

const ICONS: Record<IconName, string[]> = {
  play: P(['.....', '.#...', '.###.', '.###.', '.#...']),
  pause: P(['.....', '.#.#.', '.#.#.', '.#.#.', '.....']),
  forward: P(['.....', '..#..', '.###.', '..#..', '.....']),
  stats: P(['#....', '##...', '##.#.', '####.', '#####']),
  society: P(['.#.#.', '.###.', '.....', '.###.', '.#.#.']),
  lang: P(['.###.', '#...#', '#...#', '.###.', '..#..']),
  net: P(['..#..', '.###.', '#####', '.###.', '..#..']),
  copilot: P(['.###.', '#...#', '#.#.#', '#...#', '.###.']),
  camera: P(['.....', '.###.', '#####', '#####', '.###.']),
  save: P(['.###.', '.##..', '.#...', '.#...', '.....']),
  load: P(['.###.', '..##.', '...#.', '...#.', '.....']),
  seed: P(['..#..', '.###.', '#####', '.###.', '..#..']),
  god: P(['..#..', '#####', '.###.', '#####', '#####']),
  close: P(['#...#', '.#.#.', '..#..', '.#.#.', '#...#']),
  bless: P(['..#..', '.....', '..#..', '.###.', '#####']),
  curse: P(['#...#', '.#.#.', '..#..', '.#.#.', '#...#']),
  teach: P(['.###.', '#...#', '#.#.#', '#...#', '.###.']),
  meteor: P(['...##', '..##.', '.##..', '##...', '#####']),
  rain: P(['.###.', '.....', '#.#.#', '#.#.#', '.....']),
  food: P(['..#..', '.###.', '..#..', '.#...', '.#...']),
  terraform: P(['#####', '.....', '.###.', '.....', '#####']),
  forest: P(['..#..', '.###.', '.###.', '..#..', '.#...']),
  erase: P(['#####', '.###.', '..#..', '.###.', '#####']),
  plague: P(['.###.', '#...#', '..#..', '#...#', '.###.']),
  spawn: P(['..#..', '.###.', '#####', '.###.', '..#..']),
  genesis: P(['..#..', '.###.', '#####', '.###.', '#####']),
  heart: P(['.#.#.', '#####', '#####', '.###.', '..#..']),
  brain: P(['.###.', '#####', '#####', '.###.', '.....']),
  zh: P(['#####', '..#..', '.###.', '..#..', '#####']),
  en: P(['###.#', '#..#.', '###..', '#..#.', '###.#']),
}

export default function PixelIcon({
  name,
  size = 5,
  scale = 2,
  color = '#e8dcc0',
  style,
}: {
  name: IconName
  size?: number
  scale?: number
  color?: string
  style?: React.CSSProperties
}) {
  const rows = ICONS[name] ?? ICONS.god
  const shadows: string[] = []
  for (let y = 0; y < rows.length && y < size; y++) {
    const row = rows[y]
    for (let x = 0; x < row.length && x < size; x++) {
      if (row[x] === '#') {
        shadows.push(`${x * scale}px ${y * scale}px 0 ${color}`)
      }
    }
  }
  return (
    <span
      aria-hidden
      style={{
        display: 'inline-block',
        width: scale,
        height: scale,
        boxShadow: shadows.join(', '),
        marginRight: (size + 1) * scale,
        imageRendering: 'pixelated',
        flex: '0 0 auto',
        ...style,
      }}
    />
  )
}
