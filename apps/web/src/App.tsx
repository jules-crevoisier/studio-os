import { useCallback, useEffect, useState } from 'react'
import { api, type Client, type Me, type ProjectForm, type ProjectDetail, type ProjectSummary, type Step, type StepStatus, type Studio } from './api'

type View = { name: 'projects' } | { name: 'clients' } | { name: 'project'; id: string }

const STATUS_LABEL: Record<StepStatus, string> = {
  locked: 'En attente',
  ready: 'À faire',
  in_progress: 'En cours',
  done: 'Terminé',
  skipped: 'Sauté',
}

const KIND_LABEL: Record<string, string> = {
  form: 'Questionnaire',
  call: 'Appel',
  proposal: 'Proposition',
  contract: 'Contrat',
  invoice: 'Facture',
  onboarding: 'Onboarding',
  document: 'Document',
  moodboard: 'Moodboard',
  review: 'Review',
  approval: 'Validation',
  delivery: 'Livraison',
  task: 'Tâche',
}

export default function App() {
  const [me, setMe] = useState<Me | null | undefined>(undefined)
  const [view, setView] = useState<View>({ name: 'projects' })

  useEffect(() => {
    api.me().then(setMe, () => setMe(null))
  }, [])

  if (me === undefined) return <div className="center muted">Chargement…</div>
  if (me === null) return <Login onLoggedIn={setMe} />
  const studio = me.studio

  return (
    <div className="shell">
      <aside className="sidebar">
        <div className="brand">
          <span className="brand-mark" />
          <div>
            <strong>Studio OS</strong>
            <small>{studio.name}</small>
          </div>
        </div>
        <nav>
          <button className={view.name !== 'clients' ? 'active' : ''} onClick={() => setView({ name: 'projects' })}>Projets</button>
          <button className={view.name === 'clients' ? 'active' : ''} onClick={() => setView({ name: 'clients' })}>Clients</button>
        </nav>
        <div className="sidebar-foot">
          <small>{me.name}</small>
          <button className="link" onClick={() => api.logout().then(() => setMe(null))}>Se déconnecter</button>
        </div>
      </aside>
      <main className="content">
        {view.name === 'projects' && <Projects studio={studio} open={(id) => setView({ name: 'project', id })} />}
        {view.name === 'clients' && <Clients studio={studio} />}
        {view.name === 'project' && <Project studio={studio} id={view.id} back={() => setView({ name: 'projects' })} />}
      </main>
    </div>
  )
}

function Login({ onLoggedIn }: { onLoggedIn: (m: Me) => void }) {
  const [mode, setMode] = useState<'login' | 'signup'>('login')
  const [step, setStep] = useState<'email' | 'code'>('email')
  const [f, setF] = useState({ email: '', code: '', name: '', studio: '' })
  const [err, setErr] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  const slug = f.studio.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '')

  const run = (p: Promise<unknown>, next?: () => void) => {
    setErr(null)
    setBusy(true)
    p.then(() => next?.(), (e) => setErr(e.message)).finally(() => setBusy(false))
  }

  return (
    <div className="center">
      <form
        className="card onboarding"
        onSubmit={(e) => {
          e.preventDefault()
          if (step === 'code') return run(api.verify(f.email, f.code).then(onLoggedIn))
          if (mode === 'signup') return run(api.signup({ studio_name: f.studio, slug, name: f.name, email: f.email }), () => setStep('code'))
          run(api.requestCode(f.email), () => setStep('code'))
        }}
      >
        <span className="brand-mark big" />
        {step === 'email' ? (
          <>
            <h1>{mode === 'login' ? 'Connexion' : 'Créer votre studio'}</h1>
            {mode === 'signup' && (
              <>
                <input placeholder="Nom du studio" value={f.studio} onChange={(e) => setF({ ...f, studio: e.target.value })} />
                <input placeholder="Votre nom" value={f.name} onChange={(e) => setF({ ...f, name: e.target.value })} />
              </>
            )}
            <input autoFocus type="email" placeholder="E-mail" value={f.email} onChange={(e) => setF({ ...f, email: e.target.value })} />
            <button className="primary" disabled={busy || !f.email.includes('@') || (mode === 'signup' && (!slug || !f.name.trim()))}>Recevoir un code</button>
            <button type="button" className="link" onClick={() => setMode(mode === 'login' ? 'signup' : 'login')}>
              {mode === 'login' ? 'Pas encore de studio ? Créer un compte' : "J'ai déjà un compte"}
            </button>
          </>
        ) : (
          <>
            <h1>Vérifiez vos e-mails</h1>
            <p className="muted">Si un compte existe pour {f.email}, un code à 6 chiffres vient d'être envoyé.</p>
            <input autoFocus inputMode="numeric" maxLength={6} placeholder="123456" value={f.code} onChange={(e) => setF({ ...f, code: e.target.value.replace(/\D/g, '') })} />
            <button className="primary" disabled={busy || f.code.length !== 6}>Se connecter</button>
            <button type="button" className="link" onClick={() => setStep('email')}>Changer d'e-mail</button>
          </>
        )}
        {err && <p className="error">{err}</p>}
      </form>
    </div>
  )
}

function Projects({ studio, open }: { studio: Studio; open: (id: string) => void }) {
  const [projects, setProjects] = useState<ProjectSummary[]>([])
  const [clients, setClients] = useState<Client[]>([])
  const [form, setForm] = useState({ client_id: '', name: '' })
  const [err, setErr] = useState<string | null>(null)

  const load = useCallback(() => {
    api.projects(studio.id).then(setProjects)
    api.clients(studio.id).then(setClients)
  }, [studio.id])
  useEffect(load, [load])

  return (
    <>
      <header className="page-head">
        <h1>Projets</h1>
        <p className="muted">{projects.length} projet{projects.length > 1 ? 's' : ''} en cours</p>
      </header>
      <div className="grid">
        {projects.map((p) => {
          const pct = p.steps_total ? Math.round((p.steps_done / p.steps_total) * 100) : 0
          return (
            <button key={p.id} className="card project-card" onClick={() => open(p.id)}>
              <span className="eyebrow">{p.client_name}</span>
              <strong>{p.name}</strong>
              <span className="pill">{p.current_stage ?? 'Terminé'}</span>
              <div className="progress"><span style={{ width: `${pct}%` }} /></div>
              <small className="muted">{p.steps_done} / {p.steps_total} étapes</small>
            </button>
          )
        })}
        <form
          className="card new-card"
          onSubmit={(e) => {
            e.preventDefault()
            api
              .createProject(studio.id, { ...form, template: 'identite-de-marque' })
              .then((p) => open(p.id), (e) => setErr(e.message))
          }}
        >
          <strong>Nouveau projet</strong>
          {clients.length === 0 ? (
            <p className="muted">Ajoutez d'abord un client dans l'onglet Clients.</p>
          ) : (
            <>
              <select value={form.client_id} onChange={(e) => setForm({ ...form, client_id: e.target.value })}>
                <option value="">Client…</option>
                {clients.map((c) => <option key={c.id} value={c.id}>{c.company ? `${c.company} (${c.name})` : c.name}</option>)}
              </select>
              <input placeholder="Nom du projet" value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} />
              <small className="muted">Process : Identité de marque</small>
              {err && <p className="error">{err}</p>}
              <button className="primary" disabled={!form.client_id || !form.name.trim()}>Lancer</button>
            </>
          )}
        </form>
      </div>
    </>
  )
}

function Clients({ studio }: { studio: Studio }) {
  const [clients, setClients] = useState<Client[]>([])
  const [form, setForm] = useState({ name: '', company: '', email: '' })
  const [err, setErr] = useState<string | null>(null)
  const load = useCallback(() => { api.clients(studio.id).then(setClients) }, [studio.id])
  useEffect(load, [load])

  return (
    <>
      <header className="page-head"><h1>Clients</h1></header>
      <form
        className="card inline-form"
        onSubmit={(e) => {
          e.preventDefault()
          setErr(null)
          api.createClient(studio.id, form).then(() => { setForm({ name: '', company: '', email: '' }); load() }, (e) => setErr(e.message))
        }}
      >
        <input placeholder="Nom" value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} />
        <input placeholder="Entreprise" value={form.company} onChange={(e) => setForm({ ...form, company: e.target.value })} />
        <input placeholder="E-mail" type="email" value={form.email} onChange={(e) => setForm({ ...form, email: e.target.value })} />
        <button className="primary">Ajouter</button>
        {err && <p className="error">{err}</p>}
      </form>
      <table className="table">
        <thead><tr><th>Nom</th><th>Entreprise</th><th>E-mail</th></tr></thead>
        <tbody>
          {clients.map((c) => <tr key={c.id}><td>{c.name}</td><td>{c.company ?? '—'}</td><td>{c.email}</td></tr>)}
        </tbody>
      </table>
    </>
  )
}

function Project({ studio, id, back }: { studio: Studio; id: string; back: () => void }) {
  const [p, setP] = useState<ProjectDetail | null>(null)
  const [forms, setForms] = useState<ProjectForm[]>([])
  const [err, setErr] = useState<string | null>(null)
  useEffect(() => {
    api.project(studio.id, id).then(setP, (e) => setErr(e.message))
    api.forms(studio.id, id).then(setForms)
  }, [studio.id, id])

  const change = (step: Step, status: StepStatus) => {
    setErr(null)
    api.setStep(studio.id, id, step.key, status).then(setP, (e) => setErr(e.message))
  }

  if (!p) return <p className="muted">{err ?? 'Chargement…'}</p>
  return (
    <>
      <header className="page-head">
        <button className="link" onClick={back}>← Projets</button>
        <h1>{p.name}</h1>
        <p className="muted">{p.client.company ? `${p.client.company} · ` : ''}{p.client.name}</p>
        {err && <p className="error">{err}</p>}
      </header>
      <div className="stages">
        {p.stages.map((stage) => (
          <section key={stage} className="stage">
            <h2>{stage}</h2>
            {p.steps.filter((s) => s.stage === stage).map((s) => (
              <article key={s.key} className={`step ${s.status}`}>
                <div className="step-top">
                  <span className="eyebrow">{KIND_LABEL[s.kind] ?? s.kind}</span>
                  <span className={`badge ${s.audience}`}>{s.audience === 'client' ? 'Client' : 'Studio'}</span>
                </div>
                <strong>{s.title}</strong>
                <span className={`status ${s.status}`}>{STATUS_LABEL[s.status]}</span>
                {(() => {
                  const f = forms.find((f) => f.step_key === s.key)
                  if (!f) return null
                  const url = `${location.origin}/f/${f.token}`
                  if (f.profile)
                    return (
                      <div className="mini-profile">
                        {f.profile.keywords.slice(0, 6).map((k) => <span key={k} className="tag">{k}</span>)}
                      </div>
                    )
                  return <button className="ghost copy" onClick={() => navigator.clipboard.writeText(url)}>Copier le lien client</button>
                })()}
                <div className="actions">
                  {s.status === 'ready' && <button onClick={() => change(s, 'in_progress')}>Démarrer</button>}
                  {(s.status === 'ready' || s.status === 'in_progress') && <button className="primary" onClick={() => change(s, 'done')}>Terminer</button>}
                  {s.status === 'locked' && <button onClick={() => change(s, 'ready')}>Débloquer</button>}
                  {s.status !== 'done' && s.status !== 'skipped' && <button className="ghost" onClick={() => change(s, 'skipped')}>Sauter</button>}
                </div>
              </article>
            ))}
          </section>
        ))}
      </div>
    </>
  )
}
