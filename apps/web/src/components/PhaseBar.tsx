import type { Phase } from '../api'

/** Barre segmentée : un segment par phase, rempli au prorata des étapes terminées. */
export function PhaseBar({ phases, color }: { phases: Phase[]; color: string }) {
  return (
    <div className="phasebar" title={phases.map((p) => `${p.name} ${p.done}/${p.total}`).join(' · ')}>
      {phases.map((p) => (
        <i key={p.name}>
          <b style={{ width: `${p.total ? (p.done / p.total) * 100 : 0}%`, background: color }} />
        </i>
      ))}
    </div>
  )
}

export function Pastille({ name, color, size = 28 }: { name: string; color: string; size?: number }) {
  return (
    <span className="pastille" style={{ background: color, width: size, height: size, fontSize: size * 0.43 }}>
      {name.trim().charAt(0).toUpperCase()}
    </span>
  )
}
