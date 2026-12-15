import React from 'react'
import {
  AlertCircle,
  Check,
  FolderOpen,
  Gamepad2,
  Monitor,
  Palette,
  Power,
  RefreshCw,
} from 'lucide-react'
import { ACCENT_PRESETS, normalizeHex } from '../theme'
import { ActionFeedback, LaunchMode, LocalApiStatus, SettingsState } from '../types'

interface SettingsViewProps {
  settings: SettingsState
  setSettings: React.Dispatch<React.SetStateAction<SettingsState>>
  hexInput: string
  setHexInput: React.Dispatch<React.SetStateAction<string>>
  localStatus: LocalApiStatus
  accountsCount: number
  isSyncingRanks: boolean
  syncFeedback: ActionFeedback | null
  detectingPath: boolean
  detectFeedback: ActionFeedback | null
  settingsScrollRef: React.RefObject<HTMLDivElement>
  onSelectAccentColor: (hex: string) => void
  onSelectLaunchMode: (mode: LaunchMode) => void
  onToggleStartup: (enabled: boolean) => void
  onFetchRanks: () => void
  onDetectRiotClient: () => void
  onSetCustomPath: (path: string | null) => void
  onShowToast: (
    title: string,
    type?: 'success' | 'error' | 'info',
    subtitle?: string
  ) => void
  onQuit: () => void
  onDone: () => void
}

export function SettingsView({
  settings,
  setSettings,
  hexInput,
  setHexInput,
  localStatus,
  accountsCount,
  isSyncingRanks,
  syncFeedback,
  detectingPath,
  detectFeedback,
  settingsScrollRef,
  onSelectAccentColor,
  onSelectLaunchMode,
  onToggleStartup,
  onFetchRanks,
  onDetectRiotClient,
  onSetCustomPath,
  onShowToast,
  onQuit,
  onDone,
}: SettingsViewProps) {
  return (
    <div key="settings" className="view-stage">
      <div className="settings-scroll" ref={settingsScrollRef}>
        <div className="settings-group-label">Accent Theme</div>
        <div className="settings-card">
          <div className="settings-card-header">
            <div className="settings-card-icon brand">
              <Palette size={15} aria-hidden="true" />
            </div>
            <div className="settings-card-meta">
              <div className="settings-card-title">Secondary Color</div>
              <div className="settings-card-desc">
                Highlights, icons &amp; active indicators
              </div>
            </div>
          </div>
          <div className="settings-card-body">
            <div
              className="accent-swatches"
              role="radiogroup"
              aria-label="Accent color presets"
            >
              {ACCENT_PRESETS.map((preset) => {
                const isSelected =
                  settings.accent_color.toLowerCase() === preset.hex.toLowerCase()
                return (
                  <button
                    key={preset.name}
                    type="button"
                    className={`accent-swatch ${isSelected ? 'selected' : ''}`}
                    style={{ '--swatch-color': preset.hex } as React.CSSProperties}
                    onClick={() => onSelectAccentColor(preset.hex)}
                    title={preset.name}
                    aria-label={preset.name}
                    aria-checked={isSelected}
                    role="radio"
                  >
                    {isSelected && <Check size={11} strokeWidth={3} />}
                  </button>
                )
              })}
            </div>

            <div className="hex-picker-row">
              <label
                className="hex-color-preview"
                style={{ background: settings.accent_color }}
                title="Open color picker"
              >
                <input
                  type="color"
                  value={settings.accent_color}
                  onChange={(e) => onSelectAccentColor(e.target.value)}
                  aria-label="Custom color picker"
                />
              </label>
              <input
                type="text"
                className="form-input compact hex-code-input"
                value={hexInput}
                maxLength={7}
                spellCheck={false}
                autoComplete="off"
                placeholder="#d4ff00"
                onChange={(e) => {
                  const val = e.target.value
                  setHexInput(val)
                  const valid = normalizeHex(val)
                  if (valid) {
                    onSelectAccentColor(valid)
                  }
                }}
                onBlur={() => setHexInput(settings.accent_color)}
                aria-label="Hex color value"
              />
              <span className="hex-picker-tag">HEX</span>
            </div>
          </div>
        </div>

        <div className="settings-group-label">Launch Behavior</div>
        <div className="launch-mode-grid" role="radiogroup" aria-label="Launch mode">
          <button
            type="button"
            className={`launch-mode-option ${settings.launch_mode === 'game' ? 'active' : ''}`}
            onClick={() => onSelectLaunchMode('game')}
            role="radio"
            aria-checked={settings.launch_mode === 'game'}
          >
            <span className="launch-mode-icon">
              <Gamepad2 size={14} aria-hidden="true" />
            </span>
            <span className="launch-mode-text">
              <span className="launch-mode-title">Open Game</span>
              <span className="launch-mode-desc">Sign in &amp; launch game</span>
            </span>
          </button>
          <button
            type="button"
            className={`launch-mode-option ${settings.launch_mode === 'launcher' ? 'active' : ''}`}
            onClick={() => onSelectLaunchMode('launcher')}
            role="radio"
            aria-checked={settings.launch_mode === 'launcher'}
          >
            <span className="launch-mode-icon">
              <Monitor size={14} aria-hidden="true" />
            </span>
            <span className="launch-mode-text">
              <span className="launch-mode-title">Launcher Only</span>
              <span className="launch-mode-desc">Riot Client only</span>
            </span>
          </button>
        </div>

        <div className="settings-group-label">Preferences</div>
        <div className="toggle-row">
          <div className="toggle-label">
            <span className="toggle-title">Show username on card</span>
            <span className="toggle-desc">
              Display Riot username under each account
            </span>
          </div>
          <label className="toggle-switch">
            <input
              type="checkbox"
              checked={settings.show_username}
              onChange={(e) => {
                const checked = e.target.checked
                localStorage.setItem('swiftriot_show_username', String(checked))
                setSettings((prev) => ({ ...prev, show_username: checked }))
              }}
            />
            <span className="toggle-thumb" />
          </label>
        </div>

        <div className="toggle-row">
          <div className="toggle-label">
            <span className="toggle-title">Auto-hide after launch</span>
            <span className="toggle-desc">
              Hide popup once Riot Client login completes
            </span>
          </div>
          <label className="toggle-switch">
            <input
              type="checkbox"
              checked={settings.auto_hide_after_launch}
              onChange={(e) => {
                const checked = e.target.checked
                localStorage.setItem('swiftriot_auto_hide', String(checked))
                setSettings((prev) => ({
                  ...prev,
                  auto_hide_after_launch: checked,
                }))
              }}
            />
            <span className="toggle-thumb" />
          </label>
        </div>

        <div className="toggle-row">
          <div className="toggle-label">
            <span className="toggle-title">Launch on Windows startup</span>
            <span className="toggle-desc">
              Start SwiftRiot silently in the system tray
            </span>
          </div>
          <label className="toggle-switch">
            <input
              type="checkbox"
              checked={settings.launch_on_startup}
              onChange={(e) => onToggleStartup(e.target.checked)}
            />
            <span className="toggle-thumb" />
          </label>
        </div>

        <div className="settings-group-label">Auto Rank Scan</div>
        <div className="settings-card">
          <div className="settings-card-header">
            <div className="settings-card-icon">
              <RefreshCw size={15} aria-hidden="true" />
            </div>
            <div className="settings-card-meta">
              <div className="settings-card-title">Local Client Watcher</div>
              <div className="settings-card-desc">
                Automatically scans ranks when Valorant or League opens
              </div>
            </div>
          </div>
          <div className="settings-card-body">
            <div className="local-status-grid">
              <div className="local-status-pill" title="Riot Client local session">
                <span
                  className={`local-status-dot ${
                    localStatus.riot_client_connected ? 'online' : ''
                  }`}
                />
                <span>
                  Riot: {localStatus.riot_client_connected ? 'Ready' : 'Offline'}
                </span>
              </div>
              <div className="local-status-pill" title="League Client LCU session">
                <span
                  className={`local-status-dot ${
                    localStatus.league_client_connected ? 'online' : ''
                  }`}
                />
                <span>
                  LoL: {localStatus.league_client_connected ? 'Ready' : 'Closed'}
                </span>
              </div>
            </div>

            <div className="settings-inline-actions">
              <button
                type="button"
                className={`btn btn-secondary btn-sm ${
                  isSyncingRanks
                    ? 'btn-state-busy'
                    : syncFeedback?.status === 'success'
                      ? 'btn-state-success'
                      : syncFeedback?.status === 'warn'
                        ? 'btn-state-warn'
                        : ''
                }`}
                style={{ flex: 1 }}
                onClick={onFetchRanks}
                disabled={isSyncingRanks || accountsCount === 0}
              >
                {!isSyncingRanks && syncFeedback ? (
                  <>
                    {syncFeedback.status === 'success' ? (
                      <Check size={13} />
                    ) : (
                      <AlertCircle size={13} />
                    )}
                    <span>{syncFeedback.label}</span>
                  </>
                ) : (
                  <>
                    <RefreshCw
                      size={13}
                      className={isSyncingRanks ? 'spinning' : ''}
                    />
                    <span>
                      {isSyncingRanks ? 'Scanning...' : 'Scan Active Ranks'}
                    </span>
                  </>
                )}
              </button>
            </div>

            {!isSyncingRanks && syncFeedback?.hint && (
              <div className={`sync-feedback-hint ${syncFeedback.status}`}>
                {syncFeedback.hint}
              </div>
            )}
          </div>
        </div>

        <div className="settings-group-label">Client Path</div>
        <div className="settings-card">
          <div className="settings-card-header">
            <div className="settings-card-icon">
              <Monitor size={15} aria-hidden="true" />
            </div>
            <div className="settings-card-meta">
              <div className="settings-card-title">Riot Client Path</div>
              <div className="settings-card-desc">
                {settings.riot_client_path === 'Not detected'
                  ? 'Not detected automatically'
                  : 'Executable located'}
              </div>
            </div>
          </div>
          <div className="settings-card-body">
            <div className="path-pill">{settings.riot_client_path}</div>
            <div className="settings-inline-actions">
              <button
                type="button"
                className={`btn btn-secondary btn-sm ${
                  detectingPath
                    ? 'btn-state-busy'
                    : detectFeedback?.status === 'success'
                      ? 'btn-state-success'
                      : detectFeedback?.status === 'warn'
                        ? 'btn-state-warn'
                        : ''
                }`}
                style={{ flex: 1 }}
                onClick={onDetectRiotClient}
                disabled={detectingPath}
              >
                {!detectingPath && detectFeedback ? (
                  <>
                    {detectFeedback.status === 'success' ? (
                      <Check size={13} />
                    ) : (
                      <AlertCircle size={13} />
                    )}
                    <span>{detectFeedback.label}</span>
                  </>
                ) : (
                  <>
                    <RefreshCw
                      size={13}
                      className={detectingPath ? 'spinning' : ''}
                    />
                    <span>{detectingPath ? 'Detecting...' : 'Auto-Detect'}</span>
                  </>
                )}
              </button>
              <button
                type="button"
                className="btn btn-secondary btn-sm"
                style={{ flex: 1 }}
                onClick={async () => {
                  try {
                    const { open } = await import('@tauri-apps/plugin-dialog')
                    const path = await open({
                      title: 'Select RiotClientServices.exe',
                      filters: [
                        { name: 'Riot Client Executable', extensions: ['exe'] },
                      ],
                      multiple: false,
                    })
                    if (path && typeof path === 'string') {
                      onSetCustomPath(path)
                    }
                  } catch (e) {
                    console.error('File dialog failed:', e)
                    onShowToast('Failed to open file dialog', 'error')
                  }
                }}
              >
                <FolderOpen size={13} />
                <span>Browse...</span>
              </button>
            </div>
          </div>
        </div>
      </div>

      <div className="action-bar">
        <button
          type="button"
          className="btn btn-danger-outline"
          onClick={onQuit}
          style={{ flex: 1 }}
        >
          <Power size={14} aria-hidden="true" />
          <span>Quit</span>
        </button>
        <button
          type="button"
          className="btn btn-primary"
          onClick={onDone}
          style={{ flex: 1.35 }}
        >
          <Check size={14} aria-hidden="true" />
          <span>Done</span>
        </button>
      </div>
    </div>
  )
}
