import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query'
import {
  Alert,
  Box,
  Button,
  Chip,
  IconButton,
  InputAdornment,
  Paper,
  Skeleton,
  Table,
  TableBody,
  TableCell,
  TableContainer,
  TableHead,
  TableRow,
  TextField,
  Tooltip,
  Typography,
} from '@mui/material'
import {
  Add,
  ContentCopyOutlined,
  EditOutlined,
  DeleteOutline,
  Search,
  Refresh,
  DnsOutlined,
  VpnKeyOutlined,
  PasswordOutlined,
} from '@mui/icons-material'
import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { loadSshConfig, deleteHost, addHost, updateHost, type HostEntry } from '../api/tauri'
import HostDialog, { type HostDialogMode } from '../components/HostDialog'
import PageHeader from '../components/PageHeader'
import EmptyState from '../components/EmptyState'
import { useToast, errorMessage } from '../contexts/ToastContext'
import { confirmAction } from '../lib/confirm'
import { FONT_MONO } from '../theme'

function nextCopyHostName(source: string, existingNames: Set<string>): string {
  const base = `${source}-copy`
  if (!existingNames.has(base)) return base
  let n = 2
  while (existingNames.has(`${base}-${n}`)) n++
  return `${base}-${n}`
}

function HostsPage() {
  const [searchQuery, setSearchQuery] = useState('')
  const [dialogOpen, setDialogOpen] = useState(false)
  const [dialogMode, setDialogMode] = useState<HostDialogMode>('add')
  const [dialogHost, setDialogHost] = useState<HostEntry | undefined>()
  const queryClient = useQueryClient()
  const toast = useToast()
  const { t } = useTranslation()

  const { data: config, isLoading, isFetching, error, refetch } = useQuery({
    queryKey: ['sshConfig'],
    queryFn: loadSshConfig,
  })

  const invalidate = () => {
    queryClient.invalidateQueries({ queryKey: ['sshConfig'] })
    queryClient.invalidateQueries({ queryKey: ['backups'] })
  }

  const addMutation = useMutation({ mutationFn: addHost, onSuccess: invalidate })

  const updateMutation = useMutation({
    mutationFn: ({ name, entry }: { name: string; entry: HostEntry }) => updateHost(name, entry),
    onSuccess: invalidate,
  })

  const deleteMutation = useMutation({ mutationFn: deleteHost, onSuccess: invalidate })

  const hosts = (config?.hosts ?? []).filter((host) => host && host.host)
  const query = searchQuery.toLowerCase()
  const filteredHosts = hosts.filter(
    (host) =>
      host.host.toLowerCase().includes(query) ||
      host.hostname?.toLowerCase().includes(query) ||
      host.user?.toLowerCase().includes(query),
  )

  const handleDelete = async (hostName: string) => {
    try {
      const confirmed = await confirmAction(
        t('hosts.deleteConfirm', { hostName }),
        t('hosts.deleteConfirmTitle'),
      )
      if (!confirmed) return
      await deleteMutation.mutateAsync(hostName)
      toast(t('hosts.deleted'))
    } catch (err) {
      toast(`${t('hosts.deleteFailed')}: ${errorMessage(err)}`, 'error')
    }
  }

  const handleAdd = () => {
    setDialogMode('add')
    setDialogHost(undefined)
    setDialogOpen(true)
  }

  const handleEdit = (host: HostEntry) => {
    setDialogMode('edit')
    setDialogHost(host)
    setDialogOpen(true)
  }

  const handleCopy = (host: HostEntry) => {
    const existingNames = new Set(hosts.map((h) => h.host))
    const cloned: HostEntry = {
      ...host,
      host: nextCopyHostName(host.host, existingNames),
      local_forward: host.local_forward ? [...host.local_forward] : undefined,
      remote_forward: host.remote_forward ? [...host.remote_forward] : undefined,
      dynamic_forward: host.dynamic_forward ? [...host.dynamic_forward] : undefined,
      extra_options: host.extra_options ? { ...host.extra_options } : undefined,
    }
    setDialogMode('copy')
    setDialogHost(cloned)
    setDialogOpen(true)
  }

  // Errors propagate to HostDialog, which keeps the dialog open and reports them.
  const handleSave = async (host: HostEntry) => {
    if (dialogMode === 'edit' && dialogHost) {
      await updateMutation.mutateAsync({ name: dialogHost.host, entry: host })
    } else {
      await addMutation.mutateAsync(host)
    }
    toast(t('hosts.saved'))
  }

  const columns = [
    t('hosts.tableHost'),
    t('hosts.tableHostname'),
    t('hosts.tableUser'),
    t('hosts.tablePort'),
    t('hosts.tableAuth'),
    t('hosts.tableProxy'),
  ]

  return (
    <Box>
      <PageHeader
        title={t('hosts.title')}
        description={t('hosts.subtitle')}
        meta={!isLoading && !error && <Chip label={hosts.length} />}
        actions={
          <>
            <Button startIcon={<Refresh />} onClick={() => refetch()} disabled={isFetching}>
              {t('hosts.refresh')}
            </Button>
            <Button variant="contained" startIcon={<Add />} onClick={handleAdd}>
              {t('hosts.addHost')}
            </Button>
          </>
        }
      />

      {error && (
        <Alert
          severity="error"
          sx={{ mb: 2 }}
          action={
            <Button size="small" color="inherit" onClick={() => refetch()}>
              {t('common.retry')}
            </Button>
          }
        >
          {t('hosts.loadError')}: {errorMessage(error)}
        </Alert>
      )}

      {dialogOpen && (
        <HostDialog
          open={dialogOpen}
          mode={dialogMode}
          host={dialogHost}
          onClose={() => setDialogOpen(false)}
          onSave={handleSave}
        />
      )}

      <TableContainer component={Paper}>
        <Box sx={{ display: 'flex', alignItems: 'center', gap: 1.5, px: 2, py: 1.5 }}>
          <TextField
            placeholder={t('hosts.searchPlaceholder')}
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            sx={{ width: 300 }}
            InputProps={{
              startAdornment: (
                <InputAdornment position="start">
                  <Search sx={{ fontSize: 16, color: 'text.secondary' }} />
                </InputAdornment>
              ),
            }}
            inputProps={{ autoCapitalize: 'none', autoCorrect: 'off', spellCheck: false }}
          />
          {searchQuery && (
            <Typography variant="body2" color="text.secondary">
              {t('hosts.count', { count: filteredHosts.length })}
            </Typography>
          )}
        </Box>
        <Table>
          <TableHead>
            <TableRow>
              {columns.map((label) => (
                <TableCell key={label}>{label}</TableCell>
              ))}
              <TableCell align="right" sx={{ width: 124 }}>
                {t('hosts.tableActions')}
              </TableCell>
            </TableRow>
          </TableHead>
          <TableBody>
            {isLoading ? (
              [0, 1, 2].map((i) => (
                <TableRow key={i}>
                  {[0, 1, 2, 3, 4, 5, 6].map((j) => (
                    <TableCell key={j}>
                      <Skeleton width={j === 0 ? 120 : j === 6 ? 84 : 76} height={16} sx={{ ml: j === 6 ? 'auto' : 0 }} />
                    </TableCell>
                  ))}
                </TableRow>
              ))
            ) : filteredHosts.length > 0 ? (
              filteredHosts.map((host, index) => (
                <TableRow key={`${host.host}-${index}`} hover>
                  <TableCell>
                    <Typography variant="body1" fontWeight={500} noWrap>
                      {host.host}
                    </Typography>
                  </TableCell>
                  <TableCell sx={{ fontFamily: FONT_MONO, fontSize: '0.8125rem' }}>{host.hostname || '—'}</TableCell>
                  <TableCell sx={{ color: host.user ? 'text.primary' : 'text.secondary' }}>{host.user || '—'}</TableCell>
                  <TableCell sx={{ fontFamily: FONT_MONO, fontSize: '0.8125rem' }}>{host.port || 22}</TableCell>
                  <TableCell>
                    {host.identity_file ? (
                      <Tooltip title={host.identity_file}>
                        <Chip icon={<VpnKeyOutlined />} label={t('hosts.authKey')} color="success" />
                      </Tooltip>
                    ) : (
                      <Chip icon={<PasswordOutlined />} label={t('hosts.authPassword')} variant="outlined" />
                    )}
                  </TableCell>
                  <TableCell>
                    <Box sx={{ display: 'flex', gap: 0.5 }}>
                      {host.proxy_jump && <Chip label={t('hosts.proxyJump')} color="info" />}
                      {host.proxy_command && <Chip label={t('hosts.proxyCommand')} color="warning" />}
                      {!host.proxy_jump && !host.proxy_command && (
                        <Typography variant="body2" color="text.secondary">
                          —
                        </Typography>
                      )}
                    </Box>
                  </TableCell>
                  <TableCell align="right" sx={{ py: 0.5, whiteSpace: 'nowrap' }}>
                    <Tooltip title={t('hosts.copyHost')}>
                      <IconButton size="small" aria-label={t('hosts.copyHost')} onClick={() => handleCopy(host)}>
                        <ContentCopyOutlined />
                      </IconButton>
                    </Tooltip>
                    <Tooltip title={t('common.edit')}>
                      <IconButton size="small" aria-label={t('common.edit')} onClick={() => handleEdit(host)}>
                        <EditOutlined />
                      </IconButton>
                    </Tooltip>
                    <Tooltip title={t('common.delete')}>
                      <IconButton size="small" color="error" aria-label={t('common.delete')} onClick={() => handleDelete(host.host)}>
                        <DeleteOutline />
                      </IconButton>
                    </Tooltip>
                  </TableCell>
                </TableRow>
              ))
            ) : (
              <TableRow>
                <TableCell colSpan={7} sx={{ p: 0 }}>
                  <EmptyState
                    icon={searchQuery ? <Search /> : <DnsOutlined />}
                    title={searchQuery ? t('hosts.noHostsFound') : t('hosts.noHostsConfigured')}
                    description={searchQuery ? undefined : t('hosts.emptyHint')}
                    action={
                      !searchQuery && (
                        <Button variant="contained" startIcon={<Add />} onClick={handleAdd}>
                          {t('hosts.addHost')}
                        </Button>
                      )
                    }
                  />
                </TableCell>
              </TableRow>
            )}
          </TableBody>
        </Table>
      </TableContainer>
    </Box>
  )
}

export default HostsPage
