import { CssBaseline } from '@mui/material'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { HashRouter } from 'react-router-dom'
import { isTauri } from '@tauri-apps/api/core'
import { ThemeContextProvider } from './contexts/ThemeContext'
import { ToastProvider } from './contexts/ToastContext'
import ErrorBoundary from './components/ErrorBoundary'
import Layout from './components/Layout'
import BrowserNotice from './components/BrowserNotice'

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      refetchOnWindowFocus: false,
      retry: 1,
    },
  },
})

function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <ThemeContextProvider>
        <CssBaseline />
        <ToastProvider>
          <ErrorBoundary>
            {isTauri() ? (
              <HashRouter>
                <Layout />
              </HashRouter>
            ) : (
              <BrowserNotice />
            )}
          </ErrorBoundary>
        </ToastProvider>
      </ThemeContextProvider>
    </QueryClientProvider>
  )
}

export default App
