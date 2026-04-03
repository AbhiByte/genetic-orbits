import { LineChart, Line, XAxis, YAxis, Tooltip, ResponsiveContainer } from 'recharts'
import { useOptimizationStore } from '../../store/optimizationStore'
import styles from './StatsPanel.module.css'

export function StatsPanel() {
  const stats           = useOptimizationStore((s) => s.stats)
  const hypervolumeHistory = useOptimizationStore((s) => s.hypervolumeHistory)
  const showCloud       = useOptimizationStore((s) => s.showPopulationCloud)
  const setShowCloud    = useOptimizationStore((s) => s.setShowCloud)

  return (
    <div className={styles.panel}>
      {stats ? (
        <>
          <div className={styles.grid}>
            <Stat label="Generation"   value={stats.generation} />
            <Stat label="Front size"   value={stats.front0_size} />
            <Stat label="Best Δv"      value={`${stats.best_dv_kms.toFixed(2)} km/s`} />
            <Stat label="Best ToF"     value={`${stats.best_tof_days.toFixed(1)} d`} />
            <Stat label="Feasible"     value={`${stats.feasibility_pct.toFixed(0)}%`} />
            <Stat label="Hypervolume"  value={stats.hypervolume.toFixed(3)} />
          </div>

          {hypervolumeHistory.length > 1 && (
            <div className={styles.chart}>
              <div className={styles.chartLabel}>Hypervolume</div>
              <ResponsiveContainer width="100%" height={80}>
                <LineChart data={hypervolumeHistory}>
                  <XAxis dataKey="generation" hide />
                  <YAxis hide />
                  <Tooltip
                    contentStyle={{ background: '#0f1117', border: '1px solid #1e2332', fontSize: 11 }}
                    formatter={(v: number) => v.toFixed(4)}
                    labelFormatter={(g) => `Gen ${g}`}
                  />
                  <Line type="monotone" dataKey="hv" dot={false} stroke="#22c55e" strokeWidth={1.5} />
                </LineChart>
              </ResponsiveContainer>
            </div>
          )}

          <label className={styles.toggle}>
            <input type="checkbox" checked={showCloud} onChange={(e) => setShowCloud(e.target.checked)} />
            Show population cloud
          </label>
        </>
      ) : (
        <p className={styles.empty}>Start a run to see stats</p>
      )}
    </div>
  )
}

function Stat({ label, value }: { label: string; value: string | number }) {
  return (
    <div className={styles.stat}>
      <div className={styles.statLabel}>{label}</div>
      <div className={styles.statValue}>{value}</div>
    </div>
  )
}
