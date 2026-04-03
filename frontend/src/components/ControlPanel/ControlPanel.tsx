import { useState } from 'react'
import { startRun, stopRun } from '../../api/client'
import { useOptimizationStore } from '../../store/optimizationStore'
import type { AlgorithmVariant } from '../../types/protocol'
import styles from './ControlPanel.module.css'

export function ControlPanel() {
  const { status, runId, config, setConfig, setRunId, setStatus, reset } =
    useOptimizationStore()

  const [popSize, setPopSize] = useState(config.population_size)
  const [maxGen,  setMaxGen]  = useState(config.max_generations)
  const [algo,    setAlgo]    = useState<'nsga2' | 'nsga2_memetic' | 'pure_ga'>('nsga2_memetic')
  const [wDv,     setWDv]     = useState(0.6)

  const isRunning = status === 'running'

  async function handleStart() {
    reset()

    let algorithm: AlgorithmVariant
    if (algo === 'nsga2')          algorithm = { type: 'Nsga2' }
    else if (algo === 'pure_ga')   algorithm = { type: 'PureGa', w_dv: wDv, w_tof: 1 - wDv }
    else                           algorithm = { type: 'Nsga2Memetic', memetic_fraction: 0.1 }

    const cfg = { population_size: popSize, max_generations: maxGen, algorithm }
    setConfig(cfg)
    setStatus('running')

    try {
      const id = await startRun(cfg)
      setRunId(id)
    } catch (e) {
      setStatus('error')
    }
  }

  async function handleStop() {
    if (runId) await stopRun(runId)
    setStatus('cancelled')
  }

  return (
    <div className={styles.panel}>
      <h2 className={styles.title}>Genetic Orbits</h2>
      <p className={styles.subtitle}>Earth–Moon trajectory optimizer</p>

      <div className={styles.field}>
        <label>Algorithm</label>
        <select value={algo} onChange={(e) => setAlgo(e.target.value as typeof algo)} disabled={isRunning}>
          <option value="nsga2_memetic">NSGA-II + Memetic</option>
          <option value="nsga2">NSGA-II</option>
          <option value="pure_ga">Pure GA (weighted sum)</option>
        </select>
      </div>

      {algo === 'pure_ga' && (
        <div className={styles.field}>
          <label>Δv weight: {wDv.toFixed(2)} (ToF: {(1 - wDv).toFixed(2)})</label>
          <input type="range" min={0.1} max={0.9} step={0.05} value={wDv}
            onChange={(e) => setWDv(Number(e.target.value))} disabled={isRunning} />
        </div>
      )}

      <div className={styles.field}>
        <label>Population size: {popSize}</label>
        <input type="range" min={20} max={300} step={10} value={popSize}
          onChange={(e) => setPopSize(Number(e.target.value))} disabled={isRunning} />
      </div>

      <div className={styles.field}>
        <label>Generations: {maxGen}</label>
        <input type="range" min={20} max={500} step={10} value={maxGen}
          onChange={(e) => setMaxGen(Number(e.target.value))} disabled={isRunning} />
      </div>

      <div className={styles.actions}>
        {!isRunning ? (
          <button className={styles.startBtn} onClick={handleStart}>▶ Start</button>
        ) : (
          <button className={styles.stopBtn} onClick={handleStop}>■ Stop</button>
        )}
      </div>

      {status !== 'idle' && (
        <div className={styles.statusBadge} data-status={status}>
          {status}
        </div>
      )}
    </div>
  )
}
