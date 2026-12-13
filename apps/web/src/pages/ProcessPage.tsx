import { ChevronLeft, Star, Workflow } from 'lucide-react'
import { useEffect, useState } from 'react'
import { api, type ProcessTemplate } from '../api'
import { navigate } from '../router'

export function ProcessList() {
  const [templates, setTemplates] = useState<ProcessTemplate[]>([])
  useEffect(() => { api.templates().then(setTemplates) }, [])
  return (
    <div className="page">
      <div className="page-narrow">
        <div className="segmented" style={{ marginBottom: 16 }}>
          <button className="on">Projets</button>
          <button disabled title="Bientôt disponible">Abonnements</button>
        </div>
        <div className="card list-rows">
          {templates.map((t, i) => (
            <button key={t.id} className="list-row" onClick={() => navigate(`/process/${t.id}`)}>
              <Workflow size={15} className="muted" />
              <span style={{ flex: 1 }}>{t.name}</span>
              <span className="muted small">{t.stages.length} phases · {t.steps.length} étapes</span>
              {i === 0 && <span className="badge"><Star size={10} />Par défaut</span>}
            </button>
          ))}
        </div>
      </div>
    </div>
  )
}

export function ProcessDetail({ id }: { id: string }) {
  const [t, setT] = useState<ProcessTemplate | null>(null)
  const [phase, setPhase] = useState(0)
  useEffect(() => { api.templates().then((all) => setT(all.find((x) => x.id === id) ?? null)) }, [id])
  if (!t) return <div className="page muted">Chargement…</div>

  const steps = t.steps.filter((s) => s.stage === t.stages[phase])
  const items = steps.filter((s) => s.audience === 'client')
  const tasks = steps.filter((s) => s.audience === 'studio')
  return (
    <div className="page">
      <button className="link" onClick={() => navigate('/process')} style={{ display: 'flex', alignItems: 'center', gap: 4, marginBottom: 16 }}>
        <ChevronLeft size={14} />Process
      </button>
      <div className="process-grid">
        <div className="phase-list">
          {t.stages.map((s, i) => {
            const st = t.steps.filter((x) => x.stage === s)
            const ni = st.filter((x) => x.audience === 'client').length
            const nt = st.length - ni
            return (
              <div key={s}>
                {i > 0 && <div className="phase-gap" />}
                <button className={`phase-card ${i === phase ? 'on' : ''}`} style={{ width: '100%' }} onClick={() => setPhase(i)}>
                  <span className="num">{i + 1}</span>
                  <span><strong>{s}</strong><small>{ni} étape{ni > 1 ? 's' : ''} client, {nt} tâche{nt > 1 ? 's' : ''}</small></span>
                </button>
              </div>
            )
          })}
        </div>
        <div className="card panel">
          <div className="panel-title" style={{ height: 48, gap: 10, color: 'var(--text)' }}>
            <span className="num">{phase + 1}</span><h2>{t.stages[phase]}</h2>
          </div>
          <div className="panel-cols">
            <div>
              <div className="panel-title">Étapes client</div>
              {items.map((s) => <div key={s.key} className="item"><span className="check" /><div className="t">{s.title}{s.form && <small>Questionnaire lié</small>}</div></div>)}
              {!items.length && <div className="item faint">Aucune</div>}
            </div>
            <div>
              <div className="panel-title">Tâches du studio</div>
              {tasks.map((s) => <div key={s.key} className="item"><span className="check" /><div className="t">{s.title}</div></div>)}
              {!tasks.length && <div className="item faint">Aucune</div>}
            </div>
          </div>
        </div>
      </div>
      <p className="faint small" style={{ marginTop: 16 }}>L'édition des process arrive bientôt. Les projets gardent une copie du process au lancement.</p>
    </div>
  )
}
