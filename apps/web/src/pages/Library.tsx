import { ChevronRight, Download, Eye, EyeOff, File as FileIcon, FileArchive, FileText, Film, Folder, FolderOpen, FolderPlus, MoreHorizontal, Type, Upload } from 'lucide-react'
import { useCallback, useEffect, useRef, useState } from 'react'
import { api, type Client, type LibFile, type LibFolder, type Library } from '../api'
import { EmptyState } from '../components/EmptyState'

const size = (b: number) => (b < 1024 ? `${b} o` : b < 1048576 ? `${Math.round(b / 1024)} Ko` : `${(b / 1048576).toLocaleString('fr-FR', { maximumFractionDigits: 1 })} Mo`)
const day = (d: string) => new Date(d).toLocaleDateString('fr-FR', { day: 'numeric', month: 'short' })
const ICON = { image: FileIcon, video: Film, pdf: FileText, font: Type, archive: FileArchive, file: FileIcon }

type Props =
  | { mode: 'studio'; studioId: string; clientId?: string; clients: Client[] }
  | { mode: 'room' }

/** Bibliothèque : dossiers, fichiers, dépôt par glisser-déposer. Côté studio,
 * partage explicite vers le client, rangement et déplacement entre espaces. */
export function LibraryView(props: Props) {
  const studio = props.mode === 'studio' ? props : null
  const [lib, setLib] = useState<Library | null>(null)
  const [folder, setFolder] = useState<string | null>(null)
  const [busy, setBusy] = useState(0)
  const [drag, setDrag] = useState(false)
  const [err, setErr] = useState<string | null>(null)
  const [menu, setMenu] = useState<string | null>(null)
  const input = useRef<HTMLInputElement>(null)

  const reload = useCallback(
    () => (studio ? api.library(studio.studioId, studio.clientId) : api.roomLibrary()).then(setLib),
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
  if (!lib) return null

  const send = async (files: FileList | File[]) => {
    setErr(null)
    for (const f of Array.from(files)) {
      setBusy((n) => n + 1)
      try {
        if (studio) await api.uploadFile(studio.studioId, f, { client: studio.clientId, folder, shared: false })
        else await api.roomUpload(f)
      } catch (e) { setErr(`${f.name} : ${(e as Error).message}`) }
      setBusy((n) => n - 1)
    }
    reload()
  }
  const newFolder = () => {
    const name = prompt('Nom du dossier')
    if (name && studio) api.createFolder(studio.studioId, { client_id: studio.clientId ?? null, parent_id: folder, name }).then(reload, (e) => setErr(e.message))
  }
  const edit = (f: LibFile, patch: Partial<{ name: string; folder_id: string | null; client_id: string | null; shared: boolean }>) =>
    studio && api.updateFile(studio.studioId, f.id, { name: f.name, folder_id: f.folder_id, client_id: f.client_id, shared: f.shared, ...patch }).then(reload, (e) => setErr(e.message))

  const path: LibFolder[] = []
  for (let cur = lib.folders.find((x) => x.id === folder); cur; cur = lib.folders.find((x) => x.id === cur!.parent_id)) path.unshift(cur)
  const subfolders = lib.folders.filter((f) => f.parent_id === folder)
  const files = lib.files.filter((f) => f.folder_id === folder)
  const count = (id: string) => lib.files.filter((f) => f.folder_id === id).length
  const isClientScope = studio ? !!studio.clientId : true

  const empty = !lib.files.length && !lib.folders.length
  return (
    <div
      className={`library ${drag ? 'dragging' : ''}`}
      onDragOver={(e) => { if (e.dataTransfer.types.includes('Files')) { e.preventDefault(); setDrag(true) } }}
      onDragLeave={(e) => { if (e.currentTarget === e.target) setDrag(false) }}
      onDrop={(e) => { e.preventDefault(); setDrag(false); if (e.dataTransfer.files.length) send(e.dataTransfer.files) }}
    >
      <input ref={input} type="file" multiple hidden onChange={(e) => { if (e.target.files) send(e.target.files); e.target.value = '' }} />
      {empty ? (
        <EmptyState
          icon={<FolderOpen size={14} />} kicker="Bibliothèque"
          title={studio ? (isClientScope ? 'Les fichiers de ce client, au même endroit' : 'Vos ressources, rangées une fois pour toutes') : 'Les fichiers partagés avec vous'}
          text={studio ? (isClientScope ? 'Déposez logos, exports et photos. Rien n’apparaît chez le client tant que vous ne l’avez pas partagé.' : 'Polices, gabarits, mockups : ce qui sert à tous les projets. Jamais visible des clients.') : 'Le studio partagera ici les fichiers du projet. Vous pouvez aussi lui en déposer : logo actuel, photos, brief.'}
          action={<button className="btn primary" onClick={() => input.current?.click()}><Upload size={14} />{studio ? 'Envoyer des fichiers' : 'Déposer un fichier'}</button>}
        />
      ) : (
        <>
          <div className="lib-bar">
            <nav className="crumbs">
              <button className={folder ? '' : 'on'} onClick={() => setFolder(null)}>Bibliothèque</button>
              {path.map((p) => <span key={p.id}><ChevronRight size={12} /><button className={p.id === folder ? 'on' : ''} onClick={() => setFolder(p.id)}>{p.name}</button></span>)}
            </nav>
            <span className="grow" />
            {busy > 0 && <span className="faint small">Envoi de {busy} fichier{busy > 1 ? 's' : ''}…</span>}
            {studio && <button className="btn sm" onClick={newFolder}><FolderPlus size={13} />Dossier</button>}
            <button className="btn primary sm" onClick={() => input.current?.click()}><Upload size={13} />{studio ? 'Envoyer' : 'Déposer un fichier'}</button>
          </div>
          {err && <p className="error small">{err}</p>}
          {subfolders.length > 0 && (
            <div className="folder-grid">
              {subfolders.map((f) => (
                <button key={f.id} className="folder-card" onClick={() => setFolder(f.id)}
                  onDragOver={(e) => { if (e.dataTransfer.types.includes('text/x-file')) { e.preventDefault(); e.stopPropagation() } }}
                  onDrop={(e) => { const id = e.dataTransfer.getData('text/x-file'); if (id) { e.preventDefault(); e.stopPropagation(); const file = lib.files.find((x) => x.id === id); if (file) edit(file, { folder_id: f.id }) } }}>
                  <Folder size={16} /><span>{f.name}</span><small className="faint">{count(f.id)}</small>
                </button>
              ))}
            </div>
          )}
          <div className="file-grid">
            {files.map((f) => {
              const Icon = ICON[f.family]
              return (
                <div key={f.id} className="file-card" draggable={!!studio} onDragStart={(e) => e.dataTransfer.setData('text/x-file', f.id)}>
                  <a className="file-thumb" href={f.url} target="_blank" rel="noreferrer">
                    {f.family === 'image' && f.mime !== 'image/svg+xml' && f.mime !== 'image/heic' ? <img src={f.url} alt="" loading="lazy" /> : <Icon size={22} />}
                  </a>
                  <div className="file-meta">
                    <strong title={f.name}>{f.name}</strong>
                    <small className="faint">{size(f.size)} · {day(f.created_at)}{f.uploaded_by === 'client' ? ` · par ${f.uploader_name}` : ''}</small>
                  </div>
                  <div className="file-actions">
                    {studio && isClientScope && (
                      <button className={`chip-share ${f.shared ? 'on' : ''}`} title={f.shared ? 'Visible par le client. Cliquer pour retirer.' : 'Invisible pour le client. Cliquer pour partager.'} onClick={() => edit(f, { shared: !f.shared })}>
                        {f.shared ? <Eye size={12} /> : <EyeOff size={12} />}{f.shared ? 'Partagé' : 'Privé'}
                      </button>
                    )}
                    <span className="grow" />
                    <a className="icon-btn" href={`${f.url}?download=true`} title="Télécharger"><Download size={13} /></a>
                    {studio && (
                      <span className="menu-anchor" onClick={(e) => e.stopPropagation()}>
                        <button className="icon-btn" title="Plus" onClick={() => setMenu(menu === f.id ? null : f.id)}><MoreHorizontal size={14} /></button>
                        {menu === f.id && (
                          <div className="menu">
                            <button onClick={() => { const n = prompt('Nouveau nom', f.name); setMenu(null); if (n) edit(f, { name: n }) }}>Renommer</button>
                            {lib.folders.length > 0 && <div className="menu-label">Ranger dans</div>}
                            {f.folder_id && <button onClick={() => { setMenu(null); edit(f, { folder_id: null }) }}>Racine</button>}
                            {lib.folders.filter((x) => x.id !== f.folder_id).map((x) => <button key={x.id} onClick={() => { setMenu(null); edit(f, { folder_id: x.id }) }}><Folder size={12} />{x.name}</button>)}
                            <div className="menu-label">{studio.clientId ? 'Déplacer vers' : 'Déplacer vers un client'}</div>
                            {studio.clientId && <button onClick={() => { setMenu(null); edit(f, { client_id: null, shared: false }) }}>Ressources du studio</button>}
                            {studio.clients.filter((c) => c.id !== studio.clientId).map((c) => (
                              <button key={c.id} onClick={() => { setMenu(null); edit(f, { client_id: c.id, shared: false }) }}><i className="dot" style={{ background: c.color }} />{c.name}</button>
                            ))}
                            {!studio.clientId && <>
                              <div className="menu-label">Copier vers</div>
                              {studio.clients.map((c) => <button key={c.id} onClick={() => { setMenu(null); api.duplicateFile(studio.studioId, f.id, c.id).then(() => setErr(null), (e) => setErr(e.message)) }}><i className="dot" style={{ background: c.color }} />{c.name}</button>)}
                            </>}
                            <hr />
                            <button className="danger" onClick={() => { setMenu(null); if (confirm(`Supprimer « ${f.name} » ?`)) api.deleteFile(studio.studioId, f.id).then(reload) }}>Supprimer</button>
                          </div>
                        )}
                      </span>
                    )}
                  </div>
                </div>
              )
            })}
            {files.length === 0 && subfolders.length === 0 && <p className="muted small">Dossier vide. Glissez des fichiers ici.</p>}
          </div>
          {studio && folder && (
            <div className="row faint small" style={{ gap: 12 }}>
              <button className="link" onClick={() => { const n = prompt('Renommer le dossier', path[path.length - 1]?.name); if (n) api.renameFolder(studio.studioId, folder, n).then(reload, (e) => setErr(e.message)) }}>Renommer ce dossier</button>
              <button className="link" onClick={() => { if (confirm('Supprimer ce dossier ? Ses fichiers remontent à la racine.')) api.deleteFolder(studio.studioId, folder).then(() => { setFolder(path[path.length - 2]?.id ?? null); reload() }) }}>Supprimer ce dossier</button>
            </div>
          )}
        </>
      )}
      {drag && <div className="drop-hint"><Upload size={18} />Déposez pour envoyer{studio && isClientScope ? ' (privé tant que vous ne partagez pas)' : ''}</div>}
    </div>
  )
}
