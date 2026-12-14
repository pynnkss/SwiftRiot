import React, { useState, useEffect, useRef, useCallback, useLayoutEffect } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import {
  Plus,
  Monitor,
  Trash2,
  Edit2,
  Settings as SettingsIcon,
  X,
  ChevronDown,
  User,
  UserPlus,
  Lock,
  Tag,
  Loader2,
  Check,
  CheckCircle,
  AlertCircle,
  Info,
  Keyboard,
  ArrowLeft,
  Key,
  Save,
  Eye,
  EyeOff,
  ShieldCheck,
  FolderOpen,
  RefreshCw,
  ExternalLink,
} from 'lucide-react'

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

interface SettingsState {
  riot_api_key: string
  riot_client_path: string
  auto_hide_after_launch: boolean
}

const LAUNCH_TARGETS: {
  value: LaunchTarget
  label: string
  badge: React.ReactNode
}[] = [
  {
    value: 'riotclient',
    label: 'Riot Client',
    badge: (
      <span className="launch-target-badge riotclient" aria-hidden="true">
        <Monitor size={12} />
      </span>
    ),
  },
  {
    value: 'valorant',
    label: 'Valorant',
    badge: (
      <span className="launch-target-badge valorant" aria-hidden="true">
        VAL
      </span>
    ),
  },
  {
    value: 'leagueoflegends',
    label: 'League of Legends',
    badge: (
      <span className="launch-target-badge leagueoflegends" aria-hidden="true">
        LOL
      </span>
    ),
  },
  {
    value: 'teamfighttactics',
    label: 'Teamfight Tactics',
    badge: (
      <span className="launch-target-badge teamfighttactics" aria-hidden="true">
        TFT
      </span>
    ),
  },
]

function SwiftRiotMark() {
  return (
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" aria-hidden="true">
      <path
        d="M13.5 2.5L4.5 14H11.5L10.5 21.5L19.5 10H12.5L13.5 2.5Z"
        fill="currentColor"
        stroke="currentColor"
        strokeWidth="1.5"
        strokeLinejoin="round"
      />
    </svg>
  )
}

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
  const [confirmDeleteId, setConfirmDeleteId] = useState<number | null>(null)
  const [dropdownOpen, setDropdownOpen] = useState(false)
  const [launchStatus, setLaunchStatus] = useState<LaunchStatus | null>(null)
  const [showTrayTip, setShowTrayTip] = useState(false)
  const [settings, setSettings] = useState<SettingsState>({
    riot_api_key: '',
    riot_client_path: '',
    auto_hide_after_launch: true,
  })
  const [fetchingRanks, setFetchingRanks] = useState<Set<number>>(new Set())
  const [detectingPath, setDetectingPath] = useState(false)
  const [isLaunching, setIsLaunching] = useState(false)
  const [showPassword, setShowPassword] = useState(false)
  const [showApiKey, setShowApiKey] = useState(false)
  const [statusPill, setStatusPill] = useState<{
    message: string
    type: 'success' | 'error' | 'info'
  } | null>(null)
  const [isReady, setIsReady] = useState(false)

  const accountsListRef = useRef<HTMLDivElement>(null)
  const addFormRef = useRef<HTMLFormElement>(null)
  const dropdownRef = useRef<HTMLDivElement>(null)
  const mainContentRef = useRef<HTMLDivElement>(null)
  const contentRef = useRef<HTMLDivElement>(null)
  const windowShownRef = useRef(false)
  const updateWindowRef = useRef<() => Promise<void>>()
  const toastTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null)
  const deleteTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null)

  const showToast = useCallback(
    (message: string, type: 'success' | 'error' | 'info' = 'success') => {
      if (toastTimerRef.current) {
        clearTimeout(toastTimerRef.current)
      }
      setStatusPill({ message, type })
      toastTimerRef.current = setTimeout(() => {
        setStatusPill(null)
      }, 2400)
    },
    []
  )

  const loadAccounts = async () => {
    try {
      await invoke('load_accounts')
      const loaded = await invoke<Account[]>('get_accounts')
      setAccounts(loaded)
      const target = await invoke<LaunchTarget>('get_launch_target')
      setLaunchTarget(target)

      const apiKey = await invoke<string | null>('get_riot_api_key')
      if (apiKey !== null) {
        setSettings((prev) => ({ ...prev, riot_api_key: apiKey }))
      }

      const detectedPath = await invoke<string | null>('get_riot_client_path_cmd')
      setSettings((prev) => ({
        ...prev,
        riot_client_path: detectedPath || 'Not detected',
      }))

      const autoHide = localStorage.getItem('swiftriot_auto_hide')
      if (autoHide !== null) {
        setSettings((prev) => ({
          ...prev,
          auto_hide_after_launch: autoHide === 'true',
        }))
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
      showToast('Set your Riot API key in Settings first', 'error')
      setActiveView('settings')
      return
    }

    if (accountId) {
      setFetchingRanks((prev) => new Set(prev).add(accountId))
      try {
        await invoke('fetch_account_ranks', { id: accountId })
        showToast('Ranks updated', 'success')
        await loadAccounts()
      } catch (e) {
        console.error('Failed to fetch ranks:', e)
        showToast('Failed to fetch ranks', 'error')
      } finally {
        setFetchingRanks((prev) => {
          const next = new Set(prev)
          next.delete(accountId)
          return next
        })
      }
    } else {
      setFetchingRanks(new Set(accounts.map((a) => a.id)))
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
        key: settings.riot_api_key || null,
      })
      localStorage.setItem(
        'swiftriot_auto_hide',
        String(settings.auto_hide_after_launch)
      )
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
      setSettings((prev) => ({ ...prev, riot_client_path: path }))
      showToast(result, path === 'Not detected' ? 'error' : 'info')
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
        setSettings((prev) => ({ ...prev, riot_client_path: path }))
        showToast('Custom Riot Client path saved', 'success')
      } else {
        const detected = await invoke<string | null>('get_riot_client_path_cmd')
        setSettings((prev) => ({
          ...prev,
          riot_client_path: detected || 'Not detected',
        }))
        showToast('Using auto-detected path', 'info')
      }
    } catch (e) {
      console.error('Failed to set custom path:', e)
      showToast('Failed to save custom path', 'error')
    }
  }

  const resetForm = () => {
    setFormData({ label: '', username: '', password: '' })
  }

  const handleAddAccount = async (e: React.FormEvent) => {
    e.preventDefault()
    if (!formData.label.trim() || !formData.username.trim() || !formData.password)
      return

    try {
      if (editingAccount) {
        await invoke('update_account', {
          account: {
            ...formData,
            id: editingAccount.id,
            active: editingAccount.active,
          },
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
    if (confirmDeleteId === account.id) return
    setLaunchStatus({ status: 'launching', message: `Launching ${account.label}...` })
    setLaunchingId(account.id)
    setIsLaunching(true)

    try {
      await invoke('launch_account', { id: account.id, target: launchTarget })
      await loadAccounts()
      if (settings.auto_hide_after_launch) {
        const window = getCurrentWindow()
        window.hide()
      }
    } catch (e) {
      console.error('Launch failed:', e)
      showToast('Launch failed', 'error')
      setLaunchStatus({
        status: 'error',
        message: e instanceof Error ? e.message : String(e),
      })
    } finally {
      setLaunchingId(null)
    }
  }

  const handleTypeNow = async (accountId: number) => {
    const account = accounts.find((a) => a.id === accountId)
    if (!account) return

    setLaunchStatus({
      status: 'waiting_login',
      message: 'Filling credentials manually...',
    })
    try {
      await invoke('fill_credentials_now', {
        username: account.username,
        password: account.password,
      })
      setLaunchStatus({
        status: 'completed',
        message: 'Credentials filled manually',
      })
      showToast('Credentials filled', 'success')
    } catch (e) {
      console.error('Manual fill failed:', e)
      showToast('Manual fill failed', 'error')
      setLaunchStatus({
        status: 'error',
        message: e instanceof Error ? e.message : String(e),
      })
    }
  }

  const requestDeleteAccount = (id: number) => {
    if (deleteTimerRef.current) {
      clearTimeout(deleteTimerRef.current)
    }
    setConfirmDeleteId(id)
    deleteTimerRef.current = setTimeout(() => {
      setConfirmDeleteId(null)
    }, 3500)
  }

  const cancelDeleteAccount = () => {
    if (deleteTimerRef.current) {
      clearTimeout(deleteTimerRef.current)
    }
    setConfirmDeleteId(null)
  }

  const handleDeleteAccount = async (id: number) => {
    if (deleteTimerRef.current) {
      clearTimeout(deleteTimerRef.current)
    }
    setConfirmDeleteId(null)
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
    setConfirmDeleteId(null)
    setEditingAccount(account)
    setFormData({
      label: account.label,
      username: account.username,
      password: account.password,
    })
    setShowPassword(false)
    setActiveView('edit')
    setTimeout(() => {
      const input = addFormRef.current?.querySelector(
        'input[id="label"]'
      ) as HTMLInputElement
      input?.focus()
    }, 50)
  }

  const openAddView = () => {
    setConfirmDeleteId(null)
    setEditingAccount(null)
    resetForm()
    setShowPassword(false)
    setActiveView('add')
    setTimeout(() => {
      const input = addFormRef.current?.querySelector(
        'input[id="label"]'
      ) as HTMLInputElement
      input?.focus()
    }, 50)
  }

  const openSettingsView = () => {
    setConfirmDeleteId(null)
    setDropdownOpen(false)
    setActiveView('settings')
  }

  const goBack = useCallback(() => {
    setActiveView('main')
    setEditingAccount(null)
    setFormData({ label: '', username: '', password: '' })
    setShowPassword(false)
    setDropdownOpen(false)
    setConfirmDeleteId(null)
  }, [])

  const handleQuit = async () => {
    try {
      await invoke('quit_app')
    } catch (e) {
      console.error('Quit failed:', e)
    }
  }

  const handleLaunchTargetChange = async (
    target: LaunchTarget,
    e?: React.MouseEvent
  ) => {
    if (e) {
      e.stopPropagation()
      e.preventDefault()
    }
    try {
      await invoke('set_launch_target', { target })
      setLaunchTarget(target)
      setTimeout(() => setDropdownOpen(false), 0)
      showToast(
        `Launch target: ${LAUNCH_TARGETS.find((t) => t.value === target)?.label}`,
        'info'
      )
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
        if (dropdownOpen) {
          setDropdownOpen(false)
          return
        }
        if (confirmDeleteId !== null) {
          cancelDeleteAccount()
          return
        }
        if (activeView !== 'main') {
          goBack()
        }
      }
    }
    window.addEventListener('keydown', handleKeyDown)
    return () => window.removeEventListener('keydown', handleKeyDown)
  }, [activeView, dropdownOpen, confirmDeleteId, goBack])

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
        setTimeout(() => setLaunchStatus(null), 2200)
      }
      setLaunchStatus(payload)
    })
    return () => {
      unlisten.then((fn) => fn())
    }
  }, [])

  useEffect(() => {
    const unlisten = listen('tauri://focus', () => loadAccounts())
    return () => {
      unlisten.then((fn) => fn())
    }
  }, [])

  useEffect(() => {
    const checkLaunching = async () => {
      try {
        const launching = await invoke<boolean>('get_is_launching')
        setIsLaunching(launching)
      } catch (e) {
        console.error('Failed to get is_launching:', e)
      }
    }

    checkLaunching()
    const intervalId = setInterval(checkLaunching, 200)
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

      const contentHeight = Math.ceil(container.offsetHeight)

      if (accountsList) {
        const maxHeight = Math.floor(window.screen.availHeight * 0.85)
        const isCapped = contentHeight > maxHeight
        accountsList.style.overflowY = isCapped ? 'auto' : 'visible'
        accountsList.style.maxHeight = isCapped ? `${maxHeight - 100}px` : 'none'
      }

      try {
        await invoke('resize_window_anchored', { logicalHeight: contentHeight })
      } catch (err) {
        console.error('[resize] failed:', err)
      }
    }

    updateWindowRef.current = updateWindow
    updateWindow()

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
      await loadAccounts()
      setIsReady(true)

      await new Promise((r) =>
        requestAnimationFrame(() => requestAnimationFrame(r))
      )
      await document.fonts.ready
      await new Promise((r) => setTimeout(r, 100))

      setActiveView('main')
      setEditingAccount(null)
      setDropdownOpen(false)

      const container = contentRef.current
      if (!container) return

      const contentHeight = Math.ceil(container.offsetHeight)

      try {
        await invoke('resize_window_anchored', { logicalHeight: contentHeight })
        await getCurrentWindow().show()
        windowShownRef.current = true
      } catch (err) {
        console.error('[show] failed:', err)
      }
    }

    showWindow()
  }, [])

  const currentTarget =
    LAUNCH_TARGETS.find((t) => t.value === launchTarget) || LAUNCH_TARGETS[0]

  const renderStatusPill = () => {
    if (!statusPill) return null
    return (
      <div
        className={`status-pill ${statusPill.type}`}
        role="status"
        aria-live="polite"
      >
        <div className="status-pill-content">
          {statusPill.type === 'success' && (
            <CheckCircle
              size={14}
              className="status-pill-icon"
              aria-hidden="true"
            />
          )}
          {statusPill.type === 'error' && (
            <AlertCircle
              size={14}
              className="status-pill-icon"
              aria-hidden="true"
            />
          )}
          {statusPill.type === 'info' && (
            <Info size={14} className="status-pill-icon" aria-hidden="true" />
          )}
          <span>{statusPill.message}</span>
        </div>
      </div>
    )
  }

  return (
    <div className="app" role="application" aria-label="SwiftRiot" ref={mainContentRef}>
      <div className="app-content" ref={contentRef}>
        {/* ===== HEADER ===== */}
        {activeView === 'main' ? (
          <div className="header">
            <div className="header-brand">
              <span className="header-brand-badge">
                <SwiftRiotMark />
              </span>
              <span className="header-brand-text">SwiftRiot</span>
            </div>
            <div className="header-actions">
              <button
                className="icon-btn"
                onClick={openSettingsView}
                aria-label="Settings"
                title="Settings"
              >
                <SettingsIcon aria-hidden="true" />
              </button>
              <button
                className="icon-btn close"
                onClick={handleQuit}
                aria-label="Quit SwiftRiot"
                title="Quit"
              >
                <X aria-hidden="true" />
              </button>
            </div>
          </div>
        ) : (
          <div className="header">
            <button
              className="icon-btn"
              onClick={goBack}
              aria-label="Back to accounts"
              title="Back"
            >
              <ArrowLeft aria-hidden="true" />
            </button>
            <h2 className="header-sub-title">
              {activeView === 'settings'
                ? 'Settings'
                : editingAccount
                  ? 'Edit Account'
                  : 'Add Account'}
            </h2>
            <button
              className="icon-btn close"
              onClick={handleQuit}
              aria-label="Quit SwiftRiot"
              title="Quit"
            >
              <X aria-hidden="true" />
            </button>
          </div>
        )}

        {renderStatusPill()}

        {/* ===== MAIN VIEW ===== */}
        {activeView === 'main' && (
          <>
            <div className="section-header">
              <div className="section-title-group">
                <span className="section-title">Accounts</span>
                {accounts.length > 0 && (
                  <span className="section-count">{accounts.length}</span>
                )}
              </div>
              <button
                className="section-action"
                onClick={openAddView}
                aria-label="Add account"
              >
                <Plus size={12} strokeWidth={2.5} aria-hidden="true" />
                <span>Add</span>
              </button>
            </div>

            <div
              className="accounts-list"
              ref={accountsListRef}
              role="listbox"
              aria-label="Accounts"
            >
              {accounts.length === 0 ? (
                <div className="empty-state">
                  <div className="empty-state-icon">
                    <UserPlus size={20} aria-hidden="true" />
                  </div>
                  <div className="empty-state-title">No accounts yet</div>
                  <div className="empty-state-desc">
                    Save a Riot account to switch and launch in one click.
                  </div>
                  <button
                    className="btn btn-primary empty-state-cta"
                    onClick={openAddView}
                  >
                    <Plus size={14} strokeWidth={2.5} aria-hidden="true" />
                    Add Account
                  </button>
                </div>
              ) : (
                accounts.map((account) => {
                  const isRowLaunching = launchingId === account.id
                  const isConfirmingDelete = confirmDeleteId === account.id

                  return (
                    <div
                      key={account.id}
                      className={`account-row ${account.active ? 'active' : ''} ${
                        isRowLaunching ? 'launching' : ''
                      }`}
                      onClick={() => handleLaunchAccount(account)}
                      onKeyDown={(e) => {
                        if (e.key === 'Enter' || e.key === ' ') {
                          e.preventDefault()
                          handleLaunchAccount(account)
                        }
                      }}
                      role="option"
                      aria-selected={account.active}
                      aria-label={`${account.label}, ${
                        account.active ? 'active' : 'inactive'
                      }`}
                      tabIndex={0}
                    >
                      <div
                        className={`account-indicator ${
                          isRowLaunching
                            ? 'launching'
                            : account.active
                              ? 'active'
                              : 'inactive'
                        }`}
                        aria-label={
                          isRowLaunching
                            ? 'Launching account'
                            : account.active
                              ? 'Active account'
                              : 'Inactive account'
                        }
                      >
                        {isRowLaunching ? (
                          <Loader2
                            size={11}
                            className="spinning"
                            aria-hidden="true"
                          />
                        ) : account.active ? (
                          <Check size={11} strokeWidth={3} aria-hidden="true" />
                        ) : null}
                      </div>

                      <div className="account-info">
                        <div className="account-label-row">
                          <span className="account-label">{account.label}</span>
                          {account.active && (
                            <span className="account-active-tag">Active</span>
                          )}
                        </div>
                        <div className="account-username">
                          <User size={11} aria-hidden="true" />
                          <span>{account.username}</span>
                        </div>
                      </div>

                      <div className="account-ranks">
                        {account.valorant_rank && (
                          <span
                            className="account-rank valorant"
                            title="Valorant Rank"
                          >
                            <span>VAL</span>
                            {account.valorant_rank}
                          </span>
                        )}
                        {account.lol_rank && (
                          <span
                            className="account-rank lol"
                            title="League of Legends Rank"
                          >
                            <span>LOL</span>
                            {account.lol_rank}
                          </span>
                        )}
                        {!account.valorant_rank &&
                          !account.lol_rank &&
                          settings.riot_api_key && (
                            <button
                              onClick={(e) => {
                                e.stopPropagation()
                                handleFetchRanks(account.id)
                              }}
                              className="account-rank fetch"
                              disabled={fetchingRanks.has(account.id)}
                              title="Fetch ranks"
                            >
                              {fetchingRanks.has(account.id) ? (
                                <Loader2 size={10} className="spinning" />
                              ) : (
                                'Rank'
                              )}
                            </button>
                          )}
                      </div>

                      <div
                        className={`account-actions ${
                          isConfirmingDelete ? 'confirming' : ''
                        }`}
                        onClick={(e) => e.stopPropagation()}
                      >
                        {isConfirmingDelete ? (
                          <>
                            <button
                              onClick={() => handleDeleteAccount(account.id)}
                              className="inline-confirm-btn danger"
                              aria-label={`Confirm delete ${account.label}`}
                            >
                              Delete
                            </button>
                            <button
                              onClick={cancelDeleteAccount}
                              className="inline-confirm-btn cancel"
                              aria-label="Cancel delete"
                            >
                              <X size={12} />
                            </button>
                          </>
                        ) : (
                          <>
                            <button
                              onClick={(e) => {
                                e.stopPropagation()
                                openEditView(account)
                              }}
                              className="icon-btn"
                              aria-label={`Edit ${account.label}`}
                              title="Edit"
                            >
                              <Edit2 aria-hidden="true" />
                            </button>
                            <button
                              onClick={(e) => {
                                e.stopPropagation()
                                requestDeleteAccount(account.id)
                              }}
                              className="icon-btn delete"
                              aria-label={`Delete ${account.label}`}
                              title="Delete"
                            >
                              <Trash2 aria-hidden="true" />
                            </button>
                          </>
                        )}
                      </div>
                    </div>
                  )
                })
              )}
            </div>

            <div className="hairline-divider" />

            {/* Launch Status Feedback */}
            {launchStatus && (
              <div className="launch-status">
                {(launchStatus.status === 'launching' ||
                  launchStatus.status === 'waiting_login' ||
                  launchStatus.status === 'filling_password') && (
                  <Loader2
                    size={14}
                    className="spinning"
                    style={{ color: 'var(--accent)', flexShrink: 0 }}
                  />
                )}
                {launchStatus.status === 'completed' && (
                  <CheckCircle
                    size={14}
                    style={{ color: 'var(--success)', flexShrink: 0 }}
                  />
                )}
                {launchStatus.status === 'error' && (
                  <AlertCircle
                    size={14}
                    style={{ color: 'var(--error)', flexShrink: 0 }}
                  />
                )}
                <span>{launchStatus.message}</span>
                {(launchStatus.status === 'waiting_login' ||
                  launchStatus.status === 'filling_password' ||
                  launchStatus.status === 'error') &&
                  launchingId && (
                    <button
                      className="btn btn-primary launch-status-btn"
                      onClick={() => handleTypeNow(launchingId)}
                      title="Manually fill credentials now (if auto-detection failed)"
                    >
                      <Keyboard size={12} />
                      <span>Type Now</span>
                    </button>
                  )}
              </div>
            )}

            {/* LAUNCH VIA Footer */}
            <div className="launch-via-section" ref={dropdownRef}>
              <div className="launch-via-label">Launch via</div>
              <button
                type="button"
                className={`launch-via-trigger ${dropdownOpen ? 'open' : ''}`}
                onClick={() => setDropdownOpen(!dropdownOpen)}
                aria-expanded={dropdownOpen}
                aria-haspopup="listbox"
                aria-label={`Current launch target: ${currentTarget.label}`}
              >
                <span className="launch-via-selected">
                  {currentTarget.badge}
                  <span>{currentTarget.label}</span>
                </span>
                <span className="launch-via-chevron" aria-hidden="true">
                  <ChevronDown
                    size={16}
                    className={dropdownOpen ? 'rotated' : ''}
                  />
                </span>
              </button>

              <div
                className={`launch-via-dropdown ${dropdownOpen ? 'show' : ''}`}
                role="listbox"
                aria-label="Select launch target"
                aria-hidden={!dropdownOpen}
              >
                {LAUNCH_TARGETS.map((target) => (
                  <button
                    key={target.value}
                    type="button"
                    className={`launch-via-option ${
                      launchTarget === target.value ? 'selected' : ''
                    }`}
                    onClick={(e) => handleLaunchTargetChange(target.value, e)}
                    role="option"
                    aria-selected={launchTarget === target.value}
                  >
                    {target.badge}
                    <span className="launch-via-option-label">{target.label}</span>
                    {launchTarget === target.value && (
                      <Check size={14} aria-hidden="true" />
                    )}
                  </button>
                ))}
              </div>
            </div>

            {showTrayTip && (
              <div
                className="status-pill info"
                role="status"
                aria-live="polite"
                style={{ margin: '0 12px 12px' }}
              >
                <div className="status-pill-content">
                  <Info size={14} className="status-pill-icon" aria-hidden="true" />
                  <span style={{ fontSize: '11.5px', lineHeight: '1.4', flex: 1 }}>
                    <strong>Tip:</strong> Pin SwiftRiot in your system tray
                    (bottom-right) for instant access.
                  </span>
                  <button
                    className="tray-tip-dismiss"
                    onClick={() => setShowTrayTip(false)}
                    aria-label="Dismiss"
                  >
                    <X size={13} />
                  </button>
                </div>
              </div>
            )}
          </>
        )}

        {/* ===== ADD / EDIT ACCOUNT VIEW ===== */}
        {(activeView === 'add' || activeView === 'edit') && (
          <>
            <form
              id="account-form"
              ref={addFormRef}
              onSubmit={handleAddAccount}
              className="form-section"
            >
              <div className="form-group">
                <label htmlFor="label" className="form-label">
                  <Tag size={12} aria-hidden="true" />
                  <span>Account Label</span>
                </label>
                <input
                  type="text"
                  id="label"
                  className="form-input"
                  placeholder="e.g. Main, Smurf, EUW Alt"
                  value={formData.label}
                  onChange={(e) =>
                    setFormData((prev) => ({ ...prev, label: e.target.value }))
                  }
                  required
                  autoComplete="off"
                  autoCorrect="off"
                  autoCapitalize="off"
                  spellCheck={false}
                />
              </div>

              <div className="form-group">
                <label htmlFor="username" className="form-label">
                  <User size={12} aria-hidden="true" />
                  <span>Riot Username</span>
                </label>
                <input
                  type="text"
                  id="username"
                  className="form-input"
                  placeholder="Username or email"
                  value={formData.username}
                  onChange={(e) =>
                    setFormData((prev) => ({ ...prev, username: e.target.value }))
                  }
                  required
                  autoComplete="off"
                  autoCorrect="off"
                  autoCapitalize="off"
                  spellCheck={false}
                />
              </div>

              <div className="form-group">
                <label htmlFor="password" className="form-label">
                  <Lock size={12} aria-hidden="true" />
                  <span>Password</span>
                </label>
                <div className="password-wrapper">
                  <input
                    type={showPassword ? 'text' : 'password'}
                    id="password"
                    className="form-input"
                    placeholder="••••••••••••"
                    value={formData.password}
                    onChange={(e) =>
                      setFormData((prev) => ({
                        ...prev,
                        password: e.target.value,
                      }))
                    }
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
                    {showPassword ? (
                      <EyeOff size={16} aria-hidden="true" />
                    ) : (
                      <Eye size={16} aria-hidden="true" />
                    )}
                  </button>
                </div>
              </div>

              <div className="security-note">
                <ShieldCheck size={14} aria-hidden="true" />
                <span>Encrypted locally using Windows DPAPI.</span>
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
                disabled={
                  !formData.label.trim() ||
                  !formData.username.trim() ||
                  !formData.password
                }
                style={{ flex: 1.4 }}
              >
                <Save size={14} aria-hidden="true" />
                <span>{editingAccount ? 'Save Changes' : 'Save Account'}</span>
              </button>
            </div>
          </>
        )}

        {/* ===== SETTINGS VIEW ===== */}
        {activeView === 'settings' && (
          <>
            <div className="settings-scroll">
              {/* App Info */}
              <div className="settings-card">
                <div className="settings-card-header standalone">
                  <div
                    className="settings-card-icon"
                    style={{
                      background: 'var(--accent-dim)',
                      borderColor: 'var(--accent-border)',
                    }}
                  >
                    <SwiftRiotMark />
                  </div>
                  <div>
                    <div className="settings-card-title">SwiftRiot</div>
                    <div className="settings-card-desc">
                      v0.1.0 · Tray-native Riot switcher
                    </div>
                  </div>
                </div>
              </div>

              {/* Auto-hide toggle */}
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
                    onChange={(e) =>
                      setSettings((prev) => ({
                        ...prev,
                        auto_hide_after_launch: e.target.checked,
                      }))
                    }
                  />
                  <span className="toggle-thumb" />
                </label>
              </div>

              {/* Riot API Key */}
              <div className="settings-card">
                <div className="settings-card-header">
                  <div className="settings-card-icon">
                    <Key size={15} aria-hidden="true" />
                  </div>
                  <div>
                    <div className="settings-card-title">Riot API Key</div>
                    <div className="settings-card-desc">
                      Optional · Fetch Valorant & LoL ranks
                    </div>
                  </div>
                </div>
                <div className="settings-card-body">
                  <a
                    href="https://developer.riotgames.com/"
                    target="_blank"
                    rel="noopener noreferrer"
                    className="settings-link"
                  >
                    <span>Get key from Riot Developer Portal</span>
                    <ExternalLink size={11} aria-hidden="true" />
                  </a>
                  <div className="password-wrapper">
                    <input
                      type={showApiKey ? 'text' : 'password'}
                      className="form-input"
                      placeholder="RGAPI-xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx"
                      value={settings.riot_api_key}
                      onChange={(e) =>
                        setSettings((prev) => ({
                          ...prev,
                          riot_api_key: e.target.value,
                        }))
                      }
                      autoComplete="off"
                    />
                    <button
                      type="button"
                      className="password-toggle"
                      onClick={() => setShowApiKey(!showApiKey)}
                      aria-label={showApiKey ? 'Hide API key' : 'Show API key'}
                      aria-pressed={showApiKey}
                    >
                      {showApiKey ? (
                        <EyeOff size={16} aria-hidden="true" />
                      ) : (
                        <Eye size={16} aria-hidden="true" />
                      )}
                    </button>
                  </div>

                  {settings.riot_api_key && (
                    <div className="settings-inline-actions">
                      <button
                        type="button"
                        className="btn btn-secondary btn-sm"
                        style={{ flex: 1 }}
                        onClick={() => handleFetchRanks()}
                        disabled={fetchingRanks.size > 0}
                      >
                        {fetchingRanks.size > 0 ? (
                          <>
                            <Loader2 size={13} className="spinning" />
                            <span>Fetching...</span>
                          </>
                        ) : (
                          <>
                            <RefreshCw size={13} />
                            <span>Fetch All Ranks</span>
                          </>
                        )}
                      </button>
                      <button
                        type="button"
                        className="btn btn-secondary btn-sm"
                        onClick={() => {
                          setSettings((prev) => ({ ...prev, riot_api_key: '' }))
                          invoke('set_riot_api_key', { key: null })
                          showToast('API key cleared', 'info')
                        }}
                      >
                        Clear
                      </button>
                    </div>
                  )}
                </div>
              </div>

              {/* Riot Client Path */}
              <div className="settings-card">
                <div className="settings-card-header">
                  <div className="settings-card-icon">
                    <Monitor size={15} aria-hidden="true" />
                  </div>
                  <div>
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
                      className="btn btn-secondary btn-sm"
                      style={{ flex: 1 }}
                      onClick={handleDetectRiotClient}
                      disabled={detectingPath}
                    >
                      {detectingPath ? (
                        <>
                          <Loader2 size={13} className="spinning" />
                          <span>Detecting...</span>
                        </>
                      ) : (
                        <>
                          <RefreshCw size={13} />
                          <span>Auto-Detect</span>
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
                            handleSetCustomRiotClientPath(path)
                          }
                        } catch (e) {
                          console.error('File dialog failed:', e)
                          showToast('Failed to open file dialog', 'error')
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
                className="btn btn-secondary"
                onClick={goBack}
                style={{ flex: 1 }}
              >
                Back
              </button>
              <button
                type="button"
                className="btn btn-primary"
                onClick={handleSaveSettings}
                style={{ flex: 1.4 }}
              >
                <Save size={14} aria-hidden="true" />
                <span>Save Settings</span>
              </button>
            </div>
          </>
        )}
      </div>
    </div>
  )
}

export default App
