import { ArrowLeft, Box, Copy, ExternalLink, Eye, EyeOff, Link2, MoreHorizontal, RefreshCw, Trash2, Upload } from 'lucide-react'
import { useCallback, useEffect, useRef, useState } from 'react'
import { api, type Artifact, type Client } from '../api'
import { EmptyState, Mock } from '../components/EmptyState'

type Props =
  | { mode: 'studio'; studioId: string; clientId?: string; clients: Client[]; base: string }
  | { mode: 'room' }

const SANDBOX = 'allow-scripts allow-forms allow-popups allow-modals allow-downloads'
const day = (d: string) => new Date(d).toLocaleDateString('fr-FR', { day: 'numeric', month: 'short' })
const kindLabel = (a: Artifact) => (a.kind === 'link' ? (a.figma ? 'Figma' : 'Lien') : a.kind === 'bundle' ? `Prototype · ${a.files} fichiers` : 'Page HTML')

/** Cadre d'un artefact : prototype servi en origine opaque, ou intégration. */
export function ArtifactFrame({ a, className }: { a: Artifact; className?: string }) {
  return (
    <iframe
      className={className}
      src={a.view_url}
      title={a.title}
      sandbox={a.kind === 'link' ? `${SANDBOX} allow-same-origin` : SANDBOX}
      referrerPolicy="no-referrer"
      loading="lazy"
      allow="fullscreen"
    />
  )
}

/** Liste des artefacts : prototypes HTML (fichier ou zip) et liens intégrés. */
export function ArtifactsView(props: Props) {
  const studio = props.mode === 'studio' ? props : null
  const [list, setList] = useState<Artifact[] | null>(null)
  const [open, setOpen] = useState<string | null>(null)
  const [menu, setMenu] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  const [err, setErr] = useState<string | null>(null)
  const [linkForm, setLinkForm] = useState<{ title: string; url: string } | null>(null)
  const input = useRef<HTMLInputElement>(null)
  const replaceInput = useRef<HTMLInputElement>(null)
  const replacing = useRef<string | null>(null)

  const reload = useCallback(
    () => (studio ? api.artifacts(studio.studioId, studio.clientId, !studio.clientId) : api.roomArtifacts()).then(setList),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [studio?.studioId, studio?.clientId],
  )
  useEffect(() => { reload() }, [reload])
  useEffect(() => {
    if (!menu) return
    const close = () => setMenu(null)
    window.addEventListener('click', close)
    return () => window.removeEventListener('click', close)
  }, [menu])

  const send = async (file: File) => {
    if (!studio) return
    setBusy(true); setErr(null)
    try { await api.uploadArtifact(studio.studioId, file, studio.clientId); await reload() } catch (e) { setErr((e as Error).message) } finally { setBusy(false) }
  }
  const replace = async (file: File) => {
    if (!studio || !replacing.current) return
    setBusy(true); setErr(null)
    try { await api.replaceArtifact(studio.studioId, replacing.current, file); await reload() } catch (e) { setErr((e as Error).message) } finally { setBusy(false); replacing.current = null }
  }
  const edit = (a: Artifact, v: Parameters<typeof api.updateArtifact>[2]) =>
    studio && api.updateArtifact(studio.studioId, a.id, v).then(reload, (e) => setErr(e.message))
  const addLink = async () => {
    if (!studio || !linkForm) return
    try {
      await api.createArtifactLink(studio.studioId, { title: linkForm.title || 'Lien', url: linkForm.url.trim(), client_id: studio.clientId })
      setLinkForm(null); await reload()
    } catch (e) { setErr((e as Error).message) }
  }

  if (!list) return <p className="muted">Chargement…</p>
  const current = open ? list.find((a) => a.id === open) : null
  if (current) return <ArtifactPage a={current} onBack={() => setOpen(null)} />

  const clientOf = (id: string | null) => studio?.clients.find((c) => c.id === id)
  const actions = studio && (
    <>
      <button className="btn sm" onClick={() => setLinkForm({ title: '', url: '' })}><Link2 size={13} />Lien ou Figma</button>
      <button className="btn primary sm" onClick={() => input.current?.click()} disabled={busy}><Upload size={13} />{busy ? 'Envoi…' : 'Envoyer un prototype'}</button>
    </>
  )

  return (
    <div
      onDragOver={(e) => { if (studio && e.dataTransfer.types.includes('Files')) e.preventDefault() }}
      onDrop={(e) => { if (!studio) return; e.preventDefault(); const f = e.dataTransfer.files[0]; if (f) send(f) }}
    >
      <input ref={input} type="file" accept=".html,.htm,.zip" hidden onChange={(e) => { const f = e.target.files?.[0]; if (f) send(f); e.target.value = '' }} />
      <input ref={replaceInput} type="file" accept=".html,.htm,.zip" hidden onChange={(e) => { const f = e.target.files?.[0]; if (f) replace(f); e.target.value = '' }} />
      {linkForm && (
        <div className="card sec-edit" style={{ padding: 14, gap: 10, marginBottom: 16 }}>
          <strong>Ajouter un lien</strong>
          <div className="row" style={{ gap: 8 }}>
            <input className="input" placeholder="Titre" value={linkForm.title} onChange={(e) => setLinkForm({ ...linkForm, title: e.target.value })} style={{ flex: 1 }} />
            <input className="input" placeholder="https://www.figma.com/design/… ou toute adresse" value={linkForm.url} onChange={(e) => setLinkForm({ ...linkForm, url: e.target.value })} style={{ flex: 2 }} autoFocus />
          </div>
          <div className="row" style={{ gap: 8 }}>
            <button className="btn primary sm" style={{ flex: 'none' }} disabled={!linkForm.url.trim()} onClick={addLink}>Ajouter</button>
            <button className="btn ghost sm" style={{ flex: 'none' }} onClick={() => setLinkForm(null)}>Annuler</button>
            <span className="faint small">Un fichier Figma s'affiche avec l'intégration officielle de Figma.</span>
          </div>
        </div>
      )}
      {err && <p className="error small" style={{ marginBottom: 12 }}>{err}</p>}
      {!list.length ? (
        <EmptyState
          icon={<Box size={14} />} kicker="Artefacts"
          title={studio ? 'Vos prototypes, prêts à montrer' : 'Rien de partagé pour l’instant'}
          text={studio ? 'Envoyez une page HTML ou un dossier zippé (prototype, configurateur, mini-outil), ou ajoutez un lien Figma. Ils restent privés tant que vous ne les partagez pas.' : 'Le studio partagera ici ses prototypes et maquettes interactives.'}
          action={studio ? <div className="row" style={{ gap: 8, justifyContent: 'center' }}>{actions}</div> : undefined}
          cards={studio ? [
            { title: 'Prototype HTML', text: 'Un zip avec index.html, ses styles et ses scripts. Remplacez-le à chaque version, l’adresse ne change pas.', mock: <><Mock.Row label="index.html" pill="V3" /><Mock.Lines widths={[80, 55]} /></> },
            { title: 'Maquettes Figma', text: 'Collez le lien d’un fichier : il s’affiche ici et chez le client, sans export.', mock: <><Mock.Row label="Maquettes du site" pill="Figma" /><Mock.Lines widths={[70, 40]} /></> },
            { title: 'Partage explicite', text: 'Partagez avec le client depuis le menu, ou envoyez l’adresse de partage à qui vous voulez.', mock: <><Mock.Row label="Configurateur" pill="Partagé" done /><Mock.Lines widths={[60, 45]} /></> },
          ] : undefined}
        />
      ) : (
        <>
          {studio && <div className="lib-bar"><span className="grow faint small">{list.length} artefact{list.length > 1 ? 's' : ''}</span>{actions}</div>}
          <div className="art-grid">
            {list.map((a) => {
              const c = clientOf(a.client_id)
              return (
                <div key={a.id} className="card art-card" role="button" tabIndex={0} onClick={() => setOpen(a.id)}>
                  <div className="art-thumb"><ArtifactFrame a={a} /><span className="art-shield" /></div>
                  <div className="art-meta">
                    <div style={{ minWidth: 0, flex: 1 }}>
                      <strong>{a.title}</strong>
                      <small className="faint">{kindLabel(a)} · {day(a.updated_at)}{studio && !studio.clientId && c ? <> · <i className="dot" style={{ background: c.color }} />{c.name}</> : null}</small>
                    </div>
                    {studio && a.client_id && <span className={`badge ${a.shared ? 'green' : ''}`}>{a.shared ? 'Partagé' : 'Privé'}</span>}
                    {studio && (
                      <span className="menu-anchor" onClick={(e) => e.stopPropagation()}>
                        <button className="icon-btn" title="Plus" onClick={() => setMenu(menu === a.id ? null : a.id)}><MoreHorizontal size={14} /></button>
                        {menu === a.id && (
                          <div className="menu">
                            <button onClick={() => { setMenu(null); const t = prompt('Nouveau titre', a.title); if (t) edit(a, { title: t }) }}>Renommer</button>
                            {a.client_id && <button onClick={() => { setMenu(null); edit(a, { shared: !a.shared }) }}>{a.shared ? <><EyeOff size={12} />Ne plus partager</> : <><Eye size={12} />Partager avec le client</>}</button>}
                            {a.kind !== 'link' && <button onClick={() => { setMenu(null); replacing.current = a.id; replaceInput.current?.click() }}><RefreshCw size={12} />Remplacer le contenu</button>}
                            {a.kind !== 'link' && <button onClick={() => { setMenu(null); navigator.clipboard.writeText(`${location.origin}${a.view_url}`) }}><Copy size={12} />Copier l'adresse de partage</button>}
                            {a.kind !== 'link' && <button onClick={() => { setMenu(null); if (confirm('Créer une nouvelle adresse ? L’ancienne ne fonctionnera plus.')) edit(a, { new_link: true }) }}>Nouvelle adresse de partage</button>}
                            <div className="menu-label">{a.client_id ? 'Déplacer vers' : 'Déplacer vers un client'}</div>
                            {a.client_id && <button onClick={() => { setMenu(null); edit(a, { client_id: null }) }}>Ressources du studio</button>}
                            {studio.clients.filter((x) => x.id !== a.client_id).map((x) => (
                              <button key={x.id} onClick={() => { setMenu(null); edit(a, { client_id: x.id }) }}><i className="dot" style={{ background: x.color }} />{x.name}</button>
                            ))}
                            <button className="danger" onClick={() => { setMenu(null); if (confirm(`Supprimer « ${a.title} » ?`)) api.deleteArtifact(studio.studioId, a.id).then(reload) }}><Trash2 size={12} />Supprimer</button>
                          </div>
                        )}
                      </span>
                    )}
                  </div>
                </div>
              )
            })}
          </div>
        </>
      )}
    </div>
  )
}

function ArtifactPage({ a, onBack }: { a: Artifact; onBack: () => void }) {
  const external = a.kind === 'link' ? a.url ?? a.view_url : a.view_url
  return (
    <div className="art-page">
      <div className="row" style={{ alignItems: 'center', gap: 10, marginBottom: 12, flex: 'none' }}>
        <button className="btn ghost sm" style={{ flex: 'none' }} onClick={onBack}><ArrowLeft size={13} />Artefacts</button>
        <strong style={{ flex: 1, minWidth: 0, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>{a.title}</strong>
        <span className="faint small" style={{ flex: 'none' }}>{kindLabel(a)}</span>
        <a className="btn sm" style={{ flex: 'none', textDecoration: 'none' }} href={external} target="_blank" rel="noreferrer noopener"><ExternalLink size={13} />Ouvrir dans un onglet</a>
      </div>
      <ArtifactFrame a={a} className="art-full" />
    </div>
  )
}

/** Page studio : tous les artefacts, studio et clients. */
export function ArtifactsPage({ studioId, clients }: { studioId: string; clients: Client[] }) {
  return <ArtifactsView mode="studio" studioId={studioId} clients={clients} base="/artefacts" />
}

