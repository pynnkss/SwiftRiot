import React from 'react'
import { Eye, EyeOff, Lock, Save, ShieldCheck, Tag, Trash2, User } from 'lucide-react'
import { Account, FormData } from '../types'

const LABEL_PRESETS = ['Main', 'Smurf', 'Alt', 'EUW', 'NA']

interface AccountFormViewProps {
  activeView: 'add' | 'edit'
  editingAccount: Account | null
  formData: FormData
  setFormData: React.Dispatch<React.SetStateAction<FormData>>
  showPassword: boolean
  setShowPassword: React.Dispatch<React.SetStateAction<boolean>>
  confirmDeleteEdit: boolean
  addFormRef: React.RefObject<HTMLFormElement>
  onSubmit: (e: React.FormEvent) => void
  onDeleteClick: () => void
  onCancel: () => void
}

export function AccountFormView({
  activeView,
  editingAccount,
  formData,
  setFormData,
  showPassword,
  setShowPassword,
  confirmDeleteEdit,
  addFormRef,
  onSubmit,
  onDeleteClick,
  onCancel,
}: AccountFormViewProps) {
  return (
    <div key={activeView} className="view-stage">
      <form
        id="account-form"
        ref={addFormRef}
        onSubmit={onSubmit}
        className="form-section"
      >
        <div className="form-group">
          <label htmlFor="label" className="form-label">
            <span>Account Label</span>
          </label>
          <div className="input-with-icon">
            <Tag size={14} className="input-leading-icon" aria-hidden="true" />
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
          {!editingAccount && (
            <div className="preset-chips">
              {LABEL_PRESETS.map((preset) => (
                <button
                  key={preset}
                  type="button"
                  className={`preset-chip ${
                    formData.label === preset ? 'active' : ''
                  }`}
                  onClick={() =>
                    setFormData((prev) => ({ ...prev, label: preset }))
                  }
                >
                  {preset}
                </button>
              ))}
            </div>
          )}
        </div>

        <div className="form-group">
          <label htmlFor="username" className="form-label">
            <span>Riot Username</span>
          </label>
          <div className="input-with-icon">
            <User size={14} className="input-leading-icon" aria-hidden="true" />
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
        </div>

        <div className="form-group">
          <label htmlFor="password" className="form-label">
            <span>Password</span>
          </label>
          <div className="password-wrapper with-icon">
            <Lock size={14} className="input-leading-icon" aria-hidden="true" />
            <input
              type={showPassword ? 'text' : 'password'}
              id="password"
              className="form-input"
              placeholder="••••••••••••"
              value={formData.password}
              onChange={(e) =>
                setFormData((prev) => ({ ...prev, password: e.target.value }))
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

        {editingAccount && (
          <button
            type="button"
            className={`btn btn-danger-outline ${confirmDeleteEdit ? 'armed' : ''}`}
            onClick={onDeleteClick}
          >
            <Trash2 size={14} aria-hidden="true" />
            <span>{confirmDeleteEdit ? 'Delete?' : 'Delete Account'}</span>
          </button>
        )}
      </form>

      <div className="action-bar">
        <button
          type="button"
          className="btn btn-secondary"
          onClick={onCancel}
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
    </div>
  )
}
