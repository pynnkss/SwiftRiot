import React, { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import {
  AlertCircle,
  ArrowLeft,
  Check,
  CheckCircle,
  ChevronDown,
  Edit2,
  Info,
  Keyboard,
  Play,
  Plus,
  RefreshCw,
  Search,
  Settings as SettingsIcon,
  User,
  UserPlus,
  X,
} from 'lucide-react'
import { AccountFormView } from './components/AccountFormView'
import { LAUNCH_TARGETS, SwiftRiotMark } from './components/Icons'
import { SettingsView } from './components/SettingsView'
import {
  applyAccentTheme,
  formatRelativeTime,
  getLolTierSlug,
  getValorantTierNumber,
  normalizeHex,
} from './theme'
import {
  Account,
  ActionFeedback,
  ActiveView,
  FormData,
  LaunchStatus,
  LaunchTarget,
  LocalApiStatus,
  RowRankFeedback,
  SettingsState,
  ToastState,
} from './types'

function App() {
  const [accounts, setAccounts] = useState<Account[]>([])
  const [activeView, setActiveView] = useState<ActiveView>('main')
  const [editingAccount, setEditingAccount] = useState<Account | null>(null)
  const [formData, setFormData] = useState<FormData>({
    label: '',
    username: '',
    password: '',
  })
  const [searchQuery, setSearchQuery] = useState('')
  const [launchTarget, setLaunchTarget] = useState<LaunchTarget>('valorant')
  const [launchingId, setLaunchingId] = useState<number | null>(null)
  const [confirmDeleteEdit, setConfirmDeleteEdit] = useState(false)
  const [dropdownOpen, setDropdownOpen] = useState(false)
  const [launchStatus, setLaunchStatus] = useState<LaunchStatus | null>(null)
  const [showTrayTip, setShowTrayTip] = useState(false)
  const [settings, setSettings] = useState<SettingsState>(() => {
    const savedAccent =
      normalizeHex(localStorage.getItem('swiftriot_accent_color') || '') || '#d4ff00'
    applyAccentTheme(savedAccent)
    return {
      riot_client_path: '',
      auto_hide_after_launch: localStorage.getItem('swiftriot_auto_hide') !== 'false',
      show_username: localStorage.getItem('swiftriot_show_username') !== 'false',
      launch_on_startup: false,
      accent_color: savedAccent,
    }
  })
  const [hexInput, setHexInput] = useState(() => settings.accent_color)
  const [localStatus, setLocalStatus] = useState<LocalApiStatus>({
    riot_client_connected: false,
    league_client_connected: false,
  })
  const [fetchingRanks, setFetchingRanks] = useState<Set<number>>(new Set())
  const [syncFeedback, setSyncFeedback] = useState<ActionFeedback | null>(null)
  const [rowRankFeedback, setRowRankFeedback] = useState<Record<number, RowRankFeedback>>({})
  const [detectingPath, setDetectingPath] = useState(false)
  const [detectFeedback, setDetectFeedback] = useState<ActionFeedback | null>(null)
  const [showPassword, setShowPassword] = useState(false)
  const [statusPill, setStatusPill] = useState<ToastState | null>(null)
  const [isReady, setIsReady] = useState(false)

  const accountsListRef = useRef<HTMLDivElement>(null)
  const settingsScrollRef = useRef<HTMLDivElement>(null)
  const addFormRef = useRef<HTMLFormElement>(null)
  const dropdownRef = useRef<HTMLDivElement>(null)
  const contentRef = useRef<HTMLDivElement>(null)
  const windowShownRef = useRef(false)
  const toastTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null)
  const deleteTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null)
  const syncFeedbackTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null)
  const detectFeedbackTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null)
  const launchClearTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null)
  const autoHideTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null)
  const autoHideAfterLaunchRef = useRef(settings.auto_hide_after_launch)

  const showToast = useCallback(
    (title: string, type: ToastState['type'] = 'success', subtitle?: string) => {
      if (toastTimerRef.current) clearTimeout(toastTimerRef.current)
      setStatusPill({ title, subtitle, type })
      toastTimerRef.current = setTimeout(() => setStatusPill(null), 2800)
    },
    []
  )

  const dismissToast = useCallback(() => {
    if (toastTimerRef.current) clearTimeout(toastTimerRef.current)
    setStatusPill(null)
  }, [])

  const refreshLocalStatus = useCallback(async () => {
    try {
      const status = await invoke<LocalApiStatus>('get_local_api_status')
      setLocalStatus(status)
    } catch {
      // Ignore if backend unavailable
    }
  }, [])

  const loadAccounts = async () => {
    try {
      await invoke('load_accounts')
      const loaded = await invoke<Account[]>('get_accounts')
      setAccounts(loaded)
      const target = await invoke<LaunchTarget>('get_launch_target')
      setLaunchTarget(target)

      const detectedPath = await invoke<string | null>('get_riot_client_path_cmd')
      const startupEnabled = await invoke<boolean>('get_launch_on_startup').catch(() => false)
      const storedAccent = await invoke<string | null>('get_accent_color').catch(() => null)
      const resolvedAccent =
        normalizeHex(storedAccent || '') ||
        normalizeHex(localStorage.getItem('swiftriot_accent_color') || '') ||
        '#d4ff00'
      applyAccentTheme(resolvedAccent)
      localStorage.setItem('swiftriot_accent_color', resolvedAccent)
      setHexInput(resolvedAccent)

      const autoHide = localStorage.getItem('swiftriot_auto_hide')
      const showUsername = localStorage.getItem('swiftriot_show_username')

      setSettings((prev) => ({
        ...prev,
        riot_client_path: detectedPath || 'Not detected',
        launch_on_startup: startupEnabled,
        accent_color: resolvedAccent,
        auto_hide_after_launch:
          autoHide !== null ? autoHide === 'true' : prev.auto_hide_after_launch,
        show_username:
          showUsername !== null ? showUsername === 'true' : prev.show_username,
      }))

      if (!localStorage.getItem('swiftriot_tray_tip') && loaded.length > 0) {
        setShowTrayTip(true)
        localStorage.setItem('swiftriot_tray_tip', 'true')
      }

      refreshLocalStatus()
    } catch (e) {
      console.error('Failed to load accounts:', e)
      showToast('Failed to load accounts', 'error')
    }
  }

  const handleFetchRanks = async (accountId?: number) => {
    const startedAt = Date.now()
    const ensureMinSpin = async () => {
      const elapsed = Date.now() - startedAt
      if (elapsed < 850) {
        await new Promise((r) => setTimeout(r, 850 - elapsed))
      }
    }

    if (accountId) {
      setFetchingRanks((prev) => new Set(prev).add(accountId))
      setRowRankFeedback((prev) => {
        const next = { ...prev }
        delete next[accountId]
        return next
      })
      try {
        const msg = await invoke<string>('fetch_account_ranks', { id: accountId })
        await ensureMinSpin()
        setRowRankFeedback((prev) => ({
          ...prev,
          [accountId]: { status: 'success', title: msg || 'Ranks synced' },
        }))
        setTimeout(() => {
          setRowRankFeedback((prev) => {
            const next = { ...prev }
            delete next[accountId]
            return next
          })
        }, 2200)
        await loadAccounts()
      } catch (e) {
        await ensureMinSpin()
        const msg = e instanceof Error ? e.message : String(e)
        setRowRankFeedback((prev) => ({
          ...prev,
          [accountId]: { status: 'error', title: msg || 'Sync failed' },
        }))
        setTimeout(() => {
          setRowRankFeedback((prev) => {
            const next = { ...prev }
            delete next[accountId]
            return next
          })
        }, 2400)
      } finally {
        setFetchingRanks((prev) => {
          const next = new Set(prev)
          next.delete(accountId)
          return next
        })
      }
      return
    }

    if (syncFeedbackTimerRef.current) clearTimeout(syncFeedbackTimerRef.current)
    setSyncFeedback(null)
    setFetchingRanks(new Set(accounts.map((a) => a.id)))
    try {
      const msg = await invoke<string>('fetch_all_ranks')
      await ensureMinSpin()
      const hint =
        msg === 'Val synced'
          ? 'Open League Client to also sync LoL rank'
          : undefined
      setSyncFeedback({ status: 'success', label: msg || 'Ranks synced', hint })
      await loadAccounts()
    } catch (e) {
      await ensureMinSpin()
      const msg = e instanceof Error ? e.message : String(e)
      setSyncFeedback({
        status: 'warn',
        label: msg || 'Clients offline',
        hint: 'Open Riot Client or League Client first',
      })
    } finally {
      setFetchingRanks(new Set())
      syncFeedbackTimerRef.current = setTimeout(() => setSyncFeedback(null), 2800)
    }
  }

  const handleSelectAccentColor = async (rawHex: string) => {
    const normalized = normalizeHex(rawHex)
    if (!normalized) return
    applyAccentTheme(normalized)
    setHexInput(normalized)
    setSettings((prev) => ({ ...prev, accent_color: normalized }))
    localStorage.setItem('swiftriot_accent_color', normalized)
    try {
      await invoke('set_accent_color', { hex: normalized })
    } catch (e) {
      console.error('Failed to persist accent color:', e)
    }
  }

  const handleToggleStartup = async (enabled: boolean) => {
    setSettings((prev) => ({ ...prev, launch_on_startup: enabled }))
    try {
      await invoke('set_launch_on_startup', { enabled })
    } catch (e) {
      console.error('Failed to update Windows startup:', e)
      setSettings((prev) => ({ ...prev, launch_on_startup: !enabled }))
      showToast('Startup update failed', 'error')
    }
  }

  const handleDetectRiotClient = async () => {
    if (detectFeedbackTimerRef.current) clearTimeout(detectFeedbackTimerRef.current)
    setDetectFeedback(null)
    setDetectingPath(true)
    const startedAt = Date.now()
    try {
      const result = await invoke<string>('debug_find_riot_client')
      const elapsed = Date.now() - startedAt
      if (elapsed < 550) {
        await new Promise((r) => setTimeout(r, 550 - elapsed))
      }
      const path = result.startsWith('Found: ') ? result.slice(7) : 'Not detected'
      setSettings((prev) => ({ ...prev, riot_client_path: path }))
      setDetectFeedback({
        status: path === 'Not detected' ? 'warn' : 'success',
        label: path === 'Not detected' ? 'Not found' : 'Path found',
      })
    } catch {
      setDetectFeedback({ status: 'warn', label: 'Detection failed' })
    } finally {
      setDetectingPath(false)
      detectFeedbackTimerRef.current = setTimeout(() => setDetectFeedback(null), 2400)
    }
  }

  const handleSetCustomRiotClientPath = async (path: string | null) => {
    try {
      await invoke('set_custom_riot_client_path', { path })
      if (path) {
        setSettings((prev) => ({ ...prev, riot_client_path: path }))
        showToast('Custom path saved', 'success', 'Riot Client location updated')
      } else {
        const detected = await invoke<string | null>('get_riot_client_path_cmd')
        setSettings((prev) => ({ ...prev, riot_client_path: detected || 'Not detected' }))
        showToast('Using auto-detected path', 'info')
      }
    } catch {
      showToast('Failed to save custom path', 'error')
    }
  }

  const resetForm = () => setFormData({ label: '', username: '', password: '' })

  const handleSaveAccount = async (e: React.FormEvent) => {
    e.preventDefault()
    if (!formData.label.trim() || !formData.username.trim() || !formData.password) return

    try {
      const label = formData.label.trim()
      if (editingAccount) {
        await invoke('update_account', {
          account: {
            ...formData,
            id: editingAccount.id,
            active: editingAccount.active,
          },
        })
        showToast('Account saved', 'success', `${label} updated`)
      } else {
        await invoke('add_account', { newAccount: formData })
        showToast('Account added', 'success', `${label} is ready to launch`)
      }
      setActiveView('main')
      setEditingAccount(null)
      setConfirmDeleteEdit(false)
      resetForm()
      await loadAccounts()
    } catch (e) {
      const errorMessage = e instanceof Error ? e.message : String(e)
      showToast('Failed to save account', 'error', errorMessage)
    }
  }

  const handleLaunchAccount = async (account: Account) => {
    if (launchClearTimerRef.current) clearTimeout(launchClearTimerRef.current)
    if (autoHideTimerRef.current) clearTimeout(autoHideTimerRef.current)
    setLaunchingId(account.id)
    setLaunchStatus({
      accountId: account.id,
      status: 'launching',
      message: `Opening ${currentTarget.label}...`,
      progress: 12,
    })

    try {
      await invoke('launch_account', { id: account.id, target: launchTarget })
      await loadAccounts()
    } catch (e) {
      setLaunchStatus({
        accountId: account.id,
        status: 'error',
        message: e instanceof Error ? e.message : String(e),
        progress: 100,
      })
      launchClearTimerRef.current = setTimeout(() => {
        setLaunchStatus(null)
        setLaunchingId(null)
      }, 3200)
    }
  }

  const handleTypeNow = async (accountId: number) => {
    const account = accounts.find((a) => a.id === accountId)
    if (!account) return

    setLaunchStatus({
      accountId,
      status: 'waiting_login',
      message: 'Filling credentials manually...',
      progress: 70,
    })
    try {
      await invoke('fill_credentials_now', {
        username: account.username,
        password: account.password,
      })
      setLaunchStatus({
        accountId,
        status: 'completed',
        message: 'Credentials filled manually',
        progress: 100,
      })
      showToast('Credentials filled', 'success')
    } catch (e) {
      showToast('Manual fill failed', 'error')
      setLaunchStatus({
        accountId,
        status: 'error',
        message: e instanceof Error ? e.message : String(e),
        progress: 100,
      })
    }
  }

  const handleEditDeleteClick = async () => {
    if (!editingAccount) return
    if (!confirmDeleteEdit) {
      if (deleteTimerRef.current) clearTimeout(deleteTimerRef.current)
      setConfirmDeleteEdit(true)
      deleteTimerRef.current = setTimeout(() => setConfirmDeleteEdit(false), 3500)
      return
    }

    if (deleteTimerRef.current) clearTimeout(deleteTimerRef.current)
    const deletedLabel = editingAccount.label
    setConfirmDeleteEdit(false)
    try {
      await invoke('delete_account', { id: editingAccount.id })
      setActiveView('main')
      setEditingAccount(null)
      resetForm()
      showToast('Account removed', 'info', `${deletedLabel} deleted`)
      await loadAccounts()
    } catch {
      showToast('Delete failed', 'error')
    }
  }

  const focusLabelInput = () => {
    setTimeout(() => {
      const input = addFormRef.current?.querySelector('input[id="label"]') as HTMLInputElement
      input?.focus()
    }, 50)
  }

  const openEditView = (account: Account) => {
    if (deleteTimerRef.current) clearTimeout(deleteTimerRef.current)
    setConfirmDeleteEdit(false)
    setEditingAccount(account)
    setFormData({ label: account.label, username: account.username, password: account.password })
    setShowPassword(false)
    setActiveView('edit')
    focusLabelInput()
  }

  const openAddView = () => {
    if (deleteTimerRef.current) clearTimeout(deleteTimerRef.current)
    setConfirmDeleteEdit(false)
    setEditingAccount(null)
    resetForm()
    setShowPassword(false)
    setActiveView('add')
    focusLabelInput()
  }

  const openSettingsView = () => {
    if (deleteTimerRef.current) clearTimeout(deleteTimerRef.current)
    setConfirmDeleteEdit(false)
    setDropdownOpen(false)
    refreshLocalStatus()
    setActiveView('settings')
  }

  const goBack = useCallback(() => {
    if (deleteTimerRef.current) clearTimeout(deleteTimerRef.current)
    setActiveView('main')
    setEditingAccount(null)
    resetForm()
    setShowPassword(false)
    setDropdownOpen(false)
    setConfirmDeleteEdit(false)
  }, [])

  const handleQuit = () => invoke('quit_app').catch((e) => console.error('Quit failed:', e))

  const handleLaunchTargetChange = async (target: LaunchTarget, e?: React.MouseEvent) => {
    if (e) {
      e.stopPropagation()
      e.preventDefault()
    }
    try {
      await invoke('set_launch_target', { target })
      setLaunchTarget(target)
      setTimeout(() => setDropdownOpen(false), 0)
    } catch {
      showToast('Failed to set launch target', 'error')
    }
  }

  useEffect(() => {
    loadAccounts()
    const onFocus = () => loadAccounts()
    window.addEventListener('focus', onFocus)
    return () => window.removeEventListener('focus', onFocus)
  }, [])

  useEffect(() => {
    autoHideAfterLaunchRef.current = settings.auto_hide_after_launch
  }, [settings.auto_hide_after_launch])

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return
      if (dropdownOpen) {
        setDropdownOpen(false)
        return
      }
      if (confirmDeleteEdit) {
        if (deleteTimerRef.current) clearTimeout(deleteTimerRef.current)
        setConfirmDeleteEdit(false)
        return
      }
      if (activeView !== 'main') goBack()
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [activeView, dropdownOpen, confirmDeleteEdit, goBack])

  useEffect(() => {
    if (!dropdownOpen) return
    const onClickOutside = (e: MouseEvent) => {
      if (dropdownRef.current && !dropdownRef.current.contains(e.target as Node)) {
        setDropdownOpen(false)
      }
    }
    document.addEventListener('mousedown', onClickOutside)
    return () => document.removeEventListener('mousedown', onClickOutside)
  }, [dropdownOpen])

  useEffect(() => {
    const unlisten = listen<LaunchStatus>('launch_status', (event) => {
      const payload = event.payload
      if (launchClearTimerRef.current) clearTimeout(launchClearTimerRef.current)
      if (payload.accountId !== undefined) setLaunchingId(payload.accountId)
      setLaunchStatus(payload)
      if (payload.status === 'completed' || payload.status === 'error') {
        launchClearTimerRef.current = setTimeout(
          () => {
            setLaunchStatus(null)
            setLaunchingId(null)
          },
          payload.status === 'completed' ? 1800 : 3500
        )
        if (payload.status === 'completed' && autoHideAfterLaunchRef.current) {
          if (autoHideTimerRef.current) clearTimeout(autoHideTimerRef.current)
          autoHideTimerRef.current = setTimeout(() => {
            getCurrentWindow().hide().catch(() => {})
          }, 650)
        }
      }
    })
    return () => {
      if (autoHideTimerRef.current) clearTimeout(autoHideTimerRef.current)
      unlisten.then((fn) => fn())
    }
  }, [])

  useEffect(() => {
    const unlistenFocus = listen('tauri://focus', () => loadAccounts())
    const unlistenRanks = listen('ranks_updated', () => loadAccounts())
    return () => {
      unlistenFocus.then((fn) => fn())
      unlistenRanks.then((fn) => fn())
    }
  }, [])

  useEffect(() => {
    if (activeView !== 'settings') return
    refreshLocalStatus()
    const id = setInterval(refreshLocalStatus, 3000)
    return () => clearInterval(id)
  }, [activeView, refreshLocalStatus])

  useLayoutEffect(() => {
    if (!isReady) return
    const container = contentRef.current
    const accountsList = accountsListRef.current
    const settingsScroll = settingsScrollRef.current
    if (!container) return

    let mounted = true
    let rafId = 0

    const updateWindow = async () => {
      if (!mounted || !container) return

      if (accountsList) {
        const maxListHeight = Math.floor(window.screen.availHeight * 0.65)
        accountsList.style.overflowY =
          accountsList.scrollHeight > maxListHeight ? 'auto' : 'visible'
        accountsList.style.maxHeight =
          accountsList.scrollHeight > maxListHeight ? `${maxListHeight}px` : 'none'
      }

      if (settingsScroll) {
        const maxSettingsHeight = Math.max(
          240,
          Math.floor(window.screen.availHeight * 0.72) - 120
        )
        settingsScroll.style.maxHeight = `${maxSettingsHeight}px`
      }

      const contentHeight = Math.ceil(container.offsetHeight)
      await invoke('resize_window_anchored', { logicalHeight: contentHeight }).catch(() => {})
    }

    updateWindow()
    rafId = requestAnimationFrame(() => mounted && updateWindow())
    const resizeObserver = new ResizeObserver(() => mounted && updateWindow())
    resizeObserver.observe(container)

    return () => {
      mounted = false
      if (rafId) cancelAnimationFrame(rafId)
      resizeObserver.disconnect()
      if (accountsList) {
        accountsList.style.overflowY = 'visible'
        accountsList.style.maxHeight = 'none'
      }
    }
  }, [
    isReady,
    activeView,
    accounts.length,
    searchQuery,
    Boolean(statusPill),
    Boolean(launchStatus),
    showTrayTip,
    confirmDeleteEdit,
    syncFeedback?.hint,
    dropdownOpen,
  ])

  useEffect(() => {
    if (windowShownRef.current || isReady) return
    const showWindow = async () => {
      await loadAccounts()
      setIsReady(true)
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))
      await document.fonts.ready
      await new Promise((r) => setTimeout(r, 100))

      setActiveView('main')
      setEditingAccount(null)
      setDropdownOpen(false)

      const container = contentRef.current
      if (!container) return
      const contentHeight = Math.ceil(container.offsetHeight)
      await invoke('resize_window_anchored', { logicalHeight: contentHeight }).catch(() => {})
      await getCurrentWindow().show().catch(() => {})
      windowShownRef.current = true
    }
    showWindow()
  }, [])

  const currentTarget = LAUNCH_TARGETS.find((t) => t.value === launchTarget) || LAUNCH_TARGETS[0]

  const filteredAccounts =
    accounts.length >= 5 && searchQuery.trim()
      ? accounts.filter((a) => {
          const q = searchQuery.trim().toLowerCase()
          return a.label.toLowerCase().includes(q) || a.username.toLowerCase().includes(q)
        })
      : accounts

  return (
    <div className="app" role="application" aria-label="SwiftRiot" ref={contentRef}>
      <div className="app-content">
        {activeView === 'main' ? (
          <div className="header">
            <div className="header-brand">
              <span className="header-brand-badge">
                <SwiftRiotMark />
              </span>
              <div className="header-brand-stack">
                <span className="header-brand-text">SwiftRiot</span>
                <span className="header-version-chip">v0.1</span>
              </div>
            </div>
            <div className="header-actions">
              <button
                className="icon-btn settings-trigger"
                onClick={openSettingsView}
                aria-label="Settings"
                title="Settings"
              >
                <SettingsIcon aria-hidden="true" />
              </button>
            </div>
          </div>
        ) : (
          <div className="header">
            <button
              className="icon-btn back-btn"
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
            <span className="header-spacer" aria-hidden="true" />
          </div>
        )}

        {statusPill && (
          <div
            key={`${statusPill.title}-${statusPill.subtitle ?? ''}`}
            className={`status-pill ${statusPill.type}`}
            role="status"
            aria-live="polite"
          >
            <div className="status-pill-content">
              <div className="status-pill-badge">
                {statusPill.type === 'success' && (
                  <CheckCircle size={13} className="status-pill-icon" aria-hidden="true" />
                )}
                {statusPill.type === 'error' && (
                  <AlertCircle size={13} className="status-pill-icon" aria-hidden="true" />
                )}
                {statusPill.type === 'info' && (
                  <Info size={13} className="status-pill-icon" aria-hidden="true" />
                )}
              </div>
              <div className="status-pill-text">
                <span className="status-pill-title">{statusPill.title}</span>
                {statusPill.subtitle && (
                  <span className="status-pill-sub">{statusPill.subtitle}</span>
                )}
              </div>
              <button
                type="button"
                className="status-pill-dismiss"
                onClick={dismissToast}
                aria-label="Dismiss notification"
              >
                <X size={12} />
              </button>
            </div>
            <div className="status-pill-progress" aria-hidden="true" />
          </div>
        )}

        {activeView === 'main' && (
          <div key="main" className={`view-stage ${dropdownOpen ? 'dropdown-open' : ''}`}>
            <div className="section-header">
              <div className="section-title-group">
                <span className="section-title">Accounts</span>
                {accounts.length > 0 && (
                  <span className="section-count">{accounts.length}</span>
                )}
              </div>
              <button className="section-action" onClick={openAddView} aria-label="Add account">
                <Plus size={12} strokeWidth={2.5} aria-hidden="true" />
                <span>Add</span>
              </button>
            </div>

            {accounts.length >= 5 && (
              <div className="search-bar-wrap">
                <div className="input-with-icon">
                  <Search size={13} className="input-leading-icon" aria-hidden="true" />
                  <input
                    type="text"
                    className="form-input compact"
                    placeholder="Filter accounts..."
                    value={searchQuery}
                    onChange={(e) => setSearchQuery(e.target.value)}
                    aria-label="Filter accounts"
                  />
                </div>
              </div>
            )}

            <div
              className="accounts-list"
              ref={accountsListRef}
              role="listbox"
              aria-label="Accounts"
            >
              {accounts.length === 0 ? (
                <div className="empty-state">
                  <div className="empty-state-icon">
                    <UserPlus size={22} aria-hidden="true" />
                  </div>
                  <div className="empty-state-title">No accounts yet</div>
                  <div className="empty-state-desc">
                    Save a Riot account to switch and launch in one click.
                  </div>
                  <button className="btn btn-primary empty-state-cta" onClick={openAddView}>
                    <Plus size={14} strokeWidth={2.5} aria-hidden="true" />
                    Add Account
                  </button>
                </div>
              ) : filteredAccounts.length === 0 ? (
                <div className="empty-state">
                  <div className="empty-state-title">No matching accounts</div>
                  <div className="empty-state-desc" style={{ marginBottom: 0 }}>
                    Try a different label or username.
                  </div>
                </div>
              ) : (
                filteredAccounts.map((account, index) => {
                  const hasCardLaunch =
                    launchStatus &&
                    (launchStatus.accountId === account.id ||
                      (launchStatus.accountId === undefined && launchingId === account.id))
                  const isLaunchDone = hasCardLaunch && launchStatus?.status === 'completed'
                  const isLaunchError = hasCardLaunch && launchStatus?.status === 'error'
                  const isRowLaunching = Boolean(hasCardLaunch && !isLaunchDone && !isLaunchError)
                  const launchProgress = hasCardLaunch
                    ? launchStatus?.progress ??
                      (isLaunchDone
                        ? 100
                        : launchStatus?.status === 'filling_password'
                          ? 82
                          : launchStatus?.status === 'waiting_login'
                            ? 60
                            : launchStatus?.status === 'waiting_window'
                              ? 35
                              : 15)
                    : 0
                  const rowFb = rowRankFeedback[account.id]
                  const valorantTier = getValorantTierNumber(account)
                  const lolTier = getLolTierSlug(account.lol_rank)
                  const showValIcon = valorantTier !== null && valorantTier >= 3
                  const showLolIcon = lolTier !== null && lolTier !== 'unranked'
                  const showUnrankedBadge =
                    !showValIcon &&
                    !showLolIcon &&
                    (valorantTier === 0 || lolTier === 'unranked')
                  const relTime = formatRelativeTime(account.last_used_at)

                  return (
                    <div
                      key={account.id}
                      style={{ animationDelay: `${Math.min(index, 6) * 45}ms` }}
                      className={`account-row ${account.active ? 'active' : ''} ${
                        isRowLaunching ? 'launching' : ''
                      } ${isLaunchDone ? 'launch-done' : ''}`}
                      onClick={() => handleLaunchAccount(account)}
                      onKeyDown={(e) => {
                        if (e.key === 'Enter' || e.key === ' ') {
                          e.preventDefault()
                          handleLaunchAccount(account)
                        }
                      }}
                      role="option"
                      aria-selected={account.active}
                      aria-label={`${account.label}, ${account.active ? 'active' : 'inactive'}`}
                      tabIndex={0}
                    >
                      <div
                        className={`account-indicator ${
                          isLaunchDone
                            ? 'launch-done'
                            : isRowLaunching
                              ? 'launching'
                              : account.active
                                ? 'active'
                                : 'inactive'
                        }`}
                      >
                        {isLaunchDone || isRowLaunching || account.active ? (
                          <Check size={12} strokeWidth={3} aria-hidden="true" />
                        ) : (
                          <Play
                            size={9}
                            fill="currentColor"
                            style={{ marginLeft: 1 }}
                            aria-hidden="true"
                          />
                        )}
                      </div>

                      <div className="account-info">
                        <div className="account-label-row">
                          <span className="account-label">{account.label}</span>
                          {account.active && (
                            <span className="account-active-tag">Active</span>
                          )}
                        </div>
                        {hasCardLaunch ? (
                          <div
                            className={`account-launch-msg ${
                              isLaunchDone ? 'done' : isLaunchError ? 'error' : ''
                            }`}
                          >
                            {launchStatus?.message}
                          </div>
                        ) : settings.show_username ? (
                          <div className="account-username">
                            <User size={10} aria-hidden="true" />
                            <span>{account.username}</span>
                            {relTime && (
                              <>
                                <span className="account-meta-sep">·</span>
                                <span className="account-last-used">{relTime}</span>
                              </>
                            )}
                          </div>
                        ) : null}
                      </div>

                      {hasCardLaunch &&
                        (launchStatus?.status === 'waiting_login' ||
                          launchStatus?.status === 'filling_password' ||
                          launchStatus?.status === 'error') && (
                          <button
                            onClick={(e) => {
                              e.stopPropagation()
                              handleTypeNow(account.id)
                            }}
                            className="btn btn-primary launch-status-btn"
                            title="Manually fill credentials now"
                          >
                            <Keyboard size={11} />
                            <span>Type</span>
                          </button>
                        )}

                      <div className="account-ranks">
                        {showValIcon && (
                          <span
                            className="account-rank-icon-wrap"
                            title={`Valorant: ${account.valorant_rank}`}
                            aria-label={`Valorant rank: ${account.valorant_rank}`}
                          >
                            <img
                              src={`/ranks/${valorantTier}.png`}
                              alt={account.valorant_rank || ''}
                              className="account-rank-icon"
                            />
                          </span>
                        )}
                        {showLolIcon && (
                          <span
                            className="account-rank-icon-wrap lol"
                            title={`League of Legends: ${account.lol_rank}`}
                            aria-label={`League of Legends rank: ${account.lol_rank}`}
                          >
                            <img
                              src={`/ranks/lol/${lolTier}.png`}
                              alt={account.lol_rank || ''}
                              className="account-rank-icon"
                            />
                          </span>
                        )}
                        {showUnrankedBadge && (
                          <span
                            className="account-rank unranked"
                            title="Unranked (open League Client for LoL rank)"
                          >
                            Unranked
                          </span>
                        )}
                        {!showValIcon &&
                          !showLolIcon &&
                          !showUnrankedBadge &&
                          account.active && (
                            <button
                              onClick={(e) => {
                                e.stopPropagation()
                                handleFetchRanks(account.id)
                              }}
                              className="account-rank fetch"
                              disabled={fetchingRanks.has(account.id)}
                              title="Fetch Valorant & LoL ranks via local client API"
                            >
                              {fetchingRanks.has(account.id) ? (
                                <RefreshCw size={10} className="spinning" />
                              ) : (
                                'Rank'
                              )}
                            </button>
                          )}
                      </div>

                      <div className="account-actions" onClick={(e) => e.stopPropagation()}>
                        {account.active && (
                          <button
                            onClick={(e) => {
                              e.stopPropagation()
                              handleFetchRanks(account.id)
                            }}
                            className={`icon-btn refresh ${rowFb ? rowFb.status : ''}`}
                            disabled={fetchingRanks.has(account.id)}
                            aria-label={`Refresh ranks for ${account.label}`}
                            title={rowFb ? rowFb.title : 'Sync Valorant & LoL ranks'}
                          >
                            {rowFb?.status === 'success' && !fetchingRanks.has(account.id) ? (
                              <Check aria-hidden="true" />
                            ) : rowFb?.status === 'error' && !fetchingRanks.has(account.id) ? (
                              <AlertCircle aria-hidden="true" />
                            ) : (
                              <RefreshCw
                                className={fetchingRanks.has(account.id) ? 'spinning' : ''}
                                aria-hidden="true"
                              />
                            )}
                          </button>
                        )}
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
                      </div>

                      {hasCardLaunch && (
                        <div className="account-progress-track" aria-hidden="true">
                          <div
                            className={`account-progress-fill ${
                              isLaunchDone ? 'done' : isLaunchError ? 'error' : ''
                            }`}
                            style={{ width: `${launchProgress}%` }}
                          />
                        </div>
                      )}
                    </div>
                  )
                })
              )}
            </div>

            {showTrayTip && (
              <div
                className="status-pill info"
                role="status"
                aria-live="polite"
                style={{ margin: '0 12px 10px' }}
              >
                <div className="status-pill-content">
                  <Info size={14} className="status-pill-icon" aria-hidden="true" />
                  <span style={{ fontSize: '11.5px', lineHeight: '1.4', flex: 1 }}>
                    <strong>Tip:</strong> Pin SwiftRiot in your system tray (bottom-right) for
                    instant access.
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

            <div className="hairline-divider" />

            <div className="launch-via-section">
              <div className="launch-via-header">
                <span className="launch-via-label">Launch via</span>
                <span className="launch-via-hint">{currentTarget.subtitle}</span>
              </div>
              <div className="launch-via-control" ref={dropdownRef}>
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
                    <ChevronDown size={16} className={dropdownOpen ? 'rotated' : ''} />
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
                      <span className="launch-via-option-text">
                        <span className="launch-via-option-label">{target.label}</span>
                        <span className="launch-via-option-sub">{target.subtitle}</span>
                      </span>
                      {launchTarget === target.value && <Check size={14} aria-hidden="true" />}
                    </button>
                  ))}
                </div>
              </div>
            </div>
          </div>
        )}

        {(activeView === 'add' || activeView === 'edit') && (
          <AccountFormView
            activeView={activeView}
            editingAccount={editingAccount}
            formData={formData}
            setFormData={setFormData}
            showPassword={showPassword}
            setShowPassword={setShowPassword}
            confirmDeleteEdit={confirmDeleteEdit}
            addFormRef={addFormRef}
            onSubmit={handleSaveAccount}
            onDeleteClick={handleEditDeleteClick}
            onCancel={goBack}
          />
        )}

        {activeView === 'settings' && (
          <SettingsView
            settings={settings}
            setSettings={setSettings}
            hexInput={hexInput}
            setHexInput={setHexInput}
            localStatus={localStatus}
            accountsCount={accounts.length}
            isSyncingRanks={fetchingRanks.size > 0}
            syncFeedback={syncFeedback}
            detectingPath={detectingPath}
            detectFeedback={detectFeedback}
            settingsScrollRef={settingsScrollRef}
            onSelectAccentColor={handleSelectAccentColor}
            onToggleStartup={handleToggleStartup}
            onFetchRanks={() => handleFetchRanks()}
            onDetectRiotClient={handleDetectRiotClient}
            onSetCustomPath={handleSetCustomRiotClientPath}
            onShowToast={showToast}
            onQuit={handleQuit}
            onDone={goBack}
          />
        )}
      </div>
    </div>
  )
}

export default App
