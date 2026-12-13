import {
  ArrowLeft, ArrowUpRight, Box, Check, Frame, Image as ImageIcon, LayoutGrid, Link2, Maximize, MessageSquare, Minus, MousePointer2,
  MoreHorizontal, Plus, SquareDashed, StickyNote, Trash2, Type, X,
} from 'lucide-react'
import { useCallback, useEffect, useMemo, useRef, useState, type PointerEvent as RPointerEvent } from 'react'
import { api, type Artifact, type BoardSummary, type CanvasComment, type CanvasFull, type CanvasItem, type CanvasItemType, type CanvasSummary, type Client } from '../api'
import { EmptyState, Mock } from '../components/EmptyState'

const SANDBOX = 'allow-scripts allow-forms allow-popups allow-modals allow-downloads'
const NOTE_COLORS = ['#fde68a', '#fbcfe8', '#bfdbfe', '#bbf7d0', '#e9d5ff']
const day = (d: string) => new Date(d).toLocaleDateString('fr-FR', { day: 'numeric', month: 'short' })
const newId = () => `k${Math.random().toString(36).slice(2, 10)}`
const host = (u?: string) => { try { return new URL(u ?? '').hostname.replace(/^www\./, '') } catch { return u ?? '' } }

type ListProps =
  | { mode: 'studio'; studioId: string; clientId?: string; clients: Client[] }
  | { mode: 'room' }

// ------------------------------------------------------------------ liste

export function CanvasList(props: ListProps) {
  const studio = props.mode === 'studio' ? props : null
  const [list, setList] = useState<CanvasSummary[] | null>(null)
  const [open, setOpen] = useState<string | null>(null)
  const [menu, setMenu] = useState<string | null>(null)
  const reload = useCallback(
    () => (studio ? api.canvases(studio.studioId, studio.clientId, !studio.clientId) : api.roomCanvases()).then(setList),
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

  if (open) {
    return studio
      ? <CanvasEditor key={open} studioId={studio.studioId} id={open} onBack={() => { setOpen(null); reload() }} />
      : <CanvasEditor key={open} id={open} onBack={() => setOpen(null)} />
  }
  if (!list) return <p className="muted">Chargement…</p>
  const create = () => {
    if (!studio) return
    const title = prompt('Nom du canvas', 'Nouveau canvas')
    if (title) api.createCanvas(studio.studioId, { title, client_id: studio.clientId }).then((c) => setOpen(c.id))
  }
  const edit = (c: CanvasSummary, v: Parameters<typeof api.updateCanvas>[2]) => studio && api.updateCanvas(studio.studioId, c.id, v).then(reload)
  const clientOf = (id: string | null) => studio?.clients.find((c) => c.id === id)

  if (!list.length) {
    return (
      <EmptyState
        icon={<SquareDashed size={14} />} kicker="Canvas"
        title={studio ? 'Une surface libre pour penser à voix haute' : 'Rien de partagé pour l’instant'}
        text={studio ? 'Post-it, textes, cadres, images, sites et prototypes sur une même surface. Importez un board, reliez les idées par des flèches, partagez quand c’est prêt.' : 'Le studio partagera ici ses canvas. Vous pourrez y laisser des commentaires.'}
        action={studio ? <button className="btn primary" onClick={create}><Plus size={14} />Nouveau canvas</button> : undefined}
        cards={studio ? [
          { title: 'Atelier', text: 'Regroupez les réponses du quiz en post-it et faites émerger les axes.', mock: <><Mock.Row label="Audacieux" pill="post-it" /><Mock.Lines widths={[70, 45]} /></> },
          { title: 'Planche de pistes', text: 'Importez un board, cadrez chaque piste, annotez.', mock: <><Mock.Row label="Piste A" pill="cadre" /><Mock.Lines widths={[60, 50]} /></> },
          { title: 'Revue client', text: 'Le client épingle ses commentaires à l’endroit exact.', mock: <><Mock.Row label="Commentaire" pill="Camille" done /><Mock.Lines widths={[55, 35]} /></> },
        ] : undefined}
      />
    )
  }
  return (
    <>
      {studio && <div className="lib-bar"><span className="grow faint small">{list.length} canvas</span><button className="btn primary sm" onClick={create}><Plus size={13} />Nouveau canvas</button></div>}
      <div className="art-grid">
        {list.map((c) => {
          const cl = clientOf(c.client_id)
          return (
            <div key={c.id} className="card art-card" role="button" tabIndex={0} onClick={() => setOpen(c.id)}>
              <div className="art-thumb canvas-thumb"><SquareDashed size={28} /><span>{c.items} élément{c.items > 1 ? 's' : ''}</span></div>
              <div className="art-meta">
                <div style={{ minWidth: 0, flex: 1 }}>
                  <strong>{c.title}</strong>
                  <small className="faint">Modifié le {day(c.updated_at)}{studio && !studio.clientId && cl ? <> · <i className="dot" style={{ background: cl.color }} />{cl.name}</> : null}</small>
                </div>
                {studio && c.client_id && <span className={`badge ${c.shared ? 'green' : ''}`}>{c.shared ? 'Partagé' : 'Privé'}</span>}
                {studio && (
                  <span className="menu-anchor" onClick={(e) => e.stopPropagation()}>
                    <button className="icon-btn" title="Plus" onClick={() => setMenu(menu === c.id ? null : c.id)}><MoreHorizontal size={14} /></button>
                    {menu === c.id && (
                      <div className="menu">
                        <button onClick={() => { setMenu(null); const t = prompt('Nouveau nom', c.title); if (t) edit(c, { title: t }) }}>Renommer</button>
                        {c.client_id && <button onClick={() => { setMenu(null); edit(c, { shared: !c.shared }) }}>{c.shared ? 'Ne plus partager' : 'Partager avec le client'}</button>}
                        <div className="menu-label">{c.client_id ? 'Déplacer vers' : 'Déplacer vers un client'}</div>
                        {c.client_id && <button onClick={() => { setMenu(null); edit(c, { client_id: null }) }}>Ressources du studio</button>}
                        {studio.clients.filter((x) => x.id !== c.client_id).map((x) => (
                          <button key={x.id} onClick={() => { setMenu(null); edit(c, { client_id: x.id }) }}><i className="dot" style={{ background: x.color }} />{x.name}</button>
                        ))}
                        <button className="danger" onClick={() => { setMenu(null); if (confirm(`Supprimer « ${c.title} » ?`)) api.deleteCanvas(studio.studioId, c.id).then(reload) }}><Trash2 size={12} />Supprimer</button>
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
  )
}

// ------------------------------------------------------------------ éditeur

type Tool = 'select' | 'note' | 'text' | 'frame' | 'arrow' | 'comment'
type Drag =
  | { kind: 'pan'; sx: number; sy: number; vx: number; vy: number }
  | { kind: 'move'; id: string; sx: number; sy: number; ox: number; oy: number }
  | { kind: 'resize'; id: string; sx: number; sy: number; ow: number; oh: number }
  | { kind: 'arrow'; from: string; x: number; y: number }

function CanvasEditor({ studioId, id, onBack }: { studioId?: string; id: string; onBack: () => void }) {
  const editable = !!studioId
  const [c, setC] = useState<CanvasFull | null>(null)
  const [items, setItems] = useState<CanvasItem[]>([])
  const [version, setVersion] = useState(0)
  const [view, setView] = useState({ x: 80, y: 60, z: 0.8 })
  const [tool, setTool] = useState<Tool>('select')
  const [sel, setSel] = useState<string | null>(null)
  const [editing, setEditing] = useState<string | null>(null)
  const [drag, setDrag] = useState<Drag | null>(null)
  const [saveState, setSaveState] = useState<'idle' | 'saving' | 'saved' | 'conflict' | 'error'>('idle')
  const [err, setErr] = useState<string | null>(null)
  const [pin, setPin] = useState<{ x: number; y: number; body: string } | null>(null)
  const [showComments, setShowComments] = useState(true)
  const [picker, setPicker] = useState<'artifact' | 'board' | null>(null)
  const [artifacts, setArtifacts] = useState<Artifact[]>([])
  const [boards, setBoards] = useState<BoardSummary[]>([])
  const surface = useRef<HTMLDivElement>(null)
  const imageInput = useRef<HTMLInputElement>(null)
  const lastSaved = useRef<string>('')

  const load = useCallback(() => (studioId ? api.canvas(studioId, id) : api.roomCanvas(id)).then((x) => {
    setC(x); setItems(x.doc.items); setVersion(x.version); lastSaved.current = JSON.stringify(x.doc.items); setSaveState('idle')
    if (x.doc.items.length) {
      // Cadre initial : tout le contenu visible.
      const r = surface.current?.getBoundingClientRect()
      const xs = x.doc.items.map((i) => i.x), ys = x.doc.items.map((i) => i.y)
      const xe = x.doc.items.map((i) => i.x + i.w), ye = x.doc.items.map((i) => i.y + i.h)
      const [minX, minY, maxX, maxY] = [Math.min(...xs), Math.min(...ys), Math.max(...xe), Math.max(...ye)]
      if (r) {
        const z = Math.min(1, Math.max(0.15, Math.min((r.width - 120) / (maxX - minX || 1), (r.height - 120) / (maxY - minY || 1))))
        setView({ z, x: (r.width - (maxX - minX) * z) / 2 - minX * z, y: 60 - minY * z })
      }
    }
  }, (e) => setErr(e.message)), [studioId, id])
  useEffect(() => { load() }, [load])

  // Enregistrement automatique, avec contrôle de version.
  useEffect(() => {
    if (!editable || !c || saveState === 'conflict') return
    const json = JSON.stringify(items)
    if (json === lastSaved.current) return
    setSaveState('saving')
    const t = setTimeout(() => {
      api.saveCanvasDoc(studioId!, id, { items }, version).then((r) => {
        lastSaved.current = json; setVersion(r.version); setSaveState('saved'); setErr(null)
      }, (e: Error) => {
        if (/modifié ailleurs/.test(e.message)) setSaveState('conflict')
        else { setSaveState('error'); setErr(e.message) }
      })
    }, 700)
    return () => clearTimeout(t)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [items, editable, c])

  const byId = useMemo(() => new Map(items.map((i) => [i.id, i])), [items])
  const toCanvas = (cx: number, cy: number) => {
    const r = surface.current!.getBoundingClientRect()
    return { x: (cx - r.left - view.x) / view.z, y: (cy - r.top - view.y) / view.z }
  }
  const patch = (iid: string, p: Partial<CanvasItem>) => setItems((all) => all.map((i) => (i.id === iid ? { ...i, ...p } : i)))
  const add = (it: Omit<CanvasItem, 'id'>) => { const n = { ...it, id: newId() }; setItems((all) => [...all, n]); setSel(n.id); return n.id }
  const remove = (iid: string) => setItems((all) => all.filter((i) => i.id !== iid && i.from !== iid && i.to !== iid))
  const center = () => {
    const r = surface.current!.getBoundingClientRect()
    return toCanvas(r.left + r.width / 2, r.top + r.height / 2)
  }

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (editing || (e.target as HTMLElement).closest('input, textarea')) return
      if ((e.key === 'Delete' || e.key === 'Backspace') && sel && editable) { remove(sel); setSel(null) }
      if (e.key === 'Escape') { setSel(null); setTool('select'); setPin(null) }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [sel, editing, editable])

  /** Outils de création et de commentaire : agit au point cliqué, même sur un élément. */
  const createAt = (p: { x: number; y: number }) => {
    if (tool === 'comment') { setPin({ x: p.x, y: p.y, body: '' }); return true }
    if (!editable) return false
    if (tool === 'note') { add({ type: 'note', x: p.x - 100, y: p.y - 80, w: 200, h: 160, color: NOTE_COLORS[0], text: '' }); setTool('select'); return true }
    if (tool === 'text') { const n = add({ type: 'text', x: p.x, y: p.y - 20, w: 280, h: 60, text: 'Texte' }); setEditing(n); setTool('select'); return true }
    if (tool === 'frame') { add({ type: 'frame', x: p.x - 240, y: p.y - 160, w: 480, h: 320, text: 'Cadre' }); setTool('select'); return true }
    return false
  }
  const onBackgroundDown = (e: RPointerEvent) => {
    if (e.button !== 0 && e.button !== 1) return
    const p = toCanvas(e.clientX, e.clientY)
    setEditing(null)
    if (createAt(p)) return
    setSel(null)
    ;(e.target as HTMLElement).setPointerCapture(e.pointerId)
    setDrag({ kind: 'pan', sx: e.clientX, sy: e.clientY, vx: view.x, vy: view.y })
  }
  const onItemDown = (e: RPointerEvent, it: CanvasItem) => {
    if (e.button !== 0) return
    e.stopPropagation()
    if (createAt(toCanvas(e.clientX, e.clientY))) return
    setSel(it.id)
    if (!editable || editing === it.id) return
    ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
    if (tool === 'arrow') { const p = toCanvas(e.clientX, e.clientY); setDrag({ kind: 'arrow', from: it.id, x: p.x, y: p.y }); return }
    setDrag({ kind: 'move', id: it.id, sx: e.clientX, sy: e.clientY, ox: it.x, oy: it.y })
  }
  const onMove = (e: RPointerEvent) => {
    if (!drag) return
    if (drag.kind === 'pan') setView((v) => ({ ...v, x: drag.vx + e.clientX - drag.sx, y: drag.vy + e.clientY - drag.sy }))
    else if (drag.kind === 'move') patch(drag.id, { x: Math.round(drag.ox + (e.clientX - drag.sx) / view.z), y: Math.round(drag.oy + (e.clientY - drag.sy) / view.z) })
    else if (drag.kind === 'resize') patch(drag.id, { w: Math.max(40, Math.round(drag.ow + (e.clientX - drag.sx) / view.z)), h: Math.max(30, Math.round(drag.oh + (e.clientY - drag.sy) / view.z)) })
    else if (drag.kind === 'arrow') { const p = toCanvas(e.clientX, e.clientY); setDrag({ ...drag, x: p.x, y: p.y }) }
  }
  const onUp = (e: RPointerEvent) => {
    if (drag?.kind === 'arrow') {
      const p = toCanvas(e.clientX, e.clientY)
      const target = [...items].reverse().find((i) => i.type !== 'arrow' && i.id !== drag.from && p.x >= i.x && p.x <= i.x + i.w && p.y >= i.y && p.y <= i.y + i.h)
      if (target) add({ type: 'arrow', x: 0, y: 0, w: 0, h: 0, from: drag.from, to: target.id })
      setTool('select')
    }
    setDrag(null)
  }
  const onWheel = (e: React.WheelEvent) => {
    if (e.ctrlKey || e.metaKey) {
      const r = surface.current!.getBoundingClientRect()
      const mx = e.clientX - r.left, my = e.clientY - r.top
      setView((v) => {
        const z = Math.min(3, Math.max(0.1, v.z * (e.deltaY < 0 ? 1.1 : 1 / 1.1)))
        return { z, x: mx - ((mx - v.x) / v.z) * z, y: my - ((my - v.y) / v.z) * z }
      })
    } else setView((v) => ({ ...v, x: v.x - e.deltaX, y: v.y - e.deltaY }))
  }
  const zoom = (f: number) => {
    const r = surface.current!.getBoundingClientRect()
    const mx = r.width / 2, my = r.height / 2
    setView((v) => { const z = Math.min(3, Math.max(0.1, v.z * f)); return { z, x: mx - ((mx - v.x) / v.z) * z, y: my - ((my - v.y) / v.z) * z } })
  }

  const addImage = async (file: File) => {
    if (!studioId || !c) return
    try {
      const f = await api.uploadFile(studioId, file, { client: c.client_id ?? undefined })
      const src = `/api/files/${f.id}/raw`
      const img = new Image()
      img.onload = () => {
        const s = 360 / Math.max(img.naturalWidth, img.naturalHeight, 1)
        const p = center()
        add({ type: 'image', x: p.x - (img.naturalWidth * s) / 2, y: p.y - (img.naturalHeight * s) / 2, w: Math.round(img.naturalWidth * s), h: Math.round(img.naturalHeight * s), src })
      }
      img.onerror = () => setErr('Image illisible')
      img.src = src
    } catch (e) { setErr((e as Error).message) }
  }
  const addLink = () => {
    const url = prompt('Adresse de la page à afficher (https://…)')
    if (!url) return
    const p = center()
    add({ type: 'link', x: p.x - 240, y: p.y - 170, w: 480, h: 340, url: url.trim() })
  }
  const openPicker = (k: 'artifact' | 'board') => {
    if (!studioId || !c) return
    setPicker(k)
    if (k === 'artifact') Promise.all([api.artifacts(studioId), c.client_id ? api.artifacts(studioId, c.client_id) : Promise.resolve([])]).then(([a, b]) => setArtifacts([...b, ...a]))
    else api.boards(studioId, c.client_id ?? undefined).then(setBoards)
  }
  const addArtifact = (a: Artifact) => {
    const p = center()
    add({ type: 'artifact', x: p.x - 260, y: p.y - 180, w: 520, h: 360, artifact_id: a.id })
    setC((cur) => cur && { ...cur, artifacts: { ...cur.artifacts, [a.id]: { title: a.title, kind: a.kind, view_url: a.view_url } } })
    setPicker(null)
  }
  const importBoard = async (b: BoardSummary) => {
    if (!studioId) return
    setPicker(null)
    try {
      // Enregistre d'abord les changements en attente, puis importe.
      let v = version
      if (JSON.stringify(items) !== lastSaved.current) { const r = await api.saveCanvasDoc(studioId, id, { items }, version); v = r.version }
      const x = await api.importBoard(studioId, id, b.id, v)
      setC(x); setItems(x.doc.items); setVersion(x.version); lastSaved.current = JSON.stringify(x.doc.items)
    } catch (e) { setErr((e as Error).message) }
  }
  const sendPin = async () => {
    if (!pin || !pin.body.trim()) return
    try {
      const cm = studioId ? await api.canvasComment(studioId, id, pin) : await api.roomCanvasComment(id, pin)
      setC((cur) => cur && { ...cur, comments: [...cur.comments, cm] })
      setPin(null); setTool('select'); setShowComments(true)
    } catch (e) { setErr((e as Error).message) }
  }
  const resolve = (cm: CanvasComment) => studioId && api.resolveCanvasComment(studioId, id, cm.id, !cm.resolved).then(() =>
    setC((cur) => cur && { ...cur, comments: cur.comments.map((x) => (x.id === cm.id ? { ...x, resolved: !x.resolved } : x)) }))

  if (!c) return <p className={err ? 'error' : 'muted'}>{err ?? 'Chargement…'}</p>
  const selected = sel ? byId.get(sel) : undefined
  const openComments = c.comments.filter((x) => !x.resolved)
  const tools: [Tool, React.ReactNode, string][] = editable
    ? [['select', <MousePointer2 size={15} />, 'Sélection et déplacement'], ['note', <StickyNote size={15} />, 'Post-it'], ['text', <Type size={15} />, 'Texte'], ['frame', <Frame size={15} />, 'Cadre'], ['arrow', <ArrowUpRight size={15} />, 'Flèche : glissez d’un élément à un autre'], ['comment', <MessageSquare size={15} />, 'Commentaire']]
    : [['select', <MousePointer2 size={15} />, 'Se déplacer'], ['comment', <MessageSquare size={15} />, 'Commenter']]

  return (
    <div className="cv-wrap">
      <div className="row cv-head">
        <button className="btn ghost sm" style={{ flex: 'none' }} onClick={onBack}><ArrowLeft size={13} />Canvas</button>
        <strong className="cv-title">{c.title}</strong>
        {editable && c.client_id && <span className={`badge ${c.shared ? 'green' : ''}`} style={{ flex: 'none' }}>{c.shared ? 'Partagé' : 'Privé'}</span>}
        <span className="faint small" style={{ flex: 1 }}>{saveState === 'saving' ? 'Enregistrement…' : saveState === 'saved' ? 'Enregistré' : ''}</span>
        {editable && c.client_id && <button className="btn sm" style={{ flex: 'none' }} onClick={() => api.updateCanvas(studioId!, id, { shared: !c.shared }).then((x) => setC({ ...c, shared: x.shared }))}>{c.shared ? 'Ne plus partager' : 'Partager avec le client'}</button>}
        <button className={`btn sm ${showComments ? 'on' : ''}`} style={{ flex: 'none' }} onClick={() => setShowComments(!showComments)}><MessageSquare size={13} />{openComments.length}</button>
      </div>
      {saveState === 'conflict' && <p className="error small">Ce canvas a été modifié ailleurs. <button className="link" onClick={load}>Recharger la dernière version</button></p>}
      {err && saveState !== 'conflict' && <p className="error small">{err}</p>}
      <div className="cv-body">
        <div
          ref={surface}
          className={`cv-surface tool-${tool} ${drag?.kind === 'pan' ? 'panning' : ''}`}
          onPointerDown={onBackgroundDown}
          onPointerMove={onMove}
          onPointerUp={onUp}
          onWheel={onWheel}
          style={{ backgroundPosition: `${view.x}px ${view.y}px`, backgroundSize: `${24 * view.z}px ${24 * view.z}px` }}
        >
          <div className="cv-world" style={{ transform: `translate(${view.x}px, ${view.y}px) scale(${view.z})` }}>
            <svg className="cv-arrows" width="1" height="1">
              <defs><marker id="cv-head" markerWidth="10" markerHeight="10" refX="8" refY="5" orient="auto"><path d="M0,0 L10,5 L0,10 z" fill="#d4d4d4" /></marker></defs>
              {items.filter((i) => i.type === 'arrow').map((a) => {
                const f = a.from ? byId.get(a.from) : undefined, t = a.to ? byId.get(a.to) : undefined
                if (!f || !t) return null
                const [x1, y1, x2, y2] = edge(f, t)
                return <line key={a.id} x1={x1} y1={y1} x2={x2} y2={y2} className={sel === a.id ? 'on' : ''} markerEnd="url(#cv-head)"
                  onPointerDown={(e) => { e.stopPropagation(); setSel(a.id) }} />
              })}
              {drag?.kind === 'arrow' && (() => { const f = byId.get(drag.from)!; return <line x1={f.x + f.w / 2} y1={f.y + f.h / 2} x2={drag.x} y2={drag.y} className="ghost" markerEnd="url(#cv-head)" /> })()}
            </svg>
            {[...items.filter((i) => i.type === 'frame'), ...items.filter((i) => i.type !== 'frame' && i.type !== 'arrow')].map((it) => (
              <div
                key={it.id}
                className={`cv-item cv-${it.type} ${sel === it.id ? 'on' : ''}`}
                style={{ left: it.x, top: it.y, width: it.w, height: it.h, background: it.type === 'note' ? it.color : undefined }}
                onPointerDown={(e) => onItemDown(e, it)}
                onDoubleClick={(e) => { e.stopPropagation(); if (editable && ['note', 'text', 'frame'].includes(it.type)) setEditing(it.id) }}
              >
                <ItemBody it={it} editing={editing === it.id} selected={sel === it.id} artifacts={c.artifacts}
                  onText={(text) => patch(it.id, { text })} onDone={() => setEditing(null)} />
                {editable && sel === it.id && it.type !== 'arrow' && (
                  <span className="cv-resize" onPointerDown={(e) => { e.stopPropagation(); (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId); setDrag({ kind: 'resize', id: it.id, sx: e.clientX, sy: e.clientY, ow: it.w, oh: it.h }) }} />
                )}
              </div>
            ))}
            {showComments && openComments.map((cm) => (
              <span key={cm.id} className={`cv-pin ${cm.author_kind}`} style={{ left: cm.x, top: cm.y, transform: `scale(${1 / view.z})` }} title={`${cm.author_name} : ${cm.body}`}>
                {c.comments.indexOf(cm) + 1}
              </span>
            ))}
            {pin && (
              <div className="cv-pin-form" style={{ left: pin.x, top: pin.y, transform: `scale(${1 / view.z})` }} onPointerDown={(e) => e.stopPropagation()}>
                <textarea className="textarea" rows={3} autoFocus placeholder="Votre commentaire" value={pin.body} onChange={(e) => setPin({ ...pin, body: e.target.value })}
                  onKeyDown={(e) => { if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) sendPin() }} />
                <div className="row" style={{ gap: 6 }}>
                  <button className="btn primary sm" style={{ flex: 'none' }} disabled={!pin.body.trim()} onClick={sendPin}>Publier</button>
                  <button className="btn ghost sm" style={{ flex: 'none' }} onClick={() => setPin(null)}>Annuler</button>
                </div>
              </div>
            )}
          </div>

          <div className="cv-toolbar" onPointerDown={(e) => e.stopPropagation()}>
            {tools.map(([t, icon, label]) => (
              <button key={t} className={`icon-btn ${tool === t ? 'on' : ''}`} title={label} onClick={() => setTool(t)}>{icon}</button>
            ))}
            {editable && <>
              <span className="cv-sep" />
              <button className="icon-btn" title="Image" onClick={() => imageInput.current?.click()}><ImageIcon size={15} /></button>
              <button className="icon-btn" title="Page web" onClick={addLink}><Link2 size={15} /></button>
              <button className="icon-btn" title="Artefact" onClick={() => openPicker('artifact')}><Box size={15} /></button>
              <button className="icon-btn" title="Importer un board" onClick={() => openPicker('board')}><LayoutGrid size={15} /></button>
            </>}
          </div>
          {editable && selected && selected.type === 'note' && (
            <div className="cv-context" onPointerDown={(e) => e.stopPropagation()}>
              {NOTE_COLORS.map((col) => <button key={col} className={`swatch ${selected.color === col ? 'on' : ''}`} style={{ background: col }} onClick={() => patch(selected.id, { color: col })} />)}
              <button className="icon-btn" title="Supprimer" onClick={() => { remove(selected.id); setSel(null) }}><Trash2 size={14} /></button>
            </div>
          )}
          {editable && selected && selected.type !== 'note' && (
            <div className="cv-context" onPointerDown={(e) => e.stopPropagation()}>
              <button className="icon-btn" title="Supprimer" onClick={() => { remove(selected.id); setSel(null) }}><Trash2 size={14} /></button>
            </div>
          )}
          <div className="cv-zoom" onPointerDown={(e) => e.stopPropagation()}>
            <button className="icon-btn" onClick={() => zoom(1 / 1.2)} title="Dézoomer"><Minus size={14} /></button>
            <span className="small">{Math.round(view.z * 100)} %</span>
            <button className="icon-btn" onClick={() => zoom(1.2)} title="Zoomer"><Plus size={14} /></button>
            <button className="icon-btn" onClick={load} title="Tout afficher"><Maximize size={14} /></button>
          </div>
          {picker && (
            <div className="cv-picker card" onPointerDown={(e) => e.stopPropagation()}>
              <div className="row" style={{ alignItems: 'center', marginBottom: 6 }}>
                <strong style={{ flex: 1 }}>{picker === 'artifact' ? 'Insérer un artefact' : 'Importer les images d’un board'}</strong>
                <button className="icon-btn" onClick={() => setPicker(null)}><X size={14} /></button>
              </div>
              {picker === 'artifact' && (artifacts.length ? artifacts.map((a) => <button key={a.id} className="list-row" onClick={() => addArtifact(a)}><Box size={13} />{a.title}</button>) : <p className="faint small">Aucun artefact disponible.</p>)}
              {picker === 'board' && (boards.length ? boards.map((b) => <button key={b.id} className="list-row" onClick={() => importBoard(b)}><LayoutGrid size={13} />{b.title}<span className="faint small">{b.images} images</span></button>) : <p className="faint small">Aucun board pour ce client.</p>)}
            </div>
          )}
          {!items.length && editable && <div className="cv-hint">Choisissez un outil en haut à gauche, puis cliquez sur la surface.</div>}
        </div>
        {showComments && (
          <aside className="cv-comments">
            <div className="panel-title">Commentaires</div>
            {!c.comments.length && <p className="faint small" style={{ padding: 14 }}>Choisissez l’outil commentaire puis cliquez à l’endroit voulu.</p>}
            {c.comments.map((cm, i) => (
              <div key={cm.id} className={`cv-comment ${cm.resolved ? 'resolved' : ''}`}>
                <div className="row" style={{ alignItems: 'center', gap: 6 }}>
                  <span className={`cv-num ${cm.author_kind}`}>{i + 1}</span>
                  <strong className="small" style={{ flex: 1 }}>{cm.author_name}</strong>
                  <span className="faint small">{day(cm.created_at)}</span>
                  {editable && <button className="icon-btn" title={cm.resolved ? 'Rouvrir' : 'Résolu'} onClick={() => resolve(cm)}><Check size={13} /></button>}
                </div>
                <p className="small">{cm.body}</p>
              </div>
            ))}
          </aside>
        )}
      </div>
      <input ref={imageInput} type="file" accept="image/*" hidden onChange={(e) => { const f = e.target.files?.[0]; if (f) addImage(f); e.target.value = '' }} />
    </div>
  )
}

/** Point de départ et d'arrivée d'une flèche, au bord des deux éléments. */
function edge(f: CanvasItem, t: CanvasItem): [number, number, number, number] {
  const c1 = { x: f.x + f.w / 2, y: f.y + f.h / 2 }, c2 = { x: t.x + t.w / 2, y: t.y + t.h / 2 }
  const clip = (c: { x: number; y: number }, o: { x: number; y: number }, it: CanvasItem) => {
    const dx = o.x - c.x, dy = o.y - c.y
    if (!dx && !dy) return c
    const s = Math.min(dx ? it.w / 2 / Math.abs(dx) : Infinity, dy ? it.h / 2 / Math.abs(dy) : Infinity)
    return { x: c.x + dx * s, y: c.y + dy * s }
  }
  const a = clip(c1, c2, f), b = clip(c2, c1, t)
  return [a.x, a.y, b.x, b.y]
}

function ItemBody({ it, editing, selected, artifacts, onText, onDone }: {
  it: CanvasItem; editing: boolean; selected: boolean; artifacts: CanvasFull['artifacts']; onText: (t: string) => void; onDone: () => void
}) {
  const type: CanvasItemType = it.type
  if (type === 'note' || type === 'text') {
    return editing
      ? <textarea className="cv-edit" autoFocus value={it.text ?? ''} onChange={(e) => onText(e.target.value)} onBlur={onDone} onPointerDown={(e) => e.stopPropagation()} />
      : <div className="cv-text">{it.text || (type === 'note' ? '' : 'Texte')}</div>
  }
  if (type === 'frame') {
    return editing
      ? <input className="cv-frame-title input" autoFocus value={it.text ?? ''} onChange={(e) => onText(e.target.value)} onBlur={onDone} onKeyDown={(e) => e.key === 'Enter' && onDone()} onPointerDown={(e) => e.stopPropagation()} />
      : <span className="cv-frame-title">{it.text || 'Cadre'}</span>
  }
  if (type === 'image') return <img src={it.src} alt={it.text ?? ''} draggable={false} />
  const a = type === 'artifact' && it.artifact_id ? artifacts[it.artifact_id] : undefined
  const src = type === 'link' ? it.url : a?.view_url
  const label = type === 'link' ? host(it.url) : a?.title ?? 'Artefact indisponible'
  return (
    <>
      <div className="cv-bar">{type === 'link' ? <Link2 size={12} /> : <Box size={12} />}<span>{label}</span>
        {src && <a href={type === 'link' ? it.url : src} target="_blank" rel="noreferrer noopener" onPointerDown={(e) => e.stopPropagation()}><ArrowUpRight size={12} /></a>}
      </div>
      {src
        ? <iframe src={src} title={label} sandbox={type === 'link' || a?.kind === 'link' ? `${SANDBOX} allow-same-origin` : SANDBOX} referrerPolicy="no-referrer" style={{ pointerEvents: selected ? 'auto' : 'none' }} />
        : <div className="cv-missing faint small">Cet artefact n’est plus disponible.</div>}
    </>
  )
}
