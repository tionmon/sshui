import { Box, Button, Chip, Switch, TextField, ToggleButton, ToggleButtonGroup } from '@mui/material'
import { ContrastOutlined, DarkModeOutlined, LightModeOutlined, FolderOpenOutlined } from '@mui/icons-material'
import { useState, useEffect } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { getVersion } from '@tauri-apps/api/app'
import { useThemeMode } from '../contexts/ThemeContext'
import { useToast, errorMessage } from '../contexts/ToastContext'
import PageHeader from '../components/PageHeader'
import { Section, Row } from '../components/SettingsSection'
import { FONT_MONO } from '../theme'
import { useDevTools, IS_WINDOWS } from '../lib/devtools'
import type { DevTools } from '../api/tauri'
import { openConfigDir, loadSettings, saveSettings, type AppSettings } from '../api/tauri'

const DEFAULT_SETTINGS: AppSettings = {
  auto_backup: true,
  backup_limit: 10,
  confirm_delete: true,
  show_github: true,
  show_proxy: true,
  show_npm: false,
  show_docker: false,
  show_pip: false,
  show_rust: false,
  show_go: false,
  show_env: false,
  show_wsl: false,
  show_codex: false,
  show_claude: false,
  show_singbox: false,
}

type DevPageKey =
  | 'show_npm'
  | 'show_docker'
  | 'show_pip'
  | 'show_rust'
  | 'show_go'
  | 'show_env'
  | 'show_wsl'
  | 'show_codex'
  | 'show_claude'
  | 'show_singbox'

function SettingsPage() {
  const { data: settingsData } = useQuery({ queryKey: ['settings'], queryFn: loadSettings })
  const settings: AppSettings = { ...DEFAULT_SETTINGS, ...settingsData }
  const [backupLimitInput, setBackupLimitInput] = useState(String(settings.backup_limit))
  const { data: devTools } = useDevTools()
  const queryClient = useQueryClient()
  const { themeMode, setThemeMode } = useThemeMode()
  const toast = useToast()
  const { t, i18n } = useTranslation()

  const { data: version } = useQuery({ queryKey: ['appVersion'], queryFn: getVersion, staleTime: Infinity })

  useEffect(() => {
    if (settingsData?.backup_limit !== undefined) {
      setBackupLimitInput(String(settingsData.backup_limit))
    }
  }, [settingsData?.backup_limit])

  const handleSaveSettings = async (updates: Partial<AppSettings>) => {
    const latest = queryClient.getQueryData<AppSettings>(['settings']) ?? settings
    const next: AppSettings = {
      ...DEFAULT_SETTINGS,
      ...latest,
      ...updates,
    }
    // Optimistically update cache so rapid toggles never overwrite each other
    queryClient.setQueryData(['settings'], next)
    try {
      await saveSettings(next)
    } catch (error) {
      queryClient.setQueryData(['settings'], latest)
      toast(`${t('settings.saveFailed')}: ${errorMessage(error)}`, 'error')
    }
  }

  const commitBackupLimit = () => {
    const parsed = parseInt(backupLimitInput, 10)
    const clamped = Number.isFinite(parsed) ? Math.min(50, Math.max(1, parsed)) : settings.backup_limit
    setBackupLimitInput(String(clamped))
    if (clamped !== settings.backup_limit) {
      handleSaveSettings({ backup_limit: clamped })
    }
  }

  const handleOpenConfigDir = async () => {
    try {
      await openConfigDir()
    } catch (error) {
      toast(`${t('settings.openDirFailed')}: ${errorMessage(error)}`, 'error')
    }
  }

  const resolvedLanguage =
    i18n.resolvedLanguage ?? (i18n.language?.toLowerCase().startsWith('zh') ? 'zh-CN' : 'en-US')

  return (
    <Box sx={{ maxWidth: 760 }}>
      <PageHeader title={t('settings.title')} description={t('settings.subtitle')} />

      <Section title={t('settings.appearance')}>
        <Row
          label={t('settings.themeMode')}
          description={t('settings.themeModeHelp')}
          control={
            <ToggleButtonGroup
              exclusive
              value={themeMode}
              onChange={(_, value) => value && setThemeMode(value)}
            >
              <ToggleButton value="system">
                <ContrastOutlined />
                {t('settings.themeSystem')}
              </ToggleButton>
              <ToggleButton value="light">
                <LightModeOutlined />
                {t('settings.themeLight')}
              </ToggleButton>
              <ToggleButton value="dark">
                <DarkModeOutlined />
                {t('settings.themeDark')}
              </ToggleButton>
            </ToggleButtonGroup>
          }
        />
        <Row
          label={t('settings.language')}
          description={t('settings.languageHelp')}
          control={
            <ToggleButtonGroup
              exclusive
              value={resolvedLanguage}
              onChange={(_, value) => value && i18n.changeLanguage(value)}
            >
              <ToggleButton value="zh-CN">{t('settings.languageChinese')}</ToggleButton>
              <ToggleButton value="en-US">{t('settings.languageEnglish')}</ToggleButton>
            </ToggleButtonGroup>
          }
        />
      </Section>

      <Section title={t('settings.backupSettings')}>
        <Row
          label={t('settings.autoBackup')}
          description={t('settings.autoBackupHelp')}
          control={
            <Switch
              checked={settings.auto_backup}
              onChange={(e) => handleSaveSettings({ auto_backup: e.target.checked })}
            />
          }
        />
        <Row
          label={t('settings.maxBackups')}
          description={t('settings.maxBackupsHelp')}
          control={
            <TextField
              type="number"
              value={backupLimitInput}
              onChange={(e) => setBackupLimitInput(e.target.value)}
              onBlur={commitBackupLimit}
              onKeyDown={(e) => e.key === 'Enter' && commitBackupLimit()}
              inputProps={{ min: 1, max: 50 }}
              sx={{ width: 88 }}
            />
          }
        />
      </Section>

      <Section title={t('settings.editorSettings')}>
        <Row
          label={t('settings.confirmDelete')}
          description={t('settings.confirmDeleteHelp')}
          control={
            <Switch
              checked={settings.confirm_delete}
              onChange={(e) => handleSaveSettings({ confirm_delete: e.target.checked })}
            />
          }
        />
      </Section>

      <Section title={t('settings.advanced')}>
        <Row
          label={t('settings.showGithub')}
          description={t('settings.showGithubHelp')}
          control={
            <Switch
              checked={settings.show_github ?? true}
              onChange={(e) => handleSaveSettings({ show_github: e.target.checked })}
            />
          }
        />
        <Row
          label={t('settings.showProxy')}
          description={t('settings.showProxyHelp')}
          control={
            <Switch
              checked={settings.show_proxy ?? true}
              onChange={(e) => handleSaveSettings({ show_proxy: e.target.checked })}
            />
          }
        />
        {(
          [
            ['show_env', null, t('menu.env'), true],
            ['show_singbox', null, 'sing-box', false],
            ['show_wsl', 'wsl', 'WSL', true],
            ['show_npm', 'npm', 'npm', false],
            ['show_docker', 'docker', 'Docker', false],
            ['show_pip', 'python', 'Python (pip)', false],
            ['show_rust', 'rust', 'Rust (Cargo, rustup)', false],
            ['show_go', 'go', 'Go', false],
            ['show_codex', 'codex', 'Codex CLI', false],
            ['show_claude', 'claude', 'Claude Code', false],
          ] as [DevPageKey, keyof DevTools | null, string, boolean][]
        )
          .filter(([, , , windowsOnly]) => IS_WINDOWS || !windowsOnly)
          .map(([key, tool, name]) => {
            const installed = tool ? devTools?.[tool].installed : undefined
            return (
              <Row
                key={key}
                label={
                  <Box sx={{ display: 'flex', alignItems: 'center', gap: 0.75 }}>
                    {t('settings.showTool', { name })}
                    {devTools && tool && (
                      <Chip
                        label={installed ? t('devtools.installed') : t('devtools.notInstalledShort')}
                        color={installed ? 'success' : 'default'}
                      />
                    )}
                  </Box>
                }
                description={t(`settings.${key}Help`)}
                control={
                  <Switch
                    checked={!!settings[key]}
                    onChange={(e) => handleSaveSettings({ [key]: e.target.checked })}
                  />
                }
              />
            )
          })}
      </Section>

      <Section title={t('settings.about')}>
        <Row label={t('settings.aboutDescription')} description={`${t('settings.version')} ${version ?? '—'}`} />
        <Row
          label={t('settings.paths')}
          description={
            <Box component="span" sx={{ display: 'block', fontFamily: FONT_MONO, fontSize: '0.75rem', lineHeight: 1.8 }}>
              {t('settings.sshConfigLocation')}: ~/.ssh/config
              <br />
              {t('settings.backupLocation')}: ~/.ssh-at/backups/
            </Box>
          }
          control={
            <Button size="small" startIcon={<FolderOpenOutlined />} onClick={handleOpenConfigDir}>
              {t('settings.openConfigDir')}
            </Button>
          }
        />
      </Section>
    </Box>
  )
}

export default SettingsPage
