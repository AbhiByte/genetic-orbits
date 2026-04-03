import { useEffect, useRef } from 'react'
import type { WsMessage } from '../types/protocol'
import { useOptimizationStore } from '../store/optimizationStore'

export function useOptimizationStream(runId: string | null) {
  const applyUpdate = useOptimizationStore((s) => s.applyGenerationUpdate)
  const setStatus   = useOptimizationStore((s) => s.setStatus)
  const wsRef       = useRef<WebSocket | null>(null)

  useEffect(() => {
    if (!runId) return
    // Use native WebSocket: Vite proxy forwards /api with ws: true
    const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:'
    const ws = new WebSocket(`${protocol}//${window.location.host}/api/run/${runId}/stream`)
    wsRef.current = ws

    ws.onmessage = (e) => {
      let msg: WsMessage
      try { msg = JSON.parse(e.data) } catch { return }

      if (msg.type === 'generation_update') {
        applyUpdate(msg)
      } else if (msg.type === 'run_complete') {
        setStatus('completed')
        ws.close()
      } else if (msg.type === 'run_error') {
        setStatus('error')
        ws.close()
      }
    }

    ws.onerror  = () => setStatus('error')
    ws.onclose  = () => {
      const status = useOptimizationStore.getState().status
      if (status === 'running') setStatus('error')
    }

    return () => {
      ws.close()
      wsRef.current = null
    }
  }, [runId, applyUpdate, setStatus])
}
