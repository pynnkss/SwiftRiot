import { Account } from './types'

export interface AccentPreset {
  name: string
  hex: string
}

export const ACCENT_PRESETS: AccentPreset[] = [
  { name: 'Blue', hex: '#3b82f6' },
  { name: 'Green', hex: '#22c55e' },
  { name: 'Yellow', hex: '#d4ff00' },
  { name: 'Red', hex: '#ef4444' },
  { name: 'Orange', hex: '#f97316' },
  { name: 'Purple', hex: '#a855f7' },
  { name: 'Pink', hex: '#ec4899' },
]

export function normalizeHex(input: string): string | null {
  const clean = input.trim().replace(/^#/, '')
  if (!/^[0-9a-fA-F]{6}$/.test(clean)) return null
  return `#${clean.toLowerCase()}`
}

function adjustHexBrightness(hex: string, amount: number): string {
  const r = parseInt(hex.slice(1, 3), 16)
  const g = parseInt(hex.slice(3, 5), 16)
  const b = parseInt(hex.slice(5, 7), 16)
  const clamp = (v: number) => Math.max(0, Math.min(255, Math.round(v)))
  const mix = (c: number) =>
    amount >= 0 ? clamp(c + (255 - c) * amount) : clamp(c * (1 + amount))
  return `#${[mix(r), mix(g), mix(b)]
    .map((n) => n.toString(16).padStart(2, '0'))
    .join('')}`
}

export function applyAccentTheme(hexInput: string) {
  const hex = normalizeHex(hexInput) || '#d4ff00'
  const r = parseInt(hex.slice(1, 3), 16)
  const g = parseInt(hex.slice(3, 5), 16)
  const b = parseInt(hex.slice(5, 7), 16)
  const luminance = (0.299 * r + 0.587 * g + 0.114 * b) / 255
  const textOnAccent = luminance > 0.58 ? '#040405' : '#ffffff'

  const root = document.documentElement
  root.style.setProperty('--accent', hex)
  root.style.setProperty('--surface-border-focus', hex)
  root.style.setProperty('--accent-hover', adjustHexBrightness(hex, 0.2))
  root.style.setProperty('--accent-press', adjustHexBrightness(hex, -0.16))
  root.style.setProperty('--accent-rgb', `${r}, ${g}, ${b}`)
  root.style.setProperty('--accent-on', textOnAccent)
  root.style.setProperty('--text-on-accent', textOnAccent)
}

export function getValorantTierNumber(account: Account): number | null {
  if (typeof account.valorant_tier === 'number') {
    if (
      account.valorant_tier === 0 ||
      (account.valorant_tier >= 3 && account.valorant_tier <= 27)
    ) {
      return account.valorant_tier
    }
    return 0
  }
  if (!account.valorant_rank) return null
  const rank = account.valorant_rank.trim().toLowerCase()
  if (rank === 'unranked') return 0
  if (rank === 'radiant') return 27

  const bases: Record<string, number> = {
    iron: 3,
    bronze: 6,
    silver: 9,
    gold: 12,
    platinum: 15,
    diamond: 18,
    ascendant: 21,
    immortal: 24,
  }
  const parts = rank.split(/\s+/)
  const base = bases[parts[0]]
  if (!base) return null
  const div = parseInt(parts[1] || '1', 10)
  if (Number.isNaN(div) || div < 1 || div > 3) return base
  return base + (div - 1)
}

const LOL_TIERS = new Set([
  'unranked',
  'iron',
  'bronze',
  'silver',
  'gold',
  'platinum',
  'emerald',
  'diamond',
  'master',
  'grandmaster',
  'challenger',
])

export function getLolTierSlug(lolRank?: string): string | null {
  if (!lolRank) return null
  const firstWord = lolRank.trim().toLowerCase().split(/\s+/)[0]
  return LOL_TIERS.has(firstWord) ? firstWord : 'unranked'
}

export function formatRelativeTime(unixSeconds?: number): string | null {
  if (!unixSeconds) return null
  const diff = Math.max(0, Math.floor(Date.now() / 1000) - unixSeconds)
  if (diff < 60) return 'just now'
  if (diff < 3600) return `${Math.floor(diff / 60)}m ago`
  if (diff < 86400) return `${Math.floor(diff / 3600)}h ago`
  if (diff < 604800) return `${Math.floor(diff / 86400)}d ago`
  return null
}
