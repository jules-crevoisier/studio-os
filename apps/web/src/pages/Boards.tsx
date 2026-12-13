import { ArrowLeft, LayoutGrid, Plus, Send, Sparkles, Trash2 } from 'lucide-react'
import { useEffect, useState } from 'react'
import { api, type Board, type BoardSummary, type Client, type Direction, type Studio } from '../api'
import { BoardView } from '../components/BoardView'
import { EmptyState, Mock } from '../components/EmptyState'
import { Pastille } from '../components/PhaseBar'
import { navigate } from '../router'

const base = (clientId?: string) => (clientId ? `/clients/${clientId}/boards` : '/boards')

/** Liste des boards du studio, ou d'un client si `clientId` est donné. */
export function BoardsList({ studio, clients, clientId }: { studio: Studio; clients: Client[]; clientId?: string }) {
  const [boards, setBoards] = useState<BoardSummary[] | null>(null)
  const [target, setTarget] = useState(clientId ?? '')
  const [busy, setBusy] = useState<'gen' | 'new' | null>(null)
  const [err, setErr] = useState<string | null>(null)
  useEffect(() => { api.boards(studio.id, clientId).then(setBoards) }, [studio.id, clientId])

  const open = (b: Board) => navigate(`${base(clientId ?? b.client_id ?? undefined)}/${b.id}`)
  const generate = () => {
    if (!target) return setErr('Choisissez le client dont le quiz servira de base.')
    setErr(null)
    setBusy('gen')
    api.generateBoard(studio.id, target).then(open, (e) => setErr(e.message)).finally(() => setBusy(null))
  }
  const blank = () => {
    setBusy('new')
    api.createBoard(studio.id, { client_id: target || undefined }).then(open, (e) => setErr(e.message)).finally(() => setBusy(null))
  }

  const toolbar = (
    <div className="board-toolbar">
      {!clientId && (
        <select className="select" value={target} onChange={(e) => setTarget(e.target.value)} style={{ width: 200 }}>
          <option value="">Choisir un client…</option>
          {clients.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
        </select>
      )}
      <button className="btn primary sm" disabled={busy !== null} onClick={generate}>
        <Sparkles size={13} />{busy === 'gen' ? 'Génération… (quelques secondes)' : 'Générer depuis le quiz'}
      </button>
      <button className="btn sm" disabled={busy !== null} onClick={blank}><Plus size={13} />Board vide</button>
      {err && <span className="error">{err}</span>}
    </div>
  )

  if (!boards) return <p className="muted">Chargement…</p>
  if (!boards.length && !clientId) {
    return (
      <>
        <EmptyState
          icon={<LayoutGrid size={14} />}
          kicker="Boards"
          title="Des moodboards qui se font presque seuls"
          text="À partir des réponses au quiz de découverte, trois directions visuelles : palette, typographies et images libres de droits. Vous ajustez, le client vote et choisit."
          cards={[
            { mock: <div className="mock-swatches">{['#F2E8DA', '#C8553D', '#8C6E4A', '#2E4A3F', '#E9B872'].map((c) => <i key={c} style={{ background: c }} />)}</div>, title: 'Des directions, pas une page blanche', text: 'Palette, paire de polices et pistes d’images tirées du profil de marque.' },
            { mock: <><Mock.Row label="Atelier chaleureux" pill="89 %" /><Mock.Row label="Organique doux" pill="87 %" /><Mock.Row label="Héritage" /></>, title: 'Classées par proximité', text: 'La plus fidèle au quiz en premier, la plus audacieuse en dernier.' },
            { mock: <><Mock.Row label="Image 1 · j’aime" done /><Mock.Row label="Image 2 · pas pour nous" /><Mock.Row label="Direction choisie" pill="★" /></>, title: 'Le client tranche', text: 'Il vote image par image, choisit une direction, le projet avance tout seul.' },
          ]}
        />
        <div style={{ display: 'flex', justifyContent: 'center' }}>{toolbar}</div>
      </>
    )
  }
  return (
    <>
      {toolbar}
      {boards.length === 0 ? (
        <p className="muted" style={{ marginTop: 16 }}>Aucun board pour ce client. Générez-en un à partir de son quiz de découverte.</p>
      ) : (
        <div className="board-grid">
          {boards.map((b) => {
            const c = clients.find((x) => x.id === b.client_id)
            return (
              <button key={b.id} className="card board-card" onClick={() => navigate(`${base(clientId ?? b.client_id ?? undefined)}/${b.id}`)}>
                <div className="covers">
                  {[0, 1, 2, 3].map((i) => (b.covers[i] ? <img key={i} src={b.covers[i]} alt="" loading="lazy" /> : <span key={i} />))}
                </div>
                <div className="board-card-meta">
                  {c && <Pastille name={c.name} color={c.color} size={18} />}
                  <strong>{b.title}</strong>
                  <span className={`badge ${b.chosen_direction ? 'green' : b.status === 'shared' ? 'blue' : ''}`}>
                    {b.chosen_direction ? 'Direction choisie' : b.status === 'shared' ? 'Partagé' : 'Brouillon'}
                  </span>
                </div>
                <small className="faint">{b.images} images · modifié le {new Date(b.updated_at).toLocaleDateString('fr-FR')}</small>
              </button>
            )
          })}
        </div>
      )}
    </>
  )
}

export function BoardEditor({ studio, id, clients, clientId }: { studio: Studio; id: string; clients: Client[]; clientId?: string }) {
  const [b, setB] = useState<Board | null>(null)
  const [title, setTitle] = useState('')
  const [catalogue, setCatalogue] = useState<Direction[]>([])
  const [err, setErr] = useState<string | null>(null)
  useEffect(() => {
    api.board(studio.id, id).then((x) => { setB(x); setTitle(x.title) }, (e) => setErr(e.message))
    api.directionCatalogue().then(setCatalogue)
  }, [studio.id, id])
  if (!b) return <p className={err ? 'error' : 'muted'}>{err ?? 'Chargement…'}</p>

  const run = (p: Promise<Board>) => { setErr(null); return p.then(setB, (e) => { setErr(e.message); throw e }) }
  const client = clients.find((c) => c.id === b.client_id)
  const missing = catalogue.filter((d) => !b.directions.some((x) => x.key === d.key))

  return (
    <div className="board-page">
      <div className="board-head">
        <button className="icon-btn" onClick={() => navigate(base(clientId))} title="Retour"><ArrowLeft size={15} /></button>
        <input
          className="title-input"
          value={title}
          onChange={(e) => setTitle(e.target.value)}
          onBlur={() => title.trim() && title !== b.title && run(api.renameBoard(studio.id, b.id, title)).catch(() => {})}
        />
        {client && <span className="muted small" style={{ display: 'flex', alignItems: 'center', gap: 6 }}><Pastille name={client.name} color={client.color} size={16} />{client.name}</span>}
        <span className={`badge ${b.status === 'shared' ? 'blue' : ''}`}>{b.status === 'shared' ? 'Partagé avec le client' : 'Brouillon'}</span>
        <span className="grow" />
        {missing.length > 0 && (
          <select className="select" value="" onChange={(e) => e.target.value && run(api.addDirection(studio.id, b.id, e.target.value)).catch(() => {})} style={{ width: 190 }}>
            <option value="">+ Ajouter une direction</option>
            {missing.map((d) => <option key={d.key} value={d.key}>{d.name}</option>)}
          </select>
        )}
        {b.status === 'draft' && (
          <button className="btn primary sm" disabled={!b.client_id} title={b.client_id ? '' : 'Rattachez le board à un client'} onClick={() => run(api.shareBoard(studio.id, b.id)).catch(() => {})}>
            <Send size={12} />Partager au client
          </button>
        )}
        <button className="btn sm ghost" title="Supprimer le board" onClick={() => { if (confirm('Supprimer ce board ?')) api.deleteBoard(studio.id, b.id).then(() => navigate(base(clientId))) }}><Trash2 size={13} /></button>
      </div>
      {err && <p className="error" style={{ marginBottom: 12 }}>{err}</p>}
      <BoardView
        board={b}
        studio={{
          onDeleteItem: (item) => run(api.deleteBoardItem(studio.id, b.id, item)).catch(() => {}),
          onMore: (key) => run(api.moreImages(studio.id, b.id, key)).catch(() => {}),
          onDeleteDirection: (key) => { if (confirm('Retirer cette direction et ses images ?')) run(api.deleteDirection(studio.id, b.id, key)).catch(() => {}) },
          onAddItem: (url, dir) => run(api.addBoardItem(studio.id, b.id, url, dir)),
        }}
      />
    </div>
  )
}
