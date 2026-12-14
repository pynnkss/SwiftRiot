import React, { useState, useEffect, useRef, useCallback, useLayoutEffect } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { Plus, Monitor, Trash2, Edit2, Cog, X, ChevronDown, User, Lock, Tag, Loader2, CheckCircle, AlertCircle, Keyboard, ArrowLeft, Key, Save, Eye, EyeOff } from 'lucide-react'

interface Account {
  id: number
  label: string
  username: string
  password: string
  active: boolean
  preferred_launch_via?: LaunchTarget
  last_used_at?: number
  valorant_rank?: string
  lol_rank?: string
  rank_updated_at?: number
}

type LaunchTarget = 'riotclient' | 'valorant' | 'leagueoflegends' | 'teamfighttactics'

type ActiveView = 'main' | 'add' | 'edit' | 'settings'

interface FormData {
  label: string
  username: string
  password: string
}

interface LaunchStatus {
  status: 'launching' | 'waiting_login' | 'filling_password' | 'completed' | 'error'
  message: string
}

interface Settings {
  riot_api_key: string
  riot_client_path: string
  auto_hide_after_launch: boolean
}

const LAUNCH_TARGETS: { value: LaunchTarget; label: string; icon: React.ReactNode }[] = [
  { value: 'riotclient', label: 'Riot Client', icon: <Monitor size={14} /> },
  { value: 'valorant', label: 'Valorant', icon: <span style={{fontWeight: 700, fontSize: 11}}>VAL</span> },
  { value: 'leagueoflegends', label: 'League of Legends', icon: <span style={{fontWeight: 700, fontSize: 11}}>LOL</span> },
  { value: 'teamfighttactics', label: 'Teamfight Tactics', icon: <span style={{fontWeight: 700, fontSize: 11}}>TFT</span> },
]

function App() {
  const [accounts, setAccounts] = useState<Account[]>([])
  const [activeView, setActiveView] = useState<ActiveView>('main')
  const [editingAccount, setEditingAccount] = useState<Account | null>(null)
  const [formData, setFormData] = useState<FormData>({
    label: '',
    username: '',
    password: '',
  })
  const [launchTarget, setLaunchTarget] = useState<LaunchTarget>('valorant')
  const [launchingId, setLaunchingId] = useState<number | null>(null)
  const [dropdownOpen, setDropdownOpen] = useState(false)
  const [launchStatus, setLaunchStatus] = useState<LaunchStatus | null>(null)
  const [showTrayTip, setShowTrayTip] = useState(false)
  const [settings, setSettings] = useState<Settings>({ riot_api_key: '', riot_client_path: '', auto_hide_after_launch: true })
  const [fetchingRanks, setFetchingRanks] = useState<Set<number>>(new Set())
  const [detectingPath, setDetectingPath] = useState(false)
  const [isLaunching, setIsLaunching] = useState(false)
  const [showPassword, setShowPassword] = useState(false)
  const [showApiKey, setShowApiKey] = useState(false)
  const [statusPill, setStatusPill] = useState<{ message: string; type: 'success' | 'error' | 'info' } | null>(null)
  const [isReady, setIsReady] = useState(false)
  const accountsListRef = useRef<HTMLDivElement>(null)
  const addFormRef = useRef<HTMLDivElement>(null)
  const dropdownRef = useRef<HTMLDivElement>(null)
  const mainContentRef = useRef<HTMLDivElement>(null)
  const contentRef = useRef<HTMLDivElement>(null)
  const windowShownRef = useRef(false)
  const updateWindowRef = useRef<() => Promise<void>>()

  const showToast = useCallback((message: string, type: 'success' | 'error' | 'info' = 'success') => {
    setStatusPill({ message, type })
    setTimeout(() => {
      setStatusPill(null)
    }, 2000)
  }, [])

  const loadAccounts = async () => {
    try {
      await invoke('load_accounts')
      const loaded = await invoke<Account[]>('get_accounts')
      setAccounts(loaded)
      const target = await invoke<LaunchTarget>('get_launch_target')
      setLaunchTarget(target)

      const apiKey = await invoke<string | null>('get_riot_api_key')
      if (apiKey) {
        setSettings(prev => ({ ...prev, riot_api_key: apiKey }))
      }

      const detectedPath = await invoke<string | null>('get_riot_client_path_cmd')
      setSettings(prev => ({ ...prev, riot_client_path: detectedPath || 'Not detected' }))

      // Load auto-hide preference
      const autoHide = localStorage.getItem('swiftriot_auto_hide')
      if (autoHide !== null) {
        setSettings(prev => ({ ...prev, auto_hide_after_launch: autoHide === 'true' }))
      }

      const hasSeenTrayTip = localStorage.getItem('swiftriot_tray_tip')
      if (!hasSeenTrayTip && loaded.length > 0) {
        setShowTrayTip(true)
        localStorage.setItem('swiftriot_tray_tip', 'true')
      }
    } catch (e) {
      console.error('Failed to load accounts:', e)
      showToast('Failed to load accounts', 'error')
    }
  }

  const handleFetchRanks = async (accountId?: number) => {
    if (!settings.riot_api_key) {
      showToast('Please set your Riot API key in Settings first', 'error')
      setActiveView('settings')
      return
    }

    if (accountId) {
      setFetchingRanks(prev => new Set(prev).add(accountId))
      try {
        await invoke('fetch_account_ranks', { id: accountId })
        showToast('Ranks updated', 'success')
        await loadAccounts()
      } catch (e) {
        console.error('Failed to fetch ranks:', e)
        showToast('Failed to fetch ranks', 'error')
      } finally {
        setFetchingRanks(prev => {
          const next = new Set(prev)
          next.delete(accountId)
          return next
        })
      }
    } else {
      setFetchingRanks(new Set(accounts.map(a => a.id)))
      try {
        await invoke('fetch_all_ranks')
        showToast('All ranks updated', 'success')
        await loadAccounts()
      } catch (e) {
        console.error('Failed to fetch ranks:', e)
        showToast('Failed to fetch ranks', 'error')
      } finally {
        setFetchingRanks(new Set())
      }
    }
  }

  const handleSaveSettings = async () => {
    try {
      await invoke('set_riot_api_key', {
        key: settings.riot_api_key || null
      })
      localStorage.setItem('swiftriot_auto_hide', String(settings.auto_hide_after_launch))
      showToast('Settings saved', 'success')
      setActiveView('main')
    } catch (e) {
      console.error('Failed to save settings:', e)
      showToast('Failed to save settings', 'error')
    }
  }

  const handleDetectRiotClient = async () => {
    setDetectingPath(true)
    try {
      const result = await invoke<string>('debug_find_riot_client')
      const path = result.startsWith('Found: ') ? result.slice(7) : 'Not detected'
      setSettings(prev => ({ ...prev, riot_client_path: path }))
      showToast(result, 'info')
    } catch (e) {
      console.error('Detection failed:', e)
      showToast('Detection failed', 'error')
    } finally {
      setDetectingPath(false)
    }
  }

  const handleSetCustomRiotClientPath = async (path: string | null) => {
    try {
      await invoke('set_custom_riot_client_path', { path })
      if (path) {
        setSettings(prev => ({ ...prev, riot_client_path: path }))
        showToast('Custom Riot Client path saved', 'success')
      } else {
        const detected = await invoke<string | null>('get_riot_client_path_cmd')
        setSettings(prev => ({ ...prev, riot_client_path: detected || 'Not detected' }))
        showToast('Custom path cleared, using auto-detection', 'info')
      }
    } catch (e) {
      console.error('Failed to set custom path:', e)
      showToast('Failed to save custom path', 'error')
    }
  }

  const handleAddAccount = async (e: React.FormEvent) => {
    e.preventDefault()
    if (!formData.label.trim() || !formData.username.trim() || !formData.password) return

    try {
      if (editingAccount) {
        await invoke('update_account', {
          account: { ...formData, id: editingAccount.id, active: editingAccount.active }
        })
        showToast('Account updated', 'success')
      } else {
        await invoke('add_account', { newAccount: formData })
        showToast('Account added', 'success')
      }
      setActiveView('main')
      setEditingAccount(null)
      resetForm()
      await loadAccounts()
    } catch (e) {
      console.error('Failed to save account:', e)
      const errorMessage = e instanceof Error ? e.message : String(e)
      showToast(`Failed to save account: ${errorMessage}`, 'error')
    }
  }

  const handleLaunchAccount = async (account: Account) => {
    setLaunchStatus(null)
    setLaunchingId(account.id)
    setLaunchStatus({ status: 'launching', message: 'Opening client...' })
    setIsLaunching(true)

    try {
      await invoke('launch_account', { id: account.id, target: launchTarget })
      await loadAccounts()
      // Auto-hide after successful launch if enabled
      if (settings.auto_hide_after_launch) {
        const window = getCurrentWindow()
        window.hide()
      }
    } catch (e) {
      console.error('Launch failed:', e)
      showToast('Launch failed', 'error')
      setLaunchStatus({ status: 'error', message: e instanceof Error ? e.message : String(e) })
    } finally {
      setLaunchingId(null)
    }
  }

  const handleTypeNow = async (accountId: number) => {
    const account = accounts.find(a => a.id === accountId)
    if (!account) return

    setLaunchStatus({ status: 'waiting_login', message: 'Manual credential fill triggered...' })
    try {
      await invoke('fill_credentials_now', {
        username: account.username,
        password: account.password
      })
      setLaunchStatus({ status: 'completed', message: 'Credentials filled manually' })
      showToast('Credentials filled', 'success')
    } catch (e) {
      console.error('Manual fill failed:', e)
      showToast('Manual fill failed', 'error')
      setLaunchStatus({ status: 'error', message: e instanceof Error ? e.message : String(e) })
    }
  }

  const handleDeleteAccount = async (id: number) => {
    if (!window.confirm('Delete this account?')) return
    try {
      await invoke('delete_account', { id })
      showToast('Account deleted', 'success')
      await loadAccounts()
    } catch (e) {
      console.error('Delete failed:', e)
      showToast('Delete failed', 'error')
    }
  }

  const openEditView = (account: Account) => {
    setEditingAccount(account)
    setFormData({
      label: account.label,
      username: account.username,
      password: account.password,
    })
    setShowPassword(false)
    setActiveView('edit')
    setTimeout(() => {
      const input = addFormRef.current?.querySelector('input[id="label"]') as HTMLInputElement
      input?.focus()
    }, 50)
  }

  const openAddView = () => {
    setEditingAccount(null)
    resetForm()
    setShowPassword(false)
    setActiveView('add')
    setTimeout(() => {
      const input = addFormRef.current?.querySelector('input[id="label"]') as HTMLInputElement
      input?.focus()
    }, 50)
  }

  const openSettingsView = () => {
    setActiveView('settings')
  }

  const goBack = () => {
    setActiveView('main')
    setEditingAccount(null)
    resetForm()
    setShowPassword(false)
    setDropdownOpen(false)
  }

  const resetForm = () => {
    setFormData({ label: '', username: '', password: '' })
  }

  const handleQuit = async () => {
    try {
      await invoke('quit_app')
    } catch (e) {
      console.error('Quit failed:', e)
    }
  }

  const handleLaunchTargetChange = async (target: LaunchTarget, e?: React.MouseEvent) => {
    if (e) {
      e.stopPropagation()
      e.preventDefault()
    }
    try {
      await invoke('set_launch_target', { target })
      setLaunchTarget(target)
      setTimeout(() => setDropdownOpen(false), 0)
      showToast(`Launch target set to ${LAUNCH_TARGETS.find(t => t.value === target)?.label}`, 'info')
    } catch (e) {
      console.error('Failed to set launch target:', e)
      showToast('Failed to set launch target', 'error')
    }
  }

  useEffect(() => {
    loadAccounts()
    const handleFocus = () => loadAccounts()
    window.addEventListener('focus', handleFocus)
    return () => window.removeEventListener('focus', handleFocus)
  }, [])

  useEffect(() => {
    const handleBlur = (e: FocusEvent) => {
      if (isLaunching && e.relatedTarget === null) {
        window.focus()
      }
    }
    window.addEventListener('blur', handleBlur)
    return () => window.removeEventListener('blur', handleBlur)
  }, [isLaunching])

  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        goBack()
      }
    }
    window.addEventListener('keydown', handleKeyDown)
    return () => window.removeEventListener('keydown', handleKeyDown)
  }, [])

  useEffect(() => {
    const handleClickOutside = (e: MouseEvent) => {
      if (!dropdownOpen) return
      if (dropdownRef.current && !dropdownRef.current.contains(e.target as Node)) {
        setDropdownOpen(false)
      }
    }
    document.addEventListener('mousedown', handleClickOutside)
    return () => document.removeEventListener('mousedown', handleClickOutside)
  }, [dropdownOpen])

  useEffect(() => {
    const unlisten = listen<LaunchStatus>('launch_status', (event) => {
      const payload = event.payload
      if (payload.status === 'completed' || payload.status === 'error') {
        setTimeout(() => setLaunchStatus(null), 2000)
      }
      setLaunchStatus(payload)
    })
    return () => { unlisten.then(fn => fn()) }
  }, [])

  useEffect(() => {
    const unlisten = listen('tauri://focus', () => loadAccounts())
    return () => { unlisten.then(fn => fn()) }
  }, [])

  useEffect(() => {
    let intervalId: ReturnType<typeof setInterval>

    const checkLaunching = async () => {
      try {
        const launching = await invoke<boolean>('get_is_launching')
        setIsLaunching(launching)
      } catch (e) {
        console.error('Failed to get is_launching:', e)
      }
    }

    checkLaunching()
    intervalId = setInterval(checkLaunching, 200)
    return () => clearInterval(intervalId)
  }, [])

  // Dynamic window height - anchored bottom-right (tray-style), atomic SetWindowPos in Rust
  useLayoutEffect(() => {
    if (!isReady) return
    const container = contentRef.current
    const accountsList = accountsListRef.current
    if (!container) return

    let mounted = true

    const updateWindow = async () => {
      if (!mounted || !container) return

      // Measure true natural content height using getBoundingClientRect for sub-pixel accuracy
      const contentHeight = Math.ceil(container.getBoundingClientRect().height)

      // Allow account list to scroll ONLY if capped at 85% screen height
      if (accountsList) {
        const maxHeight = Math.floor(window.screen.availHeight * 0.85)
        const isCapped = contentHeight > maxHeight
        accountsList.style.overflowY = isCapped ? 'auto' : 'visible'
        accountsList.style.maxHeight = isCapped ? `${maxHeight - 100}px` : 'none'
      }

      // Delegate atomic anchored resize to Rust (SetWindowPos - no jitter, no ACL issues)
      try {
        await invoke('resize_window_anchored', { logicalHeight: contentHeight })
      } catch (err) {
        console.error('[resize] failed:', err)
      }
    }

    // Store for manual calls
    updateWindowRef.current = updateWindow

    // Initial measure (fire and forget)
    updateWindow()

    // Observe content changes
    const resizeObserver = new ResizeObserver(() => {
      if (mounted) updateWindow()
    })
    resizeObserver.observe(container)

    return () => {
      mounted = false
      resizeObserver.disconnect()
      if (accountsList) {
        accountsList.style.overflowY = 'visible'
        accountsList.style.maxHeight = 'none'
      }
    }
  }, [isReady, activeView, accounts.length])

  // Show window after data loaded and layout settled
  useEffect(() => {
    if (windowShownRef.current || isReady) return

    const showWindow = async () => {
      // 1. Load all data FIRST
      await loadAccounts()

      // 2. Mark ready so layout effect can measure
      setIsReady(true)

      // 3. Wait for two animation frames so full Main view (accounts + LAUNCH VIA footer) is painted
      await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))

      // 4. Wait for fonts to be ready for accurate measurement
      await document.fonts.ready

      // 5. Backup: extra 100ms for any late layout shifts
      await new Promise(r => setTimeout(r, 100))

      // 6. Always reset to main view on startup
      setActiveView('main')
      setEditingAccount(null)
      setDropdownOpen(false)

      // 7. Measure now that window will be visible - use Math.max for robustness
      const container = contentRef.current
      if (!container) return

      const contentHeight = Math.ceil(Math.max(
        container.scrollHeight,
        container.getBoundingClientRect().height
      ))

      try {
        // 8. Resize THEN show (anchored bottom-right via SetWindowPos)
        await invoke('resize_window_anchored', { logicalHeight: contentHeight })
        await getCurrentWindow().show()
        windowShownRef.current = true
      } catch (err) {
        console.error('[show] failed:', err)
      }
    }

    showWindow()
  }, [])

  const currentTarget = LAUNCH_TARGETS.find(t => t.value === launchTarget)

  // ===== MAIN VIEW =====
  if (activeView === 'main') {
    return (
      <div className="app" role="application" aria-label="SwiftRiot" ref={mainContentRef}>
        <div ref={contentRef} style={{display: 'flex', flexDirection: 'column', width: '340px', height: 'fit-content'}}>
          <div className="header">
            <div className="header-brand">
              <Monitor className="header-brand-mark" aria-hidden="true" />
              <span className="header-brand-text">SwiftRiot</span>
            </div>
            <div className="header-actions">
              <button
                className="icon-btn"
                onClick={openSettingsView}
                aria-label="Settings"
                title="Settings"
              >
                <Cog size={14} aria-hidden="true" />
              </button>
              <button
                className="icon-btn close"
                onClick={handleQuit}
                aria-label="Quit SwiftRiot"
                title="Quit"
              >
                <X size={14} aria-hidden="true" />
              </button>
            </div>
          </div>

          {/* Status Pill - non-blocking notification below header */}
          {statusPill && (
            <div className="status-pill show" role="status" aria-live="polite">
              <div className="status-pill-content">
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden="true">
                  {statusPill.type === 'success' && <polyline points="20 6 9 17 4 12" />}
                  {statusPill.type === 'error' && <circle cx="12" cy="12" r="10" />}
                  {statusPill.type === 'error' && <line x1="15" y1="9" x2="9" y2="15" />}
                  {statusPill.type === 'error' && <line x1="9" y1="9" x2="15" y2="15" />}
                  {statusPill.type === 'info' && <circle cx="12" cy="12" r="10" />}
                  {statusPill.type === 'info' && <line x1="12" y1="16" x2="12" y2="12" />}
                  {statusPill.type === 'info' && <line x1="12" y1="8" x2="12.01" y2="8" />}
                </svg>
                <span>{statusPill.message}</span>
              </div>
            </div>
          )}

          <div className="section-header">
            <span className="section-title">Accounts</span>
            <button
              className="section-action"
              onClick={openAddView}
              aria-label="Add account"
            >
              <Plus size={12} aria-hidden="true" style={{marginRight: 4}} />
              Add
            </button>
          </div>

          <div className="accounts-list" ref={accountsListRef} role="listbox" aria-label="Accounts">
            {accounts.length === 0 ? (
              <div className="empty-state">
                <div className="empty-state-icon">
                  <User size={24} aria-hidden="true" />
                </div>
                <div className="empty-state-title">No accounts yet</div>
                <div className="empty-state-desc">Click "Add" to add your first Riot account</div>
              </div>
            ) : (
              accounts.map((account) => (
                <div
                  key={account.id}
                  className={`account-row ${account.active ? 'active' : ''} ${launchingId === account.id ? 'launching' : ''}`}
                  onClick={() => handleLaunchAccount(account)}
                  onKeyDown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); handleLaunchAccount(account); }}}
                  role="option"
                  aria-selected={account.active}
                  aria-label={`${account.label}, ${account.active ? 'active' : 'inactive'}`}
                  tabIndex={0}
                >
                  <div
                    className={`account-indicator ${account.active ? 'active' : 'inactive'}`}
                    aria-label={account.active ? 'Active account' : 'Inactive account'}
                  >
                    <CheckCircle size={10} aria-hidden="true" />
                  </div>
                  <div className="account-info">
                    <div className="account-label">{account.label}</div>
                    <div className="account-username">
                      <User size={11} aria-hidden="true" style={{marginRight: 6, verticalAlign: 'middle'}} />
                      {account.username}
                    </div>
                  </div>
                  <div style={{display: 'flex', alignItems: 'center', gap: 6}}>
                    {account.valorant_rank && (
                      <span className="account-rank valorant" title="Valorant Rank">
                        <span style={{fontWeight: 700, fontSize: 9, marginRight: 2}}>VAL</span>
                        {account.valorant_rank}
                      </span>
                    )}
                    {account.lol_rank && (
                      <span className="account-rank lol" title="League of Legends Rank">
                        <span style={{fontWeight: 700, fontSize: 9, marginRight: 2}}>LOL</span>
                        {account.lol_rank}
                      </span>
                    )}
                    {!account.valorant_rank && !account.lol_rank && settings.riot_api_key && (
                      <button
                        onClick={(e) => { e.stopPropagation(); handleFetchRanks(account.id); }}
                        className="account-rank fetch"
                        disabled={fetchingRanks.has(account.id)}
                        title="Fetch ranks"
                      >
                        {fetchingRanks.has(account.id) ? (
                          <Loader2 size={10} className="spinning" />
                        ) : (
                          'Fetch Rank'
                        )}
                      </button>
                    )}
                  </div>
                  <div className="account-actions">
                    <button
                      onClick={(e) => { e.stopPropagation(); openEditView(account); }}
                      className="icon-btn"
                      aria-label={`Edit ${account.label}`}
                    >
                      <Edit2 size={14} aria-hidden="true" />
                    </button>
                    <button
                      onClick={(e) => { e.stopPropagation(); handleDeleteAccount(account.id); }}
                      className="icon-btn delete"
                      aria-label={`Delete ${account.label}`}
                    >
                      <Trash2 size={14} aria-hidden="true" />
                    </button>
                  </div>
                </div>
              ))
            )}
          </div>

          <div className="hairline-divider" />

          {/* Launch Status Feedback */}
          {launchStatus && (
            <div className="launch-status">
              {launchStatus.status === 'launching' && <Loader2 size={14} className="spinning" style={{color: 'var(--accent)'}} />}
              {launchStatus.status === 'waiting_login' && <Loader2 size={14} className="spinning" style={{color: 'var(--accent)'}} />}
              {launchStatus.status === 'filling_password' && <Loader2 size={14} className="spinning" style={{color: 'var(--accent)'}} />}
              {launchStatus.status === 'completed' && <CheckCircle size={14} style={{color: 'var(--success)'}} />}
              {launchStatus.status === 'error' && <AlertCircle size={14} style={{color: 'var(--error)'}} />}
              <span style={{flex: 1, fontSize: '12px'}}>{launchStatus.message}</span>
              {(launchStatus.status === 'waiting_login' || launchStatus.status === 'filling_password' || launchStatus.status === 'error') && launchingId && (
                <button
                  className="btn btn-primary launch-status-btn"
                  onClick={() => handleTypeNow(launchingId!)}
                  title="Manually fill credentials now (if auto-detection failed)"
                >
                  <span style={{display: 'flex', alignItems: 'center', gap: '4px'}}>
                    <Keyboard size={12} />
                    Type Now
                  </span>
                </button>
              )}
            </div>
          )}

          {/* LAUNCH VIA Footer - pinned at bottom of main view */}
          <div className="launch-via-section" ref={dropdownRef}>
            <div className="launch-via-label">Launch via</div>
            <div className="launch-via-selector">
              <button
                className="launch-via-selected"
                onClick={() => setDropdownOpen(!dropdownOpen)}
                aria-expanded={dropdownOpen}
                aria-haspopup="listbox"
                aria-label={`Current launch target: ${currentTarget?.label}`}
              >
                <div className="dropdown-selected" style={{display: 'flex', alignItems: 'center', gap: 8, width: '100%'}}>
                  {currentTarget?.icon}
                  <span>{currentTarget?.label}</span>
                </div>
              </button>
              <button
                className="launch-via-chevron"
                onClick={() => setDropdownOpen(!dropdownOpen)}
                aria-label="Open launch target menu"
              >
                <ChevronDown size={18} className={dropdownOpen ? 'rotated' : ''} aria-hidden="true" />
              </button>
            </div>
            <div
              className={`launch-via-dropdown ${dropdownOpen ? 'show' : ''}`}
              role="listbox"
              aria-label="Select launch target"
              aria-hidden={!dropdownOpen}
            >
              {LAUNCH_TARGETS.map((target) => (
                <button
                  key={target.value}
                  className={`launch-via-option ${launchTarget === target.value ? 'selected' : ''}`}
                  onClick={(e) => handleLaunchTargetChange(target.value, e)}
                  role="option"
                  aria-selected={launchTarget === target.value}
                >
                  {target.icon}
                  <span>{target.label}</span>
                </button>
              ))}
            </div>
          </div>

        {showTrayTip && (
          <div
            className="status-pill show info"
            role="status"
            aria-live="polite"
            style={{ margin: '8px 12px 12px', pointerEvents: 'auto' }}
          >
            <div className="status-pill-content">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden="true">
                <circle cx="12" cy="12" r="10" />
                <line x1="12" y1="16" x2="12" y2="12" />
                <line x1="12" y1="8" x2="12.01" y2="8" />
              </svg>
              <span style={{fontSize: '12px', lineHeight: '1.4', flex: 1}}>
                <strong>Tip:</strong> Right-click the SwiftRiot icon in your system tray (bottom-right) → "Pin to taskbar" to keep it always visible.
              </span>
              <button
                onClick={() => setShowTrayTip(false)}
                style={{background: 'none', border: 'none', color: 'var(--text-muted)', cursor: 'pointer', padding: '0 4px'}}
                aria-label="Dismiss"
              >
                ✕
              </button>
            </div>
          </div>
        )}
        </div>
      </div>
    )
  }

  // ===== ADD / EDIT ACCOUNT VIEW =====
  if (activeView === 'add' || activeView === 'edit') {
    return (
      <div className="app" role="application" aria-label="SwiftRiot" ref={mainContentRef}>
        <div ref={contentRef} style={{display: 'flex', flexDirection: 'column', width: '340px', height: 'fit-content'}}>
          <div className="header">
            <div className="header-brand">
              <Monitor className="header-brand-mark" aria-hidden="true" />
              <span className="header-brand-text">SwiftRiot</span>
            </div>
            <div className="header-actions">
              <button
                className="icon-btn close"
                onClick={handleQuit}
                aria-label="Quit SwiftRiot"
                title="Quit"
              >
                <X size={14} aria-hidden="true" />
              </button>
            </div>
          </div>

          {/* Status Pill */}
          {statusPill && (
            <div className="status-pill show" role="status" aria-live="polite">
              <div className="status-pill-content">
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden="true">
                  {statusPill.type === 'success' && <polyline points="20 6 9 17 4 12" />}
                  {statusPill.type === 'error' && <circle cx="12" cy="12" r="10" />}
                  {statusPill.type === 'error' && <line x1="15" y1="9" x2="9" y2="15" />}
                  {statusPill.type === 'error' && <line x1="9" y1="9" x2="15" y2="15" />}
                  {statusPill.type === 'info' && <circle cx="12" cy="12" r="10" />}
                  {statusPill.type === 'info' && <line x1="12" y1="16" x2="12" y2="12" />}
                  {statusPill.type === 'info' && <line x1="12" y1="8" x2="12.01" y2="8" />}
                </svg>
                <span>{statusPill.message}</span>
              </div>
            </div>
          )}

          <div className="sub-header" ref={addFormRef}>
            <button className="icon-btn" onClick={goBack} aria-label="Back to accounts">
              <ArrowLeft size={18} aria-hidden="true" />
            </button>
            <h2 className="sub-title">{editingAccount ? 'Edit Account' : 'Add Account'}</h2>
          </div>

          <form id="account-form" onSubmit={handleAddAccount} className="form-section">
            <div className="form-group">
              <label htmlFor="label" className="form-label">
                <Tag size={14} aria-hidden="true" style={{marginRight: 6, verticalAlign: 'middle'}} />
                Account Label
              </label>
              <input
                type="text"
                id="label"
                className="form-input"
                placeholder="e.g. Main, Smurf, Alt"
                value={formData.label}
                onChange={(e) => setFormData(prev => ({ ...prev, label: e.target.value }))}
                required
                autoComplete="off"
                autoCorrect="off"
                autoCapitalize="off"
                spellCheck={false}
              />
            </div>

            <div style={{display: 'flex', gap: '12px'}}>
              <div className="form-group" style={{flex: 1}}>
                <label htmlFor="username" className="form-label">
                  <User size={14} aria-hidden="true" style={{marginRight: 6, verticalAlign: 'middle'}} />
                  Username / Email
                </label>
                <input
                  type="text"
                  id="username"
                  className="form-input"
                  placeholder="your@email.com"
                  value={formData.username}
                  onChange={(e) => setFormData(prev => ({ ...prev, username: e.target.value }))}
                  required
                  autoComplete="off"
                  autoCorrect="off"
                  autoCapitalize="off"
                  spellCheck={false}
                />
              </div>
              <div className="form-group" style={{flex: 1}}>
                <label htmlFor="password" className="form-label">
                  <Lock size={14} aria-hidden="true" style={{marginRight: 6, verticalAlign: 'middle'}} />
                  Password
                </label>
                <div className="password-wrapper">
                  <input
                    type={showPassword ? 'text' : 'password'}
                    id="password"
                    className="form-input"
                    placeholder="••••••••"
                    value={formData.password}
                    onChange={(e) => setFormData(prev => ({ ...prev, password: e.target.value }))}
                    required
                    autoComplete="new-password"
                    autoCorrect="off"
                    autoCapitalize="off"
                    spellCheck={false}
                  />
                  <button
                    type="button"
                    className="password-toggle"
                    onClick={() => setShowPassword(!showPassword)}
                    aria-label={showPassword ? 'Hide password' : 'Show password'}
                    aria-pressed={showPassword}
                  >
                    {showPassword ? <EyeOff size={18} aria-hidden="true" /> : <Eye size={18} aria-hidden="true" />}
                  </button>
                </div>
              </div>
            </div>

          </form>

          <div className="action-bar">
            <button
              type="button"
              className="btn btn-secondary"
              onClick={goBack}
              style={{ flex: 1 }}
            >
              Cancel
            </button>
            <button
              type="submit"
              form="account-form"
              className="btn btn-primary"
              disabled={!formData.label.trim() || !formData.username.trim() || !formData.password}
              style={{ flex: 1 }}
            >
              <Save size={14} aria-hidden="true" />
              {editingAccount ? 'Save Changes' : 'Save Account'}
            </button>
          </div>

        </div>
      </div>
    )
  }

  // ===== SETTINGS VIEW =====
  if (activeView === 'settings') {
    return (
      <div className="app" role="application" aria-label="SwiftRiot" ref={mainContentRef}>
        <div ref={contentRef} style={{display: 'flex', flexDirection: 'column', width: '340px', height: 'fit-content'}}>
        <div className="header">
          <div className="header-brand">
            <Monitor className="header-brand-mark" aria-hidden="true" />
            <span className="header-brand-text">SwiftRiot</span>
          </div>
          <div className="header-actions">
            <button
              className="icon-btn close"
              onClick={handleQuit}
              aria-label="Quit SwiftRiot"
              title="Quit"
            >
              <X size={14} aria-hidden="true" />
            </button>
          </div>
        </div>

        {/* Status Pill */}
        {statusPill && (
          <div className="status-pill show" role="status" aria-live="polite">
            <div className="status-pill-content">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden="true">
                {statusPill.type === 'success' && <polyline points="20 6 9 17 4 12" />}
                {statusPill.type === 'error' && <circle cx="12" cy="12" r="10" />}
                {statusPill.type === 'error' && <line x1="15" y1="9" x2="9" y2="15" />}
                {statusPill.type === 'error' && <line x1="9" y1="9" x2="15" y2="15" />}
                {statusPill.type === 'info' && <circle cx="12" cy="12" r="10" />}
                {statusPill.type === 'info' && <line x1="12" y1="16" x2="12" y2="12" />}
                {statusPill.type === 'info' && <line x1="12" y1="8" x2="12.01" y2="8" />}
              </svg>
              <span>{statusPill.message}</span>
            </div>
          </div>
        )}

        <div className="sub-view">
          <div className="sub-header">
            <button className="icon-btn" onClick={goBack} aria-label="Back to accounts">
              <ArrowLeft size={18} aria-hidden="true" />
            </button>
            <h2 className="sub-title">Settings</h2>
          </div>

          <div style={{flex: 1, overflow: 'auto', padding: '0 12px'}}>
            <div className="settings-card">
              <div className="settings-card-header">
                <div className="settings-card-icon" style={{background: 'var(--accent)', color: 'var(--canvas)'}}>
                  <Monitor size={20} aria-hidden="true" />
                </div>
                <div>
                  <div className="settings-card-title">SwiftRiot</div>
                  <div className="settings-card-desc">Version 1.0.0</div>
                </div>
              </div>
            </div>

            {/* Riot API Key Section - SINGLE CARD */}
            <div className="settings-card" style={{marginTop: '12px'}}>
              <div className="settings-card-header">
                <div className="settings-card-icon">
                  <Key size={18} aria-hidden="true" />
                </div>
                <div>
                  <div className="settings-card-title">Riot API Key</div>
                  <div className="settings-card-desc">Required to fetch Valorant and League of Legends ranks.</div>
                </div>
              </div>
              <div className="settings-card-body">
                <a href="https://developer.riotgames.com/" target="_blank" rel="noopener noreferrer" style={{color: 'var(--accent)', textDecoration: 'none', fontSize: '11px', display: 'block', marginBottom: '12px'}}>
                  Get your API key here
                </a>
                <div className="form-group">
                  <div className="password-wrapper">
                    <input
                      type={showApiKey ? 'text' : 'password'}
                      className="form-input"
                      placeholder="RGAPI-xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx"
                      value={settings.riot_api_key}
                      onChange={(e) => setSettings(prev => ({ ...prev, riot_api_key: e.target.value }))}
                      autoComplete="off"
                    />
                    <button
                      type="button"
                      className="password-toggle"
                      onClick={() => setShowApiKey(!showApiKey)}
                      aria-label={showApiKey ? 'Hide API key' : 'Show API key'}
                      aria-pressed={showApiKey}
                    >
                      {showApiKey ? <EyeOff size={18} aria-hidden="true" /> : <Eye size={18} aria-hidden="true" />}
                    </button>
                  </div>
                </div>
                <div className="action-bar" style={{marginTop: '8px'}}>
                  <button
                    className="btn btn-primary"
                    style={{ flex: 1 }}
                    onClick={handleSaveSettings}
                  >
                    <Save size={14} aria-hidden="true" />
                    Save API Key
                  </button>
                  <button
                    className="btn btn-secondary"
                    onClick={() => {
                      setSettings(prev => ({ ...prev, riot_api_key: '' }))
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
                    className="btn btn-secondary rank-fetch-btn"
                    onClick={() => handleFetchRanks()}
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
            </div>

            {/* Riot Client Path Section - only show if auto-detection failed */}
            {settings.riot_client_path === 'Not detected' && (
              <div className="settings-card" style={{marginTop: '12px'}}>
                <div className="settings-card-header">
                  <div className="settings-card-icon">
                    <Monitor size={18} aria-hidden="true" />
                  </div>
                  <div>
                    <div className="settings-card-title">Riot Client Path</div>
                    <div className="settings-card-desc">Auto-detection failed. Set a custom path or re-run detection.</div>
                  </div>
                </div>
                <div className="settings-card-body">
                  <div className="action-bar" style={{marginBottom: '8px'}}>
                    <button
                      className="btn btn-secondary"
                      style={{ flex: 1 }}
                      onClick={handleDetectRiotClient}
                      disabled={detectingPath}
                    >
                      {detectingPath ? (
                        <span style={{display: 'flex', alignItems: 'center', gap: 6, justifyContent: 'center'}}>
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
                          const { open } = await import('@tauri-apps/plugin-dialog')
                          const path = await open({
                            title: 'Select RiotClientServices.exe',
                            filters: [{ name: 'Riot Client Executable', extensions: ['exe'] }],
                            multiple: false
                          })
                          if (path && typeof path === 'string') {
                            handleSetCustomRiotClientPath(path)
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
                </div>
              </div>
            )}

            {/* Auto-hide after launch toggle */}
            <div className="settings-card" style={{marginTop: '12px'}}>
              <div className="settings-card-header">
                <div className="settings-card-icon">
                  <Monitor size={18} aria-hidden="true" />
                </div>
                <div>
                  <div className="settings-card-title">Auto-hide after launch</div>
                  <div className="settings-card-desc">Hide SwiftRiot automatically once Riot Client login succeeds.</div>
                </div>
              </div>
              <div className="settings-card-body">
                <div className="toggle-row">
                  <div className="toggle-label">
                    <span className="toggle-title">Auto-hide after launch</span>
                    <span className="toggle-desc">Enabled by default</span>
                  </div>
                  <label className="toggle-switch">
                    <input
                      type="checkbox"
                      checked={settings.auto_hide_after_launch}
                      onChange={(e) => setSettings(prev => ({ ...prev, auto_hide_after_launch: e.target.checked }))}
                    />
                    <span className="toggle-thumb" />
                  </label>
                </div>
              </div>
            </div>

            <div style={{marginTop: '16px', paddingTop: '16px', borderTop: '1px solid var(--divider)'}}>
              <button
                className="btn btn-secondary"
                style={{ width: '100%', justifyContent: 'center' }}
                onClick={handleQuit}
              >
                <X size={16} aria-hidden="true" />
                Quit SwiftRiot
              </button>
            </div>
          </div>

          <div className="action-bar">
            <button
              type="button"
              className="btn btn-secondary"
              onClick={goBack}
              style={{ flex: 1 }}
            >
              <ArrowLeft size={14} aria-hidden="true" style={{marginRight: 6}} />
              Back
            </button>
            <button
              type="button"
              className="btn btn-primary"
              onClick={handleSaveSettings}
              style={{ flex: 1 }}
            >
              <Save size={14} aria-hidden="true" />
              Save Settings
            </button>
          </div>
        </div>

        </div>
      </div>
    )
  }

  return null
}

export default App