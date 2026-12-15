export type LaunchTarget =
  | 'riotclient'
  | 'valorant'
  | 'leagueoflegends'
  | 'teamfighttactics'

export type LaunchMode = 'game' | 'launcher'

export type ActiveView = 'main' | 'add' | 'edit' | 'settings'

export interface Account {
  id: number
  label: string
  username: string
  password: string
  active: boolean
  preferred_launch_via?: LaunchTarget
  last_used_at?: number
  valorant_rank?: string
  valorant_tier?: number
  lol_rank?: string
  rank_updated_at?: number
}

export interface LocalApiStatus {
  riot_client_connected: boolean
  league_client_connected: boolean
}

export interface FormData {
  label: string
  username: string
  password: string
}

export interface LaunchStatus {
  accountId?: number
  status:
    | 'launching'
    | 'waiting_window'
    | 'waiting_login'
    | 'filling_password'
    | 'completed'
    | 'error'
  message: string
  progress?: number
}

export interface SettingsState {
  riot_client_path: string
  auto_hide_after_launch: boolean
  show_username: boolean
  launch_on_startup: boolean
  accent_color: string
  launch_mode: LaunchMode
}

export interface ToastState {
  title: string
  subtitle?: string
  type: 'success' | 'error' | 'info'
}

export interface ActionFeedback {
  status: 'success' | 'warn'
  label: string
  hint?: string
}

export interface RowRankFeedback {
  status: 'success' | 'error'
  title: string
}
