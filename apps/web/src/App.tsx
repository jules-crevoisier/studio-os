import {
  Bell, Box, Eye, Calendar, ChevronDown, CircleCheck, FileText, FolderOpen, House, LayoutGrid, ListChecks,
  LogOut, MoreHorizontal, NotebookPen, Plus, Search, Shapes, SquareDashed, Timer, Wallet, Workflow,
} from 'lucide-react'
import { useCallback, useEffect, useState, type ReactNode } from 'react'
import { api, type Client, type Me, type ProjectSummary } from './api'
import { NewClientModal } from './components/NewClientModal'
import { Pastille } from './components/PhaseBar'
import { ClientPage, type ClientTab } from './pages/ClientPage'
import { SettingsPage } from './pages/Paperwork'
import { FormsPage } from './pages/FormsPage'
import { Home } from './pages/Home'
import { Login } from './pages/Login'
import { ProcessDetail, ProcessList } from './pages/ProcessPage'
import { Soon } from './pages/Soon'
import { ArtifactsPage } from './pages/Artifacts'
import { CanvasList } from './pages/Canvas'
import { FinancePage } from './pages/Finance'
import { DocumentEditor, DocumentsList } from './pages/Documents'
import { LibraryView } from './pages/Library'
import { RoomPreview } from './pages/Room'
import { BoardEditor, BoardsList } from './pages/Boards'
import { AgendaPage } from './pages/Agenda'
import { TasksPage } from './pages/Tasks'
import { navigate, usePath } from './router'

type NavDef = { path: string; label: string; icon: ReactNode }
const I = 16
const NAV: NavDef[] = [
  { path: '/', label: 'Accueil', icon: <House size={I} /> },
  { path: '/agenda', label: 'Agenda', icon: <Calendar size={I} /> },
  { path: '/taches', label: 'Tâches', icon: <ListChecks size={I} /> },
  { path: '/finance', label: 'Finance', icon: <Wallet size={I} /> },
  { path: '/formulaires', label: 'Formulaires', icon: <NotebookPen size={I} /> },
  { path: '/process', label: 'Process', icon: <Workflow size={I} /> },
]
const WORK: NavDef[] = [
  { path: '/documents', label: 'Documents', icon: <FileText size={I} /> },
  { path: '/bibliotheque', label: 'Bibliothèque', icon: <FolderOpen size={I} /> },
  { path: '/artefacts', label: 'Artefacts', icon: <Box size={I} /> },
  { path: '/boards', label: 'Boards', icon: <LayoutGrid size={I} /> },
  { path: '/canvas', label: 'Canvas', icon: <SquareDashed size={I} /> },
]

export default function App() {
  const [me, setMe] = useState<Me | null | undefined>(undefined)
  useEffect(() => { api.me().then(setMe, () => setMe(null)) }, [])
  if (me === undefined) return <div className="center muted">Chargement…</div>
  if (me === null) return <Login onLoggedIn={setMe} />
  return <Shell me={me} onLogout={() => api.logout().then(() => setMe(null))} />
}

function Shell({ me, onLogout }: { me: Me; onLogout: () => void }) {
  const path = usePath()
  const studio = me.studio
  const [clients, setClients] = useState<Client[]>([])
  const [projects, setProjects] = useState<ProjectSummary[]>([])
  const [newClient, setNewClient] = useState(false)
  const [workOpen, setWorkOpen] = useState(true)

  const reload = useCallback(() => {
    api.clients(studio.id).then(setClients)
    api.projects(studio.id).then(setProjects)
  }, [studio.id])
  useEffect(reload, [reload])

  const asClient = path.match(/^\/clients\/([0-9a-f-]{36})\/vue-client$/)
  const clientMatch = path.match(/^\/clients\/([0-9a-f-]{36})(?:\/(contrats|factures|documents|bibliotheque|artefacts|canvas|boards|brand-hub|taches)(?:\/([0-9a-f-]{36}))?)?$/)
  const processMatch = path.match(/^\/process\/([a-z0-9-]+)$/)
  const boardMatch = path.match(/^\/boards\/([0-9a-f-]{36})$/)
  const docMatch = path.match(/^\/documents\/([0-9a-f-]{36})$/)
  const financeMatch = path.match(/^\/finance(?:\/(abonnements|relances))?$/)
  const all = [...NAV, ...WORK]
  const current = clientMatch
    ? { label: clients.find((c) => c.id === clientMatch[1])?.name ?? 'Client', icon: null }
    : path === '/reglages'
      ? { label: 'Réglages', icon: <MoreHorizontal size={I} /> }
      : all.find((n) => n.path === path) ?? (processMatch ? NAV[5] : boardMatch ? WORK[3] : financeMatch ? NAV[3] : docMatch ? WORK[0] : NAV[0])
  const firstName = me.name.split(' ')[0]

  // Bien démarrer : étapes réellement vérifiables aujourd'hui.
  const started = [true, clients.length > 0, projects.some((p) => p.phases.some((ph) => ph.done > 0))]

  let page: ReactNode
  const activeClient = clientMatch ? clients.find((c) => c.id === clientMatch[1]) : undefined
  if (clientMatch) page = activeClient ? <ClientPage key={clientMatch[1]} me={me} studio={studio} client={activeClient} clients={clients} projects={projects} tab={(clientMatch[2] as ClientTab) ?? 'apercu'} docId={clientMatch[3]} /> : <div className="page muted">Chargement…</div>
  else if (path === '/reglages') page = <SettingsPage studio={studio} />
  else if (path === '/agenda') page = <div className="page wide"><AgendaPage studioId={studio.id} clients={clients} projects={projects} /></div>
  else if (path === '/taches') page = <div className="page"><div className="page-narrow"><TasksPage me={me} studioId={studio.id} clients={clients} openTask={new URLSearchParams(location.search).get('t') ?? undefined} /></div></div>
  else if (docMatch) page = <div className="page"><DocumentEditor studioId={studio.id} id={docMatch[1]} clients={clients} /></div>
  else if (path === '/documents') page = <div className="page"><div className="page-narrow"><DocumentsList studioId={studio.id} /></div></div>
  else if (path === '/canvas') page = <div className="page wide"><div className="page-narrow" style={{ maxWidth: 'none' }}><CanvasList mode="studio" studioId={studio.id} clients={clients} /></div></div>
  else if (path === '/artefacts') page = <div className="page"><div className="page-narrow" style={{ maxWidth: 1100 }}><ArtifactsPage studioId={studio.id} clients={clients} /></div></div>
  else if (path === '/bibliotheque') page = <div className="page"><div className="page-narrow"><LibraryView mode="studio" studioId={studio.id} clients={clients} /></div></div>
  else if (financeMatch) page = <div className="page"><div className="page-narrow"><FinancePage studioId={studio.id} clients={clients} tab={(financeMatch[1] as 'abonnements' | 'relances') ?? 'clients'} /></div></div>
  else if (boardMatch) page = <div className="page"><BoardEditor studio={studio} id={boardMatch[1]} clients={clients} /></div>
  else if (path === '/boards') page = <div className="page"><div className="page-narrow"><BoardsList studio={studio} clients={clients} /></div></div>
  else if (processMatch) page = <ProcessDetail studio={studio} id={processMatch[1]} />
  else if (path === '/process') page = <ProcessList studio={studio} />
  else if (path === '/formulaires') page = <FormsPage />
  else if (path === '/' || !current) page = <Home firstName={firstName} projects={projects} onNewClient={() => setNewClient(true)} />
  else {
    const def = all.find((n) => n.path === path)
    page = def ? <Soon id={path.slice(1)} icon={def.icon} label={def.label} /> : <Home firstName={firstName} projects={projects} onNewClient={() => setNewClient(true)} />
  }

  if (asClient) return <RoomPreview studioId={studio.id} clientId={asClient[1]} onExit={() => navigate(`/clients/${asClient[1]}`)} />

  return (
    <div className="app">
      <nav className="rail">
        <button className={`rail-btn ${!clientMatch ? 'on' : ''}`} onClick={() => navigate('/')} title="Studio"><House size={15} /></button>
        <button className="rail-btn" onClick={() => setNewClient(true)} title="Nouveau client"><Plus size={15} /></button>
        {clients.map((c) => (
          <button key={c.id} className={`rail-btn client ${clientMatch?.[1] === c.id ? 'on' : ''}`} onClick={() => navigate(`/clients/${c.id}`)} title={c.name} style={{ background: clientMatch?.[1] === c.id ? undefined : 'transparent' }}>
            <Pastille name={c.name} color={c.color} size={24} />
          </button>
        ))}
        <div className="spacer" />
        <button className="rail-btn" title="Suivi du temps (bientôt)" disabled><Timer size={15} /></button>
        <button className="rail-btn" title="Bloc-notes (bientôt)" disabled><Shapes size={15} /></button>
        <button className="avatar" title={`${me.name} · se déconnecter`} onClick={onLogout}>{firstName.charAt(0).toUpperCase()}</button>
      </nav>

      <aside className="sidebar">
        <div className="studio-head">
          <span className="mark">{studio.name.charAt(0).toUpperCase()}</span>
          <strong>{studio.name}</strong>
          <button className="icon-btn" title="Activité (bientôt)"><Bell size={14} /></button>
          <button className="icon-btn" title="Recherche (bientôt)"><Search size={14} /></button>
        </div>
        {NAV.map((n) => (
          <button key={n.path} className={`nav-item ${!clientMatch && (path === n.path || (n.path === '/process' && processMatch)) ? 'on' : ''}`} onClick={() => navigate(n.path)}>
            {n.icon}{n.label}
          </button>
        ))}
        <button className="nav-item" onClick={() => setWorkOpen(!workOpen)}>
          <Shapes size={I} />Travail<ChevronDown size={14} className={`chev ${workOpen ? 'open' : ''}`} />
        </button>
        {workOpen && (
          <div className="nav-sub">
            {WORK.map((n) => (
              <button key={n.path} className={`nav-item ${path === n.path || (n.path === '/boards' && boardMatch) ? 'on' : ''}`} onClick={() => navigate(n.path)}>{n.icon}{n.label}</button>
            ))}
          </div>
        )}
        <button className={`nav-item ${path === '/reglages' ? 'on' : ''}`} onClick={() => navigate('/reglages')}><MoreHorizontal size={I} />Réglages</button>
        <div className="grow" />
        <button className="nav-item" onClick={onLogout}><LogOut size={I} />Se déconnecter</button>
        <button className="getting-started" title="Créer un client, lancer son projet">
          <span className={`ring ${started.every(Boolean) ? 'done' : ''}`}>{started.every(Boolean) && <CircleCheck size={10} />}</span>
          Bien démarrer
          <span>{started.filter(Boolean).length} sur {started.length}</span>
        </button>
      </aside>

      <main className="main">
        <header className="titlebar">
          <div className="title">
            {clientMatch ? (() => { const c = clients.find((x) => x.id === clientMatch[1]); return c ? <Pastille name={c.name} color={c.color} size={18} /> : null })() : current?.icon}
            {current?.label}
          </div>
          <div className="actions">
            {clientMatch && <button className="btn sm" onClick={() => navigate(`/clients/${clientMatch[1]}/vue-client`)} title="Voir l'espace tel que le client le voit"><Eye size={13} />Voir comme le client</button>}
            {(path === '/' || clientMatch) && <button className="btn primary sm" onClick={() => setNewClient(true)}><Plus size={13} />Nouveau client</button>}
          </div>
        </header>
        {page}
      </main>

      {newClient && (
        <NewClientModal
          studio={studio}
          onClose={() => setNewClient(false)}
          onCreated={(id) => { setNewClient(false); reload(); navigate(`/clients/${id}`) }}
        />
      )}
    </div>
  )
}
