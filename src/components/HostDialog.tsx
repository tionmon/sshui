import {
  Dialog,
  DialogTitle,
  DialogContent,
  DialogActions,
  Button,
  TextField,
  Grid,
  MenuItem,
  Box,
  Typography,
  Tabs,
  Tab,
  Autocomplete,
} from '@mui/material'
import { useState, useEffect } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import type { HostEntry } from '../api/tauri'
import { useToast } from '../contexts/ToastContext'
import { FONT_MONO } from '../theme'
import { scanSshKeys } from '../api/tauri'
import HostAdvancedOptions, {
  advancedFromHost,
  advancedToEntry,
  validateAdvanced,
  type AdvancedState,
} from './HostAdvancedOptions'

export type HostDialogMode = 'add' | 'edit' | 'copy'

interface HostDialogProps {
  open: boolean
  mode?: HostDialogMode
  host?: HostEntry
  onClose: () => void
  onSave: (host: HostEntry) => Promise<void>
}

interface TabPanelProps {
  children?: React.ReactNode
  index: number
  value: number
}

function TabPanel(props: TabPanelProps) {
  const { children, value, index, ...other } = props
  return (
    <div hidden={value !== index} {...other}>
      {value === index && <Box sx={{ py: 2 }}>{children}</Box>}
    </div>
  )
}

function isWildcardPattern(host: string): boolean {
  return host.includes('*') || host.includes('?')
}

function HostDialog({ open, mode, host, onClose, onSave }: HostDialogProps) {
  const resolvedMode: HostDialogMode = mode ?? (host ? 'edit' : 'add')
  const [tabValue, setTabValue] = useState(0)
  const [proxyType, setProxyType] = useState<'none' | 'jump' | 'socks5' | 'custom'>('none')
  const [socks5Host, setSocks5Host] = useState('')
  const [socks5Port, setSocks5Port] = useState('1080')
  const [portInput, setPortInput] = useState('22')
  const [saving, setSaving] = useState(false)
  const { t } = useTranslation()
  const toast = useToast()
  const [advanced, setAdvanced] = useState<AdvancedState>(() => advancedFromHost(host))
  const [showAdvancedErrors, setShowAdvancedErrors] = useState(false)
  const advancedErrors = validateAdvanced(advanced, t)

  // Only scan SSH keys when the dialog is actually open
  const { data: sshKeys } = useQuery({
    queryKey: ['sshKeys'],
    queryFn: scanSshKeys,
    staleTime: 30000,
    enabled: open,
  })

  const [formData, setFormData] = useState<HostEntry>({
    host: '',
    hostname: '',
    user: '',
    port: 22,
    identity_file: '',
    proxy_jump: '',
    proxy_command: '',
  })

  useEffect(() => {
    if (open) {
      setTabValue(0)
      setAdvanced(advancedFromHost(host))
      setShowAdvancedErrors(false)
    }
    if (host) {
      setFormData({
        ...host,
        port: host.port ?? 22,
        identity_file: host.identity_file ?? '',
        proxy_jump: host.proxy_jump ?? '',
        proxy_command: host.proxy_command ?? '',
      })
      setPortInput(String(host.port ?? 22))
      if (host.proxy_jump) {
        setProxyType('jump')
        setSocks5Host('')
        setSocks5Port('1080')
      } else if (host.proxy_command?.includes('nc -x')) {
        setProxyType('socks5')
        const match = host.proxy_command.match(/nc -x ([^:]+):(\d+)/)
        if (match) {
          setSocks5Host(match[1])
          setSocks5Port(match[2])
        } else {
          setSocks5Host('')
          setSocks5Port('1080')
        }
      } else if (host.proxy_command) {
        setProxyType('custom')
        setSocks5Host('')
        setSocks5Port('1080')
      } else {
        setProxyType('none')
        setSocks5Host('')
        setSocks5Port('1080')
      }
    } else {
      setFormData({
        host: '',
        hostname: '',
        user: '',
        port: 22,
        identity_file: '',
        proxy_jump: '',
        proxy_command: '',
      })
      setPortInput('22')
      setProxyType('none')
      setSocks5Host('')
      setSocks5Port('1080')
    }
  }, [host, open])

  const handleChange = (field: keyof HostEntry, value: string | number | undefined) => {
    if (field === 'host' && typeof value === 'string') {
      value = value.replace(/\s+/g, '')
    }
    setFormData((prev) => ({ ...prev, [field]: value }))
  }

  const handleIdentityFileChange = (value: string | null) => {
    setFormData((prev) => ({ ...prev, identity_file: value || '' }))
  }

  const handleProxyTypeChange = (type: 'none' | 'jump' | 'socks5' | 'custom') => {
    setProxyType(type)
    if (type === 'none') {
      setFormData((prev) => ({ ...prev, proxy_jump: '', proxy_command: '' }))
    } else if (type === 'jump') {
      setFormData((prev) => ({ ...prev, proxy_command: '' }))
    } else if (type === 'socks5') {
      const h = socks5Host.trim()
      const p = socks5Port.trim()
      setFormData((prev) => ({
        ...prev,
        proxy_jump: '',
        proxy_command: h && p ? `nc -x ${h}:${p} %h %p` : '',
      }))
    } else if (type === 'custom') {
      setFormData((prev) => ({ ...prev, proxy_jump: '' }))
    }
  }

  useEffect(() => {
    if (proxyType !== 'socks5') return
    const h = socks5Host.trim()
    const p = socks5Port.trim()
    setFormData((prev) => ({
      ...prev,
      proxy_command: h && p ? `nc -x ${h}:${p} %h %p` : '',
    }))
  }, [proxyType, socks5Host, socks5Port])

  const wildcard = isWildcardPattern(formData.host)

  const handleSubmit = async () => {
    const trimmedHost = formData.host.trim()
    const trimmedHostname = formData.hostname?.trim() || ''
    const trimmedUser = formData.user?.trim() || ''

    if (!trimmedHost) {
      toast(t('hostDialog.errorHostRequired'), 'error')
      return
    }

    if (!trimmedHostname && !isWildcardPattern(trimmedHost)) {
      toast(t('hostDialog.errorHostnameRequired'), 'error')
      return
    }

    const trimmedPort = portInput.trim()
    let parsedPort: number | undefined
    if (trimmedPort) {
      const num = Number(trimmedPort)
      if (!Number.isInteger(num) || num < 1 || num > 65535) {
        toast(t('hostDialog.errorPortInvalid'), 'error')
        return
      }
      parsedPort = num === 22 ? undefined : num
    }

    if (Object.keys(advancedErrors).length > 0) {
      setShowAdvancedErrors(true)
      setTabValue(2)
      toast(t('hostDialog.adv.fixErrors'), 'error')
      return
    }

    const cleanedData: HostEntry = {
      host: trimmedHost,
      hostname: trimmedHostname || undefined,
      user: trimmedUser || undefined,
      port: parsedPort,
      identity_file: formData.identity_file?.trim() || undefined,
      proxy_jump: formData.proxy_jump?.trim() || undefined,
      proxy_command: formData.proxy_command?.trim() || undefined,
      ...advancedToEntry(advanced),
    }

    setSaving(true)
    try {
      await onSave(cleanedData)
      onClose()
    } catch (error) {
      let msg = String(error)
      try {
        const errorData = JSON.parse(String(error))
        if (errorData.code) {
          msg = String(t(`validation.${errorData.code}`, errorData.params || {}))
        }
      } catch {
        // Not structured JSON; keep raw message
      }
      toast(`${t('validation.saveFailed')}: ${msg}`, 'error')
    } finally {
      setSaving(false)
    }
  }

  const title =
    resolvedMode === 'edit'
      ? t('hostDialog.titleEdit')
      : resolvedMode === 'copy'
        ? t('hostDialog.titleCopy')
        : t('hostDialog.titleAdd')

  const subtitle =
    resolvedMode === 'edit'
      ? t('hostDialog.subtitleEdit')
      : resolvedMode === 'copy'
        ? t('hostDialog.subtitleCopy')
        : t('hostDialog.subtitleAdd')

  return (
    <Dialog open={open} onClose={() => !saving && onClose()} maxWidth="md" fullWidth>
      <DialogTitle>
        {title}
        <Typography variant="body2" color="text.secondary" sx={{ mt: 0.5 }}>
          {subtitle}
        </Typography>
      </DialogTitle>
      <DialogContent>
        <Tabs value={tabValue} onChange={(_, v) => setTabValue(v)} sx={{ mt: 1 }}>
          <Tab label={t('hostDialog.tabBasic')} />
          <Tab label={t('hostDialog.tabProxy')} />
          <Tab label={t('hostDialog.tabAdvanced')} />
        </Tabs>

        <TabPanel value={tabValue} index={0}>
          <Grid container spacing={2}>
            <Grid item xs={12}>
              <TextField
                fullWidth
                required
                autoFocus={resolvedMode === 'copy' || resolvedMode === 'add'}
                label={t('hostDialog.fieldHost')}
                value={formData.host}
                onChange={(e) => handleChange('host', e.target.value)}
                helperText={t('hostDialog.fieldHostHelper')}
                inputProps={{
                  autoCapitalize: 'none',
                  autoCorrect: 'off',
                  spellCheck: false,
                }}
              />
            </Grid>

            <Grid item xs={12} sm={8}>
              <TextField
                fullWidth
                required={!wildcard}
                label={t('hostDialog.fieldHostname')}
                value={formData.hostname || ''}
                onChange={(e) => handleChange('hostname', e.target.value)}
                helperText={t('hostDialog.fieldHostnameHelper')}
                inputProps={{
                  autoCapitalize: 'none',
                  autoCorrect: 'off',
                  spellCheck: false,
                }}
              />
            </Grid>

            <Grid item xs={12} sm={4}>
              <TextField
                fullWidth
                type="number"
                label={t('hostDialog.fieldPort')}
                value={portInput}
                placeholder="22"
                onChange={(e) => setPortInput(e.target.value)}
                inputProps={{ min: 1, max: 65535 }}
              />
            </Grid>

            <Grid item xs={12} sm={6}>
              <TextField
                fullWidth
                label={t('hostDialog.fieldUser')}
                value={formData.user || ''}
                onChange={(e) => handleChange('user', e.target.value)}
                helperText={t('hostDialog.fieldUserHelper')}
                inputProps={{
                  autoCapitalize: 'none',
                  autoCorrect: 'off',
                  spellCheck: false,
                }}
              />
            </Grid>

            <Grid item xs={12} sm={6}>
              <Autocomplete
                fullWidth
                freeSolo
                options={sshKeys?.map((key) => key.path) || []}
                value={formData.identity_file || ''}
                onChange={(_, value) => handleIdentityFileChange(value)}
                onInputChange={(_, value) => handleIdentityFileChange(value)}
                renderInput={(params) => (
                  <TextField
                    {...params}
                    label={t('hostDialog.fieldIdentityFile')}
                    placeholder={t('hostDialog.fieldIdentityFilePlaceholder')}
                    helperText={t('hostDialog.fieldIdentityFileHelper')}
                  />
                )}
                renderOption={(props, option) => {
                  const { key, ...optionProps } = props
                  const keyInfo = sshKeys?.find((k) => k.path === option)
                  return (
                    <li key={key} {...optionProps}>
                      <Box>
                        <Typography variant="body2">{option}</Typography>
                        {keyInfo && (
                          <Typography variant="caption" color="text.secondary">
                            {keyInfo.key_type} {keyInfo.size ? `(${keyInfo.size} bits)` : ''}
                          </Typography>
                        )}
                      </Box>
                    </li>
                  )
                }}
              />
            </Grid>
          </Grid>
        </TabPanel>

        <TabPanel value={tabValue} index={1}>
          <Grid container spacing={2}>
            <Grid item xs={12}>
              <TextField
                fullWidth
                select
                label={t('hostDialog.proxyType')}
                value={proxyType}
                onChange={(e) => handleProxyTypeChange(e.target.value as 'none' | 'jump' | 'socks5' | 'custom')}
              >
                <MenuItem value="none">{t('hostDialog.proxyTypeNone')}</MenuItem>
                <MenuItem value="jump">{t('hostDialog.proxyTypeJump')}</MenuItem>
                <MenuItem value="socks5">{t('hostDialog.proxyTypeSocks5')}</MenuItem>
                <MenuItem value="custom">{t('hostDialog.proxyTypeCustom')}</MenuItem>
              </TextField>
            </Grid>

            {proxyType === 'jump' && (
              <Grid item xs={12}>
                <TextField
                  fullWidth
                  label={t('hostDialog.fieldProxyJump')}
                  value={formData.proxy_jump || ''}
                  onChange={(e) => handleChange('proxy_jump', e.target.value)}
                  helperText={t('hostDialog.fieldProxyJumpHelper')}
                />
              </Grid>
            )}

            {proxyType === 'socks5' && (
              <>
                <Grid item xs={12}>
                  <Typography variant="body2" color="text.secondary" gutterBottom>
                    {t('hostDialog.socks5ConfigHint')}
                  </Typography>
                </Grid>
                <Grid item xs={12} sm={8}>
                  <TextField
                    fullWidth
                    label={t('hostDialog.fieldSocks5Host')}
                    value={socks5Host}
                    onChange={(e) => setSocks5Host(e.target.value)}
                    placeholder="127.0.0.1"
                  />
                </Grid>
                <Grid item xs={12} sm={4}>
                  <TextField
                    fullWidth
                    label={t('hostDialog.fieldSocks5Port')}
                    value={socks5Port}
                    onChange={(e) => setSocks5Port(e.target.value)}
                    placeholder="1080"
                  />
                </Grid>
                <Grid item xs={12}>
                  <Box
                    sx={(theme) => ({
                      bgcolor: theme.tokens.surface,
                      border: `1px solid ${theme.tokens.border}`,
                      px: 1.5,
                      py: 1.25,
                      borderRadius: '10px',
                    })}
                  >
                    <Typography variant="caption" color="text.secondary">
                      {t('hostDialog.generatedProxyCommand')}
                    </Typography>
                    <Typography variant="body2" sx={{ mt: 0.5, fontFamily: FONT_MONO, fontSize: '0.8125rem' }}>
                      {formData.proxy_command || 'nc -x <host>:<port> %h %p'}
                    </Typography>
                  </Box>
                </Grid>
              </>
            )}

            {proxyType === 'custom' && (
              <Grid item xs={12}>
                <TextField
                  fullWidth
                  multiline
                  rows={3}
                  label={t('hostDialog.fieldProxyCommand')}
                  value={formData.proxy_command || ''}
                  onChange={(e) => handleChange('proxy_command', e.target.value)}
                  helperText={t('hostDialog.fieldProxyCommandHelper')}
                />
              </Grid>
            )}
          </Grid>
        </TabPanel>

        <TabPanel value={tabValue} index={2}>
          <HostAdvancedOptions
            value={advanced}
            onChange={setAdvanced}
            errors={showAdvancedErrors ? advancedErrors : {}}
          />
        </TabPanel>
      </DialogContent>
      <DialogActions>
        <Button variant="text" onClick={onClose} disabled={saving}>
          {t('hostDialog.cancel')}
        </Button>
        <Button onClick={handleSubmit} variant="contained" disabled={!formData.host.trim() || saving}>
          {t('hostDialog.save')}
        </Button>
      </DialogActions>
    </Dialog>
  )
}

export default HostDialog
