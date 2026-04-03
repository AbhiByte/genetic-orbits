import { create } from 'zustand'
import type {
  GenerationUpdate,
  IndividualPayload,
  ParetoFrontPayload,
  PopulationStats,
  RunConfig,
  RunStatus,
  TrajectoryPayload,
} from '../types/protocol'

const DEFAULT_CONFIG: RunConfig = {
  population_size: 100,
  max_generations: 200,
  algorithm: { type: 'Nsga2Memetic', memetic_fraction: 0.1 },
}

interface HistoryEntry {
  generation: number;
  paretoFront: IndividualPayload[];
  hypervolume: number;
}

interface OptimizationStore {
  // Run control
  runId:  string | null;
  status: RunStatus;
  config: RunConfig;

  // Live data
  currentGeneration: number;
  stats:             PopulationStats | null;
  paretoFront:       ParetoFrontPayload | null;

  // Trajectory cache: id → TrajectoryPayload
  trajectoryCache:  Map<string, TrajectoryPayload>;

  // Population cloud (current generation sample)
  populationSample: TrajectoryPayload[];

  // Historical Pareto front ring buffer (max 500 entries)
  history: HistoryEntry[];
  historyIndex: number; // currently viewed historical generation (null = latest)
  viewingHistoryGen: number | null;

  // UI state
  selectedTrajectoryId: string | null;
  hoveredIndividualId:  string | null;
  frameMode: 'rotating' | 'inertial';
  showPopulationCloud: boolean;

  // Hypervolume history for chart
  hypervolumeHistory: { generation: number; hv: number }[];

  // Actions
  setConfig:           (c: Partial<RunConfig>) => void;
  setRunId:            (id: string | null) => void;
  setStatus:           (s: RunStatus) => void;
  applyGenerationUpdate: (u: GenerationUpdate) => void;
  selectTrajectory:    (id: string | null) => void;
  hoverIndividual:     (id: string | null) => void;
  setFrameMode:        (m: 'rotating' | 'inertial') => void;
  setShowCloud:        (v: boolean) => void;
  setViewingHistoryGen: (gen: number | null) => void;
  reset:               () => void;
}

export const useOptimizationStore = create<OptimizationStore>((set, get) => ({
  runId:             null,
  status:            'idle',
  config:            DEFAULT_CONFIG,
  currentGeneration: 0,
  stats:             null,
  paretoFront:       null,
  trajectoryCache:   new Map(),
  populationSample:  [],
  history:           [],
  historyIndex:      -1,
  viewingHistoryGen: null,
  selectedTrajectoryId: null,
  hoveredIndividualId:  null,
  frameMode:         'rotating',
  showPopulationCloud: true,
  hypervolumeHistory: [],

  setConfig: (c) => set((s) => ({ config: { ...s.config, ...c } })),
  setRunId:  (id) => set({ runId: id }),
  setStatus: (status) => set({ status }),

  applyGenerationUpdate: (u) =>
    set((s) => {
      // Merge new trajectories into cache
      const newCache = new Map(s.trajectoryCache)
      for (const traj of u.new_trajectories) {
        newCache.set(traj.id, traj)
      }
      for (const traj of u.population_sample) {
        newCache.set(traj.id, traj)
      }

      // Append to history ring buffer (cap at 500)
      const entry: HistoryEntry = {
        generation:  u.generation,
        paretoFront: u.pareto_front.individuals,
        hypervolume: u.pareto_front.hypervolume,
      }
      const newHistory = [...s.history, entry].slice(-500)

      // Append to hypervolume chart data
      const newHvHistory = [
        ...s.hypervolumeHistory,
        { generation: u.generation, hv: u.pareto_front.hypervolume },
      ].slice(-500)

      return {
        currentGeneration: u.generation,
        stats:             u.stats,
        paretoFront:       u.pareto_front,
        trajectoryCache:   newCache,
        populationSample:  u.population_sample,
        history:           newHistory,
        hypervolumeHistory: newHvHistory,
        viewingHistoryGen: null, // snap back to live view on new data
      }
    }),

  selectTrajectory: (id) => set({ selectedTrajectoryId: id }),
  hoverIndividual:  (id) => set({ hoveredIndividualId: id }),
  setFrameMode:     (m) =>  set({ frameMode: m }),
  setShowCloud:     (v) =>  set({ showPopulationCloud: v }),
  setViewingHistoryGen: (gen) => set({ viewingHistoryGen: gen }),

  reset: () =>
    set({
      runId:             null,
      status:            'idle',
      currentGeneration: 0,
      stats:             null,
      paretoFront:       null,
      trajectoryCache:   new Map(),
      populationSample:  [],
      history:           [],
      historyIndex:      -1,
      viewingHistoryGen: null,
      selectedTrajectoryId: null,
      hoveredIndividualId:  null,
      hypervolumeHistory: [],
    }),
}))
