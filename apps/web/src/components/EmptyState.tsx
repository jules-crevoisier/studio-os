import type { ReactNode } from 'react'

export interface EmptyCard {
  mock: ReactNode
  title: string
  text: string
}

/** État vide type : petit intitulé, titre centré, sous-titre, action, puis trois cartes illustrées. */
export function EmptyState(props: {
  icon: ReactNode
  kicker: string
  title: string
  text: string
  action?: ReactNode
  cards?: EmptyCard[]
}) {
  return (
    <div className="empty">
      <div className="kicker">{props.icon}{props.kicker}</div>
      <h2>{props.title}</h2>
      <p>{props.text}</p>
      {props.action}
      {props.cards && (
        <div className="empty-cards">
          {props.cards.map((c) => (
            <div key={c.title} className="card empty-card">
              <div className="mock">{c.mock}</div>
              <h3>{c.title}</h3>
              <p>{c.text}</p>
            </div>
          ))}
        </div>
      )}
    </div>
  )
}

/** Briques de mini-maquettes en niveaux de gris pour les cartes d'état vide. */
export const Mock = {
  Row: ({ label, pill, done }: { label: string; pill?: string; done?: boolean }) => (
    <div className="mock-row">
      <span className="dot" style={done ? { background: '#00ca50', borderColor: '#00ca50' } : undefined} />
      {label}
      {pill && <span className="pill">{pill}</span>}
    </div>
  ),
  Lines: ({ widths }: { widths: number[] }) => (
    <>
      {widths.map((w, i) => <div key={i} className="mock-line" style={{ width: `${w}%` }} />)}
    </>
  ),
  Bar: ({ name, color, filled, phase }: { name: string; color: string; filled: number; phase: string }) => (
    <div className="mock-row" style={{ height: 30, flexDirection: 'column', alignItems: 'stretch', justifyContent: 'center', gap: 4 }}>
      <div style={{ display: 'flex', justifyContent: 'space-between' }}><span>{name}</span><span>{phase}</span></div>
      <div className="phasebar">
        {[0, 1, 2, 3].map((i) => <i key={i}><b style={{ width: i < filled ? '100%' : 0, background: color }} /></i>)}
      </div>
    </div>
  ),
}
