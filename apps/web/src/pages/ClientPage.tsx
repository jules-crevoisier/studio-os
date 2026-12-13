import { Check, Copy, Lock, MessageSquare } from 'lucide-react'
import { useEffect, useMemo, useState, type ReactNode } from 'react'
import { api, type Me, type Message, type RoomReview, type Client, type ProjectDetail, type ProjectForm, type ProjectSummary, type Step, type StepStatus, type Studio } from '../api'
import { Pastille } from '../components/PhaseBar'
import { navigate } from '../router'
import { Chat } from './Room'
import { BoardEditor, BoardsList } from './Boards'
import { BrandHubPage } from './BrandHubEditor'
import { TasksPage } from './Tasks'
import { ContractEditor, Contracts, InvoiceEditor, Invoices } from './Paperwork'
import { LibraryView } from './Library'
import { ArtifactsView } from './Artifacts'
import { CanvasList } from './Canvas'
import { DocumentEditor, DocumentsList } from './Documents'

export type ClientTab = 'apercu' | 'taches' | 'contrats' | 'factures' | 'documents' | 'bibliotheque' | 'artefacts' | 'canvas' | 'boards' | 'brand-hub'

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

export function ClientPage({ me, studio, client, clients, projects, tab, docId }: { me: Me; studio: Studio; client: Client; clients: Client[]; projects: ProjectSummary[]; tab: ClientTab; docId?: string }) {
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
        {([['apercu', "Vue d'ensemble"], ['taches', 'Tâches'], ['contrats', 'Contrats'], ['factures', 'Factures'], ['documents', 'Documents'], ['bibliotheque', 'Bibliothèque'], ['artefacts', 'Artefacts'], ['canvas', 'Canvas'], ['boards', 'Boards'], ['brand-hub', 'Brand Hub']] as const).map(([k, l]) => (
          <button key={k} className={tab === k ? 'on' : ''} onClick={() => navigate(`/clients/${client.id}${k === 'apercu' ? '' : '/' + k}`)}>{l}</button>
        ))}
      </div>
    </>
  )
  if (tab !== 'apercu') {
    const wide = !!docId || tab === 'brand-hub'
    return (
      <div className="page">
        <div className={wide ? '' : 'page-narrow'}>
          {!wide && head}
          {tab === 'contrats' && (docId ? <ContractEditor studio={studio} client={client} id={docId} /> : <Contracts studio={studio} client={client} project={summary} />)}
          {tab === 'taches' && <TasksPage me={me} studioId={studio.id} clients={clients} clientId={client.id} />}
          {tab === 'brand-hub' && <BrandHubPage studio={studio} client={client} />}
          {tab === 'boards' && (docId ? <BoardEditor studio={studio} id={docId} clients={clients} clientId={client.id} /> : <BoardsList studio={studio} clients={clients} clientId={client.id} />)}
          {tab === 'documents' && (docId ? <DocumentEditor studioId={studio.id} id={docId} clients={clients} /> : <DocumentsList studioId={studio.id} clientId={client.id} projectId={summary?.id} />)}
          {tab === 'bibliotheque' && <LibraryView mode="studio" studioId={studio.id} clientId={client.id} clients={clients} />}
          {tab === 'canvas' && <CanvasList mode="studio" studioId={studio.id} clientId={client.id} clients={clients} />}
          {tab === 'artefacts' && <ArtifactsView mode="studio" studioId={studio.id} clientId={client.id} clients={clients} base={`/clients/${client.id}/artefacts`} />}
          {tab === 'factures' && (docId ? <InvoiceEditor studio={studio} client={client} id={docId} /> : <Invoices studio={studio} client={client} project={summary} />)}
        </div>
      </div>
    )
  }
  return <Overview studio={studio} client={client} summary={summary} head={head} />
}

function Overview({ studio, client, summary, head }: { studio: Studio; client: Client; summary?: ProjectSummary; head: ReactNode }) {
  const [messages, setMessages] = useState<Message[]>([])
  const [reviews, setReviews] = useState<RoomReview[]>([])
  const [chatOpen, setChatOpen] = useState(true)
  useEffect(() => {
    api.clientMessages(studio.id, client.id).then(setMessages)
    const t = setInterval(() => api.clientMessages(studio.id, client.id).then(setMessages, () => {}), 15000)
    return () => clearInterval(t)
  }, [studio.id, client.id])
  useEffect(() => { if (summary) api.reviews(studio.id, summary.id).then(setReviews) }, [studio.id, summary, messages.length])
  const chat = chatOpen
    ? <Chat title={`Discussion avec ${client.name}`} messages={messages} me="member" onSend={(b) => api.sendClientMessage(studio.id, client.id, b).then(setMessages)} onClose={() => setChatOpen(false)} />
    : <button className="chat-tab" onClick={() => setChatOpen(true)} title="Discussion client"><MessageSquare size={14} />{messages.length > 0 && <span className="count">{messages.length}</span>}</button>
  return (
    <div className="with-side">
      <OverviewMain studio={studio} summary={summary} head={head} reviews={reviews} />
      {chat}
    </div>
  )
}

function OverviewMain({ studio, summary, head, reviews }: { studio: Studio; summary?: ProjectSummary; head: ReactNode; reviews: RoomReview[] }) {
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
    const rev = reviews.find((r) => r.step_key === s.key)
    const changes = rev?.decision === 'changes' && !finished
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
        {changes
          ? <span className="badge red" title={`« ${rev!.comment} » (${rev!.author_name})`}>Modifs demandées</span>
          : <span className={`badge ${t.cls}`}>{t.label}</span>}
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
