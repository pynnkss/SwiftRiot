import { open } from '@tauri-apps/plugin-dialog'
import { invoke } from '@tauri-apps/api/core'
import { Monitor, Loader2, X, XCircle } from 'lucide-react'

interface Settings {
  riot_api_key: string
  riot_client_path: string
}

interface SettingsModalProps {
  isOpen: boolean
  onClose: () => void
  settings: Settings
  onSettingsChange: (settings: Partial<Settings>) => void
  onSaveSettings: () => void
  onDetectRiotClient: () => void
  onSetCustomRiotClientPath: (path: string | null) => void
  detectingPath: boolean
  fetchingRanks: Set<number>
  onFetchRanks: () => void
  onQuit: () => void
  showToast: (message: string, type: 'success' | 'error' | 'info') => void
}

export function SettingsModal({
  isOpen,
  onClose,
  settings,
  onSettingsChange,
  onSaveSettings,
  onDetectRiotClient,
  onSetCustomRiotClientPath,
  detectingPath,
  fetchingRanks,
  onFetchRanks,
  onQuit,
  showToast
}: SettingsModalProps) {
  if (!isOpen) return null

  return (
    <div className="modal-overlay" onClick={(e) => { if (e.target === e.currentTarget) { onClose(); } }}>
      <div className="modal" role="dialog" aria-modal="true" aria-labelledby="settings-title" style={{ maxWidth: '380px' }}>
        <div className="modal-header">
          <h3 id="settings-title" className="modal-title">Settings</h3>
          <button
            className="modal-close"
            onClick={onClose}
            aria-label="Close"
          >
            <X size={18} aria-hidden="true" />
          </button>
        </div>
        <div style={{ display: 'flex', flexDirection: 'column', gap: '16px' }}>
          <div style={{ padding: '16px', background: 'var(--bg-secondary)', borderRadius: '8px', border: '1px solid var(--border)' }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: '12px' }}>
              <div style={{ width: '40px', height: '40px', borderRadius: '8px', background: 'var(--accent)', display: 'flex', alignItems: 'center', justifyContent: 'center' }}>
                <Monitor size={20} color="#fff" aria-hidden="true" />
              </div>
              <div>
                <div style={{ fontWeight: 600, fontSize: '14px' }}>SwiftRiot</div>
                <div style={{ fontSize: '12px', color: 'var(--text-muted)' }}>Version 1.0.0</div>
              </div>
            </div>
          </div>

          {/* Riot API Key Section */}
          <div style={{ padding: '16px', background: 'var(--bg-secondary)', borderRadius: '8px', border: '1px solid var(--border)' }}>
            <div style={{ fontWeight: 600, fontSize: '13px', marginBottom: '12px', color: 'var(--text-primary)' }}>
              Riot API Key
            </div>
            <div style={{ fontSize: '11px', color: 'var(--text-muted)', marginBottom: '12px', lineHeight: '1.4' }}>
              Required to fetch Valorant and League of Legends ranks.
              <a href="https://developer.riotgames.com/" target="_blank" rel="noopener noreferrer" style={{color: 'var(--accent)', textDecoration: 'none'}}>
                Get your API key here
              </a>
            </div>
            <div className="form-group">
              <input
                type="password"
                className="form-input"
                placeholder="RGAPI-xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx"
                value={settings.riot_api_key}
                onChange={(e) => onSettingsChange({ riot_api_key: e.target.value })}
                autoComplete="off"
              />
            </div>
            <div style={{ display: 'flex', gap: '8px' }}>
              <button
                className="btn btn-primary"
                style={{ flex: 1 }}
                onClick={onSaveSettings}
              >
                Save API Key
              </button>
              <button
                className="btn btn-secondary"
                onClick={() => {
                  onSettingsChange({ riot_api_key: '' })
                  invoke('set_riot_api_key', { key: null })
                  showToast('API key cleared', 'info')
                }}
                style={{ flex: 1 }}
              >
                Clear
              </button>
            </div>
            {settings.riot_api_key && (
              <button
                className="btn btn-secondary"
                style={{ width: '100%', justifyContent: 'center', marginTop: '8px' }}
                onClick={onFetchRanks}
                disabled={fetchingRanks.size > 0}
              >
                {fetchingRanks.size > 0 ? (
                  <span style={{display: 'flex', alignItems: 'center', gap: 6}}>
                    <Loader2 size={14} className="spinning" />
                    Fetching All Ranks...
                  </span>
                ) : (
                  'Fetch Ranks for All Accounts'
                )}
              </button>
            )}
          </div>

          {/* Riot Client Path Section */}
          <div style={{ padding: '16px', background: 'var(--bg-secondary)', borderRadius: '8px', border: '1px solid var(--border)' }}>
            <div style={{ fontWeight: 600, fontSize: '13px', marginBottom: '12px', color: 'var(--text-primary)', display: 'flex', alignItems: 'center', gap: '8px' }}>
              <Monitor size={18} color="var(--accent)" aria-hidden="true" />
              Riot Client Path
            </div>
            <div style={{ fontSize: '11px', color: 'var(--text-muted)', marginBottom: '12px', lineHeight: '1.4' }}>
              Auto-detected path:{' '}
              <span style={{ color: 'var(--text-secondary)', background: 'var(--bg-tertiary)', padding: '2px 6px', borderRadius: '4px', fontSize: '10px', fontFamily: 'monospace' }}>
                {settings.riot_client_path}
              </span>
            </div>
            <div style={{ display: 'flex', gap: '8px', marginBottom: '8px' }}>
              <button
                className="btn btn-secondary"
                style={{ flex: 1 }}
                onClick={onDetectRiotClient}
                disabled={detectingPath}
              >
                {detectingPath ? (
                  <span style={{display: 'flex', alignItems: 'center', gap: 6}}>
                    <Loader2 size={14} className="spinning" />
                    Detecting...
                  </span>
                ) : (
                  'Auto-Detect Path'
                )}
              </button>
              <button
                className="btn btn-primary"
                style={{ flex: 1 }}
                onClick={async () => {
                  try {
                    const path = await open({
                      title: 'Select RiotClientServices.exe',
                      filters: [{ name: 'Riot Client Executable', extensions: ['exe'] }],
                      multiple: false
                    })
                    if (path && typeof path === 'string') {
                      onSetCustomRiotClientPath(path)
                    }
                  } catch (e) {
                    console.error('File dialog failed:', e)
                    showToast('Failed to open file dialog', 'error')
                  }
                }}
              >
                Browse...
              </button>
            </div>
            {settings.riot_client_path && settings.riot_client_path !== 'Not detected' && (
              <button
                className="btn btn-secondary"
                style={{ width: '100%', justifyContent: 'center' }}
                onClick={() => onSetCustomRiotClientPath(null)}
              >
                Clear Custom Path (Use Auto-Detection)
              </button>
            )}
          </div>

          <div style={{ borderTop: '1px solid var(--border)', paddingTop: '16px' }}>
            <button
              className="btn btn-secondary"
              style={{ width: '100%', justifyContent: 'center' }}
              onClick={onQuit}
            >
              <XCircle size={16} aria-hidden="true" />
              Quit SwiftRiot
            </button>
          </div>
        </div>
      </div>
    </div>
  )
}