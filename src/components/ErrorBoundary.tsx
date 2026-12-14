import { Component, type ErrorInfo, type ReactNode } from 'react'
import { Box, Button, Paper, Typography } from '@mui/material'
import { ErrorOutline } from '@mui/icons-material'
import i18n from '../i18n'

interface State {
  error: Error | null
}

class ErrorBoundary extends Component<{ children: ReactNode }, State> {
  state: State = { error: null }

  static getDerivedStateFromError(error: Error): State {
    return { error }
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    console.error('[ErrorBoundary]', error, info)
  }

  render() {
    if (!this.state.error) return this.props.children

    return (
      <Box sx={{ display: 'flex', alignItems: 'center', justifyContent: 'center', minHeight: '100vh', p: 3 }}>
        <Paper variant="outlined" sx={{ maxWidth: 460, p: 3.5, textAlign: 'center' }}>
          <ErrorOutline color="error" sx={{ fontSize: 36, mb: 1.5 }} />
          <Typography variant="h6" gutterBottom>
            {i18n.t('common.crashTitle')}
          </Typography>
          <Typography variant="body2" color="text.secondary" sx={{ mb: 2.5, wordBreak: 'break-word' }}>
            {this.state.error.message}
          </Typography>
          <Button
            variant="contained"
            onClick={() => {
              this.setState({ error: null })
              window.location.hash = '#/'
            }}
          >
            {i18n.t('common.crashReload')}
          </Button>
        </Paper>
      </Box>
    )
  }
}

export default ErrorBoundary
