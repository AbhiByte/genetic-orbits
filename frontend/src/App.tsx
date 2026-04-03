import { ControlPanel } from './components/ControlPanel/ControlPanel'
import { TrajectoryViewer } from './components/TrajectoryViewer/TrajectoryViewer'
import { ParetoPlot } from './components/ParetoPlot/ParetoPlot'
import { StatsPanel } from './components/StatsPanel/StatsPanel'
import { useOptimizationStream } from './hooks/useOptimizationStream'
import { useOptimizationStore } from './store/optimizationStore'
import styles from './App.module.css'

function App() {
  const runId = useOptimizationStore((s) => s.runId)
  useOptimizationStream(runId)

  return (
    <div className={styles.root}>
      <aside className={styles.sidebar}>
        <ControlPanel />
        <ParetoPlot />
        <StatsPanel />
      </aside>
      <main className={styles.viewer}>
        <TrajectoryViewer />
      </main>
    </div>
  )
}

export default App
