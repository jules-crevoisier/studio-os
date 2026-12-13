import { Check, Copy, Lock } from 'lucide-react'
import { useEffect, useMemo, useState, type ReactNode } from 'react'
import { api, type Client, type ProjectDetail, type ProjectForm, type ProjectSummary, type Step, type StepStatus, type Studio } from '../api'
import { Pastille } from '../components/PhaseBar'
import { navigate } from '../router'
import { ContractEditor, Contracts, InvoiceEditor, Invoices } from './Paperwork'

export type ClientTab = 'apercu' | 'contrats' | 'factures'

const KIND: Record<string, string> = {
  form: 'Questionnaire', call: 'Appel', proposal: 'Proposition', contract: 'Contrat', invoice: 'Facture',
  onboarding: 'Onboarding', document: 'Document', moodboard: 'Moodboard', review: 'Review',
  approval: 'Validation', delivery: 'Livraison', task: 'Tâche',
}

function turn(s: Step): { label: string; cls: string } {
  if (s.status === 'done') return { label: 'Terminé', cls: 'green' }
  if (s.status === 'skipped') return { label: 'Sauté', cls: '' }
  if (s.status === 'locked') return { label: 'En attente', cls: '' }
  if (s.audience === 'client') return { label: 'Au client', cls: 'blue' }
  return { label: s.status === 'in_progress' ? 'En cours' : 'À vous', cls: 'amber' }
}

export function ClientPage({ studio, client, projects, tab, docId }: { studio: Studio; client: Client; projects: ProjectSummary[]; tab: ClientTab; docId?: string }) {
  const summary = projects.find((p) => p.client_id === client.id)
  const head = (
    <>
      <div className="client-head">
        <Pastille name={client.name} color={client.color} size={36} />
        <div>
          <h1 style={{ fontSize: 20, lineHeight: '26px' }}>{client.name}</h1>
          <p className="muted small">{summary ? summary.name : 'Aucun projet'}{summary?.end_date ? ` · fin prévue le ${new Date(summary.end_date).toLocaleDateString('fr-FR')}` : ''}</p>
        </div>
      </div>
      <div className="client-tabs no-print">
        {([['apercu', "Vue d'ensemble"], ['contrats', 'Contrats'], ['factures', 'Factures']] as const).map(([k, l]) => (
          <button key={k} className={tab === k ? 'on' : ''} onClick={() => navigate(`/clients/${client.id}${k === 'apercu' ? '' : '/' + k}`)}>{l}</button>
        ))}
      </div>
    </>
  )
  if (tab !== 'apercu') {
    const wide = !!docId
    return (
      <div className="page">
        <div className={wide ? '' : 'page-narrow'}>
          {!wide && head}
          {tab === 'contrats' && (docId ? <ContractEditor studio={studio} client={client} id={docId} /> : <Contracts studio={studio} client={client} project={summary} />)}
          {tab === 'factures' && (docId ? <InvoiceEditor studio={studio} client={client} id={docId} /> : <Invoices studio={studio} client={client} project={summary} />)}
        </div>
      </div>
    )
  }
  return <Overview studio={studio} summary={summary} head={head} />
}

function Overview({ studio, summary, head }: { studio: Studio; summary?: ProjectSummary; head: ReactNode }) {
  const [p, setP] = useState<ProjectDetail | null>(null)
  const [forms, setForms] = useState<ProjectForm[]>([])
  const [phase, setPhase] = useState<string | null>(null)
  const [err, setErr] = useState<string | null>(null)
  const [copied, setCopied] = useState<string | null>(null)

  useEffect(() => {
    if (!summary) return
    api.project(studio.id, summary.id).then((d) => {
      setP(d)
      setPhase((cur) => cur ?? summary.current_phase ?? d.stages[0])
    }, (e) => setErr(e.message))
    api.forms(studio.id, summary.id).then(setForms)
  }, [studio.id, summary])

  const byPhase = useMemo(() => {
    const m = new Map<string, Step[]>()
    p?.stages.forEach((s) => m.set(s, p.steps.filter((x) => x.stage === s)))
    return m
  }, [p])

  if (!summary) return <div className="page"><div className="page-narrow">{head}<p className="muted">Ce client n'a pas encore de projet.</p></div></div>
  if (!p) return <div className="page"><div className="page-narrow">{head}<p className="muted">{err ?? 'Chargement…'}</p></div></div>

  const change = (s: Step, status: StepStatus) => {
    setErr(null)
    api.setStep(studio.id, p.id, s.key, status).then(setP, (e) => setErr(e.message))
  }
  const steps = byPhase.get(phase ?? '') ?? []
  const items = steps.filter((s) => s.audience === 'client')
  const tasks = steps.filter((s) => s.audience === 'studio')
  const quiz = forms.find((f) => f.profile)

  const row = (s: Step) => {
    const t = turn(s)
    const form = forms.find((f) => f.step_key === s.key)
    const finished = s.status === 'done' || s.status === 'skipped'
    return (
      <div key={s.key} className={`item ${s.status}`}>
        <button
          className={`check ${finished ? 'on' : ''}`}
          disabled={s.status === 'locked' || finished}
          onClick={() => change(s, 'done')}
          title={s.status === 'locked' ? 'Attend les étapes précédentes' : 'Marquer comme terminé'}
        >
          {finished ? <Check size={11} strokeWidth={3} /> : s.status === 'locked' ? <Lock size={8} /> : null}
        </button>
        <div className="t"><span>{s.title}</span><small>{KIND[s.kind] ?? s.kind}</small></div>
        <div className="row-actions">
          {form && !form.submitted_at && (
            <button className="btn sm ghost" onClick={() => {
              navigator.clipboard.writeText(`${location.origin}/f/${form.token}`)
              setCopied(s.key)
              setTimeout(() => setCopied(null), 1500)
            }}>
              <Copy size={12} />{copied === s.key ? 'Copié' : 'Lien client'}
            </button>
          )}
          {s.status === 'locked' && <button className="btn sm ghost" onClick={() => change(s, 'ready')}>Débloquer</button>}
          {!finished && <button className="btn sm ghost" onClick={() => change(s, 'skipped')}>Sauter</button>}
        </div>
        <span className={`badge ${t.cls}`}>{t.label}</span>
      </div>
    )
  }

  return (
    <div className="page">
      <div className="page-narrow">
        {head}

        <div className="phase-tabs">
          {p.stages.map((s, i) => {
            const st = byPhase.get(s) ?? []
            const done = st.filter((x) => x.status === 'done' || x.status === 'skipped').length
            const all = done === st.length
            return (
              <button key={s} className={`phase-tab ${phase === s ? 'on' : ''}`} onClick={() => setPhase(s)}>
                <span className={`num ${all ? 'done' : phase === s ? '' : 'idle'}`}>{all ? <Check size={11} strokeWidth={3} /> : i + 1}</span>
                <span><strong>{s}</strong><small>{all ? 'Terminé' : `${done} sur ${st.length}`}</small></span>
              </button>
            )
          })}
        </div>
        {err && <p className="error" style={{ marginBottom: 12 }}>{err}</p>}

        <div className="card panel">
          <div className="panel-cols">
            <div>
              <div className="panel-title">Étapes client</div>
              {items.length ? items.map(row) : <div className="item faint">Aucune étape client dans cette phase</div>}
            </div>
            <div>
              <div className="panel-title">Tâches du studio</div>
              {tasks.length ? tasks.map(row) : <div className="item faint">Aucune tâche dans cette phase</div>}
            </div>
          </div>
        </div>

        {quiz?.profile && (
          <div className="card profile-card">
            <h2>Profil de marque</h2>
            <div className="dims">
              {quiz.profile.scores.map((d) => (
                <div key={d.key} className="dim">
                  <span>{d.low}</span>
                  <div className="dim-bar"><i style={{ left: `${(d.value + 100) / 2}%` }} /></div>
                  <span>{d.high}</span>
                </div>
              ))}
            </div>
            <div className="tags">{quiz.profile.keywords.map((k) => <span key={k} className="badge">{k}</span>)}</div>
          </div>
        )}
      </div>
    </div>
  )
}
