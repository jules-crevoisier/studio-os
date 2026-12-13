import {
  ArrowUpRight, Box, Check, Download, Eye, FileSignature, FileText, FolderOpen, LayoutGrid, Lock, LogOut, MessageSquare,
  NotebookPen, Receipt, Send, Sparkles, SquareDashed, SquareKanban, X,
} from 'lucide-react'
import { useCallback, useEffect, useRef, useState, type ReactNode } from 'react'
import { api, type Board, type BrandHub, type Me, type Message, type Room, type RoomProject, type RoomStep } from '../api'
import { BoardView } from '../components/BoardView'
import { BrandHubView } from '../components/BrandHubView'
import { euros } from '../components/Docs'
import { Pastille } from '../components/PhaseBar'
import { RoomDocuments } from './Documents'
import { LibraryView } from './Library'
import { ArtifactsView } from './Artifacts'
import { CanvasList } from './Canvas'

type Tab = 'apercu' | 'contrats' | 'factures' | 'formulaires' | 'documents' | 'bibliotheque' | 'artefacts' | 'canvas' | 'boards' | 'brand-hub'
const I = 16

const KIND: Record<string, string> = {
  form: 'Questionnaire', call: 'Appel', proposal: 'Proposition', contract: 'Contrat', invoice: 'Facture',
  onboarding: 'Onboarding', document: 'Document', moodboard: 'Moodboard', review: 'Retours de design',
  approval: 'Validation', delivery: 'Livraison', task: 'Tâche',
}
const PHASE_STATE = { done: 'Terminée', current: 'En cours', upcoming: 'Bientôt' } as const
const time = (d: string) => new Date(d).toLocaleString('fr-FR', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' })

/** Libellé « à qui le tour » vu par le client. */
function clientTurn(s: RoomStep): { label: string; cls: string } {
  if (s.status === 'done') return { label: 'Terminé', cls: 'green' }
  if (s.status === 'locked') return { label: 'Plus tard', cls: '' }
  if (s.last_review?.decision === 'changes' && s.status === 'in_progress') return { label: 'Modifications en cours', cls: 'amber' }
  if (s.audience === 'studio') return { label: 'Le studio y travaille', cls: '' }
  if (s.action?.type === 'waiting') return { label: 'En préparation', cls: '' }
  return { label: 'À vous', cls: 'blue' }
}

// ---------------------------------------------------------------------------
// Entrée côté client : /r/<studio>
// ---------------------------------------------------------------------------

export function RoomApp({ slug }: { slug: string }) {
  const [me, setMe] = useState<Me | null | undefined>(undefined)
  useEffect(() => { api.me().then(setMe, () => setMe(null)) }, [])
  if (me === undefined) return <div className="center muted">Chargement…</div>
  if (!me || me.kind !== 'client' || me.studio.slug !== slug) return <RoomLogin slug={slug} onLoggedIn={setMe} />
  return <ClientRoom onLogout={() => api.logout().then(() => setMe(null))} />
}

function RoomLogin({ slug, onLoggedIn }: { slug: string; onLoggedIn: (m: Me) => void }) {
  const [studio, setStudio] = useState<{ name: string } | null | undefined>(undefined)
  const [step, setStep] = useState<'email' | 'code'>('email')
  const [email, setEmail] = useState('')
  const [code, setCode] = useState('')
  const [err, setErr] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  useEffect(() => { api.publicStudio(slug).then(setStudio, () => setStudio(null)) }, [slug])
  if (studio === undefined) return <div className="center muted">Chargement…</div>
  if (studio === null) return <div className="center"><p className="muted">Cet espace n'existe pas.</p></div>

  const run = (p: Promise<unknown>, next?: () => void) => {
    setErr(null)
    setBusy(true)
    p.then(() => next?.(), (e) => setErr(e.message)).finally(() => setBusy(false))
  }
  return (
    <div className="center">
      <form
        className="auth"
        onSubmit={(e) => {
          e.preventDefault()
          if (step === 'email') run(api.clientRequestCode(email, slug), () => setStep('code'))
          else run(api.clientVerify(email, code, slug).then(onLoggedIn))
        }}
      >
        <div className="mark-lg">{studio.name.charAt(0).toUpperCase()}</div>
        {step === 'email' ? (
          <>
            <h1>Votre espace {studio.name}</h1>
            <p className="muted small">Saisissez l'adresse e-mail que le studio connaît. Pas de mot de passe : on vous envoie un code.</p>
            <input className="input" autoFocus type="email" placeholder="vous@entreprise.fr" value={email} onChange={(e) => setEmail(e.target.value)} />
            <button className="btn primary block" disabled={busy || !email.includes('@')}>Recevoir un code</button>
          </>
        ) : (
          <>
            <h1>Saisissez votre code</h1>
            <p className="muted small">Si {email} est connue de {studio.name}, un code à 6 chiffres vient de partir. Il reste valable 10 minutes.</p>
            <input className="input" autoFocus inputMode="numeric" maxLength={6} placeholder="000000" value={code} onChange={(e) => setCode(e.target.value.replace(/\D/g, ''))} />
            <button className="btn primary block" disabled={busy || code.length !== 6}>Entrer dans mon espace</button>
            <button type="button" className="link" onClick={() => { setStep('email'); setCode('') }}>Changer d'e-mail</button>
          </>
        )}
        {err && <p className="error">{err}</p>}
      </form>
    </div>
  )
}

function ClientRoom({ onLogout }: { onLogout: () => void }) {
  const [room, setRoom] = useState<Room | null>(null)
  const [messages, setMessages] = useState<Message[]>([])
  const [err, setErr] = useState<string | null>(null)
  useEffect(() => {
    api.room().then(setRoom, (e) => setErr(e.message))
    api.roomMessages().then(setMessages)
    const t = setInterval(() => api.roomMessages().then(setMessages, () => {}), 15000)
    return () => clearInterval(t)
  }, [])
  if (!room) return <div className="center"><p className={err ? 'error' : 'muted'}>{err ?? 'Chargement…'}</p></div>
  return (
    <RoomView
      room={room}
      messages={messages}
      onSend={(body) => api.sendRoomMessage(body).then(setMessages)}
      onReview={(p, k, d, c) => api.review(p, k, d, c).then((r) => { setRoom(r); api.roomMessages().then(setMessages) })}
      onDismissWelcome={() => { api.dismissWelcome(); setRoom({ ...room, welcome: { ...room.welcome, show: false } }) }}
      loadBoard={api.roomBoard}
      loadHub={api.roomBrandHub}
      onBoardChanged={() => { api.room().then(setRoom); api.roomMessages().then(setMessages) }}
      onLogout={onLogout}
    />
  )
}

// ---------------------------------------------------------------------------
// Côté studio : « Voir comme le client »
// ---------------------------------------------------------------------------

export function RoomPreview({ studioId, clientId, onExit }: { studioId: string; clientId: string; onExit: () => void }) {
  const [room, setRoom] = useState<Room | null>(null)
  const [messages, setMessages] = useState<Message[]>([])
  useEffect(() => {
    api.previewRoom(studioId, clientId).then(setRoom)
    api.clientMessages(studioId, clientId).then(setMessages)
  }, [studioId, clientId])
  if (!room) return <div className="center muted">Chargement…</div>
  return (
    <div className="as-client">
      <div className="as-client-pill"><Eye size={13} />Vue client<button onClick={onExit} title="Quitter la vue client"><X size={12} /></button></div>
      <RoomView room={room} messages={messages} preview loadBoard={(id) => api.board(studioId, id)} loadHub={() => api.brandHub(studioId, clientId)} />
    </div>
  )
}

// ---------------------------------------------------------------------------
// Mise en page commune
// ---------------------------------------------------------------------------

type ViewProps = {
  room: Room
  messages: Message[]
  preview?: boolean
  onSend?: (body: string) => Promise<unknown>
  onReview?: (project: string, key: string, decision: 'approved' | 'changes', comment: string) => Promise<unknown>
  onDismissWelcome?: () => void
  onLogout?: () => void
  loadBoard: (id: string) => Promise<Board>
  loadHub: () => Promise<BrandHub>
  onBoardChanged?: () => void
}

function RoomView({ room, messages, preview, onSend, onReview, onDismissWelcome, onLogout, loadBoard, loadHub, onBoardChanged }: ViewProps) {
  const [tab, setTab] = useState<Tab>('apercu')
  const [chatOpen, setChatOpen] = useState(true)
  const [projectId, setProjectId] = useState(room.projects[0]?.id)
  const [boardId, setBoardId] = useState<string | null>(null)
  const openBoard = (id: string) => { setTab('boards'); setBoardId(id) }
  const project = room.projects.find((p) => p.id === projectId)
  const forms = room.projects.flatMap((p) => p.steps.filter((s) => s.kind === 'form' && s.status !== 'locked'))
  const nav: { id: Tab; label: string; icon: ReactNode; count?: number }[] = [
    { id: 'apercu', label: "Vue d'ensemble", icon: <SquareKanban size={I} /> },
    { id: 'contrats', label: 'Contrats', icon: <FileSignature size={I} />, count: room.contracts.filter((c) => c.status === 'sent').length },
    { id: 'factures', label: 'Factures', icon: <Receipt size={I} />, count: room.invoices.filter((i) => i.status === 'sent').length },
    { id: 'formulaires', label: 'Formulaires', icon: <NotebookPen size={I} />, count: forms.filter((f) => f.status !== 'done').length },
    { id: 'documents', label: 'Documents', icon: <FileText size={I} /> },
    { id: 'bibliotheque', label: 'Bibliothèque', icon: <FolderOpen size={I} /> },
    { id: 'artefacts', label: 'Artefacts', icon: <Box size={I} /> },
    { id: 'canvas', label: 'Canvas', icon: <SquareDashed size={I} /> },
    ...(room.brand_hub ? [{ id: 'brand-hub' as Tab, label: 'Brand Hub', icon: <Sparkles size={I} />, count: 0 }] : []),
    ...(room.boards.length ? [{ id: 'boards' as Tab, label: 'Boards', icon: <LayoutGrid size={I} />, count: room.boards.filter((b) => !b.chosen_direction).length }] : []),
  ]
  const later = [
    ...(room.boards.length ? [] : [{ label: 'Boards', icon: <LayoutGrid size={I} /> }]),
    ...(room.brand_hub ? [] : [{ label: 'Brand Hub', icon: <Sparkles size={I} /> }]),
  ]
  const current = nav.find((n) => n.id === tab)!

  return (
    <div className={`app room ${chatOpen ? 'with-chat' : ''}`}>
      <nav className="rail">
        <span className="rail-btn on" title={room.studio.name}>{room.studio.name.charAt(0).toUpperCase()}</span>
        <div className="spacer" />
        {onLogout && <button className="rail-btn" onClick={onLogout} title="Se déconnecter"><LogOut size={15} /></button>}
      </nav>
      <aside className="sidebar">
        <div className="studio-head">
          <Pastille name={room.client.name} color={room.client.color} size={20} />
          <strong>{room.client.name}</strong>
        </div>
        {room.projects.length > 1 && (
          <select className="select" style={{ marginBottom: 6 }} value={projectId} onChange={(e) => setProjectId(e.target.value)}>
            {room.projects.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
          </select>
        )}
        {nav.map((n) => (
          <button key={n.id} className={`nav-item ${tab === n.id ? 'on' : ''}`} onClick={() => { setTab(n.id); setBoardId(null) }}>
            {n.icon}{n.label}{!!n.count && <span className="count">{n.count}</span>}
          </button>
        ))}
        {later.map((n) => (
          <button key={n.label} className="nav-item" disabled title="Rien n'a encore été partagé ici">{n.icon}{n.label}</button>
        ))}
        <div className="grow" />
        <div className="room-by faint small">Espace de {room.studio.name}</div>
      </aside>
      <main className="main">
        <header className="titlebar">
          <div className="title">{current.icon}{current.label}</div>
          <div className="actions">
            <button className={`btn sm ${chatOpen ? '' : 'ghost'}`} onClick={() => setChatOpen(!chatOpen)}><MessageSquare size={13} />Discussion</button>
          </div>
        </header>
        {tab === 'brand-hub' ? <RoomHub load={loadHub} /> : <div className="page">
          <div className="page-narrow">
            {tab === 'apercu' && (project
              ? <RoomOverview key={project.id} events={room.events} project={project} preview={preview} onReview={onReview} onOpenBoard={openBoard} />
              : <p className="muted">Aucun projet pour le moment.</p>)}
            {tab === 'documents' && (preview ? <p className="muted small">En vue client, les documents s’affichent dans l’onglet Documents de la fiche client.</p> : <RoomDocuments />)}
            {tab === 'canvas' && (preview ? <p className="muted small">En vue client, les canvas partagés s’affichent dans l’onglet Canvas de la fiche client.</p> : <CanvasList mode="room" />)}
            {tab === 'artefacts' && (preview ? <p className="muted small">En vue client, les artefacts partagés s’affichent dans l’onglet Artefacts de la fiche client.</p> : <ArtifactsView mode="room" />)}
            {tab === 'bibliotheque' && (preview ? <p className="muted small">En vue client, les fichiers partagés s’affichent dans l’onglet Bibliothèque de la fiche client.</p> : <LibraryView mode="room" />)}
            {tab === 'boards' && (boardId
              ? <RoomBoard key={boardId} id={boardId} load={loadBoard} preview={preview} onBack={() => setBoardId(null)} onChanged={onBoardChanged} />
              : <div className="board-grid">
                  {room.boards.map((b) => (
                    <button key={b.id} className="card board-card" onClick={() => setBoardId(b.id)}>
                      <div className="covers">{[0, 1, 2, 3].map((i) => (b.covers[i] ? <img key={i} src={b.covers[i]} alt="" loading="lazy" /> : <span key={i} />))}</div>
                      <div className="board-card-meta"><strong>{b.title}</strong><span className={`badge ${b.chosen_direction ? 'green' : 'blue'}`}>{b.chosen_direction ? 'Direction choisie' : 'À vous'}</span></div>
                      <small className="faint">{b.images} images</small>
                    </button>
                  ))}
                </div>)}
            {tab === 'contrats' && <Docs
              empty="Aucun contrat partagé pour le moment."
              rows={room.contracts.map((c) => ({
                key: c.id, href: `/c/${c.token}`, pdf: c.status !== 'void' ? `/api/public/contracts/${c.token}/pdf` : undefined, title: `${c.title}${c.version > 1 ? ` · v${c.version}` : ''}`,
                sub: c.client_signed_at ? `Signé le ${new Date(c.client_signed_at).toLocaleDateString('fr-FR')}` : '',
                badge: c.status === 'sent' ? ['À signer', 'blue'] : c.status === 'signed' ? ['Signé', 'green'] : ['Remplacé', ''],
              }))}
            />}
            {tab === 'factures' && <Docs
              empty="Aucune facture pour le moment."
              rows={room.invoices.map((i) => {
                const late = i.status === 'sent' && new Date(i.due_date) < new Date(new Date().toDateString())
                return {
                  key: i.id, href: `/i/${i.token}`, pdf: `/api/public/invoices/${i.token}/pdf`, title: `Facture ${i.number ?? ''}`,
                  sub: `${euros(i.total)}${i.status === 'sent' && i.paid > 0 ? ` · reste ${euros(i.total - i.paid)}` : ''} · échéance le ${new Date(i.due_date).toLocaleDateString('fr-FR')}`,
                  badge: i.status === 'paid' ? ['Payée', 'green'] : late ? ['En retard', 'red'] : i.status === 'sent' && i.paid > 0 ? ['Partiellement payée', 'amber'] : i.status === 'sent' ? ['À régler', 'blue'] : ['Annulée', ''],
                }
              })}
            />}
            {tab === 'formulaires' && <Docs
              empty="Aucun questionnaire ouvert pour le moment."
              rows={forms.map((f) => ({
                key: f.key, href: f.action?.type === 'form' ? `/f/${f.action.token}` : undefined, title: f.title, sub: KIND.form,
                badge: f.status === 'done' ? ['Envoyé', 'green'] : ['À remplir', 'blue'],
              }))}
            />}
          </div>
        </div>}
      </main>
      {chatOpen && <Chat title={`Écrire à ${room.studio.name}`} messages={messages} me="client" onSend={onSend} onClose={() => setChatOpen(false)} />}
      {room.welcome.show && !preview && (
        <div className="overlay">
          <div className="modal welcome">
            <div className="welcome-art"><span className="mark-lg">{room.studio.name.charAt(0).toUpperCase()}</span></div>
            <h2>{room.welcome.title}</h2>
            <p className="muted">{room.welcome.body}</p>
            <button className="btn primary block" onClick={onDismissWelcome}>Découvrir mon espace</button>
          </div>
        </div>
      )}
    </div>
  )
}

function RoomHub({ load }: { load: () => Promise<BrandHub> }) {
  const [hub, setHub] = useState<BrandHub | null>(null)
  const [err, setErr] = useState<string | null>(null)
  useEffect(() => { load().then(setHub, (e) => setErr(e.message)) }, [load])
  if (!hub) return <div className="page"><p className={err ? 'error' : 'muted'}>{err ?? 'Chargement…'}</p></div>
  return <div className="room-hub"><BrandHubView hub={hub} /></div>
}

function RoomBoard({ id, load, preview, onBack, onChanged }: { id: string; load: (id: string) => Promise<Board>; preview?: boolean; onBack: () => void; onChanged?: () => void }) {
  const [b, setB] = useState<Board | null>(null)
  const [err, setErr] = useState<string | null>(null)
  useEffect(() => { load(id).then(setB, (e) => setErr(e.message)) }, [id, load])
  if (!b) return <p className={err ? 'error' : 'muted'}>{err ?? 'Chargement…'}</p>
  return (
    <>
      <div className="board-head">
        <button className="link" onClick={onBack}>← Tous les boards</button>
      </div>
      <div className="room-head">
        <h1>{b.title}</h1>
        <p className="muted small">{b.chosen_direction ? 'Merci ! Le studio repart de la direction que vous avez choisie.' : "Dites-nous ce qui vous parle image par image, puis choisissez la direction qui vous ressemble le plus."}</p>
      </div>
      {err && <p className="error">{err}</p>}
      <BoardView
        board={b}
        readOnly={preview}
        client={preview ? undefined : {
          onVote: (item, vote) => api.vote(b.id, item, vote).then(setB, (e) => setErr(e.message)),
          onChoose: (d, c) => api.chooseDirection(b.id, d, c).then((x) => { setB(x); onChanged?.() }),
        }}
      />
    </>
  )
}

function Docs({ rows, empty }: { rows: { key: string; href?: string; pdf?: string; title: string; sub: string; badge: string[] }[]; empty: string }) {
  if (!rows.length) return <div className="empty"><h2>Rien de partagé pour l'instant</h2><p>{empty}</p></div>
  return (
    <div className="card list-rows">
      {rows.map((r) => (
        <a key={r.key} className="list-row" href={r.href} target="_blank" rel="noreferrer">
          <span style={{ flex: 1 }}>{r.title}{r.sub && <small className="faint" style={{ marginLeft: 8 }}>{r.sub}</small>}</span>
          <span className={`badge ${r.badge[1]}`}>{r.badge[0]}</span>
          {r.pdf && (
            <span role="link" tabIndex={0} title="Télécharger le PDF" className="icon-btn" onClick={(e) => { e.preventDefault(); e.stopPropagation(); window.location.href = r.pdf! }}>
              <Download size={14} />
            </span>
          )}
          {r.href && <ArrowUpRight size={14} className="faint" />}
        </a>
      ))}
    </div>
  )
}

function RoomOverview({ events, project, preview, onReview, onOpenBoard }: { events: Room['events']; project: RoomProject; preview?: boolean; onReview?: ViewProps['onReview']; onOpenBoard: (id: string) => void }) {
  const [phase, setPhase] = useState(project.phases.find((p) => p.state === 'current')?.name ?? project.phases[0]?.name)
  const [open, setOpen] = useState<string | null>(null)
  const steps = project.steps.filter((s) => s.stage === phase)
  const todo = project.steps.filter((s) => s.audience === 'client' && s.action && s.action.type !== 'waiting')
  return (
    <>
      <div className="room-head">
        <h1>{project.name}</h1>
        <p className="muted small">
          {project.end_date ? `Livraison prévue le ${new Date(project.end_date).toLocaleDateString('fr-FR', { day: 'numeric', month: 'long' })}` : 'Pas encore de date de livraison'}
        </p>
      </div>

      {events.length > 0 && (
        <div className="card todo-card" style={{ borderColor: 'var(--line)' }}>
          <strong>Prochain rendez-vous</strong>
          <span className="small">
            {events[0].title} · {new Date(events[0].starts_at).toLocaleString('fr-FR', events[0].all_day ? { weekday: 'long', day: 'numeric', month: 'long' } : { weekday: 'long', day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit' })}
          </span>
          {events[0].location?.startsWith('http') && <a className="btn sm" href={events[0].location} target="_blank" rel="noreferrer">Rejoindre<ArrowUpRight size={12} /></a>}
          {events.length > 1 && <span className="faint small">et {events.length - 1} autre{events.length > 2 ? 's' : ''}</span>}
        </div>
      )}

      {todo.length > 0 && (
        <div className="card todo-card">
          <strong>{todo.length === 1 ? 'Une étape vous attend' : `${todo.length} étapes vous attendent`}</strong>
          <div className="tags">{todo.map((s) => <button key={s.key} className="badge blue" onClick={() => { setPhase(s.stage); setOpen(s.key) }}>{s.title}</button>)}</div>
        </div>
      )}

      <div className="room-grid">
        <div className="phase-list">
          {project.phases.map((p, i) => (
            <div key={p.name}>
              {i > 0 && <div className="phase-gap" />}
              <button className={`phase-card ${phase === p.name ? 'on' : ''}`} onClick={() => setPhase(p.name)}>
                <span className={`num ${p.state === 'done' ? 'done' : p.state === 'current' ? '' : 'idle'}`}>{p.state === 'done' ? <Check size={11} strokeWidth={3} /> : i + 1}</span>
                <span><strong>{p.name}</strong><small>{PHASE_STATE[p.state]}</small></span>
              </button>
            </div>
          ))}
        </div>
        <div className="card panel">
          <div className="panel-title">{phase}</div>
          {steps.length ? steps.map((s) => (
            <StepRow key={s.key} projectId={project.id} s={s} open={open === s.key} onToggle={() => setOpen(open === s.key ? null : s.key)} preview={preview} onReview={onReview} onOpenBoard={onOpenBoard} />
          )) : <div className="item faint">Rien à afficher dans cette phase</div>}
        </div>
      </div>
    </>
  )
}

function StepRow({ projectId, s, open, onToggle, preview, onReview, onOpenBoard }: {
  projectId: string; s: RoomStep; open: boolean; onToggle: () => void; preview?: boolean; onReview?: ViewProps['onReview']; onOpenBoard: (id: string) => void
}) {
  const [comment, setComment] = useState('')
  const [err, setErr] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  const t = clientTurn(s)
  const a = s.action
  const link = a && (a.type === 'form' ? `/f/${a.token}` : a.type === 'contract' ? `/c/${a.token}` : a.type === 'invoice' ? `/i/${a.token}` : null)
  const linkLabel = a?.type === 'form' ? 'Remplir' : a?.type === 'contract' ? 'Lire et signer' : 'Voir et régler'
  const send = (d: 'approved' | 'changes') => {
    if (!onReview) return
    setErr(null)
    setBusy(true)
    onReview(projectId, s.key, d, comment).then(() => setComment(''), (e) => setErr(e.message)).finally(() => setBusy(false))
  }
  return (
    <div className={`item room-step ${s.status} ${open ? 'open' : ''}`}>
      <div className="room-step-line" onClick={a?.type === 'review' ? onToggle : undefined} style={{ cursor: a?.type === 'review' ? 'pointer' : undefined }}>
        <span className={`check ${s.status === 'done' ? 'on' : ''}`} aria-hidden>
          {s.status === 'done' ? <Check size={11} strokeWidth={3} /> : s.status === 'locked' ? <Lock size={8} /> : null}
        </span>
        <div className="t"><span>{s.title}</span><small>{KIND[s.kind] ?? s.kind}{s.finished_at ? ` · ${new Date(s.finished_at).toLocaleDateString('fr-FR')}` : ''}</small></div>
        {link && <a className="btn sm" href={link} target="_blank" rel="noreferrer" onClick={(e) => e.stopPropagation()}>{linkLabel}<ArrowUpRight size={12} /></a>}
        {a?.type === 'board' && <button className="btn sm" onClick={() => onOpenBoard(a.id)}>Choisir une direction</button>}
        {a?.type === 'review' && <button className="btn sm">{s.kind === 'onboarding' ? 'Répondre' : 'Donner mon avis'}</button>}
        <span className={`badge ${t.cls}`}>{t.label}</span>
      </div>
      {s.last_review?.decision === 'changes' && s.status !== 'done' && (
        <p className="review-note">« {s.last_review.comment} » <span className="faint">· {s.last_review.author_name}, {time(s.last_review.created_at)}</span></p>
      )}
      {open && a?.type === 'review' && (
        <div className="review-box">
          <textarea className="textarea" rows={3} placeholder={s.kind === 'onboarding' ? 'Un mot pour le studio (facultatif)' : 'Ce qui vous plaît, ce que vous changeriez…'} value={comment} onChange={(e) => setComment(e.target.value)} disabled={preview} />
          <div className="row-end">
            {err && <span className="error">{err}</span>}
            {s.kind !== 'onboarding' && <button className="btn sm" disabled={preview || busy || !comment.trim()} onClick={() => send('changes')}>Demander des modifications</button>}
            <button className="btn sm primary" disabled={preview || busy} onClick={() => send('approved')}><Check size={12} />{s.kind === 'onboarding' ? "C'est fait" : 'Valider'}</button>
          </div>
          {preview && <p className="faint small">Vue client : les boutons sont désactivés.</p>}
        </div>
      )}
    </div>
  )
}

// ---------------------------------------------------------------------------
// Discussion (partagée studio et client)
// ---------------------------------------------------------------------------

export function Chat({ title, messages, me, onSend, onClose }: {
  title: string; messages: Message[]; me: 'member' | 'client'; onSend?: (body: string) => Promise<unknown>; onClose?: () => void
}) {
  const [body, setBody] = useState('')
  const [busy, setBusy] = useState(false)
  const end = useRef<HTMLDivElement>(null)
  useEffect(() => { end.current?.scrollIntoView({ block: 'end' }) }, [messages.length])
  const send = useCallback(() => {
    if (!onSend || !body.trim()) return
    setBusy(true)
    onSend(body).then(() => setBody('')).finally(() => setBusy(false))
  }, [body, onSend])
  return (
    <aside className="chat">
      <header><MessageSquare size={14} /><strong>{title}</strong>{onClose && <button className="icon-btn" onClick={onClose}><X size={14} /></button>}</header>
      <div className="chat-body">
        {messages.length === 0 && <p className="faint small chat-empty">Aucun message pour l'instant. Posez vos questions ici, tout reste au même endroit.</p>}
        {messages.map((m) => (
          <div key={m.id} className={`msg ${m.author_kind === me ? 'mine' : ''}`}>
            <small>{m.author_name} · {time(m.created_at)}</small>
            <p>{m.body}</p>
          </div>
        ))}
        <div ref={end} />
      </div>
      <form className="chat-input" onSubmit={(e) => { e.preventDefault(); send() }}>
        <textarea
          className="textarea" rows={2} placeholder={onSend ? 'Votre message' : 'Désactivé en vue client'} value={body} disabled={!onSend}
          onChange={(e) => setBody(e.target.value)}
          onKeyDown={(e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); send() } }}
        />
        <button className="btn sm primary" disabled={!onSend || busy || !body.trim()}><Send size={12} /></button>
      </form>
    </aside>
  )
}
