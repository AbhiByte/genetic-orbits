import { ScatterChart, Scatter, XAxis, YAxis, Tooltip, ResponsiveContainer, CartesianGrid } from 'recharts'
import { useOptimizationStore } from '../../store/optimizationStore'
import styles from './ParetoPlot.module.css'

export function ParetoPlot() {
  const paretoFront   = useOptimizationStore((s) => s.paretoFront)
  const history       = useOptimizationStore((s) => s.history)
  const viewingGen    = useOptimizationStore((s) => s.viewingHistoryGen)
  const setViewingGen = useOptimizationStore((s) => s.setViewingHistoryGen)
  const selectTraj    = useOptimizationStore((s) => s.selectTrajectory)
  const hoverInd      = useOptimizationStore((s) => s.hoverIndividual)
  const paretoTrajIds = new Set(
    (paretoFront?.trajectories ?? []).map((t) => t.id)
  )

  // Determine which individuals to show
  const displayedInds = viewingGen !== null
    ? (history.find((h) => h.generation === viewingGen)?.paretoFront ?? [])
    : (paretoFront?.individuals ?? [])

  const data = displayedInds.map((ind) => ({
    x:  ind.objectives[0],
    y:  ind.objectives[1],
    id: ind.id,
  }))

  return (
    <div className={styles.container}>
      <div className={styles.header}>
        <span className={styles.title}>Pareto Front</span>
        <span className={styles.axis}>← Δv (km/s) vs ToF (days) →</span>
      </div>

      <ResponsiveContainer width="100%" height={220}>
        <ScatterChart margin={{ top: 8, right: 12, bottom: 8, left: 0 }}>
          <CartesianGrid stroke="#1e2332" strokeDasharray="3 3" />
          <XAxis
            dataKey="x"
            type="number"
            domain={['auto', 'auto']}
            name="Δv"
            tick={{ fontSize: 10, fill: '#64748b' }}
            tickFormatter={(v) => `${v.toFixed(1)}`}
          />
          <YAxis
            dataKey="y"
            type="number"
            domain={['auto', 'auto']}
            name="ToF"
            tick={{ fontSize: 10, fill: '#64748b' }}
            tickFormatter={(v) => `${v.toFixed(0)}d`}
            width={32}
          />
          <Tooltip
            cursor={{ strokeDasharray: '3 3' }}
            contentStyle={{ background: '#0f1117', border: '1px solid #1e2332', fontSize: 11 }}
            formatter={(v: number, name: string) =>
              name === 'Δv' ? [`${v.toFixed(3)} km/s`, 'Δv'] : [`${v.toFixed(2)} days`, 'ToF']
            }
          />
          <Scatter
            data={data}
            fill="#38bdf8"
            opacity={0.85}
            onClick={(d: { id: string }) => {
              // Find a trajectory for this individual
              const traj = paretoFront?.trajectories.find((t) =>
                paretoFront?.individuals.find((i) => i.id === d.id)
              )
              if (traj) selectTraj(traj.id)
            }}
            onMouseEnter={(d: { id: string }) => hoverInd(d.id)}
            onMouseLeave={() => hoverInd(null)}
          />
        </ScatterChart>
      </ResponsiveContainer>

      {history.length > 1 && (
        <div className={styles.slider}>
          <span className={styles.sliderLabel}>
            {viewingGen !== null ? `Gen ${viewingGen}` : 'Live'}
          </span>
          <input
            type="range"
            min={0}
            max={history.length - 1}
            value={viewingGen !== null
              ? history.findIndex((h) => h.generation === viewingGen)
              : history.length - 1}
            onChange={(e) => {
              const idx = Number(e.target.value)
              if (idx === history.length - 1) setViewingGen(null)
              else setViewingGen(history[idx].generation)
            }}
            className={styles.rangeInput}
          />
        </div>
      )}
    </div>
  )
}
