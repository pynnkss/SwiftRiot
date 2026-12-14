import React from 'react'
import { LaunchTarget } from '../types'

export function SwiftRiotMark() {
  return (
    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" aria-hidden="true">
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

function RiotClientIcon() {
  return (
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" aria-hidden="true">
      <path
        d="M3.5 9.6L12.7 3.5L20.5 7.4L18.9 16.2L15.8 16.8L16.3 10.7L14.5 10.2L13.7 17.2L11.2 17.7L11.7 11.4L9.9 11.0L9.1 18.0L6.6 18.4L3.5 9.6Z"
        fill="currentColor"
      />
      <path
        d="M9.0 19.6L18.2 18.2L17.4 20.6L10.0 21.6L9.0 19.6Z"
        fill="currentColor"
      />
    </svg>
  )
}

function ValorantIcon() {
  return (
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" aria-hidden="true">
      <path d="M3 5.2L11.4 14.4V19.6L3 10.4V5.2Z" fill="currentColor" />
      <path d="M21 5.2V10.4L16.8 15.0H12.5L21 5.2Z" fill="currentColor" />
    </svg>
  )
}

function LeagueIcon() {
  return (
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" aria-hidden="true">
      <path
        d="M6.4 4H11.8L10.6 5.8V16.6H17.6L16.2 20H6.4L7.7 18.1V5.9L6.4 4Z"
        fill="currentColor"
      />
      <path
        d="M14.4 6.2C17.2 7.5 18.9 10.5 18.4 13.7L16.5 12.9C16.8 10.7 15.7 8.8 14.0 7.9L14.4 6.2Z"
        fill="currentColor"
      />
    </svg>
  )
}

function TftIcon() {
  return (
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" aria-hidden="true">
      <path
        fillRule="evenodd"
        clipRule="evenodd"
        d="M3.5 7.5L8.2 11.4L12 4.5L15.8 11.4L20.5 7.5L18.5 17H5.5L3.5 7.5ZM12 10.4L10.4 13.2L12 15.2L13.6 13.2L12 10.4Z"
        fill="currentColor"
      />
      <rect x="6" y="18.6" width="12" height="2" rx="1" fill="currentColor" />
    </svg>
  )
}

export const LAUNCH_TARGETS: {
  value: LaunchTarget
  label: string
  subtitle: string
  badge: React.ReactNode
}[] = [
  {
    value: 'riotclient',
    label: 'Riot Client',
    subtitle: 'Sign in to launcher only',
    badge: (
      <span className="launch-target-badge" aria-hidden="true">
        <RiotClientIcon />
      </span>
    ),
  },
  {
    value: 'valorant',
    label: 'Valorant',
    subtitle: 'Auto-launch Valorant',
    badge: (
      <span className="launch-target-badge" aria-hidden="true">
        <ValorantIcon />
      </span>
    ),
  },
  {
    value: 'leagueoflegends',
    label: 'League of Legends',
    subtitle: 'Auto-launch League Client',
    badge: (
      <span className="launch-target-badge" aria-hidden="true">
        <LeagueIcon />
      </span>
    ),
  },
  {
    value: 'teamfighttactics',
    label: 'Teamfight Tactics',
    subtitle: 'Launch directly into TFT',
    badge: (
      <span className="launch-target-badge" aria-hidden="true">
        <TftIcon />
      </span>
    ),
  },
]
