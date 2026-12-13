import { ArrowLeft, Bold, Check, ExternalLink, FileText, Heading2, Image as ImageIcon, Italic, Link2, List, MessageSquare, Paperclip, Plus, Quote, RotateCcw, Send, Trash2, Upload, X } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { api, type Client, type Doc, type DocComment, type DocKind, type DocSummary, type DocVersion, type LibFile } from '../api'
import { EmptyState } from '../components/EmptyState'
import { Markdown } from '../components/Markdown'
import { navigate } from '../router'
import { useAutosave } from './Paperwork'

const KIND: Record<DocKind, string> = { page: 'Page', link: 'Lien', file: 'Fichier' }
const when = (d: string) => new Date(d).toLocaleDateString('fr-FR', { day: 'numeric', month: 'short' })
const whenTime = (d: string) => new Date(d).toLocaleString('fr-FR', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' })

function statusOf(d: { version: number | null; needs_review: boolean | null; decision: string | null }, forClient = false): [string, string] {
  if (d.version == null) return ['Brouillon', '']
  if (d.decision === 'approved') return ['Validé', 'green']
  if (d.decision === 'changes') return ['Modifs demandées', 'amber']
  if (d.needs_review) return [forClient ? 'À vous' : 'En attente du client', 'blue']
  return [`V${d.version}`, '']
}

export const docPath = (clientId: string | null, id: string) => (clientId ? `/clients/${clientId}/documents/${id}` : `/documents/${id}`)

// ---------------------------------------------------------------- liste côté studio

export function DocumentsList({ studioId, clientId, projectId }: { studioId: string; clientId?: string; projectId?: string }) {
  const [list, setList] = useState<DocSummary[] | null>(null)
  const [creating, setCreating] = useState(false)
  useEffect(() => { api.documents(studioId, clientId).then(setList) }, [studioId, clientId])
  if (!list) return null
  const create = (kind: DocKind, title: string) =>
    api.createDocument(studioId, { client_id: clientId ?? null, project_id: projectId ?? null, title, kind }).then((d) => navigate(docPath(d.client_id, d.id)))
  const chooser = creating && <NewDocModal onClose={() => setCreating(false)} onCreate={create} />
  if (!list.length)
    return (
      <>
        <EmptyState icon={<FileText size={14} />} kicker="Documents"
          title={clientId ? 'Partagez vos documents, version par version' : 'Les documents internes du studio'}
          text={clientId ? 'Une page rédigée, un lien Figma ou un PDF. Chaque publication crée une version que le client valide ou commente.' : 'Process, notes, propositions types. Déplacez-les vers un client quand ils sont prêts.'}
          action={<button className="btn primary" onClick={() => setCreating(true)}><Plus size={14} />Nouveau document</button>} />
        {chooser}
      </>
    )
  return (
    <>
      <div className="row" style={{ alignItems: 'center', marginBottom: 12 }}>
        <span className="muted small">{list.length} document{list.length > 1 ? 's' : ''}</span>
        <div style={{ flex: 1 }} />
        <button className="btn primary sm" style={{ flex: 'none' }} onClick={() => setCreating(true)}><Plus size={13} />Nouveau document</button>
      </div>
      <div className="card list-rows">
        {list.map((d) => {
          const [label, cls] = statusOf(d)
          return (
            <button key={d.id} className="list-row" onClick={() => navigate(docPath(d.client_id, d.id))}>
              {d.kind === 'page' ? <FileText size={15} className="muted" /> : d.kind === 'link' ? <Link2 size={15} className="muted" /> : <Paperclip size={15} className="muted" />}
              <span style={{ flex: 1 }}>{d.title} <span className="faint">· {KIND[d.kind]}{d.version ? ` · V${d.version}` : ''}</span></span>
              {d.comments > 0 && <span className="faint small"><MessageSquare size={12} style={{ verticalAlign: -2 }} /> {d.comments}</span>}
              <span className="muted small">{when(d.updated_at)}</span>
              <span className={`badge ${cls}`}>{label}</span>
            </button>
          )
        })}
      </div>
      {chooser}
    </>
  )
}

function NewDocModal({ onClose, onCreate }: { onClose: () => void; onCreate: (k: DocKind, title: string) => void }) {
  const [title, setTitle] = useState('')
  const [kind, setKind] = useState<DocKind>('page')
  return (
    <div className="overlay" onClick={onClose}>
      <form className="modal" style={{ width: 'min(460px, 92vw)' }} onClick={(e) => e.stopPropagation()} onSubmit={(e) => { e.preventDefault(); if (title.trim()) onCreate(kind, title) }}>
        <div className="modal-head"><h2>Nouveau document</h2><button type="button" className="icon-btn" onClick={onClose}><X size={14} /></button></div>
        <label className="field"><span>Titre</span><input className="input" autoFocus placeholder="Plateforme de marque" value={title} onChange={(e) => setTitle(e.target.value)} /></label>
        <div className="kind-pick">
          {([['page', FileText, 'Page rédigée', 'Texte mis en forme, images'], ['link', Link2, 'Lien', 'Figma, Notion, site…'], ['file', Paperclip, 'Fichier', 'PDF, présentation, export']] as const).map(([k, Icon, l, d]) => (
            <button type="button" key={k} className={kind === k ? 'on' : ''} onClick={() => setKind(k)}><Icon size={16} /><strong>{l}</strong><small className="faint">{d}</small></button>
          ))}
        </div>
        <button className="btn primary" disabled={!title.trim()}>Créer</button>
      </form>
    </div>
  )
}

// ---------------------------------------------------------------- éditeur côté studio

export function DocumentEditor({ studioId, id, clients }: { studioId: string; id: string; clients: Client[] }) {
  const [doc, setDoc] = useState<Doc | null>(null)
  const [draft, setDraft] = useState<{ title: string; draft_body: string; draft_url: string | null; draft_file: string | null } | null>(null)
  const [view, setView] = useState<'draft' | number>('draft')
  const [publishing, setPublishing] = useState(false)
  const [err, setErr] = useState<string | null>(null)
  const area = useRef<HTMLTextAreaElement>(null)
  const fileInput = useRef<HTMLInputElement>(null)
  const imgInput = useRef<HTMLInputElement>(null)
  const [files, setFiles] = useState<LibFile[]>([])

  useEffect(() => {
    api.document(studioId, id).then((d) => { setDoc(d); setDraft({ title: d.title, draft_body: d.draft_body, draft_url: d.draft_url, draft_file: d.draft_file }) })
  }, [studioId, id])
  useEffect(() => { if (doc) api.library(studioId, doc.client_id ?? undefined).then((l) => setFiles(l.files)) }, [studioId, doc?.client_id]) // eslint-disable-line react-hooks/exhaustive-deps
  const save = useAutosave(draft, (v) => api.saveDocument(studioId, id, v).then(setDoc), true)
  if (!doc || !draft) return null

  const client = clients.find((c) => c.id === doc.client_id)
  const back = doc.client_id ? `/clients/${doc.client_id}/documents` : '/documents'
  const latest = doc.versions[0]
  const shown = view === 'draft' ? null : doc.versions.find((v) => v.number === view) ?? null
  const dirty = !latest || latest.body !== draft.draft_body || (latest.url ?? null) !== (draft.draft_url || null) || (latest.file_id ?? null) !== (draft.draft_file ?? null)

  const wrap = (before: string, after = '', placeholder = '') => {
    const el = area.current
    if (!el) return
    const { selectionStart: a, selectionEnd: b, value } = el
    const sel = value.slice(a, b) || placeholder
    const next = value.slice(0, a) + before + sel + after + value.slice(b)
    setDraft({ ...draft, draft_body: next })
    requestAnimationFrame(() => { el.focus(); el.setSelectionRange(a + before.length, a + before.length + sel.length) })
  }
  const linePrefix = (p: string) => {
    const el = area.current
    if (!el) return
    const a = el.value.lastIndexOf('\n', el.selectionStart - 1) + 1
    setDraft({ ...draft, draft_body: el.value.slice(0, a) + p + el.value.slice(a) })
  }
  const uploadTo = (f: File, then: (file: LibFile) => void) =>
    api.uploadFile(studioId, f, { client: doc.client_id ?? undefined }).then((x) => { setFiles((all) => [x, ...all]); then(x) }, (e) => setErr(e.message))

  return (
    <div className="doc-editor">
      <input ref={fileInput} type="file" hidden onChange={(e) => { const f = e.target.files?.[0]; if (f) uploadTo(f, (x) => setDraft({ ...draft, draft_file: x.id })); e.target.value = '' }} />
      <input ref={imgInput} type="file" accept="image/png,image/jpeg,image/webp,image/gif" hidden onChange={(e) => { const f = e.target.files?.[0]; if (f) uploadTo(f, (x) => wrap(`\n![${x.name.replace(/\.[^.]+$/, '')}](${x.url})\n`)); e.target.value = '' }} />
      <div className="row no-print" style={{ alignItems: 'center', marginBottom: 12, flex: 'none' }}>
        <button className="btn ghost sm" style={{ flex: 'none' }} onClick={() => navigate(back)}><ArrowLeft size={13} />Documents</button>
        <span className="faint small">{save.state === 'saving' ? 'Enregistrement…' : save.state === 'saved' ? 'Brouillon enregistré' : ''}</span>
        <div style={{ flex: 1 }} />
        <select className="select sm" style={{ width: 'auto', flex: 'none' }} value={doc.client_id ?? ''} title="Espace du document"
          onChange={(e) => api.moveDocument(studioId, doc.id, e.target.value || null).then((d) => navigate(docPath(d.client_id, d.id)), (er) => setErr(er.message))}>
          <option value="">Interne au studio</option>
          {clients.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
        </select>
        <button className="icon-btn" style={{ flex: 'none' }} title="Supprimer" onClick={() => confirm('Supprimer ce document et ses versions ?') && api.deleteDocument(studioId, doc.id).then(() => navigate(back))}><Trash2 size={14} /></button>
        <span className="pub-anchor" style={{ flex: 'none' }}>
          <button className="btn primary sm" disabled={!dirty} title={dirty ? '' : 'Rien de nouveau depuis la dernière version'} onClick={() => setPublishing(!publishing)}>
            <Send size={12} />{latest ? `Publier V${latest.number + 1}` : 'Publier V1'}
          </button>
          {publishing && <PublishPop forClient={!!client} clientName={client?.name} onClose={() => setPublishing(false)}
            onPublish={(note, needs) => api.publishDocument(studioId, doc.id, { note, needs_review: needs }).then((d) => { setDoc(d); setPublishing(false); setView('draft') }, (e) => setErr(e.message))} />}
        </span>
      </div>
      {(err || save.error) && <p className="error small" style={{ marginBottom: 8 }}>{err ?? save.error}</p>}

      <div className="doc-layout">
        <div className="doc-main">
          {shown ? (
            <div className="doc-version-view">
              <div className="version-banner">Version {shown.number} publiée le {whenTime(shown.created_at)}<button className="link" onClick={() => setView('draft')}>Revenir au brouillon</button></div>
              <VersionBody v={shown} kind={doc.kind} title={doc.title} />
            </div>
          ) : (
            <>
              <input className="doc-title" value={draft.title} onChange={(e) => setDraft({ ...draft, title: e.target.value })} />
              {doc.kind === 'page' && (
                <div className="md-editor">
                  <div className="md-toolbar">
                    <button title="Titre" onClick={() => linePrefix('## ')}><Heading2 size={14} /></button>
                    <button title="Gras" onClick={() => wrap('**', '**', 'texte')}><Bold size={14} /></button>
                    <button title="Italique" onClick={() => wrap('*', '*', 'texte')}><Italic size={14} /></button>
                    <button title="Liste" onClick={() => linePrefix('- ')}><List size={14} /></button>
                    <button title="Citation" onClick={() => linePrefix('> ')}><Quote size={14} /></button>
                    <button title="Lien" onClick={() => wrap('[', '](https://)', 'lien')}><Link2 size={14} /></button>
                    <button title="Image" onClick={() => imgInput.current?.click()}><ImageIcon size={14} /></button>
                    <span className="grow" />
                    <span className="faint small">Markdown</span>
                  </div>
                  <div className="md-split">
                    <textarea ref={area} className="md-input" value={draft.draft_body} placeholder={'# Titre\n\nÉcrivez ici. **gras**, *italique*, - listes, > citations.'} onChange={(e) => setDraft({ ...draft, draft_body: e.target.value })} />
                    <div className="md-preview paper"><Markdown text={draft.draft_body || '*Aperçu*'} /></div>
                  </div>
                </div>
              )}
              {doc.kind === 'link' && (
                <div className="card sec-edit" style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
                  <label className="field"><span>Lien</span><input className="input" placeholder="https://www.figma.com/design/…" value={draft.draft_url ?? ''} onChange={(e) => setDraft({ ...draft, draft_url: e.target.value })} /></label>
                  {draft.draft_url && <LinkPreview url={draft.draft_url} />}
                </div>
              )}
              {doc.kind === 'file' && (
                <div className="card sec-edit" style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
                  <div className="row" style={{ alignItems: 'center' }}>
                    <select className="select" value={draft.draft_file ?? ''} onChange={(e) => setDraft({ ...draft, draft_file: e.target.value || null })}>
                      <option value="">Choisir dans la bibliothèque…</option>
                      {files.map((f) => <option key={f.id} value={f.id}>{f.name}</option>)}
                    </select>
                    <button className="btn sm" style={{ flex: 'none' }} onClick={() => fileInput.current?.click()}><Upload size={12} />Envoyer</button>
                  </div>
                  {draft.draft_file && <FilePreview file={files.find((f) => f.id === draft.draft_file) ?? doc.draft_file_info} />}
                </div>
              )}
            </>
          )}
        </div>

        <aside className="doc-side">
          <div className="card">
            <div className="side-head">Versions</div>
            <button className={`version-row ${view === 'draft' ? 'on' : ''}`} onClick={() => setView('draft')}>
              <span className="vnum">✎</span><span style={{ flex: 1 }}>Brouillon{dirty && latest ? ' · modifié' : ''}</span>
            </button>
            {doc.versions.map((v) => {
              const [label, cls] = statusOf({ version: v.number, needs_review: v.needs_review, decision: v.decision })
              return (
                <button key={v.id} className={`version-row ${view === v.number ? 'on' : ''}`} onClick={() => setView(v.number)}>
                  <span className="vnum">V{v.number}</span>
                  <span className="ellipsis small" style={{ flex: 1, minWidth: 0 }}>
                    {when(v.created_at)}{v.note && <span className="faint"> · {v.note}</span>}
                  </span>
                  {client && (v.needs_review || v.decision) && <span className={`badge ${cls}`}>{label}</span>}
                </button>
              )
            })}
            {!doc.versions.length && <p className="faint small" style={{ padding: '4px 12px 12px' }}>{client ? `Rien n’est visible par ${client.name} avant la première publication.` : 'Aucune version publiée.'}</p>}
          </div>
          <Comments comments={doc.comments} onSend={(b) => api.commentDocument(studioId, doc.id, b).then(setDoc)} placeholder={client ? `Répondre à ${client.name}` : 'Note interne'} />
        </aside>
      </div>
    </div>
  )
}

function PublishPop({ forClient, clientName, onClose, onPublish }: { forClient: boolean; clientName?: string; onClose: () => void; onPublish: (note: string, needs: boolean) => void }) {
  const [note, setNote] = useState('')
  const [needs, setNeeds] = useState(true)
  return (
    <div className="card pop" onClick={(e) => e.stopPropagation()}>
      <div className="row" style={{ alignItems: 'center' }}><strong style={{ flex: 1 }}>Publier une version</strong><button className="icon-btn" onClick={onClose}><X size={14} /></button></div>
      <label className="field"><span>Ce qui change (facultatif)</span><input className="input" autoFocus placeholder="Section valeurs ajoutée" value={note} onChange={(e) => setNote(e.target.value)} /></label>
      {forClient && <label className="toggle-row"><input type="checkbox" checked={needs} onChange={(e) => setNeeds(e.target.checked)} /><span>Demander l’avis de {clientName}</span></label>}
      <p className="faint small">{forClient ? `${clientName} la verra dans son espace et recevra un message.` : 'Version figée, interne au studio.'}</p>
      <button className="btn primary" onClick={() => onPublish(note, needs)}>Publier</button>
    </div>
  )
}

function LinkPreview({ url }: { url: string }) {
  const figma = /^https:\/\/([a-z0-9-]+\.)?figma\.com\//.test(url)
  if (figma) return <iframe className="embed" title="Figma" src={`https://www.figma.com/embed?embed_host=studio-os&url=${encodeURIComponent(url)}`} allowFullScreen />
  if (!/^https?:\/\//.test(url)) return null
  return <a className="link-card" href={url} target="_blank" rel="noreferrer noopener"><ExternalLink size={14} /><span>{url}</span></a>
}

function FilePreview({ file }: { file: LibFile | null | undefined }) {
  if (!file) return null
  if (file.family === 'pdf') return <iframe className="embed tall" title={file.name} src={file.url} />
  if (file.family === 'image' && file.mime !== 'image/svg+xml') return <img className="embed-img" src={file.url} alt={file.name} />
  if (file.family === 'video') return <video className="embed-img" src={file.url} controls />
  return <a className="link-card" href={`${file.url}?download=true`}><Paperclip size={14} /><span>{file.name}</span></a>
}

function VersionBody({ v, kind, title }: { v: DocVersion; kind: DocKind; title: string }) {
  return (
    <>
      {kind === 'page' && <div className="paper doc-paper"><Markdown text={v.body} /></div>}
      {kind === 'link' && v.url && <><h2 className="doc-h">{title}</h2><LinkPreview url={v.url} /></>}
      {kind === 'file' && <><h2 className="doc-h">{title}</h2><FilePreview file={v.file} /></>}
    </>
  )
}

function Comments({ comments, onSend, placeholder, disabled }: { comments: DocComment[]; onSend?: (b: string) => Promise<unknown>; placeholder: string; disabled?: boolean }) {
  const [body, setBody] = useState('')
  const [busy, setBusy] = useState(false)
  return (
    <div className="card doc-comments">
      <div className="side-head">Commentaires</div>
      <div className="comment-list">
        {comments.map((c) => (
          <div key={c.id} className={`comment ${c.author_kind}`}>
            <div className="faint small">{c.author_name}{c.version ? ` · V${c.version}` : ''} · {whenTime(c.created_at)}</div>
            <div>{c.body}</div>
          </div>
        ))}
        {!comments.length && <p className="faint small">Aucun commentaire.</p>}
      </div>
      <form className="comment-form" onSubmit={(e) => { e.preventDefault(); if (!onSend || !body.trim()) return; setBusy(true); onSend(body).then(() => setBody('')).finally(() => setBusy(false)) }}>
        <textarea className="textarea" rows={2} placeholder={placeholder} value={body} disabled={disabled || !onSend} onChange={(e) => setBody(e.target.value)} />
        <button className="btn sm" disabled={busy || !body.trim() || !onSend}><Send size={12} /></button>
      </form>
    </div>
  )
}

// ---------------------------------------------------------------- côté client

export function RoomDocuments({ preview }: { preview?: boolean }) {
  const [list, setList] = useState<DocSummary[] | null>(null)
  const [open, setOpen] = useState<string | null>(null)
  useEffect(() => { if (!preview) api.roomDocuments().then(setList); else setList([]) }, [preview, open])
  if (open) return <RoomDocument id={open} onBack={() => setOpen(null)} />
  if (!list) return null
  if (!list.length) return <EmptyState icon={<FileText size={14} />} kicker="Documents" title="Rien de partagé pour l’instant" text="Les documents du projet apparaîtront ici, version par version. Vous pourrez les valider ou les commenter." />
  return (
    <div className="card list-rows">
      {list.map((d) => {
        const [label, cls] = statusOf(d, true)
        return (
          <button key={d.id} className="list-row" onClick={() => setOpen(d.id)}>
            <FileText size={15} className="muted" />
            <span style={{ flex: 1 }}>{d.title} <span className="faint">· V{d.version}</span></span>
            <span className="muted small">{when(d.updated_at)}</span>
            <span className={`badge ${cls}`}>{label}</span>
          </button>
        )
      })}
    </div>
  )
}

function RoomDocument({ id, onBack }: { id: string; onBack: () => void }) {
  const [doc, setDoc] = useState<Doc | null>(null)
  const [num, setNum] = useState<number | null>(null)
  const [comment, setComment] = useState('')
  const [err, setErr] = useState<string | null>(null)
  useEffect(() => { api.roomDocument(id).then(setDoc) }, [id])
  if (!doc) return null
  const latest = doc.versions[0]
  const v = doc.versions.find((x) => x.number === num) ?? latest
  const review = (d: 'approved' | 'changes') => { setErr(null); api.roomReviewDocument(id, d, comment).then((n) => { setDoc(n); setComment('') }, (e) => setErr(e.message)) }
  return (
    <div className="doc-editor">
      <div className="row" style={{ alignItems: 'center', marginBottom: 12 }}>
        <button className="btn ghost sm" style={{ flex: 'none' }} onClick={onBack}><ArrowLeft size={13} />Documents</button>
        <div style={{ flex: 1 }} />
        {doc.versions.length > 1 && (
          <select className="select sm" style={{ width: 'auto', flex: 'none' }} value={v.number} onChange={(e) => setNum(Number(e.target.value))}>
            {doc.versions.map((x) => <option key={x.id} value={x.number}>Version {x.number}{x === latest ? ' (dernière)' : ''}</option>)}
          </select>
        )}
      </div>
      <div className="doc-layout">
        <div className="doc-main">
          {v.note && <div className="version-banner">V{v.number} · {v.note}</div>}
          <VersionBody v={v} kind={doc.kind} title={doc.title} />
        </div>
        <aside className="doc-side">
          {v === latest && latest.needs_review && (
            <div className="card review-box">
              {latest.decision ? (
                <p className="small">{latest.decision === 'approved' ? <><Check size={13} style={{ verticalAlign: -2, color: 'var(--green)' }} /> Vous avez validé la V{latest.number}.</> : <><RotateCcw size={13} style={{ verticalAlign: -2, color: 'var(--amber)' }} /> Modifications demandées sur la V{latest.number}. Le studio prépare la suite.</>}</p>
              ) : (
                <>
                  <strong>Votre avis sur la V{latest.number}</strong>
                  <textarea className="textarea" rows={3} placeholder="Ce qui vous plaît, ce que vous changeriez…" value={comment} onChange={(e) => setComment(e.target.value)} />
                  {err && <p className="error small">{err}</p>}
                  <div className="row">
                    <button className="btn sm" disabled={!comment.trim()} onClick={() => review('changes')}>Demander des modifications</button>
                    <button className="btn sm primary" onClick={() => review('approved')}><Check size={12} />Valider</button>
                  </div>
                </>
              )}
            </div>
          )}
          <Comments comments={doc.comments} onSend={(b) => api.roomCommentDocument(id, b).then(setDoc)} placeholder="Écrire un commentaire" />
        </aside>
      </div>
    </div>
  )
}
