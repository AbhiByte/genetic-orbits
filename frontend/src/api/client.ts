import type { RunConfig } from '../types/protocol'

const BASE = '/api'

export async function startRun(config: RunConfig): Promise<string> {
  const res = await fetch(`${BASE}/run`, {
    method:  'POST',
    headers: { 'Content-Type': 'application/json' },
    body:    JSON.stringify(config),
  })
  if (!res.ok) throw new Error(`Start run failed: ${res.status}`)
  const data = await res.json()
  return data.run_id as string
}

export async function stopRun(runId: string): Promise<void> {
  await fetch(`${BASE}/run/${runId}`, { method: 'DELETE' })
}

export async function getStatus(runId: string) {
  const res = await fetch(`${BASE}/run/${runId}/status`)
  if (!res.ok) throw new Error(`Get status failed: ${res.status}`)
  return res.json()
}
